//! Looks for a newer release, only if the user has turned that on in Settings.
//! Never downloads anything: the user gets it from the releases page.

use std::io::{Read, Write};

use crate::{check, proxy};

const SITE: &str = "github.com";
const RELEASES: &str = "/0xPolybit/netevade/releases";

type Version = (u32, u32, u32);

fn parse(text: &str) -> Option<Version> {
    let mut parts = text.split('.').map(|part| part.parse().ok());
    let version = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(version)
}

/// The highest version the feed lists, if it is above `current`. Links inside
/// release notes are escaped, so they don't match.
fn newer(feed: &str, current: &str) -> Option<String> {
    let link = format!("href=\"https://{SITE}{RELEASES}/tag/v");
    let (a, b, c) = feed
        .split(&link)
        .skip(1)
        .filter_map(|rest| parse(rest.split('"').next()?))
        .max()?;
    (Some((a, b, c)) > parse(current)).then(|| format!("{a}.{b}.{c}"))
}

/// Read through the proxy, since GitHub is a site networks block. The feed also
/// lists pre-releases and, unlike GitHub's API, has no small limit per network.
fn feed() -> Option<String> {
    let mut tls = proxy::open(proxy::port().ok()?, SITE, SITE)?;
    write!(
        tls,
        "GET {RELEASES}.atom HTTP/1.0\r\nHost: {SITE}\r\nUser-Agent: NetEvade\r\n\r\n"
    )
    .ok()?;
    let mut page = Vec::new();
    // An unclean TLS close still leaves the newest releases, which come first.
    let _ = tls.take(262_144).read_to_end(&mut page);
    let page = String::from_utf8_lossy(&page).into_owned();
    let ok = page.split(' ').nth(1) == Some("200") && page.contains("<feed");
    ok.then_some(page)
}

/// The version to update to, if there is one.
#[tauri::command]
pub async fn check_update() -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        feed().map(|page| newer(&page, env!("CARGO_PKG_VERSION")))
    })
    .await
    .ok()
    .flatten()
    .ok_or_else(|| "Couldn't reach GitHub to check for updates.".into())
}

#[tauri::command]
pub fn open_releases() -> Result<(), String> {
    check::browse(&format!("https://{SITE}{RELEASES}"))
        .map_err(|e| format!("Couldn't open your browser: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_only_newer_releases() {
        let link = |v| format!("<link href=\"https://{SITE}{RELEASES}/tag/v{v}\"/>");
        // The last one is inside release notes.
        let feed = link("0.2.0")
            + &link("0.10.0")
            + &link("1.0-beta")
            + "href=&quot;https://github.com/0xPolybit/netevade/releases/tag/v9.9.9&quot;";
        assert_eq!(newer(&feed, "0.9.0").as_deref(), Some("0.10.0"));
        assert_eq!(newer(&feed, "0.10.0"), None);
        assert_eq!(newer(&feed, "0.11.0"), None);
        assert_eq!(newer("<feed></feed>", "0.1.0"), None);
    }

    #[test]
    #[ignore = "needs the internet"]
    fn reads_the_real_feed() {
        let feed = feed().unwrap();
        assert!(newer(&feed, "0.1.0").is_some());
        assert_eq!(newer(&feed, "999.0.0"), None);
    }
}
