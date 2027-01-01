//! The virtual network interface. Making one needs admin rights, so a tiny helper does only that, hands the
//! open interface back and exits. Everything else runs as you. The interface vanishes when WAN Party stops.
use anyhow::{Context, Result, bail, ensure};
use nix::sys::socket::{ControlMessage, ControlMessageOwned, MsgFlags, recvmsg, sendmsg};
use std::{io::{IoSlice, IoSliceMut, Read, Write}, net::Ipv4Addr, os::{fd::{AsRawFd, FromRawFd, OwnedFd, RawFd}, unix::{fs::DirBuilderExt, net::{UnixListener, UnixStream}}}, path::Path, process::Command, time::Duration};
use tokio::io::{Interest, unix::AsyncFd};

pub const MTU: usize = 1150; // always fits in one QUIC datagram, and holds the largest packets LAN games usually send
pub const BROADCAST: Ipv4Addr = Ipv4Addr::new(198, 19, 255, 255);
#[cfg(target_os = "macos")]
const MASK: &str = "255.254.0.0";

/// How many addresses a key has to choose from: one for each four bytes of it.
pub const CHOICES: u8 = 8;
/// Everyone's address comes from their key, inside 198.18.0.0/15 (reserved for testing, never on the internet).
/// It's choice 0 unless that clashed with someone when they joined the party.
pub fn address(id: &iroh::EndpointId, choice: u8) -> Ipv4Addr {
    let at = (choice % CHOICES) as usize * 4;
    let n = u32::from_be_bytes(id.as_bytes()[at..at + 4].try_into().unwrap()) % ((1 << 17) - 2) + 1;
    Ipv4Addr::from(u32::from(Ipv4Addr::new(198, 18, 0, 0)) + n)
}
/// The first address nobody else has, trying the one they had before first.
pub fn free_choice(id: &iroh::EndpointId, before: u8, taken: &[Ipv4Addr]) -> Option<u8> {
    std::iter::once(before).chain(0..CHOICES).find(|c| !taken.contains(&address(id, *c)))
}

