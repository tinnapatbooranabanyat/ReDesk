use std::collections::HashMap;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use redesk_capture::display::enumerate_monitors;
use redesk_capture::dxgi::{CaptureError, CaptureOutcome, DxgiDuplicator};
use redesk_capture::encoder::VideoEncoderPipeline;
use redesk_capture::input::InputInjector;
use redesk_core::permissions::PermissionTier;
use redesk_core::protocol::{
    ControlMessage, EncoderBackend, InputEvent, MonitorInfo, StreamQualityConfig, VideoFrameHeader,
    DEFAULT_QUIC_PORT,
};
use redesk_net::auth::{
    handle_host_handshake, perform_client_handshake, HostApprovalOutcome,
};
use redesk_net::dialer::dial_peer;
use redesk_net::discovery::LanDiscoveryService;
use redesk_net::file_transfer::{
    client_create_dir, client_download_file, client_list_dir, client_list_drives,
    client_upload_file, handle_host_file_stream, FileTransferProgressDto,
};
use redesk_net::stun::{gather_lan_ips, generate_pairing_code, query_stun_on_socket};
use redesk_net::transport::{
    recv_json_frame, send_json_frame, QuicNode, PRIORITY_INPUT, PRIORITY_VIDEO,
};
use redesk_storage::vault::{StoredIdentity, Vault};
use serde::{Deserialize, Serialize};
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::{AppHandle, Emitter, Runtime};
use tokio::sync::{mpsc, oneshot, watch, Mutex as AsyncMutex};
use tokio_util::sync::CancellationToken;
use tracing::{info, warn};
use uuid::Uuid;

