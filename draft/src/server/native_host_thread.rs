// Hosted native thread runtime for the Linux x86-64 edition.

mod __llmlang_host_thread {
    use std::cell::Cell;
    use std::thread::{self, Builder, JoinHandle};

    pub struct HostedThread<T>(JoinHandle<T>);

    pub type ThreadI64 = HostedThread<i64>;

    impl<T> HostedThread<T> {
        pub(super) fn is_current(&self) -> bool {
            self.0.thread().id() == thread::current().id()
        }

        pub(super) fn wait(self) -> Result<T, ThreadJoinError> {
            if self.is_current() {
                return Err(ThreadJoinError::SelfJoin);
            }
            // Joining observes the result only after hosted thread exit and TLS cleanup.
            self.0.join().map_err(|_| ThreadJoinError::Panicked)
        }
    }

    #[derive(Debug, Eq, PartialEq)]
    pub struct ThreadSpawnError {
        pub os_code: Option<i32>,
    }

    impl From<std::io::Error> for ThreadSpawnError {
        fn from(error: std::io::Error) -> Self {
            Self {
                os_code: error.raw_os_error(),
            }
        }
    }

    #[derive(Debug, Eq, PartialEq)]
    pub enum ThreadJoinError {
        SelfJoin,
        Panicked,
    }

    #[derive(Debug, Eq, PartialEq)]
    pub enum ScopedThreadError {
        Start(ThreadSpawnError),
        Panicked,
    }

    #[derive(Debug, Eq, PartialEq)]
    pub enum ThreadLocalError {
        Initializing,
        Unavailable,
    }

    pub(super) fn spawn<T: Send + 'static>(
        entry: impl FnOnce() -> T + Send + 'static,
    ) -> Result<HostedThread<T>, ThreadSpawnError> {
        Builder::new().spawn(entry).map(HostedThread).map_err(ThreadSpawnError::from)
    }

    pub fn thread_spawn_i64(
        entry: impl FnOnce() -> i64 + Send + 'static,
    ) -> Result<ThreadI64, ThreadSpawnError> {
        spawn(entry)
    }

    pub fn thread_join_i64(handle: ThreadI64) -> Result<i64, ThreadJoinError> {
        handle.wait()
    }

    pub fn thread_run_scoped_i64(
        entry: impl FnOnce() -> i64 + Send,
        parent: impl FnOnce(),
    ) -> Result<i64, ScopedThreadError> {
        thread::scope(|scope| {
            let worker = Builder::new()
                .spawn_scoped(scope, entry)
                .map_err(|error| ScopedThreadError::Start(error.into()))?;
            parent();
            worker.join().map_err(|_| ScopedThreadError::Panicked)
        })
    }

    struct LocalI64 {
        initializing: Cell<bool>,
        value: std::cell::OnceCell<i64>,
    }

    impl Drop for LocalI64 {
        fn drop(&mut self) {
            // Register scalar slots for TLS destruction so later exit callbacks
            // see an unavailable slot instead of initializing it again.
            self.value = std::cell::OnceCell::new();
        }
    }

    struct Reset<'a>(&'a Cell<bool>);

    impl Drop for Reset<'_> {
        fn drop(&mut self) {
            self.0.set(false);
        }
    }

    thread_local! {
        static SLOT: LocalI64 = const {
            LocalI64 { initializing: Cell::new(false), value: std::cell::OnceCell::new() }
        };
    }

    pub fn thread_local_with_i64(
        initialize: impl FnOnce() -> i64,
        callback: impl FnOnce(&i64) -> i64,
    ) -> Result<i64, ThreadLocalError> {
        SLOT.try_with(|local| {
            if local.initializing.get() {
                return Err(ThreadLocalError::Initializing);
            }
            let value = local.value.get_or_init(|| {
                local.initializing.set(true);
                let _reset = Reset(&local.initializing);
                initialize()
            });
            Ok(callback(value))
        })
        .map_err(|_| ThreadLocalError::Unavailable)?
    }
}
