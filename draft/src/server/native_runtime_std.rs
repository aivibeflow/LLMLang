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
    llmlang_allocation_capacity, llmlang_allocation_into_values, llmlang_allocation_len,
    llmlang_allocation_pop,
    llmlang_allocation_prefix, llmlang_allocation_push,
};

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
