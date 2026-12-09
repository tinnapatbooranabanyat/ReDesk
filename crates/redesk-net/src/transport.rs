use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::sync::{Arc, Once};
use std::time::Duration;

use quinn::crypto::rustls::{QuicClientConfig, QuicServerConfig};
use quinn::{ClientConfig, Endpoint, EndpointConfig, IdleTimeout, ServerConfig, TransportConfig};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName, UnixTime};
use rustls::DigitallySignedStruct;
use thiserror::Error;

pub const PRIORITY_INPUT: i32 = 20;
pub const PRIORITY_CONTROL: i32 = 10;
pub const PRIORITY_VIDEO: i32 = 5;
pub const PRIORITY_FILE: i32 = -10;

static CRYPTO_INIT: Once = Once::new();

#[derive(Debug, Error)]
pub enum TransportError {
    #[error("failed to bind UDP socket: {0}")]
    Bind(#[from] std::io::Error),
    #[error("TLS certificate generation error: {0}")]
    Cert(String),
    #[error("QUIC configuration error: {0}")]
    QuicConfig(String),
}

pub fn ensure_rustls_provider() {
    CRYPTO_INIT.call_once(|| {
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
}

/// Custom certificate verifier for serverless P2P QUIC:
/// Transport TLS encrypts packets; peer identity is strictly verified
/// via Ed25519 challenge-response in `auth.rs` on Control Stream 0.
#[derive(Debug)]
struct P2pPeerCertVerifier;

impl ServerCertVerifier for P2pPeerCertVerifier {
    fn verify_server_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn verify_tls13_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        vec![
            rustls::SignatureScheme::ECDSA_NISTP256_SHA256,
            rustls::SignatureScheme::ED25519,
            rustls::SignatureScheme::RSA_PSS_SHA256,
        ]
    }
}

pub struct QuicNode {
    pub endpoint: Endpoint,
    pub local_addr: SocketAddr,
    pub punch_socket: UdpSocket,
}

impl QuicNode {
    pub fn bind_with_socket(std_socket: UdpSocket) -> Result<Self, TransportError> {
        ensure_rustls_provider();
        std_socket.set_nonblocking(true)?;
        let local_addr = std_socket.local_addr()?;
        let punch_socket = std_socket.try_clone()?;

        let cert = rcgen::generate_simple_self_signed(vec!["redesk.p2p".to_string()])
            .map_err(|e| TransportError::Cert(e.to_string()))?;
        let cert_der: CertificateDer<'static> = cert.cert.der().clone();
        let key_der = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(
            cert.key_pair.serialize_der(),
        ));

        let mut transport = TransportConfig::default();
        transport.keep_alive_interval(Some(Duration::from_secs(5)));
        if let Ok(timeout) = IdleTimeout::try_from(Duration::from_secs(30)) {
            transport.max_idle_timeout(Some(timeout));
        }
        let transport = Arc::new(transport);

        let server_crypto = rustls::ServerConfig::builder()
            .with_no_client_auth()
            .with_single_cert(vec![cert_der], key_der)
            .map_err(|e| TransportError::QuicConfig(e.to_string()))?;
        let quic_server_cfg = QuicServerConfig::try_from(server_crypto)
            .map_err(|e| TransportError::QuicConfig(e.to_string()))?;
        let mut server_config = ServerConfig::with_crypto(Arc::new(quic_server_cfg));
        server_config.transport_config(Arc::clone(&transport));

        let client_crypto = rustls::ClientConfig::builder()
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(P2pPeerCertVerifier))
            .with_no_client_auth();
        let quic_client_cfg = QuicClientConfig::try_from(client_crypto)
            .map_err(|e| TransportError::QuicConfig(e.to_string()))?;
        let mut client_config = ClientConfig::new(Arc::new(quic_client_cfg));
        client_config.transport_config(transport);

        let mut endpoint = Endpoint::new(
            EndpointConfig::default(),
            Some(server_config),
            std_socket,
            Arc::new(quinn::TokioRuntime),
        )?;
        endpoint.set_default_client_config(client_config);

        Ok(Self {
            endpoint,
            local_addr,
            punch_socket,
        })
    }

    pub fn bind_port(preferred_port: u16) -> Result<Self, TransportError> {
        let addr = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, preferred_port));
        let socket = match UdpSocket::bind(addr) {
            Ok(sock) => sock,
            Err(_) => UdpSocket::bind(SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0)))?,
        };
        Self::bind_with_socket(socket)
    }

    pub fn send_hole_punch_burst(&self, target: SocketAddr, count: usize) {
        let payload = b"RDK_PUNCH_V1";
        for _ in 0..count {
            let _ = self.punch_socket.send_to(payload, target);
        }
    }
}

pub async fn send_json_frame<T: serde::Serialize>(
    send: &mut quinn::SendStream,
    msg: &T,
) -> Result<(), std::io::Error> {
    let body = serde_json::to_vec(msg)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    let len = (body.len() as u32).to_be_bytes();
    send.write_all(&len)
        .await
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::BrokenPipe, e))?;
    send.write_all(&body)
        .await
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::BrokenPipe, e))?;
    Ok(())
}

pub async fn recv_json_frame<T: serde::de::DeserializeOwned>(
    recv: &mut quinn::RecvStream,
) -> Result<T, std::io::Error> {
    let mut len_buf = [0u8; 4];
    recv.read_exact(&mut len_buf)
        .await
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::UnexpectedEof, e))?;
    let len = u32::from_be_bytes(len_buf) as usize;
    if len > 16 * 1024 * 1024 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "control frame exceeds 16 MiB",
        ));
    }
    let mut body = vec![0u8; len];
    recv.read_exact(&mut body)
        .await
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::UnexpectedEof, e))?;
    serde_json::from_slice(&body)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
}
