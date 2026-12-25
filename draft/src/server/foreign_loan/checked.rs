//! Private native replay of the refusal plan. Raw address equality is only
//! a consistency check. Every reference derives from a live Rust owner,
//! never from dereferencing a caller-supplied address. No C export.
use super::{errno_location, errno_set, raw_openat, raw_read, raw_write};
use std::{ffi::CStr, ops::Range};

#[derive(Debug, PartialEq)]
pub enum Failure {
    Null,
    Extent,
    Address,
    SlotAlias,
    Terminator,
    Provider,
    Outcome,
}
type Checked<T> = Result<T, Failure>;

fn range(owner: &[u8], offset: usize, ptr: *const u8, count: u64) -> Checked<Range<usize>> {
    if ptr.is_null() {
        return Err(Failure::Null);
    }
    let count = usize::try_from(count).map_err(|_| Failure::Extent)?;
    let end = offset.checked_add(count).ok_or(Failure::Extent)?;
    let bytes = owner.get(offset..end).ok_or(Failure::Extent)?;
    if bytes.as_ptr() != ptr {
        return Err(Failure::Address);
    }
    let slot = errno_location()
        .map_err(|_| Failure::Provider)?
        .cast::<u8>()
        .addr();
    let span = owner.as_ptr_range();
    if !owner.is_empty()
        && span.start.addr() < slot.checked_add(size_of::<i32>()).ok_or(Failure::Extent)?
        && slot < span.end.addr()
    {
        return Err(Failure::SlotAlias);
    }
    Ok(offset..end)
}

fn path(owner: &[u8], offset: usize, ptr: *const u8) -> Checked<&CStr> {
    range(owner, offset, ptr, 0)?;
    let tail = &owner[offset..];
    let name = CStr::from_bytes_until_nul(&tail[..tail.len().min(256)])
        .map_err(|_| Failure::Terminator)?;
    // Review scope is a short path with a full word of readable storage
    // at the final character, including a possible unaligned NUL.
    let n = name.to_bytes_with_nul().len();
    if n > 256 || tail.len() - n < 7 {
        return Err(Failure::Extent);
    }
    Ok(name)
}

fn returned(raw: i64, limit: u64) -> Checked<i64> {
    match raw {
        -4095..=-1 => {
            errno_set((-raw) as i32).map_err(|_| Failure::Provider)?;
            Ok(-1)
        }
        0.. if raw as u64 <= limit => Ok(raw),
        _ => Err(Failure::Outcome),
    }
}

// An initialized owner is borrowed exclusively across exactly one call.
// Only 0..k is fresh on success. Errno never licenses consuming dirty bytes.
pub fn read(fd: i32, ptr: *mut u8, count: u64, owner: &mut [u8], offset: usize) -> Checked<i64> {
    let span = range(owner, offset, ptr, count)?;
    let raw = raw_read(fd as u32, &mut owner[span], count).map_err(|_| Failure::Provider)?;
    returned(raw, count)
}
pub fn write(fd: i32, ptr: *const u8, count: u64, owner: &[u8], offset: usize) -> Checked<i64> {
    let span = range(owner, offset, ptr, count)?;
    let raw = raw_write(fd as u32, &owner[span], count).map_err(|_| Failure::Provider)?;
    returned(raw, count)
}
pub fn openat(
    dirfd: i32,
    ptr: *const u8,
    flags: i32,
    mode: u32,
    owner: &[u8],
    offset: usize,
) -> Checked<i32> {
    let name = path(owner, offset, ptr)?;
    let raw = raw_openat(dirfd, name, flags, mode as u16).map_err(|_| Failure::Provider)?;
    returned(raw, i32::MAX as u64).map(|fd| fd as i32)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_ranges() {
        let owner = [7u8; 32];
        for start in 0..=owner.len() {
            for n in (0..=33).chain([u64::MAX]) {
                let actual = range(&owner, start, owner[start..].as_ptr(), n);
                assert_eq!(actual.is_ok(), n <= (owner.len() - start) as u64);
            }
        }
        assert_eq!(
            range(&owner, usize::MAX, owner.as_ptr(), 1),
            Err(Failure::Extent)
        );
    }
    #[test]
    fn impossible_returns_do_not_set_errno() {
        errno_set(42).unwrap();
        for raw in [i64::MIN, -4096, 4, i64::MAX] {
            assert_eq!(returned(raw, 3), Err(Failure::Outcome));
        }
        assert_eq!(super::super::errno_get().unwrap(), 42);
    }
}
