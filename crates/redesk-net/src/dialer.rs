use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

use chrono::Utc;
use redesk_core::protocol::{PairingPayload, DEFAULT_QUIC_PORT, PAIRING_PREFIX};
use thiserror::Error;
use tokio::time::timeout;

use crate::transport::QuicNode;

#[derive(Debug, Error)]
pub enum DialError {
    #[error("invalid target address or pairing code: {0}")]
    InvalidTarget(String),
    #[error("pairing code error: {0}")]
    Pairing(#[from] redesk_core::protocol::ProtocolError),
    #[error("QUIC connection failed: {0}")]
    Connect(String),
}

#[derive(Debug, Clone)]
pub struct ResolvedTarget {
    pub candidates: Vec<SocketAddr>,
    pub expected_peer_id: Option<String>,
    pub expected_public_key_b64: Option<String>,
    pub is_stun_pairing: bool,
}

pub fn parse_direct_socket_addr(input: &str, default_port: u16) -> Result<SocketAddr, DialError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(DialError::InvalidTarget("empty target".to_string()));
    }

    if let Ok(addr) = trimmed.parse::<SocketAddr>() {
        return Ok(addr);
    }

    if let Ok(ip) = trimmed.parse::<IpAddr>() {
        return Ok(SocketAddr::new(ip, default_port));
    }

    if let Some(stripped) = trimmed.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        if let Ok(ip) = stripped.parse::<IpAddr>() {
            return Ok(SocketAddr::new(ip, default_port));
        }
    }

    Err(DialError::InvalidTarget(trimmed.to_string()))
}

pub fn resolve_target(target: &str) -> Result<ResolvedTarget, DialError> {
    let trimmed = target.trim();
    if trimmed.starts_with(PAIRING_PREFIX) {
        let payload = PairingPayload::decode_verified(trimmed, Utc::now().timestamp())?;
        let mut candidates = Vec::new();
        for lan in &payload.lan_endpoints {
            if let Ok(addr) = parse_direct_socket_addr(lan, DEFAULT_QUIC_PORT) {
                candidates.push(addr);
            }
        }
        if let Some(pub_ep) = &payload.public_endpoint {
            if let Ok(addr) = parse_direct_socket_addr(pub_ep, DEFAULT_QUIC_PORT) {
                if !candidates.contains(&addr) {
                    candidates.push(addr);
                }
            }
        }
        if candidates.is_empty() {
            return Err(DialError::InvalidTarget(
                "pairing code contains no reachable endpoints".to_string(),
            ));
        }
        return Ok(ResolvedTarget {
            candidates,
            expected_peer_id: Some(payload.peer_id),
            expected_public_key_b64: Some(payload.public_key_b64),
            is_stun_pairing: true,
        });
    }

    let addr = parse_direct_socket_addr(trimmed, DEFAULT_QUIC_PORT)?;
    Ok(ResolvedTarget {
        candidates: vec![addr],
        expected_peer_id: None,
        expected_public_key_b64: None,
        is_stun_pairing: false,
    })
}

pub async fn dial_peer(
    node: &QuicNode,
    target: &str,
) -> Result<(quinn::Connection, ResolvedTarget), DialError> {
    let resolved = resolve_target(target)?;
    let mut last_err = String::from("no candidates");

    for &candidate in &resolved.candidates {
        if resolved.is_stun_pairing {
            node.send_hole_punch_burst(candidate, 5);
        }

        let connecting = match node.endpoint.connect(candidate, "redesk.p2p") {
            Ok(c) => c,
            Err(e) => {
                last_err = e.to_string();
                continue;
            }
        };

        match timeout(Duration::from_secs(6), connecting).await {
            Ok(Ok(conn)) => return Ok((conn, resolved)),
            Ok(Err(e)) => last_err = e.to_string(),
            Err(_) => last_err = format!("timeout dialing {}", candidate),
        }
    }

    Err(DialError::Connect(last_err))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{Ipv4Addr, Ipv6Addr};

    #[test]
    fn direct_ipv4_and_ipv6_parsing_works() {
        assert_eq!(
            parse_direct_socket_addr("192.168.1.20", 21118).unwrap(),
            SocketAddr::new(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 20)), 21118)
        );
        assert_eq!(
            parse_direct_socket_addr("192.168.1.20:30000", 21118).unwrap(),
            SocketAddr::new(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 20)), 30000)
        );
        assert_eq!(
            parse_direct_socket_addr("[::1]:21118", 21118).unwrap(),
            SocketAddr::new(IpAddr::V6(Ipv6Addr::LOCALHOST), 21118)
        );
        assert_eq!(
            parse_direct_socket_addr("::1", 21118).unwrap(),
            SocketAddr::new(IpAddr::V6(Ipv6Addr::LOCALHOST), 21118)
        );
    }
}
