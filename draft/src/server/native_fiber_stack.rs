//! Pinned stack and System V context primitives for Linux x86-64.

use std::ffi::c_void;
use std::io;
use std::ptr::NonNull;

const STACK_BYTES: usize = 1024 * 1024;
const PROT_NONE: i32 = 0;
const PROT_READ_WRITE: i32 = 3;
const MAP_PRIVATE_ANONYMOUS: i32 = 0x22;
const SYS_ARCH_PRCTL: isize = 158;
const ARCH_SHSTK_STATUS: isize = 0x5005;

extern "C" {
    fn getpagesize() -> i32;
    fn mmap(address: *mut c_void, len: usize, prot: i32, flags: i32, fd: i32, offset: i64)
        -> *mut c_void;
    fn mprotect(address: *mut c_void, len: usize, prot: i32) -> i32;
    fn munmap(address: *mut c_void, len: usize) -> i32;
    fn syscall(number: isize, ...) -> isize;
}

pub(super) struct Stack {
    mapping: NonNull<u8>,
    bytes: usize,
    page: usize,
}

impl Stack {
    pub(super) fn check_target() -> io::Result<()> {
        let mut features = 0usize;
        // Old kernels report EINVAL or ENOSYS for this status operation.
        // A live hardware shadow stack cannot follow this backend's ret switch.
        let status = unsafe { syscall(SYS_ARCH_PRCTL, ARCH_SHSTK_STATUS, &mut features) };
        if status != 0 {
            let error = io::Error::last_os_error();
            if !matches!(error.raw_os_error(), Some(22 | 38)) {
                return Err(error);
            }
        } else if features != 0 {
            return Err(io::Error::new(io::ErrorKind::Unsupported, "active x86 shadow stack"));
        }
        Ok(())
    }

    pub(super) fn allocate() -> io::Result<Self> {
        Self::check_target()?;
        let page = unsafe { getpagesize() } as usize;
        let usable = STACK_BYTES.next_multiple_of(page);
        let bytes = usable + 2 * page;
        let address = unsafe {
            mmap(std::ptr::null_mut(), bytes, PROT_NONE, MAP_PRIVATE_ANONYMOUS, -1, 0)
        };
        if address as isize == -1 {
            return Err(io::Error::last_os_error());
        }
        let Some(mapping) = NonNull::new(address.cast::<u8>()) else {
            unsafe { munmap(address, bytes) };
            return Err(io::Error::new(io::ErrorKind::Unsupported, "null stack address"));
        };
        let stack = Self { mapping, bytes, page };
        if unsafe { mprotect(mapping.as_ptr().add(page).cast(), usable, PROT_READ_WRITE) } != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(stack)
    }

    fn top(&self) -> *mut usize {
        // The last page is the upper guard. The writable slice ends there.
        unsafe { self.mapping.as_ptr().add(self.bytes - self.page).cast() }
    }
}

impl Drop for Stack {
    fn drop(&mut self) {
        unsafe { munmap(self.mapping.as_ptr().cast(), self.bytes) };
    }
}

#[derive(Default)]
#[repr(C)]
pub(super) struct Context {
    rsp: usize,
    rbx: usize,
    rbp: usize,
    r12: usize,
    r13: usize,
    r14: usize,
    r15: usize,
    mxcsr: u32,
    x87: u16,
}

impl Context {
    /// The caller retains the stack and argument until the context is finished.
    pub(super) unsafe fn start(
        stack: &Stack,
        entry: unsafe extern "C" fn(*mut c_void) -> !,
        argument: *mut c_void,
    ) -> Self {
        let mut context = Self::default();
        let top = stack.top();
        let rsp = unsafe { top.sub(2) };
        unsafe {
            rsp.write(__llmlang_fiber_bootstrap as *const () as usize);
            // A bootstrap must terminate by switching off this stack.
            rsp.add(1).write(0);
            std::arch::asm!(
                "stmxcsr [{mxcsr}]",
                "fnstcw [{x87}]",
                mxcsr = in(reg) &mut context.mxcsr,
                x87 = in(reg) &mut context.x87,
                options(nostack, preserves_flags),
            );
        }
        context.rsp = rsp as usize;
        context.r12 = argument as usize;
        context.r13 = entry as usize;
        context
    }
}

