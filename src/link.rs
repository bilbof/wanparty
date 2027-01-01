//! Keeping the connection to each friend steady, and measuring how steady it really is.
use iroh::endpoint::{Connection, PathEvent, transports::{PathSelection, PathSelectionContext, PathSelector}};
use n0_future::StreamExt;
use std::{collections::VecDeque, sync::Mutex, time::{Duration, Instant}};

/// Every minute iroh looks for a faster route, and its own rule moves to one that seems only 5 ms faster. Over a
/// long distance that is just noise, and a new route that turns out to be dead freezes the game. So: any direct
/// route beats a relay, and a direct route that works is kept unless another is clearly better.
#[derive(Debug)]
pub struct Steady;

fn clearly_better(new: Duration, now: Duration) -> bool { new + Duration::from_millis(30).max(now / 3) < now }

impl PathSelector for Steady {
    fn select(&self, ctx: &PathSelectionContext<'_>) -> PathSelection {
        let all: Vec<_> = ctx.paths().filter_map(|p| { let s = p.stats()?; Some((!p.network_path().is_relay(), s.rtt, p)) }).collect();
        let current = all.iter().find(|x| Some(x.2.network_path()) == ctx.current());
        let best = all.iter().min_by_key(|x| (!x.0, x.1));
        let mut pick = PathSelection::none();
        match (current, best) {
            (Some(c), Some(b)) if c.0 && !(b.0 && clearly_better(b.1, c.1)) => pick.set(&c.2),
            (_, Some(b)) => pick.set(&b.2),
            _ => {}
        }
        pick
    }
}

// ---- is anything arriving? ----
/// Five times a second we send a tiny numbered packet. What goes missing shows the loss and freezes a game would
/// see, which the connection's own counters hide because they start again with every new route.
pub const BEAT: Duration = Duration::from_millis(200);
const GAP: Duration = Duration::from_secs(1);
const WINDOW: Duration = Duration::from_secs(60);

#[derive(Default)]
pub struct Pulse(Mutex<Seen>);
#[derive(Default)]
struct Seen { sent: u32, top: Option<u32>, last: Option<Instant>, recent: VecDeque<(Instant, u32, u32)>, theirs: Option<f64>, freezes: u32, longest: Duration }

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quality { pub lost: f64, pub freezes: u32, pub longest: Duration, pub silent: Duration }

impl Pulse {
    /// The next one to send. Older versions of WAN Party ignore it, as they do anything that isn't an IPv4 packet.
    pub fn beat(&self) -> Vec<u8> {
        let mut s = self.0.lock().unwrap();
        s.sent = s.sent.wrapping_add(1);
        let lost = (s.lost() * 10.0) as u16;
        [b"\0b".as_slice(), &s.sent.to_be_bytes(), &lost.to_be_bytes()].concat()
    }
    /// None if it isn't one of ours. Otherwise how long nothing had arrived, if long enough to notice.
    pub fn heard(&self, d: &[u8], now: Instant) -> Option<Option<Duration>> {
        let (Some(b"\0b"), Some(n), Some(l), 8) = (d.get(..2), d.get(2..6), d.get(6..8), d.len()) else { return None };
        let (n, l) = (u32::from_be_bytes(n.try_into().ok()?), u16::from_be_bytes(l.try_into().ok()?));
        let mut s = self.0.lock().unwrap();
        s.theirs = Some(l.min(1000) as f64 / 10.0);
        let new = match s.top { Some(t) if n > t => n - t, Some(t) if t - n < 100 => 0, _ => 1 }; // late, or they restarted
        if new > 0 { s.top = Some(n); }
        // Added up by the second, so sending lots of them can't fill our memory.
        match s.recent.back_mut() { Some(r) if now - r.0 < Duration::from_secs(1) => { r.1 = r.1.saturating_add(new); r.2 = r.2.saturating_add(1); } _ => s.recent.push_back((now, new, 1)) }
        while s.recent.front().is_some_and(|r| now - r.0 > WINDOW) { s.recent.pop_front(); }
        let gap = s.last.replace(now).map(|l| now - l).filter(|g| *g >= GAP);
        if let Some(g) = gap { s.freezes += 1; s.longest = s.longest.max(g); }
        Some(gap)
    }
    /// A new connection: the time apart wasn't a freeze.
    pub fn restart(&self) { let mut s = self.0.lock().unwrap(); s.last = None; s.top = None; s.recent.clear(); }
    /// None until the friend's version sends them too. The loss is whichever direction is worse.
    pub fn quality(&self, now: Instant) -> Option<Quality> {
        let s = self.0.lock().unwrap();
        Some(Quality { silent: now - s.last?, lost: s.lost().max(s.theirs.unwrap_or(0.0)), freezes: s.freezes, longest: s.longest })
    }
}
impl Seen {
    fn lost(&self) -> f64 {
        let (due, got) = self.recent.iter().fold((0u64, 0u64), |(a, b), r| (a + r.1 as u64, b + r.2 as u64));
        if due == 0 { 0.0 } else { 100.0 * due.saturating_sub(got) as f64 / due as f64 }
    }
}

