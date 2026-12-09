use core::ptr;
use core::sync::atomic::{AtomicI32, AtomicUsize, Ordering::*};

const STACK_LEN: usize = 64 * 1024;
const PAGE: usize = 4096;
const FUTEX_WAIT: usize = 0; // Linux uses the shared key for clear-TID wake.
const FUTEX_WAKE: usize = 1;
const INTERRUPTED: isize = -4;
const VALUE_CHANGED: isize = -11;
const TIMED_OUT: isize = -110;

struct Worker {
    ready: AtomicI32,
    release: AtomicI32,
    completed: AtomicI32,
    exit_permitted: AtomicI32,
    pid: AtomicI32,
    worker_tid: AtomicI32,
    errno_slot: AtomicUsize,
    stack_address: AtomicUsize,
}

#[repr(C)]
struct RelativeTimeout {
    seconds: i64,
    nanoseconds: i64,
}

fn futex(word: &AtomicI32, operation: usize, value: i32, timeout: *const RelativeTimeout) -> isize {
    unsafe {
        raw_syscall(
            SYS_FUTEX,
            [
                word.as_ptr() as usize,
                operation,
                value as usize,
                timeout as usize,
                0,
                0,
            ],
        )
    }
}

fn wait_for_change(word: &AtomicI32, previous: i32) -> i32 {
    let mut current = word.load(Acquire);
    while current == previous {
        match futex(word, FUTEX_WAIT, previous, ptr::null()) {
            0 | INTERRUPTED | VALUE_CHANGED => (),
            _ => exit_process(90),
        }
        current = word.load(Acquire);
    }
    current
}

fn publish(word: &AtomicI32, value: i32) {
    word.store(value, Release);
    if futex(word, FUTEX_WAKE, 1, ptr::null()) < 0 {
        exit_process(91);
    }
}

fn process_id() -> i32 {
    unsafe { raw_syscall(SYS_GETPID, [0; 6]) as i32 }
}

fn thread_id() -> i32 {
    unsafe { raw_syscall(SYS_GETTID, [0; 6]) as i32 }
}

unsafe extern "C" fn worker_entry(argument: *mut u8) {
    let worker = unsafe { &*argument.cast::<Worker>() };
    let slot = __llmlang_thread_errno_slot();
    let stack_local = 0u8;
    worker
        .stack_address
        .store(ptr::addr_of!(stack_local) as usize, Relaxed);
    worker.pid.store(process_id(), Relaxed);
    worker.worker_tid.store(thread_id(), Relaxed);
    worker.errno_slot.store(slot as usize, Relaxed);
    let initially_zero = unsafe { slot.read() == 0 };
    unsafe { slot.write(83) };
    publish(&worker.ready, 1);
    wait_for_change(&worker.release, 0);
    let same_slot = __llmlang_thread_errno_slot() == slot;
    let persisted = unsafe { slot.read() == 83 };
    let result = if initially_zero && same_slot && persisted { 1 } else { -1 };
    publish(&worker.completed, result);
    wait_for_change(&worker.exit_permitted, 0);
}

#[repr(C)]
struct SeccompInstruction {
    code: u16,
    jump_true: u8,
    jump_false: u8,
    operand: u32,
}

#[repr(C)]
struct SeccompProgram {
    length: u16,
    instructions: *const SeccompInstruction,
}