extern "C" {
    fn __llmlang_fiber_bootstrap();
    pub(super) fn __llmlang_fiber_switch(from: *mut Context, to: *const Context);
}

std::arch::global_asm!(
    ".hidden __llmlang_fiber_switch",
    ".global __llmlang_fiber_switch",
    ".type __llmlang_fiber_switch,@function",
    "__llmlang_fiber_switch:",
    "mov [rdi + {rsp}], rsp",
    "mov [rdi + {rbx}], rbx",
    "mov [rdi + {rbp}], rbp",
    "mov [rdi + {r12}], r12",
    "mov [rdi + {r13}], r13",
    "mov [rdi + {r14}], r14",
    "mov [rdi + {r15}], r15",
    "stmxcsr [rdi + {mxcsr}]",
    "fnstcw [rdi + {x87}]",
    "mov rbx, [rsi + {rbx}]",
    "mov rbp, [rsi + {rbp}]",
    "mov r12, [rsi + {r12}]",
    "mov r13, [rsi + {r13}]",
    "mov r14, [rsi + {r14}]",
    "mov r15, [rsi + {r15}]",
    "ldmxcsr [rsi + {mxcsr}]",
    "fldcw [rsi + {x87}]",
    "mov rsp, [rsi + {rsp}]",
    "ret",
    ".size __llmlang_fiber_switch, .-__llmlang_fiber_switch",
    ".hidden __llmlang_fiber_bootstrap",
    ".global __llmlang_fiber_bootstrap",
    ".type __llmlang_fiber_bootstrap,@function",
    "__llmlang_fiber_bootstrap:",
    "mov rdi, r12",
    "jmp r13",
    ".size __llmlang_fiber_bootstrap, .-__llmlang_fiber_bootstrap",
    rsp = const std::mem::offset_of!(Context, rsp),
    rbx = const std::mem::offset_of!(Context, rbx),
    rbp = const std::mem::offset_of!(Context, rbp),
    r12 = const std::mem::offset_of!(Context, r12),
    r13 = const std::mem::offset_of!(Context, r13),
    r14 = const std::mem::offset_of!(Context, r14),
    r15 = const std::mem::offset_of!(Context, r15),
    mxcsr = const std::mem::offset_of!(Context, mxcsr),
    x87 = const std::mem::offset_of!(Context, x87),
);

#[cfg(test)]
mod tests {
    use super::*;
    use std::{os::unix::process::ExitStatusExt, process::Command};

    #[derive(Default)]
    struct Probe {
        scheduler: Context,
        fiber: Context,
        events: Vec<usize>,
        entry_alignment: usize,
        deepest: Vec<usize>,
    }

    std::arch::global_asm!(
        ".type __llmlang_fiber_test_entry,@function",
        "__llmlang_fiber_test_entry:",
        "mov rsi, rsp",
        "and esi, 15",
        "jmp {entry}",
        entry = sym entry,
    );

    extern "C" {
        fn __llmlang_fiber_test_entry(argument: *mut c_void) -> !;
    }

    fn mxcsr() -> u32 {
        let mut word = 0u32;
        unsafe {
            std::arch::asm!("stmxcsr [{}]", in(reg) &mut word, options(nostack, preserves_flags));
        }
        word
    }

    fn x87_control() -> u16 {
        let mut word = 0u16;
        unsafe {
            std::arch::asm!("fnstcw [{}]", in(reg) &mut word, options(nostack, preserves_flags));
        }
        word
    }

    unsafe fn park(probe: *mut Probe) {
        unsafe {
            __llmlang_fiber_switch(&raw mut (*probe).fiber, &raw const (*probe).scheduler);
        }
    }

    struct FrameValue {
        probe: *mut Probe,
        values: [usize; 3],
    }

    impl Drop for FrameValue {
        fn drop(&mut self) {
            unsafe {
                (*self.probe).events.push(std::hint::black_box(self.values)[2] + 10);
            }
        }
    }

    #[inline(never)]
    fn visit(probe: *mut Probe, depth: usize) {
        let frame = FrameValue { probe, values: [depth, depth + 1, depth + 2] };
        std::hint::black_box(&frame.values);
        unsafe {
            (*probe).events.push(depth);
            if depth == 0 {
                let identify = || std::hint::black_box(frame.values.as_ptr()) as usize;
                (*probe).deepest.push(identify());
                park(probe);
                (*probe).deepest.push(identify());
            } else {
                visit(probe, depth - 1);
            }
        }
    }