// ---- what the connection did ----
/// Which route it was, without giving away a friend's address in a report.
fn place(a: &impl std::fmt::Display, relay: bool) -> String {
    if relay { return "relay".into() }
    let s = a.to_string();
    let s = s.trim_start_matches("ip:");
    match s.parse::<std::net::SocketAddr>() {
        Ok(std::net::SocketAddr::V4(a)) if a.ip().is_private() => format!("{a} (local)"),
        Ok(std::net::SocketAddr::V4(a)) => format!("{}.x.x.{}:{}", a.ip().octets()[0], a.ip().octets()[3], a.port()),
        Ok(a) => format!("IPv6 port {}", a.port()),
        Err(_) => "another route".into(),
    }
}

/// Notes every route that opens, closes or is chosen, until the connection ends.
pub async fn watch(conn: &Connection, note: impl Fn(String)) {
    let mut events = conn.path_events();
    let mut open = std::collections::HashMap::new();
    while let Some(e) = events.next().await {
        match e {
            PathEvent::Opened { id, remote_addr, .. } => { open.insert(id, Instant::now()); note(format!("route {id} opened: {}", place(&remote_addr, remote_addr.is_relay()))); }
            PathEvent::Selected { id, remote_addr, .. } => note(format!("route {id} in use: {}", place(&remote_addr, remote_addr.is_relay()))),
            PathEvent::Closed { id, remote_addr, last_stats, .. } => {
                let age = open.remove(&id).map(|t| format!(" after {:.1} s", t.elapsed().as_secs_f64())).unwrap_or_default();
                note(format!("route {id} closed{age}: {}, {} ms, {} packets out, {} in, {} lost", place(&remote_addr, remote_addr.is_relay()), last_stats.rtt.as_millis(), last_stats.udp_tx.datagrams, last_stats.udp_rx.datagrams, last_stats.lost_packets));
            }
            _ => {}
        }
    }
    std::future::pending().await
}

#[cfg(test)]
mod tests {
    use super::*;
    const MS: Duration = Duration::from_millis(1);
    #[test]
    fn small_differences_never_move_you() {
        assert!(!clearly_better(280 * MS, 300 * MS) && !clearly_better(210 * MS, 300 * MS) && clearly_better(150 * MS, 300 * MS));
        assert!(!clearly_better(2 * MS, 30 * MS) && clearly_better(2 * MS, 40 * MS));
    }
    #[test]
    fn pulse_counts_loss_and_freezes() {
        let (a, b, t) = (Pulse::default(), Pulse::default(), Instant::now());
        assert!(b.quality(t).is_none() && b.heard(b"\x45 a game packet", t).is_none());
        let mut found = vec![];
        for i in 0..100u32 { let d = a.beat(); if i % 10 == 5 || (50..70).contains(&i) { continue } found.extend(b.heard(&d, t + i * BEAT).unwrap()); }
        assert_eq!(found, vec![21 * BEAT]);
        let q = b.quality(t + 100 * BEAT).unwrap();
        assert!((q.lost - 28.0).abs() < 1.0 && q.freezes == 1 && q.longest == 21 * BEAT && q.silent == BEAT, "{q:?}");
        assert_eq!(a.heard(&b.beat(), t), Some(None));
        assert!((a.quality(t).unwrap().lost - 28.0).abs() < 1.0, "told how much of ours got lost");
        b.restart();
        assert_eq!(b.heard(&Pulse::default().beat(), t + 5000 * BEAT), Some(None));
        assert_eq!(b.quality(t + 5000 * BEAT).unwrap().lost, 0.0);
    }
    #[test]
    fn a_flood_of_pulses_stays_small() {
        let (a, b, t) = (Pulse::default(), Pulse::default(), Instant::now());
        for i in 0..200_000u32 { b.heard(&a.beat(), t + Duration::from_micros(i as u64 * 600)); }
        assert!(b.0.lock().unwrap().recent.len() <= 62);
        b.heard(&[b"\0b".as_slice(), &u32::MAX.to_be_bytes(), &[0, 0]].concat(), t + Duration::from_secs(121));
        assert!(b.quality(t + Duration::from_secs(121)).unwrap().lost <= 100.0);
    }
    #[test]
    fn reports_hide_most_of_an_address() {
        assert_eq!(place(&"203.0.113.9:4000", false), "203.x.x.9:4000");
        assert_eq!(place(&"192.168.0.9:4000", false), "192.168.0.9:4000 (local)");
        assert_eq!(place(&"[2001:db8::1]:4000", false), "IPv6 port 4000");
    }
}
