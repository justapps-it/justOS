//! What the profiles chosen install, and the queue that installs it.
//!
//! At the end of the setup [`plan`] lists the packages of the profiles
//! chosen that are not on the computer yet; [`Queue`] hands them out one
//! at a time to the store's installer (dpkg runs one installation at once)
//! while the desktop is already in use, and the dynamic bar's pill shows
//! [`Queue::progress`]. The queue is written to `sys:/system/setup-queue`
//! after every change ([`Queue::to_text`]): after a restart, or with no
//! network at the end of the setup, it goes on from where it was.

use crate::manifest::{Features, Package, Profile};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

/// How many times a package is tried before the queue gives up on it (a
/// download cut off, a server busy).
pub const MAX_TRIES: u8 = 3;

/// The ids chosen, with the required profile always among them, each once,
/// in the profiles' order; ids that no profile has are left out.
pub fn chosen(profiles: &[Profile], ids: &[&str]) -> Vec<String> {
    profiles.iter().filter(|p| p.required || ids.contains(&p.id.as_str())).map(|p| p.id.clone()).collect()
}

/// What the profiles chosen turn on.
pub fn features(profiles: &[Profile], chosen: &[String]) -> Features {
    profiles.iter().filter(|p| chosen.contains(&p.id)).fold(Features::NONE, |f, p| f.union(p.features))
}

