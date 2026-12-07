use core::mem::MaybeUninit;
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
    tid: AtomicI32,
    ready: AtomicI32,
    release: AtomicI32,
    completed: AtomicI32,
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
    worker
        .completed
        .store(i32::from(initially_zero && same_slot && persisted), Release);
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

fn check_start_failure(parent_errno: *mut i32) -> ExitStatus {
    deny_clone();
    let stack = unsafe { raw_syscall(SYS_MMAP, [0, STACK_LEN, 3, 0x22, usize::MAX, 0]) };
    if stack < 0 {
        return 23;
    }
    let stack = stack as usize;
    if unsafe { raw_syscall(SYS_MPROTECT, [stack, PAGE, 0, 0, 0, 0]) } != 0 {
        return 24;
    }
    let mut tls = MaybeUninit::<LlmlangThreadTls>::uninit();
    let tls = tls.as_mut_ptr();
    unsafe { initialize_thread_tls(tls) };
    let tid = AtomicI32::new(0);
    let started = unsafe {
        __llmlang_start_independent_worker(
            (stack + STACK_LEN) as *mut u8,
            tls,
            tid.as_ptr(),
            unexpected_entry,
            ptr::null_mut(),
        )
    };
    if started != -11 {
        exit_process(25);
    }
    if tid.load(Relaxed) != 0
        || __llmlang_thread_errno_slot() != parent_errno
        || unsafe { parent_errno.read() } != 71
        || unsafe { ptr::addr_of!((*tls).errno).read() } != 0
    {
        return 26;
    }
    if unsafe { raw_syscall(SYS_MUNMAP, [stack, STACK_LEN, 0, 0, 0, 0]) } != 0 {
        return 27;
    }
    let mut residency = 0u8;
    for offset in (0..STACK_LEN).step_by(PAGE) {
        let result = unsafe {
            raw_syscall(
                SYS_MINCORE,
                [
                    stack + offset,
                    PAGE,
                    ptr::addr_of_mut!(residency) as usize,
                    0,
                    0,
                    0,
                ],
            )
        };
        if result != -12 {
            return 28;
        }
    }
    0
}

fn llmlang_main() -> ExitStatus {
    let stack = unsafe { raw_syscall(SYS_MMAP, [0, STACK_LEN, 3, 0x22, usize::MAX, 0]) };
    if stack < 0 {
        return 1;
    }
    let stack = stack as usize;
    if unsafe { raw_syscall(SYS_MPROTECT, [stack, PAGE, 0, 0, 0, 0]) } != 0 {
        return 2;
    }
    let mut tls = MaybeUninit::<LlmlangThreadTls>::uninit();
    let tls = tls.as_mut_ptr();
    unsafe { initialize_thread_tls(tls) };
    let parent_errno = __llmlang_thread_errno_slot();
    if unsafe { parent_errno.read() } != 0 {
        return 3;
    }
    unsafe { parent_errno.write(71) };

    let worker = Worker {
        tid: AtomicI32::new(0),
        ready: AtomicI32::new(0),
        release: AtomicI32::new(0),
        completed: AtomicI32::new(0),
        pid: AtomicI32::new(0),
        worker_tid: AtomicI32::new(0),
        errno_slot: AtomicUsize::new(0),
        stack_address: AtomicUsize::new(0),
    };
    let started = unsafe {
        __llmlang_start_independent_worker(
            (stack + STACK_LEN) as *mut u8,
            tls,
            worker.tid.as_ptr(),
            worker_entry,
            ptr::addr_of!(worker).cast_mut().cast(),
        )
    };
    if started <= 0 {
        return 4;
    }
    // End the process immediately on errors between publication and reaping.
    // Returning would leave stack-local TLS and the context live in the worker.
    wait_for_change(&worker.ready, 0);
    let tid = worker.tid.load(Relaxed);
    let worker_stack = worker.stack_address.load(Relaxed);
    if tid != started as i32
        || tid != worker.worker_tid.load(Relaxed)
        || tid == thread_id()
        || worker.pid.load(Relaxed) != process_id()
        || !(stack + PAGE..stack + STACK_LEN).contains(&worker_stack)
        || worker.errno_slot.load(Relaxed) != unsafe { ptr::addr_of_mut!((*tls).errno) } as usize
        || worker.errno_slot.load(Relaxed) == parent_errno as usize
        || unsafe { parent_errno.read() } != 71
    {
        exit_process(5);
    }
    // A live worker must preserve its TID and prevent premature reclamation.
    let timeout = RelativeTimeout {
        seconds: 0,
        nanoseconds: 2_000_000,
    };
    loop {
        match futex(&worker.tid, FUTEX_WAIT, tid, &timeout) {
            TIMED_OUT => break,
            0 | INTERRUPTED if worker.tid.load(Relaxed) == tid => (),
            _ => exit_process(6),
        }
    }
    publish(&worker.release, 1);
    if wait_for_change(&worker.tid, tid) != 0 {
        exit_process(7);
    }
    if worker.completed.load(Acquire) != 1 || unsafe { parent_errno.read() } != 71 {
        return 8;
    }
    if unsafe { raw_syscall(SYS_MUNMAP, [stack, STACK_LEN, 0, 0, 0, 0]) } != 0 {
        return 9;
    }
    check_start_failure(parent_errno)
}
