//! Time zones: the rules in the POSIX form of the TZ variable
//! ("CET-1CEST,M3.5.0,M10.5.0/3"), the same text glibc reads, so that
//! the kernel and Linux programs (which get it as TZ) agree on the time.
//!
//! The zones offered are in [`ZONES`]; their rules are those in force
//! (the tzdata footer of each zone), not the history of past years.

use alloc::string::String;

/// The zones offered in Settings: IANA name, what the user reads, POSIX rule.
pub const ZONES: &[(&str, &str, &str)] = &[
    ("Europe/Rome", "Roma", "CET-1CEST,M3.5.0,M10.5.0/3"),
    ("Europe/London", "Londra", "GMT0BST,M3.5.0/1,M10.5.0"),
    ("Europe/Lisbon", "Lisbona", "WET0WEST,M3.5.0/1,M10.5.0"),
    ("Europe/Paris", "Parigi", "CET-1CEST,M3.5.0,M10.5.0/3"),
    ("Europe/Berlin", "Berlino", "CET-1CEST,M3.5.0,M10.5.0/3"),
    ("Europe/Madrid", "Madrid", "CET-1CEST,M3.5.0,M10.5.0/3"),
    ("Europe/Zurich", "Zurigo", "CET-1CEST,M3.5.0,M10.5.0/3"),
    ("Europe/Athens", "Atene", "EET-2EEST,M3.5.0/3,M10.5.0/4"),
    ("Europe/Bucharest", "Bucarest", "EET-2EEST,M3.5.0/3,M10.5.0/4"),
    ("Europe/Istanbul", "Istanbul", "<+03>-3"),
    ("Europe/Moscow", "Mosca", "MSK-3"),
    ("Africa/Cairo", "Il Cairo", "EET-2EEST,M4.5.5/0,M10.5.4/24"),
    ("Asia/Dubai", "Dubai", "<+04>-4"),
    ("Asia/Kolkata", "India", "IST-5:30"),
    ("Asia/Shanghai", "Pechino", "CST-8"),
    ("Asia/Tokyo", "Tokyo", "JST-9"),
    ("Australia/Sydney", "Sydney", "AEST-10AEDT,M10.1.0,M4.1.0/3"),
    ("America/Sao_Paulo", "San Paolo", "<-03>3"),
    ("America/New_York", "New York", "EST5EDT,M3.2.0,M11.1.0"),
    ("America/Chicago", "Chicago", "CST6CDT,M3.2.0,M11.1.0"),
    ("America/Denver", "Denver", "MST7MDT,M3.2.0,M11.1.0"),
    ("America/Los_Angeles", "Los Angeles", "PST8PDT,M3.2.0,M11.1.0"),
    ("UTC", "UTC", "UTC0"),
];

/// The zone justOS starts with, before the settings say another.
pub const DEFAULT: &str = "Europe/Rome";

/// The POSIX rule of an IANA name in [`ZONES`].
pub fn rule_of(name: &str) -> Option<&'static str> {
    ZONES.iter().find(|z| z.0 == name).map(|z| z.2)
}

