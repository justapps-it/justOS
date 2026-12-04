//! The time from the network (SNTP, RFC 4330): asked when the network comes
//! up and then every few hours, while "Ora automatica" is on.

use super::{resolve, send_udp, udp_bind, udp_close, udp_try_recv};
use crate::task;
use alloc::string::String;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// The servers, in order.
const SERVERS: &[&str] = &["pool.ntp.org", "time.cloudflare.com", "time.google.com"];
/// Seconds from 1900 (NTP's epoch) to 1970.
const NTP_1970: u64 = 2_208_988_800;
/// Again after this long (ms).
const EVERY_MS: u64 = 6 * 3600 * 1000;

static AUTO: AtomicBool = AtomicBool::new(false);
static RUNNING: AtomicBool = AtomicBool::new(false);
/// Uptime (ms) of the last time from the network, 0: none yet.
static LAST: AtomicU64 = AtomicU64::new(0);

/// "Ora automatica" on or off (the settings). On, a thread keeps the time.
pub fn set_auto(on: bool) {
    AUTO.store(on, Ordering::Relaxed);
    if on && !RUNNING.swap(true, Ordering::Relaxed) {
        if task::spawn("sntp", run).is_none() {
            RUNNING.store(false, Ordering::Relaxed);
        }
    }
}

fn run() {
    let mut next = 0u64;
    let mut failures = 0u32;
    while AUTO.load(Ordering::Relaxed) {
        let now = crate::time::uptime_ms();
        if now >= next && super::online() {
            match query_any() {
                Ok(unix) => {
                    crate::time::set_utc(unix);
                    LAST.store(now.max(1), Ordering::Relaxed);
                    crate::info!("time", "time from the network: {unix}");
                    failures = 0;
                    next = now + EVERY_MS;
                }
                Err(e) => {
                    failures += 1;
                    crate::warn!("time", "no time from the network: {e}");
                    // 10 s, 20 s, 40 s ... up to 10 minutes.
                    next = now + (10_000u64 << failures.min(6)).min(600_000);
                }
            }
        }
        task::sleep_ms(2000);
    }
    RUNNING.store(false, Ordering::Relaxed);
}

/// Seconds since the last time from the network (None: none since the start).
pub fn since_last() -> Option<u64> {
    let t = LAST.load(Ordering::Relaxed);
    (t != 0).then(|| (crate::time::uptime_ms().saturating_sub(t)) / 1000)
}

fn query_any() -> Result<u64, String> {
    let mut last = String::from("no server");
    for name in SERVERS {
        match query(name) {
            Ok(t) => return Ok(t),
            Err(e) => last = alloc::format!("{name}: {e}"),
        }
    }
    Err(last)
}

/// Asks `server` once. Returns Unix time (UTC), corrected by half the
/// round trip.
pub fn query(server: &str) -> Result<u64, &'static str> {
    let ip = resolve(server)?;
    let port = udp_bind(0)?;
    let result = (|| {
        // LI 0, version 4, mode 3 (client); the rest zero but the transmit
        // time, which the reply echoes back as "originate".
        let mut q = [0u8; 48];
        q[0] = 0x23;
        let stamp = crate::time::uptime_ms().to_be_bytes();
        q[40..48].copy_from_slice(&stamp);
        for _ in 0..3 {
            let sent = crate::time::uptime_ms();
            send_udp(ip, port, 123, &q)?;
            while crate::time::uptime_ms() < sent + 1500 {
                if let Some((from, sport, d)) = udp_try_recv(port) {
                    if from != ip || sport != 123 || d.len() < 48 || d[24..32] != stamp {
                        continue;
                    }
                    return parse(&d, crate::time::uptime_ms() - sent);
                }
                task::sleep_ms(10);
            }
        }
        Err("no answer")
    })();
    udp_close(port);
    result
}

/// The reply: its transmit time plus half the round trip (ms).
fn parse(d: &[u8], rtt_ms: u64) -> Result<u64, &'static str> {
    let mode = d[0] & 7;
    let li = d[0] >> 6;
    let stratum = d[1];
    if mode != 4 && mode != 5 {
        return Err("not a server reply");
    }
    if li == 3 || stratum == 0 || stratum > 15 {
        return Err("server not synchronised");
    }
    let secs = u32::from_be_bytes([d[40], d[41], d[42], d[43]]) as u64;
    let frac = u32::from_be_bytes([d[44], d[45], d[46], d[47]]) as u64;
    if secs < NTP_1970 {
        // Era 1 (after 2036) wraps; this clock does not reach it before then.
        return Err("bad time");
    }
    let ms = (frac * 1000) >> 32;
    let unix_ms = (secs - NTP_1970) * 1000 + ms + rtt_ms / 2;
    // Rounded to the second the clock keeps.
    Ok((unix_ms + 500) / 1000)
}

/// Checks the reply parser on a made-up packet (for `tz test`).
pub fn self_test() -> Result<(), String> {
    let mut d = [0u8; 48];
    d[0] = 0x24; // version 4, server
    d[1] = 2;
    // 2026-07-01 00:00:00 UTC + 0.75 s.
    let secs = 1_782_864_000u64 + NTP_1970;
    d[40..44].copy_from_slice(&(secs as u32).to_be_bytes());
    d[44..48].copy_from_slice(&(3u32 << 30).to_be_bytes());
    let t = parse(&d, 0).map_err(String::from)?;
    if t != 1_782_864_001 {
        return Err(alloc::format!("sntp: {t} instead of 1782864001"));
    }
    d[1] = 0;
    if parse(&d, 0).is_ok() {
        return Err(String::from("sntp: stratum 0 accepted"));
    }
    Ok(())
}