fn run(cmd: &str, args: &[&str]) -> Result<()> {
    let out = Command::new(cmd).args(args).output().with_context(|| format!("could not run {cmd}"))?;
    ensure!(out.status.success(), "{cmd} {}: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim());
    Ok(())
}
fn check(r: i32) -> Result<i32> { if r < 0 { Err(std::io::Error::last_os_error().into()) } else { Ok(r) } }

#[cfg(target_os = "macos")]
fn create(ip: Ipv4Addr) -> Result<OwnedFd> {
    #[repr(C)] struct CtlInfo { id: u32, name: [u8; 96] }
    unsafe {
        let fd = OwnedFd::from_raw_fd(check(libc::socket(libc::PF_SYSTEM, libc::SOCK_DGRAM, 2))?);
        let mut info = CtlInfo { id: 0, name: [0; 96] };
        let n = b"com.apple.net.utun_control"; info.name[..n.len()].copy_from_slice(n);
        check(libc::ioctl(fd.as_raw_fd(), 0xc0644e03, &mut info))?;
        let mut a: libc::sockaddr_ctl = std::mem::zeroed();
        a.sc_len = size_of::<libc::sockaddr_ctl>() as u8; a.sc_family = libc::AF_SYSTEM as u8; a.ss_sysaddr = 2; a.sc_id = info.id;
        check(libc::connect(fd.as_raw_fd(), &a as *const _ as *const _, size_of::<libc::sockaddr_ctl>() as u32))?;
        let (mut name, mut len) = ([0u8; 32], 32u32);
        check(libc::getsockopt(fd.as_raw_fd(), 2, 2, name.as_mut_ptr().cast(), &mut len))?;
        let name = std::ffi::CStr::from_bytes_until_nul(&name)?.to_str()?;
        let ip = ip.to_string();
        run("/sbin/ifconfig", &[name, "inet", &ip, &ip, "netmask", MASK, "mtu", &MTU.to_string(), "up"])?;
        run("/sbin/route", &["-q", "-n", "add", "-inet", "-net", "198.18.0.0/15", "-interface", name])?;
        Ok(fd)
    }
}

#[cfg(target_os = "linux")]
fn create(ip: Ipv4Addr) -> Result<OwnedFd> {
    let f = std::fs::OpenOptions::new().read(true).write(true).open("/dev/net/tun")?;
    let mut req = [0u8; 40];
    req[..8].copy_from_slice(b"wanparty");
    req[16..18].copy_from_slice(&0x1001u16.to_ne_bytes()); // IFF_TUN | IFF_NO_PI
    unsafe { check(libc::ioctl(f.as_raw_fd(), 0x400454ca, req.as_mut_ptr()))?; }
    let ipcmd = ["/usr/sbin/ip", "/sbin/ip", "/usr/bin/ip"].into_iter().find(|p| Path::new(p).exists()).context("the 'ip' command is missing")?;
    run(ipcmd, &["addr", "add", &format!("{ip}/15"), "broadcast", &BROADCAST.to_string(), "dev", "wanparty"])?;
    run(ipcmd, &["link", "set", "dev", "wanparty", "mtu", &MTU.to_string(), "up"])?;
    Ok(f.into())
}

/// Runs with admin rights: make the interface, pass it back, exit.
pub fn helper(sock: &Path, ip: Ipv4Addr) -> Result<()> {
    in_range(ip)?;
    root()?;
    let s = UnixStream::connect(sock)?;
    let fd = create(ip)?;
    give(&s, &fd)
}

/// Hand an open interface to the main program, and stay until it says it has it. If we left earlier, macOS
/// would see an interface nobody holds and shut its receiving side for good.
fn give(s: &UnixStream, fd: &OwnedFd) -> Result<()> {
    sendmsg::<()>(s.as_raw_fd(), &[IoSlice::new(b"x")], &[ControlMessage::ScmRights(&[fd.as_raw_fd()])], MsgFlags::empty(), None)?;
    s.set_read_timeout(Some(Duration::from_secs(10)))?;
    (&*s).read_exact(&mut [0u8]).context("WAN Party did not take the interface")
}

fn take(s: &UnixStream) -> Result<OwnedFd> {
    let mut b = [0u8; 1];
    let mut iov = [IoSliceMut::new(&mut b)];
    let mut space = nix::cmsg_space!([RawFd; 1]);
    let msg = recvmsg::<()>(s.as_raw_fd(), &mut iov, Some(&mut space), MsgFlags::empty())?;
    for c in msg.cmsgs()? {
        if let ControlMessageOwned::ScmRights(f) = c && let Some(&fd) = f.first() {
            let fd = unsafe { OwnedFd::from_raw_fd(fd) };
            (&*s).write_all(b"k")?;
            return Ok(fd);
        }
    }
    bail!("the helper did not hand over the interface")
}

/// The helper you can choose to install, so macOS doesn't ask for your password every time. launchd starts it when
/// you join a party and it quits soon after. It only takes requests from the user who installed it, and the only
/// thing it can do is add an interface in WAN Party's own address range.
#[cfg(target_os = "macos")]
pub mod service {
    use super::*;
    use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf};
    const LABEL: &str = "com.bilbof.wanparty.helper";
    const EXE: &str = "/Library/PrivilegedHelperTools/com.bilbof.wanparty.helper";
    const PLIST: &str = "/Library/LaunchDaemons/com.bilbof.wanparty.helper.plist";
    const SOCK: &str = "/var/run/com.bilbof.wanparty.helper.sock";
    unsafe extern "C" { fn launch_activate_socket(name: *const libc::c_char, fds: *mut *mut libc::c_int, n: *mut usize) -> libc::c_int; }

    pub fn plist(label: &str, exe: &str, sock: &str, uid: u32) -> String {
        format!(r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>Label</key><string>{label}</string>
  <key>ProgramArguments</key><array><string>{exe}</string><string>adapter-service</string><string>{uid}</string></array>
  <key>Sockets</key><dict><key>s</key><dict>
    <key>SockPathName</key><string>{sock}</string><key>SockPathOwner</key><integer>{uid}</integer><key>SockPathMode</key><integer>384</integer>
  </dict></dict>
</dict></plist>
"#)
    }
    /// Written fresh, not copied, so nothing about the original file comes along. Swapped in whole.
    fn put(path: &str, data: &[u8], mode: u32) -> Result<()> {
        let tmp = PathBuf::from(format!("{path}.new"));
        let _ = fs::remove_file(&tmp);
        let mut f = fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        f.write_all(data)?;
        f.set_permissions(fs::Permissions::from_mode(mode))?;
        Ok(fs::rename(tmp, path)?)
    }
    fn stop() { let _ = Command::new("/bin/launchctl").args(["bootout", &format!("system/{LABEL}")]).output(); }

    pub fn install(uid: u32) -> Result<()> {
        ensure!(uid >= 500, "not a normal user");
        root()?;
        let me = fs::read(std::env::current_exe()?)?;
        let dir = Path::new(EXE).parent().unwrap();
        if !dir.exists() { fs::create_dir(dir)?; fs::set_permissions(dir, fs::Permissions::from_mode(0o755))?; }
        stop();
        put(EXE, &me, 0o755)?;
        put(PLIST, plist(LABEL, EXE, SOCK, uid).as_bytes(), 0o644)?;
        // It can take launchd a moment to let go of an older copy.
        let mut r = Ok(());
        for _ in 0..10 { r = run("/bin/launchctl", &["bootstrap", "system", PLIST]); if r.is_ok() { break } std::thread::sleep(Duration::from_millis(300)); }
        // Its socket appears a moment later, and joining straight away needs it.
        for _ in 0..50 { if r.is_err() || Path::new(SOCK).exists() { break } std::thread::sleep(Duration::from_millis(100)); }
        if r.is_ok() && !Path::new(SOCK).exists() { r = Err(anyhow::anyhow!("macOS did not start the helper")); }
        if r.is_err() { let _ = remove(); }
        r
    }
    pub fn remove() -> Result<()> {
        root()?;
        stop();
        for f in [PLIST, EXE, SOCK] { match fs::remove_file(f) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e).with_context(|| format!("could not remove {f}")), _ => {} } }
        Ok(())
    }

    /// The Terminal command from Settings, and only if it is still ours.
    pub fn unlink(link: &Path) -> Result<()> {
        if fs::read_link(link).is_ok_and(|t| t.ends_with("WAN Party.app/Contents/MacOS/wanparty")) { fs::remove_file(link)? }
        Ok(())
    }

    /// Started by launchd with its socket ready. Quits after ten quiet seconds.
    pub fn listen(uid: u32) -> Result<()> {
        let (mut fds, mut n) = (std::ptr::null_mut(), 0usize);
        let e = unsafe { launch_activate_socket(c"s".as_ptr(), &mut fds, &mut n) };
        ensure!(e == 0 && n == 1, "only macOS starts this ({e})");
        // SAFETY: launchd gave us exactly one open listening socket.
        let l = unsafe { UnixListener::from_raw_fd(*fds) };
        loop {
            let mut p = libc::pollfd { fd: l.as_raw_fd(), events: libc::POLLIN, revents: 0 };
            if unsafe { libc::poll(&mut p, 1, 10_000) } <= 0 { return Ok(()) }
            let (s, _) = l.accept()?;
            if let Err(e) = answer(&s, uid, create) { let _ = (&s).write_all(format!("{e:#}").as_bytes()); }
        }
    }
    pub fn answer(s: &UnixStream, uid: u32, make: impl Fn(Ipv4Addr) -> Result<OwnedFd>) -> Result<()> {
        let (mut u, mut g) = (0, 0);
        check(unsafe { libc::getpeereid(s.as_raw_fd(), &mut u, &mut g) })?;
        ensure!(u == uid, "this helper belongs to another user");
        s.set_read_timeout(Some(Duration::from_secs(5)))?;
        let mut b = [0u8; 4]; // the address, and nothing else
        (&*s).read_exact(&mut b)?;
        let ip = Ipv4Addr::from(b);
        in_range(ip)?;
        give(s, &make(ip)?)
    }
    /// None when it isn't installed or doesn't work, and then you're asked for your password as usual.
    pub fn ask(ip: Ipv4Addr) -> Option<OwnedFd> {
        // Test profiles must never reach the real helper.
        if std::env::var_os("WANPARTY_HOME").is_some() { return None }
        let s = UnixStream::connect(SOCK).ok()?;
        s.set_read_timeout(Some(Duration::from_secs(10))).ok()?;
        (&s).write_all(&ip.octets()).ok()?;
        take(&s).inspect_err(|e| println!("The installed helper didn't work ({e:#}), so asking for your password.")).ok()
    }
}

