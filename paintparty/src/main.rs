//! Paint Party: a tiny co-operative LAN game with chat. Fill in the picture together. The colours are shared
//! out between the players, so nobody can finish alone. Plain UDP broadcast: it knows nothing about WAN Party.
use crossterm::{cursor, event::{self, Event, KeyCode, KeyEventKind, KeyModifiers}, execute, queue, style::{Color, Print, ResetColor, SetBackgroundColor, SetForegroundColor}, terminal};
use std::{collections::{BTreeMap, HashSet, VecDeque}, io::{Result, Write, stdout}, net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket}, time::{Duration, Instant}};

const PORT: u16 = 47800;
const W: usize = 16;
const H: usize = 10;
const COLOURS: [(Color, &str); 4] = [(Color::Red, "red"), (Color::Yellow, "yellow"), (Color::Green, "green"), (Color::Blue, "blue")];
const PICTURES: [(&str, [&str; H]); 3] = [
    ("Heart", ["................", "...111....111...", "..11111..11111..", "..122111111221..", "..112211112211..", "...1122112211...", "....11222211....", ".....112211.....", "......1111......", ".......11......."]),
    ("Rocket", [".......11.......", "......1111......", "......1441......", "......1441......", "......1111......", ".....311113.....", "....33111133....", "....3.1111.3....", "......2222......", ".......22......."]),
    ("Island", ["..........22....", "...333....2222..", "..33133...2222..", ".33.3.33...22...", "....1...........", "....1...........", "...2222222......", "..222222222.....", "4444444444444444", "4444444444444444"]),
];

#[derive(Clone, Copy, Default, PartialEq)]
struct Cell { colour: u8, clock: u32, by: u64 }
struct Player { name: String, x: u8, y: u8, seen: Instant }
struct Game { me: u64, name: String, x: usize, y: usize, colour: u8, level: u32, cells: [[Cell; W]; H], clock: u32, players: BTreeMap<u64, Player>, chat: VecDeque<String>, chats_seen: HashSet<(u64, u32)>, chat_id: u32, done: Option<Instant>, sync: usize, sock: UdpSocket, typing: Option<String>, ports_at: Option<Instant>, targets: Vec<Ipv4Addr>, outbox: Vec<(u8, Vec<u8>)> }

fn clean(s: &str, n: usize) -> String { s.chars().filter(|c| !c.is_control()).take(n).collect() }
fn target(level: u32, x: usize, y: usize) -> u8 { match PICTURES[level as usize % PICTURES.len()].1[y].as_bytes()[x] { b'.' => 0, c => c - b'0' } }

