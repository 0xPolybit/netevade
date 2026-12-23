//! Works out whether the network lets game and voice traffic (UDP) through.
//! NetEvade doesn't carry that traffic, so the answer is the same while connected.

use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::thread;
use std::time::{Duration, Instant};

use crate::proxy;

/// Lists Discord's voice servers, nearest first.
const DISCORD: &str = "latency.discord.media";
/// A valid first packet of a QUIC connection to www.google.com. It is never
/// followed up, so sending the same one every time is fine.
const QUIC: &[u8] = include_bytes!("quic.bin");
/// Lost packets are normal, so every question is asked this many times.
const TRIES: u32 = 3;

/// True if any of `servers` answers `packet` with something starting with `reply`.
/// The `decoys` go out first, from the same port, for filters that judge a
/// conversation by how it starts.
fn answers(servers: &[SocketAddr], decoys: &[&[u8]], packet: &[u8], reply: &[u8]) -> bool {
    let Ok(socket) = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)) else {
        return false;
    };
    let mut buf = [0u8; 2048];
    for _ in 0..TRIES {
        for decoy in decoys {
            for server in servers {
                let _ = socket.send_to(decoy, server);
            }
        }
        if !decoys.is_empty() {
            // So that nothing overtakes them.
            thread::sleep(Duration::from_millis(50));
        }
        for server in servers {
            let _ = socket.send_to(packet, server);
        }
        let end = Instant::now() + Duration::from_secs(1);
        while let Some(left) = end
            .checked_duration_since(Instant::now())
            .filter(|l| !l.is_zero())
        {
            let _ = socket.set_read_timeout(Some(left));
            match socket.recv_from(&mut buf) {
                Ok((n, from)) if servers.contains(&from) && buf[..n].starts_with(reply) => {
                    return true;
                }
                // Windows reports an unreachable server here; others may still answer.
                Err(e) if e.kind() != ErrorKind::ConnectionReset => break,
                _ => {}
            }
        }
    }
    false
}

fn find(hosts: &[(&str, u16)]) -> Vec<SocketAddr> {
    hosts
        .iter()
        .filter_map(|host| host.to_socket_addrs().ok())
        .flatten()
        .filter(SocketAddr::is_ipv4)
        .collect()
}

/// Fetched through the proxy, since a network that blocks Discord blocks this too.
fn discord_servers() -> Option<Vec<SocketAddr>> {
    let port = proxy::port().ok()?;
    let fetch = |at: &str| {
        let mut tls = proxy::open(port, at, DISCORD)?;
        write!(tls, "GET /rtc HTTP/1.0\r\nHost: {DISCORD}\r\n\r\n").ok()?;
        let mut page = Vec::new();
        // An unclean TLS close still leaves a complete body behind.
        let _ = tls.take(65_536).read_to_end(&mut page);
        servers(&String::from_utf8_lossy(&page))
    };
    fetch(DISCORD).or_else(|| fetch(&proxy::lookup(DISCORD)?.first()?.to_string()))
}

fn servers(page: &str) -> Option<Vec<SocketAddr>> {
    let json: serde_json::Value = serde_json::from_str(page.split_once("\r\n\r\n")?.1).ok()?;
    let nearest = json[0]["ips"].as_array()?.iter();
    let found: Vec<SocketAddr> = nearest
        .filter_map(|ip| Some(SocketAddr::new(ip.as_str()?.parse().ok()?, 19294)))
        .take(3)
        .collect();
    (!found.is_empty()).then_some(found)
}

/// "works", "shape" (only packets that look like a Discord call are dropped),
/// "blocked" (other UDP gets through) or "silent" (none does).
fn verdict(works: bool, same_server: bool, any: bool) -> &'static str {
    match (works, same_server, any) {
        (true, ..) => "works",
        (_, true, _) => "shape",
        (.., true) => "blocked",
        _ => "silent",
    }
}

/// Verdicts for "discord", "calls" and "minecraft". Discord's is "failed" if
/// its servers couldn't be looked up. If its call gets no answer, there is also
/// one for each decoy tried ahead of it: "bytes", "stun" and "quic".
pub fn check() -> Vec<(&'static str, &'static str)> {
    // What a Discord call sends first, asking for our own address.
    let mut call = vec![0, 1, 0, 70, 0, 0, 0, 1];
    call.resize(74, 0);
    // Discord's own ping, which looks nothing like a call.
    let ping = [0x13, 0x37, 0xca, 0xfe, 0, 0, 0, 1];
    // The first packet of a WebRTC call: a STUN binding request.
    let mut stun = vec![0, 1, 0, 0, 0x21, 0x12, 0xa4, 0x42];
    stun.resize(20, 7);
    // "Unconnected ping", as sent by the Minecraft server list.
    let mut raknet = vec![1, 0, 0, 0, 0, 0, 0, 0, 1];
    raknet.extend(*b"\x00\xff\xff\x00\xfe\xfe\xfe\xfe\xfd\xfd\xfd\xfd\x12\x34\x56\x78");
    raknet.extend([7; 8]);

    thread::scope(|scope| {
        let discord = scope.spawn(|| {
            let servers = discord_servers()?;
            let pinged = scope.spawn({
                let servers = servers.clone();
                move || answers(&servers, &[], &ping, b"\x13\x37\xf0\x0d")
            });
            let called = answers(&servers, &[], &call, &[0, 2, 0, 70]);
            let decoys = if called {
                Vec::new()
            } else {
                past_filter(&servers, &call, &stun)
            };
            Some((called, pinged.join().unwrap_or(false), decoys))
        });
        let calls = scope.spawn(|| {
            let hosts = [("stun.l.google.com", 19302), ("stun.cloudflare.com", 3478)];
            answers(&find(&hosts), &[], &stun, &[1, 1])
        });
        let minecraft = scope.spawn(|| {
            let hosts = [
                ("geo.hivebedrock.network", 19132),
                ("play.cubecraft.net", 19132),
            ];
            answers(&find(&hosts), &[], &raknet, &[0x1c])
        });
        let calls = calls.join().unwrap_or(false);
        let minecraft = minecraft.join().unwrap_or(false);
        let discord = discord.join().ok().flatten().map(|(call, ping, decoys)| {
            // Either way the same servers can be reached, just not by a plain call.
            let same_server = ping || decoys.iter().any(|(_, works)| *works);
            (call, same_server, decoys)
        });
        let any = calls || minecraft || matches!(discord, Some((call, same, _)) if call || same);
        let mut results = vec![
            ("calls", verdict(calls, false, any)),
            ("minecraft", verdict(minecraft, false, any)),
        ];
        let Some((call, same_server, decoys)) = discord else {
            results.push(("discord", "failed"));
            return results;
        };
        results.push(("discord", verdict(call, same_server, any)));
        for (name, works) in decoys {
            results.push((name, if works { "works" } else { "silent" }));
        }
        results
    })
}

