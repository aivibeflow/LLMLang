// Hosted C adapters share the owned-thread substrate with LLMLang threads.

mod __llmlang_pthread {
    use super::__llmlang_host_thread::{spawn, HostedThread, ThreadJoinError};
    use core::ffi::c_void;
    use std::collections::BTreeMap;
    use std::sync::{
        atomic::{AtomicU64, Ordering},
        Mutex,
    };

    type CEntry = unsafe extern "C" fn(*mut c_void) -> *mut c_void;

    extern "C" {
        fn __errno_location() -> *mut i32;
    }

    struct HostErrno {
        slot: *mut i32,
        saved: i32,
    }

    impl HostErrno {
        fn preserve() -> Self {
            // These synchronous adapters stay on the calling OS thread.
            unsafe {
                let slot = __errno_location();
                Self { slot, saved: slot.read() }
            }
        }
    }

    impl Drop for HostErrno {
        fn drop(&mut self) {
            unsafe { self.slot.write(self.saved) };
        }
    }

    struct TransferPointer(*mut c_void);

    // The unsafe C boundary requires the context to remain valid on the worker
    // and the pointer result to remain valid for the receiving context.
    unsafe impl Send for TransferPointer {}

    impl TransferPointer {
        fn into_raw(self) -> *mut c_void {
            self.0
        }
    }

    static NEXT_THREAD: AtomicU64 = AtomicU64::new(1);
    static THREADS: Mutex<BTreeMap<u64, HostedThread<TransferPointer>>> = Mutex::new(BTreeMap::new());

    #[must_use]
    pub(super) struct StartedThread {
        id: u64,
        handle: HostedThread<TransferPointer>,
    }

    // The unsafe caller supplies a callback and context valid on the worker.
    // Allocate the ID first so exhaustion cannot leave an unregistered worker.
    pub(super) unsafe fn start_unregistered(
        entry: CEntry,
        context: *mut c_void,
    ) -> Result<StartedThread, Option<i32>> {
        let _host_errno = HostErrno::preserve();
        let id = NEXT_THREAD
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
            .map_err(|_| None)?;
        let context = TransferPointer(context);
        let handle = spawn(move || TransferPointer(unsafe { entry(context.into_raw()) }))
            .map_err(|error| error.os_code)?;
        Ok(StartedThread { id, handle })
    }

    pub(super) fn register_started(started: StartedThread) -> u64 {
        let _host_errno = HostErrno::preserve();
        THREADS.lock().unwrap().insert(started.id, started.handle);
        started.id
    }

    pub(super) enum JoinClaimError {
        Missing,
        SelfJoin,
    }

    pub(super) struct ClaimedThread {
        handle: HostedThread<TransferPointer>,
        same_thread: core::marker::PhantomData<std::rc::Rc<()>>,
    }

    // The caller must have the POSIX join authority for this registry ID.
    // The mutex covers classification and ownership transfer together.
    pub(super) unsafe fn claim_registered(id: u64) -> Result<ClaimedThread, JoinClaimError> {
        let _host_errno = HostErrno::preserve();
        let mut threads = THREADS.lock().unwrap();
        let handle = threads.get(&id).ok_or(JoinClaimError::Missing)?;
        if handle.is_current() {
            return Err(JoinClaimError::SelfJoin);
        }
        let handle = threads.remove(&id).expect("registry entry under the same lock");
        Ok(ClaimedThread { handle, same_thread: core::marker::PhantomData })
    }

    pub(super) fn wait_claimed(claim: ClaimedThread) -> Result<*mut c_void, ThreadJoinError> {
        let _host_errno = HostErrno::preserve();
        claim.handle.wait().map(TransferPointer::into_raw)
    }
}
