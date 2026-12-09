mod commands;
mod services;
mod tray;

use std::sync::Arc;

use redesk_core::identity::DeviceIdentityDto;
use redesk_core::protocol::DEFAULT_QUIC_PORT;
use redesk_storage::vault::Vault;
use tauri::{Manager, WindowEvent};
use tracing_subscriber::EnvFilter;

use crate::services::session::NetworkCoordinator;

pub struct AppState {
    pub coord: Arc<NetworkCoordinator>,
}

impl AppState {
    pub fn current_pairing_code_sync(&self) -> String {
        self.coord.pairing_code.lock().expect("pairing lock").clone()
    }

    pub fn toggle_accept_incoming_sync(&self) -> Result<bool, String> {
        let mut id = self.coord.identity.lock().expect("id lock");
        let next = !id.accept_incoming;
        self.coord
            .vault
            .set_accept_incoming(next)
            .map_err(|e| e.to_string())?;
        id.accept_incoming = next;
        Ok(next)
    }

    pub fn device_dto(&self) -> DeviceIdentityDto {
        let id = self.coord.identity.lock().expect("id lock");
        let lan_addresses = self.coord.lan_ips.lock().expect("lan lock").clone();
        let public_endpoint = self
            .coord
            .public_endpoint
            .lock()
            .expect("pub lock")
            .map(|s| s.to_string());
        let pairing_code = self.coord.pairing_code.lock().expect("pairing lock").clone();

        DeviceIdentityDto {
            peer_id: id.peer_id.clone(),
            display_name: id.display_name.clone(),
            fingerprint: id.keypair.fingerprint(),
            public_key_base64: id.keypair.public_key_base64(),
            quic_port: self.coord.node.local_addr.port(),
            lan_addresses,
            public_endpoint,
            pairing_code,
            has_access_pin: id.pin_hash.is_some(),
            accept_incoming: id.accept_incoming,
        }
    }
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

            let coord = NetworkCoordinator::initialize(app.handle().clone(), vault, stored);
            let state = Arc::new(AppState { coord });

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
                    .coord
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
            commands::device::get_device_info,
            commands::device::refresh_pairing_code,
            commands::device::set_access_pin,
            commands::device::set_accept_incoming,
            commands::device::list_lan_peers,
            commands::favorites::list_favorites,
            commands::favorites::pin_favorite,
            commands::favorites::update_favorite,
            commands::favorites::unpin_favorite,
            commands::session::connect_peer,
            commands::session::disconnect_session,
            commands::session::get_active_session,
            commands::session::respond_incoming_request,
            commands::session::list_host_monitors,
            commands::session::update_stream_quality,
            commands::session::send_remote_input,
            commands::session::subscribe_video_frames,
            commands::files::local_list_drives,
            commands::files::local_list_dir,
            commands::files::local_create_dir,
            commands::files::remote_list_drives,
            commands::files::remote_list_dir,
            commands::files::remote_create_dir,
            commands::files::start_file_upload,
            commands::files::start_file_download,
            commands::files::cancel_file_transfer,
            commands::settings::get_settings,
            commands::settings::save_settings,
            commands::settings::get_startup_status,
            commands::settings::set_startup_status,
            commands::settings::get_system_theme,
            commands::settings::list_trusted_devices,
            commands::settings::update_trusted_device_tier,
            commands::settings::revoke_trusted_device,
            commands::settings::list_session_history,
            commands::settings::clear_session_history,
        ])
        .run(tauri::generate_context!())
        .expect("error while running ReDesk");
}
