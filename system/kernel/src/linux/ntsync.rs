//! /dev/ntsync: Windows' synchronization objects (semaphores, mutexes and
//! events) kept by the kernel, as Linux's ntsync driver keeps them. Wine
//! (from 10.x with ntsync builds, and 11) uses it in place of asking
//! wineserver for every wait, which is what makes games and programs with
//! many threads slow under Wine.
//!
//! The interface is Linux's (include/uapi/linux/ntsync.h): an open of the
//! device is a set of objects; CREATE_SEM, CREATE_MUTEX and CREATE_EVENT
//! give a descriptor for a new object of the set, and WAIT_ANY and WAIT_ALL
//! wait on up to 64 of them (plus an "alert" event), taking what they wait
//! for as Windows' WaitForMultipleObjects does.
//!
//! Every object of a set and every waiter is kept under the set's one
//! lock: a change of an object and the waiters it satisfies are one step,
//! so a pulsed event wakes whoever waits at that moment and a WAIT_ALL takes
//! all of its objects at once or none. Waiters are served first come,
//! first served, those waiting for all of their objects before the others,
//! as on Linux.

use alloc::collections::BTreeMap;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, AtomicI32, Ordering};

use super::fd::{self, Desc, Kind, O_RDWR};
use super::{err, user_bytes};
use crate::sync::IrqLock;
use crate::task::{self, WaitQueue};

pub const NODE: &str = "/dev/ntsync";
/// A misc device (10:124), as on Linux, where its minor is chosen at boot.
pub const RDEV: u64 = 0xa00 + 124;

const MAX_WAIT_COUNT: usize = 64;
const WAIT_REALTIME: u32 = 1;

// The requests, as _IOW/_IOR/_IOWR('N', nr, size) make them.
const CREATE_SEM: u32 = 0x4008_4e80;
const SEM_RELEASE: u32 = 0xc004_4e81;
const WAIT_ANY: u32 = 0xc028_4e82;
const WAIT_ALL: u32 = 0xc028_4e83;
const CREATE_MUTEX: u32 = 0x4008_4e84;
const MUTEX_UNLOCK: u32 = 0xc008_4e85;
const MUTEX_KILL: u32 = 0x4004_4e86;
const CREATE_EVENT: u32 = 0x4008_4e87;
const EVENT_SET: u32 = 0x8004_4e88;
const EVENT_RESET: u32 = 0x8004_4e89;
const EVENT_PULSE: u32 = 0x8004_4e8a;
const SEM_READ: u32 = 0x8008_4e8b;
const MUTEX_READ: u32 = 0x8008_4e8c;
const EVENT_READ: u32 = 0x8008_4e8d;

/// An open of /dev/ntsync: a set of objects that can be waited on together.
pub struct Device {
    state: IrqLock<State>,
}

#[derive(Default)]
struct State {
    next: u64,
    objs: BTreeMap<u64, Obj>,
    /// Threads waiting on objects of the set, oldest first.
    waiters: Vec<Arc<Waiter>>,
}

#[derive(Clone, Copy)]
enum Obj {
    Sem { count: u32, max: u32 },
    /// Owned by `owner` (a Windows thread id) `count` times; `dead` once
    /// its owner ended without releasing it (MUTEX_KILL), until taken.
    Mutex { owner: u32, count: u32, dead: bool },
    Event { manual: bool, signaled: bool },
}

/// A descriptor of one object of a set.
pub struct Handle {
    dev: Arc<Device>,
    id: u64,
}

impl Drop for Handle {
    fn drop(&mut self) {
        self.dev.state.lock().objs.remove(&self.id);
    }
}

struct Waiter {
    /// The Windows thread that waits (mutexes it owns are signaled for it).
    owner: u32,
    all: bool,
    /// The objects waited on; after the first `count`, the alert event.
    ids: Vec<u64>,
    count: usize,
    /// Which object satisfied the wait (for WAIT_ALL, 0), or -1.
    signaled: AtomicI32,
    /// One of the mutexes taken had been abandoned.
    dead: AtomicBool,
    wq: WaitQueue,
}

impl Waiter {
    fn done(&self) -> bool {
        self.signaled.load(Ordering::Acquire) != -1
    }