/// Which decoys get a Discord call answered. The single bytes go with the other
/// two as well, since that is the mix known to work elsewhere.
fn past_filter(servers: &[SocketAddr], call: &[u8], stun: &[u8]) -> Vec<(&'static str, bool)> {
    let decoys: [(&str, &[&[u8]]); 3] = [
        ("bytes", &[&[0], &[1]]),
        ("stun", &[stun, &[0], &[1]]),
        ("quic", &[QUIC, &[0], &[1]]),
    ];
    thread::scope(|scope| {
        decoys
            .map(|(name, decoys)| {
                let answered = scope.spawn(move || answers(servers, decoys, call, &[0, 2, 0, 70]));
                (name, answered)
            })
            .into_iter()
            .map(|(name, answered)| (name, answered.join().unwrap_or(false)))
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Stands in for a Discord server behind a filter that drops calls only.
    #[test]
    fn tells_a_dropped_call_from_a_dead_server() {
        let server = UdpSocket::bind("127.0.0.1:0").unwrap();
        let at = [server.local_addr().unwrap()];
        thread::spawn(move || {
            let mut buf = [0u8; 64];
            while let Ok((_, from)) = server.recv_from(&mut buf) {
                if buf[0] == 0x13 {
                    // A stray packet first, which must not count as the answer.
                    server.send_to(b"junk", from).unwrap();
                    server.send_to(b"\x13\x37\xf0\x0d", from).unwrap();
                }
            }
        });
        let ping = answers(&at, &[], &[0x13], b"\x13\x37\xf0\x0d");
        let call = answers(&at, &[], &[0, 1], &[0, 2]);
        assert_eq!((call, ping), (false, true));
        assert_eq!(verdict(call, ping, true), "shape");
        assert_eq!(verdict(false, false, true), "blocked");
        assert_eq!(verdict(false, false, false), "silent");
    }

    /// Stands in for a filter that judges each conversation by its first packet
    /// and lets only QUIC through.
    #[test]
    fn finds_the_decoy_that_works() {
        let server = UdpSocket::bind("127.0.0.1:0").unwrap();
        let at = [server.local_addr().unwrap()];
        thread::spawn(move || {
            let mut allowed = std::collections::HashMap::new();
            let mut buf = [0u8; 2048];
            while let Ok((n, from)) = server.recv_from(&mut buf) {
                let quic = buf[0] & 0xc0 == 0xc0 && n >= 1200;
                if *allowed.entry(from).or_insert(quic) && buf[..n].starts_with(&[0, 1, 0, 70]) {
                    server.send_to(&[0, 2, 0, 70], from).unwrap();
                }
            }
        });
        let found = past_filter(&at, &[0, 1, 0, 70], &[0, 1, 0, 0]);
        assert_eq!(found, [("bytes", false), ("stun", false), ("quic", true)]);
    }

    #[test]
    fn reads_the_server_list() {
        let page = "HTTP/1.1 200 OK\r\n\r\n\
                    [{\"region\":\"a\",\"ips\":[\"1.2.3.4\",\"x\"]},{\"region\":\"b\",\"ips\":[]}]";
        assert_eq!(servers(page), Some(vec!["1.2.3.4:19294".parse().unwrap()]));
        assert_eq!(servers("HTTP/1.1 200 OK\r\n\r\n[]"), None);
        assert_eq!(servers("HTTP/1.1 403 No\r\n\r\n<html>"), None);
    }

    #[test]
    #[ignore = "needs the internet"]
    fn checks_real_servers() {
        println!("{:?}", check());
        // The real servers must shrug off every decoy.
        let mut call = vec![0, 1, 0, 70, 0, 0, 0, 1];
        call.resize(74, 0);
        let mut stun = vec![0, 1, 0, 0, 0x21, 0x12, 0xa4, 0x42];
        stun.resize(20, 7);
        let found = past_filter(&discord_servers().unwrap(), &call, &stun);
        assert!(found.iter().all(|(_, works)| *works), "{found:?}");
    }
}