/// From the Mac app only the effective user is root, which is not enough for `route`.
fn root() -> Result<()> { unsafe { check(libc::setuid(0)).context("this needs admin rights")?; } Ok(()) }
fn in_range(ip: Ipv4Addr) -> Result<()> { ensure!(ip.octets()[0] == 198 && ip.octets()[1] & 0xfe == 18, "address out of range"); Ok(()) }

fn via_helper(ip: Ipv4Addr, party: &str, ui: bool) -> Result<OwnedFd> {
    #[cfg(target_os = "macos")]
    if let Some(fd) = service::ask(ip) { return Ok(fd) }
    let dir = std::env::temp_dir().join(format!("wanparty-{:016x}", rand::random::<u64>()));
    std::fs::DirBuilder::new().mode(0o700).create(&dir)?;
    let result = (|| {
        let path = dir.join("s");
        let l = UnixListener::bind(&path)?;
        l.set_nonblocking(true)?;
        let exe = std::env::current_exe()?;
        // The Mac app asks for the password itself, so the request carries its name. We tell it what to run on
        // stdout, and it sends a line back when the helper has finished or you said no.
        let (mut child, mut from_app) = (None, None);
        if ui && cfg!(target_os = "macos") {
            println!("adapter\t{}\t{ip}\t{party}", path.display());
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || { let mut l = String::new(); let _ = std::io::stdin().read_line(&mut l); let _ = tx.send(l); });
            from_app = Some(rx);
        } else {
            println!("\nGoing into '{party}'. Your password is needed for one thing: adding a virtual network interface at {ip}.\nWAN Party itself does not run as admin. Nothing is installed, and it is gone when you leave.\n");
            let c = Command::new("sudo").args(["-p", "Password for %u: "]).arg(&exe).arg("adapter-helper").arg(&path).arg(ip.to_string()).spawn();
            child = Some(c.context("could not ask for your password")?);
        }
        let s = loop {
            // Look for the end first, so a helper that connected just before finishing is still picked up.
            let ended = match (&mut child, &from_app) {
                (Some(c), _) => c.try_wait()?.map(|_| "the network interface was not created, so you're not in the party".to_string()),
                (_, Some(rx)) => rx.try_recv().ok().map(|l| if l.trim().is_empty() { "the network interface was not created, so you're not in the party".into() } else { l.trim().to_string() }),
                _ => None,
            };
            match l.accept() {
                Ok((s, _)) => break s,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(e) => return Err(e.into()),
            }
            if let Some(why) = ended { bail!(why) }
            std::thread::sleep(Duration::from_millis(20));
        };
        s.set_nonblocking(false)?;
        let fd = take(&s);
        if let Some(mut c) = child { ensure!(c.wait()?.success(), "the network interface was not created"); }
        fd
    })();
    let _ = std::fs::remove_dir_all(&dir);
    result
}

