//! Points Windows' HTTPS proxy at us, and always puts the old setting back:
//! on disconnect, on exit, by a watchdog if we crash, and at next logon after
//! a power cut.

#[cfg(windows)]
mod imp {
    use std::path::{Path, PathBuf};
    use std::process::{Child, Command, Stdio};
    use std::sync::Mutex;
    use std::{fs, io};

    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    const SETTINGS: &str = r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";
    const RUN_ONCE: &str = r"Software\Microsoft\Windows\CurrentVersion\RunOnce";
    const BACKUP: &str = r"Software\NetEvade\ProxyBackup";
    const KEPT: [&str; 2] = ["ProxyServer", "ProxyOverride"];
    const LOCAL: &str = "<local>;localhost;127.*;10.*;192.168.*;172.16.*;172.17.*;172.18.*;\
        172.19.*;172.20.*;172.21.*;172.22.*;172.23.*;172.24.*;172.25.*;172.26.*;172.27.*;\
        172.28.*;172.29.*;172.30.*;172.31.*";

    #[link(name = "wininet")]
    unsafe extern "system" {
        fn InternetSetOptionW(handle: *mut u8, option: u32, buffer: *mut u8, len: u32) -> i32;
    }

    /// Tells running programs to re-read the proxy settings.
    fn refresh() {
        const SETTINGS_CHANGED: u32 = 39;
        const REFRESH: u32 = 37;
        for option in [SETTINGS_CHANGED, REFRESH] {
            unsafe { InternetSetOptionW(std::ptr::null_mut(), option, std::ptr::null_mut(), 0) };
        }
    }

    pub fn enable(port: u16) -> Result<(), String> {
        restore().map_err(|e| format!("Couldn't reset the old proxy setting: {e}"))?;
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let set = || -> io::Result<bool> {
            let (settings, _) = hkcu.create_subkey(SETTINGS)?;
            let in_use = settings.get_value::<u32, _>("ProxyEnable").unwrap_or(0) != 0
                || settings
                    .get_value::<String, _>("AutoConfigURL")
                    .is_ok_and(|u| !u.is_empty());
            if in_use {
                return Ok(false);
            }
            let helper = recovery_exe()?;
            start_watchdog(&helper)?;
            let ours = format!("https=127.0.0.1:{port}");
            let (backup, _) = hkcu.create_subkey(BACKUP)?;
            for name in KEPT {
                if let Ok(old) = settings.get_value::<String, _>(name) {
                    backup.set_value(name, &old)?;
                }
            }
            backup.set_value("Ours", &ours)?;
            hkcu.create_subkey(RUN_ONCE)?.0.set_value(
                "NetEvadeRestore",
                &format!("\"{}\" --restore", helper.display()),
            )?;
            settings.set_value("ProxyServer", &ours)?;
            settings.set_value("ProxyOverride", &LOCAL)?;
            settings.set_value("ProxyEnable", &1u32)?;
            refresh();
            Ok(true)
        };
        match set() {
            Ok(true) => Ok(()),
            Ok(false) => Err(
                "Windows already uses a proxy. Turn it off in Settings > Network & \
                              internet > Proxy, then connect again."
                    .into(),
            ),
            Err(e) => {
                let _ = restore();
                Err(format!("Couldn't change the Windows proxy setting: {e}"))
            }
        }
    }

    /// True if we are connected but Windows no longer sends traffic to us.
    pub fn taken_over() -> bool {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        match (hkcu.open_subkey(SETTINGS), hkcu.open_subkey(BACKUP)) {
            (Ok(settings), Ok(backup)) => !points_at_us(&settings, &backup),
            _ => false,
        }
    }

    pub(super) fn points_at_us(settings: &RegKey, backup: &RegKey) -> bool {
        let text = |key: &RegKey, name| key.get_value::<String, _>(name).unwrap_or_default();
        settings.get_value::<u32, _>("ProxyEnable").unwrap_or(0) != 0
            && text(settings, "ProxyServer") == text(backup, "Ours")
            // A setup script wins over the proxy address.
            && text(settings, "AutoConfigURL").is_empty()
    }

