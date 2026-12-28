//! Named pipes (mkfifo): a pipe that programs find by a path instead of
//! being given it by the one that started them. Double Commander and Picard
//! learn through one that they are already open.
//!
//! As the names of local sockets (unix.rs), they live in the kernel only:
//! not files of the volume, but `stat`, `access`, `chmod`, `rename` and
//! `unlink` know them. They go when the machine is switched off.

use super::fd::{self, Desc, Kind, Pipe, O_NONBLOCK, O_RDWR, O_WRONLY};
use super::err;
use crate::fs::Path;
use crate::sync::IrqLock;
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::sync::Arc;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

struct Fifo {
    pipe: Arc<Pipe>,
    mode: AtomicU32,
    ino: u64,
    time: u64,
}

static FIFOS: IrqLock<BTreeMap<String, Arc<Fifo>>> = IrqLock::new(BTreeMap::new());
static NEXT_INO: AtomicU64 = AtomicU64::new(0x4649_0000);

/// Volumes do not tell "a" from "A".
fn key(p: &Path) -> String {
    p.inner.to_ascii_lowercase()
}

fn find(p: &Path) -> Option<Arc<Fifo>> {
    FIFOS.lock().get(&key(p)).cloned()
}

pub fn exists(p: &Path) -> bool {
    FIFOS.lock().contains_key(&key(p))
}

/// mknod and mknodat: a named pipe or an empty file. Devices are made by
/// the kernel alone.
pub fn sys_mknodat(dirfd: i32, path_ptr: u64, mode: u32) -> i64 {
    const S_IFREG: u32 = 0o100000;
    const S_IFIFO: u32 = 0o010000;
    match mode & 0o170000 {
        0 | S_IFREG => {
            let r = fd::sys_openat(dirfd, path_ptr, fd::O_CREAT | fd::O_EXCL | O_WRONLY, mode & 0o7777);
            return if r < 0 { r } else { fd::sys_close(r as i32) };
        }
        S_IFIFO => {}
        _ => return -err::EPERM,
    }
    let p = match fd::new_name(dirfd, path_ptr) {
        Ok(p) => p,
        Err(e) => return e,
    };
    let new = Arc::new(Fifo {
        pipe: Pipe::new(),
        mode: AtomicU32::new(super::masked(mode) as u32 & 0o7777),
        ino: NEXT_INO.fetch_add(1, Relaxed),
        time: crate::time::unix_now(),
    });
    let mut all = FIFOS.lock();
    if all.contains_key(&key(&p)) {
        return -err::EEXIST;
    }
    all.insert(key(&p), new);
    0
}

pub fn stat(p: &Path) -> Option<fd::StatInfo> {
    let f = find(p)?;
    Some(fd::StatInfo { mode: 0o010000 | f.mode.load(Relaxed), size: 0, time: f.time, ino: f.ino, rdev: 0, nlink: 1 })
}

/// False if there is none at this path, as the ones below.
pub fn chmod(p: &Path, mode: u32) -> bool {
    find(p).inspect(|f| f.mode.store(mode & 0o7777, Relaxed)).is_some()
}

/// The name goes; who has it open goes on with it.
pub fn unlink(p: &Path) -> bool {
    FIFOS.lock().remove(&key(p)).is_some()
}

pub fn rename(from: &Path, to: &Path) -> bool {
    let mut all = FIFOS.lock();
    let Some(f) = all.remove(&key(from)) else { return false };
    all.insert(key(to), f);
    true
}

/// Opens the pipe at `p`: None if there is none. One end waits for the
/// other, unless O_NONBLOCK says not to: a reader then goes on alone, a
/// writer is refused (ENXIO). Opened for both, there is nothing to wait for.
pub fn open(p: &Path, flags: u32) -> Option<Result<Arc<Desc>, i64>> {
    let pipe = find(p)?.pipe.clone();
    let keep = flags & (O_NONBLOCK | fd::O_APPEND | 3);
    if flags & O_RDWR != 0 {
        let d = Desc::new(Kind::PipeBoth(pipe.clone()), keep);
        pipe.opened();
        return Some(Ok(d));
    }
    let writer = flags & O_WRONLY != 0;
    let (met, there) = pipe.meet(writer);
    if writer && !there && flags & O_NONBLOCK != 0 {
        return Some(Err(-err::ENXIO));
    }
    let d = Desc::new(if writer { Kind::PipeWrite(pipe.clone()) } else { Kind::PipeRead(pipe.clone()) }, keep);
    pipe.opened();
    if flags & O_NONBLOCK != 0 {
        return Some(Ok(d));
    }
    // The other end may come and go before this thread runs again: what
    // counts is that it was opened since.
    let r = fd::wait_until(&d, || {
        let (now, there) = pipe.meet(writer);
        there || now != met
    });
    Some(r.map(|()| d))
}
