mod autostart;
mod check;
mod glow;
mod monitor;
mod proxy;
mod sysproxy;
mod tray;
mod udp;
mod update;
mod watch;

use std::sync::Mutex;
use std::sync::atomic::Ordering::Relaxed;

use tauri::{Emitter, Manager};

/// Keeps a connect and a disconnect from interleaving.
static SWITCHING: Mutex<()> = Mutex::new(());

#[tauri::command]
fn set_options(fast: bool, secure_dns: bool, method: usize) {
    proxy::METHOD.store(method, Relaxed);
    proxy::FAST.store(fast, Relaxed);
    proxy::SECURE_DNS.store(secure_dns, Relaxed);
}

#[tauri::command]
fn autostart() -> bool {
    autostart::enabled()
}

#[tauri::command]
fn set_autostart(on: bool) -> Result<(), String> {
    autostart::set(on).map_err(|e| format!("Couldn't change the startup setting: {e}"))
}

#[tauri::command]
fn proxy_port() -> Option<u16> {
    proxy::running_port()
}

#[tauri::command]
async fn check_site(host: String) -> Result<&'static str, String> {
    if !proxy::is_name(&host) {
        return Err("That doesn't look like a site name.".into());
    }
    tauri::async_runtime::spawn_blocking(move || check::site(&host))
        .await
        .map_err(|e| format!("Couldn't run the check: {e}"))
}

/// The watched sites that don't load through the proxy right now.
#[tauri::command]
async fn failing_sites(hosts: Vec<String>) -> Vec<String> {
    tauri::async_runtime::spawn_blocking(move || {
        proxy::running_port().map_or_else(Vec::new, |port| check::failing(port, hosts))
    })
    .await
    .unwrap_or_default()
}

#[tauri::command]
async fn check_udp() -> Result<Vec<(&'static str, &'static str)>, String> {
    tauri::async_runtime::spawn_blocking(udp::check)
        .await
        .map_err(|e| format!("Couldn't run the check: {e}"))
}

#[tauri::command]
async fn login_page() -> bool {
    tauri::async_runtime::spawn_blocking(check::login_page)
        .await
        .unwrap_or(false)
}

#[tauri::command]
fn open_login_page() -> Result<(), String> {
    check::open_login_page().map_err(|e| format!("Couldn't open your browser: {e}"))
}

/// False when neither resolver answers. Successes are cached, so polling is cheap.
#[tauri::command]
async fn secure_dns_ok() -> bool {
    tauri::async_runtime::spawn_blocking(|| proxy::lookup("example.com").is_some())
        .await
        .unwrap_or(false)
}

#[tauri::command(async)]
fn connect() -> Result<(), String> {
    let _guard = SWITCHING.lock().unwrap_or_else(|e| e.into_inner());
    let port = proxy::port().map_err(|e| format!("Couldn't start the local proxy: {e}"))?;
    if !proxy::works(port) {
        return Err("Couldn't reach the internet through NetEvade. Nothing was changed.".into());
    }
    sysproxy::enable(port)?;
    monitor::reset();
    Ok(())
}

#[tauri::command(async)]
fn disconnect() -> Result<(), String> {
    let _guard = SWITCHING.lock().unwrap_or_else(|e| e.into_inner());
    sysproxy::restore().map_err(|e| format!("Couldn't restore the Windows proxy setting: {e}"))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Helper modes of the same program, with no window.
    match std::env::args().nth(1).as_deref() {
        Some("--watchdog") => {
            let _ = std::io::copy(&mut std::io::stdin(), &mut std::io::sink());
            let _ = sysproxy::restore();
            return;
        }
        Some("--restore") => {
            let _ = sysproxy::restore();
            return;
        }
        _ => {}
    }

    let app = tauri::Builder::default()
        // First, so a second copy exits before it can undo the first one's proxy.
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if !args.iter().any(|a| a == autostart::HIDDEN) {
                tray::show(app);
            }
        }))
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            // Clears anything a previous run left behind.
            sysproxy::restore()?;
            // Decoration only: the app works without it.
            let _ = glow::prepare(app.handle());
            // Needed: closing the window hides it, and the tray brings it back.
            tray::create(app.handle())?;
            watch::start(app.handle().clone());
            monitor::start();
            if !std::env::args().any(|a| a == autostart::HIDDEN) {
                tray::show(app.handle());
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            set_options,
            connect,
            disconnect,
            autostart,
            set_autostart,
            proxy_port,
            check_site,
            check_udp,
            failing_sites,
            login_page,
            open_login_page,
            secure_dns_ok,
            glow::pulse,
            monitor::traffic,
            tray::tray_state,
            tray::notify,
            update::check_update,
            update::open_releases
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(|app, event| match event {
        // Closing only hides: quitting is in the tray menu.
        tauri::RunEvent::WindowEvent {
            label,
            event: tauri::WindowEvent::CloseRequested { api, .. },
            ..
        } if label == "main" => {
            api.prevent_close();
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.hide();
                let _ = app.emit_to("main", "window-hidden", ());
            }
        }
        // The hidden overlay windows would otherwise keep the app running.
        tauri::RunEvent::WindowEvent {
            label,
            event: tauri::WindowEvent::Destroyed,
            ..
        } if label == "main" => app.exit(0),
        tauri::RunEvent::Exit => {
            let _ = sysproxy::restore();
        }
        _ => {}
    });
}
