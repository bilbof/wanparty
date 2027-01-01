//! The rule: nothing passes unless you allowed that app in this party.
use crate::{owners::{Owner, Owners}, packet::{ICMP, Info, UDP}};
use iroh::EndpointId;
use std::{collections::{BTreeMap, HashMap, HashSet}, net::Ipv4Addr, path::{Path, PathBuf}, sync::Mutex};
use tokio::sync::mpsc;

/// "May this app play?", and what brought it up.
pub struct Question { pub app: PathBuf, pub port: String }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Dir { Out, In }

struct State {
    owners: Owners,
    apps: BTreeMap<PathBuf, bool>,
    asked: HashSet<PathBuf>,
    frags: HashMap<(Ipv4Addr, Ipv4Addr, u16, u8), bool>,
    nags: HashMap<EndpointId, u32>,
}
pub struct Guard { s: Mutex<State>, ask: mpsc::UnboundedSender<Question>, me: Option<PathBuf> }

/// Never carried, whatever owns them: system services, NFS, discovery, screen sharing.
fn reserved(port: u16) -> bool { port < 1024 || matches!(port, 2049 | 3283 | 5353 | 5900) }

impl Guard {
    pub fn new(apps: BTreeMap<PathBuf, bool>, ask: mpsc::UnboundedSender<Question>) -> Self {
        Self { s: Mutex::new(State { owners: Owners::new(), apps, asked: HashSet::new(), frags: HashMap::new(), nags: HashMap::new() }), ask, me: std::env::current_exe().and_then(|p| p.canonicalize()).ok() }
    }

    pub fn allows(&self, i: &Info, friend: EndpointId, dir: Dir) -> bool {
        if i.proto == ICMP { return i.first && !i.more }
        let mut s = self.s.lock().unwrap();
        let frag = (i.src, i.dst, i.id, i.proto);
        let Some((sp, dp)) = i.ports else { return s.frags.get(&frag).copied().unwrap_or(false) };
        let ok = self.decide(&mut s, i.proto, if dir == Dir::Out { sp } else { dp }, friend, dir);
        if i.more {
            if s.frags.len() > 256 { s.frags.clear(); }
            s.frags.insert(frag, ok);
        }
        ok
    }

    fn decide(&self, s: &mut State, proto: u8, port: u16, friend: EndpointId, dir: Dir) -> bool {
        if reserved(port) { return false }
        let owners = s.owners.get(proto, port);
        self.judge(s, owners, format!("{} {port}", if proto == UDP { "UDP" } else { "TCP" }), friend, dir)
    }

    fn judge(&self, s: &mut State, owners: Vec<Owner>, port: String, friend: EndpointId, dir: Dir) -> bool {
        if owners.is_empty() || owners.contains(&Owner::Other) { return false }
        let mut ok = true;
        for o in owners {
            let Owner::App(app) = o else { return false };
            // Our own encrypted traffic must never travel inside itself.
            if self.me.as_ref() == Some(&app) { return false }
            match s.apps.get(&app) {
                Some(true) => {}
                Some(false) => ok = false,
                None => {
                    ok = false;
                    if s.asked.contains(&app) { continue }
                    if dir == Dir::In {
                        // Someone poking at ports must not be able to flood you with questions.
                        let n = s.nags.entry(friend).or_default();
                        if *n >= 3 { continue }
                        *n += 1;
                    }
                    s.asked.insert(app.clone());
                    let _ = self.ask.send(Question { app, port: port.clone() });
                }
            }
        }
        ok
    }

    pub fn decided(&self, app: &Path) -> bool { self.s.lock().unwrap().apps.contains_key(app) }
    pub fn set(&self, apps: BTreeMap<PathBuf, bool>) { let mut s = self.s.lock().unwrap(); 
        // An answer you took back means the question may be asked again.
        let gone: Vec<_> = s.apps.keys().filter(|a| !apps.contains_key(*a)).cloned().collect();
        for a in gone { s.asked.remove(&a); }
        s.apps = apps;
        s.frags.clear();
    }
}

/// "/Applications/Foo.app/Contents/MacOS/run" -> "Foo"
pub fn app_name(p: &Path) -> String {
    let name = p.ancestors().filter(|a| a.extension().is_some_and(|e| e == "app")).last().and_then(|a| a.file_stem()).or(p.file_name());
    name.unwrap_or_default().to_string_lossy().chars().filter(|c| !c.is_control()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn default_is_no_and_answers_apply_at_once() {
        let (tx, mut rx) = mpsc::unbounded_channel();
        let (sam, eve) = (iroh::SecretKey::generate().public(), iroh::SecretKey::generate().public());
        let g = Guard::new([("/games/race".into(), true)].into(), tx);
        let app = |p: &str| Owner::App(p.into());
        let judge = |o: Vec<Owner>, who, dir| g.judge(&mut g.s.lock().unwrap(), o, "UDP 1".into(), who, dir);
        assert!(judge(vec![app("/games/race")], sam, Dir::In));
        assert!(!judge(vec![], sam, Dir::In));
        assert!(!judge(vec![app("/games/race"), Owner::Other], sam, Dir::In));
        assert!(rx.try_recv().is_err());
        assert!(!judge(vec![app("/games/chess")], sam, Dir::Out));
        assert_eq!(rx.try_recv().unwrap().app, PathBuf::from("/games/chess"));
        assert!(!judge(vec![app("/games/chess")], sam, Dir::Out));
        assert!(rx.try_recv().is_err(), "asks once only");
        for i in 0..10 { assert!(!judge(vec![app(&format!("/x{i}"))], eve, Dir::In)); }
        assert_eq!(std::iter::from_fn(|| rx.try_recv().ok()).count(), 3, "a port scan can't flood you");
        assert!(!judge(vec![Owner::App(std::env::current_exe().unwrap().canonicalize().unwrap())], sam, Dir::Out));
        assert!(rx.try_recv().is_err(), "never asks about itself");
        g.set([("/games/race".into(), false), ("/games/chess".into(), true)].into());
        assert!(!judge(vec![app("/games/race")], sam, Dir::In) && judge(vec![app("/games/chess")], sam, Dir::In));
        g.set(Default::default());
        while rx.try_recv().is_ok() {}
        assert!(!judge(vec![app("/games/chess")], sam, Dir::Out));
        assert!(rx.try_recv().is_ok(), "asks again after a reset");
        for p in [22, 445, 5900, 2049, 5353] { assert!(!g.decide(&mut g.s.lock().unwrap(), 6, p, sam, Dir::In)); }
    }
    #[test]
    fn names() {
        assert_eq!(app_name(Path::new("/Applications/Space Race.app/Contents/Resources/bin/x")), "Space Race");
        assert_eq!(app_name(Path::new("/usr/games/chess")), "chess");
    }
}
