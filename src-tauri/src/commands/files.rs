use std::sync::Arc;

use redesk_core::protocol::{DriveInfo, FileEntry};
use redesk_platform::fs::{create_directory, list_directory, list_drives};
use tauri::{AppHandle, Runtime, State};

use crate::AppState;

#[tauri::command]
pub fn local_list_drives() -> Vec<DriveInfo> {
    list_drives()
}

#[tauri::command]
pub fn local_list_dir(path: String) -> Result<Vec<FileEntry>, String> {
    list_directory(&path).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn local_create_dir(path: String) -> Result<(), String> {
    create_directory(&path).map(|_| ()).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn remote_list_drives(state: State<'_, Arc<AppState>>) -> Result<Vec<DriveInfo>, String> {
    state.coord.remote_list_drives().await
}

#[tauri::command]
pub async fn remote_list_dir(
    state: State<'_, Arc<AppState>>,
    path: String,
) -> Result<Vec<FileEntry>, String> {
    state.coord.remote_list_dir(&path).await
}

#[tauri::command]
pub async fn remote_create_dir(
    state: State<'_, Arc<AppState>>,
    path: String,
) -> Result<(), String> {
    state.coord.remote_create_dir(&path).await
}

#[tauri::command]
pub async fn start_file_upload<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, Arc<AppState>>,
    local_path: String,
    remote_dir: String,
) -> Result<String, String> {
    state
        .coord
        .start_upload(app, local_path, remote_dir)
        .await
}

#[tauri::command]
pub async fn start_file_download<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, Arc<AppState>>,
    remote_path: String,
    local_dir: String,
) -> Result<String, String> {
    state
        .coord
        .start_download(app, remote_path, local_dir)
        .await
}

#[tauri::command]
pub fn cancel_file_transfer(
    state: State<'_, Arc<AppState>>,
    transfer_id: String,
) -> Result<(), String> {
    state.coord.cancel_transfer(&transfer_id);
    Ok(())
}