fn deny_clone() {
    const PR_SET_NO_NEW_PRIVS: usize = 38;
    const SECCOMP_SET_MODE_FILTER: usize = 1;
    const LOAD_WORD_ABSOLUTE: u16 = 0x20;
    const JUMP_EQ: u16 = 0x15;
    const RETURN: u16 = 0x06;
    const SECCOMP_RET_ALLOW: u32 = 0x7fff_0000;
    const SECCOMP_RET_ERRNO: u32 = 0x0005_0000;
    const EAGAIN: u32 = 11;

    // Run the real target continuation with a kernel-injected startup error.
    // The filter changes only clone for this test process.
    let instructions = [
        SeccompInstruction {
            code: LOAD_WORD_ABSOLUTE,
            jump_true: 0,
            jump_false: 0,
            operand: 0, // seccomp_data.nr
        },
        SeccompInstruction {
            code: JUMP_EQ,
            jump_true: 0,
            jump_false: 1,
            operand: SYS_CLONE as u32,
        },
        SeccompInstruction {
            code: RETURN,
            jump_true: 0,
            jump_false: 0,
            operand: SECCOMP_RET_ERRNO | EAGAIN,
        },
        SeccompInstruction {
            code: RETURN,
            jump_true: 0,
            jump_false: 0,
            operand: SECCOMP_RET_ALLOW,
        },
    ];
    let program = SeccompProgram {
        length: instructions.len() as u16,
        instructions: instructions.as_ptr(),
    };
    let permitted = unsafe { raw_syscall(SYS_PRCTL, [PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0, 0]) };
    if permitted != 0 {
        exit_process(20);
    }
    let filtered = unsafe {
        raw_syscall(
            SYS_SECCOMP,
            [
                SECCOMP_SET_MODE_FILTER,
                0,
                ptr::addr_of!(program) as usize,
                0,
                0,
                0,
            ],
        )
    };
    if filtered != 0 {
        exit_process(21);
    }
}

unsafe extern "C" fn unexpected_entry(_: *mut u8) {
    exit_process(22);
}

mod ownership {
    use super::*;
    use super::independent_worker::{self, PinnedEntry, StartError, Storage};

    const MAPPING_LEN: usize = STACK_LEN + PAGE;
    const OUT_OF_MEMORY: isize = -12;

    #[repr(C)]
    struct Control {
        tls: LlmlangThreadTls,
        clear_tid: AtomicI32,
        worker: Worker,
    }

    const _: () = assert!(core::mem::size_of::<Control>() <= PAGE);
    const _: () = assert!(PAGE % core::mem::align_of::<Control>() == 0);

    // Keeping the control state in the same mapping as the stack means
    // forgetting the owner leaks stable storage rather than dangling it.
    struct Mapping(usize);

    impl Mapping {
        fn control(&self) -> *mut Control {
            (self.0 + STACK_LEN) as *mut Control
        }

        fn worker(&self) -> &Worker {
            unsafe { &(*self.control()).worker }
        }

        fn tid(&self) -> &AtomicI32 {
            unsafe { &(*self.control()).clear_tid }
        }

        fn errno(&self) -> *mut i32 {
            unsafe { ptr::addr_of_mut!((*self.control()).tls.errno) }
        }

        fn unmap_and_check(self) -> bool {
            if unsafe { raw_syscall(SYS_MUNMAP, [self.0, MAPPING_LEN, 0, 0, 0, 0]) } != 0 {
                return false;
            }
            for offset in (0..MAPPING_LEN).step_by(PAGE) {
                let mut residency = 0u8;
                let result = unsafe {
                    raw_syscall(
                        SYS_MINCORE,
                        [self.0 + offset, PAGE, ptr::addr_of_mut!(residency) as usize, 0, 0, 0],
                    )
                };
                if result != OUT_OF_MEMORY {
                    return false;
                }
            }
            true
        }
    }

    // The guard page, stack and control record are backed by one stable
    // mapping. None of these projections can outlive or free the owner.
    unsafe impl Storage for Mapping {
        fn stack_top(&self) -> ptr::NonNull<u8> {
            ptr::NonNull::new(self.control().cast()).unwrap()
        }

        fn tls(&self) -> ptr::NonNull<LlmlangThreadTls> {
            unsafe { ptr::NonNull::new_unchecked(ptr::addr_of_mut!((*self.control()).tls)) }
        }

        fn clear_tid(&self) -> &AtomicI32 {
            self.tid()
        }

