//! /dev/ntsync: Windows's semaphores, mutexes and events, for Wine. Its
//! programs change them and wait for them (for any of several, or for all
//! together) with one call each; without it every such call goes to
//! wineserver, another process, and back. The calls and their answers are
//! Linux's (since 6.14, include/uapi/linux/ntsync.h), so any Wine finds
//! what it knows.
//!
//! Each open of the device is a world of its own, whose objects only go with
//! each other. One lock guards all of a world: whoever changes an object
//! hands it to who waits for it right there, and a wait for all of several
//! takes them in one go or none.

use alloc::sync::Arc;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use super::fd::{self, Desc, Kind};
use super::{err, user_bytes, user_bytes_mut};
use crate::sync::IrqLock;
use crate::task::{self, Tid};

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

/// The most objects of one wait, beside its alert.
const MAX_WAIT: usize = 64;
/// ntsync_wait_args.flags: the time is the wall clock's.
const WAIT_REALTIME: u32 = 1;
/// The size of ntsync_wait_args, and where `index` is in it.
const WAIT_ARGS: u64 = 40;
const WAIT_INDEX: u64 = 20;

pub const NODE: &str = "/dev/ntsync";
/// Its device numbers (a misc device, major 10).
pub const RDEV: u64 = 0xa00 + 59;

/// An open of the device.
pub struct World(IrqLock<Table>);

pub fn open() -> Arc<World> {
    Arc::new(World(IrqLock::new(Table::default())))
}

/// One of its objects, a descriptor of its own.
pub struct Object {
    world: Arc<World>,
    id: usize,
}

/// The objects of a world by number, and the numbers free again.
#[derive(Default)]
struct Table {
    items: Vec<Item>,
    free: Vec<usize>,
}

struct Item {
    what: What,
    /// Who waits for it alone or as one of several, with its number among
    /// those, in the order they came.
    any: Vec<(Arc<Wait>, u32)>,
    /// Who waits for it together with others.
    all: Vec<Arc<Wait>>,
}

#[derive(Clone, Copy)]
enum What {
    Sem { count: u32, max: u32 },
    /// Owned by thread `owner` (as the program numbers them; 0: free),
    /// `count` times. `abandoned`: the last owner ended without giving it
    /// back, which the next one is told.
    Mutex { owner: u32, count: u32, abandoned: bool },
    /// A manual one stays set for everybody until it is reset; another is
    /// for the first who comes.
    Event { manual: bool, set: bool },
}

impl What {
    /// Can thread `owner` have it now?
    fn open(&self, owner: u32) -> bool {
        match *self {
            What::Sem { count, .. } => count > 0,
            What::Mutex { owner: o, count, .. } => (o == 0 || o == owner) && count < u32::MAX,
            What::Event { set, .. } => set,
        }
    }

    /// Gives it to thread `owner`. True for a mutex left by one that ended.
    fn take(&mut self, by: u32) -> bool {
        match self {
            What::Sem { count, .. } => *count -= 1,
            What::Mutex { owner, count, abandoned } => {
                *owner = by;
                *count += 1;
                return core::mem::take(abandoned);
            }
            What::Event { manual, set } => *set = *manual,
        }
        false
    }
}

/// A thread waiting.
struct Wait {
    tid: Tid,
    owner: u32,
    /// The objects of a wait for all.
    objs: Vec<usize>,
    /// Which one it got; [`NOTHING`] so far.
    got: AtomicU32,
    abandoned: AtomicBool,
}

const NOTHING: u32 = u32::MAX;

impl Wait {
    fn got(&self) -> Option<u32> {
        Some(self.got.load(Ordering::Acquire)).filter(|&i| i != NOTHING)
    }

    fn give(&self, index: u32, abandoned: bool) {
        self.abandoned.store(abandoned, Ordering::Relaxed);
        self.got.store(index, Ordering::Release);
        task::wake(self.tid);
    }
}

impl Table {
    fn add(&mut self, what: What) -> usize {
        let item = Item { what, any: Vec::new(), all: Vec::new() };
        match self.free.pop() {
            Some(id) => {
                self.items[id] = item;
                id
            }
            None => {
                self.items.push(item);
                self.items.len() - 1
            }
        }
    }

    /// Takes all of `objs` for thread `owner`, if it can have every one:
    /// whether a mutex among them was abandoned.
    fn take_all(&mut self, objs: &[usize], owner: u32) -> Option<bool> {
        if !objs.iter().all(|&o| self.items[o].what.open(owner)) {
            return None;
        }
        Some(objs.iter().fold(false, |left, &o| self.items[o].what.take(owner) | left))
    }

    /// Object `id` may be had now: who waits for all of several gets it if
    /// the others are there too, then the rest in the order they came.
    fn hand_out(&mut self, id: usize) {
        let all = core::mem::take(&mut self.items[id].all);
        for w in all.iter().filter(|w| w.got().is_none()) {
            if let Some(abandoned) = self.take_all(&w.objs, w.owner) {
                w.give(0, abandoned);
            }
        }
        let item = &mut self.items[id];
        item.all = all;
        for (w, index) in &item.any {
            if w.got().is_none() && item.what.open(w.owner) {
                w.give(*index, item.what.take(w.owner));
            }
        }
    }
}

