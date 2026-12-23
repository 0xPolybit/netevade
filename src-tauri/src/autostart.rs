//! "Start with Windows", as a per-user Run entry.

/// Passed at sign-in: start in the tray without opening the window.
pub const HIDDEN: &str = "--hidden";

#[cfg(windows)]
mod imp {
    use std::io;
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

    pub fn enabled() -> bool {
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(RUN)
            .and_then(|k| k.get_value::<String, _>("NetEvade"))
            .is_ok()
    }

    pub fn set(on: bool) -> io::Result<()> {
        let (run, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(RUN)?;
        if on {
            let exe = std::env::current_exe()?;
            run.set_value(
                "NetEvade",
                &format!("\"{}\" {}", exe.display(), super::HIDDEN),
            )
        } else if enabled() {
            run.delete_value("NetEvade")
        } else {
            Ok(())
        }
    }
}

#[cfg(windows)]
pub use imp::{enabled, set};

#[cfg(not(windows))]
pub fn enabled() -> bool {
    false
}

#[cfg(not(windows))]
pub fn set(_on: bool) -> std::io::Result<()> {
    Err(std::io::Error::other("only supported on Windows"))
}