    fn finish(&self, index: usize) {
        self.signaled.store(index as i32, Ordering::Release);
        self.wq.notify_all();
    }
}

pub fn is_node(text: &str) -> bool {
    text == NODE
}

pub fn open() -> Arc<Device> {
    Arc::new(Device { state: IrqLock::new(State::default()) })
}

// ----------------------------------------------------------------------------
// The objects' rules

impl Obj {
    /// Whether a wait by `owner` would be satisfied by the object.
    fn signaled(&self, owner: u32) -> bool {
        match *self {
            Obj::Sem { count, .. } => count != 0,
            Obj::Mutex { owner: o, count, .. } => (o == 0 || o == owner) && count < u32::MAX,
            Obj::Event { signaled, .. } => signaled,
        }
    }

    /// Takes the object for `w` (it is signaled for it).
    fn take(&mut self, w: &Waiter) {
        match self {
            Obj::Sem { count, .. } => *count -= 1,
            Obj::Mutex { owner, count, dead } => {
                if *dead {
                    w.dead.store(true, Ordering::Relaxed);
                }
                *dead = false;
                *count += 1;
                *owner = w.owner;
            }
            Obj::Event { manual, signaled } => {
                if !*manual {
                    *signaled = false;
                }
            }
        }
    }
}

impl State {
    /// Satisfies the waiters that object `id` now lets go on: those
    /// waiting for all of their objects, then those waiting for any.
    fn wake(&mut self, id: u64) {
        for k in 0..self.waiters.len() {
            let w = self.waiters[k].clone();
            if w.all && !w.done() && w.ids[..w.count].contains(&id) {
                self.try_all(&w);
            }
        }
        self.wake_any(id);
    }

    /// Gives object `id` to the oldest waiters for any of their objects
    /// for whom it is signaled, while it stays signaled.
    fn wake_any(&mut self, id: u64) {
        for k in 0..self.waiters.len() {
            let w = self.waiters[k].clone();
            if w.done() {
                continue;
            }
            // A WAIT_ALL waits on its alert event alone that way.
            let from = if w.all { w.count } else { 0 };
            let Some(i) = w.ids[from..].iter().position(|&x| x == id).map(|i| i + from) else { continue };
            let Some(obj) = self.objs.get_mut(&id) else { return };
            if !obj.signaled(w.owner) {
                // Another waiter may own the mutex; the rest are not
                // signaled for anyone.
                if matches!(obj, Obj::Mutex { count, .. } if *count < u32::MAX) {
                    continue;
                }
                return;
            }
            obj.take(&w);
            w.finish(i);
        }
    }

    /// Satisfies a WAIT_ALL if every one of its objects is signaled for it.
    fn try_all(&mut self, w: &Waiter) {
        let objs = &w.ids[..w.count];
        if !objs.iter().all(|id| self.objs.get(id).is_some_and(|o| o.signaled(w.owner))) {
            return;
        }
        for id in objs {
            if let Some(o) = self.objs.get_mut(id) {
                o.take(w);
            }
        }
        w.finish(0);
    }
}

// ----------------------------------------------------------------------------
// Requests

