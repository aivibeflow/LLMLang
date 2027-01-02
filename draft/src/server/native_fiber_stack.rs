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
    fn clock_gettime(clock: i32, time: *mut CpuTimespec) -> i32;
    fn clock_getres(clock: i32, time: *mut CpuTimespec) -> i32;
    fn getpagesize() -> i32;
    fn mmap(address: *mut c_void, len: usize, prot: i32, flags: i32, fd: i32, offset: i64)
        -> *mut c_void;
    fn mprotect(address: *mut c_void, len: usize, prot: i32) -> i32;
    fn munmap(address: *mut c_void, len: usize) -> i32;
    fn syscall(number: isize, ...) -> isize;
}

// Linux x86-64 uses two signed 64-bit fields in the native timespec.
#[repr(C)]
#[derive(Default)]
struct CpuTimespec {
    seconds: i64,
    nanoseconds: i64,
}

const CLOCK_THREAD_CPUTIME_ID: i32 = 3;
const NANOSECONDS_PER_SECOND: u64 = 1_000_000_000;

fn thread_cpu_ns(
    read: unsafe extern "C" fn(i32, *mut CpuTimespec) -> i32,
) -> Option<u64> {
    let mut time = CpuTimespec::default();
    if unsafe { read(CLOCK_THREAD_CPUTIME_ID, &mut time) } != 0 {
        return None;
    }
    let nanos = u64::try_from(time.nanoseconds).ok()?;
    if nanos >= NANOSECONDS_PER_SECOND {
        return None;
    }
    u64::try_from(time.seconds).ok()?
        .checked_mul(NANOSECONDS_PER_SECOND)?
        .checked_add(nanos)
}

pub(super) fn thread_cpu_time_ns() -> Option<u64> {
    thread_cpu_ns(clock_gettime)
}

pub(super) fn thread_cpu_resolution_ns() -> Option<std::num::NonZeroU64> {
    std::num::NonZeroU64::new(thread_cpu_ns(clock_getres)?)
}

pub(super) struct Stack {
    mapping: NonNull<u8>,
    bytes: usize,
    page: usize,
}

fn validate_shadow_stack_status(status: io::Result<usize>) -> io::Result<()> {
    match status {
        Ok(0) => Ok(()),
        Ok(_) => Err(io::Error::new(io::ErrorKind::Unsupported, "active x86 shadow stack")),
        // Old kernels report EINVAL or ENOSYS for this status operation.
        Err(error) if matches!(error.raw_os_error(), Some(22 | 38)) => Ok(()),
        Err(error) => Err(error),
    }
}

