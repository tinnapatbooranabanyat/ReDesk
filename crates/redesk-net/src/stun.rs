use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::time::{Duration, Instant};

use chrono::Utc;
use local_ip_address::list_afinet_netifas;
use rand::RngCore;
use redesk_core::identity::LocalKeypair;
use redesk_core::protocol::PairingPayload;
use thiserror::Error;

const STUN_BINDING_REQUEST: u16 = 0x0001;
const STUN_BINDING_RESPONSE: u16 = 0x0101;
const STUN_MAGIC_COOKIE: u32 = 0x2112_A442;
const ATTR_MAPPED_ADDRESS: u16 = 0x0001;
const ATTR_XOR_MAPPED_ADDRESS: u16 = 0x0020;

#[derive(Debug, Error)]
pub enum StunError {
    #[error("STUN I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("STUN response invalid or transaction mismatch")]
    InvalidResponse,
    #[error("no STUN servers responded")]
    AllServersFailed,
}

pub fn build_binding_request(tx_id: [u8; 12]) -> [u8; 20] {
    let mut packet = [0u8; 20];
    packet[0..2].copy_from_slice(&STUN_BINDING_REQUEST.to_be_bytes());
    packet[2..4].copy_from_slice(&0u16.to_be_bytes());
    packet[4..8].copy_from_slice(&STUN_MAGIC_COOKIE.to_be_bytes());
    packet[8..20].copy_from_slice(&tx_id);
    packet
}

pub fn parse_binding_response(packet: &[u8], expected_tx_id: &[u8; 12]) -> Option<SocketAddr> {
    if packet.len() < 20 {
        return None;
    }
    let msg_type = u16::from_be_bytes([packet[0], packet[1]]);
    let msg_len = u16::from_be_bytes([packet[2], packet[3]]) as usize;
    let cookie = u32::from_be_bytes([packet[4], packet[5], packet[6], packet[7]]);

    if msg_type != STUN_BINDING_RESPONSE
        || cookie != STUN_MAGIC_COOKIE
        || &packet[8..20] != expected_tx_id
        || packet.len() < 20 + msg_len
    {
        return None;
    }

    let mut offset = 20usize;
    let end = 20 + msg_len;
    let mut mapped_fallback = None;

    while offset + 4 <= end {
        let attr_type = u16::from_be_bytes([packet[offset], packet[offset + 1]]);
        let attr_len = u16::from_be_bytes([packet[offset + 2], packet[offset + 3]]) as usize;
        let val_start = offset + 4;
        let val_end = val_start + attr_len;
        if val_end > end {
            break;
        }
        let val = &packet[val_start..val_end];

        if attr_type == ATTR_XOR_MAPPED_ADDRESS && val.len() >= 8 {
            let family = val[1];
            let xport = u16::from_be_bytes([val[2], val[3]]) ^ ((STUN_MAGIC_COOKIE >> 16) as u16);
            if family == 0x01 && val.len() >= 8 {
                let raw_ip = u32::from_be_bytes([val[4], val[5], val[6], val[7]]) ^ STUN_MAGIC_COOKIE;
                return Some(SocketAddr::new(IpAddr::V4(Ipv4Addr::from(raw_ip)), xport));
            } else if family == 0x02 && val.len() >= 20 {
                let mut xor_mask = [0u8; 16];
                xor_mask[0..4].copy_from_slice(&STUN_MAGIC_COOKIE.to_be_bytes());
                xor_mask[4..16].copy_from_slice(expected_tx_id);
                let mut ip_bytes = [0u8; 16];
                for i in 0..16 {
                    ip_bytes[i] = val[4 + i] ^ xor_mask[i];
                }
                return Some(SocketAddr::new(IpAddr::V6(Ipv6Addr::from(ip_bytes)), xport));
            }
        } else if attr_type == ATTR_MAPPED_ADDRESS && val.len() >= 8 {
            let family = val[1];
            let port = u16::from_be_bytes([val[2], val[3]]);
            if family == 0x01 {
                let ip = Ipv4Addr::new(val[4], val[5], val[6], val[7]);
                mapped_fallback = Some(SocketAddr::new(IpAddr::V4(ip), port));
            } else if family == 0x02 && val.len() >= 20 {
                let mut octets = [0u8; 16];
                octets.copy_from_slice(&val[4..20]);
                mapped_fallback = Some(SocketAddr::new(IpAddr::V6(Ipv6Addr::from(octets)), port));
            }
        }

        let padded_len = (attr_len + 3) & !3;
        offset = val_start + padded_len;
    }

    mapped_fallback
}

