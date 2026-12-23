//! Local HTTPS (CONNECT) proxy that breaks up each ClientHello, so a filter
//! never sees the site name whole. If a site doesn't answer, it tries another way.

use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::net::{IpAddr, Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::{LazyLock, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use native_tls::{TlsConnector, TlsStream};

use crate::monitor::{Counted, DOWN, UP};

/// Fast: both records in one packet. Otherwise each record is sent on its own.
pub static FAST: AtomicBool = AtomicBool::new(false);
/// Opt-in: look names up over HTTPS (see `RESOLVERS`) instead of the network's DNS.
pub static SECURE_DNS: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Method {
    /// Two TLS records, cut inside the name.
    Records,
    /// Two TCP segments, cut inside the name. For servers that reject `Records`.
    Segments,
    /// `Records`, with a byte from the middle of the name arriving last.
    Disorder,
}

/// In the order Automatic tries them.
pub const METHODS: [Method; 3] = [Method::Records, Method::Segments, Method::Disorder];

/// 0 is Automatic; otherwise 1 + the index into `METHODS`.
pub static METHOD: AtomicUsize = AtomicUsize::new(0);

// shortcut: forgotten on quit, which also keeps visited names off the disk.
static LEARNED: LazyLock<Mutex<HashMap<String, Method>>> = LazyLock::new(Default::default);

/// How long an address has to answer before the next is tried too.
const HEAD_START: Duration = Duration::from_millis(250);

/// Always the same when it is free, so other tools can be pointed at it.
const USUAL_PORT: u16 = 28470;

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
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, USUAL_PORT))
        .or_else(|_| TcpListener::bind((Ipv4Addr::LOCALHOST, 0)))?;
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

    // On 443 the client speaks first, so nothing is relayed back until a method
    // has got an answer and the browser can't tell that others were tried.
    if port == 443 {
        let opened = Instant::now();
        let hello = read_hello(&mut client)?;
        UP.fetch_add(hello.len() as u64, Relaxed);
        // Sites hang up on silent connections, which would look like a block.
        if opened.elapsed() > Duration::from_secs(5) {
            server = dial(host, port)?;
            server.set_nodelay(true)?;
        }
        if is_hello(&hello) {
            let name = site_name(&hello).unwrap_or(host);
            let (answered, reply) = negotiate(server, || dial(host, port), &hello, name)?;
            server = answered;
            Counted(&mut client, &DOWN).write_all(&reply)?;
        } else {
            server.write_all(&hello)?;
        }
    }

    let (mut from_server, mut to_client) = (server.try_clone()?, client.try_clone()?);
    thread::spawn(move || {
        let _ = io::copy(&mut from_server, &mut Counted(&mut to_client, &DOWN));
        let _ = to_client.shutdown(Shutdown::Write);
    });

    // Other ports may have the server speak first, so they get one attempt.
    let first = if port == 443 {
        Ok(())
    } else {
        read_hello(&mut client).and_then(|hello| {
            UP.fetch_add(hello.len() as u64, Relaxed);
            if is_hello(&hello) {
                let name = site_name(&hello).unwrap_or(host);
                write_hello(&mut server, &hello, name, methods(name)[0])
            } else {
                server.write_all(&hello)
            }
        })
    };
    let result =
        first.and_then(|()| io::copy(&mut client, &mut Counted(&mut server, &UP)).map(drop));
    let _ = server.shutdown(Shutdown::Write);
    result
}

/// The client's first TLS record, or just its first bytes if it isn't one. Never
/// waits for more than that takes, as other protocols may open with a single byte.
fn read_hello(client: &mut TcpStream) -> io::Result<Vec<u8>> {
    let mut record = vec![0u8; 1];
    client.read_exact(&mut record)?;
    if record[0] != 0x16 {
        return Ok(record);
    }
    record.resize(5, 0);
    client.read_exact(&mut record[1..])?;
    let len = u16::from_be_bytes([record[3], record[4]]) as usize;
    if len > 16_640 {
        return Ok(record);
    }
    record.resize(5 + len, 0);
    client.read_exact(&mut record[5..])?;
    Ok(record)
}

