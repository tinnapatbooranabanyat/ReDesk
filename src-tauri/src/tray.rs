use std::sync::Arc;

use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, Runtime,
};

use crate::AppState;

pub const TRAY_OPEN: &str = "tray_open";
pub const TRAY_COPY_PAIRING: &str = "tray_copy_pairing";
pub const TRAY_TOGGLE_INCOMING: &str = "tray_toggle_incoming";
pub const TRAY_QUIT: &str = "tray_quit";

pub fn setup_tray<R: Runtime>(app: &AppHandle<R>, state: Arc<AppState>) -> tauri::Result<()> {
    let open_item = MenuItem::with_id(app, TRAY_OPEN, "Open ReDesk", true, None::<&str>)?;
    let copy_item = MenuItem::with_id(
        app,
        TRAY_COPY_PAIRING,
        "Copy STUN Pairing Code",
        true,
        None::<&str>,
    )?;
    let toggle_item = MenuItem::with_id(
        app,
        TRAY_TOGGLE_INCOMING,
        "Toggle Accept Incoming Connections",
        true,
        None::<&str>,
    )?;
    let quit_item = MenuItem::with_id(app, TRAY_QUIT, "Quit ReDesk", true, None::<&str>)?;

    let menu = Menu::with_items(app, &[&open_item, &copy_item, &toggle_item, &quit_item])?;

    let mut builder = TrayIconBuilder::with_id("redesk-tray")
        .menu(&menu)
        .tooltip("ReDesk — P2P Remote Desktop")
        .show_menu_on_left_click(false)
        .on_menu_event(move |app_handle, event| match event.id.as_ref() {
            TRAY_OPEN => show_main_window(app_handle),
            TRAY_COPY_PAIRING => {
                let code = state.current_pairing_code_sync();
                let _ = app_handle.emit("tray-copy-pairing-code", code);
                show_main_window(app_handle);
            }
            TRAY_TOGGLE_INCOMING => {
                if let Ok(next) = state.toggle_accept_incoming_sync() {
                    let _ = app_handle.emit("accept-incoming-changed", next);
                }
            }
            TRAY_QUIT => {
                app_handle.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder.build(app)?;
    Ok(())
}

pub fn show_main_window<R: Runtime>(app: &AppHandle<R>) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
    }
}