    extern "C" fn entry(argument: *mut c_void, alignment: usize) -> ! {
        let probe = argument.cast::<Probe>();
        unsafe { (*probe).entry_alignment = alignment };
        let rounding = (mxcsr() & !0x6000) | 0x4000;
        let x87_rounding = (x87_control() & !0x0c00) | 0x0800;
        unsafe {
            std::arch::asm!("ldmxcsr [{}]", in(reg) &rounding, options(nostack, preserves_flags));
            std::arch::asm!("fldcw [{}]", in(reg) &x87_rounding, options(nostack, preserves_flags));
        }
        visit(probe, 3);
        assert_eq!(mxcsr() & 0x6000, 0x4000);
        assert_eq!(x87_control() & 0x0c00, 0x0800);
        unsafe { park(probe) };
        std::process::abort()
    }

    #[test]
    fn resumes_at_depth_with_frames_and_float_control_intact() {
        let stack = Stack::allocate().unwrap();
        let mut probe = Probe::default();
        let address = &raw mut probe;
        probe.fiber = unsafe { Context::start(&stack, __llmlang_fiber_test_entry, address.cast()) };
        let caller_mxcsr = mxcsr();
        let caller_x87 = x87_control();
        unsafe { __llmlang_fiber_switch(&raw mut probe.scheduler, &raw const probe.fiber) };
        assert_eq!(probe.events, [3, 2, 1, 0]);
        assert_eq!(probe.entry_alignment, 8);
        assert_eq!(mxcsr(), caller_mxcsr);
        assert_eq!(x87_control(), caller_x87);
        unsafe { __llmlang_fiber_switch(&raw mut probe.scheduler, &raw const probe.fiber) };
        assert_eq!(probe.events, [3, 2, 1, 0, 12, 13, 14, 15]);
        let [before, after] = probe.deepest.as_slice() else { panic!("expected both execution intervals") };
        assert_eq!(before, after);
        assert_eq!(mxcsr(), caller_mxcsr);
        assert_eq!(x87_control(), caller_x87);
    }

    #[test]
    fn stack_has_guard_pages_at_both_ends() {
        let stack = Stack::allocate().unwrap();
        let maps = std::fs::read_to_string("/proc/self/maps").unwrap();
        let permissions = |address: usize| {
            maps.lines().find_map(|line| {
                let mut fields = line.split_whitespace();
                let (low, high) = fields.next()?.split_once('-')?;
                let low = usize::from_str_radix(low, 16).ok()?;
                let high = usize::from_str_radix(high, 16).ok()?;
                (low..high).contains(&address).then(|| fields.next()).flatten()
            }).unwrap()
        };
        let bottom = stack.mapping.as_ptr() as usize;
        let top = stack.top() as usize;
        assert_eq!(permissions(bottom), "---p");
        assert_eq!(permissions(bottom + stack.page), "rw-p");
        assert_eq!(permissions(top - 1), "rw-p");
        assert_eq!(permissions(top), "---p");
    }

    #[inline(never)]
    fn exhaust_stack(depth: usize) -> usize {
        let frame = [depth; 512];
        std::hint::black_box(&frame);
        if depth == 0 {
            return frame[0];
        }
        exhaust_stack(depth - 1) + std::hint::black_box(frame)[511]
    }

    extern "C" fn overflow(_: *mut c_void) -> ! {
        let _ = exhaust_stack(std::hint::black_box(512));
        std::process::exit(0)
    }

    #[test]
    fn overflowing_stack_hits_guard() {
        const CHILD: &str = "LLMLANG_TEST_FIBER_OVERFLOW";
        if std::env::var_os(CHILD).is_some() {
            let stack = Stack::allocate().unwrap();
            let mut caller = Context::default();
            let fiber = unsafe { Context::start(&stack, overflow, std::ptr::null_mut()) };
            unsafe { __llmlang_fiber_switch(&mut caller, &fiber) };
            unreachable!();
        }
        let status = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "native_fiber_stack::tests::overflowing_stack_hits_guard"])
            .env(CHILD, "1")
            .current_dir(std::env::temp_dir())
            .output()
            .unwrap()
            .status;
        assert_eq!(status.signal(), Some(11), "fiber overflow returned {status}");
    }
}
