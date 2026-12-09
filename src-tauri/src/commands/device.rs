use std::sync::Arc;

use redesk_core::identity::DeviceIdentityDto;
use redesk_net::discovery::LanPeerDto;
use tauri::State;

use crate::AppState;

#[tauri::command]
pub fn get_device_info(state: State<'_, Arc<AppState>>) -> DeviceIdentityDto {
    state.device_dto()
}

#[tauri::command]
pub fn refresh_pairing_code(state: State<'_, Arc<AppState>>) -> DeviceIdentityDto {
    let _ = state.coord.refresh_pairing_code();
    state.device_dto()
}

#[tauri::command]
pub fn set_access_pin(
    state: State<'_, Arc<AppState>>,
    pin: Option<String>,
) -> Result<DeviceIdentityDto, String> {
    state
        .coord
        .vault
        .set_access_pin(pin.as_deref())
        .map_err(|e| e.to_string())?;
    let mut id = state.coord.identity.lock().expect("id lock");
    let reloaded = state
        .coord
        .vault
        .get_or_create_identity(&id.display_name, id.quic_port)
        .map_err(|e| e.to_string())?;
    *id = reloaded;
    drop(id);
    Ok(state.device_dto())
}

#[tauri::command]
pub fn set_accept_incoming(state: State<'_, Arc<AppState>>, accept: bool) -> Result<(), String> {
    state
        .coord
        .vault
        .set_accept_incoming(accept)
        .map_err(|e| e.to_string())?;
    state.coord.identity.lock().expect("id lock").accept_incoming = accept;
    Ok(())
}

#[tauri::command]
pub fn list_lan_peers(state: State<'_, Arc<AppState>>) -> Vec<LanPeerDto> {
    state
        .coord
        .mdns
        .lock()
        .expect("mdns lock")
        .as_ref()
        .map(|svc| svc.snapshot())
        .unwrap_or_default()
}
