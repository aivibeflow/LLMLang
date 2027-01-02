#[cfg(not(all(target_arch = "x86_64", target_os = "linux", target_pointer_width = "64")))]
compile_error!("the independent worker continuation requires Linux x86-64");

// Linux x86-64 independent worker continuation. The caller initializes a
// stable TLS record and a naturally aligned, zeroed TID word. The stack
// top is 16-byte aligned and the next two words belong to startup. On
// success the parent receives the child TID and keeps the stack, TLS, TID
// word and argument live until the kernel clears the TID word. The entry
// obeys the System V C ABI and returns to the worker’s SYS_exit. A failed
// launch returns the raw negative Linux error to the parent.
extern "C" {
    fn __llmlang_start_independent_worker(
        stack_top: *mut u8,
        tls: *mut LlmlangThreadTls,
        tid: *mut i32,
        entry: unsafe extern "C" fn(*mut u8),
        argument: *mut u8,
    ) -> isize;
}

const LLMLANG_NATIVE_CLONE: usize = 56;
const LLMLANG_NATIVE_THREAD_EXIT: usize = 60;

core::arch::global_asm!(
    ".hidden __llmlang_start_independent_worker",
    ".global __llmlang_start_independent_worker",
    ".type __llmlang_start_independent_worker,@function",
    "__llmlang_start_independent_worker:",
    "mov [rdi - 16], rcx",
    "mov [rdi - 8], r8",
    "mov r8, rsi",
    "lea rsi, [rdi - 16]",
    "mov r10, rdx",
    "mov edi, {flags}",
    "mov eax, {clone}",
    "syscall",
    "test rax, rax",
    "jne 1f",
    // The kernel already replaced RSP and FS. Keep generated Rust off the
    // child continuation until the C entry argument and stack are in place.
    "xor ebp, ebp",
    "pop rax",
    "pop rdi",
    "call rax",
    "xor edi, edi",
    "mov eax, {exit}",
    "syscall",
    "ud2",
    "1:",
    "ret",
    ".size __llmlang_start_independent_worker, .-__llmlang_start_independent_worker",
    // CLONE_VM | CLONE_SIGHAND | CLONE_THREAD | CLONE_SETTLS |
    // CLONE_PARENT_SETTID | CLONE_CHILD_CLEARTID, with no exit signal.
    flags = const 0x0039_0900u32,
    clone = const LLMLANG_NATIVE_CLONE,
    exit = const LLMLANG_NATIVE_THREAD_EXIT,
);


// The typed side of the independent continuation. The storage provider still
// owns all mappings and the kernel remains the authority for clearing TID.
mod independent_worker {
    use super::{__llmlang_start_independent_worker, initialize_thread_tls, raw_syscall, LlmlangThreadTls};
    use core::{marker::PhantomData, mem::{align_of, needs_drop, size_of, ManuallyDrop},
        ptr::{self, NonNull}, sync::atomic::{AtomicI32, Ordering}};

    pub(super) const MMAP: usize = 9;
    pub(super) const MPROTECT: usize = 10;
    pub(super) const MUNMAP: usize = 11;
    use super::worker_mapping_layout;
    pub(super) use worker_mapping_layout::{MAPPING_LEN, PAGE, STACK_LEN};

    #[repr(C)]
    struct Control<T> {
        tls: LlmlangThreadTls,
        tid: AtomicI32,
        argument: T,
    }

    const _: () = assert!(core::mem::offset_of!(Control<()>, tid) == worker_mapping_layout::TID_OFFSET);

    #[derive(Debug, PartialEq, Eq)]
    pub(super) enum MappingError {
        Layout,
        Map(isize),
        InvalidRange,
        Protect { status: isize, rollback: isize },
    }

    /// This owner is issued only by the private anonymous mapping call below.
    /// Forgetting it leaks its storage so a live worker never loses its stack.
    #[must_use]
    pub(super) struct Mapping<T> {
        base: NonNull<u8>,
        argument_type: PhantomData<T>,
    }

    impl<T: 'static> Mapping<T> {
        pub(super) fn allocate(argument: T) -> Result<Prepared<Self>, MappingError> {
            if needs_drop::<T>() || !worker_mapping_layout::fits_control_page(
                size_of::<Control<T>>(), align_of::<Control<T>>(),
            ) {
                return Err(MappingError::Layout);
            }
            // Linux x86-64 mmap, with a kernel-chosen address and one new
            // private anonymous read/write mapping. No caller supplies flags,
            // a result word, or an address to adopt.
            let address = unsafe { raw_syscall(MMAP, [0, MAPPING_LEN, 3, 0x22, usize::MAX, 0]) };
            if address < 0 {
                return Err(MappingError::Map(address));
            }
            let start = address as usize;
            let Some(base) = NonNull::new(start as *mut u8) else {
                // A successful zero-address result cannot form Rust references.
                unsafe { raw_syscall(MUNMAP, [start, MAPPING_LEN, 0, 0, 0, 0]) };
                return Err(MappingError::InvalidRange);
            };
            if !worker_mapping_layout::valid_mapping_range(start) {
                return Err(MappingError::InvalidRange);
            }
            let protect = unsafe { raw_syscall(MPROTECT, [start, PAGE, 0, 0, 0, 0]) };
            if protect != 0 {
                let rollback = unsafe { raw_syscall(MUNMAP, [start, MAPPING_LEN, 0, 0, 0, 0]) };
                return Err(MappingError::Protect { status: protect, rollback });
            }

            let storage = Self { base, argument_type: PhantomData };
            let control = storage.control();
            // The checked control layout fits on a separate, writable page.
            // Initialize the exact slot the kernel will clear on exit.
            unsafe {
                initialize_thread_tls(ptr::addr_of_mut!((*control).tls));
                ptr::addr_of_mut!((*control).tid).write(AtomicI32::new(0));
                ptr::addr_of_mut!((*control).argument).write(argument);
            }
            Ok(Prepared::new(storage))
        }

