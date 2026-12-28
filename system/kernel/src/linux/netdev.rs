//! The network interfaces the way programs asked before netlink, and most
//! still do: the `SIOCGIF…` ioctls on any socket, /sys/class/net and
//! /proc/net/dev. Wine's nsiproxy fills GetAdaptersAddresses with them:
//! without, every adapter was of an unknown kind and in an unknown state,
//! and programs that keep those that are up (Node, Chromium's WebRTC)
//! found no network.

use super::netlink::interfaces;
use super::{err, user_bytes, user_bytes_mut};
use alloc::string::String;
use alloc::vec::Vec;

const IFF_UP: u32 = 1;
const IFF_BROADCAST: u32 = 2;
const IFF_LOOPBACK: u32 = 8;
const IFF_RUNNING: u32 = 0x40;
const IFF_MULTICAST: u32 = 0x1000;

const ARPHRD_ETHER: u16 = 1;
const ARPHRD_LOOPBACK: u16 = 772;
const AF_INET: u16 = 2;

/// `struct ifreq`: the name, then a union.
const IFREQ: usize = 40;
const NAME: usize = 16;

/// An interface, as these three ways tell of it.
struct Dev {
    index: u32,
    name: String,
    mac: Option<[u8; 6]>,
    /// Address and mask, when it has them.
    ip: Option<([u8; 4], [u8; 4])>,
}

impl Dev {
    fn up(&self) -> bool {
        self.ip.is_some()
    }

    fn kind(&self) -> u16 {
        if self.mac.is_some() { ARPHRD_ETHER } else { ARPHRD_LOOPBACK }
    }

    fn mtu(&self) -> u32 {
        if self.mac.is_some() { 1500 } else { 65536 }
    }

    fn flags(&self) -> u32 {
        let state = if self.up() { IFF_UP | IFF_RUNNING } else { 0 };
        state | if self.mac.is_some() { IFF_BROADCAST | IFF_MULTICAST } else { IFF_LOOPBACK }
    }
}

fn devs() -> Vec<Dev> {
    let dev = |(index, name, mac, config): (u32, String, Option<[u8; 6]>, Option<crate::net::Config>)| {
        let ip = if mac.is_none() { Some(([127, 0, 0, 1], [255, 0, 0, 0])) } else { config.map(|c| (c.ip.0, c.mask.0)) };
        Dev { index, name, mac, ip }
    };
    interfaces().into_iter().map(dev).collect()
}

/// A `struct sockaddr_in` with this address.
fn inet(ip: [u8; 4]) -> [u8; 16] {
    let mut sa = [0u8; 16];
    sa[..2].copy_from_slice(&AF_INET.to_le_bytes());
    sa[4..8].copy_from_slice(&ip);
    sa
}

/// The ioctls about interfaces; None: not one of them.
pub fn ioctl(req: u64, arg: u64) -> Option<i64> {
    const SIOCGIFNAME: u64 = 0x8910;
    const SIOCGIFCONF: u64 = 0x8912;
    const SIOCGIFFLAGS: u64 = 0x8913;
    const SIOCGIFADDR: u64 = 0x8915;
    const SIOCGIFBRDADDR: u64 = 0x8919;
    const SIOCGIFNETMASK: u64 = 0x891B;
    const SIOCGIFMETRIC: u64 = 0x891D;
    const SIOCGIFMTU: u64 = 0x8921;
    const SIOCGIFHWADDR: u64 = 0x8927;
    const SIOCGIFINDEX: u64 = 0x8933;
    const SIOCGIFTXQLEN: u64 = 0x8942;
    if req == SIOCGIFCONF {
        return Some(conf(arg).map_or_else(|e| e, |()| 0));
    }
    if !matches!(
        req,
        SIOCGIFNAME | SIOCGIFFLAGS | SIOCGIFADDR | SIOCGIFBRDADDR | SIOCGIFNETMASK | SIOCGIFMETRIC | SIOCGIFMTU | SIOCGIFHWADDR | SIOCGIFINDEX | SIOCGIFTXQLEN
    ) {
        return None;
    }
    let b = match user_bytes_mut(arg, IFREQ as u64) {
        Ok(b) => b,
        Err(e) => return Some(e),
    };
    let devs = devs();
    let (name, value) = b.split_at_mut(NAME);
    if req == SIOCGIFNAME {
        let index = u32::from_le_bytes(value[..4].try_into().unwrap());
        let Some(d) = devs.iter().find(|d| d.index == index) else { return Some(-err::ENODEV) };
        name.fill(0);
        name[..d.name.len()].copy_from_slice(d.name.as_bytes());
        return Some(0);
    }
    let wanted = name.split(|&c| c == 0).next().unwrap_or_default();
    let Some(d) = devs.iter().find(|d| d.name.as_bytes() == wanted) else { return Some(-err::ENODEV) };
    let mut int = |v: u32| value[..4].copy_from_slice(&v.to_le_bytes());
    match req {
        SIOCGIFFLAGS => value[..2].copy_from_slice(&(d.flags() as u16).to_le_bytes()),
        SIOCGIFMETRIC => int(0),
        SIOCGIFMTU => int(d.mtu()),
        SIOCGIFINDEX => int(d.index),
        SIOCGIFTXQLEN => int(1000),
        SIOCGIFHWADDR => {
            value[..16].fill(0);
            value[..2].copy_from_slice(&d.kind().to_le_bytes());
            value[2..8].copy_from_slice(&d.mac.unwrap_or_default());
        }
        _ => {
            let Some((ip, mask)) = d.ip else { return Some(-err::EADDRNOTAVAIL) };
            let ip = match req {
                SIOCGIFADDR => ip,
                SIOCGIFNETMASK => mask,
                _ if d.mac.is_none() => [0; 4],
                _ => (u32::from_be_bytes(ip) | !u32::from_be_bytes(mask)).to_be_bytes(),
            };
            value[..16].copy_from_slice(&inet(ip));
        }
    }
    Some(0)
}