/// The packages of the profiles chosen that `installed` says are not on
/// the computer: in the profiles' order, then the manifests', each once.
pub fn plan(profiles: &[Profile], chosen: &[String], installed: impl Fn(&Package) -> bool) -> Vec<Package> {
    let mut out: Vec<Package> = Vec::new();
    for p in profiles.iter().filter(|p| chosen.contains(&p.id)) {
        for pkg in &p.packages {
            if !out.contains(pkg) && !installed(pkg) {
                out.push(pkg.clone());
            }
        }
    }
    out
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum State {
    Waiting,
    /// Handed out by [`Queue::take_next`], not finished yet; `tries`: how many
    /// times it had failed before.
    Running { tries: u8 },
    Done,
    /// Tried `tries` times; the last error.
    Failed { tries: u8, why: String },
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Entry {
    pub package: Package,
    pub state: State,
}

/// How the queue is going, for the bar's pill.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Progress {
    pub done: usize,
    /// Given up on (tried [`MAX_TRIES`] times).
    pub failed: usize,
    pub total: usize,
    /// The one being installed: its place from 1, if any.
    pub current: Option<usize>,
}

impl Progress {
    pub fn over(&self) -> bool {
        self.done + self.failed == self.total
    }

    /// Thousandths, for the pill's ring.
    pub fn permille(&self) -> u32 {
        if self.total == 0 {
            return 1000;
        }
        ((self.done + self.failed) * 1000 / self.total) as u32
    }

    /// The pill's words.
    pub fn label(&self) -> String {
        match (self.over(), self.failed, self.current) {
            (true, 0, _) => String::from("Profili pronti"),
            (true, 1, _) => String::from("Un programma non si è installato"),
            (true, n, _) => format!("{n} programmi non si sono installati"),
            (false, _, Some(i)) => format!("Installo {i} di {}", self.total),
            (false, _, None) => format!("In attesa: {} di {}", self.done + self.failed, self.total),
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Queue {
    entries: Vec<Entry>,
}

impl Queue {
    pub fn new(plan: Vec<Package>) -> Queue {
        Queue { entries: plan.into_iter().map(|package| Entry { package, state: State::Waiting }).collect() }
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The next package to install, marked as running: the first waiting
    /// one, else the first failed one still to try again (so that a package
    /// that fails does not hold the others up). None while one is running:
    /// one at a time.
    pub fn take_next(&mut self) -> Option<Package> {
        if self.entries.iter().any(|e| matches!(e.state, State::Running { .. })) {
            return None;
        }
        let i = self.entries.iter().position(|e| e.state == State::Waiting).or_else(|| {
            self.entries.iter().position(|e| matches!(e.state, State::Failed { tries, .. } if tries < MAX_TRIES))
        })?;
        let e = &mut self.entries[i];
        let tries = if let State::Failed { tries, .. } = e.state { tries } else { 0 };
        e.state = State::Running { tries };
        Some(e.package.clone())
    }

    /// How `package` ended.
    pub fn finish(&mut self, package: &Package, result: Result<(), String>) {
        let Some(e) = self.entries.iter_mut().find(|e| &e.package == package) else {
            return;
        };
        let State::Running { tries } = e.state else {
            return;
        };
        e.state = match result {
            Ok(()) => State::Done,
            Err(why) => State::Failed { tries: tries + 1, why },
        };
    }

    /// Tries a failed package again from the start (the user's "Riprova").
    pub fn retry(&mut self, package: &Package) {
        for e in &mut self.entries {
            if &e.package == package && matches!(e.state, State::Failed { .. }) {
                e.state = State::Waiting;
            }
        }
    }

    pub fn progress(&self) -> Progress {
        let mut p = Progress { total: self.entries.len(), ..Progress::default() };
        for (i, e) in self.entries.iter().enumerate() {
            match e.state {
                State::Done => p.done += 1,
                State::Failed { tries, .. } if tries >= MAX_TRIES => p.failed += 1,
                State::Running { .. } => p.current = Some(i + 1),
                _ => {}
            }
        }
        p
    }

    /// For the file: a line each, `<package> waiting|done|failed <tries>
    /// <why>`. A package running is written as waiting: after a restart it
    /// starts again.
    pub fn to_text(&self) -> String {
        let mut s = String::new();
        for e in &self.entries {
            s.push_str(&e.package.to_text());
            match &e.state {
                State::Waiting => s.push_str(" waiting"),
                State::Running { tries: 0 } => s.push_str(" waiting"),
                State::Running { tries } => s.push_str(&format!(" failed {tries} interrotto")),
                State::Done => s.push_str(" done"),
                State::Failed { tries, why } => {
                    // One line: the error's own line breaks become spaces.
                    let why: String = why.chars().map(|c| if c == '\n' || c == '\r' { ' ' } else { c }).collect();
                    s.push_str(&format!(" failed {tries} {why}"));
                }
            }
            s.push('\n');
        }
        s
    }

    /// Back from [`to_text`](Self::to_text); lines that cannot be read are
    /// left out.
    pub fn parse(text: &str) -> Queue {
        let mut q = Queue::default();
        for line in text.lines() {
            let mut parts = line.splitn(2, ' ');
            let Some(package) = parts.next().and_then(Package::parse) else {
                continue;
            };
            let rest = parts.next().unwrap_or("").trim();
            let state = match rest.split_once(' ').map_or((rest, ""), |(a, b)| (a, b)) {
                ("waiting", _) => State::Waiting,
                ("done", _) => State::Done,
                ("failed", more) => {
                    let (n, why) = more.split_once(' ').unwrap_or((more, ""));
                    let Ok(tries) = n.parse::<u8>() else { continue };
                    State::Failed { tries: tries.min(MAX_TRIES), why: why.to_string() }
                }
                _ => continue,
            };
            if !q.entries.iter().any(|e| e.package == package) {
                q.entries.push(Entry { package, state });
            }
        }
        q
    }

    /// Adds what a profile chosen later (in the Settings) installs.
    pub fn extend(&mut self, plan: Vec<Package>) {
        for package in plan {
            if !self.entries.iter().any(|e| e.package == package) {
                self.entries.push(Entry { package, state: State::Waiting });
            }
        }
    }

    /// The packages given up on, with why (for the notification).
    pub fn failures(&self) -> Vec<(Package, String)> {
        self.entries
            .iter()
            .filter_map(|e| match &e.state {
                State::Failed { tries, why } if *tries >= MAX_TRIES => Some((e.package.clone(), why.to_string())),
                _ => None,
            })
            .collect()
    }
}
