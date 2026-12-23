//! Notices changes made outside the app: another program taking over the Windows
//! proxy, and moving to another network. Runs here rather than in the window,
//! whose timers slow down while it is hidden in the tray.

use std::net::{IpAddr, Ipv4Addr, UdpSocket};
use std::thread;
use std::time::Duration;

use tauri::{AppHandle, Emitter};

use crate::{SWITCHING, proxy, sysproxy};

/// Our address on the network in use. None while offline.
// shortcut: two networks that hand out the same address look like one; compare
// the router's MAC address if that bites.
fn address() -> Option<IpAddr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    // Only picks a route; nothing is sent.
    socket.connect((Ipv4Addr::new(1, 1, 1, 1), 53)).ok()?;
    socket.local_addr().ok().map(|a| a.ip())
}

#[derive(Default)]
struct Network {
    settled: Option<IpAddr>,
    last: Option<IpAddr>,
}

impl Network {
    /// True once per move, when a new address has held for two looks in a row:
    /// Windows passes through others while it joins a network.
    fn moved(&mut self, now: Option<IpAddr>) -> bool {
        let steady = now.is_some() && now == self.last;
        self.last = now;
        if !steady || now == self.settled {
            return false;
        }
        std::mem::replace(&mut self.settled, now).is_some()
    }
}

pub fn start(app: AppHandle) {
    thread::spawn(move || {
        let mut network = Network::default();
        loop {
            // Skipped while connecting or disconnecting, which change the proxy too.
            if let Ok(_guard) = SWITCHING.try_lock()
                && sysproxy::taken_over()
                && sysproxy::restore().is_ok()
            {
                let _ = app.emit_to("main", "proxy-lost", ());
            }
            if network.moved(address()) {
                proxy::forget();
                let _ = app.emit_to("main", "network-changed", ());
            }
            thread::sleep(Duration::from_secs(3));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_each_move_once() {
        let mut network = Network::default();
        let [home, brief, campus] = [1, 2, 3].map(|n| Some(IpAddr::from([10, 0, 0, n])));
        let seen = [
            home, home, home, // starting up is not a move
            None, home, home, // nor is a dropped connection
            None, brief, campus, campus, campus, // one move
            home, home, // and back
        ]
        .map(|now| network.moved(now));
        let moves: Vec<usize> = (0..seen.len()).filter(|&i| seen[i]).collect();
        assert_eq!(moves, [9, 12]);
    }
}