/// Where this computer would send game traffic from. In our range without us running means another VPN uses it.
pub fn route_source(to: Ipv4Addr) -> Result<std::net::IpAddr> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0")?;
    s.set_broadcast(true)?;
    s.connect((to, 9))?;
    Ok(s.local_addr()?.ip())
}
pub fn ours(a: std::net::IpAddr) -> bool { matches!(a, std::net::IpAddr::V4(a) if a.octets()[0] == 198 && a.octets()[1] & 0xfe == 18) }

/// Make sure this computer really sends game traffic to our interface, not out to the normal network.
pub fn check_route(to: Ipv4Addr) -> Result<()> {
    let from = route_source(to)?;
    ensure!(ours(from), "this computer is not routing games to WAN Party (they would leave from {from}). Is another VPN running?");
    Ok(())
}

pub struct Adapter(AsyncFd<OwnedFd>);
const PRE: usize = if cfg!(target_os = "macos") { 4 } else { 0 }; // macOS puts the address family first

impl Adapter {
    pub fn open(ip: Ipv4Addr, party: &str, ui: bool) -> Result<Self> {
        let fd = create(ip).or_else(|_| via_helper(ip, party, ui))?;
        unsafe {
            let fl = check(libc::fcntl(fd.as_raw_fd(), libc::F_GETFL))?;
            check(libc::fcntl(fd.as_raw_fd(), libc::F_SETFL, fl | libc::O_NONBLOCK))?;
            check(libc::fcntl(fd.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC))?;
        }
        // SAFETY: OwnedFd always reports the same descriptor and keeps it open for as long as we hold it.
        Ok(Self(unsafe { AsyncFd::register_with_interest(fd, Interest::READABLE) }?))
    }
    pub async fn read(&self) -> std::io::Result<Vec<u8>> {
        let mut b = vec![0u8; 2048];
        let n = self.0.async_io(Interest::READABLE, |fd| {
            let n = unsafe { libc::read(fd.as_raw_fd(), b.as_mut_ptr().cast(), b.len()) };
            match n { 0 => Err(std::io::ErrorKind::UnexpectedEof.into()), n if n < 0 => Err(std::io::Error::last_os_error()), n => Ok(n as usize) }
        }).await?;
        b.truncate(n);
        Ok(b.split_off(PRE.min(n)))
    }
    pub fn write(&self, p: &[u8]) {
        let mut b = Vec::with_capacity(PRE + p.len());
        if PRE == 4 { b.extend_from_slice(&(libc::AF_INET as u32).to_be_bytes()); }
        b.extend_from_slice(p);
        unsafe { libc::write(self.0.as_raw_fd(), b.as_ptr().cast(), b.len()) }; // a full queue just drops, like any network
    }
}