impl Stack {
    pub(super) fn check_target() -> io::Result<()> {
        let mut features = 0usize;
        // A live hardware shadow stack cannot follow this backend's ret switch.
        let status = unsafe { syscall(SYS_ARCH_PRCTL, ARCH_SHSTK_STATUS, &mut features) };
        validate_shadow_stack_status(if status == 0 { Ok(features) } else { Err(io::Error::last_os_error()) })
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
    use std::{cell::{Cell, UnsafeCell}, os::unix::process::ExitStatusExt, process::Command, sync::mpsc, thread};

    thread_local! {
        static WORKER_MARKER: Cell<usize> = const { Cell::new(0) };
    }

    const SOURCE_ROUNDING: u16 = 1;
    const FIBER_ROUNDING: u16 = 2;
    const DESTINATION_ROUNDING: u16 = 3;

    #[derive(Debug, Eq, PartialEq)]
    struct Observation {
        tid: isize,
        marker: usize,
        frame_address: usize,
        rounding: (u16, u16),
    }

    #[derive(Default)]
    struct Probe {
        scheduler: Context,
        fiber: Context,
        events: Vec<usize>,
        entry_alignment: usize,
        deepest: Vec<Observation>,
        drop_workers: Vec<isize>,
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

    fn rounding() -> (u16, u16) {
        (((mxcsr() >> 13) & 3) as u16, (x87_control() >> 10) & 3)
    }

    #[inline(always)]
    fn write_control(mxcsr: u32, x87: u16) {
        unsafe {
            std::arch::asm!(
                "ldmxcsr [{mxcsr}]",
                "fldcw [{x87}]",
                mxcsr = in(reg) &mxcsr,
                x87 = in(reg) &x87,
                options(nostack, preserves_flags),
            );
        }
    }

    #[inline(always)]
    fn set_rounding(mode: u16) {
        write_control(
            (mxcsr() & !0x6000) | (u32::from(mode) << 13),
            (x87_control() & !0x0c00) | (mode << 10),
        );
    }

    struct RestoreControl(u32, u16);

    impl Drop for RestoreControl {
        #[inline(always)]
        fn drop(&mut self) {
            write_control(self.0, self.1);
        }
    }

    fn gettid() -> isize {
        const SYS_GETTID: isize = 186;
        unsafe { syscall(SYS_GETTID) }
    }

    #[inline(never)]
    fn observe_frame(frame: &[usize; 3]) -> Observation {
        Observation {
            tid: gettid(),
            marker: WORKER_MARKER.get(),
            frame_address: std::hint::black_box(frame.as_ptr()) as usize,
            rounding: rounding(),
        }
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
                (*self.probe).drop_workers.push(gettid());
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
                (*probe).deepest.push(observe_frame(&frame.values));
                park(probe);
                (*probe).deepest.push(observe_frame(&frame.values));
            } else {
                visit(probe, depth - 1);
            }
        }
    }