/// SIOCGIFCONF: the interfaces that have an address, as many as fit; only
/// the room they need when there is no buffer.
fn conf(arg: u64) -> Result<(), i64> {
    let c = user_bytes(arg, 16)?;
    let room = i32::from_le_bytes(c[..4].try_into().unwrap()).max(0) as usize / IFREQ;
    let buf = u64::from_le_bytes(c[8..16].try_into().unwrap());
    let devs = devs();
    let mut n = 0;
    for d in devs.iter() {
        let Some((ip, _)) = d.ip else { continue };
        if buf != 0 {
            if n == room {
                break;
            }
            let b = user_bytes_mut(buf + (n * IFREQ) as u64, IFREQ as u64)?;
            b.fill(0);
            b[..d.name.len()].copy_from_slice(d.name.as_bytes());
            b[NAME..NAME + 16].copy_from_slice(&inet(ip));
        }
        n += 1;
    }
    user_bytes_mut(arg, 4)?.copy_from_slice(&((n * IFREQ) as i32).to_le_bytes());
    Ok(())
}

/// /proc/net/dev: justOS counts nothing per interface.
pub fn proc_dev() -> String {
    let mut t = String::from(
        "Inter-|   Receive                                                |  Transmit\n \
         face |bytes    packets errs drop fifo frame compressed multicast|bytes    packets errs drop fifo colls carrier compressed\n",
    );
    for d in devs() {
        t.push_str(&alloc::format!("{:>6}:       0       0    0    0    0     0          0         0        0       0    0    0    0     0       0          0\n", d.name));
    }
    t
}

/// The files of /sys/class/net/<name>.
const FILES: [&str; 8] = ["addr_len", "address", "carrier", "flags", "ifindex", "mtu", "operstate", "type"];

const CLASS: &str = "/sys/class/net";

fn split(text: &str) -> Option<(Dev, &str)> {
    let rest = text.strip_prefix(CLASS)?.strip_prefix('/')?;
    let (name, file) = rest.split_once('/').unwrap_or((rest, ""));
    devs().into_iter().find(|d| d.name == name).map(|d| (d, file))
}

pub fn sys_file(text: &str) -> Option<String> {
    let (d, file) = split(text)?;
    let up = d.up() as u32;
    Some(match file {
        "addr_len" => String::from("6\n"),
        "address" => {
            let m = d.mac.unwrap_or_default();
            alloc::format!("{:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}\n", m[0], m[1], m[2], m[3], m[4], m[5])
        }
        "carrier" => alloc::format!("{up}\n"),
        "flags" => alloc::format!("{:#x}\n", d.flags()),
        "ifindex" => alloc::format!("{}\n", d.index),
        "mtu" => alloc::format!("{}\n", d.mtu()),
        // The loopback's is unknown on Linux too.
        "operstate" => String::from(if d.mac.is_none() { "unknown\n" } else if up == 1 { "up\n" } else { "down\n" }),
        "type" => alloc::format!("{}\n", d.kind()),
        _ => return None,
    })
}

pub fn sys_dir(text: &str) -> Option<Vec<(String, bool)>> {
    let text = text.trim_end_matches('/');
    let mut v = alloc::vec![(String::from("."), true), (String::from(".."), true)];
    if text == CLASS {
        v.extend(devs().into_iter().map(|d| (d.name, true)));
        return Some(v);
    }
    let (_, "") = split(text)? else { return None };
    v.extend(FILES.iter().map(|f| (String::from(*f), false)));
    Some(v)
}
