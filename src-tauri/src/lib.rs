use tracing_subscriber::EnvFilter;

#[tauri::command]
fn greet_app() -> &'static str {
    "ReDesk native shell ready"
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .try_init();

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(win) = tauri::Manager::get_webview_window(app, "main") {
                let _ = win.show();
                let _ = win.set_focus();
            }
        }))
        .invoke_handler(tauri::generate_handler![greet_app])
        .run(tauri::generate_context!())
        .expect("error while running ReDesk");
}