fn is_hello(record: &[u8]) -> bool {
    record[0] == 0x16 && record.len() > 5
}

/// The site name inside a ClientHello. Tools that redirect other apps here only
/// know the address, so the CONNECT line may not have it.
fn site_name(record: &[u8]) -> Option<&str> {
    fn take<'a>(rest: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
        let (head, tail) = rest.split_at_checked(n)?;
        *rest = tail;
        Some(head)
    }
    /// A field that starts with its own length, `width` bytes wide.
    fn field<'a>(rest: &mut &'a [u8], width: usize) -> Option<&'a [u8]> {
        let len = take(rest, width)?;
        take(rest, len.iter().fold(0, |n, &b| n << 8 | b as usize))
    }
    let mut rest = record;
    // Record header, message type and length, version and random.
    take(&mut rest, 5 + 4 + 2 + 32)?;
    field(&mut rest, 1)?; // session id
    field(&mut rest, 2)?; // cipher suites
    field(&mut rest, 1)?; // compression
    let mut extensions = field(&mut rest, 2)?;
    loop {
        let kind = take(&mut extensions, 2)?;
        let mut body = field(&mut extensions, 2)?;
        if kind == [0, 0] {
            // List length, then the name type.
            take(&mut body, 2 + 1)?;
            let name = std::str::from_utf8(field(&mut body, 2)?).ok()?;
            return is_name(name).then_some(name);
        }
    }
}

/// Which methods to use for `host`, best guess first.
pub fn methods(host: &str) -> Vec<Method> {
    if let Some(picked) = METHOD
        .load(Relaxed)
        .checked_sub(1)
        .and_then(|i| METHODS.get(i))
    {
        return vec![*picked];
    }
    let mut all = METHODS.to_vec();
    if let Some(known) = LEARNED.lock().ok().and_then(|l| l.get(host).copied()) {
        all.sort_by_key(|&m| m != known);
    }
    all
}

/// Sends the hello each way in turn, on a fresh connection each time, until the
/// server answers with a handshake. Returns that connection and what it said.
fn negotiate(
    mut server: TcpStream,
    redial: impl Fn() -> io::Result<TcpStream>,
    hello: &[u8],
    host: &str,
) -> io::Result<(TcpStream, Vec<u8>)> {
    let methods = methods(host);
    let mut failure = io::Error::other("no method got an answer");
    for (n, &method) in methods.iter().enumerate() {
        if n > 0 {
            server = redial()?;
        }
        let last = n + 1 == methods.len();
        let mut reply = [0u8; 4096];
        let answer = server
            .set_nodelay(true)
            // Less patience while there is still something else to try.
            .and_then(|()| {
                server.set_read_timeout(Some(Duration::from_secs(if last { 15 } else { 5 })))
            })
            .and_then(|()| write_hello(&mut server, hello, host, method))
            .and_then(|()| server.read(&mut reply));
        match answer {
            Ok(0) => {}
            // shortcut: a filter that answers with its own TLS handshake counts as success.
            Ok(len) if reply[0] == 0x16 || last => {
                if reply[0] == 0x16
                    && METHOD.load(Relaxed) == 0
                    && let Ok(mut learned) = LEARNED.lock()
                {
                    learned.insert(host.into(), method);
                }
                server.set_read_timeout(None)?;
                return Ok((server, reply[..len].to_vec()));
            }
            Ok(_) => {}
            Err(e) => failure = e,
        }
    }
    Err(failure)
}

