// Linux-only serial harness. Only the two compiled-in callbacks can be selected.
use __llmlang_pthread as provider;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};

static CLEANED: AtomicBool = AtomicBool::new(false);
struct Cleanup;
impl Drop for Cleanup {
    fn drop(&mut self) {
        CLEANED.store(true, SeqCst);
    }
}
thread_local! { static CLEANUP: Cleanup = const { Cleanup }; }
type Entry = unsafe extern "C" fn(*mut c_void) -> *mut c_void;

unsafe extern "C" fn update(p: *mut c_void) -> *mut c_void {
    CLEANUP.with(|_| ());
    unsafe { *p.cast::<u64>() += 1 };
    p
}
unsafe extern "C" fn wrong(_: *mut c_void) -> *mut c_void {
    std::ptr::null_mut()
}

// Keep the context allocated from before start until wait has observed exit.
// Neither a generation nor a pointer comparison establishes its lifetime.
fn round(previous: u64, present: bool, fail_start: bool) -> u64 {
    let mut context = Box::new(40_u64);
    let p = std::ptr::from_mut(&mut *context).cast::<c_void>();
    let entry: Entry = update;
    let id = entry as usize as u64;
    let address = p as usize as u64;
    let mut phase = 0;
    let mut exposed = u64::MAX;
    let mut output = std::ptr::null_mut();
    CLEANED.store(false, SeqCst);
    let valid = probe_create(true, true, false) == 0;
    assert!(!can_start(
        phase,
        valid,
        id,
        wrong as Entry as usize as u64,
        address,
        address
    )
    .unwrap());
    assert!(!can_start(phase, valid, id, id, address, 0).unwrap());
    assert!(can_start(phase, valid, id, id, address, address).unwrap());
    let started = match unsafe { provider::start_unregistered(entry, p) } {
        Ok(worker) => worker,
        Err(status) => {
            assert!(fail_start && status == Some(11));
            assert!(can_discard(phase, false, false).unwrap());
            assert!(!can_register(phase, false, false).unwrap());
            assert!(!probe_output(11, true));
            assert_eq!((exposed, *context), (u64::MAX, 40));
            assert!(!CLEANED.load(SeqCst));
            return previous;
        }
    };
    assert!(!fail_start);
    assert!(!can_discard(phase, true, false).unwrap());
    assert!(can_register(phase, true, false).unwrap());
    if present {
        // Exercise exit cleanup before publication as well as ordinary join.
        while !CLEANED.load(SeqCst) {
            std::thread::yield_now();
        }
    }
    let generation = provider::register_started(started);
    phase = 1;
    assert!(!can_register(phase, true, true).unwrap());
    assert!(can_expose(phase, true, generation, previous).unwrap());
    assert!(!can_expose(phase, true, previous, generation).unwrap());
    if probe_output(0, true) {
        exposed = generation;
    }
    assert!(!can_claim(phase, true, false, generation, previous).unwrap());
    assert!(!can_claim(phase, true, true, generation, exposed).unwrap());
    assert!(can_claim(phase, true, false, generation, exposed).unwrap());
    let claim = unsafe { provider::claim_registered(exposed) }.ok().unwrap();
    phase = 2;
    assert!(!can_claim(phase, true, false, generation, exposed).unwrap());
    assert!(matches!(
        unsafe { provider::claim_registered(exposed) },
        Err(provider::JoinClaimError::Missing)
    ));
    assert_eq!(probe_join(false), 3);
    assert_eq!(probe_join(true), 35);
    for (cancel, timeout, exit, cleanup) in [
        (true, false, true, true),
        (false, true, true, true),
        (false, false, false, true),
        (false, false, true, false),
    ] {
        assert!(!can_finish(phase, generation, exposed, cancel, timeout, exit, cleanup).unwrap());
    }
    assert!(!can_discard(phase, true, false).unwrap());
    assert!(!can_publish(phase, true, true, generation, exposed).unwrap());
    let waited = provider::wait_claimed(claim);
    assert!(can_finish(
        phase,
        generation,
        exposed,
        false,
        false,
        waited.is_ok(),
        CLEANED.load(SeqCst)
    )
    .unwrap());
    phase = 3;
    assert!(!can_finish(phase, generation, exposed, false, false, true, true).unwrap());
    assert!(!can_publish(phase, true, false, generation, exposed).unwrap());
    assert!(!can_publish(phase, true, true, generation, previous).unwrap());
    let write = can_publish(phase, present, waited.is_ok(), generation, exposed).unwrap();
    assert_eq!(write, probe_output(0, present));
    if write {
        output = waited.unwrap();
    }
    assert_eq!(output, if present { p } else { std::ptr::null_mut() });
    assert_eq!(*context, 41);
    generation
}

fn main() {
    if std::env::args().len() > 1 {
        assert_eq!(round(0, true, true), 0);
    } else {
        let first = round(0, true, false);
        assert!(round(first, false, false) > first);
    }
}