    /// Undoes `enable`. Does nothing if we never changed anything.
    pub fn restore() -> io::Result<()> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let Ok(backup) = hkcu.open_subkey(BACKUP) else {
            return Ok(());
        };
        let (settings, _) = hkcu.create_subkey(SETTINGS)?;
        let ours: String = backup.get_value("Ours").unwrap_or_default();
        // If someone else has since set their own proxy, leave it alone.
        if settings
            .get_value::<String, _>("ProxyServer")
            .is_ok_and(|now| now == ours)
        {
            put_back(&settings, &backup)?;
            refresh();
        }
        hkcu.delete_subkey_all(BACKUP)?;
        if let Ok((run_once, _)) = hkcu.create_subkey(RUN_ONCE) {
            let _ = run_once.delete_value("NetEvadeRestore");
        }
        Ok(())
    }

    pub(super) fn put_back(settings: &RegKey, backup: &RegKey) -> io::Result<()> {
        settings.set_value("ProxyEnable", &0u32)?;
        for name in KEPT {
            match backup.get_value::<String, _>(name) {
                Ok(old) => settings.set_value(name, &old)?,
                Err(_) => match settings.delete_value(name) {
                    // Already gone, so there is nothing left to undo.
                    Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                    result => result?,
                },
            }
        }
        Ok(())
    }

    /// A copy of this program outside the install folder. Installers close whatever
    /// runs the installed file and then delete it; the copy survives both.
    fn recovery_exe() -> io::Result<PathBuf> {
        let base = std::env::var_os("LOCALAPPDATA")
            .ok_or_else(|| io::Error::other("LOCALAPPDATA is not set"))?;
        let copy = PathBuf::from(base).join(r"NetEvade-Recovery\netevade-restore.exe");
        refresh_copy(&std::env::current_exe()?, &copy)?;
        Ok(copy)
    }

    /// Writes only when the contents differ, as a running copy can't be replaced.
    pub(super) fn refresh_copy(from: &Path, to: &Path) -> io::Result<()> {
        let wanted = fs::read(from)?;
        if fs::read(to).is_ok_and(|have| have == wanted) {
            return Ok(());
        }
        if let Some(folder) = to.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::write(to, wanted)
    }

    /// A second process that restores the proxy when its stdin closes, which
    /// happens however this process dies.
    fn start_watchdog(helper: &Path) -> io::Result<()> {
        static WATCHDOG: Mutex<Option<Child>> = Mutex::new(None);
        let mut dog = WATCHDOG.lock().unwrap_or_else(|e| e.into_inner());
        if dog
            .as_mut()
            .is_some_and(|c| matches!(c.try_wait(), Ok(None)))
        {
            return Ok(());
        }
        *dog = Some(
            Command::new(helper)
                .arg("--watchdog")
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()?,
        );
        Ok(())
    }
}

#[cfg(windows)]
pub use imp::{enable, restore, taken_over};

#[cfg(not(windows))]
pub fn enable(_port: u16) -> Result<(), String> {
    Err("Connecting is only supported on Windows for now.".into())
}

#[cfg(not(windows))]
pub fn taken_over() -> bool {
    false
}

#[cfg(not(windows))]
pub fn restore() -> std::io::Result<()> {
    Ok(())
}

#[cfg(all(test, windows))]
mod tests {
    use std::fs;

    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    #[test]
    fn notices_a_takeover_and_puts_the_old_proxy_back() {
        let path = format!(r"Software\NetEvade-test-{}", std::process::id());
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let (settings, _) = hkcu.create_subkey(format!(r"{path}\settings")).unwrap();
        let (backup, _) = hkcu.create_subkey(format!(r"{path}\backup")).unwrap();
        settings.set_value("ProxyEnable", &1u32).unwrap();
        settings.set_value("ProxyServer", &"ours").unwrap();
        // ProxyOverride is in neither, as when the user clears it in Windows.
        backup.set_value("ProxyServer", &"theirs").unwrap();
        backup.set_value("Ours", &"ours").unwrap();
        let ours = || super::imp::points_at_us(&settings, &backup);
        let before = ours();
        settings
            .set_value("AutoConfigURL", &"http://x/pac")
            .unwrap();
        let with_script = ours();
        settings.delete_value("AutoConfigURL").unwrap();
        settings.set_value("ProxyServer", &"another").unwrap();
        let with_another = ours();
        settings.set_value("ProxyServer", &"ours").unwrap();
        settings.set_value("ProxyEnable", &0u32).unwrap();
        let switched_off = ours();
        let result = super::imp::put_back(&settings, &backup);
        let server: String = settings.get_value("ProxyServer").unwrap();
        let enabled: u32 = settings.get_value("ProxyEnable").unwrap();
        hkcu.delete_subkey_all(&path).unwrap();
        result.unwrap();
        assert_eq!((server.as_str(), enabled), ("theirs", 0));
        assert_eq!(
            (before, with_script, with_another, switched_off),
            (true, false, false, false)
        );
    }

    #[test]
    fn recovery_copy_follows_the_program() {
        let dir = std::env::temp_dir().join(format!("netevade-test-{}", std::process::id()));
        let (from, to) = (dir.join("app"), dir.join("copy").join("helper"));
        fs::create_dir_all(&dir).unwrap();
        for version in ["one", "one", "two"] {
            fs::write(&from, version).unwrap();
            super::imp::refresh_copy(&from, &to).unwrap();
            assert_eq!(fs::read_to_string(&to).unwrap(), version);
        }
        fs::remove_dir_all(&dir).unwrap();
    }
}