    extern "C" fn entry(argument: *mut c_void, alignment: usize) -> ! {
        let probe = argument.cast::<Probe>();
        unsafe { (*probe).entry_alignment = alignment };
        set_rounding(FIBER_ROUNDING);
        visit(probe, 3);
        assert_eq!(rounding(), (FIBER_ROUNDING, FIBER_ROUNDING));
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

    fn resume_on_admitted_worker(
        probe: Box<UnsafeCell<Probe>>, check_worker: fn() -> io::Result<()>,
    ) -> (Box<UnsafeCell<Probe>>, io::Result<isize>) {
        let (send_check, receive_check) = mpsc::sync_channel(0);
        let (send_probe, receive_probe) = mpsc::sync_channel::<Box<UnsafeCell<Probe>>>(0);
        let worker = thread::spawn(move || {
            let check = check_worker();
            let supported = check.is_ok();
            send_check.send(check).unwrap();
            if !supported {
                return None;
            }

            let probe = receive_probe.recv().unwrap();
            WORKER_MARKER.set(29);
            let _restore = RestoreControl(mxcsr(), x87_control());
            set_rounding(DESTINATION_ROUNDING);
            assert_eq!(rounding(), (DESTINATION_ROUNDING, DESTINATION_ROUNDING));
            let caller_mxcsr = mxcsr();
            let caller_x87 = x87_control();
            let state = probe.get();
            unsafe { __llmlang_fiber_switch(&raw mut (*state).scheduler, &raw const (*state).fiber) };
            assert_eq!(mxcsr(), caller_mxcsr);
            assert_eq!(x87_control(), caller_x87);
            Some((probe, gettid()))
        });
        if let Err(error) = receive_check.recv().unwrap() {
            assert!(worker.join().unwrap().is_none());
            return (probe, Err(error));
        }
        // The source is off the fiber stack and transfers the only owner of the
        // saved context after the destination has checked its own thread.
        send_probe.send(probe).unwrap();
        let (probe, worker) = worker.join().unwrap().unwrap();
        (probe, Ok(worker))
    }

    fn parked_probe(stack: &Stack) -> Box<UnsafeCell<Probe>> {
        WORKER_MARKER.set(17);
        let probe = Box::new(UnsafeCell::new(Probe::default()));
        let state = probe.get();
        unsafe {
            (*state).fiber = Context::start(stack, __llmlang_fiber_test_entry, state.cast());
            __llmlang_fiber_switch(&raw mut (*state).scheduler, &raw const (*state).fiber);
            assert_eq!((*state).events, [3, 2, 1, 0]);
            assert!((*state).drop_workers.is_empty());
        }
        probe
    }

    #[test]
    fn suspended_stack_resumes_at_same_address_on_the_admitted_os_thread() {
        let stack = Stack::allocate().unwrap();
        let _restore = RestoreControl(mxcsr(), x87_control());
        set_rounding(SOURCE_ROUNDING);
        assert_eq!(rounding(), (SOURCE_ROUNDING, SOURCE_ROUNDING));
        let caller_control = (mxcsr(), x87_control());
        let source_tid = gettid();
        let parked = parked_probe(&stack);
        assert_eq!((mxcsr(), x87_control()), caller_control);
        let (probe, destination) = resume_on_admitted_worker(parked, Stack::check_target);
        let destination_tid = destination.unwrap();
        let probe = probe.into_inner();
        let [first, second] = probe.deepest.as_slice() else { panic!("expected a park and resume") };
        assert!(source_tid > 0 && destination_tid > 0);
        assert_ne!(source_tid, destination_tid);
        assert_eq!((first.tid, second.tid), (source_tid, destination_tid));
        assert_eq!((first.marker, second.marker), (17, 29));
        assert_eq!(first.frame_address, second.frame_address);
        assert_eq!(first.rounding, (FIBER_ROUNDING, FIBER_ROUNDING));
        assert_eq!(second.rounding, first.rounding);
        assert_eq!(probe.events, [3, 2, 1, 0, 12, 13, 14, 15]);
        assert_eq!(probe.drop_workers, [destination_tid; 4]);
        assert_eq!(WORKER_MARKER.get(), 17);
        assert_eq!((mxcsr(), x87_control()), caller_control);
    }

    #[test]
    fn incompatible_worker_does_not_take_the_suspended_context() {
        let stack = Stack::allocate().unwrap();
        let _restore = RestoreControl(mxcsr(), x87_control());
        set_rounding(SOURCE_ROUNDING);
        assert_eq!(rounding(), (SOURCE_ROUNDING, SOURCE_ROUNDING));
        let caller_control = (mxcsr(), x87_control());
        let source_tid = gettid();
        let (probe, refusal) = resume_on_admitted_worker(parked_probe(&stack), || validate_shadow_stack_status(Ok(1)));
        let error = refusal.unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::Unsupported);
        assert_eq!(error.to_string(), "active x86 shadow stack");
        assert_eq!((mxcsr(), x87_control()), caller_control);
        let state = probe.get();
        unsafe {
            assert_eq!((*state).events, [3, 2, 1, 0]);
            assert!((*state).drop_workers.is_empty());
            __llmlang_fiber_switch(&raw mut (*state).scheduler, &raw const (*state).fiber);
        }
        let probe = probe.into_inner();
        let [first, second] = probe.deepest.as_slice() else { panic!("expected a park and resume") };
        assert_eq!(first, second);
        assert_eq!(first.tid, source_tid);
        assert_eq!(first.rounding, (FIBER_ROUNDING, FIBER_ROUNDING));
        assert_eq!(probe.events, [3, 2, 1, 0, 12, 13, 14, 15]);
        assert_eq!(probe.drop_workers, [source_tid; 4]);
        assert_eq!((mxcsr(), x87_control()), caller_control);
    }

    #[test]
    fn shadow_stack_check_refuses_an_unexpected_kernel_error() {
        assert!(validate_shadow_stack_status(Ok(0)).is_ok());
        for error in [22, 38] {
            assert!(validate_shadow_stack_status(Err(io::Error::from_raw_os_error(error))).is_ok());
        }
        let denied = validate_shadow_stack_status(Err(io::Error::from_raw_os_error(1))).unwrap_err();
        assert_eq!(denied.raw_os_error(), Some(1));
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