impl Game {
    fn new(name: &str) -> Result<Self> {
        let sock = UdpSocket::bind(("0.0.0.0", PORT))?;
        sock.set_broadcast(true)?; sock.set_nonblocking(true)?;
        Ok(Self { me: rand::random(), name: clean(name, 16), x: W / 2, y: H / 2, colour: 1, level: 0, cells: Default::default(), clock: 0, players: BTreeMap::new(), chat: VecDeque::new(), chats_seen: HashSet::new(), chat_id: 0, done: None, sync: 0, sock, typing: None, ports_at: None, targets: vec![], outbox: vec![] })
    }
    /// Colours are dealt out in turn to whoever is here. Alone, you get them all.
    fn may_use(&self, c: u8) -> bool {
        let mut ids: Vec<u64> = self.players.keys().copied().chain([self.me]).collect();
        ids.sort();
        ids[(c as usize - 1) % ids.len()] == self.me
    }
    fn send(&mut self, kind: u8, body: &[u8]) {
        if self.ports_at.is_none_or(|t| t.elapsed() > Duration::from_secs(3)) {
            self.targets = if_addrs::get_if_addrs().unwrap_or_default().into_iter().filter_map(|i| match i.addr {
                if_addrs::IfAddr::V4(a) if !a.ip.is_loopback() && u32::from(a.netmask) != u32::MAX => Some(Ipv4Addr::from(u32::from(a.ip) | !u32::from(a.netmask))),
                _ => None }).collect();
            self.ports_at = Some(Instant::now());
        }
        let mut m = vec![b'P', b'P', kind];
        m.extend(self.me.to_be_bytes()); m.extend(self.level.to_be_bytes()); m.extend(body);
        for t in &self.targets { let _ = self.sock.send_to(&m, (*t, PORT)); }
    }
    fn hello(&mut self) {
        let mut b = vec![self.x as u8, self.y as u8]; b.extend(self.name.clone().as_bytes()); self.send(1, &b);
        // Resend part of the picture each time, so lost packets and late joiners sort themselves out.
        let mut b = vec![];
        for _ in 0..40 { let i = self.sync % (W * H); self.sync += 1; if self.cells[i / W][i % W].clock > 0 { self.pack(i % W, i / W, &mut b); } }
        if !b.is_empty() { self.send(2, &b); }
        for (k, b) in std::mem::take(&mut self.outbox) { self.send(k, &b); }
    }
    fn pack(&self, x: usize, y: usize, b: &mut Vec<u8>) { let c = self.cells[y][x]; b.extend([x as u8, y as u8, c.colour]); b.extend(c.clock.to_be_bytes()); b.extend(c.by.to_be_bytes()); }
    fn paint(&mut self) {
        if !self.may_use(self.colour) || self.done.is_some() { return }
        self.clock += 1;
        self.cells[self.y][self.x] = Cell { colour: self.colour, clock: self.clock, by: self.me };
        let mut b = vec![]; self.pack(self.x, self.y, &mut b); self.send(2, &b);
    }
    fn say(&mut self, text: &str) {
        self.chat_id += 1;
        let mut b = self.chat_id.to_be_bytes().to_vec(); b.push(self.name.len() as u8); b.extend(self.name.as_bytes()); b.extend(text.as_bytes());
        self.note(format!("{}: {text}", self.name)); self.send(3, &b);
        for _ in 0..2 { self.outbox.push((3, b.clone())); }
    }
    fn note(&mut self, s: String) { self.chat.push_back(s); while self.chat.len() > 6 { self.chat.pop_front(); } }
    fn go_to(&mut self, level: u32) { self.level = level; self.cells = Default::default(); self.done = None; }
    fn receive(&mut self) {
        let mut b = [0u8; 2048];
        while let Ok((n, from)) = self.sock.recv_from(&mut b) {
            let m = &b[..n];
            if n < 15 || &m[..2] != b"PP" { continue }
            let id = u64::from_be_bytes(m[3..11].try_into().unwrap());
            let level = u32::from_be_bytes(m[11..15].try_into().unwrap());
            if id == self.me { continue }
            if level > self.level { self.go_to(level); }
            let body = m[15..].to_vec();
            match m[2] {
                1 if body.len() >= 2 => {
                    let name = clean(&String::from_utf8_lossy(&body[2..]), 16);
                    if !self.players.contains_key(&id) { let ip = match from { SocketAddr::V4(a) => IpAddr::V4(*a.ip()), a => a.ip() }; self.note(format!("* {name} joined from {ip}")); }
                    self.players.insert(id, Player { name, x: body[0], y: body[1], seen: Instant::now() });
                }
                2 if level == self.level => for c in body.chunks_exact(15) {
                    let (x, y) = (c[0] as usize, c[1] as usize);
                    if x >= W || y >= H || c[2] as usize > COLOURS.len() { continue }
                    let new = Cell { colour: c[2], clock: u32::from_be_bytes(c[3..7].try_into().unwrap()), by: u64::from_be_bytes(c[7..15].try_into().unwrap()) };
                    self.clock = self.clock.max(new.clock);
                    let old = &mut self.cells[y][x];
                    if (new.clock, new.by) > (old.clock, old.by) { *old = new; }
                },
                3 if body.len() > 5 => {
                    let cid = u32::from_be_bytes(body[..4].try_into().unwrap()); let l = body[4] as usize;
                    if body.len() >= 5 + l && self.chats_seen.insert((id, cid)) {
                        self.note(format!("{}: {}", clean(&String::from_utf8_lossy(&body[5..5 + l]), 16), clean(&String::from_utf8_lossy(&body[5 + l..]), 100)));
                    }
                }
                _ => {}
            }
        }
        let gone: Vec<u64> = self.players.iter().filter(|(_, p)| p.seen.elapsed() > Duration::from_secs(5)).map(|(i, _)| *i).collect();
        for i in gone { let p = self.players.remove(&i).unwrap(); self.note(format!("* {} left", p.name)); }
    }
    fn progress(&self) -> (usize, usize) {
        let (mut ok, mut all) = (0, 0);
        for y in 0..H { for x in 0..W { let t = target(self.level, x, y); if t > 0 { all += 1; if self.cells[y][x].colour == t { ok += 1; } } } }
        (ok, all)
    }
    fn step(&mut self) {
        self.receive();
        let (ok, all) = self.progress();
        if ok == all && self.done.is_none() { self.done = Some(Instant::now()); self.note(format!("* {} finished!", PICTURES[self.level as usize % 3].0)); }
        if self.done.is_some_and(|t| t.elapsed() > Duration::from_secs(4)) { self.go_to(self.level + 1); }
    }
    fn draw(&self) -> Result<()> {
        let mut o = stdout();
        let (ok, all) = self.progress();
        let line = |o: &mut std::io::Stdout, y: u16, s: String| queue!(o, cursor::MoveTo(0, y), Print(s), terminal::Clear(terminal::ClearType::UntilNewLine));
        line(&mut o, 0, format!(" PAINT PARTY   {}   {}%   (LAN game on UDP port {PORT})", PICTURES[self.level as usize % 3].0, ok * 100 / all))?;
        for y in 0..H {
            queue!(o, cursor::MoveTo(1, y as u16 + 2))?;
            for x in 0..W {
                let (c, t) = (self.cells[y][x].colour, target(self.level, x, y));
                let mark = if (x, y) == (self.x, self.y) { "[]".into() } else if let Some(p) = self.players.values().find(|p| (p.x as usize, p.y as usize) == (x, y)) { format!("{:<2}", p.name.chars().next().unwrap_or('?')) } else if t > 0 && c != t { format!("{t} ") } else { "  ".into() };
                queue!(o, SetBackgroundColor(if c > 0 { COLOURS[c as usize - 1].0 } else { Color::Black }), SetForegroundColor(if c > 0 { Color::Black } else { Color::White }), Print(mark))?;
            }
            queue!(o, ResetColor, terminal::Clear(terminal::ClearType::UntilNewLine))?;
        }
        queue!(o, cursor::MoveTo(0, H as u16 + 3))?;
        for (i, (c, n)) in COLOURS.iter().enumerate() {
            let k = i as u8 + 1;
            queue!(o, Print(if self.colour == k { " >" } else { "  " }), SetForegroundColor(if self.may_use(k) { *c } else { Color::DarkGrey }), Print(format!("{k} {n}{}", if self.may_use(k) { "" } else { " (theirs)" })), ResetColor)?;
        }
        queue!(o, terminal::Clear(terminal::ClearType::UntilNewLine))?;
        let who: Vec<_> = self.players.values().map(|p| p.name.as_str()).collect();
        line(&mut o, H as u16 + 4, format!(" With: {}", if who.is_empty() { "nobody yet, looking...".into() } else { who.join(", ") }))?;
        for i in 0..6 { line(&mut o, H as u16 + 6 + i, format!(" {}", self.chat.get(i as usize).cloned().unwrap_or_default()))?; }
        line(&mut o, H as u16 + 13, match &self.typing { Some(t) => format!(" say> {t}_"), None => " arrows move   1-4 colour   space paint   enter chat   q quit".into() })?;
        o.flush()
    }
    fn key(&mut self, k: KeyCode) -> bool {
        if let Some(t) = &mut self.typing {
            match k { KeyCode::Char(c) if t.chars().count() < 100 => t.push(c), KeyCode::Backspace => { t.pop(); } KeyCode::Esc => self.typing = None,
                KeyCode::Enter => { let t = self.typing.take().unwrap(); if !t.trim().is_empty() { self.say(t.trim()); } } _ => {} }
            return true;
        }
        match k {
            KeyCode::Up => self.y = self.y.saturating_sub(1), KeyCode::Down => self.y = (self.y + 1).min(H - 1),
            KeyCode::Left => self.x = self.x.saturating_sub(1), KeyCode::Right => self.x = (self.x + 1).min(W - 1),
            KeyCode::Char(c @ '1'..='4') => self.colour = c as u8 - b'0', KeyCode::Char(' ') => self.paint(),
            KeyCode::Enter | KeyCode::Char('t') => self.typing = Some(String::new()), KeyCode::Char('q') | KeyCode::Esc => return false, _ => {}
        }
        true
    }
}