/// Sends a ClientHello record broken up by `method`.
pub fn write_hello(
    server: &mut TcpStream,
    record: &[u8],
    host: &str,
    method: Method,
) -> io::Result<()> {
    let parts = match method {
        Method::Segments => {
            let at = cut_point(record, host);
            vec![record[..at].to_vec(), record[at..].to_vec()]
        }
        _ => split(record, host),
    };
    let pause = Duration::from_millis(30);
    // A segment sent with a TTL of 1 dies at the first hop, so Windows sends it
    // again after the rest has already gone. It resends everything from there on,
    // so only the first record's last byte is lost: the resend starts mid-name.
    // Windows refuses to change this on IPv6, so that gets the plain split instead.
    if let (Method::Disorder, [first, rest @ ..], true) =
        (method, &parts[..], server.peer_addr()?.is_ipv4())
    {
        let ttl = server.ttl()?;
        let (early, late) = first.split_at(first.len() - 1);
        server.write_all(early)?;
        thread::sleep(pause);
        server.set_ttl(1)?;
        let sent = server.write_all(late);
        thread::sleep(pause);
        server.set_ttl(ttl)?;
        sent?;
        return server.write_all(&rest.concat());
    }
    let fast = FAST.load(Relaxed);
    if fast && method == Method::Records {
        return server.write_all(&parts.concat());
    }
    for part in parts {
        server.write_all(&part)?;
        if !fast {
            thread::sleep(pause);
        }
    }
    Ok(())
}

/// The middle of the site name, or 1 if the name isn't there.
fn cut_point(bytes: &[u8], host: &str) -> usize {
    bytes
        .windows(host.len().max(1))
        .position(|w| w.eq_ignore_ascii_case(host.as_bytes()))
        .map_or(1, |at| at + host.len() / 2)
        .clamp(1, bytes.len() - 1)
}

/// Re-frames one TLS record as two, cutting through the middle of the site name.
fn split(record: &[u8], host: &str) -> Vec<Vec<u8>> {
    let body = &record[5..];
    if body.len() < 2 || host.is_empty() {
        return vec![record.to_vec()];
    }
    let cut = cut_point(body, host);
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
    connect_first(addrs, Duration::from_secs(8))
}

