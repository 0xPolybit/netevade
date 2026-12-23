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
    let addrs = ips.iter().map(|&ip| SocketAddr::new(ip, 443)).collect();
    proxy::connect_first(addrs, TIMEOUT).ok()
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

/// What Windows itself loads to spot networks with a sign-in page. Its `/redirect`
/// is made to be replaced by that page.
const TEST_SITE: &str = "www.msftconnecttest.com";

/// True if the network answers with a sign-in page instead of the site asked for.
pub fn login_page() -> bool {
    replaced((TEST_SITE, 80)).unwrap_or(false)
}

fn replaced(at: impl ToSocketAddrs) -> io::Result<bool> {
    let addr = at.to_socket_addrs()?.find(SocketAddr::is_ipv4);
    let addr = addr.ok_or_else(|| io::Error::other("no address"))?;
    let mut tcp = TcpStream::connect_timeout(&addr, TIMEOUT)?;
    tcp.set_read_timeout(Some(TIMEOUT))?;
    // In one write: some servers answer the first packet and hang up.
    let request = format!("GET /connecttest.txt HTTP/1.0\r\nHost: {TEST_SITE}\r\n\r\n");
    tcp.write_all(request.as_bytes())?;
    let mut page = Vec::new();
    // Whatever arrived before a timeout or reset is still worth reading.
    let _ = tcp.take(65_536).read_to_end(&mut page);
    let page = String::from_utf8_lossy(&page);
    // 511 means "sign in first". Other errors are more likely a broken network.
    let answered = page
        .split(' ')
        .nth(1)
        .is_some_and(|status| status.starts_with(['2', '3']) || status == "511");
    Ok(page.starts_with("HTTP/") && answered && !page.contains("Microsoft Connect Test"))
}

pub fn open_login_page() -> io::Result<()> {
    browse(&format!("http://{TEST_SITE}/redirect"))
}

/// Opens a page in the user's browser. Only for addresses fixed in the code.
pub fn browse(url: &str) -> io::Result<()> {
    std::process::Command::new("explorer")
        .arg(url)
        .spawn()
        .map(drop)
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

    #[test]
    fn tells_a_sign_in_page_from_the_real_one() {
        for (reply, expected) in [
            ("HTTP/1.1 200 OK\r\n\r\nMicrosoft Connect Test", false),
            (
                "HTTP/1.1 302 Found\r\nLocation: http://login.example\r\n\r\n",
                true,
            ),
            ("HTTP/1.1 200 OK\r\n\r\n<html>Welcome to campus Wi-Fi", true),
            ("HTTP/1.1 511 Network Authentication Required\r\n\r\n", true),
            ("HTTP/1.1 503 Service Unavailable\r\n\r\n", false),
            ("", false),
        ] {
            let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let at = server.local_addr().unwrap();
            std::thread::spawn(move || {
                let mut client = server.accept().unwrap().0;
                let _ = client.read(&mut [0; 512]);
                client.write_all(reply.as_bytes()).unwrap();
            });
            assert_eq!(replaced(at).unwrap(), expected, "{reply:?}");
        }
    }

    #[test]
    #[ignore = "needs the internet"]
    fn an_open_network_has_no_sign_in_page() {
        assert!(!replaced((TEST_SITE, 80)).unwrap());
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