        fn argument(&self) -> ptr::NonNull<u8> {
            unsafe { ptr::NonNull::new_unchecked(ptr::addr_of_mut!((*self.control()).worker).cast()) }
        }
    }

    struct WorkerEntry;
    unsafe impl PinnedEntry for WorkerEntry {
        type Storage = Mapping;
        const START: unsafe extern "C" fn(*mut u8) = worker_entry;
    }

    struct UnexpectedEntry;
    unsafe impl PinnedEntry for UnexpectedEntry {
        type Storage = Mapping;
        const START: unsafe extern "C" fn(*mut u8) = unexpected_entry;
    }

    pub(super) struct Prepared(independent_worker::Prepared<Mapping>);

    pub(super) struct Live(independent_worker::Live<Mapping>);

    pub(super) struct Reclaimable(Mapping);

    impl Prepared {
        pub(super) fn allocate() -> Result<Self, ExitStatus> {
            let address = unsafe { raw_syscall(SYS_MMAP, [0, MAPPING_LEN, 3, 0x22, usize::MAX, 0]) };
            if address < 0 {
                return Err(1);
            }
            let mapping = Mapping(address as usize);
            if unsafe { raw_syscall(SYS_MPROTECT, [mapping.0, PAGE, 0, 0, 0, 0]) } != 0 {
                return Err(if mapping.unmap_and_check() { 2 } else { 9 });
            }
            let control = mapping.control();
            unsafe {
                initialize_thread_tls(ptr::addr_of_mut!((*control).tls));
                ptr::addr_of_mut!((*control).clear_tid).write(AtomicI32::new(0));
                ptr::addr_of_mut!((*control).worker).write(Worker {
                    ready: AtomicI32::new(0),
                    release: AtomicI32::new(0),
                    completed: AtomicI32::new(0),
                    exit_permitted: AtomicI32::new(0),
                    pid: AtomicI32::new(0),
                    worker_tid: AtomicI32::new(0),
                    errno_slot: AtomicUsize::new(0),
                    stack_address: AtomicUsize::new(0),
                });
            }
            Ok(Self(independent_worker::Prepared::new(mapping)))
        }

        pub(super) fn start(self) -> Result<Live, (Self, StartError)> {
            self.start_entry::<WorkerEntry>()
        }

        pub(super) fn start_unexpected(self) -> Result<Live, (Self, StartError)> {
            self.start_entry::<UnexpectedEntry>()
        }

        fn start_entry<E: PinnedEntry<Storage = Mapping>>(self) -> Result<Live, (Self, StartError)> {
            self.0.start::<E>().map(Live).map_err(|(prepared, error)| (Self(prepared), error))
        }

        pub(super) fn rejects_dirty_tid(self) -> bool {
            let storage = self.0.into_storage();
            storage.tid().store(1, Relaxed);
            let prepared = Self(independent_worker::Prepared::new(storage));
            match prepared.start_unexpected() {
                Err((returned, StartError::Unprepared)) => {
                    let storage = returned.0.into_storage();
                    let unchanged = storage.tid().load(Relaxed) == 1;
                    storage.unmap_and_check() && unchanged
                }
                _ => exit_process(28),
            }
        }

        pub(super) fn unchanged_and_release(self) -> (bool, bool) {
            let mapping = self.0.into_storage();
            let unchanged = mapping.tid().load(Relaxed) == 0 && unsafe { mapping.errno().read() } == 0;
            (unchanged, mapping.unmap_and_check())
        }

        pub(super) fn release(self) -> bool {
            self.0.into_storage().unmap_and_check()
        }
    }

    impl Live {
        fn mapping(&self) -> &Mapping {
            // The fixture reads clear-TID and address identities, and shares
            // only the worker's synchronized context fields while it is live.
            unsafe { self.0.storage() }
        }

        pub(super) fn worker(&self) -> &Worker {
            self.mapping().worker()
        }

