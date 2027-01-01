//! What this computer remembers: your key, the names you know people by, and your parties.
//!   secret.key   name   friends   log   parties/<name>/{id, members, declined, addresses, apps}
use anyhow::{Context, Result, bail, ensure};
use iroh::{EndpointId, SecretKey};
use std::{collections::{BTreeMap, BTreeSet}, fs, io::Write, os::unix::fs::{DirBuilderExt, OpenOptionsExt}, path::{Path, PathBuf}};

pub type PartyId = [u8; 16];
#[derive(Clone)]
pub struct Store { pub dir: PathBuf }
#[derive(Clone)]
pub struct Party { pub name: String, dir: PathBuf }

fn private_dir(p: &Path) -> Result<()> { Ok(fs::DirBuilder::new().recursive(true).mode(0o700).create(p)?) }
fn read(p: PathBuf) -> Result<String> { match fs::read_to_string(p) { Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()), r => Ok(r?) } }
/// Replace the whole file or nothing, so a crash can't leave half of it.
fn write(p: PathBuf, text: &str) -> Result<()> {
    let tmp = p.with_extension(format!("{:08x}.tmp", rand::random::<u32>()));
    fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&tmp)?.write_all(text.as_bytes())?;
    Ok(fs::rename(tmp, p)?)
}

/// Where everything is kept. This was called Lanparty before 0.3, so bring that folder along, unless it's still in use.
fn renamed(config: &Path) -> Result<PathBuf> {
    let (old, new) = (config.join("lanparty"), config.join("wanparty"));
    if old.join("secret.key").exists() && !new.exists() {
        ensure!(Store { dir: old.clone() }.lock()?.is_some(), "Lanparty, the old version, is still running. Leave the party and quit it first");
        fs::rename(old, &new)?;
    }
    Ok(new)
}

