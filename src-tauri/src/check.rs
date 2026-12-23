//! Works out how, if at all, the network blocks a site. Connects directly,
//! never through the system proxy, so the answer is the same while connected.

use std::io::{self, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream, ToSocketAddrs};
use std::time::Duration;

use native_tls::TlsConnector;

use crate::proxy::{self, Method};

const TIMEOUT: Duration = Duration::from_secs(5);

/// Breaks up the first TLS record written, as the proxy would.
struct Split<'a> {
    tcp: TcpStream,
    hello: Option<(&'a str, Method)>,
}

impl Read for Split<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.tcp.read(buf)
    }
}

impl Write for Split<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self.hello.take() {
            Some((host, method)) if buf.len() > 5 && buf[0] == 0x16 => {
                proxy::write_hello(&mut self.tcp, buf, host, method)?;
                Ok(buf.len())
            }
            _ => self.tcp.write(buf),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        self.tcp.flush()
    }
}

fn open(ips: &[IpAddr]) -> Option<TcpStream> {
    ips.iter()
        .find_map(|&ip| TcpStream::connect_timeout(&SocketAddr::new(ip, 443), TIMEOUT).ok())
}

/// True if a TLS handshake completes with a certificate that matches `host`.
fn handshake(host: &str, ips: &[IpAddr], method: Option<Method>) -> bool {
    let attempt = || -> Option<()> {
        let tcp = open(ips)?;
        tcp.set_read_timeout(Some(TIMEOUT)).ok()?;
        tcp.set_nodelay(true).ok()?;
        let stream = Split {
            tcp,
            hello: method.map(|m| (host, m)),
        };
        TlsConnector::new()
            .ok()?
            .connect(host, stream)
            .ok()
            .map(drop)
    };
    attempt().is_some()
}

/// True if any method the proxy would use gets through.
fn gets_past(host: &str, ips: &[IpAddr]) -> bool {
    proxy::methods(host)
        .into_iter()
        .any(|m| handshake(host, ips, Some(m)))
}

/// "works", "name" (the proxy gets past it), "dns" (needs Secure DNS),
/// "address" or "failed".
pub fn site(host: &str) -> &'static str {
    let system: Vec<IpAddr> = (host, 443)
        .to_socket_addrs()
        .map(|addrs| addrs.map(|a| a.ip()).collect())
        .unwrap_or_default();
    if handshake(host, &system, None) {
        return "works";
    }
    if gets_past(host, &system) {
        return "name";
    }
    // Only now ask Cloudflare for the real address.
    let Some(real) = proxy::lookup(host) else {
        return "failed";
    };
    if handshake(host, &real, None) || gets_past(host, &real) {
        "dns"
    } else if open(&real).is_none() {
        "address"
    } else {
        "failed"
    }
}

/// Which of `hosts` don't load through the running proxy.
pub fn failing(port: u16, hosts: Vec<String>) -> Vec<String> {
    std::thread::scope(|scope| {
        let checks: Vec<_> = hosts
            .into_iter()
            .filter(|host| proxy::is_name(host))
            // The window sends no more than this either; see WATCH_LIMIT.
            .take(20)
            .map(|host| scope.spawn(move || (!proxy::reaches(port, &host)).then_some(host)))
            .collect();
        checks
            .into_iter()
            .filter_map(|check| check.join().ok().flatten())
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_names_are_checked() {
        assert!(proxy::is_name("store.steampowered.com"));
        for bad in ["", "localhost", "1.1.1.1", "a.com/x", "a.com\r\nX: y"] {
            assert!(!proxy::is_name(bad), "{bad:?}");
        }
    }

    #[test]
    fn reports_names_that_do_not_load() {
        // Nothing listens on port 1, so every real name fails and junk is skipped.
        let hosts = ["a.example", "not a site", "b.example"].map(String::from);
        assert_eq!(failing(1, hosts.to_vec()), ["a.example", "b.example"]);
    }

    /// `NETEVADE_SITE=blocked.example cargo test -- --ignored --nocapture`
    #[test]
    #[ignore = "needs the internet"]
    fn diagnoses_site() {
        let sites = std::env::var("NETEVADE_SITE").unwrap_or_else(|_| "example.com".into());
        for host in sites.split(',') {
            println!("{host}: {}", site(host));
        }
    }
}