impl Drop for Object {
    fn drop(&mut self) {
        // Nobody waits for it: a wait holds its objects.
        self.world.0.lock().free.push(self.id);
    }
}

fn read<const N: usize>(ptr: u64) -> Result<[u32; N], i64> {
    let b = user_bytes(ptr, N as u64 * 4)?;
    Ok(core::array::from_fn(|i| u32::from_le_bytes(b[i * 4..i * 4 + 4].try_into().unwrap())))
}

fn write(ptr: u64, words: &[u32]) -> i64 {
    match user_bytes_mut(ptr, words.len() as u64 * 4) {
        Ok(b) => {
            for (to, w) in b.chunks_exact_mut(4).zip(words) {
                to.copy_from_slice(&w.to_le_bytes());
            }
            0
        }
        Err(e) => e,
    }
}

/// The calls on the device: new objects, and waits.
pub fn ioctl(world: &Arc<World>, req: u64, arg: u64) -> i64 {
    let req = req as u32;
    if req == WAIT_ANY || req == WAIT_ALL {
        return wait(world, arg, req == WAIT_ALL).unwrap_or_else(|e| e);
    }
    if !matches!(req, CREATE_SEM | CREATE_MUTEX | CREATE_EVENT) {
        return -err::ENOTTY;
    }
    let [a, b] = match read(arg) {
        Ok(v) => v,
        Err(e) => return e,
    };
    let what = match req {
        CREATE_SEM if a <= b => What::Sem { count: a, max: b },
        CREATE_MUTEX if (a == 0) == (b == 0) => What::Mutex { owner: a, count: b, abandoned: false },
        CREATE_EVENT => What::Event { manual: a != 0, set: b != 0 },
        _ => return -err::EINVAL,
    };
    let id = world.0.lock().add(what);
    let object = Arc::new(Object { world: world.clone(), id });
    fd::install(Desc::new(Kind::NtObject(object), fd::O_RDWR), true)
}

/// The calls on an object.
pub fn object_ioctl(o: &Object, req: u64, arg: u64) -> i64 {
    let req = req as u32;
    // What the program gives, read before the lock.
    let [given] = match req {
        SEM_RELEASE | MUTEX_UNLOCK | MUTEX_KILL => match read(arg) {
            Ok(v) => v,
            Err(e) => return e,
        },
        EVENT_SET | EVENT_RESET | EVENT_PULSE | SEM_READ | MUTEX_READ | EVENT_READ => [0],
        _ => return -err::ENOTTY,
    };
    let answer = {
        let mut t = o.world.0.lock();
        let what = &mut t.items[o.id].what;
        let was = *what;
        let mut changed = false;
        let answer = match (req, what) {
            (SEM_RELEASE, What::Sem { count, max }) => match count.checked_add(given).filter(|n| n <= max) {
                Some(n) => {
                    changed = true;
                    Ok(core::mem::replace(count, n))
                }
                None => Err(-err::EOVERFLOW),
            },
            (MUTEX_UNLOCK | MUTEX_KILL, What::Mutex { .. }) if given == 0 => Err(-err::EINVAL),
            (MUTEX_UNLOCK | MUTEX_KILL, What::Mutex { owner, .. }) if *owner != given => Err(-err::EPERM),
            (MUTEX_UNLOCK, What::Mutex { owner, count, .. }) => {
                *count -= 1;
                if *count == 0 {
                    *owner = 0;
                }
                changed = true;
                Ok(*count + 1)
            }
            (MUTEX_KILL, What::Mutex { owner, count, abandoned }) => {
                (*owner, *count, *abandoned) = (0, 0, true);
                changed = true;
                Ok(0)
            }
            (EVENT_SET | EVENT_PULSE, What::Event { set, .. }) => {
                changed = true;
                Ok(core::mem::replace(set, true) as u32)
            }
            (EVENT_RESET, What::Event { set, .. }) => Ok(core::mem::take(set) as u32),
            (SEM_READ, What::Sem { .. }) | (MUTEX_READ, What::Mutex { .. }) | (EVENT_READ, What::Event { .. }) => Ok(0),
            // Not a call for this kind.
            _ => Err(-err::EINVAL),
        };
        if changed {
            t.hand_out(o.id);
            if req == EVENT_PULSE {
                if let What::Event { set, .. } = &mut t.items[o.id].what {
                    *set = false;
                }
            }
        }
        answer.map(|n| (n, was))
    };
    match (req, answer) {
        (_, Err(e)) => e,
        (SEM_READ, Ok((_, What::Sem { count, max }))) => write(arg, &[count, max]),
        (MUTEX_READ, Ok((_, What::Mutex { owner, count, abandoned }))) => match write(arg, &[owner, count]) {
            0 if abandoned => -err::EOWNERDEAD,
            r => r,
        },
        (EVENT_READ, Ok((_, What::Event { manual, set }))) => write(arg, &[manual as u32, set as u32]),
        (MUTEX_KILL, _) => 0,
        // How often it was owned goes beside the owner given.
        (MUTEX_UNLOCK, Ok((n, _))) => write(arg + 4, &[n]),
        (_, Ok((n, _))) => write(arg, &[n]),
    }
}