        pub(super) fn check_location(&self, parent_errno: *mut i32) -> bool {
            let worker = self.worker();
            let stack = self.mapping().0;
            self.mapping().tid().load(Relaxed) == self.0.tid()
                && self.0.tid() == worker.worker_tid.load(Relaxed)
                && self.0.tid() != thread_id()
                && worker.pid.load(Relaxed) == process_id()
                && (stack + PAGE..stack + STACK_LEN).contains(&worker.stack_address.load(Relaxed))
                && worker.errno_slot.load(Relaxed) == self.mapping().errno() as usize
                && worker.errno_slot.load(Relaxed) != parent_errno as usize
        }

        pub(super) fn check_live_tid_timeout(&self) {
            let tid = self.mapping().tid();
            let timeout = RelativeTimeout { seconds: 0, nanoseconds: 2_000_000 };
            loop {
                match futex(tid, FUTEX_WAIT, self.0.tid(), &timeout) {
                    TIMED_OUT => return,
                    0 | INTERRUPTED if tid.load(Relaxed) == self.0.tid() => (),
                    _ => exit_process(6),
                }
            }
        }

        pub(super) fn try_reclaim(self) -> Result<Reclaimable, Self> {
            self.0.try_reclaim().map(Reclaimable).map_err(Self)
        }

        pub(super) fn join(self) -> Reclaimable {
            if wait_for_change(self.mapping().tid(), self.0.tid()) != 0 {
                exit_process(7);
            }
            match self.try_reclaim() {
                Ok(reclaimable) => reclaimable,
                Err(_) => exit_process(7),
            }
        }
    }

    impl Reclaimable {
        pub(super) fn result(&self) -> i32 {
            self.0.worker().completed.load(Acquire)
        }

        pub(super) fn release(self) -> bool {
            self.0.unmap_and_check()
        }
    }
}

use ownership::Prepared;

fn check_start_failure(parent_errno: *mut i32) -> ExitStatus {
    let unprepared = match Prepared::allocate() {
        Ok(prepared) => prepared,
        Err(_) => return 29,
    };
    if !unprepared.rejects_dirty_tid() {
        return 29;
    }
    deny_clone();
    let prepared = match Prepared::allocate() {
        Ok(prepared) => prepared,
        Err(_) => return 23,
    };
    let prepared = match prepared.start_unexpected() {
        Err((prepared, independent_worker::StartError::Clone(-11))) => prepared,
        _ => exit_process(25),
    };
    let (unchanged, released) = prepared.unchanged_and_release();
    if !unchanged
        || __llmlang_thread_errno_slot() != parent_errno
        || unsafe { parent_errno.read() } != 71
    {
        return 26;
    }
    if !released {
        return 27;
    }
    0
}

fn llmlang_main() -> ExitStatus {
    let prepared = match Prepared::allocate() {
        Ok(prepared) => prepared,
        Err(status) => return status,
    };
    let parent_errno = __llmlang_thread_errno_slot();
    if unsafe { parent_errno.read() } != 0 {
        return 3;
    }
    unsafe { parent_errno.write(71) };

    let worker = match prepared.start() {
        Ok(worker) => worker,
        Err((prepared, _)) => return if prepared.release() { 4 } else { 9 },
    };
    wait_for_change(&worker.worker().ready, 0);
    if !worker.check_location(parent_errno) || unsafe { parent_errno.read() } != 71 {
        exit_process(5);
    }
    worker.check_live_tid_timeout();
    publish(&worker.worker().release, 1);

    // The result is available but the worker is still parked on its own stack.
    if wait_for_change(&worker.worker().completed, 0) != 1 {
        exit_process(8);
    }
    let worker = match worker.try_reclaim() {
        Ok(_) => exit_process(10),
        Err(worker) => worker,
    };
    publish(&worker.worker().exit_permitted, 1);
    let joined = worker.join();
    if joined.result() != 1 || unsafe { parent_errno.read() } != 71 {
        return 8;
    }
    if !joined.release() {
        return 9;
    }
    check_start_failure(parent_errno)
}
