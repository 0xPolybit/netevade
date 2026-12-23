//! The tray icon. The window decides what state we are in and reports it here.

use tauri::image::Image;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, Wry};
use tauri_plugin_notification::NotificationExt;

const OFF: Image = tauri::include_image!("icons/tray/off.png");
const BUSY: Image = tauri::include_image!("icons/tray/busy.png");
const ON: Image = tauri::include_image!("icons/tray/on.png");
const PROBLEM: Image = tauri::include_image!("icons/tray/problem.png");

struct Toggle(MenuItem<Wry>);

pub fn show(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let item = |id, text| MenuItem::with_id(app, id, text, true, None::<&str>);
    let toggle = item("toggle", "Connect")?;
    let menu = Menu::with_items(
        app,
        &[
            &toggle,
            &item("open", "Open NetEvade")?,
            &item("quit", "Quit")?,
        ],
    )?;
    TrayIconBuilder::with_id("main")
        .icon(OFF)
        .tooltip("NetEvade: disconnected")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "toggle" => {
                let _ = app.emit_to("main", "tray-toggle", ());
            }
            "open" => show(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show(tray.app_handle());
            }
        })
        .build(app)?;
    app.manage(Toggle(toggle));
    Ok(())
}

/// A Windows notification, unless the window is already in front to show it.
#[tauri::command]
pub fn notify(app: AppHandle, message: String) -> Result<(), String> {
    let in_front = app
        .get_webview_window("main")
        .is_some_and(|w| w.is_visible().unwrap_or(false) && w.is_focused().unwrap_or(false));
    if in_front {
        return Ok(());
    }
    app.notification()
        .builder()
        .title("NetEvade")
        .body(message)
        .show()
        .map_err(|e| format!("Couldn't show a notification: {e}"))
}

#[tauri::command]
pub fn tray_state(app: AppHandle, state: &str) -> Result<(), String> {
    let (icon, status, action) = match state {
        "off" => (OFF, "disconnected", "Connect"),
        "busy" => (BUSY, "working…", "Connect"),
        "on" => (ON, "connected", "Disconnect"),
        "problem" => (PROBLEM, "connected, but blocked", "Disconnect"),
        _ => return Err("Unknown tray state.".into()),
    };
    let update = || -> tauri::Result<()> {
        if let Some(tray) = app.tray_by_id("main") {
            tray.set_icon(Some(icon))?;
            tray.set_tooltip(Some(format!("NetEvade: {status}")))?;
        }
        let toggle = app.state::<Toggle>();
        toggle.0.set_text(action)?;
        toggle.0.set_enabled(state != "busy")
    };
    update().map_err(|e| format!("Couldn't update the tray icon: {e}"))
}
