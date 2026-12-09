use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use chrono::Utc;
use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;
use tracing::{debug, warn};

const SERVICE_TYPE: &str = "_redesk._udp.local.";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LanPeerDto {
    pub peer_id: String,
    pub display_name: String,
    pub fingerprint: String,
    pub addresses: Vec<String>,
    pub port: u16,
    pub discovered_at: String,
}

pub struct LanDiscoveryService {
    daemon: ServiceDaemon,
    peers: Arc<RwLock<HashMap<String, LanPeerDto>>>,
    updates_tx: broadcast::Sender<Vec<LanPeerDto>>,
    local_peer_id: String,
}

impl LanDiscoveryService {
    pub fn start(
        local_peer_id: &str,
        display_name: &str,
        fingerprint: &str,
        port: u16,
        primary_ip: &str,
    ) -> Result<Arc<Self>, mdns_sd::Error> {
        let daemon = ServiceDaemon::new()?;
        let host_label = format!("{}.local.", sanitize_instance_label(display_name));
        let instance = format!("{}-{}", sanitize_instance_label(display_name), &local_peer_id[..local_peer_id.len().min(8)]);
        let props = [
            ("id", local_peer_id),
            ("name", display_name),
            ("fp", fingerprint),
            ("ver", "1"),
        ];

        let service_info =
            ServiceInfo::new(SERVICE_TYPE, &instance, &host_label, primary_ip, port, &props[..])?
                .enable_addr_auto();

        daemon.register(service_info)?;
        let receiver = daemon.browse(SERVICE_TYPE)?;

        let peers = Arc::new(RwLock::new(HashMap::new()));
        let (updates_tx, _) = broadcast::channel(32);

        let svc = Arc::new(Self {
            daemon,
            peers: Arc::clone(&peers),
            updates_tx: updates_tx.clone(),
            local_peer_id: local_peer_id.to_string(),
        });

        let local_id = local_peer_id.to_string();
        std::thread::Builder::new()
            .name("redesk-mdns-browse".to_string())
            .spawn(move || {
                while let Ok(event) = receiver.recv() {
                    match event {
                        ServiceEvent::ServiceResolved(info) => {
                            let Some(peer_id) = info.get_property_val_str("id").map(|s| s.to_string()) else {
                                continue;
                            };
                            if peer_id == local_id {
                                continue;
                            }
                            let name = info
                                .get_property_val_str("name")
                                .unwrap_or(info.get_fullname())
                                .to_string();
                            let fp = info
                                .get_property_val_str("fp")
                                .unwrap_or_default()
                                .to_string();
                            let mut addr_pairs: Vec<(u8, String)> = info
                                .get_addresses()
                                .iter()
                                .copied()
                                .map(|ip| (crate::stun::rank_ip_addr_only(ip), ip.to_string()))
                                .collect();
                            addr_pairs.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
                            let addresses: Vec<String> =
                                addr_pairs.into_iter().map(|(_, s)| s).collect();
                            if addresses.is_empty() {
                                continue;
                            }

                            let dto = LanPeerDto {
                                peer_id: peer_id.clone(),
                                display_name: name,
                                fingerprint: fp,
                                addresses,
                                port: info.get_port(),
                                discovered_at: Utc::now().to_rfc3339(),
                            };
                            let mut map = peers.write().expect("lan peers write");
                            map.insert(peer_id, dto);
                            let snapshot: Vec<LanPeerDto> = map.values().cloned().collect();
                            let _ = updates_tx.send(snapshot);
                        }
                        ServiceEvent::ServiceRemoved(_ty, fullname) => {
                            debug!("mDNS peer removed: {}", fullname);
                            let mut map = peers.write().expect("lan peers write");
                            let before = map.len();
                            map.retain(|_, p| !fullname.contains(&p.display_name));
                            if map.len() != before {
                                let snapshot: Vec<LanPeerDto> = map.values().cloned().collect();
                                let _ = updates_tx.send(snapshot);
                            }
                        }
                        _ => {}
                    }
                }
            })
            .ok();

        Ok(svc)
    }

    pub fn snapshot(&self) -> Vec<LanPeerDto> {
        self.peers
            .read()
            .expect("lan peers read")
            .values()
            .filter(|p| p.peer_id != self.local_peer_id)
            .cloned()
            .collect()
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Vec<LanPeerDto>> {
        self.updates_tx.subscribe()
    }

    pub fn shutdown(&self) {
        if let Err(e) = self.daemon.shutdown() {
            warn!("mDNS shutdown notice: {}", e);
        }
    }
}

fn sanitize_instance_label(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '-' })
        .collect();
    let trimmed = cleaned.trim_matches('-');
    if trimmed.is_empty() {
        "ReDeskNode".to_string()
    } else {
        trimmed.chars().take(24).collect()
    }
}
