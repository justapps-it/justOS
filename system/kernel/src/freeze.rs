//! App Freeze: a program in the background that takes the processor or
//! memory is paused instead of ended, and goes on where it was when it is
//! thawed.
//!
//! A frozen process keeps all it has (memory, files, windows); its threads
//! simply do not run any more code of theirs. They are held where they
//! would go back to the program: on the timer interrupt that finds them in
//! user mode ([`crate::user::check_kill`]) and at the end of each system
//! call, native or Linux. A thread asleep in the kernel (waiting for input,
//! say) takes nothing, and is held when it wakes. Ending a frozen process
//! works as for any other: the wait below also looks at the kill request.
//!
//! Freezing takes the process and the ones it started (a Wine program and
//! its wineserver, a shell and its jobs), as ending it does.
//!
//! The UI (the control centre's "Attività" page) only reads [`apps`] and
//! calls [`freeze`] and [`thaw`].

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicUsize, Ordering};

use crate::sync::IrqLock;
use crate::task::{self, WaitQueue};

/// The frozen processes.
static FROZEN: IrqLock<BTreeSet<u32>> = IrqLock::new(BTreeSet::new());
/// How many there are: the fast path of every return to user mode, which
/// must not take a lock when nothing is frozen.
static COUNT: AtomicUsize = AtomicUsize::new(0);
/// The held threads wait here to be thawed.
static THAWED: WaitQueue = WaitQueue::new();

/// What the processes' threads had used at the last [`apps`] (thread,
/// processor time in ms), and when.
static LAST: IrqLock<(BTreeMap<task::Tid, u64>, u64)> = IrqLock::new((BTreeMap::new(), 0));

/// A running program, as the control centre lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct AppUse {
    pub pid: u32,
    pub name: String,
    /// Share of all the processors since the last look, in thousandths.
    pub cpu: u32,
    /// Its own memory, in bytes.
    pub memory: u64,
    pub frozen: bool,
}

pub fn is_frozen(pid: u32) -> bool {
    COUNT.load(Ordering::Relaxed) != 0 && FROZEN.lock().contains(&pid)
}

/// How many processes are frozen now.
pub fn count() -> usize {
    COUNT.load(Ordering::Relaxed)
}

fn store(set: &BTreeSet<u32>) {
    COUNT.store(set.len(), Ordering::Relaxed);
}

/// Freezes process `pid` and the ones it started. The kernel's own
/// threads (pid 0) cannot be frozen.
pub fn freeze(pid: u32) -> Result<usize, &'static str> {
    if pid == 0 {
        return Err("il sistema non si mette in pausa");
    }
    let tree = crate::user::tree(pid);
    if tree.is_empty() {
        return Err("il programma non c'è più");
    }
    let mut set = FROZEN.lock();
    set.extend(tree.iter().copied());
    store(&set);
    Ok(tree.len())
}

/// Thaws process `pid` and the ones it started: their threads go on.
pub fn thaw(pid: u32) {
    let tree = crate::user::tree(pid);
    let mut set = FROZEN.lock();
    set.remove(&pid);
    for id in tree {
        set.remove(&id);
    }
    store(&set);
    drop(set);
    THAWED.notify_all();
}

/// A process is gone (or being ended): it is no longer frozen.
pub fn forget(pid: u32) {
    let mut set = FROZEN.lock();
    if set.remove(&pid) {
        store(&set);
        drop(set);
        THAWED.notify_all();
    }
}

/// Called with interrupts allowed where a thread goes back to its
/// program: if its process is frozen, it waits here until it is thawed or
/// ended.
pub fn hold() {
    if COUNT.load(Ordering::Relaxed) == 0 {
        return;
    }
    let pid = task::current_pid();
    if pid == 0 || !is_frozen(pid) {
        return;
    }
    THAWED.wait_for(|| (!is_frozen(pid) || crate::user::kill_requested()).then_some(()));
}

/// The running programs, the busiest first: their share of the processors
/// since the last call (0 on the first), their memory, and whether they
/// are frozen. Processes that ended are forgotten here.
pub fn apps() -> Vec<AppUse> {
    let now = crate::time::uptime_ms();
    let ncpu = crate::arch::smp::count().max(1) as u64;
    let threads = task::list();
    let mut last = LAST.lock();
    let first = last.1 == 0;
    let span = now.saturating_sub(last.1).max(1) * ncpu;
    let mut used: BTreeMap<u32, u64> = BTreeMap::new();
    let mut seen = BTreeMap::new();
    for t in threads.iter().filter(|t| t.pid != 0) {
        let before = last.0.get(&t.tid).copied().unwrap_or(t.cpu_ms);
        *used.entry(t.pid).or_default() += t.cpu_ms.saturating_sub(before);
        seen.insert(t.tid, t.cpu_ms);
    }
    *last = (seen, now);
    drop(last);
    let procs = crate::user::processes_with_memory();
    // Frozen processes that ended are forgotten.
    {
        let mut set = FROZEN.lock();
        let before = set.len();
        set.retain(|pid| procs.iter().any(|p| p.pid == *pid));
        if set.len() != before {
            store(&set);
        }
    }
    let mut out: Vec<AppUse> = procs
        .into_iter()
        .map(|p| AppUse {
            pid: p.pid,
            cpu: if first { 0 } else { (used.get(&p.pid).copied().unwrap_or(0) * 1000 / span).min(1000) as u32 },
            memory: p.memory,
            frozen: is_frozen(p.pid),
            name: p.label,
        })
        .collect();
    out.sort_by(|a, b| b.cpu.cmp(&a.cpu).then(b.memory.cmp(&a.memory)).then(a.pid.cmp(&b.pid)));
    out
}

/// "12 %" or "0,4 %" for a share in thousandths.
pub fn share_text(cpu: u32) -> String {
    if cpu >= 100 {
        alloc::format!("{} %", cpu / 10)
    } else {
        alloc::format!("{},{} %", cpu / 10, cpu % 10)
    }
}

/// "312 MB" or "4,5 MB".
pub fn memory_text(bytes: u64) -> String {
    if bytes < 1024 * 1024 {
        return alloc::format!("{} KB", (bytes + 1023) / 1024);
    }
    let tenths = bytes * 10 / (1024 * 1024);
    if tenths >= 100 {
        alloc::format!("{} MB", tenths / 10)
    } else {
        alloc::format!("{},{} MB", tenths / 10, tenths % 10)
    }
}