use crate::tray::show_main_window;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IncomingConnectionRequestDto {
    pub request_id: String,
    pub peer_id: String,
    pub display_name: String,
    pub fingerprint: String,
    pub remote_address: String,
    pub is_lan: bool,
    pub requested_tier: PermissionTier,
    pub pin_verified: bool,
    pub timeout_seconds: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionTelemetryDto {
    pub session_id: String,
    pub role: String,
    pub peer_id: String,
    pub peer_name: String,
    pub endpoint: String,
    pub permission_tier: PermissionTier,
    pub monitor: MonitorInfo,
    pub quality: StreamQualityConfig,
    pub encoder_backend: EncoderBackend,
    pub actual_fps: u32,
    pub rtt_ms: u32,
    pub bitrate_kbps: u32,
}

pub struct ActiveViewerSession {
    pub telemetry: SessionTelemetryDto,
    pub conn: quinn::Connection,
    pub control_send: Arc<AsyncMutex<quinn::SendStream>>,
    pub input_send: Arc<AsyncMutex<Option<quinn::SendStream>>>,
    pub history_id: String,
    pub cancel: CancellationToken,
}

pub struct NetworkCoordinator {
    pub vault: Arc<Vault>,
    pub identity: Mutex<StoredIdentity>,
    pub node: Arc<QuicNode>,
    pub mdns: Mutex<Option<Arc<LanDiscoveryService>>>,
    pub lan_ips: Mutex<Vec<String>>,
    pub public_endpoint: Mutex<Option<SocketAddr>>,
    pub pairing_code: Mutex<String>,
    pub pending_approvals: Arc<Mutex<HashMap<String, oneshot::Sender<HostApprovalOutcome>>>>,
    pub viewer_session: Arc<AsyncMutex<Option<ActiveViewerSession>>>,
    pub video_channel: Arc<Mutex<Option<Channel<InvokeResponseBody>>>>,
    pub active_transfers: Arc<Mutex<HashMap<String, CancellationToken>>>,
}

impl NetworkCoordinator {
    pub fn initialize<R: Runtime>(
        app: AppHandle<R>,
        vault: Arc<Vault>,
        identity: StoredIdentity,
    ) -> Arc<Self> {
        let settings = vault.get_settings().unwrap_or_default();
        let preferred_port = if settings.quic_port > 0 {
            settings.quic_port
        } else {
            identity.quic_port.max(DEFAULT_QUIC_PORT)
        };

        let std_sock = UdpSocket::bind(SocketAddr::V4(SocketAddrV4::new(
            Ipv4Addr::UNSPECIFIED,
            preferred_port,
        )))
        .or_else(|_| UdpSocket::bind(SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0))))
        .expect("bind local UDP socket");

        let public_ep = query_stun_on_socket(
            &std_sock,
            &settings.stun_servers,
            Duration::from_millis(500),
        )
        .ok();
        let node = Arc::new(
            tauri::async_runtime::block_on(async { QuicNode::bind_with_socket(std_sock) })
                .expect("start QUIC endpoint"),
        );
        let bound_port = node.local_addr.port();
        let _ = vault.set_identity_port(bound_port);

        let lan_ips = gather_lan_ips();
        let primary_ip = lan_ips
            .first()
            .cloned()
            .unwrap_or_else(|| "127.0.0.1".to_string());

        let pairing_code = generate_pairing_code(
            &identity.peer_id,
            &identity.display_name,
            &identity.keypair,
            bound_port,
            &lan_ips,
            public_ep,
            3600,
        )
        .unwrap_or_else(|_| "RDK1-OFFLINE".to_string());

        let mdns = if settings.enable_mdns {
            LanDiscoveryService::start(
                &identity.peer_id,
                &identity.display_name,
                &identity.keypair.fingerprint(),
                bound_port,
                &primary_ip,
            )
            .ok()
        } else {
            None
        };

        let mut stored = identity;
        stored.quic_port = bound_port;

        let coord = Arc::new(Self {
            vault,
            identity: Mutex::new(stored),
            node,
            mdns: Mutex::new(mdns),
            lan_ips: Mutex::new(lan_ips),
            public_endpoint: Mutex::new(public_ep),
            pairing_code: Mutex::new(pairing_code),
            pending_approvals: Arc::new(Mutex::new(HashMap::new())),
            viewer_session: Arc::new(AsyncMutex::new(None)),
            video_channel: Arc::new(Mutex::new(None)),
            active_transfers: Arc::new(Mutex::new(HashMap::new())),
        });

        coord.spawn_mdns_bridge(app.clone());
        coord.spawn_host_accept_loop(app);
        coord
    }

    pub fn refresh_pairing_code(&self) -> String {
        let lan_ips = gather_lan_ips();
        *self.lan_ips.lock().expect("lan lock") = lan_ips.clone();
        let id = self.identity.lock().expect("id lock").clone();
        let pub_ep = *self.public_endpoint.lock().expect("pub lock");
        let code = generate_pairing_code(
            &id.peer_id,
            &id.display_name,
            &id.keypair,
            self.node.local_addr.port(),
            &lan_ips,
            pub_ep,
            3600,
        )
        .unwrap_or_else(|_| "RDK1-UNAVAILABLE".to_string());
        *self.pairing_code.lock().expect("pairing lock") = code.clone();
        code
    }

    fn spawn_mdns_bridge<R: Runtime>(&self, app: AppHandle<R>) {
        let maybe_mdns = self.mdns.lock().expect("mdns lock").clone();
        if let Some(svc) = maybe_mdns {
            let mut rx = svc.subscribe();
            tauri::async_runtime::spawn(async move {
                while let Ok(peers) = rx.recv().await {
                    let _ = app.emit("lan-peers-updated", peers);
                }
            });
        }
    }

    fn spawn_host_accept_loop<R: Runtime>(self: &Arc<Self>, app: AppHandle<R>) {
        let coord = Arc::clone(self);
        tauri::async_runtime::spawn(async move {
            while let Some(incoming) = coord.node.endpoint.accept().await {
                let conn = match incoming.await {
                    Ok(c) => c,
                    Err(e) => {
                        warn!("incoming QUIC handshake failed: {}", e);
                        continue;
                    }
                };
                let c = Arc::clone(&coord);
                let app_handle = app.clone();
                tauri::async_runtime::spawn(async move {
                    c.handle_incoming_peer(app_handle, conn).await;
                });
            }
        });
    }

    async fn handle_incoming_peer<R: Runtime>(self: Arc<Self>, app: AppHandle<R>, conn: quinn::Connection) {
        let host_identity = self.identity.lock().expect("id lock").clone();
        let monitors = enumerate_monitors();
        let encoder = redesk_capture::encoder::probe_hardware_encoder();
        let pending_map = Arc::clone(&self.pending_approvals);
        let app_clone = app.clone();

        let handshake_res = handle_host_handshake(
            &conn,
            &self.vault,
            &host_identity,
            monitors.clone(),
            encoder,
            Box::new(move |ctx| {
                Box::pin(async move {
                    let request_id = Uuid::new_v4().to_string();
                    let (tx, rx) = oneshot::channel();
                    pending_map
                        .lock()
                        .expect("pending lock")
                        .insert(request_id.clone(), tx);

                    let dto = IncomingConnectionRequestDto {
                        request_id: request_id.clone(),
                        peer_id: ctx.peer_id,
                        display_name: ctx.display_name,
                        fingerprint: ctx.fingerprint,
                        remote_address: ctx.remote_address,
                        is_lan: ctx.is_lan,
                        requested_tier: ctx.requested_tier,
                        pin_verified: ctx.pin_verified,
                        timeout_seconds: 45,
                    };
                    let _ = app_clone.emit("incoming-connection-request", dto);
                    show_main_window(&app_clone);

                    match tokio::time::timeout(Duration::from_secs(45), rx).await {
                        Ok(Ok(decision)) => decision,
                        _ => {
                            pending_map.lock().expect("pending lock").remove(&request_id);
                            HostApprovalOutcome {
                                accepted: false,
                                granted_tier: PermissionTier::ViewOnly,
                                remember_device: false,
                                reason: Some("Approval request timed out".to_string()),
                            }
                        }
                    }
                })
            }),
        )
        .await;

        let (ctrl_send, mut ctrl_recv, ctx, granted_tier) = match handshake_res {
            Ok(v) => v,
            Err(e) => {
                info!("incoming peer ended during auth: {}", e);
                return;
            }
        };

        let history_id = self
            .vault
            .record_session_start(
                &ctx.peer_id,
                &ctx.display_name,
                "incoming",
                &ctx.remote_address,
                granted_tier,
            )
            .unwrap_or_default();

        let session_cancel = CancellationToken::new();
        let initial_quality = StreamQualityConfig::default();
        let (quality_tx, quality_rx) = watch::channel(initial_quality.clone());

        // 1. Video streaming task (if View allowed)
        if granted_tier.allows_view() {
            let video_conn = conn.clone();
            let cancel_video = session_cancel.clone();
            let mon_list = monitors.clone();
            tauri::async_runtime::spawn(async move {
                run_host_video_stream(video_conn, mon_list, quality_rx, cancel_video).await;
            });
        }

        // 2. Remote Input uni-stream task (persistent stream, strictly checked against granted_tier)
        let input_conn = conn.clone();
        let cancel_input = session_cancel.clone();
        let input_monitors = monitors.clone();
        let quality_rx_input = quality_tx.subscribe();
        tauri::async_runtime::spawn(async move {
            while !cancel_input.is_cancelled() {
                let Ok(mut recv) = tokio::select! (
                    _ = cancel_input.cancelled() => break,
                    res = input_conn.accept_uni() => res,
                ) else {
                    break;
                };
                while !cancel_input.is_cancelled() {
                    let Ok(ev) = tokio::select! (
                        _ = cancel_input.cancelled() => break,
                        res = recv_json_frame::<InputEvent>(&mut recv) => res,
                    ) else {
                        break;
                    };
                    let q = quality_rx_input.borrow().clone();
                    let mon = input_monitors
                        .get(q.monitor_index as usize)
                        .or_else(|| input_monitors.first())
                        .cloned();
                    if let Some(m) = mon {
                        let _ = InputInjector::inject(&ev, &m, granted_tier);
                    }
                }
            }
        });

        // 3. Low-priority P2P File Transfer bi-stream accept loop
        let file_conn = conn.clone();
        let cancel_files = session_cancel.clone();
        tauri::async_runtime::spawn(async move {
            while !cancel_files.is_cancelled() {
                let Ok((send, recv)) = tokio::select! (
                    _ = cancel_files.cancelled() => break,
                    res = file_conn.accept_bi() => res,
                ) else {
                    break;
                };
                tauri::async_runtime::spawn(async move {
                    let _ = handle_host_file_stream(send, recv, granted_tier).await;
                });
            }
        });

        let host_ctrl_send = Arc::new(AsyncMutex::new(ctrl_send));

        // 3.5 Real-time Win32 cursor shape sync loop
        if granted_tier.allows_view() {
            let cursor_send = Arc::clone(&host_ctrl_send);
            let cancel_cursor = session_cancel.clone();
            tauri::async_runtime::spawn(async move {
                let mut ticker = tokio::time::interval(Duration::from_millis(25));
                let mut last_cursor = String::new();
                while !cancel_cursor.is_cancelled() {
                    tokio::select! {
                        _ = cancel_cursor.cancelled() => break,
                        _ = ticker.tick() => {
                            let current = redesk_capture::cursor::detect_cursor_css_name();
                            if current != last_cursor {
                                last_cursor = current.to_string();
                                let mut s = cursor_send.lock().await;
                                if send_json_frame(
                                    &mut s,
                                    &ControlMessage::CursorShape {
                                        cursor: last_cursor.clone(),
                                    },
                                )
                                .await
                                .is_err()
                                {
                                    break;
                                }
                            }
                        }
                    }
                }
            });
        }

        // 4. Control bi-stream loop
        while !session_cancel.is_cancelled() {
            match recv_json_frame::<ControlMessage>(&mut ctrl_recv).await {
                Ok(ControlMessage::UpdateQuality { quality }) => {
                    let _ = quality_tx.send(quality);
                }
                Ok(ControlMessage::Ping { sent_ms }) => {
                    let mut s = host_ctrl_send.lock().await;
                    let _ = send_json_frame(&mut s, &ControlMessage::Pong { sent_ms }).await;
                }
                Ok(ControlMessage::Disconnect { .. }) | Err(_) => break,
                Ok(_) => {}
            }
        }

        session_cancel.cancel();
        let _ = self.vault.finish_session(&history_id, 0, "completed");
    }

    pub fn submit_approval_decision(
        &self,
        request_id: &str,
        accepted: bool,
        permission_tier: PermissionTier,
        remember_device: bool,
    ) -> Result<(), String> {
        let sender = self
            .pending_approvals
            .lock()
            .expect("pending lock")
            .remove(request_id)
            .ok_or_else(|| "approval request not found or expired".to_string())?;

        sender
            .send(HostApprovalOutcome {
                accepted,
                granted_tier: permission_tier,
                remember_device,
                reason: if accepted {
                    None
                } else {
                    Some("Connection declined by user".to_string())
                },
            })
            .map_err(|_| "approval receiver closed".to_string())
    }

    pub async fn connect_peer<R: Runtime>(
        self: &Arc<Self>,
        app: AppHandle<R>,
        target: &str,
        pin: Option<String>,
        requested_tier: PermissionTier,
    ) -> Result<SessionTelemetryDto, String> {
        self.disconnect_viewer().await;

        let (conn, resolved) = dial_peer(&self.node, target)
            .await
            .map_err(|e| e.to_string())?;
        let local_id = self.identity.lock().expect("id lock").clone();

        let (ctrl_send, mut ctrl_recv, ok) = perform_client_handshake(
            &conn,
            &local_id.peer_id,
            &local_id.display_name,
            &local_id.keypair,
            pin,
            requested_tier,
            resolved.expected_public_key_b64.as_deref(),
        )
        .await
        .map_err(|e| e.to_string())?;

        let primary_monitor = ok
            .monitors
            .iter()
            .find(|m| m.is_primary)
            .or_else(|| ok.monitors.first())
            .cloned()
            .unwrap_or(MonitorInfo {
                index: 0,
                name: "DISPLAY1".to_string(),
                width: 1920,
                height: 1080,
                refresh_rate_hz: 60,
                origin_x: 0,
                origin_y: 0,
                is_primary: true,
            });

        let session_id = Uuid::new_v4().to_string();
        let endpoint_str = conn.remote_address().to_string();
        let history_id = self
            .vault
            .record_session_start(
                &ok.host_peer_id,
                &ok.host_name,
                "outgoing",
                &endpoint_str,
                ok.granted_tier,
            )
            .unwrap_or_default();

        let _ = self.vault.touch_favorite_last_seen(&ok.host_peer_id);

        let initial_quality = StreamQualityConfig {
            monitor_index: primary_monitor.index,
            ..StreamQualityConfig::default()
        };

        let telemetry = SessionTelemetryDto {
            session_id: session_id.clone(),
            role: "viewer".to_string(),
            peer_id: ok.host_peer_id.clone(),
            peer_name: ok.host_name.clone(),
            endpoint: endpoint_str,
            permission_tier: ok.granted_tier,
            monitor: primary_monitor.clone(),
            quality: initial_quality,
            encoder_backend: ok.encoder,
            actual_fps: 0,
            rtt_ms: 1,
            bitrate_kbps: 0,
        };

        let ctrl_send_arc = Arc::new(AsyncMutex::new(ctrl_send));
        let initial_input_send = match conn.open_uni().await {
            Ok(s) => {
                let _ = s.set_priority(PRIORITY_INPUT);
                Some(s)
            }
            Err(_) => None,
        };
        let input_send_arc = Arc::new(AsyncMutex::new(initial_input_send));
        let cancel = CancellationToken::new();

        *self.viewer_session.lock().await = Some(ActiveViewerSession {
            telemetry: telemetry.clone(),
            conn: conn.clone(),
            control_send: Arc::clone(&ctrl_send_arc),
            input_send: Arc::clone(&input_send_arc),
            history_id,
            cancel: cancel.clone(),
        });

        // Video frame receiver task (reads persistent uni-stream continuously + Raw binary IPC)
        let video_conn = conn.clone();
        let video_chan = Arc::clone(&self.video_channel);
        let viewer_ref = Arc::clone(&self.viewer_session);
        let app_vid = app.clone();
        let cancel_vid = cancel.clone();
        tauri::async_runtime::spawn(async move {
            let mut frames_in_window = 0u32;
            let mut bytes_in_window = 0u64;
            let mut window_start = Instant::now();

            while !cancel_vid.is_cancelled() {
                let Ok(mut recv) = tokio::select! (
                    _ = cancel_vid.cancelled() => break,
                    res = video_conn.accept_uni() => res,
                ) else {
                    break;
                };

                while !cancel_vid.is_cancelled() {
                    let mut len_buf = [0u8; 4];
                    if recv.read_exact(&mut len_buf).await.is_err() {
                        break;
                    }
                    let hdr_len = u32::from_be_bytes(len_buf) as usize;
                    if hdr_len > 65536 {
                        break;
                    }
                    let mut hdr_bytes = vec![0u8; hdr_len];
                    if recv.read_exact(&mut hdr_bytes).await.is_err() {
                        break;
                    }
                    let Ok(hdr) = serde_json::from_slice::<VideoFrameHeader>(&hdr_bytes) else {
                        break;
                    };
                    let mut payload = vec![0u8; hdr.payload_len as usize];
                    if recv.read_exact(&mut payload).await.is_err() {
                        break;
                    }

                    frames_in_window += 1;
                    bytes_in_window += payload.len() as u64;

                    if let Some(ch) = video_chan.lock().expect("chan lock").as_ref() {
                        let mut packed = Vec::with_capacity(4 + hdr_bytes.len() + payload.len());
                        packed.extend_from_slice(&(hdr_bytes.len() as u32).to_le_bytes());
                        packed.extend_from_slice(&hdr_bytes);
                        packed.extend_from_slice(&payload);
                        let _ = ch.send(InvokeResponseBody::Raw(packed));
                    }

                    if window_start.elapsed() >= Duration::from_secs(1) {
                        let elapsed_s = window_start.elapsed().as_secs_f64().max(0.1);
                        let fps = (frames_in_window as f64 / elapsed_s).round() as u32;
                        let kbps = ((bytes_in_window as f64 * 8.0) / elapsed_s / 1000.0).round() as u32;
                        frames_in_window = 0;
                        bytes_in_window = 0;
                        window_start = Instant::now();

                        if let Some(active) = viewer_ref.lock().await.as_mut() {
                            active.telemetry.actual_fps = fps;
                            active.telemetry.bitrate_kbps = kbps;
                            let _ = app_vid.emit("session-telemetry", active.telemetry.clone());
                        }
                    }
                }
            }
        });

        // RTT ping + control reader task
        let ping_send = Arc::clone(&ctrl_send_arc);
        let viewer_ref_ctrl = Arc::clone(&self.viewer_session);
        let app_ctrl = app.clone();
        let cancel_ctrl = cancel.clone();
        tauri::async_runtime::spawn(async move {
            let mut ticker = tokio::time::interval(Duration::from_secs(2));
            loop {
                tokio::select! {
                    _ = cancel_ctrl.cancelled() => break,
                    _ = ticker.tick() => {
                        let now_ms = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
                        let mut s = ping_send.lock().await;
                        if send_json_frame(&mut s, &ControlMessage::Ping { sent_ms: now_ms }).await.is_err() {
                            break;
                        }
                    }
                    msg = recv_json_frame::<ControlMessage>(&mut ctrl_recv) => {
                        match msg {
                            Ok(ControlMessage::Pong { sent_ms }) => {
                                let now_ms = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
                                let rtt = now_ms.saturating_sub(sent_ms) as u32;
                                if let Some(active) = viewer_ref_ctrl.lock().await.as_mut() {
                                    active.telemetry.rtt_ms = rtt.max(1);
                                    let _ = app_ctrl.emit("session-telemetry", active.telemetry.clone());
                                }
                            }
                            Ok(ControlMessage::CursorShape { cursor }) => {
                                let _ = app_ctrl.emit("remote-cursor-shape", cursor);
                            }
                            Ok(ControlMessage::Disconnect { .. }) | Err(_) => break,
                            _ => {}
                        }
                    }
                }
            }
        });

        let _ = app.emit("session-telemetry", Some(telemetry.clone()));
        Ok(telemetry)
    }

    pub async fn disconnect_viewer(&self) {
        let removed = self.viewer_session.lock().await.take();
        if let Some(active) = removed {
            {
                let mut s = active.control_send.lock().await;
                let _ = send_json_frame(
                    &mut s,
                    &ControlMessage::Disconnect {
                        reason: "User disconnected".to_string(),
                    },
                )
                .await;
            }
            active.cancel.cancel();
            active.conn.close(0u32.into(), b"bye");
            let _ = self.vault.finish_session(&active.history_id, 0, "completed");
        }
    }

    pub async fn update_viewer_quality(&self, quality: StreamQualityConfig) -> Result<(), String> {
        let mut guard = self.viewer_session.lock().await;
        let active = guard
            .as_mut()
            .ok_or_else(|| "no active remote session".to_string())?;
        active.telemetry.quality = quality.clone();
        let mut s = active.control_send.lock().await;
        send_json_frame(&mut s, &ControlMessage::UpdateQuality { quality })
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn send_viewer_input(&self, input: InputEvent) -> Result<(), String> {
        let (conn, input_send_arc) = {
            let guard = self.viewer_session.lock().await;
            let active = guard
                .as_ref()
                .ok_or_else(|| "no active remote session".to_string())?;
            if !active.telemetry.permission_tier.allows_input() {
                return Err("input blocked by permission tier".to_string());
            }
            (active.conn.clone(), Arc::clone(&active.input_send))
        };

        let mut stream_guard = input_send_arc.lock().await;
        if stream_guard.is_none() {
            let s = conn.open_uni().await.map_err(|e| e.to_string())?;
            let _ = s.set_priority(PRIORITY_INPUT);
            *stream_guard = Some(s);
        }

        if let Some(send) = stream_guard.as_mut() {
            if send_json_frame(send, &input).await.is_ok() {
                return Ok(());
            }
        }

        // Reopen persistent input stream once if reset
        let mut s = conn.open_uni().await.map_err(|e| e.to_string())?;
        let _ = s.set_priority(PRIORITY_INPUT);
        send_json_frame(&mut s, &input)
            .await
            .map_err(|e| e.to_string())?;
        *stream_guard = Some(s);
        Ok(())
    }

    pub async fn remote_list_drives(&self) -> Result<Vec<redesk_core::protocol::DriveInfo>, String> {
        let conn = {
            let guard = self.viewer_session.lock().await;
            guard
                .as_ref()
                .ok_or_else(|| "no active session".to_string())?
                .conn
                .clone()
        };
        client_list_drives(&conn).await.map_err(|e| e.to_string())
    }

    pub async fn remote_list_dir(
        &self,
        path: &str,
    ) -> Result<Vec<redesk_core::protocol::FileEntry>, String> {
        let conn = {
            let guard = self.viewer_session.lock().await;
            guard
                .as_ref()
                .ok_or_else(|| "no active session".to_string())?
                .conn
                .clone()
        };
        client_list_dir(&conn, path)
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn remote_create_dir(&self, path: &str) -> Result<(), String> {
        let conn = {
            let guard = self.viewer_session.lock().await;
            guard
                .as_ref()
                .ok_or_else(|| "no active session".to_string())?
                .conn
                .clone()
        };
        client_create_dir(&conn, path)
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn start_upload<R: Runtime>(
        &self,
        app: AppHandle<R>,
        local_path: String,
        remote_dir: String,
    ) -> Result<String, String> {
        let conn = {
            let guard = self.viewer_session.lock().await;
            let active = guard
                .as_ref()
                .ok_or_else(|| "no active session".to_string())?;
            if !active.telemetry.permission_tier.allows_file_transfer() {
                return Err("file transfer denied by permission tier".to_string());
            }
            active.conn.clone()
        };

        let transfer_id = Uuid::new_v4().to_string();
        let cancel = CancellationToken::new();
        self.active_transfers
            .lock()
            .expect("transfers lock")
            .insert(transfer_id.clone(), cancel.clone());

        let tid = transfer_id.clone();
        let transfers_map = Arc::clone(&self.active_transfers);
        tauri::async_runtime::spawn(async move {
            let app_emit = app.clone();
            let res = client_upload_file(
                &conn,
                tid.clone(),
                PathBuf::from(&local_path).as_path(),
                &remote_dir,
                cancel,
                move |progress| {
                    let _ = app_emit.emit("file-transfer-progress", progress);
                },
            )
            .await;

            transfers_map.lock().expect("transfers lock").remove(&tid);
            if let Err(err) = res {
                let status = if matches!(err, redesk_net::file_transfer::FileTransferError::Cancelled) {
                    "cancelled"
                } else {
                    "failed"
                };
                let _ = app.emit(
                    "file-transfer-progress",
                    FileTransferProgressDto {
                        transfer_id: tid,
                        file_name: PathBuf::from(&local_path)
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_default(),
                        source_path: local_path,
                        destination_path: remote_dir,
                        direction: "upload".to_string(),
                        bytes_done: 0,
                        total_bytes: 0,
                        speed_bps: 0,
                        status: status.to_string(),
                        blake3_verified: false,
                        error: Some(err.to_string()),
                    },
                );
            }
        });

        Ok(transfer_id)
    }

    pub async fn start_download<R: Runtime>(
        &self,
        app: AppHandle<R>,
        remote_path: String,
        local_dir: String,
    ) -> Result<String, String> {
        let conn = {
            let guard = self.viewer_session.lock().await;
            let active = guard
                .as_ref()
                .ok_or_else(|| "no active session".to_string())?;
            if !active.telemetry.permission_tier.allows_file_transfer() {
                return Err("file transfer denied by permission tier".to_string());
            }
            active.conn.clone()
        };

        let transfer_id = Uuid::new_v4().to_string();
        let cancel = CancellationToken::new();
        self.active_transfers
            .lock()
            .expect("transfers lock")
            .insert(transfer_id.clone(), cancel.clone());

        let tid = transfer_id.clone();
        let transfers_map = Arc::clone(&self.active_transfers);
        tauri::async_runtime::spawn(async move {
            let app_emit = app.clone();
            let res = client_download_file(
                &conn,
                tid.clone(),
                &remote_path,
                PathBuf::from(&local_dir).as_path(),
                cancel,
                move |progress| {
                    let _ = app_emit.emit("file-transfer-progress", progress);
                },
            )
            .await;

            transfers_map.lock().expect("transfers lock").remove(&tid);
            if let Err(err) = res {
                let status = if matches!(err, redesk_net::file_transfer::FileTransferError::Cancelled) {
                    "cancelled"
                } else {
                    "failed"
                };
                let _ = app.emit(
                    "file-transfer-progress",
                    FileTransferProgressDto {
                        transfer_id: tid,
                        file_name: PathBuf::from(&remote_path)
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_default(),
                        source_path: remote_path,
                        destination_path: local_dir,
                        direction: "download".to_string(),
                        bytes_done: 0,
                        total_bytes: 0,
                        speed_bps: 0,
                        status: status.to_string(),
                        blake3_verified: false,
                        error: Some(err.to_string()),
                    },
                );
            }
        });

        Ok(transfer_id)
    }

    pub fn cancel_transfer(&self, transfer_id: &str) {
        if let Some(tok) = self
            .active_transfers
            .lock()
            .expect("transfers lock")
            .remove(transfer_id)
        {
            tok.cancel();
        }
    }
}

async fn run_host_video_stream(
    conn: quinn::Connection,
    monitors: Vec<MonitorInfo>,
    mut quality_rx: watch::Receiver<StreamQualityConfig>,
    cancel: CancellationToken,
) {
    let (tx, mut rx) = mpsc::channel::<(VideoFrameHeader, Vec<u8>)>(2);
    let cancel_cap = cancel.clone();

    let cap_handle = tokio::task::spawn_blocking(move || {
        let mut active_q = quality_rx.borrow().clone();
        let mut mon = monitors
            .get(active_q.monitor_index as usize)
            .or_else(|| monitors.first())
            .cloned()
            .unwrap_or(MonitorInfo {
                index: 0,
                name: "DISPLAY1".into(),
                width: 1920,
                height: 1080,
                refresh_rate_hz: 60,
                origin_x: 0,
                origin_y: 0,
                is_primary: true,
            });
        let mut duplicator = DxgiDuplicator::new(mon.index).ok();
        let mut encoder = VideoEncoderPipeline::new(active_q.clone(), mon.refresh_rate_hz);

        while !cancel_cap.is_cancelled() {
            if quality_rx.has_changed().unwrap_or(false) {
                let next_q = quality_rx.borrow_and_update().clone();
                if next_q.monitor_index != active_q.monitor_index {
                    mon = monitors
                        .get(next_q.monitor_index as usize)
                        .or_else(|| monitors.first())
                        .cloned()
                        .unwrap_or(mon);
                    duplicator = DxgiDuplicator::new(mon.index).ok();
                }
                active_q = next_q.clone();
                encoder.update_quality(next_q, mon.refresh_rate_hz);
            }

            if let Some(wait) = encoder.should_pace_wait() {
                std::thread::sleep(wait.min(Duration::from_millis(4)));
                continue;
            }

            let Some(dup) = duplicator.as_mut() else {
                std::thread::sleep(Duration::from_millis(250));
                duplicator = DxgiDuplicator::new(mon.index).ok();
                continue;
            };

            match dup.acquire_frame(8, active_q.resolution_scale) {
                Ok(CaptureOutcome::Unchanged) => continue,
                Ok(CaptureOutcome::Frame(frame)) => {
                    let pkt = encoder.encode_frame(&frame);
                    let _ = tx.try_send((pkt.header, pkt.payload));
                }
                Err(CaptureError::AccessLost) => {
                    let _ = dup.reinitialize();
                }
                Err(_) => {
                    std::thread::sleep(Duration::from_millis(50));
                }
            }
        }
    });

    if let Ok(mut send) = conn.open_uni().await {
        let _ = send.set_priority(PRIORITY_VIDEO);
        while !cancel.is_cancelled() {
            let pkt = tokio::select! {
                _ = cancel.cancelled() => break,
                item = rx.recv() => match item {
                    Some(v) => v,
                    None => break,
                }
            };

            let Ok(hdr_bytes) = serde_json::to_vec(&pkt.0) else {
                continue;
            };
            if send
                .write_all(&(hdr_bytes.len() as u32).to_be_bytes())
                .await
                .is_err()
            {
                break;
            }
            if send.write_all(&hdr_bytes).await.is_err() {
                break;
            }
            if send.write_all(&pkt.1).await.is_err() {
                break;
            }
        }
        let _ = send.finish();
    }

    let _ = cap_handle.await;
}
