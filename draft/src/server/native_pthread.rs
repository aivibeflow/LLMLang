// Hosted C adapters share the owned-thread substrate with LLMLang threads.

mod __llmlang_pthread {
    use super::__llmlang_host_thread::{spawn, HostedThread, ThreadJoinError};
    use core::ffi::c_void;
    use std::collections::BTreeMap;
    use std::sync::{
        atomic::{AtomicU64, Ordering},
        Mutex,
    };

    const ESRCH: i32 = 3;
    const EAGAIN: i32 = 11;
    const EINVAL: i32 = 22;
    const EDEADLK: i32 = 35;
    const ENOTSUP: i32 = 95;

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

    pub unsafe fn thread_pthread_create(
        output: *mut u64,
        attributes: *const c_void,
        entry: Option<CEntry>,
        context: *mut c_void,
    ) -> i32 {
        let _host_errno = HostErrno::preserve();
        let Some(entry) = entry else { return EINVAL };
        if output.is_null() {
            return EINVAL;
        }
        if !attributes.is_null() {
            return ENOTSUP;
        }
        let Ok(id) =
            NEXT_THREAD.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
        else {
            return EAGAIN;
        };
        let context = TransferPointer(context);
        let handle = match spawn(move || TransferPointer(unsafe { entry(context.into_raw()) })) {
            Ok(handle) => handle,
            Err(error) => return error.os_code.unwrap_or(EAGAIN),
        };
        THREADS.lock().unwrap().insert(id, handle);
        unsafe { output.write(id) };
        0
    }

    pub unsafe fn thread_pthread_join(id: u64, output: *mut *mut c_void) -> i32 {
        let _host_errno = HostErrno::preserve();
        let handle = {
            let mut threads = THREADS.lock().unwrap();
            let Some(handle) = threads.get(&id) else {
                return ESRCH;
            };
            if handle.is_current() {
                return EDEADLK;
            }
            threads.remove(&id).unwrap()
        };
        let result = match handle.wait() {
            Ok(value) => value,
            Err(ThreadJoinError::SelfJoin) => return EDEADLK,
            Err(ThreadJoinError::Panicked) => return EINVAL,
        };
        if !output.is_null() {
            unsafe { output.write(result.into_raw()) };
        }
        0
    }
}