/// The first address to answer. Each gets a short head start on the next, as in
/// browsers, so one dead address doesn't hold up the site. All get three goes, as
/// some networks lose connections at random and a fresh one gets through.
pub fn connect_first(addrs: Vec<SocketAddr>, timeout: Duration) -> io::Result<TcpStream> {
    let (tx, rx) = mpsc::channel();
    let tries = addrs.len() * 3;
    let mut addrs = addrs.into_iter().cycle().take(tries).peekable();
    let mut waiting = 0;
    let mut last = io::Error::other("no address for host");
    loop {
        if let Some(addr) = addrs.next() {
            let tx = tx.clone();
            // One that loses the race is closed when nobody receives it.
            thread::spawn(move || tx.send(TcpStream::connect_timeout(&addr, timeout)));
            waiting += 1;
        } else if waiting == 0 {
            return Err(last);
        }
        let wait = if addrs.peek().is_some() {
            HEAD_START
        } else {
            timeout
        };
        match rx.recv_timeout(wait) {
            Ok(Ok(server)) => return Ok(server),
            Ok(Err(e)) => {
                last = e;
                waiting -= 1;
            }
            Err(_) => {}
        }
    }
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

static CACHE: LazyLock<Mutex<Cache>> = LazyLock::new(Default::default);

/// When neither resolver answered. Stops every new tunnel waiting for them again.
static GAVE_UP: Mutex<Option<Instant>> = Mutex::new(None);

/// Drops what was learned about the network we have just left.
pub fn forget() {
    LEARNED.lock().unwrap_or_else(|e| e.into_inner()).clear();
    CACHE.lock().unwrap_or_else(|e| e.into_inner()).clear();
    *GAVE_UP.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// DNS over HTTPS. None means "use the system resolver".
pub fn lookup(host: &str) -> Option<Vec<IpAddr>> {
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

/// A TLS connection to `host` through the proxy. `at` is the name or address to
/// ask the proxy for.
pub fn open(port: u16, at: &str, host: &str) -> Option<TlsStream<TcpStream>> {
    let mut s = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(10))).ok()?;
    write!(s, "CONNECT {at}:443 HTTP/1.1\r\n\r\n").ok()?;
    read_head(&mut s)
        .ok()?
        .starts_with("HTTP/1.1 200")
        .then_some(())?;
    TlsConnector::new().ok()?.connect(host, s).ok()
}

/// True if a real TLS handshake with `host` completes through the proxy.
pub fn reaches(port: u16, host: &str) -> bool {
    open(port, host, host).is_some()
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
    fn reads_the_name_from_a_real_hello() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        thread::spawn(move || TlsConnector::new().unwrap().connect("Fake.test", client));
        let hello = read_hello(&mut listener.accept().unwrap().0).unwrap();
        assert!(site_name(&hello).unwrap().eq_ignore_ascii_case("fake.test"));
        // Cut short anywhere, it gives up instead of panicking.
        for end in 0..hello.len() {
            assert!(site_name(&hello[..end]).is_none());
        }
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
    fn a_dead_address_does_not_hold_up_the_next() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let live = listener.local_addr().unwrap();
        // Reserved for documentation, so nothing answers there.
        let dead = SocketAddr::from(([192, 0, 2, 1], 443));
        let start = Instant::now();
        let server = connect_first(vec![dead, live], Duration::from_secs(4)).unwrap();
        assert_eq!(server.peer_addr().unwrap(), live);
        assert!(start.elapsed() < Duration::from_secs(2));

        drop(listener);
        assert!(connect_first(vec![live, live], Duration::from_millis(500)).is_err());
        assert!(connect_first(vec![], Duration::from_secs(4)).is_err());
    }

    /// A stand-in server that drops the first connection and answers the second.
    #[test]
    fn moves_to_the_next_method_and_remembers_it() {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = server.local_addr().unwrap();
        let seen = thread::spawn(move || {
            drop(server.accept().unwrap());
            let (mut second, _) = server.accept().unwrap();
            let mut got = [0u8; 16];
            second.read_exact(&mut got).unwrap();
            second.write_all(&[0x16, 3, 3]).unwrap();
            got
        });
        let hello = *b"\x16\x03\x01\x00\x0b.fake.test.";
        let dial = || TcpStream::connect(addr);
        let (_, reply) = negotiate(dial().unwrap(), dial, &hello, "fake.test").unwrap();
        assert_eq!(reply[0], 0x16);
        // The second method only splits the packet, so the bytes are untouched.
        assert_eq!(seen.join().unwrap(), hello);
        assert_eq!(methods("fake.test")[0], Method::Segments);
        assert_eq!(methods("other.test")[0], Method::Records);
    }

    #[test]
    fn disorder_never_resends_the_whole_name() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        client.set_nodelay(true).unwrap();
        let (mut server, _) = listener.accept().unwrap();
        let hello = b"\x16\x03\x01\x00\x0b.fake.test.";
        let ttl = client.ttl().unwrap();
        let sender = thread::spawn(move || {
            write_hello(&mut client, hello, "fake.test", Method::Disorder).unwrap();
            client.ttl().unwrap()
        });
        let mut early = [0u8; 64];
        let n = server.read(&mut early).unwrap();
        let mut resent = Vec::new();
        server.read_to_end(&mut resent).unwrap();
        assert_eq!(sender.join().unwrap(), ttl);
        assert!(early[..n].ends_with(b".fak"));
        assert!(resent.starts_with(b"e"));
        let whole = [&early[..n], &resent].concat();
        assert_eq!(whole, split(hello, "fake.test").concat());
    }

    #[test]
    fn disorder_still_sends_everything_over_ipv6() {
        let listener = TcpListener::bind("[::1]:0").unwrap();
        let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (mut server, _) = listener.accept().unwrap();
        let hello = b"\x16\x03\x01\x00\x0b.fake.test.";
        write_hello(&mut client, hello, "fake.test", Method::Disorder).unwrap();
        drop(client);
        let mut seen = Vec::new();
        server.read_to_end(&mut seen).unwrap();
        assert_eq!(seen, split(hello, "fake.test").concat());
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

    /// discord.com hangs up on a silent connection after about 15 seconds.
    #[test]
    #[ignore = "needs the internet"]
    fn stale_spare_tunnel_is_not_taken_for_a_block() {
        let mut spare = TcpStream::connect((Ipv4Addr::LOCALHOST, port().unwrap())).unwrap();
        write!(spare, "CONNECT discord.com:443 HTTP/1.1\r\n\r\n").unwrap();
        assert!(read_head(&mut spare).unwrap().contains("200"));
        thread::sleep(Duration::from_secs(20));
        let tls = TlsConnector::new().unwrap();
        assert!(tls.connect("discord.com", spare).is_ok());
        assert_eq!(methods("discord.com")[0], Method::Records);
    }

    #[test]
    fn passes_on_a_message_shorter_than_a_tls_header() {
        let site = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut client = TcpStream::connect((Ipv4Addr::LOCALHOST, port().unwrap())).unwrap();
        write!(
            client,
            "CONNECT {} HTTP/1.1\r\n\r\n",
            site.local_addr().unwrap()
        )
        .unwrap();
        assert!(read_head(&mut client).unwrap().contains("200"));
        client.write_all(b"hi").unwrap();
        let mut server = site.accept().unwrap().0;
        server
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let mut got = [0u8; 2];
        server.read_exact(&mut got).unwrap();
        assert_eq!(&got, b"hi");
    }

    /// As from a tool that redirects apps here: only the address is in CONNECT.
    #[test]
    fn cuts_the_name_when_given_an_address() {
        let site = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut client = TcpStream::connect((Ipv4Addr::LOCALHOST, port().unwrap())).unwrap();
        write!(
            client,
            "CONNECT {} HTTP/1.1\r\n\r\n",
            site.local_addr().unwrap()
        )
        .unwrap();
        assert!(read_head(&mut client).unwrap().contains("200"));
        thread::spawn(move || TlsConnector::new().unwrap().connect("fake.test", client));
        let first = read_hello(&mut site.accept().unwrap().0).unwrap();
        assert!(first.ends_with(b"fake"));
    }

    /// `NETEVADE_SITE=blocked.example cargo test -- --ignored` on a blocking network.
    #[test]
    fn counts_traffic_both_ways() {
        const SIZE: usize = 3_000_000;
        let site = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut client = TcpStream::connect((Ipv4Addr::LOCALHOST, port().unwrap())).unwrap();
        let at = site.local_addr().unwrap();
        write!(client, "CONNECT {at} HTTP/1.1\r\n\r\n").unwrap();
        assert!(read_head(&mut client).unwrap().contains("200"));
        let (down, up) = (DOWN.load(Relaxed), UP.load(Relaxed));
        let echo = thread::spawn(move || {
            let mut stream = site.accept().unwrap().0;
            let mut got = vec![0; SIZE];
            stream.read_exact(&mut got).unwrap();
            stream.write_all(&got).unwrap();
        });
        client.write_all(&vec![7; SIZE]).unwrap();
        client.read_exact(&mut vec![0; SIZE]).unwrap();
        echo.join().unwrap();
        // Other tests share the totals, but only add a few KB.
        for (total, before) in [(&DOWN, down), (&UP, up)] {
            let added = total.load(Relaxed) - before;
            assert!(
                (SIZE as u64..SIZE as u64 + 100_000).contains(&added),
                "{added}"
            );
        }
    }

    #[test]
    #[ignore = "needs the internet"]
    fn reaches_site_through_proxy() {
        let site = std::env::var("NETEVADE_SITE").unwrap_or_else(|_| "example.com".into());
        SECURE_DNS.store(true, Relaxed);
        let port = port().unwrap();
        for fast in [false, true] {
            FAST.store(fast, Relaxed);
            for (n, method) in METHODS.iter().enumerate() {
                METHOD.store(n + 1, Relaxed);
                println!("{site} {method:?} fast={fast}: {}", reaches(port, &site));
            }
            METHOD.store(0, Relaxed);
            assert!(reaches(port, &site), "{site} failed, fast={fast}");
        }
    }
}
