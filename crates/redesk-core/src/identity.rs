use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum IdentityError {
    #[error("invalid ed25519 key material: {0}")]
    InvalidKey(String),
    #[error("invalid signature")]
    InvalidSignature,
    #[error("password hashing failed: {0}")]
    HashError(String),
    #[error("base64 decode error: {0}")]
    Base64(#[from] base64::DecodeError),
}

#[derive(Clone)]
pub struct LocalKeypair {
    signing: SigningKey,
}

impl std::fmt::Debug for LocalKeypair {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LocalKeypair")
            .field("fingerprint", &self.fingerprint())
            .finish()
    }
}

impl LocalKeypair {
    pub fn generate() -> Self {
        let mut seed = [0u8; 32];
        rand::rngs::OsRng.fill_bytes(&mut seed);
        Self {
            signing: SigningKey::from_bytes(&seed),
        }
    }

    pub fn from_secret_bytes(bytes: &[u8; 32]) -> Self {
        Self {
            signing: SigningKey::from_bytes(bytes),
        }
    }

    pub fn secret_bytes(&self) -> [u8; 32] {
        self.signing.to_bytes()
    }

    pub fn public_bytes(&self) -> [u8; 32] {
        self.signing.verifying_key().to_bytes()
    }

    pub fn public_key_base64(&self) -> String {
        B64.encode(self.public_bytes())
    }

    pub fn fingerprint(&self) -> String {
        format_fingerprint(&self.public_bytes())
    }

    pub fn sign(&self, message: &[u8]) -> [u8; 64] {
        self.signing.sign(message).to_bytes()
    }
}

pub fn format_fingerprint(public_key: &[u8; 32]) -> String {
    let hash = blake3::hash(public_key);
    let b = hash.as_bytes();
    format!(
        "{:02X}{:02X}-{:02X}{:02X}-{:02X}{:02X}-{:02X}{:02X}",
        b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]
    )
}

pub fn verify_ed25519(
    public_key_bytes: &[u8; 32],
    message: &[u8],
    signature_bytes: &[u8; 64],
) -> Result<(), IdentityError> {
    let verifying = VerifyingKey::from_bytes(public_key_bytes)
        .map_err(|e| IdentityError::InvalidKey(e.to_string()))?;
    let sig = Signature::from_bytes(signature_bytes);
    verifying
        .verify(message, &sig)
        .map_err(|_| IdentityError::InvalidSignature)
}

pub fn decode_public_key_b64(encoded: &str) -> Result<[u8; 32], IdentityError> {
    let raw = B64.decode(encoded.trim())?;
    raw.try_into()
        .map_err(|_| IdentityError::InvalidKey("expected 32 bytes".to_string()))
}

pub fn hash_pin(pin: &str) -> Result<String, IdentityError> {
    let mut salt_raw = [0u8; 16];
    rand::rngs::OsRng.fill_bytes(&mut salt_raw);
    let salt = SaltString::encode_b64(&salt_raw)
        .map_err(|e| IdentityError::HashError(e.to_string()))?;
    let hash = Argon2::default()
        .hash_password(pin.as_bytes(), &salt)
        .map_err(|e| IdentityError::HashError(e.to_string()))?;
    Ok(hash.to_string())
}

pub fn verify_pin(pin: &str, phc_hash: &str) -> Result<bool, IdentityError> {
    let parsed =
        PasswordHash::new(phc_hash).map_err(|e| IdentityError::HashError(e.to_string()))?;
    Ok(Argon2::default()
        .verify_password(pin.as_bytes(), &parsed)
        .is_ok())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceIdentityDto {
    pub peer_id: String,
    pub display_name: String,
    pub fingerprint: String,
    pub public_key_base64: String,
    pub quic_port: u16,
    pub lan_addresses: Vec<String>,
    pub public_endpoint: Option<String>,
    pub pairing_code: String,
    pub has_access_pin: bool,
    pub accept_incoming: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ed25519_sign_and_verify_roundtrip() {
        let kp = LocalKeypair::generate();
        let msg = b"redesk-challenge-nonce-123";
        let sig = kp.sign(msg);
        assert!(verify_ed25519(&kp.public_bytes(), msg, &sig).is_ok());
        assert!(verify_ed25519(&kp.public_bytes(), b"tampered", &sig).is_err());

        let restored = LocalKeypair::from_secret_bytes(&kp.secret_bytes());
        assert_eq!(kp.fingerprint(), restored.fingerprint());
        assert_eq!(kp.fingerprint().len(), 19);
    }

    #[test]
    fn argon2id_pin_hash_and_verify() {
        let phc = hash_pin("842910").expect("hash pin");
        assert!(phc.starts_with("$argon2id$"));
        assert!(verify_pin("842910", &phc).expect("verify correct"));
        assert!(!verify_pin("000000", &phc).expect("verify wrong"));
    }
}
