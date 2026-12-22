//! Local HTTPS (CONNECT) proxy that splits each ClientHello inside the site name,
//! so a filter reading single TLS records never sees the name whole.

use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::net::{IpAddr, Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::{LazyLock, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use native_tls::TlsConnector;

/// Fast: both records in one packet. Otherwise each record is sent on its own.
pub static FAST: AtomicBool = AtomicBool::new(false);
/// Opt-in: look names up over HTTPS (see `RESOLVERS`) instead of the network's DNS.
pub static SECURE_DNS: AtomicBool = AtomicBool::new(false);

static PORT: Mutex<Option<u16>> = Mutex::new(None);

/// The port, if the proxy has been started.
pub fn running_port() -> Option<u16> {
    *PORT.lock().unwrap_or_else(|e| e.into_inner())
}

/// Starts the proxy on first use. It stays up for the life of the app, so
/// disconnecting never cuts tunnels that are still in use.
pub fn port() -> io::Result<u16> {
    let mut port = PORT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(p) = *port {
        return Ok(p);
    }
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let p = listener.local_addr()?.port();
    // shortcut: two threads per tunnel; move to tokio if thread count ever matters.
    thread::spawn(move || {
        for client in listener.incoming().flatten() {
            thread::spawn(move || {
                let _ = tunnel(client);
            });
        }
    });
    *port = Some(p);
    Ok(p)
}

/// Reads an HTTP head without consuming anything after the blank line.
fn read_head(stream: &mut TcpStream) -> io::Result<String> {
    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        if head.len() > 8192 {
            return Err(io::Error::other("request head too long"));
        }
        stream.read_exact(&mut byte)?;
        head.push(byte[0]);
    }
    Ok(String::from_utf8_lossy(&head).into_owned())
}

fn target(head: &str) -> Option<(&str, u16)> {
    let mut words = head.split_whitespace();
    if words.next()? != "CONNECT" {
        return None;
    }
    let (host, port) = words.next()?.rsplit_once(':')?;
    Some((host.trim_matches(['[', ']']), port.parse().ok()?))
}

fn tunnel(mut client: TcpStream) -> io::Result<()> {
    client.set_read_timeout(Some(Duration::from_secs(10)))?;
    let head = read_head(&mut client)?;
    let Some((host, port)) = target(&head) else {
        return client.write_all(b"HTTP/1.1 405 Method Not Allowed\r\n\r\n");
    };
    let mut server = match dial(host, port) {
        Ok(s) => s,
        Err(e) => {
            client.write_all(b"HTTP/1.1 502 Bad Gateway\r\n\r\n")?;
            return Err(e);
        }
    };
    server.set_nodelay(true)?;
    client.write_all(b"HTTP/1.1 200 Connection established\r\n\r\n")?;
    // Browsers open spare tunnels and stay quiet on them for a while.
    client.set_read_timeout(None)?;

    let (mut from_server, mut to_client) = (server.try_clone()?, client.try_clone()?);
    thread::spawn(move || {
        let _ = io::copy(&mut from_server, &mut to_client);
        let _ = to_client.shutdown(Shutdown::Write);
    });

    let result = send_hello(&mut client, &mut server, host)
        .and_then(|()| io::copy(&mut client, &mut server).map(drop));
    let _ = server.shutdown(Shutdown::Write);
    result
}

/// Forwards the first message, split in two if it is a TLS ClientHello.
fn send_hello(client: &mut TcpStream, server: &mut TcpStream, host: &str) -> io::Result<()> {
    let mut record = vec![0u8; 5];
    client.read_exact(&mut record)?;
    let len = u16::from_be_bytes([record[3], record[4]]) as usize;
    if record[0] != 0x16 || len > 16_640 {
        return server.write_all(&record);
    }
    record.resize(5 + len, 0);
    client.read_exact(&mut record[5..])?;

    write_hello(server, &record, host)
}

/// Sends a ClientHello record the way the current mode does.
pub fn write_hello(server: &mut impl Write, record: &[u8], host: &str) -> io::Result<()> {
    let parts = split(record, host);
    if FAST.load(Relaxed) {
        return server.write_all(&parts.concat());
    }
    for part in parts {
        server.write_all(&part)?;
        thread::sleep(Duration::from_millis(30));
    }
    Ok(())
}

/// Re-frames one TLS record as two, cutting through the middle of the site name.
fn split(record: &[u8], host: &str) -> Vec<Vec<u8>> {
    let body = &record[5..];
    if body.len() < 2 || host.is_empty() {
        return vec![record.to_vec()];
    }
    let cut = body
        .windows(host.len())
        .position(|w| w.eq_ignore_ascii_case(host.as_bytes()))
        .map_or(1, |at| at + host.len() / 2)
        .clamp(1, body.len() - 1);
    [&body[..cut], &body[cut..]]
        .map(|piece| {
            let mut out = record[..3].to_vec();
            out.extend((piece.len() as u16).to_be_bytes());
            out.extend(piece);
            out
        })
        .to_vec()
}

fn dial(host: &str, port: u16) -> io::Result<TcpStream> {
    let secure = SECURE_DNS.load(Relaxed).then(|| lookup(host)).flatten();
    let addrs: Vec<SocketAddr> = match secure {
        Some(ips) => ips
            .into_iter()
            .map(|ip| SocketAddr::new(ip, port))
            .collect(),
        None => (host, port).to_socket_addrs()?.collect(),
    };
    let mut last = io::Error::other("no address for host");
    for addr in addrs {
        match TcpStream::connect_timeout(&addr, Duration::from_secs(8)) {
            Ok(s) => return Ok(s),
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// A plain host name. Names go into request lines, so nothing else gets through.
pub fn is_name(host: &str) -> bool {
    host.len() <= 253
        && host.contains('.')
        && host.parse::<IpAddr>().is_err()
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-._".contains(&b))
}

type Cache = HashMap<String, (Instant, Vec<IpAddr>)>;

/// DNS over HTTPS. None means "use the system resolver".
pub fn lookup(host: &str) -> Option<Vec<IpAddr>> {
    static CACHE: LazyLock<Mutex<Cache>> = LazyLock::new(Default::default);
    if !is_name(host) {
        return None;
    }
    let cached = CACHE.lock().ok()?.get(host).cloned();
    if let Some((at, ips)) = cached {
        // shortcut: fixed 5 minutes instead of each record's TTL.
        if at.elapsed() < Duration::from_secs(300) {
            return Some(ips);
        }
    }
    let ips = ask(host)?;
    if ips.is_empty() {
        return None;
    }
    CACHE
        .lock()
        .ok()?
        .insert(host.into(), (Instant::now(), ips.clone()));
    Some(ips)
}

/// Address, TLS name and path of each DNS-over-HTTPS service.
const RESOLVERS: [([u8; 4], &str, &str); 2] = [
    ([1, 1, 1, 1], "cloudflare-dns.com", "/dns-query"),
    ([8, 8, 8, 8], "dns.google", "/resolve"),
];

/// Asks the resolver that last answered, then the other. None if neither does.
fn ask(host: &str) -> Option<Vec<IpAddr>> {
    static PREFERRED: AtomicUsize = AtomicUsize::new(0);
    // With both unreachable, don't make every new tunnel wait for them again.
    static GAVE_UP: Mutex<Option<Instant>> = Mutex::new(None);
    if GAVE_UP
        .lock()
        .ok()?
        .is_some_and(|at| at.elapsed() < Duration::from_secs(25))
    {
        return None;
    }
    let first = PREFERRED.load(Relaxed);
    let answer = (0..RESOLVERS.len()).find_map(|n| {
        let at = (first + n) % RESOLVERS.len();
        let ips = query(RESOLVERS[at], host)?;
        PREFERRED.store(at, Relaxed);
        Some(ips)
    });
    *GAVE_UP.lock().ok()? = answer.is_none().then(Instant::now);
    answer
}

fn query((ip, name, path): ([u8; 4], &str, &str), host: &str) -> Option<Vec<IpAddr>> {
    // Both resolvers must fit inside the 10s that `reaches` waits.
    let timeout = Duration::from_secs(3);
    let tcp = TcpStream::connect_timeout(&SocketAddr::from((ip, 443)), timeout).ok()?;
    tcp.set_read_timeout(Some(timeout)).ok()?;
    let mut tls = TlsConnector::new().ok()?.connect(name, tcp).ok()?;
    write!(
        tls,
        "GET {path}?name={host}&type=A HTTP/1.0\r\nHost: {name}\r\n\
         Accept: application/dns-json\r\n\r\n"
    )
    .ok()?;
    let mut reply = Vec::new();
    // An unclean TLS close still leaves a complete body behind.
    let _ = tls.take(65_536).read_to_end(&mut reply);
    addresses(&String::from_utf8_lossy(&reply))
}

/// None if the reply isn't a DNS answer. Empty if the name has no address.
fn addresses(reply: &str) -> Option<Vec<IpAddr>> {
    let json: serde_json::Value = serde_json::from_str(reply.split_once("\r\n\r\n")?.1).ok()?;
    // 0 is success, 3 is "no such name"; anything else is the resolver failing.
    if !matches!(json["Status"].as_u64(), Some(0 | 3)) {
        return None;
    }
    let answers = json["Answer"].as_array().into_iter().flatten();
    Some(
        answers
            .filter(|a| a["type"] == 1)
            .filter_map(|a| a["data"].as_str()?.parse().ok())
            .collect(),
    )
}

/// True if a real TLS handshake with `host` completes through the proxy.
fn reaches(port: u16, host: &str) -> bool {
    let attempt = || -> Option<()> {
        let mut s = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).ok()?;
        s.set_read_timeout(Some(Duration::from_secs(10))).ok()?;
        write!(s, "CONNECT {host}:443 HTTP/1.1\r\n\r\n").ok()?;
        read_head(&mut s)
            .ok()?
            .starts_with("HTTP/1.1 200")
            .then_some(())?;
        TlsConnector::new().ok()?.connect(host, s).ok().map(drop)
    };
    attempt().is_some()
}

/// Proves traffic gets through before Windows is pointed at the proxy.
pub fn works(port: u16) -> bool {
    ["www.cloudflare.com", "www.google.com"]
        .iter()
        .any(|h| reaches(port, h))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_cuts_the_name_and_keeps_the_payload() {
        let body = b"....example.com....";
        let mut record = vec![0x16, 3, 1, 0, body.len() as u8];
        record.extend(body);
        let parts = split(&record, "example.com");
        assert_eq!(parts.len(), 2);
        let mut joined: Vec<u8> = Vec::new();
        for p in &parts {
            assert_eq!(p[..3], [0x16, 3, 1]);
            assert_eq!(u16::from_be_bytes([p[3], p[4]]) as usize, p.len() - 5);
            assert!(!p.windows(11).any(|w| w == b"example.com"));
            joined.extend(&p[5..]);
        }
        assert_eq!(joined, body);
        // name absent: still two non-empty records
        assert!(split(&record, "other.org").iter().all(|p| p.len() > 5));
    }

    #[test]
    fn parses_connect_target() {
        assert_eq!(
            target("CONNECT a.com:443 HTTP/1.1\r\n"),
            Some(("a.com", 443))
        );
        assert_eq!(target("CONNECT [::1]:443 HTTP/1.1\r\n"), Some(("::1", 443)));
        assert_eq!(target("GET http://a.com/ HTTP/1.1\r\n"), None);
    }

    #[test]
    fn reads_dns_answers() {
        let reply = |body: &str| addresses(&format!("HTTP/1.0 200 OK\r\n\r\n{body}"));
        let ok =
            r#"{"Status":0,"Answer":[{"type":5,"data":"a.net."},{"type":1,"data":"1.2.3.4"}]}"#;
        assert_eq!(reply(ok), Some(vec![IpAddr::from([1, 2, 3, 4])]));
        assert_eq!(reply(r#"{"Status":3}"#), Some(vec![]));
        assert_eq!(reply(r#"{"Status":2}"#), None);
        assert_eq!(reply("<html>blocked</html>"), None);
    }

    #[test]
    #[ignore = "needs the internet"]
    fn both_resolvers_answer() {
        for resolver in RESOLVERS {
            let ips = query(resolver, "example.com");
            assert!(ips.is_some_and(|i| !i.is_empty()), "{}", resolver.1);
        }
    }

    /// `NETEVADE_SITE=blocked.example cargo test -- --ignored` on a blocking network.
    #[test]
    #[ignore = "needs the internet"]
    fn reaches_site_through_proxy() {
        let site = std::env::var("NETEVADE_SITE").unwrap_or_else(|_| "example.com".into());
        SECURE_DNS.store(true, Relaxed);
        let port = port().unwrap();
        for fast in [false, true] {
            FAST.store(fast, Relaxed);
            assert!(reaches(port, &site), "{site} failed, fast={fast}");
        }
    }
}
