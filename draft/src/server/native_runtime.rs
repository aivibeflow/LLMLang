// Included as source in the temporary translation unit.
#![allow(dead_code, non_camel_case_types)]

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
use core::arch::asm;

trait LlmlangChecked: Sized {
    type Integer;
    fn read_value(&self) -> Self::Integer;
    fn checked_add(&self, rhs: Self::Integer) -> Option<Self::Integer>;
    fn checked_sub(&self, rhs: Self::Integer) -> Option<Self::Integer>;
    fn checked_mul(&self, rhs: Self::Integer) -> Option<Self::Integer>;
}

macro_rules! llmlang_checked {
    ($($kind:ty),+) => {$(
        impl LlmlangChecked for $kind {
            type Integer = Self;
            fn read_value(&self) -> Self { *self }
            fn checked_add(&self, rhs: Self) -> Option<Self> { <$kind>::checked_add(*self, rhs) }
            fn checked_sub(&self, rhs: Self) -> Option<Self> { <$kind>::checked_sub(*self, rhs) }
            fn checked_mul(&self, rhs: Self) -> Option<Self> { <$kind>::checked_mul(*self, rhs) }
        }
    )+};
}

llmlang_checked!(i8, i16, i32, i64, u8, u16, u32, u64);

impl<T: LlmlangChecked> LlmlangChecked for &mut T {
    type Integer = T::Integer;
    fn read_value(&self) -> Self::Integer {
        (**self).read_value()
    }
    fn checked_add(&self, rhs: Self::Integer) -> Option<Self::Integer> {
        (**self).checked_add(rhs)
    }
    fn checked_sub(&self, rhs: Self::Integer) -> Option<Self::Integer> {
        (**self).checked_sub(rhs)
    }
    fn checked_mul(&self, rhs: Self::Integer) -> Option<Self::Integer> {
        (**self).checked_mul(rhs)
    }
}

type ExitStatus = i32;
type I32 = i32;
type AbiResult = isize;
type IoResult = Result<(), I32>;
type Utf8<'a> = &'a str;
type U32 = u32;
type Usize = usize;
type MutPtr<T> = *mut T;
type sockaddr = u8;

const EINTR: isize = 4;
const AT_FDCWD: i32 = -100;
const O_RDONLY: i32 = 0;
const O_WRONLY: i32 = 1;
const O_CREAT: i32 = 0o100;
const O_EXCL: i32 = 0o200;
const O_CLOEXEC: i32 = 0o2000000;
const POLLIN: i16 = 1;
const AF_INET: i32 = 2;
const SOCK_STREAM: i32 = 1;
const SOCK_CLOEXEC: i32 = O_CLOEXEC;

#[repr(C)]
struct pollfd {
    fd: i32,
    events: i16,
    revents: i16,
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
unsafe fn invoke_syscall(number: Usize, words: [Usize; 6]) -> AbiResult {
    if matches!(number, 15 | 58 | 335) {
        return -38; // ENOSYS: these calls need dedicated continuation profiles.
    }
    unsafe { raw_syscall(number, words) }
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
unsafe fn raw_syscall(number: usize, args: [usize; 6]) -> isize {
    let mut result = number as isize;
    unsafe {
        asm!(
            "syscall",
            inlateout("rax") result,
            in("rdi") args[0], in("rsi") args[1], in("rdx") args[2],
            in("r10") args[3], in("r8") args[4], in("r9") args[5],
            lateout("rcx") _, lateout("r11") _, options(nostack),
        );
    }
    result
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn llmlang_write_fd(fd: I32, bytes: &[u8]) -> AbiResult {
    // The slice keeps its initialized bytes readable for this synchronous syscall.
    unsafe { raw_syscall(1, [fd as usize, bytes.as_ptr() as usize, bytes.len(), 0, 0, 0]) }
}
