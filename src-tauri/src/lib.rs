mod tray;

use std::sync::{Arc, Mutex};

use redesk_core::identity::DeviceIdentityDto;
use redesk_core::permissions::PermissionTier;
use redesk_core::protocol::DEFAULT_QUIC_PORT;
use redesk_platform::startup::{get_startup_config, set_startup_config, StartupConfig};
use redesk_storage::vault::{
    AppSettingsDto, FavoriteDeviceDto, FavoriteInput, FavoriteUpdateInput, SessionHistoryDto,
    StoredIdentity, TrustedDeviceDto, Vault,
};
use tauri::{Manager, State, WindowEvent};
use tracing_subscriber::EnvFilter;

pub struct AppState {
    pub vault: Arc<Vault>,
    pub identity: Mutex<StoredIdentity>,
    pub pairing_code: Mutex<String>,
}

impl AppState {
    pub fn current_pairing_code_sync(&self) -> String {
        self.pairing_code.lock().expect("pairing lock").clone()
    }

    pub fn toggle_accept_incoming_sync(&self) -> Result<bool, String> {
        let mut id = self.identity.lock().expect("id lock");
        let next = !id.accept_incoming;
        self.vault
            .set_accept_incoming(next)
            .map_err(|e| e.to_string())?;
        id.accept_incoming = next;
        Ok(next)
    }

    pub fn device_dto(&self) -> DeviceIdentityDto {
        let id = self.identity.lock().expect("id lock");
        let pairing = self.pairing_code.lock().expect("pairing lock").clone();
        DeviceIdentityDto {
            peer_id: id.peer_id.clone(),
            display_name: id.display_name.clone(),
            fingerprint: id.keypair.fingerprint(),
            public_key_base64: id.keypair.public_key_base64(),
            quic_port: id.quic_port,
            lan_addresses: vec!["127.0.0.1".to_string()],
            public_endpoint: None,
            pairing_code: pairing,
            has_access_pin: id.pin_hash.is_some(),
            accept_incoming: id.accept_incoming,
        }
    }
}

#[tauri::command]
fn get_device_info(state: State<'_, Arc<AppState>>) -> DeviceIdentityDto {
    state.device_dto()
}

#[tauri::command]
fn set_access_pin(
    state: State<'_, Arc<AppState>>,
    pin: Option<String>,
) -> Result<DeviceIdentityDto, String> {
    state
        .vault
        .set_access_pin(pin.as_deref())
        .map_err(|e| e.to_string())?;
    let mut id = state.identity.lock().expect("id lock");
    let reloaded = state
        .vault
        .get_or_create_identity(&id.display_name, id.quic_port)
        .map_err(|e| e.to_string())?;
    *id = reloaded;
    drop(id);
    Ok(state.device_dto())
}

#[tauri::command]
fn set_accept_incoming(state: State<'_, Arc<AppState>>, accept: bool) -> Result<(), String> {
    state
        .vault
        .set_accept_incoming(accept)
        .map_err(|e| e.to_string())?;
    state.identity.lock().expect("id lock").accept_incoming = accept;
    Ok(())
}

#[tauri::command]
fn list_favorites(state: State<'_, Arc<AppState>>) -> Result<Vec<FavoriteDeviceDto>, String> {
    state.vault.list_favorites().map_err(|e| e.to_string())
}

#[tauri::command]
fn pin_favorite(
    state: State<'_, Arc<AppState>>,
    payload: FavoriteInput,
) -> Result<FavoriteDeviceDto, String> {
    state.vault.pin_favorite(payload).map_err(|e| e.to_string())
}

#[tauri::command]
fn update_favorite(
    state: State<'_, Arc<AppState>>,
    payload: FavoriteUpdateInput,
) -> Result<FavoriteDeviceDto, String> {
    state
        .vault
        .update_favorite(payload)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn unpin_favorite(state: State<'_, Arc<AppState>>, id: String) -> Result<(), String> {
    state.vault.unpin_favorite(&id).map_err(|e| e.to_string())
}

#[tauri::command]
fn list_trusted_devices(state: State<'_, Arc<AppState>>) -> Result<Vec<TrustedDeviceDto>, String> {
    state
        .vault
        .list_trusted_devices()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn update_trusted_device_tier(
    state: State<'_, Arc<AppState>>,
    peer_id: String,
    permission_tier: PermissionTier,
) -> Result<(), String> {
    state
        .vault
        .update_trusted_device_tier(&peer_id, permission_tier)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn revoke_trusted_device(state: State<'_, Arc<AppState>>, peer_id: String) -> Result<(), String> {
    state
        .vault
        .revoke_trusted_device(&peer_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_session_history(
    state: State<'_, Arc<AppState>>,
) -> Result<Vec<SessionHistoryDto>, String> {
    state
        .vault
        .list_session_history(50)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn clear_session_history(state: State<'_, Arc<AppState>>) -> Result<(), String> {
    state
        .vault
        .clear_session_history()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_settings(state: State<'_, Arc<AppState>>) -> Result<AppSettingsDto, String> {
    let mut settings = state.vault.get_settings().map_err(|e| e.to_string())?;
    if let Ok(startup) = get_startup_config() {
        settings.startup = startup;
    }
    Ok(settings)
}

#[tauri::command]
fn save_settings(
    state: State<'_, Arc<AppState>>,
    settings: AppSettingsDto,
) -> Result<(), String> {
    let _ = set_startup_config(settings.startup.enabled, settings.startup.start_minimized);
    state
        .vault
        .save_settings(&settings)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_startup_status() -> Result<StartupConfig, String> {
    get_startup_config().map_err(|e| e.to_string())
}

#[tauri::command]
fn set_startup_status(enabled: bool, start_minimized: bool) -> Result<StartupConfig, String> {
    set_startup_config(enabled, start_minimized).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_system_theme() -> bool {
    redesk_platform::theme::is_windows_dark_theme()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .try_init();

    let launched_minimized = std::env::args().any(|arg| arg == "--minimized");

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            tray::show_main_window(app);
        }))
        .setup(move |app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("ReDesk"));
            let vault = Arc::new(Vault::open(&data_dir).expect("open encrypted ReDesk vault"));
            let host_name =
                std::env::var("COMPUTERNAME").unwrap_or_else(|_| "WINDOWS11-HOST".to_string());
            let stored = vault
                .get_or_create_identity(&host_name, DEFAULT_QUIC_PORT)
                .expect("load device identity");

            let state = Arc::new(AppState {
                vault: Arc::clone(&vault),
                identity: Mutex::new(stored),
                pairing_code: Mutex::new("RDK1-INITIALIZING".to_string()),
            });

            app.manage(Arc::clone(&state));
            tray::setup_tray(app.handle(), Arc::clone(&state))?;

            if launched_minimized {
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.hide();
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let state = window.state::<Arc<AppState>>();
                let minimize_to_tray = state
                    .vault
                    .get_settings()
                    .map(|s| s.minimize_to_tray_on_close)
                    .unwrap_or(true);
                if minimize_to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_device_info,
            set_access_pin,
            set_accept_incoming,
            list_favorites,
            pin_favorite,
            update_favorite,
            unpin_favorite,
            list_trusted_devices,
            update_trusted_device_tier,
            revoke_trusted_device,
            list_session_history,
            clear_session_history,
            get_settings,
            save_settings,
            get_startup_status,
            set_startup_status,
            get_system_theme,
        ])
        .run(tauri::generate_context!())
        .expect("error while running ReDesk");
}