impl Store {
    pub fn open() -> Result<Self> {
        if let Some(d) = std::env::var_os("WANPARTY_HOME") { return Self::at(d.into()) }
        let config = PathBuf::from(std::env::var_os("HOME").context("HOME is not set")?).join(".config");
        Self::at(renamed(&config)?)
    }
    pub fn at(dir: PathBuf) -> Result<Self> { private_dir(&dir.join("parties"))?; Ok(Self { dir }) }
    /// Deletes everything WAN Party keeps, by name, so a file of yours that ended up here survives. True if nothing is left.
    pub fn forget(self) -> Result<bool> {
        let gone = |r: std::io::Result<()>| match r { Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e), _ => Ok(()) };
        for f in ["secret.key", "name", "friends", "nicknames", "distinct", "log", "network", "rules", "control", "lock", ".DS_Store"] { gone(fs::remove_file(self.dir.join(f))).with_context(|| format!("could not delete {f}"))?; }
        gone(fs::remove_dir_all(self.dir.join("parties")))?;
        Ok(fs::remove_dir(&self.dir).is_ok())
    }
    pub fn control(&self) -> PathBuf { self.dir.join("control") }

    pub fn my_name(&self) -> Result<Option<String>> { Ok(Some(read(self.dir.join("name"))?).filter(|n| !n.is_empty())) }
    pub fn set_my_name(&self, n: &str) -> Result<()> { write(self.dir.join("name"), n) }

    /// Your permanent key, made on first use.
    pub fn key(&self) -> Result<SecretKey> {
        let path = self.dir.join("secret.key");
        if !path.exists() {
            let key = SecretKey::generate();
            fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path)?.write_all(&key.to_bytes())?;
            return Ok(key);
        }
        let bytes: [u8; 32] = fs::read(&path)?.try_into().ok().context("secret.key is damaged")?;
        Ok(SecretKey::from_bytes(&bytes))
    }

    /// The activity log: what happened, on this computer only. Old entries are dropped once it reaches 256 KB.
    pub fn log(&self, party: &str, text: &str) { self.append("log", party, text) }
    /// Technical notes about each connection, for finding out why a game froze.
    pub fn log_network(&self, party: &str, text: &str) { self.append("network", party, text) }
    fn append(&self, file: &str, party: &str, text: &str) {
        let path = self.dir.join(file);
        let line = format!("{}\t{party}\t{}\n", now(), text.replace(['\n', '\t'], " "));
        let _ = fs::OpenOptions::new().create(true).append(true).mode(0o600).open(&path).and_then(|mut f| f.write_all(line.as_bytes()));
        if fs::metadata(&path).is_ok_and(|m| m.len() > 256 * 1024) && let Ok(all) = read(path.clone()) {
            let lines: Vec<&str> = all.lines().collect();
            let _ = write(path, &lines[lines.len() / 2..].iter().map(|l| format!("{l}\n")).collect::<String>());
        }
    }
    /// (time, party, text), newest last
    pub fn history(&self, network: bool, n: usize) -> Result<Vec<(i64, String, String)>> {
        let all = read(self.dir.join(if network { "network" } else { "log" }))?;
        let mut v: Vec<_> = all.lines().rev().take(n).filter_map(|l| { let mut w = l.splitn(3, '\t'); Some((w.next()?.parse().ok()?, w.next()?.into(), w.next()?.into())) }).collect();
        v.reverse();
        Ok(v)
    }
    pub fn clear_log(&self) -> Result<()> { write(self.dir.join("network"), "")?; write(self.dir.join("log"), "") }
    pub fn dir(&self) -> &Path { &self.dir }

    /// Held for as long as you're in a party. None if you already are.
    pub fn lock(&self) -> Result<Option<nix::fcntl::Flock<fs::File>>> {
        let f = fs::OpenOptions::new().create(true).truncate(false).write(true).open(self.dir.join("lock"))?;
        Ok(nix::fcntl::Flock::lock(f, nix::fcntl::FlockArg::LockExclusiveNonblock).ok())
    }

    /// Everyone you know, by the nickname you gave them or else the name they chose.
    pub fn friends(&self) -> Result<BTreeMap<EndpointId, String>> {
        let mut all = self.names("friends")?;
        for (id, n) in self.names("nicknames")? { if let Some(x) = all.get_mut(&id) { *x = n; } }
        Ok(all)
    }
    /// What they call themselves, if you call them something else.
    pub fn calls_themselves(&self, id: &EndpointId) -> Option<String> { let n = self.names("friends").ok()?.remove(id)?; (n != self.name_of(id)).then_some(n) }
    fn names(&self, file: &str) -> Result<BTreeMap<EndpointId, String>> {
        read(self.dir.join(file))?.lines().filter(|l| !l.is_empty()).map(|l| {
            let (name, id) = l.split_once(' ').with_context(|| format!("the {file} file is damaged"))?;
            Ok((id.parse()?, name.into()))
        }).collect()
    }
    pub fn name_of(&self, id: &EndpointId) -> String { self.friends().ok().and_then(|f| f.get(id).cloned()).unwrap_or_else(|| id.fmt_short().to_string()) }
    pub fn friend(&self, name: &str) -> Result<EndpointId> {
        self.friends()?.into_iter().find(|(_, n)| n == name).map(|(i, _)| i).with_context(|| format!("you don't know anyone called '{name}'. See: wanparty friend"))
    }
    /// Someone you know keeps the name you have for them.
    pub fn add_friend(&self, name: &str, id: EndpointId) -> Result<String> {
        match self.friends()?.remove(&id) { Some(n) => Ok(n), None => { self.they_are_called(id, name)?; Ok(self.name_of(&id)) } }
    }
    /// They told us their name. True if that changes what you see. A name that's taken gets a number, so nobody can pass for someone else.
    pub fn they_are_called(&self, id: EndpointId, name: &str) -> Result<bool> {
        let (before, mut own, others) = (self.name_of(&id), self.names("friends")?, self.others(&id)?);
        own.insert(id, unique(&clean_name(name), |n| others.contains(n)));
        self.write_names("friends", &own)?;
        Ok(self.name_of(&id) != before)
    }
    /// A nickname only you see. Empty goes back to the name they chose.
    pub fn nickname(&self, friend: &str, new: &str) -> Result<String> {
        let (id, mut given) = (self.friend(friend)?, self.names("nicknames")?);
        if new.trim().is_empty() { given.remove(&id); } else {
            let new = clean_name(new);
            ensure!(!self.others(&id)?.contains(&new), "you already know a '{new}'");
            given.insert(id, new);
        }
        self.write_names("nicknames", &given)?;
        Ok(self.name_of(&id))
    }
    /// Every name in use by anyone else, chosen or given.
    fn others(&self, id: &EndpointId) -> Result<BTreeSet<String>> { Ok(self.names("friends")?.into_iter().chain(self.names("nicknames")?).filter(|(i, _)| i != id).map(|(_, n)| n).collect()) }
    /// Someone else you know who goes by this name, unless you've said they're two people.
    pub fn namesake(&self, name: &str, id: &EndpointId) -> Option<EndpointId> {
        let two = read(self.dir.join("distinct")).ok()?;
        if two.lines().any(|l| l == id.to_string()) { return None }
        self.names("friends").ok()?.into_iter().find(|(i, n)| i != id && *n == clean_name(name)).map(|(i, _)| i)
    }
    pub fn distinct(&self, id: &EndpointId) -> Result<()> { let p = self.dir.join("distinct"); write(p.clone(), &(read(p)? + &format!("{id}\n"))) }
    /// Out of the address book and out of every party.
    pub fn forget_friend(&self, name: &str) -> Result<()> { self.forget_id(self.friend(name)?) }
    pub fn forget_id(&self, id: EndpointId) -> Result<()> {
        for p in self.parties()? { if p.members()?.contains(&id) { p.remove(id)?; } }
        for f in ["friends", "nicknames"] { let mut all = self.names(f)?; if all.remove(&id).is_some() { self.write_names(f, &all)?; } }
        Ok(())
    }
    fn write_names(&self, file: &str, all: &BTreeMap<EndpointId, String>) -> Result<()> { write(self.dir.join(file), &all.iter().map(|(i, n)| format!("{n} {i}\n")).collect::<String>()) }

    pub fn parties(&self) -> Result<Vec<Party>> {
        let mut v: Vec<_> = fs::read_dir(self.dir.join("parties"))?.flatten().filter(|e| e.path().join("id").exists())
            .map(|e| Party { name: e.file_name().to_string_lossy().into(), dir: e.path() }).collect();
        v.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(v)
    }
    pub fn party(&self, name: &str) -> Result<Party> { self.parties()?.into_iter().find(|p| p.name.eq_ignore_ascii_case(name)).with_context(|| format!("you have no party called '{name}'. See: wanparty party")) }
    pub fn create(&self, name: &str) -> Result<Party> {
        let name = clean_party(name);
        ensure!(self.party(&name).is_err(), "you already have a party called '{name}'. Go back to it with: wanparty join {name}");
        self.save_party(&name, &rand::random())
    }
    /// Save a party you were invited to. If you're already in it, that one is kept.
    pub fn joined(&self, name: &str, id: &PartyId) -> Result<Party> {
        for p in self.parties()? { if p.id()? == *id { return Ok(p) } }
        self.save_party(&unique(&clean_party(name), |n| self.party(n).is_ok()), id)
    }
    pub fn rename_party(&self, old: &str, new: &str) -> Result<String> {
        let (p, new) = (self.party(old)?, clean_party(new));
        ensure!(new.eq_ignore_ascii_case(&p.name) || self.party(&new).is_err(), "you already have a party called '{new}'");
        fs::rename(&p.dir, self.dir.join("parties").join(&new))?;
        Ok(new)
    }
    fn save_party(&self, name: &str, id: &PartyId) -> Result<Party> {
        let dir = self.dir.join("parties").join(name);
        private_dir(&dir)?;
        write(dir.join("id"), &data_encoding::HEXLOWER.encode(id))?;
        Ok(Party { name: name.into(), dir })
    }
}