/// Queries public STUN servers on the given bound UDP socket BEFORE handing it to Quinn,
/// so the discovered public NAT endpoint uses the exact same local port.
pub fn query_stun_on_socket(
    socket: &UdpSocket,
    stun_servers: &[String],
    timeout: Duration,
) -> Result<SocketAddr, StunError> {
    let prev_timeout = socket.read_timeout().ok().flatten();
    let _ = socket.set_nonblocking(false);
    let _ = socket.set_read_timeout(Some(timeout));

    let mut result = Err(StunError::AllServersFailed);
    for server in stun_servers {
        let Ok(mut addrs) = server.to_socket_addrs() else {
            continue;
        };
        let Some(target) = addrs.find(|a| a.is_ipv4()) else {
            continue;
        };

        let mut tx_id = [0u8; 12];
        rand::rngs::OsRng.fill_bytes(&mut tx_id);
        let req = build_binding_request(tx_id);

        if socket.send_to(&req, target).is_err() {
            continue;
        }

        let deadline = Instant::now() + timeout;
        let mut buf = [0u8; 1024];
        while Instant::now() < deadline {
            match socket.recv_from(&mut buf) {
                Ok((n, _from)) => {
                    if let Some(mapped) = parse_binding_response(&buf[..n], &tx_id) {
                        result = Ok(mapped);
                        break;
                    }
                }
                Err(_) => break,
            }
        }
        if result.is_ok() {
            break;
        }
    }

    let _ = socket.set_read_timeout(prev_timeout);
    result
}

fn is_virtual_or_vpn_interface(iface_name: &str) -> bool {
    let lower = iface_name.to_lowercase();
    const VIRTUAL_KEYWORDS: &[&str] = &[
        "warp",
        "cloudflare",
        "vethernet",
        "wsl",
        "docker",
        "hyper-v",
        "virtual",
        "vmware",
        "vbox",
        "tailscale",
        "zerotier",
        "hamachi",
        "wireguard",
        "nordlynx",
        "utun",
        "tun",
        "loopback",
    ];
    VIRTUAL_KEYWORDS.iter().any(|kw| lower.contains(kw))
}

pub fn rank_lan_ip(iface_name: &str, ip: IpAddr) -> u8 {
    if is_virtual_or_vpn_interface(iface_name) || ip == IpAddr::V4(Ipv4Addr::new(172, 16, 0, 2)) {
        return 80;
    }
    match ip {
        IpAddr::V4(v4) => {
            let [a, b, _, _] = v4.octets();
            if a == 192 && b == 168 {
                10
            } else if a == 10 {
                15
            } else if a == 172 && (16..=31).contains(&b) {
                20
            } else {
                30
            }
        }
        IpAddr::V6(_) => 50,
    }
}

pub fn rank_ip_addr_only(ip: IpAddr) -> u8 {
    rank_lan_ip("", ip)
}

pub fn prioritize_ip_list(entries: Vec<(String, IpAddr)>) -> Vec<String> {
    let mut ranked: Vec<(u8, String)> = entries
        .into_iter()
        .filter(|(_name, ip)| {
            if ip.is_loopback() || ip.is_multicast() {
                return false;
            }
            match ip {
                IpAddr::V4(v4) => !v4.is_link_local(),
                IpAddr::V6(v6) => !v6.is_unicast_link_local(),
            }
        })
        .map(|(name, ip)| (rank_lan_ip(&name, ip), ip.to_string()))
        .collect();

    let has_physical_ipv4 = ranked.iter().any(|(rank, _)| *rank < 40);
    if has_physical_ipv4 {
        ranked.retain(|(rank, _)| *rank < 80);
    }

    ranked.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));

    let mut ips = Vec::with_capacity(ranked.len());
    for (_, ip_str) in ranked {
        if !ips.contains(&ip_str) {
            ips.push(ip_str);
        }
    }
    if ips.is_empty() {
        ips.push("127.0.0.1".to_string());
    }
    ips
}

pub fn gather_lan_ips() -> Vec<String> {
    let entries = list_afinet_netifas().unwrap_or_default();
    prioritize_ip_list(entries)
}

