//! Which app on this computer owns a network port? Only looks at processes run by this user, so a port
//! held by a system service has no owner here and stays blocked.
use std::{collections::HashMap, path::PathBuf, time::{Duration, Instant}};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Owner { App(PathBuf), Other }
pub type Table = HashMap<(u8, u16), Vec<Owner>>;

pub struct Owners { at: Option<Instant>, table: Table }

impl Owners {
    pub fn new() -> Self { Self { at: None, table: Table::new() } }
    pub fn get(&mut self, proto: u8, port: u16) -> Vec<Owner> {
        let age = self.at.map(|t| t.elapsed()).unwrap_or(Duration::MAX);
        let known = self.table.contains_key(&(proto, port));
        if age > Duration::from_secs(2) || (!known && age > Duration::from_millis(250)) {
            self.table = scan();
            self.at = Some(Instant::now());
        }
        self.table.get(&(proto, port)).cloned().unwrap_or_default()
    }
}

fn add(t: &mut Table, proto: u8, port: u16, o: Owner) {
    let v = t.entry((proto, port)).or_default();
    if port != 0 && !v.contains(&o) { v.push(o); }
}

#[cfg(target_os = "macos")]
pub fn scan() -> Table {
    use libproc::libproc::{bsd_info::BSDInfo, file_info::{ListFDs, ProcFDType, pidfdinfo},
        net_info::{SocketFDInfo, SocketInfoKind}, proc_pid::{listpidinfo, pidinfo, pidpath}};
    use libproc::processes::{ProcFilter, pids_by_type};
    let mut t = Table::new();
    let uid = nix::unistd::getuid().as_raw();
    for pid in pids_by_type(ProcFilter::ByUID { uid }).unwrap_or_default() {
        let pid = pid as i32;
        let Ok(info) = pidinfo::<BSDInfo>(pid, 0) else { continue };
        let Ok(fds) = listpidinfo::<ListFDs>(pid, info.pbi_nfiles as usize) else { continue };
        let mut path = None;
        for fd in fds {
            if !matches!(ProcFDType::from(fd.proc_fdtype), ProcFDType::Socket) { continue }
            let Ok(s) = pidfdinfo::<SocketFDInfo>(pid, fd.proc_fd) else { continue };
            // SAFETY: soi_kind says which member of the union is valid.
            let (proto, port) = match SocketInfoKind::from(s.psi.soi_kind) {
                SocketInfoKind::In if s.psi.soi_protocol == 17 => (17, unsafe { s.psi.soi_proto.pri_in.insi_lport }),
                SocketInfoKind::Tcp => (6, unsafe { s.psi.soi_proto.pri_tcp.tcpsi_ini.insi_lport }),
                _ => continue,
            };
            let p = path.get_or_insert_with(|| pidpath(pid).map(|p| Owner::App(p.into())).unwrap_or(Owner::Other)).clone();
            add(&mut t, proto, u16::from_be(port as u16), p);
        }
    }
    t
}

#[cfg(target_os = "linux")]
pub fn scan() -> Table {
    use std::fs;
    let me = nix::unistd::getuid().as_raw();
    let mut by_inode: HashMap<String, Vec<PathBuf>> = HashMap::new();
    for e in fs::read_dir("/proc").into_iter().flatten().flatten() {
        if !e.file_name().to_string_lossy().bytes().all(|b| b.is_ascii_digit()) { continue }
        let (Ok(exe), Ok(fds)) = (fs::read_link(e.path().join("exe")), fs::read_dir(e.path().join("fd"))) else { continue };
        for fd in fds.flatten() {
            if let Ok(l) = fs::read_link(fd.path()) {
                if let Some(i) = l.to_string_lossy().strip_prefix("socket:[").and_then(|s| s.strip_suffix(']')) { by_inode.entry(i.into()).or_default().push(exe.clone()); }
            }
        }
    }
    let mut t = Table::new();
    for (file, proto) in [("udp", 17), ("udp6", 17), ("tcp", 6), ("tcp6", 6)] {
        for line in fs::read_to_string(format!("/proc/net/{file}")).unwrap_or_default().lines().skip(1) {
            let f: Vec<&str> = line.split_whitespace().collect();
            if f.len() < 10 || f[9] == "0" { continue }
            let Some(port) = f[1].rsplit(':').next().and_then(|p| u16::from_str_radix(p, 16).ok()) else { continue };
            let mine = f[7].parse() == Ok(me);
            // Programs can share a socket, and every one of them has to be allowed.
            match by_inode.get(f[9]).filter(|_| mine) { Some(all) => for p in all { add(&mut t, proto, port, Owner::App(p.clone())); }, None => add(&mut t, proto, port, Owner::Other) }
        }
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_this_program_by_port() {
        let u = std::net::UdpSocket::bind("0.0.0.0:0").unwrap();
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let me = Owner::App(std::env::current_exe().unwrap().canonicalize().unwrap());
        let start = Instant::now();
        let t = scan();
        println!("scan took {:?}", start.elapsed());
        assert_eq!(t.get(&(17, u.local_addr().unwrap().port())), Some(&vec![me.clone()]));
        assert_eq!(t.get(&(6, l.local_addr().unwrap().port())), Some(&vec![me]));
    }
    #[test]
    fn everyone_sharing_a_socket_counts() {
        use std::os::{fd::AsRawFd, unix::process::CommandExt};
        let u = std::net::UdpSocket::bind("0.0.0.0:0").unwrap();
        let fd = u.as_raw_fd();
        let mut c = std::process::Command::new("sleep");
        // SAFETY: fcntl is safe to call between fork and exec. Only the child keeps the socket open.
        unsafe { c.arg("20").pre_exec(move || { libc::fcntl(fd, libc::F_SETFD, 0); Ok(()) }); }
        let mut c = c.spawn().unwrap();
        let n = scan().get(&(17, u.local_addr().unwrap().port())).map_or(0, |v| v.len());
        c.kill().unwrap(); c.wait().unwrap();
        assert_eq!(n, 2);
    }
}