impl Party {
    pub fn id(&self) -> Result<PartyId> { data_encoding::HEXLOWER.decode(read(self.dir.join("id"))?.trim().as_bytes())?.try_into().ok().context("the party file is damaged") }
    fn ids(&self, file: &str) -> Result<BTreeSet<EndpointId>> { read(self.dir.join(file))?.lines().map(|l| Ok(l.parse()?)).collect() }
    fn write_ids(&self, file: &str, ids: &BTreeSet<EndpointId>) -> Result<()> { write(self.dir.join(file), &ids.iter().map(|i| format!("{i}\n")).collect::<String>()) }
    pub fn members(&self) -> Result<BTreeSet<EndpointId>> { self.ids("members") }
    pub fn declined(&self) -> Result<BTreeSet<EndpointId>> { self.ids("declined") }
    fn move_id(&self, id: EndpointId, from: &str, to: &str) -> Result<()> {
        let (mut a, mut b) = (self.ids(from)?, self.ids(to)?);
        a.remove(&id); b.insert(id);
        self.write_ids(from, &a)?;
        self.write_ids(to, &b)
    }
    pub fn add(&self, id: EndpointId) -> Result<()> { self.move_id(id, "declined", "members") }
    /// Remembered, so others in the party can't quietly bring them back.
    pub fn remove(&self, id: EndpointId) -> Result<()> { self.move_id(id, "members", "declined") }

