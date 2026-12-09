use std::future::Future;
use std::pin::Pin;

use rand::RngCore;
use redesk_core::identity::{decode_public_key_b64, format_fingerprint, verify_ed25519, LocalKeypair};
use redesk_core::permissions::PermissionTier;
use redesk_core::protocol::{ControlMessage, EncoderBackend, MonitorInfo};
use redesk_storage::vault::{StoredIdentity, Vault};
use thiserror::Error;

use crate::transport::{recv_json_frame, send_json_frame, PRIORITY_CONTROL};

#[derive(Debug, Error)]
pub enum AuthError {
    #[error("QUIC stream error: {0}")]
    Stream(#[from] std::io::Error),
    #[error("QUIC connection error: {0}")]
    Connection(#[from] quinn::ConnectionError),
    #[error("unexpected handshake message")]
    UnexpectedMessage,
    #[error("peer signature invalid")]
    InvalidSignature,
    #[error("peer key mismatch for pairing target")]
    KeyMismatch,
    #[error("connection declined: {0}")]
    Declined(String),
}

#[derive(Debug, Clone)]
pub struct ClientHandshakeSuccess {
    pub granted_tier: PermissionTier,
    pub host_peer_id: String,
    pub host_name: String,
    pub host_public_key_b64: String,
    pub monitors: Vec<MonitorInfo>,
    pub encoder: EncoderBackend,
}

#[derive(Debug, Clone)]
pub struct HostApprovalContext {
    pub peer_id: String,
    pub display_name: String,
    pub public_key_b64: String,
    pub fingerprint: String,
    pub remote_address: String,
    pub is_lan: bool,
    pub requested_tier: PermissionTier,
    pub pin_verified: bool,
}

#[derive(Debug, Clone)]
pub struct HostApprovalOutcome {
    pub accepted: bool,
    pub granted_tier: PermissionTier,
    pub remember_device: bool,
    pub reason: Option<String>,
}

pub fn build_auth_payload(
    peer_id: &str,
    display_name: &str,
    public_key_b64: &str,
    nonce: &[u8; 24],
    requested_tier: PermissionTier,
) -> Vec<u8> {
    format!(
        "RDK-AUTH-V1|{}|{}|{}|{}|{}",
        peer_id,
        display_name,
        public_key_b64,
        base64::Engine::encode(&base64::engine::general_purpose::STANDARD, nonce),
        requested_tier.as_db_str()
    )
    .into_bytes()
}

pub async fn perform_client_handshake(
    conn: &quinn::Connection,
    local_peer_id: &str,
    local_name: &str,
    keypair: &LocalKeypair,
    pin: Option<String>,
    requested_tier: PermissionTier,
    expected_host_pk_b64: Option<&str>,
) -> Result<(quinn::SendStream, quinn::RecvStream, ClientHandshakeSuccess), AuthError> {
    let (mut send, mut recv) = conn.open_bi().await?;
    let _ = send.set_priority(PRIORITY_CONTROL);

    let mut nonce = [0u8; 24];
    rand::rngs::OsRng.fill_bytes(&mut nonce);
    let pk_b64 = keypair.public_key_base64();
    let payload = build_auth_payload(local_peer_id, local_name, &pk_b64, &nonce, requested_tier);
    let signature = keypair.sign(&payload).to_vec();

    send_json_frame(
        &mut send,
        &ControlMessage::AuthHello {
            peer_id: local_peer_id.to_string(),
            display_name: local_name.to_string(),
            public_key_b64: pk_b64,
            nonce,
            signature,
            pin,
            requested_tier,
        },
    )
    .await?;

    let reply: ControlMessage = recv_json_frame(&mut recv).await?;
    match reply {
        ControlMessage::AuthResult {
            accepted,
            granted_tier,
            host_peer_id,
            host_name,
            host_public_key_b64,
            monitors,
            encoder,
            reason,
        } => {
            if let Some(expected) = expected_host_pk_b64 {
                if expected != host_public_key_b64 {
                    return Err(AuthError::KeyMismatch);
                }
            }
            if !accepted {
                return Err(AuthError::Declined(
                    reason.unwrap_or_else(|| "Host declined connection".to_string()),
                ));
            }
            Ok((
                send,
                recv,
                ClientHandshakeSuccess {
                    granted_tier,
                    host_peer_id,
                    host_name,
                    host_public_key_b64,
                    monitors,
                    encoder,
                },
            ))
        }
        _ => Err(AuthError::UnexpectedMessage),
    }
}

pub type ApprovalCallback = Box<
    dyn FnOnce(HostApprovalContext) -> Pin<Box<dyn Future<Output = HostApprovalOutcome> + Send>>
        + Send,
>;

pub async fn handle_host_handshake(
    conn: &quinn::Connection,
    vault: &Vault,
    host_identity: &StoredIdentity,
    monitors: Vec<MonitorInfo>,
    encoder: EncoderBackend,
    prompt_approval: ApprovalCallback,
) -> Result<(quinn::SendStream, quinn::RecvStream, HostApprovalContext, PermissionTier), AuthError>
{
    let (mut send, mut recv) = conn.accept_bi().await?;
    let _ = send.set_priority(PRIORITY_CONTROL);

    let msg: ControlMessage = recv_json_frame(&mut recv).await?;
    let ControlMessage::AuthHello {
        peer_id,
        display_name,
        public_key_b64,
        nonce,
        signature,
        pin,
        requested_tier,
    } = msg
    else {
        return Err(AuthError::UnexpectedMessage);
    };

    let pk_arr = decode_public_key_b64(&public_key_b64).map_err(|_| AuthError::InvalidSignature)?;
    let sig_arr: [u8; 64] = signature
        .try_into()
        .map_err(|_| AuthError::InvalidSignature)?;
    let signed_payload =
        build_auth_payload(&peer_id, &display_name, &public_key_b64, &nonce, requested_tier);
    verify_ed25519(&pk_arr, &signed_payload, &sig_arr).map_err(|_| AuthError::InvalidSignature)?;

    let fingerprint = format_fingerprint(&pk_arr);
    let remote_addr = conn.remote_address();
    let is_lan = match remote_addr.ip() {
        std::net::IpAddr::V4(v4) => v4.is_private() || v4.is_loopback(),
        std::net::IpAddr::V6(v6) => v6.is_loopback(),
    };

    let pin_verified = match pin.as_deref() {
        Some(p) if !p.is_empty() => vault.verify_host_pin(p).unwrap_or(false),
        _ => false,
    };

    let ctx = HostApprovalContext {
        peer_id: peer_id.clone(),
        display_name: display_name.clone(),
        public_key_b64: public_key_b64.clone(),
        fingerprint,
        remote_address: remote_addr.to_string(),
        is_lan,
        requested_tier,
        pin_verified,
    };

    // Fast-path 1: Trusted Device Memory with matching Ed25519 key
    let trusted_decision = vault
        .get_trusted_device(&peer_id)
        .ok()
        .flatten()
        .filter(|rec| rec.remember_permission && rec.public_key_b64 == public_key_b64);

    let outcome = if let Some(trusted) = trusted_decision {
        let _ = vault.upsert_trusted_device(
            &peer_id,
            &public_key_b64,
            &display_name,
            trusted.permission_tier,
            true,
        );
        HostApprovalOutcome {
            accepted: true,
            granted_tier: trusted.permission_tier,
            remember_device: true,
            reason: None,
        }
    } else if !host_identity.accept_incoming {
        HostApprovalOutcome {
            accepted: false,
            granted_tier: PermissionTier::ViewOnly,
            remember_device: false,
            reason: Some("Host is not accepting incoming connections".to_string()),
        }
    } else {
        prompt_approval(ctx.clone()).await
    };

    if outcome.accepted && outcome.remember_device {
        let _ = vault.upsert_trusted_device(
            &peer_id,
            &public_key_b64,
            &display_name,
            outcome.granted_tier,
            true,
        );
    }

    send_json_frame(
        &mut send,
        &ControlMessage::AuthResult {
            accepted: outcome.accepted,
            granted_tier: outcome.granted_tier,
            host_peer_id: host_identity.peer_id.clone(),
            host_name: host_identity.display_name.clone(),
            host_public_key_b64: host_identity.keypair.public_key_base64(),
            monitors,
            encoder,
            reason: outcome.reason.clone(),
        },
    )
    .await?;

    if !outcome.accepted {
        return Err(AuthError::Declined(
            outcome
                .reason
                .unwrap_or_else(|| "Declined by host".to_string()),
        ));
    }

    Ok((send, recv, ctx, outcome.granted_tier))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dialer::dial_peer;
    use redesk_core::protocol::DEFAULT_QUIC_PORT;

    #[tokio::test]
    async fn loopback_quic_ed25519_handshake_and_trusted_device_fast_path() {
        let host_vault = Vault::open_in_memory().expect("host vault");
        let host_id = host_vault
            .get_or_create_identity("HOST-NODE", DEFAULT_QUIC_PORT)
            .expect("host id");

        let host_node = crate::transport::QuicNode::bind_port(0).expect("bind host");
        let host_addr = host_node.local_addr;

        let client_kp = LocalKeypair::generate();
        let client_node = crate::transport::QuicNode::bind_port(0).expect("bind client");

        let (done_tx, done_rx) = tokio::sync::oneshot::channel::<()>();
        let host_id_clone = host_id.clone();
        let server_task = tokio::spawn(async move {
            let incoming = host_node.endpoint.accept().await.expect("incoming");
            let conn = incoming.await.expect("accept conn");
            let (_s, _r, ctx, tier) = handle_host_handshake(
                &conn,
                &host_vault,
                &host_id_clone,
                vec![],
                EncoderBackend::DirtyTiles,
                Box::new(|ctx| {
                    Box::pin(async move {
                        HostApprovalOutcome {
                            accepted: true,
                            granted_tier: PermissionTier::ViewAndFileOnly,
                            remember_device: true,
                            reason: Some(format!("approved {}", ctx.display_name)),
                        }
                    })
                }),
            )
            .await
            .expect("host handshake");
            assert_eq!(tier, PermissionTier::ViewAndFileOnly);
            assert_eq!(ctx.peer_id, "client-01");
            // Verify trusted device persisted
            let saved = host_vault
                .get_trusted_device("client-01")
                .expect("query")
                .expect("trusted saved");
            assert_eq!(saved.permission_tier, PermissionTier::ViewAndFileOnly);
            let _ = done_rx.await;
        });

        let target = format!("127.0.0.1:{}", host_addr.port());
        let (conn, _) = dial_peer(&client_node, &target).await.expect("dial");
        let (_cs, _cr, ok) = perform_client_handshake(
            &conn,
            "client-01",
            "CLIENT-LAPTOP",
            &client_kp,
            None,
            PermissionTier::FullAccess,
            None,
        )
        .await
        .expect("client handshake");

        assert_eq!(ok.granted_tier, PermissionTier::ViewAndFileOnly);
        assert_eq!(ok.host_peer_id, host_id.peer_id);
        let _ = done_tx.send(());
        server_task.await.expect("server join");
    }
}