fn play(g: &mut Game) -> Result<()> {
    let mut hello = Instant::now() - Duration::from_secs(1);
    loop {
        if hello.elapsed() > Duration::from_millis(300) { g.hello(); hello = Instant::now(); }
        g.step(); g.draw()?;
        if event::poll(Duration::from_millis(50))? { if let Event::Key(k) = event::read()? {
            if k.kind == KeyEventKind::Release { continue }
            if k.modifiers.contains(KeyModifiers::CONTROL) && k.code == KeyCode::Char('c') || !g.key(k.code) { return Ok(()) }
        } }
    }
}

/// Plays by itself and prints what happened: used for testing.
fn bot(g: &mut Game, secs: u64, pace: u64) {
    let start = Instant::now();
    let (mut met, mut heard, mut hello, mut best) = (None, false, Instant::now() - Duration::from_secs(1), 0);
    let mut painted = Instant::now();
    while start.elapsed() < Duration::from_secs(secs) {
        if hello.elapsed() > Duration::from_millis(300) { g.hello(); hello = Instant::now(); }
        g.step();
        if met.is_none() && !g.players.is_empty() { met = Some(start.elapsed().as_secs_f32()); g.say("hello from the bot"); }
        heard |= g.chat.iter().any(|c| c.contains("hello from the bot") && !c.starts_with(&format!("{}:", g.name)));
        if g.players.is_empty() && pace > 40 { met = None; }
        if met.is_some() && painted.elapsed() >= Duration::from_millis(pace) {
            painted = Instant::now();
            let next = (0..W * H).map(|i| (i % W, i / W)).find(|&(x, y)| { let t = target(g.level, x, y); t > 0 && g.cells[y][x].colour != t && g.may_use(t) });
            if let Some((x, y)) = next { (g.x, g.y, g.colour) = (x, y, target(g.level, x, y)); g.paint(); }
        }
        best = best.max(g.level);
        std::thread::sleep(Duration::from_millis(40));
    }
    println!("met={met:?} heard_chat={heard} pictures_finished={best} players={:?} log={:?}", g.players.values().map(|p| &p.name).collect::<Vec<_>>(), g.chat);
}

fn main() -> Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let name = a.get(1).cloned().unwrap_or_else(|| { eprintln!("usage: paintparty <your name>"); std::process::exit(2) });
    let mut g = Game::new(&name)?;
    if a.get(2).is_some_and(|x| x == "--bot") { bot(&mut g, a.get(3).and_then(|s| s.parse().ok()).unwrap_or(20), a.get(4).and_then(|s| s.parse().ok()).unwrap_or(40)); return Ok(()) }
    terminal::enable_raw_mode()?;
    execute!(stdout(), terminal::EnterAlternateScreen, cursor::Hide)?;
    let r = play(&mut g);
    execute!(stdout(), cursor::Show, terminal::LeaveAlternateScreen)?;
    terminal::disable_raw_mode()?;
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pictures_are_the_right_shape() { for (n, p) in PICTURES { for r in p { assert_eq!(r.len(), W, "{n}: {r}"); assert!(r.bytes().all(|b| b".1234".contains(&b))); } } }
}
