//! Counts the traffic that goes through the proxy. Sampled here rather than in
//! the window, whose timers slow down while it is hidden in the tray.

use std::collections::VecDeque;
use std::io::{self, Write};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::thread;
use std::time::{Duration, Instant};

pub static DOWN: AtomicU64 = AtomicU64::new(0);
pub static UP: AtomicU64 = AtomicU64::new(0);

/// Set by the first connect. The app uses the proxy itself before that, such as to
/// check for updates, and that isn't the user's traffic.
static CONNECTED: AtomicBool = AtomicBool::new(false);

/// Seconds shown on the graph. Matches Monitor.tsx.
const KEPT: usize = 60;

/// Bytes per second, down and up, oldest first.
static HISTORY: Mutex<VecDeque<(u64, u64)>> = Mutex::new(VecDeque::new());

/// Passes writes on, adding what was accepted to a total.
pub struct Counted<'a, W>(pub &'a mut W, pub &'static AtomicU64);

impl<W: Write> Write for Counted<'_, W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let n = self.0.write(buf)?;
        self.1.fetch_add(n as u64, Relaxed);
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

fn per_second(before: u64, now: u64, took: Duration) -> u64 {
    // The total goes back to 0 on connect.
    (now.saturating_sub(before) as f64 / took.as_secs_f64()) as u64
}

pub fn start() {
    thread::spawn(|| {
        let mut before = (0, 0);
        let mut then = Instant::now();
        loop {
            thread::sleep(Duration::from_secs(1));
            let now = (DOWN.load(Relaxed), UP.load(Relaxed));
            // Not always a second, such as after the PC has been asleep.
            let took = then.elapsed();
            then = Instant::now();
            let mut history = HISTORY.lock().unwrap_or_else(|e| e.into_inner());
            if history.len() == KEPT {
                history.pop_front();
            }
            history.push_back((
                per_second(before.0, now.0, took),
                per_second(before.1, now.1, took),
            ));
            before = now;
        }
    });
}

/// Starts again from zero, for a new connection.
pub fn reset() {
    CONNECTED.store(true, Relaxed);
    DOWN.store(0, Relaxed);
    UP.store(0, Relaxed);
    HISTORY.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

/// Total bytes down and up since connecting, and the last minute's speeds.
#[tauri::command]
pub fn traffic() -> (u64, u64, Vec<(u64, u64)>) {
    if !CONNECTED.load(Relaxed) {
        return Default::default();
    }
    let history = HISTORY.lock().unwrap_or_else(|e| e.into_inner());
    (
        DOWN.load(Relaxed),
        UP.load(Relaxed),
        history.iter().copied().collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speed_allows_for_late_samples_and_a_reset() {
        let second = Duration::from_secs(1);
        assert_eq!(per_second(100, 1100, second), 1000);
        assert_eq!(per_second(100, 1100, second * 2), 500);
        assert_eq!(per_second(1100, 0, second), 0);
    }

    #[test]
    fn shows_nothing_before_the_first_connect() {
        DOWN.fetch_add(1, Relaxed);
        assert_eq!(traffic(), (0, 0, vec![]));
        // Not reset(), as other tests share the totals.
        CONNECTED.store(true, Relaxed);
        assert!(traffic().0 > 0);
    }
}