fn read_u32(ptr: u64) -> Result<u32, i64> {
    let b = user_bytes(ptr, 4)?;
    Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn write_u32(ptr: u64, v: u32) -> Result<(), i64> {
    user_bytes(ptr, 4)?.copy_from_slice(&v.to_le_bytes());
    Ok(())
}

/// The two numbers of an args structure.
fn read_pair(ptr: u64) -> Result<(u32, u32), i64> {
    Ok((read_u32(ptr)?, read_u32(ptr + 4)?))
}

fn write_pair(ptr: u64, a: u32, b: u32) -> Result<(), i64> {
    let buf = user_bytes(ptr, 8)?;
    buf[..4].copy_from_slice(&a.to_le_bytes());
    buf[4..].copy_from_slice(&b.to_le_bytes());
    Ok(())
}

fn result(r: Result<i64, i64>) -> i64 {
    r.unwrap_or_else(|e| e)
}

/// A request to the device itself.
pub fn ioctl(dev: &Arc<Device>, req: u64, arg: u64) -> i64 {
    result(match req as u32 {
        CREATE_SEM => read_pair(arg).and_then(|(count, max)| {
            if count > max {
                return Err(-err::EINVAL);
            }
            Ok(create(dev, Obj::Sem { count, max }))
        }),
        CREATE_MUTEX => read_pair(arg).and_then(|(owner, count)| {
            if (owner == 0) != (count == 0) {
                return Err(-err::EINVAL);
            }
            Ok(create(dev, Obj::Mutex { owner, count, dead: false }))
        }),
        CREATE_EVENT => read_pair(arg).map(|(manual, signaled)| create(dev, Obj::Event { manual: manual != 0, signaled: signaled != 0 })),
        WAIT_ANY => wait(dev, arg, false),
        WAIT_ALL => wait(dev, arg, true),
        _ => Err(-err::ENOTTY),
    })
}

fn create(dev: &Arc<Device>, obj: Obj) -> i64 {
    let id = {
        let mut st = dev.state.lock();
        st.next += 1;
        let id = st.next;
        st.objs.insert(id, obj);
        id
    };
    let h = Arc::new(Handle { dev: dev.clone(), id });
    fd::install(Desc::new(Kind::NtsyncObj(h), O_RDWR), true)
}

/// A request to one object.
pub fn obj_ioctl(h: &Handle, req: u64, arg: u64) -> i64 {
    result(match req as u32 {
        SEM_RELEASE => read_u32(arg).and_then(|n| {
            let prev = change(h, |o| match o {
                Obj::Sem { count, max } => {
                    let prev = *count;
                    match count.checked_add(n) {
                        Some(sum) if sum <= *max => *count = sum,
                        _ => return Err(-err::EOVERFLOW),
                    }
                    Ok(prev)
                }
                _ => Err(-err::EINVAL),
            })?;
            write_u32(arg, prev).map(|_| 0)
        }),
        MUTEX_UNLOCK => read_pair(arg).and_then(|(who, _)| {
            if who == 0 {
                return Err(-err::EINVAL);
            }
            let prev = change(h, |o| match o {
                Obj::Mutex { owner, count, .. } => {
                    if *owner != who {
                        return Err(-err::EPERM);
                    }
                    let prev = *count;
                    *count -= 1;
                    if *count == 0 {
                        *owner = 0;
                    }
                    Ok(prev)
                }
                _ => Err(-err::EINVAL),
            })?;
            write_u32(arg + 4, prev).map(|_| 0)
        }),
        MUTEX_KILL => read_u32(arg).and_then(|who| {
            if who == 0 {
                return Err(-err::EINVAL);
            }
            change(h, |o| match o {
                Obj::Mutex { owner, count, dead } => {
                    if *owner != who {
                        return Err(-err::EPERM);
                    }
                    (*owner, *count, *dead) = (0, 0, true);
                    Ok(0)
                }
                _ => Err(-err::EINVAL),
            })
        }),
        EVENT_SET | EVENT_PULSE => {
            let pulse = req as u32 == EVENT_PULSE;
            let mut st = h.dev.state.lock();
            let prev = match st.objs.get_mut(&h.id) {
                Some(Obj::Event { signaled, .. }) => core::mem::replace(signaled, true),
                _ => return -err::EINVAL,
            };
            st.wake(h.id);
            if pulse {
                if let Some(Obj::Event { signaled, .. }) = st.objs.get_mut(&h.id) {
                    *signaled = false;
                }
            }
            drop(st);
            write_u32(arg, prev as u32).map(|_| 0)
        }
        EVENT_RESET => {
            let prev = match h.dev.state.lock().objs.get_mut(&h.id) {
                Some(Obj::Event { signaled, .. }) => core::mem::replace(signaled, false),
                _ => return -err::EINVAL,
            };
            write_u32(arg, prev as u32).map(|_| 0)
        }
        SEM_READ | MUTEX_READ | EVENT_READ => {
            let obj = h.dev.state.lock().objs.get(&h.id).copied();
            match (req as u32, obj) {
                (SEM_READ, Some(Obj::Sem { count, max })) => write_pair(arg, count, max).map(|_| 0),
                (MUTEX_READ, Some(Obj::Mutex { owner, count, dead })) => {
                    write_pair(arg, owner, count).map(|_| if dead { -err::EOWNERDEAD } else { 0 })
                }
                (EVENT_READ, Some(Obj::Event { manual, signaled })) => write_pair(arg, manual as u32, signaled as u32).map(|_| 0),
                _ => Err(-err::EINVAL),
            }
        }
        _ => Err(-err::ENOTTY),
    })
}

/// Changes object `h` with `f` and, if that went well, wakes whom it lets go.
fn change<T>(h: &Handle, f: impl FnOnce(&mut Obj) -> Result<T, i64>) -> Result<T, i64> {
    let mut st = h.dev.state.lock();
    let obj = st.objs.get_mut(&h.id).ok_or(-err::EINVAL)?;
    let v = f(obj)?;
    st.wake(h.id);
    Ok(v)
}

/// WAIT_ANY and WAIT_ALL.
fn wait(dev: &Arc<Device>, arg: u64, all: bool) -> Result<i64, i64> {
    let a = user_bytes(arg, 40)?;
    let u64_at = |o: usize| u64::from_le_bytes(a[o..o + 8].try_into().unwrap());
    let u32_at = |o: usize| u32::from_le_bytes(a[o..o + 4].try_into().unwrap());
    let (timeout, objs, count, flags, owner, alert, pad) = (u64_at(0), u64_at(8), u32_at(16) as usize, u32_at(24), u32_at(28), u32_at(32), u32_at(36));
    if pad != 0 || flags & !WAIT_REALTIME != 0 || owner == 0 || count > MAX_WAIT_COUNT {
        return Err(-err::EINVAL);
    }

    // The objects, kept open while waited on.
    let mut fds = Vec::with_capacity(count + 1);
    for i in 0..count as u64 {
        fds.push(read_u32(objs + 4 * i)? as i32);
    }
    if alert != 0 {
        fds.push(alert as i32);
    }
    let mut descs = Vec::with_capacity(fds.len());
    let mut ids = Vec::with_capacity(fds.len());
    for fd in fds {
        let d = fd::get(fd).ok_or(-err::EINVAL)?;
        let id = match &d.kind {
            Kind::NtsyncObj(h) if Arc::ptr_eq(&h.dev, dev) => h.id,
            _ => return Err(-err::EINVAL),
        };
        // WAIT_ALL takes each object once.
        if all && ids.contains(&id) {
            return Err(-err::EINVAL);
        }
        ids.push(id);
        descs.push(d);
    }

    // When to give up, as uptime in milliseconds (the deadline is absolute).
    let until = (timeout != u64::MAX).then(|| {
        let base = if flags & WAIT_REALTIME != 0 { crate::time::boot_unix().saturating_mul(1_000_000_000) } else { 0 };
        timeout.saturating_sub(base).div_ceil(1_000_000)
    });

    let w = Arc::new(Waiter { owner, all, ids, count, signaled: AtomicI32::new(-1), dead: AtomicBool::new(false), wq: WaitQueue::new() });
    {
        let mut st = dev.state.lock();
        st.waiters.push(w.clone());
        // Satisfied already? Objects in order, the alert event last.
        if all {
            st.try_all(&w);
        } else {
            for i in 0..w.count {
                if w.done() {
                    break;
                }
                st.wake_any(w.ids[i]);
            }
        }
        if !w.done() && w.ids.len() > w.count {
            st.wake_any(w.ids[w.count]);
        }
    }

    let mut ret = -err::ETIMEDOUT;
    while !w.done() {
        if let Some(e) = super::signal::interrupted() {
            ret = e;
            break;
        }
        if until.is_some_and(|at| crate::time::uptime_ms() >= at) {
            break;
        }
        task::wait_any(&[&w.wq], until, || w.done().then_some(()));
    }

    dev.state.lock().waiters.retain(|x| !Arc::ptr_eq(x, &w));
    drop(descs);
    let index = w.signaled.load(Ordering::Acquire);
    if index == -1 {
        return Err(ret);
    }
    // Even after a signal, what was taken is reported.
    write_u32(arg + 20, index as u32)?;
    Ok(if w.dead.load(Ordering::Relaxed) { -err::EOWNERDEAD } else { 0 })
}
