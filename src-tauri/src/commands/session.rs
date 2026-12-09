use std::sync::Arc;

use redesk_capture::display::enumerate_monitors;
use redesk_core::permissions::PermissionTier;
use redesk_core::protocol::{InputEvent, MonitorInfo, StreamQualityConfig};
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::{AppHandle, Runtime, State};

use crate::services::session::SessionTelemetryDto;
use crate::AppState;

#[tauri::command]
pub async fn connect_peer<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, Arc<AppState>>,
    target: String,
    pin: Option<String>,
    mode: String,
) -> Result<SessionTelemetryDto, String> {
    let requested_tier = if mode == "files" {
        PermissionTier::FullAccess
    } else {
        state
            .coord
            .vault
            .get_settings()
            .map(|s| s.default_permission_tier)
            .unwrap_or(PermissionTier::FullAccess)
    };
    state
        .coord
        .connect_peer(app, &target, pin, requested_tier)
        .await
}

#[tauri::command]
pub async fn disconnect_session(state: State<'_, Arc<AppState>>) -> Result<(), String> {
    state.coord.disconnect_viewer().await;
    Ok(())
}

#[tauri::command]
pub async fn get_active_session(
    state: State<'_, Arc<AppState>>,
) -> Result<Option<SessionTelemetryDto>, String> {
    let guard = state.coord.viewer_session.lock().await;
    Ok(guard.as_ref().map(|s| s.telemetry.clone()))
}

#[tauri::command]
pub fn respond_incoming_request(
    state: State<'_, Arc<AppState>>,
    request_id: String,
    accepted: bool,
    permission_tier: PermissionTier,
    remember_device: bool,
) -> Result<(), String> {
    state.coord.submit_approval_decision(
        &request_id,
        accepted,
        permission_tier,
        remember_device,
    )
}

#[tauri::command]
pub fn list_host_monitors() -> Vec<MonitorInfo> {
    enumerate_monitors()
}

#[tauri::command]
pub async fn update_stream_quality(
    state: State<'_, Arc<AppState>>,
    quality: StreamQualityConfig,
) -> Result<(), String> {
    state.coord.update_viewer_quality(quality).await
}

#[tauri::command]
pub async fn send_remote_input(
    state: State<'_, Arc<AppState>>,
    input: InputEvent,
) -> Result<(), String> {
    state.coord.send_viewer_input(input).await
}

#[tauri::command]
pub fn subscribe_video_frames(
    state: State<'_, Arc<AppState>>,
    channel: Channel<InvokeResponseBody>,
) -> Result<(), String> {
    *state.coord.video_channel.lock().expect("video chan lock") = Some(channel);
    Ok(())
}