    /// Which of their possible addresses someone uses here. Nearly always 0, which isn't written down.
    pub fn choice(&self, id: &EndpointId) -> Result<u8> { Ok(self.choices()?.get(id).copied().unwrap_or(0)) }
    fn choices(&self) -> Result<BTreeMap<EndpointId, u8>> {
        read(self.dir.join("addresses"))?.lines().map(|l| { let (id, c) = l.split_once(' ').context("the addresses file is damaged")?; Ok((id.parse()?, c.parse()?)) }).collect()
    }
    pub fn set_choice(&self, id: EndpointId, choice: u8) -> Result<()> {
        let mut all = self.choices()?;
        if all.get(&id).copied().unwrap_or(0) == choice { return Ok(()) }
        if choice == 0 { all.remove(&id); } else { all.insert(id, choice); }
        write(self.dir.join("addresses"), &all.iter().map(|(i, c)| format!("{i} {c}\n")).collect::<String>())
    }

    /// Apps you allowed (true) or blocked (false) in this party.
    pub fn apps(&self) -> Result<BTreeMap<PathBuf, bool>> {
        read(self.dir.join("apps"))?.lines().map(|l| match l.split_once(' ') { Some((v @ ("allow" | "block"), p)) => Ok((p.into(), v == "allow")), _ => bail!("the apps file is damaged") }).collect()
    }
    pub fn set_app(&self, app: &Path, yes: bool) -> Result<()> {
        let mut all = self.apps()?;
        ensure!(app.to_str().is_some_and(|a| !a.contains('\n')), "unusual app path");
        all.insert(app.into(), yes);
        self.write_apps(&all)
    }
    /// Forget your answer, so you're asked next time.
    pub fn reset_app(&self, app: &Path) -> Result<()> { let mut all = self.apps()?; all.remove(app); self.write_apps(&all) }
    fn write_apps(&self, all: &BTreeMap<PathBuf, bool>) -> Result<()> {
        write(self.dir.join("apps"), &all.iter().map(|(p, y)| format!("{} {}\n", if *y { "allow" } else { "block" }, p.display())).collect::<String>())
    }
    pub fn delete(self) -> Result<()> {
        for f in ["id", "members", "declined", "addresses", "apps"] { let _ = fs::remove_file(self.dir.join(f)); }
        Ok(fs::remove_dir(self.dir)?)
    }
}

