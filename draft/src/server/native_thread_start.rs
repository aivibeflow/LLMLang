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
