use std::sync::Arc;

use redesk_storage::vault::{FavoriteDeviceDto, FavoriteInput, FavoriteUpdateInput};
use tauri::State;

use crate::AppState;

#[tauri::command]
pub fn list_favorites(state: State<'_, Arc<AppState>>) -> Result<Vec<FavoriteDeviceDto>, String> {
    let mut favs = state.coord.vault.list_favorites().map_err(|e| e.to_string())?;
    let lan_peers = state
        .coord
        .mdns
        .lock()
        .expect("mdns lock")
        .as_ref()
        .map(|s| s.snapshot())
        .unwrap_or_default();

    for fav in &mut favs {
        fav.is_online_lan = lan_peers.iter().any(|peer| {
            peer.peer_id == fav.peer_id
                || peer.addresses.iter().any(|addr| addr == &fav.host_address)
        });
    }
    Ok(favs)
}

#[tauri::command]
pub fn pin_favorite(
    state: State<'_, Arc<AppState>>,
    payload: FavoriteInput,
) -> Result<FavoriteDeviceDto, String> {
    state
        .coord
        .vault
        .pin_favorite(payload)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_favorite(
    state: State<'_, Arc<AppState>>,
    payload: FavoriteUpdateInput,
) -> Result<FavoriteDeviceDto, String> {
    state
        .coord
        .vault
        .update_favorite(payload)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn unpin_favorite(state: State<'_, Arc<AppState>>, id: String) -> Result<(), String> {
    state
        .coord
        .vault
        .unpin_favorite(&id)
        .map_err(|e| e.to_string())
}
