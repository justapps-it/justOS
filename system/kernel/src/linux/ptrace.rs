//! ptrace, as far as Wine's server uses it: it reads and writes the memory
//! of the Windows programs it serves (ReadProcessMemory and
//! WriteProcessMemory, which Chromium's sandbox uses to set up its child
//! processes) by attaching to one of their threads, waiting for it to
//! stop, peeking and poking words, and detaching.
//!
//! A thread is not really stopped: attaching only queues the SIGSTOP stop
//! that `wait4` on its id then reports, and its memory is reached from the
//! kernel at any moment, as Linux's process_vm_readv and process_vm_writev
//! do. Debug registers (PEEKUSER, POKEUSER) read as zero and keep nothing.
//!
//! A process may be traced by the one it named with prctl(PR_SET_PTRACER)
//! (Wine's processes name the server), or by its parent, and only from the
//! same app: as Linux with Yama's ptrace_scope 1.

use super::{err, ns, user_bytes};
use crate::{task, user};
use alloc::collections::BTreeMap;
use crate::sync::IrqLock;

const PTRACE_PEEKTEXT: u64 = 1;
const PTRACE_PEEKDATA: u64 = 2;
const PTRACE_PEEKUSER: u64 = 3;
const PTRACE_POKETEXT: u64 = 4;
const PTRACE_POKEDATA: u64 = 5;
const PTRACE_POKEUSER: u64 = 6;
const PTRACE_CONT: u64 = 7;
const PTRACE_ATTACH: u64 = 16;
const PTRACE_DETACH: u64 = 17;

/// Who each process lets trace it (PR_SET_PTRACER): a process id, or -1
/// for anyone.
static PTRACERS: IrqLock<BTreeMap<u32, i64>> = IrqLock::new(BTreeMap::new());

/// The threads (global Linux ids) attached to, with their tracer and
/// whether their stop is still to be reported.
static ATTACHED: IrqLock<BTreeMap<u32, (u32, bool)>> = IrqLock::new(BTreeMap::new());

/// prctl(PR_SET_PTRACER, `who`): 0 forgets, -1 lets anyone.
pub fn set_ptracer(who: u64) -> i64 {
    let me = task::current_pid();
    let who = match who as i64 {
        0 => None,
        -1 => Some(-1),
        p => match ns::global(p as u32) {
            Some(g) => Some(g as i64),
            None => return -err::EINVAL,
        },
    };
    crate::debug!("linux", "{} (process {me}): may be traced by {who:?}", user::current_name());
    let mut t = PTRACERS.lock();
    t.retain(|&p, _| user::is_running(p));
    match who {
        Some(w) => t.insert(me, w),
        None => t.remove(&me),
    };
    0
}

/// The process a thread (as the caller calls it) belongs to, with its
/// global id.
fn target(id: u64) -> Option<(u32, u32)> {
    let g = ns::global(u32::try_from(id).ok()?)?;
    let pid = if g >= 100_000 { task::pid_of(g - 100_000)? } else { g };
    user::is_running(pid).then_some((g, pid))
}

fn may_trace(tracer: u32, pid: u32) -> bool {
    if tracer == pid {
        return false;
    }
    let named = PTRACERS.lock().get(&pid).is_some_and(|&t| t == -1 || t == tracer as i64);
    (named || user::parent_of(pid) == Some(tracer)) && user::app_of(tracer) == user::app_of(pid)
}

pub fn sys_ptrace(req: u64, id: u64, addr: u64, data: u64) -> i64 {
    let me = task::current_pid();
    let Some((g, pid)) = target(id) else { return -err::ESRCH };
    if req == PTRACE_ATTACH {
        if !may_trace(me, pid) {
            crate::debug!("linux", "ptrace: process {me} may not trace {pid} (it named {:?}, parent {:?})", PTRACERS.lock().get(&pid).copied(), user::parent_of(pid));
            return -err::EPERM;
        }
        let mut a = ATTACHED.lock();
        a.retain(|&t, _| target(t as u64).is_some());
        if let Some(t) = a.get(&g) {
            crate::debug!("linux", "ptrace: {g} (process {pid}) is already traced by {}", t.0);
            return -err::EPERM;
        }
        a.insert(g, (me, true));
        return 0;
    }
    if ATTACHED.lock().get(&g).map(|a| a.0) != Some(me) {
        crate::debug!("linux", "ptrace: request {req} on {g}, not attached by {me}");
        return -err::ESRCH;
    }
    match req {
        PTRACE_PEEKTEXT | PTRACE_PEEKDATA => {
            let mut w = [0u8; 8];
            if !super::mm::access_in(pid, addr, &mut w, false) {
                return -err::EIO;
            }
            match user_bytes(data, 8) {
                Ok(b) => {
                    b.copy_from_slice(&w);
                    0
                }
                Err(e) => e,
            }
        }
        PTRACE_POKETEXT | PTRACE_POKEDATA => {
            let mut w = data.to_le_bytes();
            if super::mm::access_in(pid, addr, &mut w, true) { 0 } else { -err::EIO }
        }
        PTRACE_PEEKUSER => match user_bytes(data, 8) {
            Ok(b) => {
                b.fill(0);
                0
            }
            Err(e) => e,
        },
        PTRACE_POKEUSER | PTRACE_CONT => 0,
        PTRACE_DETACH => {
            ATTACHED.lock().remove(&g);
            0
        }
        _ => {
            crate::debug!("linux", "{}: ptrace request {req} not handled", user::current_name());
            -err::EIO
        }
    }
}

/// wait4 for thread `id`: the stop of an attach by the caller, once.
pub fn take_stop(id: i64) -> Option<i64> {
    let g = ns::global(u32::try_from(id).ok()?)?;
    let me = task::current_pid();
    match ATTACHED.lock().get_mut(&g) {
        Some((t, stop)) if *t == me && *stop => {
            *stop = false;
            Some(id)
        }
        _ => None,
    }
}