        fn control(&self) -> *mut Control<T> {
            unsafe { self.base.as_ptr().add(STACK_LEN).cast() }
        }

        pub(super) fn base(&self) -> usize {
            self.base.as_ptr() as usize
        }

        pub(super) fn worker_argument(&self) -> &T {
            unsafe { &(*self.control()).argument }
        }

        pub(super) fn release(self) -> isize {
            unsafe { raw_syscall(MUNMAP, [self.base(), MAPPING_LEN, 0, 0, 0, 0]) }
        }
    }

    // The single owner moves intact, and all projections remain in its mapping.
    unsafe impl<T: 'static> Storage for Mapping<T> {
        fn stack_top(&self) -> NonNull<u8> {
            unsafe { NonNull::new_unchecked(self.control().cast()) }
        }

        fn tls(&self) -> NonNull<LlmlangThreadTls> {
            unsafe { NonNull::new_unchecked(ptr::addr_of_mut!((*self.control()).tls)) }
        }

        fn clear_tid(&self) -> &AtomicI32 {
            unsafe { &(*self.control()).tid }
        }

        fn argument(&self) -> NonNull<u8> {
            unsafe { NonNull::new_unchecked(ptr::addr_of_mut!((*self.control()).argument).cast()) }
        }
    }

    /// Safety: the owner keeps disjoint, initialized TLS, clear-TID and entry
    /// argument storage at stable addresses. Its exclusive stack has aligned
    /// writable startup space below the supplied top. Moving or forgetting the
    /// owner must preserve the allocation and its projections. The kernel
    /// alone writes the clear-TID word between successful launch and exit.
    /// No external alias may release or reuse any part of the allocation.
    pub(super) unsafe trait Storage {
        fn stack_top(&self) -> NonNull<u8>;
        fn tls(&self) -> NonNull<LlmlangThreadTls>;
        fn clear_tid(&self) -> &AtomicI32;
        fn argument(&self) -> NonNull<u8>;
    }

    /// Safety: the statically selected System V entry accepts the argument
    /// projection of this exact storage type, uses only live storage, and
    /// returns through the thread continuation on normal completion. It cannot
    /// release the owner or write the kernel-owned clear-TID word.
    pub(super) unsafe trait PinnedEntry {
        type Storage: Storage;
        const START: unsafe extern "C" fn(*mut u8);
    }

    #[derive(Debug, PartialEq, Eq)]
    pub(super) enum StartError {
        Unprepared,
        Clone(isize),
    }

    #[must_use]
    pub(super) struct Prepared<S: Storage>(S);

    #[must_use]
    pub(super) struct Live<S: Storage> {
        storage: ManuallyDrop<S>,
        tid: i32,
    }

    impl<S: Storage> Prepared<S> {
        pub(super) fn new(storage: S) -> Self {
            Self(storage)
        }

        pub(super) fn storage(&self) -> &S {
            &self.0
        }

        pub(super) fn into_storage(self) -> S {
            self.0
        }

        pub(super) fn start<E: PinnedEntry<Storage = S>>(self) -> Result<Live<S>, (Self, StartError)> {
            let stack_top = self.0.stack_top();
            let tls = self.0.tls();
            let clear_tid = self.0.clear_tid();
            let argument = self.0.argument();
            if stack_top.as_ptr() as usize % 16 != 0
                || clear_tid.load(Ordering::Relaxed) != 0
                || unsafe { tls.as_ref().self_pointer != tls.as_ptr() || tls.as_ref().errno != 0 }
            {
                return Err((self, StartError::Unprepared));
            }
            let result = unsafe {
                __llmlang_start_independent_worker(
                    stack_top.as_ptr(), tls.as_ptr(), clear_tid.as_ptr(), E::START, argument.as_ptr(),
                )
            };
            if result < 0 {
                return Err((self, StartError::Clone(result)));
            }
            // If the kernel boundary violates its parent-return contract, keep
            // the storage live even if the invariant check terminates execution.
            let storage = ManuallyDrop::new(self.0);
            assert!(result > 0 && result <= i32::MAX as isize);
            Ok(Live { storage, tid: result as i32 })
        }
    }

    impl<S: Storage> Live<S> {
        /// Safety: use only worker-safe projections. Do not write clear-TID,
        /// access the worker's stack or TLS, or escape references to storage.
        pub(super) unsafe fn storage(&self) -> &S {
            &self.storage
        }

        pub(super) fn tid(&self) -> i32 {
            self.tid
        }

        pub(super) fn try_reclaim(self) -> Result<S, Self> {
            if self.storage.clear_tid().load(Ordering::Acquire) != 0 {
                return Err(self);
            }
            Ok(ManuallyDrop::into_inner(self.storage))
        }
    }
}
