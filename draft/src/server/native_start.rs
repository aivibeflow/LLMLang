// Linux enters _start with no return address. Align rsp for a System V call.
core::arch::global_asm!(
    ".global _start",
    ".type _start,@function",
    "_start:",
    "xor ebp, ebp",
    "and rsp, -16",
    "call {entry}",
    "ud2",
    ".size _start, .-_start",
    entry = sym llmlang_entry,
);

extern "C" fn llmlang_entry() -> ! {
    llmlang_initialize_runtime();
    // Match Rust's command-line behavior: a broken pipe returns EPIPE.
    // Linux x86-64 struct sigaction: handler, flags, restorer, signal mask.
    let ignore_sigpipe = [1usize, 0, 0, 0];
    let result = unsafe { raw_syscall(13, [13, ignore_sigpipe.as_ptr() as usize, 0, 8, 0, 0]) };
    if result < 0 {
        exit_process(1);
    }
    exit_process(llmlang_main())
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    exit_process(101)
}

// Prebuilt libcore can reference the personality symbol through unwind
// metadata even when this executable uses panic=abort.
#[cold]
#[no_mangle]
extern "C" fn rust_eh_personality() -> ! {
    exit_process(101)
}

// LLVM can emit these calls for copies, initialization and comparisons.
// The compiler supplies valid ranges and the System V ABI requires a clear direction flag.
// Inline assembly keeps the runtime definitions independent of those calls.
#[no_mangle]
unsafe extern "C" fn memcpy(destination: *mut u8, source: *const u8, len: usize) -> *mut u8 {
    unsafe {
        asm!(
            "rep movsb",
            inout("rdi") destination => _,
            inout("rsi") source => _,
            inout("rcx") len => _,
            options(nostack, preserves_flags),
        );
    }
    destination
}

#[no_mangle]
unsafe extern "C" fn memset(destination: *mut u8, value: i32, len: usize) -> *mut u8 {
    unsafe {
        asm!(
            "rep stosb",
            inout("rdi") destination => _,
            in("eax") value,
            inout("rcx") len => _,
            options(nostack, preserves_flags),
        );
    }
    destination
}

#[no_mangle]
unsafe extern "C" fn memcmp(left: *const u8, right: *const u8, len: usize) -> i32 {
    let comparison: i32;
    unsafe {
        asm!(
            "xor eax, eax",
            "test rcx, rcx",
            "jz 2f",
            "repe cmpsb",
            "je 2f",
            "movzx eax, byte ptr [rdi - 1]",
            "movzx ecx, byte ptr [rsi - 1]",
            "sub eax, ecx",
            "2:",
            inout("rdi") left => _,
            inout("rsi") right => _,
            inout("rcx") len => _,
            lateout("eax") comparison,
            options(nostack),
        );
    }
    comparison
}

#[no_mangle]
unsafe extern "C" fn bcmp(left: *const u8, right: *const u8, len: usize) -> i32 {
    // The compiler only needs zero for equal ranges and nonzero otherwise.
    unsafe { memcmp(left, right, len) }
}

fn exit_process(status: ExitStatus) -> ! {
    unsafe {
        asm!(
            "syscall",
            "ud2",
            in("rax") 231usize, // exit_group
            in("rdi") status as usize,
            options(noreturn, nostack),
        )
    }
}
