//! Extended attributes: values kept with a file or a folder by name
//! (setxattr and its family), on the volumes that have them (JustFS).
//! Wine keeps in them what a Windows file has and a Unix one has not: where
//! a junction or a symbolic link goes, the hidden and system marks.
//!
//! Only names in "user." are kept, for files and folders, as Linux does
//! without security modules and access lists: any other name, and any other
//! place, answers EOPNOTSUPP, as a file system without them.

use super::{err, errno, fd, user_bytes, user_bytes_mut, JustError};
use crate::fs::{self, Path};
use crate::user;
use alloc::string::String;
use alloc::vec::Vec;
use justfs::Kind;

/// setxattr's flags: only a new attribute, only one that is there.
const CREATE: u64 = 1;
const REPLACE: u64 = 2;
/// The longest name and the biggest value Linux takes.
const NAME_MAX: u64 = 255;
const SIZE_MAX: u64 = 65536;

/// The twelve calls, from setxattr (`n` 0) to fremovexattr (11): to set, to
/// get, to list and to remove, each by a path, by a path without following a
/// link at its end, and by a descriptor.
pub fn call(n: u64, a: &[u64; 6]) -> i64 {
    let follow = n % 3 != 1;
    let place = if n % 3 == 2 { fd::place_of(a[0] as i32) } else { fd::place_at(a[0]) };
    let path = match place {
        Ok(Some(p)) => p,
        Ok(None) => return -err::EOPNOTSUPP,
        Err(e) => return e,
    };
    if n / 3 == 2 {
        return list(&path, follow, a[1], a[2]);
    }
    let name = match name(a[1]) {
        Ok(s) => s,
        Err(e) => return e,
    };
    match n / 3 {
        0 => set(&path, follow, name, a[2], a[3], a[4]),
        1 => get(&path, follow, &name, a[2], a[3]),
        _ => remove(&path, follow, &name),
    }
}

fn name(ptr: u64) -> Result<String, i64> {
    let name = match user::user_cstr(ptr, NAME_MAX + 1) {
        Ok(s) if s.is_empty() => return Err(-err::ERANGE),
        Ok(s) => s,
        Err(JustError::BadAddress) => return Err(-err::EFAULT),
        Err(_) => return Err(-err::ERANGE),
    };
    match name.strip_prefix("user.") {
        Some("") => Err(-err::EINVAL),
        Some(_) => Ok(name),
        None => Err(-err::EOPNOTSUPP),
    }
}

/// `data` for a program that gave room for `size` bytes, or asks how many
/// they are with 0.
fn give(ptr: u64, size: u64, data: &[u8]) -> i64 {
    if size != 0 {
        if size < data.len() as u64 {
            return -err::ERANGE;
        }
        match user_bytes_mut(ptr, data.len() as u64) {
            Ok(b) => b.copy_from_slice(data),
            Err(e) => return e,
        }
    }
    data.len() as i64
}

fn get(path: &Path, follow: bool, name: &str, ptr: u64, size: u64) -> i64 {
    match fs::xattrs(path, follow) {
        Ok(Some(list)) => match list.iter().find(|(n, _)| n == name) {
            Some((_, value)) => give(ptr, size, value),
            None => -err::ENODATA,
        },
        Ok(None) => -err::EOPNOTSUPP,
        Err(e) => -errno(user::fs_error(e)),
    }
}

fn list(path: &Path, follow: bool, ptr: u64, size: u64) -> i64 {
    match fs::xattrs(path, follow) {
        Ok(Some(list)) => {
            let mut names = Vec::new();
            for (n, _) in &list {
                names.extend_from_slice(n.as_bytes());
                names.push(0);
            }
            give(ptr, size, &names)
        }
        Ok(None) => 0,
        Err(e) => -errno(user::fs_error(e)),
    }
}

fn set(path: &Path, follow: bool, name: String, ptr: u64, size: u64, flags: u64) -> i64 {
    if flags & !(CREATE | REPLACE) != 0 {
        return -err::EINVAL;
    }
    if size > SIZE_MAX {
        return -err::E2BIG;
    }
    let value = match user_bytes(ptr, size) {
        Ok(b) => b.to_vec(),
        Err(e) => return e,
    };
    change(path, follow, |list| match list.iter_mut().find(|(n, _)| *n == name) {
        Some(_) if flags & CREATE != 0 => -err::EEXIST,
        None if flags & REPLACE != 0 => -err::ENODATA,
        Some(old) => {
            old.1 = value;
            0
        }
        None => {
            list.push((name, value));
            0
        }
    })
}

fn remove(path: &Path, follow: bool, name: &str) -> i64 {
    change(path, follow, |list| match list.iter().position(|(n, _)| n == name) {
        Some(i) => {
            list.remove(i);
            0
        }
        None => -err::ENODATA,
    })
}

fn change(path: &Path, follow: bool, edit: impl FnOnce(&mut justfs::Xattrs) -> i64) -> i64 {
    // A link itself has none of a user's.
    if !follow && fs::lstat(path).is_ok_and(|s| s.kind == Kind::Link) {
        return -err::EPERM;
    }
    match fs::edit_xattrs(path, edit) {
        Ok(Some(r)) => r,
        Ok(None) => -err::EOPNOTSUPP,
        Err(e) => -errno(user::fs_error(e)),
    }
}
