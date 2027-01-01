//! Being in a party. Nobody is in charge: each computer has its own list of members and connects straight to
//! each of them. Two computers only talk if both have each other in the same party.
use crate::{adapter::{Adapter, BROADCAST, CHOICES, address, check_route, free_choice}, guard::{Dir, Guard, Question, app_name}, link::{self, Pulse}, packet::{self, UDP}, pair::{self, Secret}, store::{self, Store, clean_name}};
use anyhow::{Context, Result, bail, ensure};
use iroh::{Endpoint, EndpointId, endpoint::{Connection, RecvStream, SendStream}};
use serde_json::json;
use std::{collections::{BTreeMap, HashSet}, io::Write, net::Ipv4Addr, sync::{Arc, Mutex, atomic::{AtomicU64, Ordering::Relaxed}}, time::{Duration, Instant}};
use tokio::{io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader}, sync::{Notify, mpsc}, time::{sleep, timeout}};

pub const ALPN: &[u8] = b"wanparty/3";
const STEP: Duration = Duration::from_secs(15);

struct Member { name: String, choice: u8, ip: Ipv4Addr, conn: Option<Connection>, news: Option<mpsc::UnboundedSender<String>>, t: Arc<Traffic> }
#[derive(Default)]
struct Traffic { sent: AtomicU64, got: AtomicU64, sent_bytes: AtomicU64, got_bytes: AtomicU64, blocked_out: AtomicU64, blocked_in: AtomicU64, pulse: Pulse }
fn count(n: &AtomicU64, bytes: &AtomicU64, len: usize) { n.fetch_add(1, Relaxed); bytes.fetch_add(len as u64, Relaxed); }
enum Ask { App(Question), Member { id: EndpointId, choice: u8, name: String, from: String }, Same { old: EndpointId, new: EndpointId, name: String } }
/// A question in words: a title, the facts, and what saying yes means.
struct Words { title: String, facts: Vec<(&'static str, String)>, means: String }

pub struct Party {
    store: Store, file: store::Party, id: String, ep: Endpoint, choice: u8, me: Ipv4Addr, my_name: Mutex<String>, guard: Guard, adapter: Adapter, since: Instant,
    members: Mutex<BTreeMap<EndpointId, Member>>, offered: Mutex<HashSet<EndpointId>>, refused: Mutex<HashSet<EndpointId>>,
    /// New key to old key, for someone who may have reinstalled. Until you answer, they aren't told about their old self.
    doubles: Mutex<BTreeMap<EndpointId, EndpointId>>,
    invite: Mutex<Option<Secret>>,
    /// Pairs (old key, new key) already asked about, so reconnecting can't pile up questions.
    same: Mutex<HashSet<(EndpointId, EndpointId)>>,
    ask: mpsc::UnboundedSender<Ask>, leave: Notify,
    /// With the menu bar app, questions wait here for it instead of being asked in the terminal.
    ui: bool, waiting: Mutex<Vec<(u64, Ask)>>,
}

async fn line(rx: &mut RecvStream) -> Result<String> {
    let mut b = vec![];
    loop { match rx.read_u8().await? { b'\n' => return Ok(String::from_utf8(b)?), c => { b.push(c); ensure!(b.len() < 256, "line too long") } } }
}
fn choice(s: &str) -> Result<u8> { let c = s.parse()?; ensure!(c < CHOICES, "no such address"); Ok(c) }
/// "KEY CHOICE NAME", how members mention each other
fn mention(s: &str) -> Result<(EndpointId, u8, &str)> {
    let w: Vec<&str> = s.split(' ').collect();
    ensure!(w.len() == 3, "bad member");
    Ok((w[0].parse()?, choice(w[1])?, w[2]))
}
fn hex(b: &[u8]) -> String { data_encoding::HEXLOWER.encode(b) }

/// Use an invite: prove we know its secret, learn which party it's for and who is in it, and save that.
pub async fn redeem(store: &Store, ep: &Endpoint, code: &str, my_name: &str) -> Result<store::Party> {
    let (inviter, secret) = pair::decode(code)?;
    ensure!(inviter != ep.id(), "that is your own invite");
    let conn = timeout(Duration::from_secs(30), ep.connect(inviter, ALPN)).await.ok().and_then(|c| c.ok()).context("couldn't reach them. They need to be in the party for the invite to work")?;
    let r = timeout(STEP, async {
        let (mut tx, mut rx) = conn.open_bi().await?;
        tx.write_all(format!("join {} {my_name}\n", hex(&secret)).as_bytes()).await?;
        let l = line(&mut rx).await?;
        let w: Vec<&str> = l.split(' ').collect();
        ensure!(w.len() == 6 && w[0] == "party", "unexpected reply");
        let id = data_encoding::HEXLOWER.decode(w[1].as_bytes())?.try_into().ok().context("bad party")?;
        let (mine, theirs) = (choice(w[2])?, choice(w[3])?);
        let p = store.joined(w[4], &id)?;
        p.set_choice(ep.id(), mine)?;
        p.set_choice(inviter, theirs)?;
        p.add(inviter)?;
        let mut who = vec![store.add_friend(w[5], inviter)?];
        loop {
            let l = line(&mut rx).await?;
            let Some(l) = l.strip_prefix("member ") else { break };
            let (id, choice, name) = mention(l)?;
            if id != ep.id() { who.push(store.add_friend(name, id)?); p.set_choice(id, choice)?; p.add(id)?; }
        }
        println!("You've joined '{}' with {}.", p.name, who.join(", "));
        anyhow::Ok(p)
    }).await;
    conn.close(0u32.into(), b"done");
    match r { Ok(Ok(p)) => Ok(p), _ => bail!("that invite doesn't work. It may have been used already: ask for a new one") }
}

pub async fn run(store: Store, file: store::Party, ep: Endpoint, my_name: String, invite: bool, ui: bool) -> Result<()> {
    let choice = file.choice(&ep.id())?;
    let me = address(&ep.id(), choice);
    let (ask, asked) = mpsc::unbounded_channel();
    let (app_tx, mut app_rx) = mpsc::unbounded_channel();
    let adapter = Adapter::open(me, &file.name, ui)?;
    check_route(BROADCAST)?;
    let p = Arc::new(Party { guard: Guard::new(file.apps()?, app_tx), id: hex(&file.id()?), store, file, ep, choice, me, my_name: Mutex::new(my_name), adapter, since: Instant::now(), members: Default::default(), refused: Default::default(), offered: Default::default(), doubles: Default::default(), invite: Mutex::new(None), same: Default::default(), ask: ask.clone(), leave: Notify::new(), ui, waiting: Default::default() });
    println!("\nYou're in '{}'. Your address in games is {me}.", p.file.name);
    tokio::spawn(async move { while let Some(q) = app_rx.recv().await { let _ = ask.send(Ask::App(q)); } });
    tokio::spawn(p.clone().answers(asked));
    tokio::spawn(p.clone().control());
    p.store.log(&p.file.name, "You joined");
    p.sync()?;
    if !ui && (p.members.lock().unwrap().is_empty() || invite) { println!("{}", p.invite_text()); }
    println!("Open any LAN game to play. To leave, press Ctrl-C here or run: wanparty leave\n");
    let r = tokio::select! {
        r = p.outgoing() => r,
        r = p.clone().accept() => r,
        _ = tokio::signal::ctrl_c() => Ok(()),
        _ = p.leave.notified() => Ok(()),
    };
    p.store.log(&p.file.name, "You left");
    println!("\nYou left '{0}'. To go back: wanparty join {0}", p.file.name);
    let _ = timeout(Duration::from_secs(3), p.ep.close()).await;
    let _ = std::fs::remove_file(p.store.control());
    if let Err(e) = r { eprintln!("Error: {e:#}"); std::process::exit(1) }
    std::process::exit(0) // an unanswered question must not keep the interface open
}

impl Party {
    /// Say it here and keep it in the activity log.
    fn note(&self, text: &str) { println!("{text}"); self.store.log(&self.file.name, text); }

    // ---- who is in ----
    /// Bring the running party in line with what's saved: people added or removed, apps allowed or blocked.
    fn sync(self: &Arc<Self>) -> Result<()> {
        self.guard.set(self.file.apps()?);
        let want = self.file.members()?;
        let mut m = self.members.lock().unwrap();
        if let Some(n) = self.store.my_name()?.map(|n| clean_name(&n)) && *self.my_name.lock().unwrap() != n {
            for x in m.values() { if let Some(s) = &x.news { let _ = s.send(format!("name {n}\n")); } }
            *self.my_name.lock().unwrap() = n;
        }
        m.retain(|id, x| { let keep = want.contains(id); if !keep { if let Some(c) = &x.conn { c.close(1u32.into(), b"not in party"); } } keep });
        for id in want {
            let (name, choice) = (self.store.name_of(&id), self.file.choice(&id)?);
            let ip = address(&id, choice);
            let clash = ip == self.me || m.iter().any(|(i, x)| *i != id && x.ip == ip);
            if let Some(x) = m.get_mut(&id) { x.name = name; if !clash { (x.choice, x.ip) = (choice, ip); } continue }
            if clash { println!("{name} can't play: their game address clashes with someone else's."); continue }
            m.insert(id, Member { name, choice, ip, conn: None, news: None, t: Default::default() });
            // The lower key does the dialling, so there is only ever one connection between two people.
            if self.ep.id() < id { tokio::spawn(self.clone().dial(id)); }
        }
        Ok(())
    }

    /// A member says which of their addresses they use. Fine, unless someone else here already has it.
    fn settle(&self, id: EndpointId, choice: u8) -> Result<()> {
        let (ip, mut m) = (address(&id, choice), self.members.lock().unwrap());
        ensure!(ip != self.me && !m.iter().any(|(i, x)| *i != id && x.ip == ip), "that address is taken");
        let x = m.get_mut(&id).context("not in this party")?;
        self.file.set_choice(id, choice)?;
        (x.choice, x.ip) = (choice, ip);
        Ok(())
    }

    fn new_invite(&self) -> String {
        let s: Secret = rand::random();
        *self.invite.lock().unwrap() = Some(s);
        self.store.log(&self.file.name, "You made an invite");
        pair::encode(self.ep.id(), &s)
    }
    fn invite_text(&self) -> String { format!("\nTo add someone, send them this. It works once, while you're in the party:\n\n  wanparty join {}\n", self.new_invite()) }

    fn try_invite(&self, secret: &str) -> Result<()> {
        let guess: Secret = data_encoding::HEXLOWER.decode(secret.as_bytes())?.try_into().ok().context("bad invite")?;
        let mut inv = self.invite.lock().unwrap();
        // Wrong guesses don't cancel it: 128 bits can't be guessed, and a stranger could use that to spoil your invites.
        ensure!(pair::same(inv.as_ref().context("no invite is open")?, &guess), "wrong invite");
        *inv = None;
        Ok(())
    }

    async fn dial(self: Arc<Self>, id: EndpointId) {
        loop {
            let connected = match self.members.lock().unwrap().get(&id) { None => return, Some(m) => m.conn.is_some() };
            if !connected && let Ok(Ok(conn)) = timeout(STEP, self.ep.connect(id, ALPN)).await {
                let hello = async {
                    let (mut tx, mut rx) = conn.open_bi().await?;
                    tx.write_all(format!("hello {} {}\n", self.id, self.choice).as_bytes()).await?;
                    self.settle(id, choice(line(&mut rx).await?.strip_prefix("welcome ").context("not welcome")?)?)?;
                    anyhow::Ok((tx, rx))
                };
                if let Ok(Ok((tx, rx))) = timeout(STEP, hello).await { self.together(id, &conn, tx, rx).await; }
            }
            sleep(Duration::from_secs(3)).await;
        }
    }

    async fn accept(self: Arc<Self>) -> Result<()> {
        while let Some(inc) = self.ep.accept().await {
            let p = self.clone();
            tokio::spawn(async move {
                let Ok(Ok(conn)) = timeout(STEP, inc).await else { return };
                if p.greet(&conn).await.is_err() {
                    conn.close(1u32.into(), b"not in party");
                    let id = conn.remote_id();
                    let mut seen = p.refused.lock().unwrap();
                    // Once each, and only so many, or a stranger could fill the log.
                    if seen.len() < 50 && seen.insert(id) { p.store.log(&p.file.name, &format!("Refused a connection from {}, who isn't in this party", p.store.name_of(&id))); }
                }
            });
        }
        bail!("stopped listening")
    }

    async fn greet(self: &Arc<Self>, conn: &Connection) -> Result<()> {
        let id = conn.remote_id();
        let (mut tx, mut rx) = timeout(STEP, conn.accept_bi()).await??;
        let l = timeout(STEP, line(&mut rx)).await??;
        let w: Vec<&str> = l.split(' ').collect();
        match w[..] {
            ["hello", party, theirs] if party == self.id && self.members.lock().unwrap().contains_key(&id) => {
                self.settle(id, choice(theirs)?)?;
                tx.write_all(format!("welcome {}\n", self.choice).as_bytes()).await?;
                self.together(id, conn, tx, rx).await;
            }
            ["join", secret, name] => {
                self.try_invite(secret)?;
                let double = self.store.namesake(name, &id).filter(|old| self.members.lock().unwrap().get(old).is_none_or(|m| m.conn.is_none()));
                if let Some(old) = double { self.doubles.lock().unwrap().insert(id, old); }
                let (said, name) = (clean_name(name), self.store.add_friend(name, id)?);
                let taken: Vec<_> = self.members.lock().unwrap().iter().filter(|(i, _)| **i != id).map(|(_, m)| m.ip).chain([self.me]).collect();
                let theirs = free_choice(&id, self.file.choice(&id)?, &taken).context("every address they could have is taken")?;
                let mut reply = format!("party {} {theirs} {} {} {}\n", self.id, self.choice, self.file.name, self.my_name.lock().unwrap());
                for (i, m) in self.members.lock().unwrap().iter().filter(|(i, _)| **i != id && Some(**i) != double) { reply += &format!("member {i} {} {}\n", m.choice, m.name); }
                self.file.set_choice(id, theirs)?;
                self.file.add(id)?;
                self.sync()?;
                self.note(&format!("{said} used your invite and is now in the party"));
                self.tell_all(id, theirs, &name);
                tx.write_all((reply + "end\n").as_bytes()).await?;
                tx.finish()?;
                conn.closed().await;
            }
            _ => bail!("not in this party"),
        }
        Ok(())
    }

    fn tell_all(&self, id: EndpointId, choice: u8, name: &str) {
        for (i, m) in self.members.lock().unwrap().iter() { if *i != id && let Some(n) = &m.news { let _ = n.send(format!("member {id} {choice} {name}\n")); } }
    }

    /// Two members connected: carry packets, and tell each other who else is in the party.
    async fn together(self: &Arc<Self>, id: EndpointId, conn: &Connection, mut tx: SendStream, mut rx: RecvStream) {
        let (news, mut feed) = mpsc::unbounded_channel::<String>();
        let _ = news.send(format!("name {}\n", self.my_name.lock().unwrap()));
        let (name, ip, t) = {
            let mut m = self.members.lock().unwrap();
            let double = self.doubles.lock().unwrap().get(&id).copied();
            for (i, x) in m.iter() { if *i != id && Some(*i) != double { let _ = news.send(format!("member {i} {} {}\n", x.choice, x.name)); } }
            let Some(x) = m.get_mut(&id) else { return };
            if let Some(old) = x.conn.replace(conn.clone()) { old.close(0u32.into(), b"replaced"); }
            x.news = Some(news);
            (x.name.clone(), x.ip, x.t.clone())
        };
        self.note(&format!("{name} is here"));
        let talk = async { while let Some(l) = feed.recv().await { if tx.write_all(l.as_bytes()).await.is_err() { break } } std::future::pending::<()>().await };
        let listen = async { let mut changes = 0; while let Ok(l) = line(&mut rx).await { match l.strip_prefix("name ") { Some(n) if changes < 20 => { changes += 1; self.renamed(id, n) } Some(_) => {} None => self.heard(&l, &self.store.name_of(&id)) } } std::future::pending::<()>().await };
        tokio::select! { _ = self.carry(id, ip, conn, &t) => {}, _ = talk => {}, _ = listen => {} }
        // They may have reconnected already, in which case this is only the old connection ending.
        if let Some(x) = self.members.lock().unwrap().get_mut(&id) && x.conn.as_ref().is_some_and(|c| c.stable_id() == conn.stable_id()) { x.conn = None; x.news = None; self.note(&format!("{} left", x.name)); }
    }

    /// They told us what they're called. The same name on a new key is probably someone who reinstalled, so ask.
    fn renamed(&self, id: EndpointId, name: &str) {
        let before = self.store.name_of(&id);
        if let Some(old) = self.store.namesake(name, &id) && self.members.lock().unwrap().get(&old).is_none_or(|m| m.conn.is_none()) {
            let mut same = self.same.lock().unwrap();
            if same.iter().filter(|(_, new)| *new == id).count() < 3 && same.insert((old, id)) { let _ = self.ask.send(Ask::Same { old, new: id, name: clean_name(name) }); }
        }
        if self.store.they_are_called(id, name).unwrap_or(false) {
            let now = self.store.name_of(&id);
            if let Some(m) = self.members.lock().unwrap().get_mut(&id) { m.name = now.clone(); }
            self.note(&format!("{before} is now called {now}"));
        }
    }

    /// A member mentions another. They only join your side of the party if you say so.
    fn heard(&self, l: &str, from: &str) {
        let Some(Ok((id, choice, name))) = l.strip_prefix("member ").map(mention) else { return };
        if id == self.ep.id() || self.members.lock().unwrap().contains_key(&id) || self.file.declined().map(|d| d.contains(&id)).unwrap_or(true) { return }
        let mut offered = self.offered.lock().unwrap();
        if offered.len() < 20 && offered.insert(id) {
            let name = self.store.friends().ok().and_then(|f| f.get(&id).cloned()).unwrap_or_else(|| clean_name(name));
            let _ = self.ask.send(Ask::Member { id, choice, name, from: from.into() });
        }
    }

    // ---- packets ----
    async fn carry(&self, id: EndpointId, ip: Ipv4Addr, conn: &Connection, t: &Traffic) {
        let (mut tick, mut beat, mut last) = (tokio::time::interval(Duration::from_millis(500)), tokio::time::interval(link::BEAT), "");
        beat.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        t.pulse.restart();
        let watch = link::watch(conn, |e| self.store.log_network(&self.file.name, &format!("{}: {e}", self.store.name_of(&id))));
        tokio::pin!(watch);
        loop {
            tokio::select! {
                _ = &mut watch => {}
                _ = beat.tick() => { let _ = conn.send_datagram(t.pulse.beat().into()); }
                _ = tick.tick() => { let (how, ms, _) = route(conn); if how != last && how != "connecting" { self.note(&format!("  {}: {how}, {ms} ms", self.store.name_of(&id))); last = how; } }
                d = conn.read_datagram() => match d {
                    Ok(d) => match t.pulse.heard(&d, Instant::now()) {
                        None => self.incoming(id, ip, &d, t),
                        Some(None) => {}
                        Some(Some(gap)) => {
                            let text = format!("{}: nothing arrived for {:.1} seconds. Now {}", self.store.name_of(&id), gap.as_secs_f64(), route(conn).0);
                            self.note(&format!("  {text}")); self.store.log_network(&self.file.name, &text);
                        }
                    },
                    Err(e) => { self.store.log_network(&self.file.name, &format!("{}: connection ended: {e}", self.store.name_of(&id))); break }
                },
            }
        }
    }

    async fn outgoing(&self) -> Result<()> {
        loop {
            let p = self.adapter.read().await.context("the network interface went away")?;
            let Some(i) = packet::parse(&p).filter(|i| i.src == self.me) else { continue };
            if i.dst == self.me { self.adapter.write(&p); continue }
            let all = i.dst == BROADCAST || i.dst == Ipv4Addr::BROADCAST;
            if all && i.proto != UDP { continue }
            let to: Vec<_> = self.members.lock().unwrap().iter().filter(|(_, m)| all || m.ip == i.dst).filter_map(|(id, m)| Some((*id, m.conn.clone()?, m.t.clone()))).collect();
            for (id, c, t) in to {
                if !self.guard.allows(&i, id, Dir::Out) { t.blocked_out.fetch_add(1, Relaxed); continue }
                if c.send_datagram(p.clone().into()).is_ok() { count(&t.sent, &t.sent_bytes, p.len()); }
            }
        }
    }

    fn incoming(&self, id: EndpointId, ip: Ipv4Addr, d: &[u8], t: &Traffic) {
        let Some(i) = packet::parse(d) else { return };
        // The sender's address must be the one that goes with their key: nobody can pose as someone else.
        let all = i.dst == BROADCAST || i.dst == Ipv4Addr::BROADCAST;
        if i.src != ip || !(i.dst == self.me || (all && i.proto == UDP)) || !self.guard.allows(&i, id, Dir::In) { t.blocked_in.fetch_add(1, Relaxed); return }
        let mut p = d.to_vec();
        if all { packet::set_dst(&mut p, self.me); }
        self.adapter.write(&p);
        count(&t.got, &t.got_bytes, d.len());
    }

    // ---- talking to you ----
    fn status(&self) -> String {
        let mut s = format!("Party: {}\n\n  {:<14} {:<16} you\n", self.file.name, self.my_name.lock().unwrap(), self.me);
        for x in self.members.lock().unwrap().values() {
            let how = x.conn.as_ref().map(|c| { let (h, ms, lost) = route(c); match x.t.pulse.quality(Instant::now()) {
                Some(q) if q.silent > Duration::from_secs(2) => format!("{h}, NOTHING ARRIVING for {} s", q.silent.as_secs()),
                Some(q) => format!("{h}, {ms} ms, {:.1}% lost in the last minute, {}", q.lost, match q.freezes { 0 => "no freezes".into(), n => format!("froze {n} times, longest {:.1} s", q.longest.as_secs_f64()) }),
                None => format!("{h}, {ms} ms, {lost:.1}% lost"),
            } }).unwrap_or("not here".into());
            s += &format!("  {:<14} {:<16} {how}\n", x.name, x.ip);
        }
        let m = self.members.lock().unwrap();
        let g = |f: fn(&Traffic) -> &AtomicU64| m.values().map(|x| f(&x.t).load(Relaxed)).sum::<u64>();
        s + &format!("\n{}\nPackets: {} sent, {} received. Blocked: {} going out, {} coming in.\n", apps_text(&self.file), g(|t| &t.sent), g(|t| &t.got), g(|t| &t.blocked_out), g(|t| &t.blocked_in))
    }

    /// Other `wanparty` commands reach the running party through a private socket: one word in, text back.
    async fn control(self: Arc<Self>) {
        let path = self.store.control();
        let _ = std::fs::remove_file(&path);
        let Ok(l) = tokio::net::UnixListener::bind(&path) else { return };
        while let Ok((s, _)) = l.accept().await {
            let mut s = BufReader::new(s);
            let mut cmd = String::new();
            if !matches!(timeout(Duration::from_secs(2), s.read_line(&mut cmd)).await, Ok(Ok(_))) { continue }
            let reply = match cmd.trim() {
                "name" => self.file.name.clone(),
                "status" => self.status(),
                "invite" => self.invite_text(),
                "code" => self.new_invite(),
                "state" => self.state().to_string(),
                c if c.starts_with("answer ") => self.answer(c).map(|_| String::new()).unwrap_or_else(|e| format!("Error: {e}")),
                "sync" => self.sync().map(|_| String::new()).unwrap_or_else(|e| format!("Error: {e}")),
                "leave" => { self.leave.notify_one(); format!("You left '{0}'. To go back: wanparty join {0}\n", self.file.name) }
                _ => "Error: unknown command".into(),
            };
            let _ = timeout(Duration::from_secs(2), async { s.write_all(reply.as_bytes()).await?; s.shutdown().await }).await;
        }
    }

    /// None when it no longer needs asking.
    fn words(&self, q: &Ask) -> Option<Words> {
        let party = &self.file.name;
        match q {
            Ask::App(q) if self.guard.decided(&q.app) => None,
            Ask::App(q) => Some(Words {
                title: format!("{} wants to use the network", app_name(&q.app)),
                facts: vec![("Port", q.port.clone()), ("With", format!("everyone in '{party}' ({})", self.members.lock().unwrap().values().map(|m| m.name.clone()).collect::<Vec<_>>().join(", "))), ("Program", q.app.display().to_string())],
                means: "If you allow it, they can reach any port this program opens, and nothing else on your computer.".into(),
            }),
            Ask::Same { old, new, .. } if !self.store.friends().is_ok_and(|f| f.contains_key(old) && f.contains_key(new)) => None,
            Ask::Same { old, new, name } => Some(Words {
                title: format!("Is this the same {name}?"),
                facts: vec![("New key", new.fmt_short().to_string()), ("Old key", old.fmt_short().to_string())],
                means: format!("Someone called {name} joined, and you already know a {name}. If they reinstalled WAN Party or got a new computer, replace the old one. If you're not sure, ask them."),
            }),
            Ask::Member { id, .. } if self.members.lock().unwrap().contains_key(id) => None,
            Ask::Member { name, from, id, .. } => Some(Words {
                title: format!("{from} says {name} is in '{party}' too"),
                facts: vec![("Key", id.fmt_short().to_string())],
                means: format!("If you add {name}, your computers connect, and {name} can reach the apps you allowed in '{party}'."),
            }),
        }
    }

    fn resolve(self: &Arc<Self>, q: Ask, ok: bool) -> Result<()> {
        match q {
            Ask::Same { old, new, name } => { self.doubles.lock().unwrap().remove(&new); if ok { self.store.forget_id(old)?; self.store.they_are_called(new, &name)?; self.store.log(&self.file.name, &format!("You replaced the old {name} with the new one")); } else {
                self.store.distinct(&new)?;
                let m = self.members.lock().unwrap();
                if let (Some(o), Some(Some(n))) = (m.get(&old), m.get(&new).map(|x| &x.news)) { let _ = n.send(format!("member {old} {} {}\n", o.choice, o.name)); }
            } }
            Ask::App(q) => { self.file.set_app(&q.app, ok)?; self.store.log(&self.file.name, &format!("You {} {} ({})", if ok { "allowed" } else { "blocked" }, app_name(&q.app), q.app.display())); }
            Ask::Member { id, choice, name, from } => { self.store.log(&self.file.name, &format!("You {} {name}, who {from} invited", if ok { "added" } else { "turned down" })); if ok { self.store.add_friend(&name, id)?; self.file.set_choice(id, choice)?; self.file.add(id)?; } else { self.file.remove(id)?; } }
        }
        self.sync()
    }

    async fn answers(self: Arc<Self>, mut rx: mpsc::UnboundedReceiver<Ask>) {
        let mut n = 0;
        while let Some(q) = rx.recv().await {
            if self.ui { n += 1; self.waiting.lock().unwrap().push((n, q)); continue }
            let p = self.clone();
            // With nobody there to answer it stays blocked, and no decision is recorded.
            let r = tokio::task::spawn_blocking(move || -> Result<()> {
                let Some(w) = p.words(&q) else { return Ok(()) };
                let facts: String = w.facts.iter().map(|(k, v)| format!("  {:<9}{v}\n", format!("{k}:"))).collect();
                if let Some(ok) = yes(&format!("{}\n{facts}{}\n{}", w.title, w.means, match q { Ask::App(_) => "Allow it?", Ask::Member { .. } => "Add them?", Ask::Same { .. } => "Replace the old one?" })) { p.resolve(q, ok)?; }
                Ok(())
            }).await;
            if let Ok(Err(e)) = r { eprintln!("Error: couldn't save that: {e}"); }
        }
    }

    /// "answer 3 yes", from the menu bar app
    fn answer(self: &Arc<Self>, cmd: &str) -> Result<()> {
        let w: Vec<&str> = cmd.split(' ').collect();
        ensure!(w.len() == 3 && matches!(w[2], "yes" | "no"), "bad answer");
        let id: u64 = w[1].parse()?;
        let q = { let mut v = self.waiting.lock().unwrap(); let i = v.iter().position(|(n, _)| *n == id).context("already answered")?; v.remove(i).1 };
        if self.words(&q).is_some() { self.resolve(q, w[2] == "yes")?; }
        Ok(())
    }

    fn state(&self) -> serde_json::Value {
        let members: Vec<_> = self.members.lock().unwrap().iter().map(|(id, m)| {
            let g = |c: &AtomicU64| c.load(Relaxed);
            let r = m.conn.as_ref().map(route);
            let q = m.conn.as_ref().and_then(|_| m.t.pulse.quality(Instant::now()));
            json!({ "key": id.fmt_short().to_string(), "sent": g(&m.t.sent_bytes), "got": g(&m.t.got_bytes), "blocked": g(&m.t.blocked_out) + g(&m.t.blocked_in), "name": m.name, "ip": m.ip.to_string(), "here": r.is_some(), "direct": r.is_some_and(|r| r.0 == "direct"), "ms": r.map(|r| r.1 as u64), "lost": q.map(|q| q.lost).or(r.map(|r| r.2)), "freezes": q.map(|q| q.freezes), "longest": q.map(|q| q.longest.as_secs_f64()), "silent": q.map(|q| q.silent.as_secs_f64()) })
        }).collect();
        let apps: Vec<_> = apps(&self.file).into_iter().map(|(a, yes, ports)| json!({ "name": app_name(&a), "path": a, "allowed": yes, "ports": ports })).collect();
        let mut waiting = self.waiting.lock().unwrap();
        waiting.retain(|(_, q)| self.words(q).is_some());
        let questions: Vec<_> = waiting.iter().filter_map(|(n, q)| { let w = self.words(q)?; Some(json!({ "id": n, "title": w.title, "facts": w.facts.iter().map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>(), "means": w.means, "yes": match q { Ask::App(_) => "Allow", Ask::Member { .. } => "Add", Ask::Same { .. } => "Replace" } })) }).collect();
        json!({ "name": self.file.name, "me": *self.my_name.lock().unwrap(), "secs": self.since.elapsed().as_secs(), "ip": self.me.to_string(), "members": members, "apps": apps, "questions": questions })
    }
}

/// Exactly what is allowed: the program, and the ports it has open right now.
fn apps(p: &store::Party) -> Vec<(std::path::PathBuf, bool, Vec<String>)> {
    let all = p.apps().unwrap_or_default();
    if all.is_empty() { return vec![] }
    let table = crate::owners::scan();
    all.into_iter().map(|(app, yes)| {
        let o = crate::owners::Owner::App(app.clone());
        let mut ports: Vec<_> = table.iter().filter(|(_, v)| v.contains(&o)).map(|((proto, port), _)| format!("{} {port}", if *proto == UDP { "UDP" } else { "TCP" })).collect();
        ports.sort();
        (app, yes, ports)
    }).collect()
}

pub fn apps_text(p: &store::Party) -> String {
    let all = apps(p);
    if all.is_empty() { return "Apps: none allowed yet. Open a game and you'll be asked.\n".into() }
    let mut s = "Apps\n".to_string();
    for (app, yes, ports) in all {
        s += &format!("  {:<8} {}\n           {}\n           {}\n", if yes { "allowed" } else { "blocked" }, app_name(&app), app.display(), if ports.is_empty() { "not running, or not using the network".into() } else { format!("using {}", ports.join(", ")) });
    }
    s
}

fn route(c: &Connection) -> (&'static str, u128, f64) {
    let paths = c.paths();
    let Some(p) = paths.iter().find(|p| p.is_selected()) else { return ("connecting", 0, 0.0) };
    let s = p.stats();
    (if p.is_ip() { "direct" } else { "relayed (slow, still looking for a direct route)" }, p.rtt().as_millis(), 100.0 * s.lost_packets as f64 / s.udp_tx.datagrams.max(1) as f64)
}

fn yes(question: &str) -> Option<bool> {
    print!("\n{question} [y/N] ");
    let _ = std::io::stdout().flush();
    let mut a = String::new();
    if std::io::stdin().read_line(&mut a).unwrap_or(0) == 0 { println!("(no answer: no)"); return None }
    let y = a.trim().to_lowercase().starts_with('y');
    println!("{}\n", if y { "Yes." } else { "No." });
    Some(y)
}
