use std::path::Path;
use std::sync::Mutex;

use chacha20poly1305::{
    aead::{Aead, KeyInit},
    ChaCha20Poly1305, Key, Nonce,
};
use chrono::Utc;
use rand::RngCore;
use redesk_core::identity::{format_fingerprint, hash_pin, verify_pin, LocalKeypair};
use redesk_core::permissions::PermissionTier;
use redesk_core::protocol::DEFAULT_QUIC_PORT;
use redesk_platform::dpapi::{dpapi_protect, dpapi_unprotect};
use redesk_platform::startup::StartupConfig;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("dpapi error: {0}")]
    Dpapi(#[from] redesk_platform::dpapi::DpapiError),
    #[error("encryption error")]
    Crypto,
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("identity error: {0}")]
    Identity(#[from] redesk_core::identity::IdentityError),
    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),
    #[error("record not found")]
    NotFound,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomThemeConfigDto {
    pub primary_accent: String,
    pub surface_tint: String,
    pub border_contrast: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppearanceSettingsDto {
    pub theme_mode: String,
    pub palette_id: String,
    pub custom_theme: CustomThemeConfigDto,
    pub surface_material: String,
    pub enable_animations: bool,
    pub language: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettingsDto {
    pub appearance: AppearanceSettingsDto,
    pub startup: StartupConfig,
    pub minimize_to_tray_on_close: bool,
    pub accept_incoming: bool,
    pub quic_port: u16,
    pub enable_mdns: bool,
    pub default_permission_tier: PermissionTier,
    pub stun_servers: Vec<String>,
}

impl Default for AppSettingsDto {
    fn default() -> Self {
        Self {
            appearance: AppearanceSettingsDto {
                theme_mode: "system".to_string(),
                palette_id: "arctic-blue".to_string(),
                custom_theme: CustomThemeConfigDto {
                    primary_accent: "#0067c0".to_string(),
                    surface_tint: "#dbeafe".to_string(),
                    border_contrast: 0.12,
                },
                surface_material: "original".to_string(),
                enable_animations: true,
                language: "en".to_string(),
            },
            startup: StartupConfig {
                enabled: false,
                start_minimized: false,
            },
            minimize_to_tray_on_close: true,
            accept_incoming: true,
            quic_port: DEFAULT_QUIC_PORT,
            enable_mdns: true,
            default_permission_tier: PermissionTier::FullAccess,
            stun_servers: vec![
                "stun.l.google.com:19302".to_string(),
                "stun1.l.google.com:19302".to_string(),
                "stun.cloudflare.com:3478".to_string(),
            ],
        }
    }
}

#[derive(Debug, Clone)]
pub struct StoredIdentity {
    pub peer_id: String,
    pub display_name: String,
    pub keypair: LocalKeypair,
    pub quic_port: u16,
    pub pin_hash: Option<String>,
    pub accept_incoming: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FavoriteDeviceDto {
    pub id: String,
    pub peer_id: String,
    pub alias: String,
    pub tag: String,
    pub host_address: String,
    pub port: u16,
    pub pairing_code: Option<String>,
    pub permission_tier: PermissionTier,
    pub saved_pin: Option<String>,
    pub is_online_lan: bool,
    pub last_seen_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FavoriteInput {
    pub peer_id: String,
    pub alias: String,
    pub tag: String,
    pub host_address: String,
    pub port: u16,
    pub pairing_code: Option<String>,
    pub permission_tier: PermissionTier,
    pub saved_pin: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FavoriteUpdateInput {
    pub id: String,
    pub alias: String,
    pub tag: String,
    pub host_address: String,
    pub port: u16,
    pub pairing_code: Option<String>,
    pub permission_tier: PermissionTier,
    pub saved_pin: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrustedDeviceDto {
    pub peer_id: String,
    pub display_name: String,
    pub fingerprint: String,
    pub permission_tier: PermissionTier,
    pub remember_permission: bool,
    pub granted_at: String,
    pub last_connected_at: Option<String>,
}

#[derive(Debug, Clone)]
pub struct TrustedDeviceRecord {
    pub peer_id: String,
    pub public_key_b64: String,
    pub display_name: String,
    pub fingerprint: String,
    pub permission_tier: PermissionTier,
    pub remember_permission: bool,
    pub granted_at: String,
    pub last_connected_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionHistoryDto {
    pub id: String,
    pub peer_id: String,
    pub peer_name: String,
    pub direction: String,
    pub endpoint: String,
    pub permission_tier: PermissionTier,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub bytes_transferred: u64,
    pub status: String,
}

pub struct Vault {
    conn: Mutex<Connection>,
    master_key: [u8; 32],
}

impl Vault {
    pub fn open(app_data_dir: &Path) -> Result<Self, StorageError> {
        std::fs::create_dir_all(app_data_dir)?;
        let db_path = app_data_dir.join("redesk.db");
        let key_path = app_data_dir.join("vault.key");
        let master_key = load_or_create_dpapi_key(&key_path)?;

        let conn = Connection::open(db_path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        let vault = Self {
            conn: Mutex::new(conn),
            master_key,
        };
        vault.init_schema()?;
        Ok(vault)
    }

    pub fn open_in_memory() -> Result<Self, StorageError> {
        let mut master_key = [0u8; 32];
        rand::rngs::OsRng.fill_bytes(&mut master_key);
        let conn = Connection::open_in_memory()?;
        let vault = Self {
            conn: Mutex::new(conn),
            master_key,
        };
        vault.init_schema()?;
        Ok(vault)
    }

    fn init_schema(&self) -> Result<(), StorageError> {
        let conn = self.conn.lock().expect("vault mutex");
        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS device_identity (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                peer_id TEXT NOT NULL,
                display_name TEXT NOT NULL,
                encrypted_secret_key BLOB NOT NULL,
                public_key_b64 TEXT NOT NULL,
                quic_port INTEGER NOT NULL,
                encrypted_pin_hash BLOB,
                accept_incoming INTEGER NOT NULL DEFAULT 1
            );

            CREATE TABLE IF NOT EXISTS favorite_devices (
                id TEXT PRIMARY KEY,
                peer_id TEXT NOT NULL,
                alias TEXT NOT NULL,
                tag TEXT NOT NULL,
                host_address TEXT NOT NULL,
                port INTEGER NOT NULL,
                pairing_code TEXT,
                permission_tier TEXT NOT NULL,
                encrypted_pin BLOB,
                last_seen_at TEXT,
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS trusted_devices (
                peer_id TEXT PRIMARY KEY,
                ed25519_pubkey_b64 TEXT NOT NULL,
                display_name TEXT NOT NULL,
                fingerprint TEXT NOT NULL,
                permission_tier TEXT NOT NULL,
                remember_permission INTEGER NOT NULL DEFAULT 1,
                granted_at TEXT NOT NULL,
                last_connected_at TEXT
            );

            CREATE TABLE IF NOT EXISTS session_history (
                id TEXT PRIMARY KEY,
                peer_id TEXT NOT NULL,
                peer_name TEXT NOT NULL,
                direction TEXT NOT NULL,
                endpoint TEXT NOT NULL,
                permission_tier TEXT NOT NULL,
                started_at TEXT NOT NULL,
                ended_at TEXT,
                bytes_transferred INTEGER NOT NULL DEFAULT 0,
                status TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS app_settings (
                key TEXT PRIMARY KEY,
                value_json TEXT NOT NULL
            );
            ",
        )?;
        Ok(())
    }

    fn seal(&self, plaintext: &[u8]) -> Result<Vec<u8>, StorageError> {
        let cipher = ChaCha20Poly1305::new(Key::from_slice(&self.master_key));
        let mut nonce_bytes = [0u8; 12];
        rand::rngs::OsRng.fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from_slice(&nonce_bytes);
        let ct = cipher
            .encrypt(nonce, plaintext)
            .map_err(|_| StorageError::Crypto)?;
        let mut out = Vec::with_capacity(12 + ct.len());
        out.extend_from_slice(&nonce_bytes);
        out.extend_from_slice(&ct);
        Ok(out)
    }

    fn unseal(&self, blob: &[u8]) -> Result<Vec<u8>, StorageError> {
        if blob.len() < 12 {
            return Err(StorageError::Crypto);
        }
        let cipher = ChaCha20Poly1305::new(Key::from_slice(&self.master_key));
        let nonce = Nonce::from_slice(&blob[..12]);
        cipher
            .decrypt(nonce, &blob[12..])
            .map_err(|_| StorageError::Crypto)
    }

    pub fn get_or_create_identity(
        &self,
        default_display_name: &str,
        default_port: u16,
    ) -> Result<StoredIdentity, StorageError> {
        let conn = self.conn.lock().expect("vault mutex");
        let existing: Option<(String, String, Vec<u8>, u16, Option<Vec<u8>>, i64)> = conn
            .query_row(
                "SELECT peer_id, display_name, encrypted_secret_key, quic_port, encrypted_pin_hash, accept_incoming FROM device_identity WHERE id = 1",
                [],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get::<_, u16>(3)?,
                        row.get(4)?,
                        row.get(5)?,
                    ))
                },
            )
            .optional()?;

        if let Some((peer_id, display_name, enc_sk, quic_port, enc_pin, accept)) = existing {
            let sk_vec = self.unseal(&enc_sk)?;
            let sk_arr: [u8; 32] = sk_vec.try_into().map_err(|_| StorageError::Crypto)?;
            let pin_hash = enc_pin
                .map(|blob| self.unseal(&blob))
                .transpose()?
                .map(|b| String::from_utf8(b).map_err(|_| StorageError::Crypto))
                .transpose()?;
            return Ok(StoredIdentity {
                peer_id,
                display_name,
                keypair: LocalKeypair::from_secret_bytes(&sk_arr),
                quic_port,
                pin_hash,
                accept_incoming: accept != 0,
            });
        }

        let kp = LocalKeypair::generate();
        let peer_id = format!("rdk-{}", Uuid::new_v4().simple());
        let enc_sk = self.seal(&kp.secret_bytes())?;
        let pk_b64 = kp.public_key_base64();

        conn.execute(
            "INSERT INTO device_identity (id, peer_id, display_name, encrypted_secret_key, public_key_b64, quic_port, encrypted_pin_hash, accept_incoming) VALUES (1, ?1, ?2, ?3, ?4, ?5, NULL, 1)",
            params![peer_id, default_display_name, enc_sk, pk_b64, default_port],
        )?;

        Ok(StoredIdentity {
            peer_id,
            display_name: default_display_name.to_string(),
            keypair: kp,
            quic_port: default_port,
            pin_hash: None,
            accept_incoming: true,
        })
    }

    pub fn set_access_pin(&self, pin: Option<&str>) -> Result<(), StorageError> {
        let enc_hash = match pin {
            Some(p) if !p.trim().is_empty() => {
                let hash = hash_pin(p.trim())?;
                Some(self.seal(hash.as_bytes())?)
            }
            _ => None,
        };
        let conn = self.conn.lock().expect("vault mutex");
        conn.execute(
            "UPDATE device_identity SET encrypted_pin_hash = ?1 WHERE id = 1",
            params![enc_hash],
        )?;
        Ok(())
    }

    pub fn verify_host_pin(&self, pin: &str) -> Result<bool, StorageError> {
        let conn = self.conn.lock().expect("vault mutex");
        let enc_hash: Option<Vec<u8>> = conn
            .query_row(
                "SELECT encrypted_pin_hash FROM device_identity WHERE id = 1",
                [],
                |row| row.get(0),
            )
            .optional()?
            .flatten();

        let Some(blob) = enc_hash else {
            return Ok(false);
        };
        let hash_bytes = self.unseal(&blob)?;
        let phc = String::from_utf8(hash_bytes).map_err(|_| StorageError::Crypto)?;
        Ok(verify_pin(pin, &phc)?)
    }

    pub fn set_accept_incoming(&self, accept: bool) -> Result<(), StorageError> {
        let conn = self.conn.lock().expect("vault mutex");
        conn.execute(
            "UPDATE device_identity SET accept_incoming = ?1 WHERE id = 1",
            params![if accept { 1 } else { 0 }],
        )?;
        Ok(())
    }

    pub fn set_identity_port(&self, port: u16) -> Result<(), StorageError> {
        let conn = self.conn.lock().expect("vault mutex");
        conn.execute(
            "UPDATE device_identity SET quic_port = ?1 WHERE id = 1",
            params![port],
        )?;
        Ok(())
    }

    // --- Pinned / Favorite Devices (Permanent Storage — never auto-purged) ---

    pub fn list_favorites(&self) -> Result<Vec<FavoriteDeviceDto>, StorageError> {
        let conn = self.conn.lock().expect("vault mutex");
        let mut stmt = conn.prepare(
            "SELECT id, peer_id, alias, tag, host_address, port, pairing_code, permission_tier, encrypted_pin, last_seen_at, created_at FROM favorite_devices ORDER BY created_at DESC",
        )?;

        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, u16>(5)?,
                row.get::<_, Option<String>>(6)?,
                row.get::<_, String>(7)?,
                row.get::<_, Option<Vec<u8>>>(8)?,
                row.get::<_, Option<String>>(9)?,
                row.get::<_, String>(10)?,
            ))
        })?;

        let mut list = Vec::new();
        for row in rows {
            let (
                id,
                peer_id,
                alias,
                tag,
                host_address,
                port,
                pairing_code,
                tier_str,
                enc_pin,
                last_seen_at,
                created_at,
            ) = row?;

            let saved_pin = enc_pin
                .map(|b| self.unseal(&b))
                .transpose()?
                .map(|bytes| String::from_utf8(bytes).map_err(|_| StorageError::Crypto))
                .transpose()?;

            list.push(FavoriteDeviceDto {
                id,
                peer_id,
                alias,
                tag,
                host_address,
                port,
                pairing_code,
                permission_tier: PermissionTier::from_db_str(&tier_str),
                saved_pin,
                is_online_lan: false,
                last_seen_at,
                created_at,
            });
        }
        Ok(list)
    }

    pub fn pin_favorite(&self, input: FavoriteInput) -> Result<FavoriteDeviceDto, StorageError> {
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let enc_pin = input
            .saved_pin
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(|s| self.seal(s.as_bytes()))
            .transpose()?;

        let conn = self.conn.lock().expect("vault mutex");
        conn.execute(
            "INSERT INTO favorite_devices (id, peer_id, alias, tag, host_address, port, pairing_code, permission_tier, encrypted_pin, last_seen_at, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, NULL, ?10)",
            params![
                id,
                input.peer_id,
                input.alias,
                input.tag,
                input.host_address,
                input.port,
                input.pairing_code,
                input.permission_tier.as_db_str(),
                enc_pin,
                now
            ],
        )?;

        Ok(FavoriteDeviceDto {
            id,
            peer_id: input.peer_id,
            alias: input.alias,
            tag: input.tag,
            host_address: input.host_address,
            port: input.port,
            pairing_code: input.pairing_code,
            permission_tier: input.permission_tier,
            saved_pin: input.saved_pin.filter(|s| !s.is_empty()),
            is_online_lan: false,
            last_seen_at: None,
            created_at: now,
        })
    }

    pub fn update_favorite(
        &self,
        input: FavoriteUpdateInput,
    ) -> Result<FavoriteDeviceDto, StorageError> {
        let enc_pin = input
            .saved_pin
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(|s| self.seal(s.as_bytes()))
            .transpose()?;

        let conn = self.conn.lock().expect("vault mutex");
        let changed = conn.execute(
            "UPDATE favorite_devices SET alias = ?2, tag = ?3, host_address = ?4, port = ?5, pairing_code = ?6, permission_tier = ?7, encrypted_pin = ?8 WHERE id = ?1",
            params![
                input.id,
                input.alias,
                input.tag,
                input.host_address,
                input.port,
                input.pairing_code,
                input.permission_tier.as_db_str(),
                enc_pin,
            ],
        )?;
        if changed == 0 {
            return Err(StorageError::NotFound);
        }

        let (peer_id, last_seen_at, created_at): (String, Option<String>, String) = conn.query_row(
            "SELECT peer_id, last_seen_at, created_at FROM favorite_devices WHERE id = ?1",
            params![input.id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;

        Ok(FavoriteDeviceDto {
            id: input.id,
            peer_id,
            alias: input.alias,
            tag: input.tag,
            host_address: input.host_address,
            port: input.port,
            pairing_code: input.pairing_code,
            permission_tier: input.permission_tier,
            saved_pin: input.saved_pin.filter(|s| !s.is_empty()),
            is_online_lan: false,
            last_seen_at,
            created_at,
        })
    }

    pub fn touch_favorite_last_seen(&self, peer_id_or_id: &str) -> Result<(), StorageError> {
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().expect("vault mutex");
        conn.execute(
            "UPDATE favorite_devices SET last_seen_at = ?2 WHERE id = ?1 OR peer_id = ?1",
            params![peer_id_or_id, now],
        )?;
        Ok(())
    }

    pub fn unpin_favorite(&self, id: &str) -> Result<(), StorageError> {
        let conn = self.conn.lock().expect("vault mutex");
        conn.execute("DELETE FROM favorite_devices WHERE id = ?1", params![id])?;
        Ok(())
    }

    // --- Trusted Devices Memory (Ed25519 Key + Saved Permission Profile) ---

    pub fn upsert_trusted_device(
        &self,
        peer_id: &str,
        public_key_b64: &str,
        display_name: &str,
        permission_tier: PermissionTier,
        remember_permission: bool,
    ) -> Result<(), StorageError> {
        let now = Utc::now().to_rfc3339();
        let pk_bytes = redesk_core::identity::decode_public_key_b64(public_key_b64)?;
        let fingerprint = format_fingerprint(&pk_bytes);

        let conn = self.conn.lock().expect("vault mutex");
        conn.execute(
            "
            INSERT INTO trusted_devices (peer_id, ed25519_pubkey_b64, display_name, fingerprint, permission_tier, remember_permission, granted_at, last_connected_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)
            ON CONFLICT(peer_id) DO UPDATE SET
                ed25519_pubkey_b64 = excluded.ed25519_pubkey_b64,
                display_name = excluded.display_name,
                fingerprint = excluded.fingerprint,
                permission_tier = excluded.permission_tier,
                remember_permission = excluded.remember_permission,
                last_connected_at = excluded.last_connected_at
            ",
            params![
                peer_id,
                public_key_b64,
                display_name,
                fingerprint,
                permission_tier.as_db_str(),
                if remember_permission { 1 } else { 0 },
                now
            ],
        )?;
        Ok(())
    }

    pub fn get_trusted_device(
        &self,
        peer_id: &str,
    ) -> Result<Option<TrustedDeviceRecord>, StorageError> {
        let conn = self.conn.lock().expect("vault mutex");
        conn.query_row(
            "SELECT peer_id, ed25519_pubkey_b64, display_name, fingerprint, permission_tier, remember_permission, granted_at, last_connected_at FROM trusted_devices WHERE peer_id = ?1",
            params![peer_id],
            |row| {
                let tier_str: String = row.get(4)?;
                let remember: i64 = row.get(5)?;
                Ok(TrustedDeviceRecord {
                    peer_id: row.get(0)?,
                    public_key_b64: row.get(1)?,
                    display_name: row.get(2)?,
                    fingerprint: row.get(3)?,
                    permission_tier: PermissionTier::from_db_str(&tier_str),
                    remember_permission: remember != 0,
                    granted_at: row.get(6)?,
                    last_connected_at: row.get(7)?,
                })
            },
        )
        .optional()
        .map_err(StorageError::from)
    }

    pub fn list_trusted_devices(&self) -> Result<Vec<TrustedDeviceDto>, StorageError> {
        let conn = self.conn.lock().expect("vault mutex");
        let mut stmt = conn.prepare(
            "SELECT peer_id, display_name, fingerprint, permission_tier, remember_permission, granted_at, last_connected_at FROM trusted_devices ORDER BY granted_at DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            let tier_str: String = row.get(3)?;
            let remember: i64 = row.get(4)?;
            Ok(TrustedDeviceDto {
                peer_id: row.get(0)?,
                display_name: row.get(1)?,
                fingerprint: row.get(2)?,
                permission_tier: PermissionTier::from_db_str(&tier_str),
                remember_permission: remember != 0,
                granted_at: row.get(5)?,
                last_connected_at: row.get(6)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(StorageError::from)
    }

    pub fn update_trusted_device_tier(
        &self,
        peer_id: &str,
        tier: PermissionTier,
    ) -> Result<(), StorageError> {
        let conn = self.conn.lock().expect("vault mutex");
        conn.execute(
            "UPDATE trusted_devices SET permission_tier = ?2 WHERE peer_id = ?1",
            params![peer_id, tier.as_db_str()],
        )?;
        Ok(())
    }

    pub fn revoke_trusted_device(&self, peer_id: &str) -> Result<(), StorageError> {
        let conn = self.conn.lock().expect("vault mutex");
        conn.execute("DELETE FROM trusted_devices WHERE peer_id = ?1", params![peer_id])?;
        Ok(())
    }

    // --- Session History (Favorites remain completely untouched on clear) ---

    pub fn record_session_start(
        &self,
        peer_id: &str,
        peer_name: &str,
        direction: &str,
        endpoint: &str,
        permission_tier: PermissionTier,
    ) -> Result<String, StorageError> {
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().expect("vault mutex");
        conn.execute(
            "INSERT INTO session_history (id, peer_id, peer_name, direction, endpoint, permission_tier, started_at, ended_at, bytes_transferred, status) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, NULL, 0, 'active')",
            params![
                id,
                peer_id,
                peer_name,
                direction,
                endpoint,
                permission_tier.as_db_str(),
                now
            ],
        )?;
        Ok(id)
    }

    pub fn finish_session(
        &self,
        session_id: &str,
        bytes_transferred: u64,
        status: &str,
    ) -> Result<(), StorageError> {
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().expect("vault mutex");
        conn.execute(
            "UPDATE session_history SET ended_at = ?2, bytes_transferred = ?3, status = ?4 WHERE id = ?1",
            params![session_id, now, bytes_transferred as i64, status],
        )?;
        Ok(())
    }

    pub fn list_session_history(&self, limit: usize) -> Result<Vec<SessionHistoryDto>, StorageError> {
        let conn = self.conn.lock().expect("vault mutex");
        let mut stmt = conn.prepare(
            "SELECT id, peer_id, peer_name, direction, endpoint, permission_tier, started_at, ended_at, bytes_transferred, status FROM session_history ORDER BY started_at DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |row| {
            let tier_str: String = row.get(5)?;
            Ok(SessionHistoryDto {
                id: row.get(0)?,
                peer_id: row.get(1)?,
                peer_name: row.get(2)?,
                direction: row.get(3)?,
                endpoint: row.get(4)?,
                permission_tier: PermissionTier::from_db_str(&tier_str),
                started_at: row.get(6)?,
                ended_at: row.get(7)?,
                bytes_transferred: row.get::<_, i64>(8)?.max(0) as u64,
                status: row.get(9)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(StorageError::from)
    }

    pub fn clear_session_history(&self) -> Result<(), StorageError> {
        let conn = self.conn.lock().expect("vault mutex");
        conn.execute("DELETE FROM session_history", [])?;
        Ok(())
    }

    // --- Settings ---

    pub fn get_settings(&self) -> Result<AppSettingsDto, StorageError> {
        let conn = self.conn.lock().expect("vault mutex");
        let raw: Option<String> = conn
            .query_row(
                "SELECT value_json FROM app_settings WHERE key = 'app_settings'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        match raw {
            Some(json) => Ok(serde_json::from_str(&json)?),
            None => Ok(AppSettingsDto::default()),
        }
    }

    pub fn save_settings(&self, settings: &AppSettingsDto) -> Result<(), StorageError> {
        let json = serde_json::to_string(settings)?;
        let conn = self.conn.lock().expect("vault mutex");
        conn.execute(
            "INSERT INTO app_settings (key, value_json) VALUES ('app_settings', ?1) ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json",
            params![json],
        )?;
        Ok(())
    }
}

fn load_or_create_dpapi_key(key_path: &Path) -> Result<[u8; 32], StorageError> {
    if key_path.exists() {
        let sealed = std::fs::read(key_path)?;
        let plain = dpapi_unprotect(&sealed)?;
        let arr: [u8; 32] = plain.try_into().map_err(|_| StorageError::Crypto)?;
        return Ok(arr);
    }

    let mut raw = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut raw);
    let sealed = dpapi_protect(&raw)?;
    std::fs::write(key_path, sealed)?;
    Ok(raw)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vault_identity_and_pin_are_encrypted_and_verified() {
        let vault = Vault::open_in_memory().expect("open memory vault");
        let id1 = vault
            .get_or_create_identity("HOST-A", DEFAULT_QUIC_PORT)
            .expect("create id");
        let id2 = vault
            .get_or_create_identity("HOST-A", DEFAULT_QUIC_PORT)
            .expect("reload id");
        assert_eq!(id1.peer_id, id2.peer_id);
        assert_eq!(id1.keypair.fingerprint(), id2.keypair.fingerprint());

        vault.set_access_pin(Some("246810")).expect("set pin");
        assert!(vault.verify_host_pin("246810").expect("verify ok"));
        assert!(!vault.verify_host_pin("999999").expect("verify fail"));
    }

    #[test]
    fn pinned_favorites_persist_permanently_even_when_history_cleared() {
        let vault = Vault::open_in_memory().expect("open memory vault");
        let fav = vault
            .pin_favorite(FavoriteInput {
                peer_id: "rdk-office-01".to_string(),
                alias: "Office Workstation".to_string(),
                tag: "Work".to_string(),
                host_address: "192.168.1.50".to_string(),
                port: 21118,
                pairing_code: None,
                permission_tier: PermissionTier::FullAccess,
                saved_pin: Some("123456".to_string()),
            })
            .expect("pin favorite");

        assert_eq!(fav.saved_pin.as_deref(), Some("123456"));

        let sid = vault
            .record_session_start(
                "rdk-office-01",
                "Office Workstation",
                "outgoing",
                "192.168.1.50:21118",
                PermissionTier::FullAccess,
            )
            .expect("record session");
        vault.finish_session(&sid, 1024, "completed").expect("finish");
        vault.clear_session_history().expect("clear history");

        let favs = vault.list_favorites().expect("list favorites");
        assert_eq!(favs.len(), 1);
        assert_eq!(favs[0].alias, "Office Workstation");
        assert_eq!(favs[0].saved_pin.as_deref(), Some("123456"));
        assert!(vault.list_session_history(10).expect("list hist").is_empty());
    }

    #[test]
    fn trusted_device_memory_stores_ed25519_key_and_tier() {
        let vault = Vault::open_in_memory().expect("open memory vault");
        let kp = LocalKeypair::generate();
        vault
            .upsert_trusted_device(
                "rdk-laptop",
                &kp.public_key_base64(),
                "Laptop Pro",
                PermissionTier::ViewAndFileOnly,
                true,
            )
            .expect("upsert trusted");

        let rec = vault
            .get_trusted_device("rdk-laptop")
            .expect("get trusted")
            .expect("exists");
        assert_eq!(rec.permission_tier, PermissionTier::ViewAndFileOnly);
        assert!(rec.remember_permission);
        assert_eq!(rec.fingerprint, kp.fingerprint());
    }
}