pub fn generate_pairing_code(
    peer_id: &str,
    display_name: &str,
    keypair: &LocalKeypair,
    local_port: u16,
    lan_ips: &[String],
    public_endpoint: Option<SocketAddr>,
    ttl_seconds: i64,
) -> Result<String, redesk_core::protocol::ProtocolError> {
    let now = Utc::now().timestamp();
    let lan_endpoints = lan_ips
        .iter()
        .map(|ip| {
            if ip.contains(':') {
                format!("[{}]:{}", ip, local_port)
            } else {
                format!("{}:{}", ip, local_port)
            }
        })
        .collect();

    let payload = PairingPayload {
        version: 1,
        peer_id: peer_id.to_string(),
        display_name: display_name.to_string(),
        public_key_b64: keypair.public_key_base64(),
        public_endpoint: public_endpoint.map(|s| s.to_string()),
        lan_endpoints,
        issued_unix: now,
        expires_unix: now + ttl_seconds.max(60),
    };
    payload.encode_signed(keypair)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stun_xor_mapped_ipv4_decode_matches_rfc5389() {
        let tx_id = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];
        let mut resp = Vec::new();
        resp.extend_from_slice(&STUN_BINDING_RESPONSE.to_be_bytes());
        resp.extend_from_slice(&12u16.to_be_bytes()); // attr header(4) + val(8)
        resp.extend_from_slice(&STUN_MAGIC_COOKIE.to_be_bytes());
        resp.extend_from_slice(&tx_id);
        // XOR-MAPPED-ADDRESS (0x0020), len 8
        resp.extend_from_slice(&ATTR_XOR_MAPPED_ADDRESS.to_be_bytes());
        resp.extend_from_slice(&8u16.to_be_bytes());
        resp.push(0x00);
        resp.push(0x01); // IPv4
        let expected_port: u16 = 54321;
        let xport = expected_port ^ ((STUN_MAGIC_COOKIE >> 16) as u16);
        resp.extend_from_slice(&xport.to_be_bytes());
        let expected_ip = u32::from(Ipv4Addr::new(203, 0, 113, 45));
        let xip = expected_ip ^ STUN_MAGIC_COOKIE;
        resp.extend_from_slice(&xip.to_be_bytes());

        let parsed = parse_binding_response(&resp, &tx_id).expect("parse stun");
        assert_eq!(
            parsed,
            SocketAddr::new(IpAddr::V4(Ipv4Addr::new(203, 0, 113, 45)), 54321)
        );
    }

    #[test]
    fn stun_xor_mapped_ipv6_decode_matches_rfc5389() {
        let tx_id = [0xAA; 12];
        let target_ip = Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 0x42);
        let expected_port: u16 = 41234;

        let mut resp = Vec::new();
        resp.extend_from_slice(&STUN_BINDING_RESPONSE.to_be_bytes());
        resp.extend_from_slice(&24u16.to_be_bytes());
        resp.extend_from_slice(&STUN_MAGIC_COOKIE.to_be_bytes());
        resp.extend_from_slice(&tx_id);

        resp.extend_from_slice(&ATTR_XOR_MAPPED_ADDRESS.to_be_bytes());
        resp.extend_from_slice(&20u16.to_be_bytes());
        resp.push(0);
        resp.push(0x02);
        let xport = expected_port ^ ((STUN_MAGIC_COOKIE >> 16) as u16);
        resp.extend_from_slice(&xport.to_be_bytes());

        let mut mask = [0u8; 16];
        mask[0..4].copy_from_slice(&STUN_MAGIC_COOKIE.to_be_bytes());
        mask[4..16].copy_from_slice(&tx_id);
        let octets = target_ip.octets();
        for i in 0..16 {
            resp.push(octets[i] ^ mask[i]);
        }

        let parsed = parse_binding_response(&resp, &tx_id).expect("parse ipv6");
        assert_eq!(parsed, SocketAddr::new(IpAddr::V6(target_ip), expected_port));
    }

    #[test]
    fn physical_lan_ip_ranks_ahead_of_warp_and_vethernet() {
        let entries = vec![
            (
                "CloudflareWARP".to_string(),
                IpAddr::V4(Ipv4Addr::new(172, 16, 0, 2)),
            ),
            (
                "vEthernet (Default Switch)".to_string(),
                IpAddr::V4(Ipv4Addr::new(172, 25, 160, 1)),
            ),
            (
                "Ethernet".to_string(),
                IpAddr::V4(Ipv4Addr::new(192, 168, 0, 38)),
            ),
            (
                "WiFi".to_string(),
                IpAddr::V4(Ipv4Addr::new(192, 168, 0, 53)),
            ),
        ];
        let sorted = prioritize_ip_list(entries);
        assert_eq!(sorted, vec!["192.168.0.38", "192.168.0.53"]);
    }
}
