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
use std::ffi::CString;

type LaunchArgs = Vec<Vec<u8>>;

mod allocation {
    pub struct Allocation<T> {
        initialized: Vec<T>,
        capacity: usize,
    }

    pub struct ByteAllocation(Allocation<u8>);

    pub(super) fn llmlang_allocate_values<T>(capacity: usize) -> Option<Allocation<T>> {
        let mut initialized = Vec::new();
        initialized.try_reserve_exact(capacity).ok()?;
        Some(Allocation { initialized, capacity })
    }

    pub(super) fn llmlang_allocate_values_or_abort<T>(capacity: usize) -> Allocation<T> {
        Allocation { initialized: Vec::with_capacity(capacity), capacity }
    }

    pub(super) fn llmlang_allocation_push<T>(owner: &mut Allocation<T>, value: T) -> Result<(), T> {
        if owner.initialized.len() == owner.capacity {
            return Err(value);
        }
        owner.initialized.push(value);
        Ok(())
    }

    pub(super) fn llmlang_allocation_pop<T>(owner: &mut Allocation<T>) -> Option<T> {
        owner.initialized.pop()
    }

    pub(super) fn llmlang_allocation_len<T>(owner: &Allocation<T>) -> usize {
        owner.initialized.len()
    }

    pub(super) fn llmlang_allocation_capacity<T>(owner: &Allocation<T>) -> usize {
        owner.capacity
    }

    pub(super) fn llmlang_allocation_prefix<T>(owner: &Allocation<T>) -> &[T] {
        &owner.initialized
    }

    pub(super) fn llmlang_allocation_into_values<T>(owner: Allocation<T>) -> Vec<T> {
        owner.initialized
    }

    pub(super) fn llmlang_allocation_into_utf8(
        owner: Allocation<u8>,
    ) -> Result<String, Allocation<u8>> {
        let Allocation { initialized, capacity } = owner;
        String::from_utf8(initialized).map_err(|error| Allocation {
            initialized: error.into_bytes(),
            capacity,
        })
    }

    pub(super) fn llmlang_allocation_reserve<T>(owner: &mut Allocation<T>, additional: usize) {
        owner.initialized.reserve(additional);
        owner.capacity = owner.initialized.capacity();
    }

    pub(super) fn llmlang_text_bytes(text: &str) -> &[u8] {
        text.as_bytes()
    }

    pub(super) fn llmlang_text_encode_scalar(value: char, bytes: &mut [u8; 4]) -> &str {
        value.encode_utf8(bytes)
    }

    pub(super) fn llmlang_text_take_bytes(text: &mut String) -> Allocation<u8> {
        let initialized = std::mem::take(text).into_bytes();
        let capacity = initialized.capacity();
        Allocation { initialized, capacity }
    }

    pub(super) fn llmlang_allocate_bytes(capacity: usize) -> Option<ByteAllocation> {
        let mut bytes = llmlang_allocate_values(capacity)?;
        bytes.initialized.resize(capacity, 0);
        Some(ByteAllocation(bytes))
    }

    pub(super) fn llmlang_allocation_bytes_mut(allocation: &mut ByteAllocation) -> &mut [u8] {
        &mut allocation.0.initialized
    }
}

pub use allocation::{Allocation, ByteAllocation};
use allocation::{
    llmlang_allocate_bytes, llmlang_allocate_values, llmlang_allocate_values_or_abort,
    llmlang_allocation_bytes_mut,
    llmlang_allocation_capacity, llmlang_allocation_into_utf8, llmlang_allocation_into_values,
    llmlang_allocation_len, llmlang_allocation_pop,
    llmlang_allocation_prefix, llmlang_allocation_push, llmlang_allocation_reserve,
    llmlang_text_bytes, llmlang_text_encode_scalar, llmlang_text_take_bytes,
};

fn llmlang_c_string_from_terminated(owner: Allocation<u8>) -> Result<CString, std::ffi::NulError> {
    let bytes = llmlang_allocation_into_values(owner);
    Ok(CString::from_vec_with_nul(bytes).expect("C-string buffer must have exactly one final NUL"))
}

