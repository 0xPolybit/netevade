//! The connect pulse: a transparent, click-through window over each monitor,
//! loaded ahead of time and kept hidden so the pulse starts on the click.

use std::collections::HashSet;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::{thread, time::Duration};

use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Manager, Monitor, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

/// A little longer than the CSS animation.
const SHOWN_FOR: Duration = Duration::from_millis(1400);
const START: &str = "document.querySelector('.edge-glow')?.remove();\
    document.body.insertAdjacentHTML('beforeend', '<div class=\"edge-glow\"></div>')";

/// Labels of the overlays whose page has finished loading.
static LOADED: Mutex<Option<HashSet<String>>> = Mutex::new(None);

fn loaded(label: &str) -> bool {
    let set = LOADED.lock().unwrap_or_else(|e| e.into_inner());
    set.as_ref().is_some_and(|s| s.contains(label))
}

fn overlay(app: &AppHandle, index: usize) -> tauri::Result<WebviewWindow> {
    let label = format!("glow-{index}");
    if let Some(window) = app.get_webview_window(&label) {
        return Ok(window);
    }
    let window = WebviewWindowBuilder::new(app, label, WebviewUrl::default())
        .title("NetEvade glow")
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .focusable(false)
        .visible(false)
        .on_page_load(|window, page| {
            if page.event() == PageLoadEvent::Finished {
                let mut set = LOADED.lock().unwrap_or_else(|e| e.into_inner());
                set.get_or_insert_default().insert(window.label().into());
            }
        })
        .build()?;
    window.set_ignore_cursor_events(true)?;
    Ok(window)
}

/// Loads the overlays at startup.
pub fn prepare(app: &AppHandle) -> tauri::Result<()> {
    for index in 0..app.available_monitors()?.len() {
        overlay(app, index)?;
    }
    Ok(())
}

/// Shows without taking keyboard focus, which Tauri's `show` would.
#[cfg(windows)]
fn show(window: &WebviewWindow, monitor: &Monitor) -> tauri::Result<()> {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn SetWindowPos(
            window: *mut std::ffi::c_void,
            after: isize,
            x: i32,
            y: i32,
            width: i32,
            height: i32,
            flags: u32,
        ) -> i32;
    }
    const TOPMOST: isize = -1;
    const NO_ACTIVATE: u32 = 0x0010;
    const SHOW: u32 = 0x0040;
    let (at, size) = (monitor.position(), monitor.size());
    let hwnd = window.hwnd()?.0;
    unsafe {
        SetWindowPos(
            hwnd,
            TOPMOST,
            at.x,
            at.y,
            size.width as i32,
            size.height as i32,
            NO_ACTIVATE | SHOW,
        )
    };
    Ok(())
}

#[cfg(windows)]
fn hide(window: &WebviewWindow) {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn ShowWindow(window: *mut std::ffi::c_void, command: i32) -> i32;
    }
    if let Ok(hwnd) = window.hwnd() {
        unsafe { ShowWindow(hwnd.0, 0) };
    }
}

#[cfg(not(windows))]
fn show(window: &WebviewWindow, monitor: &Monitor) -> tauri::Result<()> {
    window.set_position(*monitor.position())?;
    window.set_size(*monitor.size())?;
    window.show()
}

#[cfg(not(windows))]
fn hide(window: &WebviewWindow) {
    let _ = window.hide();
}

/// Async on purpose: creating a window from a sync command deadlocks on Windows.
#[tauri::command(async)]
pub fn pulse(app: AppHandle) -> Result<(), String> {
    static LATEST: AtomicU64 = AtomicU64::new(0);
    let this = LATEST.fetch_add(1, Relaxed) + 1;
    let mut shown = Vec::new();
    let monitors = app.available_monitors().map_err(|e| e.to_string())?;
    for (index, monitor) in monitors.iter().enumerate() {
        let window = overlay(&app, index).map_err(|e| e.to_string())?;
        // Only matters for "connect on launch", or a monitor plugged in since.
        for _ in 0..60 {
            if loaded(window.label()) {
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
        let started = window.eval(START).and_then(|()| show(&window, monitor));
        if started.is_ok() {
            shown.push(window);
        }
    }
    thread::sleep(SHOWN_FOR);
    // A newer pulse owns the windows now and will hide them itself.
    if LATEST.load(Relaxed) == this {
        shown.iter().for_each(hide);
    }
    Ok(())
}