/// A day where summer time starts or ends: day `wday` (0 Sunday) of week
/// `week` (1 to 4, 5 the last) of `month`, at `secs` local time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Change {
    month: u32,
    week: u32,
    wday: u32,
    secs: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Zone {
    /// Seconds east of UTC in standard time and in summer time.
    pub std: i64,
    pub dst: Option<(i64, Change, Change)>,
    /// The abbreviations ("CET", "CEST").
    pub std_name: String,
    pub dst_name: String,
}

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.s.get(self.i).copied()
    }

    fn name(&mut self) -> Option<String> {
        let start = self.i;
        if self.peek() == Some(b'<') {
            self.i += 1;
            while self.peek()? != b'>' {
                self.i += 1;
            }
            self.i += 1;
            let n = core::str::from_utf8(&self.s[start + 1..self.i - 1]).ok()?;
            return (n.len() >= 3).then(|| String::from(n));
        }
        while self.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
            self.i += 1;
        }
        let n = core::str::from_utf8(&self.s[start..self.i]).ok()?;
        (n.len() >= 3).then(|| String::from(n))
    }

    fn number(&mut self) -> Option<i64> {
        let start = self.i;
        let mut n: i64 = 0;
        while let Some(c) = self.peek().filter(u8::is_ascii_digit) {
            n = n.checked_mul(10)?.checked_add((c - b'0') as i64)?;
            self.i += 1;
        }
        (self.i > start).then_some(n)
    }

    /// [+-]hh[:mm[:ss]], in seconds.
    fn time(&mut self) -> Option<i64> {
        let sign = match self.peek() {
            Some(b'-') => {
                self.i += 1;
                -1
            }
            Some(b'+') => {
                self.i += 1;
                1
            }
            _ => 1,
        };
        let mut t = self.number()? * 3600;
        for unit in [60, 1] {
            if self.peek() != Some(b':') {
                break;
            }
            self.i += 1;
            t += self.number()? * unit;
        }
        (t <= 167 * 3600).then_some(sign * t)
    }

    /// Mm.w.d[/time]: the only form of change the zones here use.
    fn change(&mut self) -> Option<Change> {
        if self.peek() != Some(b'M') {
            return None;
        }
        self.i += 1;
        let month = self.number()? as u32;
        self.eat(b'.')?;
        let week = self.number()? as u32;
        self.eat(b'.')?;
        let wday = self.number()? as u32;
        let secs = if self.peek() == Some(b'/') {
            self.i += 1;
            self.time()?
        } else {
            2 * 3600
        };
        ((1..=12).contains(&month) && (1..=5).contains(&week) && wday <= 6).then_some(Change { month, week, wday, secs })
    }

    fn eat(&mut self, c: u8) -> Option<()> {
        (self.peek() == Some(c)).then(|| self.i += 1)
    }
}

impl Zone {
    /// Reads a POSIX TZ rule; None for one it does not understand.
    pub fn parse(rule: &str) -> Option<Zone> {
        let mut p = Parser { s: rule.as_bytes(), i: 0 };
        let std_name = p.name()?;
        // POSIX counts hours west of UTC: "CET-1" is one hour east.
        let std = -p.time()?;
        if p.peek().is_none() {
            return Some(Zone { std, dst: None, std_name, dst_name: String::new() });
        }
        let dst_name = p.name()?;
        let dst_off = if matches!(p.peek(), Some(b',') | None) { std + 3600 } else { -p.time()? };
        // Without rules, the United States' (what glibc assumes).
        let (start, end) = if p.peek().is_none() {
            (Change { month: 3, week: 2, wday: 0, secs: 7200 }, Change { month: 11, week: 1, wday: 0, secs: 7200 })
        } else {
            p.eat(b',')?;
            let start = p.change()?;
            p.eat(b',')?;
            let end = p.change()?;
            (start, end)
        };
        p.peek().is_none().then(|| Zone { std, dst: Some((dst_off, start, end)), std_name, dst_name })
    }

    /// Seconds east of UTC at `utc` (Unix time), and whether that is summer time.
    pub fn offset_at(&self, utc: i64) -> (i64, bool) {
        let Some((dst, start, end)) = self.dst else { return (self.std, false) };
        let year = civil(days_floor(utc + self.std)).0;
        // The changes are given in the local time in force before each.
        let on = change_day(year, start) * 86_400 + start.secs - self.std;
        let off = change_day(year, end) * 86_400 + end.secs - dst;
        let summer = if on < off { utc >= on && utc < off } else { utc >= on || utc < off };
        if summer { (dst, true) } else { (self.std, false) }
    }

    /// The Unix time of a local time (seconds as if the local clock were
    /// UTC). In the hour skipped in spring it gives the moment an hour later;
    /// in the hour repeated in autumn, the first of the two.
    pub fn to_utc(&self, local: i64) -> i64 {
        let guess = local - self.std;
        let off = self.offset_at(guess).0;
        let utc = local - off;
        if self.offset_at(utc).0 == off { utc } else { local - self.offset_at(utc).0 }
    }
}

