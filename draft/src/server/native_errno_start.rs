// Independent Linux x86-64 startup. FS points to the current thread's control block.
#[repr(C)]
struct LlmlangThreadTls {
    self_pointer: *mut LlmlangThreadTls,
    errno: i32,
}

static mut LLMLANG_INITIAL_TLS: LlmlangThreadTls = LlmlangThreadTls {
    self_pointer: core::ptr::null_mut(),
    errno: 0,
};

// The caller keeps this writable, aligned record at its final address for
// every native access through FS, and initializes it before publishing it.
unsafe fn initialize_thread_tls(tls: *mut LlmlangThreadTls) {
    unsafe {
        tls.write(LlmlangThreadTls {
            self_pointer: tls,
            errno: 0,
        });
    }
}

fn llmlang_initialize_runtime() {
    const ARCH_PRCTL: usize = 158;
    const ARCH_SET_FS: usize = 0x1002;
    let tls = core::ptr::addr_of_mut!(LLMLANG_INITIAL_TLS);
    unsafe {
        initialize_thread_tls(tls);
        if raw_syscall(ARCH_PRCTL, [ARCH_SET_FS, tls as usize, 0, 0, 0, 0]) != 0 {
            exit_process(1);
        }
    }
}

fn __llmlang_task_errno_slot() -> *mut i32 {
    core::ptr::null_mut()
}

fn __llmlang_thread_errno_slot() -> *mut i32 {
    let tls: *mut LlmlangThreadTls;
    unsafe {
        core::arch::asm!("mov {}, fs:[0]", out(reg) tls, options(nostack, readonly, preserves_flags));
        core::ptr::addr_of_mut!((*tls).errno)
    }
}
