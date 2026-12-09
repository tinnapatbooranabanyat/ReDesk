use std::sync::Arc;

use redesk_core::permissions::PermissionTier;
use redesk_platform::startup::{get_startup_config, set_startup_config, StartupConfig};
use redesk_storage::vault::{AppSettingsDto, SessionHistoryDto, TrustedDeviceDto};
use tauri::State;

use crate::AppState;

#[tauri::command]
pub fn get_settings(state: State<'_, Arc<AppState>>) -> Result<AppSettingsDto, String> {
    let mut settings = state.coord.vault.get_settings().map_err(|e| e.to_string())?;
    if let Ok(startup) = get_startup_config() {
        settings.startup = startup;
    }
    Ok(settings)
}

#[tauri::command]
pub fn save_settings(
    state: State<'_, Arc<AppState>>,
    settings: AppSettingsDto,
) -> Result<(), String> {
    let _ = set_startup_config(settings.startup.enabled, settings.startup.start_minimized);
    state
        .coord
        .vault
        .set_accept_incoming(settings.accept_incoming)
        .map_err(|e| e.to_string())?;
    state.coord.identity.lock().expect("id lock").accept_incoming = settings.accept_incoming;
    state
        .coord
        .vault
        .save_settings(&settings)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_startup_status() -> Result<StartupConfig, String> {
    get_startup_config().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_startup_status(enabled: bool, start_minimized: bool) -> Result<StartupConfig, String> {
    set_startup_config(enabled, start_minimized).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_system_theme() -> bool {
    redesk_platform::theme::is_windows_dark_theme()
}

#[tauri::command]
pub fn list_trusted_devices(state: State<'_, Arc<AppState>>) -> Result<Vec<TrustedDeviceDto>, String> {
    state
        .coord
        .vault
        .list_trusted_devices()
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_trusted_device_tier(
    state: State<'_, Arc<AppState>>,
    peer_id: String,
    permission_tier: PermissionTier,
) -> Result<(), String> {
    state
        .coord
        .vault
        .update_trusted_device_tier(&peer_id, permission_tier)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn revoke_trusted_device(state: State<'_, Arc<AppState>>, peer_id: String) -> Result<(), String> {
    state
        .coord
        .vault
        .revoke_trusted_device(&peer_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_session_history(
    state: State<'_, Arc<AppState>>,
) -> Result<Vec<SessionHistoryDto>, String> {
    state
        .coord
        .vault
        .list_session_history(50)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn clear_session_history(state: State<'_, Arc<AppState>>) -> Result<(), String> {
    state
        .coord
        .vault
        .clear_session_history()
        .map_err(|e| e.to_string())
}