/// WAIT_ANY and WAIT_ALL: 0 once the thread has what it waits for, which
/// one goes in the arguments' `index` (0 for all; the one after the last
/// for the alert, an object that ends the wait whatever it is for).
fn wait(world: &Arc<World>, arg: u64, all: bool) -> Result<i64, i64> {
    let args = user_bytes(arg, WAIT_ARGS)?;
    let word = |at: usize| u32::from_le_bytes(args[at..at + 4].try_into().unwrap());
    let long = |at: usize| u64::from_le_bytes(args[at..at + 8].try_into().unwrap());
    let (until, list) = (long(0), long(8));
    let (count, flags, owner, alert, pad) = (word(16) as usize, word(24), word(28), word(32), word(36));
    if pad != 0 || flags & !WAIT_REALTIME != 0 || count > MAX_WAIT {
        return Err(-err::EINVAL);
    }
    // Held until the wait is over, so that their numbers stay theirs.
    let mut held: Vec<Arc<Object>> = Vec::with_capacity(count + 1);
    let mut ids = [0; MAX_WAIT + 1];
    let fds = if count > 0 { user_bytes(list, count as u64 * 4)? } else { &[] };
    let fds = fds.chunks_exact(4).map(|b| i32::from_le_bytes(b.try_into().unwrap()));
    for n in fds.chain((alert != 0).then_some(alert as i32)) {
        match fd::get(n).as_deref() {
            Some(Desc { kind: Kind::NtObject(o), .. }) if Arc::ptr_eq(&o.world, world) => {
                ids[held.len()] = o.id;
                held.push(o.clone());
            }
            _ => return Err(-err::EINVAL),
        }
    }
    let ids = &ids[..held.len()];
    if all && ids.iter().enumerate().any(|(i, id)| ids[..i].contains(id)) {
        return Err(-err::EINVAL);
    }
    let (objs, alert) = ids.split_at(count);
    let done = |index: u32, abandoned: bool| match write(arg + WAIT_INDEX, &[index]) {
        0 if abandoned => Err(-err::EOWNERDEAD),
        0 => Ok(0),
        e => Err(e),
    };

    // The clocks count in ns; threads wake on the millisecond after.
    let deadline = (until != u64::MAX).then(|| {
        let start = if flags & WAIT_REALTIME != 0 { crate::time::boot_unix().saturating_mul(1_000_000_000) } else { 0 };
        until.saturating_sub(start).div_ceil(1_000_000)
    });
    let me;
    {
        let mut t = world.0.lock();
        // There already, as mostly: the alert comes after all others.
        let one = if all { None } else { objs.iter().position(|&o| t.items[o].what.open(owner)) };
        let now = match one {
            Some(i) => Some((i, t.items[objs[i]].what.take(owner))),
            None if all => t.take_all(objs, owner).map(|abandoned| (0, abandoned)),
            None => None,
        };
        let now = now.or_else(|| {
            let what = &mut t.items[*alert.first()?].what;
            what.open(owner).then(|| (count, what.take(owner)))
        });
        if let Some((index, abandoned)) = now {
            drop(t);
            return done(index as u32, abandoned);
        }
        if deadline.is_some_and(|d| crate::time::uptime_ms() >= d) {
            return Err(-err::ETIMEDOUT);
        }
        me = Arc::new(Wait {
            tid: task::current_tid(),
            owner,
            objs: if all { objs.to_vec() } else { Vec::new() },
            got: AtomicU32::new(NOTHING),
            abandoned: AtomicBool::new(false),
        });
        for (i, &o) in ids.iter().enumerate() {
            if all && i < count {
                t.items[o].all.push(me.clone());
            } else {
                t.items[o].any.push((me.clone(), i as u32));
            }
        }
    }
    let leave = || {
        let mut t = world.0.lock();
        for &o in ids {
            t.items[o].any.retain(|(w, _)| !Arc::ptr_eq(w, &me));
            t.items[o].all.retain(|w| !Arc::ptr_eq(w, &me));
        }
    };
    let ended = loop {
        // Whoever gives it something says so, then wakes it: cleared before
        // looking, a wake-up that comes before parking makes it return.
        task::clear_wake();
        if me.got().is_some() {
            break 0;
        }
        let now = crate::time::uptime_ms();
        if deadline.is_some_and(|d| now >= d) {
            break -err::ETIMEDOUT;
        }
        if let Some(e) = super::signal::interrupted_then(leave) {
            break e;
        }
        // Signals wake the thread too; the nap is only a safety net.
        let nap = now + 500;
        task::park(Some(deadline.map_or(nap, |d| d.min(nap))));
    };
    leave();
    // What it got at the last moment is its own, whatever ended the wait.
    match me.got() {
        Some(index) => done(index, me.abandoned.load(Ordering::Relaxed)),
        None => Err(ended),
    }
}
