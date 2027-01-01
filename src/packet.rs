//! Just enough IPv4 to decide whether a packet may pass, and to turn a broadcast into a unicast.
use std::net::Ipv4Addr;

pub const TCP: u8 = 6;
pub const UDP: u8 = 17;
pub const ICMP: u8 = 1;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Info {
    pub src: Ipv4Addr, pub dst: Ipv4Addr, pub proto: u8, pub id: u16,
    /// (source, destination) ports; None on later fragments and on ping
    pub ports: Option<(u16, u16)>,
    pub first: bool, pub more: bool,
}

pub fn parse(p: &[u8]) -> Option<Info> {
    if p.len() < 20 || p[0] >> 4 != 4 { return None }
    let head = (p[0] & 15) as usize * 4;
    let total = u16::from_be_bytes([p[2], p[3]]) as usize;
    if head < 20 || total != p.len() || total < head { return None }
    let frag = u16::from_be_bytes([p[6], p[7]]);
    let first = frag & 0x1fff == 0;
    let proto = p[9];
    let ports = match proto {
        TCP | UDP if first => {
            let b = p.get(head..head + if proto == TCP { 20 } else { 8 })?;
            Some((u16::from_be_bytes([b[0], b[1]]), u16::from_be_bytes([b[2], b[3]])))
        }
        TCP | UDP => None,
        // Ping and its reply only, never redirects or other control messages.
        ICMP if first && matches!(p.get(head), Some(0 | 8)) => None,
        _ => return None,
    };
    Some(Info {
        src: Ipv4Addr::new(p[12], p[13], p[14], p[15]), dst: Ipv4Addr::new(p[16], p[17], p[18], p[19]),
        proto, id: u16::from_be_bytes([p[4], p[5]]), ports, first, more: frag & 0x2000 != 0,
    })
}

fn adjust(sum: [u8; 2], old: [u8; 4], new: [u8; 4]) -> [u8; 2] {
    let w = |a: [u8; 4], i: usize| u16::from_be_bytes([a[i], a[i + 1]]) as u32;
    let mut s = !u16::from_be_bytes(sum) as u32;
    for i in [0, 2] { s += (!(w(old, i) as u16)) as u32 + w(new, i); }
    while s >> 16 != 0 { s = (s & 0xffff) + (s >> 16); }
    (!(s as u16)).to_be_bytes()
}

/// Point a UDP packet at a new destination and fix both checksums.
pub fn set_dst(p: &mut [u8], new: Ipv4Addr) {
    let head = (p[0] & 15) as usize * 4;
    let old: [u8; 4] = [p[16], p[17], p[18], p[19]];
    let new = new.octets();
    let s = adjust([p[10], p[11]], old, new);
    p[10..12].copy_from_slice(&s);
    p[16..20].copy_from_slice(&new);
    let first = u16::from_be_bytes([p[6], p[7]]) & 0x1fff == 0;
    if p[9] == UDP && first && p.len() >= head + 8 && p[head + 6..head + 8] != [0, 0] {
        let s = adjust([p[head + 6], p[head + 7]], old, new);
        p[head + 6..head + 8].copy_from_slice(if s == [0, 0] { &[0xff, 0xff] } else { &s });
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    fn sum(b: &[u8], mut s: u32) -> u16 {
        for c in b.chunks(2) { s += u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)]) as u32; }
        while s >> 16 != 0 { s = (s & 0xffff) + (s >> 16); }
        !(s as u16)
    }
    pub fn udp(src: [u8; 4], dst: [u8; 4], sp: u16, dp: u16, body: &[u8]) -> Vec<u8> {
        let len = 28 + body.len() as u16;
        let mut p = vec![0x45, 0, (len >> 8) as u8, len as u8, 0, 9, 0, 0, 64, UDP, 0, 0];
        p.extend(src); p.extend(dst);
        let s = sum(&p, 0).to_be_bytes(); p[10..12].copy_from_slice(&s);
        let mut u = [sp.to_be_bytes(), dp.to_be_bytes(), (len - 20).to_be_bytes(), [0, 0]].concat();
        u.extend(body);
        let s = l4(&src, &dst, &u).to_be_bytes(); u[6..8].copy_from_slice(&s);
        p.extend(u); p
    }
    fn l4(src: &[u8], dst: &[u8], u: &[u8]) -> u16 { sum(&[src, dst, &[0, UDP], &(u.len() as u16).to_be_bytes(), u].concat(), 0) }
    #[test]
    fn rewriting_keeps_checksums_valid() {
        for n in 0..300u32 {
            let mut p = udp([198, 18, 1, n as u8], [198, 19, 255, 255], 8086, 8086, &n.to_be_bytes().repeat(3)[..(n % 12) as usize]);
            set_dst(&mut p, Ipv4Addr::new(198, 18, (n / 7) as u8, 3));
            assert_eq!(sum(&p[..20], 0), 0);
            assert_eq!(l4(&p[12..16], &p[16..20], &p[20..]), 0);
        }
    }
    #[test]
    fn bad_packets_are_refused() {
        let good = udp([198, 18, 0, 1], [198, 18, 0, 2], 1, 2, b"hi");
        assert_eq!(parse(&good).unwrap().ports, Some((1, 2)));
        for n in 0..good.len() { assert!(parse(&good[..n]).is_none()); }
        let mut p = good.clone(); p[9] = 47; assert!(parse(&p).is_none());
        let mut p = good.clone(); p[0] = 0x4f; assert!(parse(&p).is_none());
        let mut p = good.clone(); p[9] = ICMP; p[20] = 5; assert!(parse(&p).is_none());
        p[20] = 8; assert!(parse(&p).is_some());
        let mut p = good; p[7] = 1; let i = parse(&p).unwrap(); assert!(!i.first && i.ports.is_none());
    }
}