fn llmlang_c_string_nul_error(owner: Allocation<u8>, position: usize) -> Result<CString, std::ffi::NulError> {
    let bytes = llmlang_allocation_into_values(owner);
    // NulError has private fields. Pass ownership of the original bytes to its
    // public constructor, then check the position established by package code.
    let error = CString::new(bytes).expect_err("C-string error buffer must contain a NUL");
    assert_eq!(error.nul_position(), position, "C-string error must identify the first NUL");
    Err(error)
}
pub use llmlang_record_owner_0 :: Record_e40d00033303ff53d76188a75939d171abf2f853392d401f47965ccd9a1a65fc ; pub use llmlang_record_owner_0 :: llmlang_source_26ad41e7140aa793ddfdfc7f40a44bc1eb25a4df9ed0b3025029d7964794a3e3 ; pub use llmlang_record_owner_0 :: llmlang_source_2eab4b0bc237bf4d3767a29a5c8a348f3759604ddedb73e6ffd8397cd436a191 ; pub use llmlang_record_owner_0 :: llmlang_source_4d049fa09fe782f885c15101386a3def9b0bf9b264eae686be7a2d5e21c4db48 ; pub use llmlang_record_owner_0 :: llmlang_source_6c6ec74279bbc3c4a33a6a1278fc8be3a612df686bba1012f8dcaf300833da34 ; mod llmlang_record_owner_0 { use super :: * ; # [derive (Clone , Copy)] # [repr (C)] pub struct Record_e40d00033303ff53d76188a75939d171abf2f853392d401f47965ccd9a1a65fc { pub tag : u16 , port : u16 , counter : u32 , } impl Record_e40d00033303ff53d76188a75939d171abf2f853392d401f47965ccd9a1a65fc { pub (crate) fn __llmlang_new (value_0 : u16 , value_1 : u16 , value_2 : u32) -> Self { Self { tag : value_0 , port : value_1 . to_be () , counter : value_2 . to_le () , } } pub (crate) fn __llmlang_get_port (& self) -> u16 { u16 :: from_be (self . port) } pub (crate) fn __llmlang_set_port (& mut self , value : u16) { self . port = value . to_be () ; } pub (crate) fn __llmlang_get_counter (& self) -> u32 { u32 :: from_le (self . counter) } pub (crate) fn __llmlang_set_counter (& mut self , value : u32) { self . counter = value . to_le () ; } } const _ : () = { assert ! (core :: mem :: size_of :: < Record_e40d00033303ff53d76188a75939d171abf2f853392d401f47965ccd9a1a65fc > () == 8) ; assert ! (core :: mem :: align_of :: < Record_e40d00033303ff53d76188a75939d171abf2f853392d401f47965ccd9a1a65fc > () == 4) ; assert ! (core :: mem :: offset_of ! (Record_e40d00033303ff53d76188a75939d171abf2f853392d401f47965ccd9a1a65fc , tag) == 0) ; assert ! (core :: mem :: offset_of ! (Record_e40d00033303ff53d76188a75939d171abf2f853392d401f47965ccd9a1a65fc , port) == 2) ; assert ! (core :: mem :: offset_of ! (Record_e40d00033303ff53d76188a75939d171abf2f853392d401f47965ccd9a1a65fc , counter) == 4) ; } ; pub fn llmlang_source_26ad41e7140aa793ddfdfc7f40a44bc1eb25a4df9ed0b3025029d7964794a3e3 (packet : & mut Record_e40d00033303ff53d76188a75939d171abf2f853392d401f47965ccd9a1a65fc , next : u16) -> u16 { let previous = packet . __llmlang_get_port () ; packet . __llmlang_set_port (next) ; previous } pub fn llmlang_source_2eab4b0bc237bf4d3767a29a5c8a348f3759604ddedb73e6ffd8397cd436a191 (packet : & Record_e40d00033303ff53d76188a75939d171abf2f853392d401f47965ccd9a1a65fc) -> u32 { packet . __llmlang_get_counter () } pub fn llmlang_source_4d049fa09fe782f885c15101386a3def9b0bf9b264eae686be7a2d5e21c4db48 (tag : u16 , port : u16 , counter : u32) -> Record_e40d00033303ff53d76188a75939d171abf2f853392d401f47965ccd9a1a65fc { Record_e40d00033303ff53d76188a75939d171abf2f853392d401f47965ccd9a1a65fc :: __llmlang_new (tag , port , counter) } pub fn llmlang_source_6c6ec74279bbc3c4a33a6a1278fc8be3a612df686bba1012f8dcaf300833da34 (packet : & Record_e40d00033303ff53d76188a75939d171abf2f853392d401f47965ccd9a1a65fc) -> u16 { packet . __llmlang_get_port () } }