fn days_floor(t: i64) -> i64 {
    t.div_euclid(86_400)
}

/// Days since 1970-01-01 to (year, month, day) (Howard Hinnant's algorithm).
fn civil(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// (year, month, day) to days since 1970-01-01.
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The day (days since 1970) a change falls on in `year`.
fn change_day(year: i64, c: Change) -> i64 {
    let first = days_from_civil(year, c.month, 1);
    // 1970-01-01 was a Thursday.
    let first_wday = (first + 4).rem_euclid(7) as u32;
    let mut day = first + ((c.wday + 7 - first_wday) % 7) as i64 + 7 * (c.week as i64 - 1);
    let next_month = if c.month == 12 { days_from_civil(year + 1, 1, 1) } else { days_from_civil(year, c.month + 1, 1) };
    while day >= next_month {
        day -= 7;
    }
    day
}

/// Checks the rules against times known from tzdata; `tz test` in the shell
/// and `make test` run it. Returns what failed.
pub fn self_test() -> Result<(), String> {
    let rome = Zone::parse("CET-1CEST,M3.5.0,M10.5.0/3").ok_or("Rome does not parse")?;
    let ny = Zone::parse("EST5EDT,M3.2.0,M11.1.0").ok_or("New York does not parse")?;
    let sydney = Zone::parse("AEST-10AEDT,M10.1.0,M4.1.0/3").ok_or("Sydney does not parse")?;
    let india = Zone::parse("IST-5:30").ok_or("India does not parse")?;
    let cairo = Zone::parse("EET-2EEST,M4.5.5/0,M10.5.4/24").ok_or("Cairo does not parse")?;
    let checks: &[(&Zone, i64, i64, &str)] = &[
        // 2026-03-29 00:59:59 UTC: still winter in Rome; 01:00 summer.
        (&rome, 1_774_745_999, 3600, "Rome before spring"),
        (&rome, 1_774_746_000, 7200, "Rome after spring"),
        // 2026-10-25 00:59:59 UTC summer, 01:00 winter.
        (&rome, 1_792_889_999, 7200, "Rome before autumn"),
        (&rome, 1_792_890_000, 3600, "Rome after autumn"),
        // 2026-03-08 07:00 UTC: New York goes to EDT.
        (&ny, 1_772_953_199, -18_000, "New York before spring"),
        (&ny, 1_772_953_200, -14_400, "New York after spring"),
        // 2026-11-01 06:00 UTC: back to EST.
        (&ny, 1_793_512_799, -14_400, "New York before autumn"),
        (&ny, 1_793_512_800, -18_000, "New York after autumn"),
        // Sydney: summer in January, winter in July.
        (&sydney, 1_767_225_600, 39_600, "Sydney in January"),
        (&sydney, 1_782_864_000, 36_000, "Sydney in July"),
        (&india, 1_767_225_600, 19_800, "India"),
        // Cairo, 2026-07-01: summer time.
        (&cairo, 1_782_864_000, 10_800, "Cairo in July"),
    ];
    for (z, t, want, what) in checks {
        let got = z.offset_at(*t).0;
        if got != *want {
            return Err(alloc::format!("{what}: offset {got}, expected {want}"));
        }
    }
    // Local 2026-03-29 02:30 does not exist in Rome: an hour later, 01:30 UTC.
    let skipped = rome.to_utc(1_774_751_400);
    if skipped != 1_774_747_800 {
        return Err(alloc::format!("Rome skipped hour: {skipped}"));
    }
    // Local 2026-07-01 12:00 in Rome is 10:00 UTC.
    if rome.to_utc(1_782_907_200) != 1_782_900_000 {
        return Err(String::from("Rome local to UTC"));
    }
    for (name, _, rule) in ZONES {
        if Zone::parse(rule).is_none() {
            return Err(alloc::format!("{name}: rule does not parse"));
        }
    }
    Ok(())
}
