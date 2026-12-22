//! The connect pulse: a transparent, click-through window over each monitor.

use std::{thread, time::Duration};

use tauri::{AppHandle, WebviewUrl, WebviewWindowBuilder};

/// Long enough for the page to load and its 1.4 s animation to finish.
const LIFETIME: Duration = Duration::from_secs(3);

/// Async on purpose: creating a window from a sync command deadlocks on Windows.
#[tauri::command(async)]
pub fn pulse(app: AppHandle) -> Result<(), String> {
    let mut windows = Vec::new();
    for (i, monitor) in app
        .available_monitors()
        .map_err(|e| e.to_string())?
        .iter()
        .enumerate()
    {
        // Visible from the start: a later show() would take keyboard focus.
        // Fails if the previous pulse is still up, which is fine to skip.
        let Ok(window) =
            WebviewWindowBuilder::new(&app, format!("glow-{i}"), WebviewUrl::default())
                .title("NetEvade glow")
                .transparent(true)
                .decorations(false)
                .shadow(false)
                .resizable(false)
                .always_on_top(true)
                .skip_taskbar(true)
                .focused(false)
                .focusable(false)
                .build()
        else {
            continue;
        };
        let shown = window
            .set_ignore_cursor_events(true)
            .and_then(|()| window.set_position(*monitor.position()))
            .and_then(|()| window.set_size(*monitor.size()));
        // Never leave a window up that might swallow clicks.
        if shown.is_err() {
            let _ = window.destroy();
            continue;
        }
        windows.push(window);
    }
    thread::sleep(LIFETIME);
    for window in windows {
        let _ = window.destroy();
    }
    Ok(())
}
