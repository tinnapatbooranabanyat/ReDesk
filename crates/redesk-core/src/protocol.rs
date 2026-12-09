use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::identity::{verify_ed25519, LocalKeypair};
use crate::permissions::PermissionTier;

pub const PAIRING_PREFIX: &str = "RDK1-";
pub const DEFAULT_QUIC_PORT: u16 = 21118;
pub const FILE_CHUNK_SIZE: usize = 128 * 1024; // 128 KB chunks

#[derive(Debug, Error)]
pub enum ProtocolError {
    #[error("invalid pairing code prefix")]
    InvalidPrefix,
    #[error("invalid pairing code encoding: {0}")]
    InvalidEncoding(String),
    #[error("pairing code signature verification failed")]
    InvalidSignature,
    #[error("pairing code expired")]
    Expired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FpsMode {
    Fps15,
    Fps30,
    Fps60,
    MatchMonitorHz,
}

impl FpsMode {
    pub fn target_fps(self, monitor_hz: u32) -> u32 {
        match self {
            Self::Fps15 => 15,
            Self::Fps30 => 30,
            Self::Fps60 => 60,
            Self::MatchMonitorHz => monitor_hz.clamp(24, 240),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResolutionScale {
    Scale100,
    Scale75,
    Scale50,
}

impl ResolutionScale {
    pub fn scale_dimensions(self, width: u32, height: u32) -> (u32, u32) {
        let (num, den) = match self {
            Self::Scale100 => (1, 1),
            Self::Scale75 => (3, 4),
            Self::Scale50 => (1, 2),
        };
        let w = ((width * num) / den).max(16) & !1;
        let h = ((height * num) / den).max(16) & !1;
        (w, h)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QualityPreset {
    DataSaver,
    Balanced,
    High,
    Ultra,
}

impl QualityPreset {
    pub fn target_bitrate_kbps(self) -> u32 {
        match self {
            Self::DataSaver => 1_500,
            Self::Balanced => 4_000,
            Self::High => 10_000,
            Self::Ultra => 20_000,
        }
    }

    pub fn jpeg_quality(self) -> u8 {
        match self {
            Self::DataSaver => 48,
            Self::Balanced => 70,
            Self::High => 84,
            Self::Ultra => 92,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EncoderBackend {
    Nvenc,
    QuickSync,
    Amf,
    MediaFoundationSw,
    DirtyTiles,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorInfo {
    pub index: u32,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub refresh_rate_hz: u32,
    pub origin_x: i32,
    pub origin_y: i32,
    pub is_primary: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamQualityConfig {
    pub fps_mode: FpsMode,
    pub resolution_scale: ResolutionScale,
    pub quality_preset: QualityPreset,
    pub monitor_index: u32,
}

impl Default for StreamQualityConfig {
    fn default() -> Self {
        Self {
            fps_mode: FpsMode::Fps60,
            resolution_scale: ResolutionScale::Scale100,
            quality_preset: QualityPreset::Balanced,
            monitor_index: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DirtyRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoFrameHeader {
    pub sequence: u64,
    pub timestamp_us: u64,
    pub width: u32,
    pub height: u32,
    pub keyframe: bool,
    pub codec: EncoderBackend,
    pub dirty_rects: Vec<DirtyRect>,
    pub payload_len: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum InputEvent {
    MouseMove {
        x: f64,
        y: f64,
    },
    MouseButton {
        button: MouseButton,
        pressed: bool,
    },
    MouseWheel {
        delta_x: i32,
        delta_y: i32,
    },
    Key {
        virtual_key: u16,
        scan_code: u16,
        pressed: bool,
        extended: bool,
    },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    X1,
    X2,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ControlMessage {
    AuthHello {
        peer_id: String,
        display_name: String,
        public_key_b64: String,
        nonce: [u8; 24],
        signature: Vec<u8>,
        pin: Option<String>,
        requested_tier: PermissionTier,
    },
    AuthResult {
        accepted: bool,
        granted_tier: PermissionTier,
        host_peer_id: String,
        host_name: String,
        host_public_key_b64: String,
        monitors: Vec<MonitorInfo>,
        encoder: EncoderBackend,
        reason: Option<String>,
    },
    UpdateQuality {
        quality: StreamQualityConfig,
    },
    MonitorList {
        monitors: Vec<MonitorInfo>,
    },
    CursorShape {
        cursor: String,
    },
    Ping {
        sent_ms: u64,
    },
    Pong {
        sent_ms: u64,
    },
    Disconnect {
        reason: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DriveInfo {
    pub letter: String,
    pub label: String,
    pub drive_type: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size_bytes: u64,
    pub modified_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum FileControlMessage {
    ListDrives,
    ListDrivesOk { drives: Vec<DriveInfo> },
    ListDir { path: String },
    ListDirOk { entries: Vec<FileEntry> },
    CreateDir { path: String },
    CreateDirOk,
    UploadInit {
        transfer_id: String,
        remote_dir: String,
        file_name: String,
        total_bytes: u64,
    },
    DownloadInit {
        transfer_id: String,
        remote_path: String,
    },
    DownloadHeader {
        transfer_id: String,
        file_name: String,
        total_bytes: u64,
    },
    TransferComplete {
        transfer_id: String,
        blake3_hex: String,
    },
    CancelTransfer {
        transfer_id: String,
    },
    Error {
        message: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PairingPayload {
    pub version: u8,
    pub peer_id: String,
    pub display_name: String,
    pub public_key_b64: String,
    pub public_endpoint: Option<String>,
    pub lan_endpoints: Vec<String>,
    pub issued_unix: i64,
    pub expires_unix: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SignedPairingEnvelope {
    payload: PairingPayload,
    sig_b64: String,
}

impl PairingPayload {
    pub fn encode_signed(&self, keypair: &LocalKeypair) -> Result<String, ProtocolError> {
        let payload_bytes = serde_json::to_vec(self)
            .map_err(|e| ProtocolError::InvalidEncoding(e.to_string()))?;
        let sig = keypair.sign(&payload_bytes);
        let env = SignedPairingEnvelope {
            payload: self.clone(),
            sig_b64: URL_SAFE_NO_PAD.encode(sig),
        };
        let env_bytes = serde_json::to_vec(&env)
            .map_err(|e| ProtocolError::InvalidEncoding(e.to_string()))?;
        Ok(format!("{}{}", PAIRING_PREFIX, URL_SAFE_NO_PAD.encode(env_bytes)))
    }

    pub fn decode_verified(code: &str, now_unix: i64) -> Result<Self, ProtocolError> {
        let trimmed = code.trim();
        let body = trimmed
            .strip_prefix(PAIRING_PREFIX)
            .ok_or(ProtocolError::InvalidPrefix)?;
        let env_bytes = URL_SAFE_NO_PAD
            .decode(body)
            .map_err(|e| ProtocolError::InvalidEncoding(e.to_string()))?;
        let env: SignedPairingEnvelope = serde_json::from_slice(&env_bytes)
            .map_err(|e| ProtocolError::InvalidEncoding(e.to_string()))?;

        let payload_bytes = serde_json::to_vec(&env.payload)
            .map_err(|e| ProtocolError::InvalidEncoding(e.to_string()))?;
        let sig_vec = URL_SAFE_NO_PAD
            .decode(&env.sig_b64)
            .map_err(|e| ProtocolError::InvalidEncoding(e.to_string()))?;
        let sig_arr: [u8; 64] = sig_vec
            .try_into()
            .map_err(|_| ProtocolError::InvalidSignature)?;
        let pk_arr = crate::identity::decode_public_key_b64(&env.payload.public_key_b64)
            .map_err(|_| ProtocolError::InvalidSignature)?;

        verify_ed25519(&pk_arr, &payload_bytes, &sig_arr)
            .map_err(|_| ProtocolError::InvalidSignature)?;

        if env.payload.expires_unix < now_unix {
            return Err(ProtocolError::Expired);
        }

        Ok(env.payload)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairing_code_roundtrip_and_tamper_detection() {
        let kp = LocalKeypair::generate();
        let payload = PairingPayload {
            version: 1,
            peer_id: "peer-abc".to_string(),
            display_name: "DESKTOP-TEST".to_string(),
            public_key_b64: kp.public_key_base64(),
            public_endpoint: Some("203.0.113.10:54321".to_string()),
            lan_endpoints: vec!["192.168.1.42:21118".to_string()],
            issued_unix: 1_700_000_000,
            expires_unix: 1_700_003_600,
        };

        let code = payload.encode_signed(&kp).expect("encode pairing");
        assert!(code.starts_with(PAIRING_PREFIX));

        let decoded = PairingPayload::decode_verified(&code, 1_700_000_100).expect("decode");
        assert_eq!(decoded.peer_id, "peer-abc");
        assert_eq!(
            decoded.public_endpoint.as_deref(),
            Some("203.0.113.10:54321")
        );

        assert!(matches!(
            PairingPayload::decode_verified(&code, 1_700_004_000),
            Err(ProtocolError::Expired)
        ));

        let mut tampered = code.clone();
        let last = tampered.pop().unwrap();
        tampered.push(if last == 'A' { 'B' } else { 'A' });
        assert!(PairingPayload::decode_verified(&tampered, 1_700_000_100).is_err());
    }

    #[test]
    fn resolution_scaling_produces_even_dimensions() {
        assert_eq!(ResolutionScale::Scale100.scale_dimensions(1920, 1080), (1920, 1080));
        assert_eq!(ResolutionScale::Scale75.scale_dimensions(1920, 1080), (1440, 810));
        assert_eq!(ResolutionScale::Scale50.scale_dimensions(1920, 1080), (960, 540));
    }
}