fn now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }
fn unique(base: &str, taken: impl Fn(&str) -> bool) -> String { std::iter::once(base.to_string()).chain((2..).map(|n| format!("{base}{n}"))).find(|n| !taken(n)).unwrap() }

/// Names come from other computers, so only keep characters that are safe to print and to use as a folder.
pub fn clean_name(name: &str) -> String { clean(name, "friend").to_lowercase() }
/// Party names keep their capitals, and spaces become hyphens.
pub fn clean_party(name: &str) -> String { clean(&name.split_whitespace().collect::<Vec<_>>().join("-"), "party") }
fn clean(name: &str, empty: &str) -> String {
    let s: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(24).collect();
    let s = s.trim_matches('-');
    if s.is_empty() { empty.into() } else { s.into() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_are_made_safe() {
        assert_eq!(clean_name("Sam \x1b[31m\n../x"), "sam31mx");
        assert_eq!(clean_name("  "), "friend");
        assert_eq!(clean_name("--help"), "help");
        assert_eq!((clean_party("RaceNight"), clean_party(" Race  Night! "), clean_party("../..")), ("RaceNight".into(), "Race-Night".into(), "party".into()));
    }
    #[test]
    fn parties_keep_their_own_people_and_apps() {
        let dir = std::env::temp_dir().join(format!("lp-test-{:x}", rand::random::<u64>()));
        let s = Store::at(dir.clone()).unwrap();
        let (a, b) = (SecretKey::generate().public(), SecretKey::generate().public());
        assert_eq!((s.add_friend("Sam", a).unwrap(), s.add_friend("sam", b).unwrap(), s.add_friend("x", a).unwrap()), ("sam".into(), "sam2".into(), "sam".into()));
        let (p, q) = (s.create("Friday").unwrap(), s.create("work").unwrap());
        assert!(s.create("friday").is_err());
        assert_eq!(s.my_name().unwrap(), None);
        s.set_my_name("will").unwrap();
        assert_eq!(s.my_name().unwrap(), Some("will".into()));
        assert_eq!(s.joined("other", &p.id().unwrap()).unwrap().name, "Friday");
        assert_eq!(s.joined("friday", &[9; 16]).unwrap().name, "friday2");
        assert_eq!(s.party("FRIDAY").unwrap().name, "Friday");
        assert_eq!(s.rename_party("friday", "FRIday").unwrap(), "FRIday");
        let p = s.party("friday").unwrap();
        p.add(a).unwrap(); p.add(b).unwrap(); q.add(a).unwrap();
        p.set_choice(a, 3).unwrap(); p.set_choice(b, 1).unwrap(); p.set_choice(b, 0).unwrap();
        assert_eq!((p.choice(&a).unwrap(), p.choice(&b).unwrap(), q.choice(&a).unwrap()), (3, 0, 0));
        p.set_app(Path::new("/games/space race"), true).unwrap();
        assert!(q.apps().unwrap().is_empty());
        assert_eq!(p.apps().unwrap().get(Path::new("/games/space race")), Some(&true));
        p.set_app(Path::new("/games/space race"), false).unwrap();
        assert_eq!(p.apps().unwrap().into_values().collect::<Vec<_>>(), [false]);
        s.forget_friend("sam").unwrap();
        assert!(!p.members().unwrap().contains(&a) && !q.members().unwrap().contains(&a) && p.members().unwrap().contains(&b));
        assert!(p.declined().unwrap().contains(&a));
        p.reset_app(Path::new("/games/space race")).unwrap();
        assert!(p.apps().unwrap().is_empty());
        assert_eq!(s.rename_party("friday2", "Sat").unwrap(), "Sat");
        assert!(s.rename_party("sat", "work").is_err() && s.party("friday2").is_err());
        s.log("friday", "one\ttwo\nthree");
        assert_eq!(s.history(false, 9).unwrap()[0].2, "one two three");
        for _ in 0..3000 { s.log("friday", &"x".repeat(100)); }
        assert!(fs::metadata(dir.join("log")).unwrap().len() <= 256 * 1024, "the log can't grow forever");
        s.clear_log().unwrap();
        p.delete().unwrap();
        assert!(s.party("friday").is_err());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn forgetting_deletes_only_our_files() {
        for mine in [false, true] {
            let dir = std::env::temp_dir().join(format!("lp-forget-{:x}", rand::random::<u64>()));
            let s = Store::at(dir.clone()).unwrap();
            s.create("friday").unwrap();
            fs::write(dir.join("secret.key"), "x").unwrap();
            if mine { fs::write(dir.join("photo.jpg"), "x").unwrap(); }
            assert_eq!(s.forget().unwrap(), !mine);
            let left: Vec<_> = fs::read_dir(&dir).map(|d| d.map(|f| f.unwrap().file_name()).collect()).unwrap_or_default();
            assert_eq!(left, if mine { vec!["photo.jpg"] } else { vec![] });
            let _ = fs::remove_dir_all(dir);
        }
    }

    #[test]
    fn names_belong_to_their_owner() {
        let dir = std::env::temp_dir().join(format!("lp-names-{:x}", rand::random::<u64>()));
        let s = Store::at(dir.clone()).unwrap();
        let (a, b) = (SecretKey::generate().public(), SecretKey::generate().public());
        s.add_friend("alex", a).unwrap();
        assert!(s.they_are_called(a, "alexa").unwrap() && !s.they_are_called(a, "alexa").unwrap());
        assert_eq!(s.name_of(&a), "alexa");
        // A nickname wins, and theirs is still kept up to date underneath.
        assert_eq!(s.nickname("alexa", "Sam").unwrap(), "sam");
        assert!(!s.they_are_called(a, "alex").unwrap());
        assert_eq!((s.name_of(&a), s.calls_themselves(&a)), ("sam".into(), Some("alex".into())));
        // Nobody can take a name you use for someone else.
        s.add_friend("sam", b).unwrap();
        assert_eq!(s.name_of(&b), "sam2");
        assert!(s.nickname("sam2", "alex").is_err());
        assert_eq!(s.nickname("sam", "").unwrap(), "alex");
        // The same person after a reinstall.
        assert_eq!((s.namesake("Alex", &b), s.namesake("alex", &a)), (Some(a), None));
        let p = s.create("friday").unwrap(); p.add(a).unwrap(); p.add(b).unwrap();
        s.forget_id(a).unwrap(); s.they_are_called(b, "alex").unwrap();
        assert_eq!(s.friends().unwrap().into_values().collect::<Vec<_>>(), ["alex"]);
        assert_eq!(p.members().unwrap().into_iter().collect::<Vec<_>>(), [b]);
        s.add_friend("alex", a).unwrap(); s.distinct(&a).unwrap();
        assert_eq!(s.namesake("alex", &a), None);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_old_folder_comes_along_once() {
        let c = std::env::temp_dir().join(format!("wp-old-{:x}", rand::random::<u64>()));
        let old = Store::at(c.join("lanparty")).unwrap();
        let (key, _) = (old.key().unwrap().public(), old.create("friday").unwrap());
        let busy = old.lock().unwrap().unwrap();
        assert!(renamed(&c).is_err() && !c.join("wanparty").exists());
        drop(busy);
        let new = Store::at(renamed(&c).unwrap()).unwrap();
        assert!(new.key().unwrap().public() == key && new.party("friday").is_ok() && !c.join("lanparty").exists());
        // A second old folder never replaces the new one.
        Store::at(c.join("lanparty")).unwrap().key().unwrap();
        assert_eq!(Store::at(renamed(&c).unwrap()).unwrap().key().unwrap().public(), key);
        fs::remove_dir_all(c).unwrap();
    }
}
