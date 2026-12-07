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

trait LlmlangPush {
    type Item;
    fn push(&mut self, value: Self::Item);
}

impl LlmlangPush for Vec<u8> {
    type Item = u8;
    fn push(&mut self, value: u8) {
        Vec::push(self, value);
    }
}

impl LlmlangPush for String {
    type Item = char;
    fn push(&mut self, value: char) {
        String::push(self, value);
    }
}

fn llmlang_owned_text(input: &str) -> String {
    String::from(input)
}

fn llmlang_decimal(value: u64) -> String {
    value.to_string()
}

fn errno_message(errno: isize) -> Vec<u8> {
    format!("Error: Kernel(Errno({errno}))\n").into_bytes()
}