#[cfg(test)]
mod tests {
    /// The giver runs in a thread and drops its copy as soon as it may, as the real helper does by exiting.
    #[test]
    fn a_handed_over_socket_can_still_receive() {
        use super::*;
        let (a, b) = UnixStream::pair().unwrap();
        let u = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        let to = u.local_addr().unwrap();
        let t = std::thread::spawn(move || give(&a, &OwnedFd::from(u)).unwrap());
        std::thread::sleep(Duration::from_millis(100));
        let u = std::net::UdpSocket::from(take(&b).unwrap());
        t.join().unwrap();
        u.set_read_timeout(Some(Duration::from_secs(1))).unwrap();
        std::net::UdpSocket::bind("127.0.0.1:0").unwrap().send_to(b"hi", to).unwrap();
        assert_eq!(u.recv(&mut [0u8; 8]).unwrap(), 2);
    }
    #[test]
    fn addresses_stay_in_range() {
        for i in 0..2000 {
            let a = super::address(&iroh::SecretKey::generate().public(), (i % 8) as u8);
            assert!(a.octets()[0] == 198 && a.octets()[1] & 0xfe == 18 && a != super::BROADCAST && a.octets() != [198, 18, 0, 0]);
        }
    }

    #[test]
    fn a_clash_moves_on_to_the_next_address() {
        use super::*;
        let id = iroh::SecretKey::generate().public();
        let all: Vec<_> = (0..CHOICES).map(|c| address(&id, c)).collect();
        assert_eq!(free_choice(&id, 0, &[]), Some(0));
        assert_eq!(free_choice(&id, 0, &all[..1]), Some(1));
        assert_eq!(free_choice(&id, 0, &all[..3]), Some(3));
        assert_eq!(free_choice(&id, 5, &all[..1]), Some(5), "keeps the one they had");
        assert_eq!(free_choice(&id, 1, &all[1..2]), Some(0));
        assert_eq!(free_choice(&id, 0, &all), None);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_installed_helper_only_does_its_one_job() {
        use super::*;
        let me = nix::unistd::getuid().as_raw();
        let made = |_| Ok(OwnedFd::from(UnixStream::pair()?.0));
        let ask = |ip: [u8; 4], uid| {
            let (a, b) = UnixStream::pair().unwrap();
            let t = std::thread::spawn(move || service::answer(&b, uid, made).is_ok());
            (&a).write_all(&ip).unwrap();
            let got = take(&a).is_ok();
            (got, t.join().unwrap())
        };
        assert_eq!(ask([198, 18, 0, 5], me), (true, true));
        assert_eq!(ask([192, 168, 0, 5], me), (false, false), "only our own addresses");
        assert_eq!(ask([198, 18, 0, 5], me + 1), (false, false), "only for whoever installed it");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn only_our_own_terminal_command_is_removed() {
        let d = std::env::temp_dir().join(format!("lp-link-{:x}", rand::random::<u64>()));
        std::fs::create_dir(&d).unwrap();
        let (ours, other, file) = (d.join("a"), d.join("b"), d.join("c"));
        std::os::unix::fs::symlink("/Applications/WAN Party.app/Contents/MacOS/wanparty", &ours).unwrap();
        std::os::unix::fs::symlink("/usr/bin/true", &other).unwrap();
        std::fs::write(&file, "x").unwrap();
        for p in [&ours, &other, &file, &d.join("none")] { super::service::unlink(p).unwrap(); }
        assert!(ours.symlink_metadata().is_err() && other.symlink_metadata().is_ok() && file.exists());
        std::fs::remove_dir_all(d).unwrap();
    }
}
