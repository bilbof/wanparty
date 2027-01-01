mod adapter;
mod update;
mod guard;
mod link;
mod owners;
mod packet;
mod pair;
mod party;
mod store;

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use iroh::{Endpoint, Watcher, endpoint::{QuicTransportConfig, presets}};
use std::{io::{Read, Write}, path::PathBuf, time::Duration};
use store::{Party, Store, clean_name};

/// LAN parties with friends over the internet.
///
/// A party has friends in it, and the apps you allow. Nothing connects unless you've joined a party,
/// you're in one at a time, and only apps you allowed can use it.
#[derive(Parser)]
#[command(version, after_help = "Your parties, friends and key are kept in ~/.config/wanparty")]
struct Cli { #[command(subcommand)] cmd: Option<Cmd> }

#[derive(Subcommand)]
enum Cmd {
    /// Go into a party, by name or with an invite code
    Join { party: String, #[command(flatten)] who: Who },
    /// Leave the party you're in. It's kept, so you can join again
    Leave,
    /// Who's here, how good the connection is, and what's allowed
    Status,
    /// Your parties: list, create, invite, delete
    #[command(alias = "parties")]
    Party { #[command(subcommand)] cmd: Option<PartyCmd> },
    /// People you know: list, rename, remove
    #[command(alias = "friends")]
    Friend { #[command(subcommand)] cmd: Option<FriendCmd> },
    /// What may use the party: list, allow, block
    #[command(alias = "apps")]
    App { #[command(subcommand)] cmd: Option<AppCmd>, /// Another party than the one you're in
        #[arg(long, global = true)] party: Option<String> },
    /// What happened, and when. Kept on this computer only
    Log { /// How many lines
        #[arg(short, default_value_t = 40)] n: usize, /// Empty the log
        #[arg(long)] clear: bool, /// Freezes and route changes, in detail
        #[arg(long)] network: bool, #[arg(long, hide = true)] json: bool },
    /// Find out why something isn't connecting
    Check,
    /// Show or change what others call you
    Name { new: Option<String> },
    /// See if there's a newer version. Only looks: installing it is up to you
    Update { #[arg(long, hide = true)] json: bool },
    /// Remove WAN Party and everything it keeps from this computer
    Uninstall { #[arg(long, hide = true)] data_only: bool },
    /// Everything, for the menu bar app
    #[command(hide = true)]
    State,
    #[command(hide = true)]
    Tell { words: Vec<String> },
    #[command(hide = true)]
    AdapterHelper { sock: PathBuf, ip: std::net::Ipv4Addr },
    #[cfg(target_os = "macos")]
    #[command(hide = true)]
    AdapterInstall { uid: u32 },
    #[cfg(target_os = "macos")]
    #[command(hide = true)]
    AdapterRemove { /// The Terminal command too
        #[arg(long)] all: bool },
    #[cfg(target_os = "macos")]
    #[command(hide = true)]
    AdapterService { uid: u32 },
}
#[derive(clap::Args)]
struct Who { /// What others call you. Remembered for next time
    #[arg(long)] name: Option<String>,
    #[arg(long, hide = true)] ui: bool }
#[derive(Subcommand)]
enum PartyCmd {
    /// List your parties
    List,
    /// Make a party and go in
    Create { party: String, #[command(flatten)] who: Who },
    /// Get a code that lets one person into the party you're in
    Invite,
    /// Change what you call a party
    Rename { party: String, new: String },
    /// Delete a party from this computer
    Delete { party: String },
}
#[derive(Subcommand)]
enum FriendCmd {
    /// List people, and which of your parties they're in
    List,
    /// Change what you call someone
    Rename { friend: String, new: String },
    /// Take someone out of all your parties, or just one
    Remove { friend: String, /// Only take them out of this party
        #[arg(long)] party: Option<String> },
}
#[derive(Subcommand)]
enum AppCmd {
    /// List apps, where they are, and the ports they're using
    List,
    /// Allow an app, by name or by the path to the program
    Allow { app: String },
    /// Block an app. Takes effect at once
    Block { app: String },
    /// Take back your answer, so you're asked next time
    Reset { app: String },
}

/// Ask the running party something. None if you're not in one.
fn tell(store: &Store, cmd: &str) -> Option<String> {
    let mut s = std::os::unix::net::UnixStream::connect(store.control()).ok()?;
    s.write_all(format!("{cmd}\n").as_bytes()).ok()?;
    let mut t = String::new();
    s.read_to_string(&mut t).ok()?;
    Some(t)
}

/// The party you named, else the one you're in, else your only one.
fn pick(store: &Store, named: Option<String>) -> Result<Party> {
    if let Some(n) = named.or_else(|| tell(store, "name")) { return store.party(&n) }
    let mut all = store.parties()?;
    match all.len() { 0 => bail!("you have no parties yet. Make one with: wanparty party create NAME"), 1 => Ok(all.remove(0)), _ => bail!("which party? Add: --party NAME") }
}

/// An app you've already decided on, by name, or any program by path.
fn find_app(p: &Party, app: &str) -> Result<PathBuf> {
    let hits: Vec<_> = p.apps()?.into_keys().filter(|a| guard::app_name(a).eq_ignore_ascii_case(app)).collect();
    match hits.len() {
        1 => return Ok(hits[0].clone()),
        0 => {}
        _ => bail!("there's more than one '{app}'. Use its full path from: wanparty app"),
    }
    let path = PathBuf::from(app);
    // It may have been deleted since, and you must still be able to block it.
    if p.apps()?.contains_key(&path) { return Ok(path) }
    path.canonicalize().ok().filter(|p| p.is_file()).with_context(|| format!("no app called '{app}' here. Open it while you're in the party and you'll be asked, or give the path to the program"))
}

async fn endpoint(store: &Store) -> Result<Endpoint> {
    // Check every route twice a second and give up on a silent one after three. The default is fifteen, a very long time in a game.
    let quic = QuicTransportConfig::builder().keep_alive_interval(Duration::from_secs(5)).default_path_keep_alive_interval(Duration::from_millis(500)).default_path_max_idle_timeout(Duration::from_secs(3)).max_idle_timeout(Some(Duration::from_secs(20).try_into()?)).build();
    let ep = Endpoint::builder(presets::N0).secret_key(store.key()?).transport_config(quic).path_selector(std::sync::Arc::new(link::Steady)).alpns(vec![party::ALPN.to_vec()]).bind().await?;
    tokio::time::timeout(Duration::from_secs(20), ep.online()).await.context("could not get online (no relay reachable)")?;
    if ep.net_report().get().and_then(|r| r.mapping_varies_by_dest()) == Some(true) { println!("Note: your router makes direct connections harder, so this may be slow."); }
    Ok(ep)
}

/// The name you gave last time, unless you give a new one.
fn my_name(store: &Store, given: Option<String>) -> Result<String> {
    if let Some(n) = given { store.set_my_name(&clean_name(&n))?; }
    Ok(clean_name(&store.my_name()?.or_else(|| std::env::var("USER").ok()).unwrap_or_default()))
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    if let Some(Cmd::AdapterHelper { sock, ip }) = &cli.cmd { return adapter::helper(sock, *ip).inspect_err(|e| println!("{e:#}")) }
    #[cfg(target_os = "macos")]
    match &cli.cmd {
        Some(Cmd::AdapterInstall { uid }) => return adapter::service::install(*uid).inspect_err(|e| println!("{e:#}")),
        Some(Cmd::AdapterRemove { all }) => return adapter::service::remove().and_then(|()| if *all { adapter::service::unlink(std::path::Path::new("/usr/local/bin/wanparty")) } else { Ok(()) }).inspect_err(|e| println!("{e:#}")),
        Some(Cmd::AdapterService { uid }) => return adapter::service::listen(*uid),
        _ => {}
    }
    let store = Store::open()?;
    let enter = || -> Result<_> { store.lock()?.with_context(|| match tell(&store, "name") { Some(n) => format!("you're in '{n}'. Leave it first with: wanparty leave"), None => "WAN Party is still starting or stopping. Try again in a moment".into() }) };
    match cli.cmd.unwrap_or(Cmd::Status) {
        Cmd::Join { party, who } => {
            let _lock = enter()?;
            let party = pair::find(&party).to_string();
            let me = my_name(&store, who.name)?;
            let (p, ep) = if pair::is_code(&party) { let ep = endpoint(&store).await?; (party::redeem(&store, &ep, &party, &me).await?, ep) } else { (store.party(&party)?, endpoint(&store).await?) };
            party::run(store.clone(), p, ep, me, false, who.ui).await?
        }
        Cmd::Update { json } => {
            let (latest, newer) = update::latest().await?;
            if json { println!("{}", serde_json::json!({ "latest": latest })) }
            else if newer { println!("WAN Party {latest} is out. You have {}. Get it from {}", env!("CARGO_PKG_VERSION"), update::SITE) }
            else { println!("You have the newest version, {}.", env!("CARGO_PKG_VERSION")) }
        }
        Cmd::Leave => match tell(&store, "leave") { Some(t) => print!("{t}"), None => println!("You're not in a party.") },
        Cmd::Uninstall { data_only } => {
            let exe = std::env::current_exe()?.canonicalize()?;
            if !data_only && exe.to_string_lossy().contains(".app/") { bail!("use the app for this: Settings > General > Uninstall WAN Party") }
            let lock = enter()?;
            if !data_only {
                println!("This deletes from this computer:\n  {}\n  {} (your key, friends, parties and log)\nYour friends will need to invite you again if you come back.\n\nType yes to go ahead:", exe.display(), store.dir.display());
                let mut s = String::new();
                std::io::stdin().read_line(&mut s)?;
                if s.trim() != "yes" { println!("Nothing was deleted."); return Ok(()) }
            }
            let dir = store.dir.clone();
            let clean = store.clone().forget()?;
            drop(lock);
            if !clean { println!("Kept {}, because it has files in it that aren't WAN Party's.", dir.display()) }
            if !data_only { std::fs::remove_file(&exe).with_context(|| format!("your data is deleted, but {} is still there. Delete it yourself", exe.display()))?; println!("WAN Party is gone from this computer."); }
        }
        Cmd::Status => match tell(&store, "status") { Some(t) => print!("{t}"), None => println!("You're not in a party. Nothing is connected.\n\nGo into one:  wanparty join NAME\nYour parties: wanparty party\nAll commands: wanparty help") },
        Cmd::Party { cmd } => match cmd.unwrap_or(PartyCmd::List) {
            PartyCmd::Create { party, who } => {
                let _lock = enter()?;
                let (me, p) = (my_name(&store, who.name)?, store.create(&party)?);
                store.log(&p.name, "You created the party");
                party::run(store.clone(), p, endpoint(&store).await?, me, true, who.ui).await?
            }
            PartyCmd::Invite => println!("{}", tell(&store, "invite").context("you're not in a party. Go into one first with: wanparty join NAME")?),
            PartyCmd::List => {
                let (now, all) = (tell(&store, "name"), store.parties()?);
                if all.is_empty() { println!("No parties yet. Make one with: wanparty party create NAME") }
                for p in all { println!("{:<14} {}{}", p.name, people(&store, &p)?, if now.as_ref() == Some(&p.name) { "   (you're in it now)" } else { "" }); }
            }
            PartyCmd::Rename { party, new } => {
                let party = store.party(&party)?.name;
                if tell(&store, "name").as_ref() == Some(&party) { bail!("you're in '{party}'. Leave it first with: wanparty leave") }
                let new = store.rename_party(&party, &new)?;
                store.log(&new, &format!("You renamed the party from {party}"));
                println!("'{party}' is now '{new}', on your side.");
            }
            PartyCmd::Delete { party } => {
                let p = store.party(&party)?;
                if tell(&store, "name").as_ref() == Some(&p.name) { bail!("you're in '{party}'. Leave it first with: wanparty leave") }
                p.delete()?;
                store.log(&party, "You deleted the party");
                println!("Deleted '{party}' from this computer.");
            }
        },
        Cmd::Friend { cmd } => {
            match cmd.unwrap_or(FriendCmd::List) {
                FriendCmd::List => for (id, n) in store.friends()? {
                    let ps: Vec<_> = store.parties()?.into_iter().filter(|p| p.members().is_ok_and(|m| m.contains(&id))).map(|p| p.name).collect();
                    println!("{n:<14} {}   {}", id.fmt_short(), if ps.is_empty() { "in none of your parties".into() } else { format!("in {}", ps.join(", ")) });
                },
                FriendCmd::Rename { friend, new } => { let n = store.nickname(&friend, &new)?; store.log("", &format!("You call {friend} {n} now")); println!("You'll see {friend} as {n}. Only you see this.") }
                FriendCmd::Remove { friend, party: Some(party) } => { let p = store.party(&party)?; p.remove(store.friend(&friend)?)?; store.log(&p.name, &format!("You removed {friend}")); println!("{friend} is out of '{}' on your side: you won't connect to each other there.", p.name) }
                FriendCmd::Remove { friend, party: None } => { store.forget_friend(&friend)?; store.log("", &format!("You removed {friend} from your friends and every party")); println!("Removed {friend}. They're out of all your parties.") }
            }
            tell(&store, "sync");
        }
        Cmd::App { cmd, party } => {
            let p = pick(&store, party)?;
            match cmd.unwrap_or(AppCmd::List) {
                AppCmd::List => print!("Party: {}\n\n{}", p.name, party::apps_text(&p)),
                AppCmd::Allow { app } => { let a = find_app(&p, &app)?; p.set_app(&a, true)?; store.log(&p.name, &format!("You allowed {} ({})", guard::app_name(&a), a.display())); println!("Allowed {} in '{}'.\n  {}", guard::app_name(&a), p.name, a.display()) }
                AppCmd::Reset { app } => { let a = find_app(&p, &app)?; p.reset_app(&a)?; store.log(&p.name, &format!("You took back your answer about {}", guard::app_name(&a))); println!("You'll be asked about {} next time.", guard::app_name(&a)) }
                AppCmd::Block { app } => { let a = find_app(&p, &app)?; p.set_app(&a, false)?; store.log(&p.name, &format!("You blocked {} ({})", guard::app_name(&a), a.display())); println!("Blocked {} in '{}'.\n  {}", guard::app_name(&a), p.name, a.display()) }
            }
            tell(&store, "sync");
        }
        Cmd::Log { clear: true, .. } => { store.clear_log()?; println!("The log is empty.") }
        Cmd::Log { n, json: true, network, .. } => println!("{}", serde_json::json!(store.history(network, n)?.iter().map(|(t, p, x)| serde_json::json!({ "at": t, "party": p, "text": x.trim() })).collect::<Vec<_>>())),
        Cmd::Log { n, network, .. } => {
            let all = store.history(network, n)?;
            if all.is_empty() { println!("Nothing has happened yet.") }
            for (t, p, x) in all { println!("{}  {p:<12} {}", local_time(t), x.trim()) }
        }
        Cmd::Check => checkup(&store).await?,
        Cmd::Name { new } => match new {
            Some(n) => { store.set_my_name(&clean_name(&n))?; tell(&store, "sync"); println!("Friends will see you as {}, unless they gave you a nickname.", clean_name(&n)) }
            None => println!("{}", my_name(&store, None)?),
        },
        Cmd::State => {
            let now: serde_json::Value = tell(&store, "state").and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
            let person = |i: &iroh::EndpointId| serde_json::json!({ "name": store.name_of(i), "key": i.fmt_short().to_string(), "called": store.calls_themselves(i) });
            let mut all = vec![];
            for p in store.parties()? {
                let apps: Vec<_> = p.apps()?.into_iter().map(|(a, yes)| serde_json::json!({ "name": guard::app_name(&a), "path": a, "allowed": yes, "ports": [] })).collect();
                all.push(serde_json::json!({ "name": p.name, "members": p.members()?.iter().map(person).collect::<Vec<_>>(), "removed": p.declined()?.iter().map(person).collect::<Vec<_>>(), "apps": apps }));
            }
            println!("{}", serde_json::json!({ "version": env!("CARGO_PKG_VERSION"), "me": my_name(&store, None)?, "key": store.key()?.public().to_string(), "dir": store.dir(), "parties": all, "friends": store.friends()?.keys().map(person).collect::<Vec<_>>(), "now": now }));
        }
        Cmd::Tell { words } => print!("{}", tell(&store, &words.join(" ")).context("you're not in a party")?),
        #[allow(unreachable_patterns)] // the helper commands, handled above
        _ => {}
    }
    Ok(())
}

/// Each line is a result people can read, and paste to whoever is helping them.
async fn checkup(store: &Store) -> Result<()> {
    let say = |ok: bool, what: &str, detail: String| println!("{:<6}{what:<22}{detail}", if ok { "ok" } else { "CHECK" });
    let party = tell(store, "name");
    println!("WAN Party {} on {} ({})\n", env!("CARGO_PKG_VERSION"), std::env::consts::OS, std::env::consts::ARCH);
    say(true, "Party", party.clone().map(|p| format!("in {p}")).unwrap_or("not in one".into()));
    match adapter::route_source(adapter::BROADCAST) {
        Ok(a) if party.is_some() => say(adapter::ours(a), "Virtual network", if adapter::ours(a) { format!("working, at {a}") } else { format!("games would leave from {a}. Is another VPN running?") }),
        Ok(a) => say(!adapter::ours(a), "Virtual network", if adapter::ours(a) { "another program uses WAN Party's addresses (198.18.0.0/15). Often a VPN or proxy".into() } else { "nothing in the way".into() }),
        Err(_) => say(party.is_none(), "Virtual network", if party.is_some() { "no route for games".into() } else { "nothing in the way".into() }),
    }
    // A throwaway key, so this can run while you're in a party.
    let ep = Endpoint::builder(presets::N0).bind().await?;
    let online = tokio::time::timeout(Duration::from_secs(15), ep.online()).await.is_ok();
    say(online, "Relay", if online { "reachable, so friends can find you".into() } else { "can't be reached. Check your internet connection, or whether this network blocks it".into() });
    if let Some(r) = ep.net_report().get() {
        if let Some(u) = &r.preferred_relay { say(true, "Nearest relay", u.host_str().unwrap_or("?").trim_end_matches('.').into()); }
        say(r.has_udp(), "UDP", if r.has_udp() { "works".into() } else { "blocked. You can't connect directly from this network, so games will be too slow".into() });
        match r.mapping_varies_by_dest() {
            Some(v) => say(!v, "Direct connections", if v { "harder: this router uses a new port for every destination. It can still work if your friend's doesn't".into() } else { "should work with most friends".into() }),
            None => say(true, "Direct connections", "couldn't tell".into()),
        }
        say(true, "IPv6", if r.udp_v6 { "works".into() } else { "not available, which is fine".into() });
        if r.captive_portal == Some(true) { say(false, "Wi-Fi sign-in", "this network wants you to sign in first".into()); }
    }
    let _ = tokio::time::timeout(Duration::from_secs(2), ep.close()).await;
    Ok(())
}

fn local_time(t: i64) -> String {
    let (mut tm, mut b, t) = (unsafe { std::mem::zeroed::<libc::tm>() }, [0u8; 32], t as _);
    // SAFETY: both buffers are ours, and strftime writes at most the length it's given.
    let n = unsafe { libc::localtime_r(&t, &mut tm); libc::strftime(b.as_mut_ptr().cast(), b.len(), c"%d %b %H:%M:%S".as_ptr(), &tm) };
    String::from_utf8_lossy(&b[..n]).into()
}

fn people(store: &Store, p: &Party) -> Result<String> {
    let who: Vec<_> = p.members()?.iter().map(|i| store.name_of(i)).collect();
    Ok(if who.is_empty() { "just you".into() } else { who.join(", ") })
}
