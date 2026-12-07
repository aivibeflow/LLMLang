// Independent Linux x86-64 startup. FS points to an initial-thread control block.
#[repr(C)]
struct LlmlangInitialTls {
    self_pointer: *mut LlmlangInitialTls,
    errno: i32,
}

static mut LLMLANG_INITIAL_TLS: LlmlangInitialTls = LlmlangInitialTls {
    self_pointer: core::ptr::null_mut(),
    errno: 0,
};

fn llmlang_initialize_runtime() {
    const ARCH_PRCTL: usize = 158;
    const ARCH_SET_FS: usize = 0x1002;
    let tls = core::ptr::addr_of_mut!(LLMLANG_INITIAL_TLS);
    unsafe {
        (*tls).self_pointer = tls;
        if raw_syscall(ARCH_PRCTL, [ARCH_SET_FS, tls as usize, 0, 0, 0, 0]) != 0 {
            exit_process(1);
        }
    }
}

fn __llmlang_task_errno_slot() -> *mut i32 {
    core::ptr::null_mut()
}

fn __llmlang_errno_location() -> *mut i32 {
    __llmlang_thread_errno_slot()
}

fn __llmlang_thread_errno_slot() -> *mut i32 {
    let tls: *mut LlmlangInitialTls;
    unsafe {
        core::arch::asm!("mov {}, fs:[0]", out(reg) tls, options(nostack, readonly, preserves_flags));
        core::ptr::addr_of_mut!((*tls).errno)
    }
}
