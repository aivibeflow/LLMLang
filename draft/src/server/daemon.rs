//! Unix-socket daemon transport for the MCP server.
//!
//! The socket transport serves the same line-delimited JSON-RPC 2.0 protocol
//! as the stdio transport: one message per line, no framing changes. One
//! server process listens on a Unix domain socket; every accepted connection
//! becomes an independent MCP session with its own `initialize` handshake,
//! and all sessions share the single in-memory [`Server`] state behind one
//! global mutex, which keeps the request semantics serialized.
//!
//! Lifecycle contract:
//! - `--socket <absolute-path>` serves the MCP protocol on that socket in the
//!   foreground. The caller owns the process lifetime (`nohup`, `systemd`, a
//!   shell job). `SIGTERM`/`SIGINT` stop the server cleanly: the listener
//!   closes, active connections are served until they disconnect or a grace
//!   deadline passes, and the socket file and pidfile are removed.
//! - `--daemon` (only together with `--socket`) detaches: the process
//!   re-executes itself in a detached child, the child writes a pidfile at
//!   `<socket-path>.pid` and appends its diagnostics to
//!   `<socket-path>.log`, and the original parent exits successfully once the
//!   socket accepts connections. A failed startup is reported loudly by the
//!   parent with a nonzero exit status.
//! - Privacy discipline follows the state-directory rules: the socket file is
//!   created with mode `0600`, the pidfile with mode `0600`, and the state
//!   directory must stay owner-private (`0700`).
//! - Exactly one server may hold a state directory. `Server::open` fails
//!   closed with `Conflict` when the directory lock is held elsewhere; a live
//!   socket file at the requested path also makes startup refuse loudly. A
//!   dead socket file (nothing accepts connections) and its stale pidfile are
//!   removed at startup before binding.
//!
//! The MCP supervisor does not manage socket daemons in this release:
//! `upgrade_server` keeps controlling stdio children only. Documented in
//! `draft/docs/server.md` ("Run the server as a daemon").

use std::fs::{self, Permissions};
use std::io::{BufRead, Write};
use std::os::unix::fs::FileTypeExt;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::io::AsRawFd;
use std::os::unix::net::{UnixListener, UnixStream};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::{Adapter, Server};

/// Environment marker that distinguishes the detached child of `--daemon`
/// from the original foreground invocation.
pub(crate) const DAEMON_CHILD_ENV: &str = "LLMLANG_SERVER_DAEMON_CHILD";

/// How long the `--daemon` parent waits for the detached child to publish a
/// working socket before giving up and killing it.
const DETACH_TIMEOUT: Duration = Duration::from_secs(60);

/// How long a shutdown waits for active connections to finish their in-flight
/// requests before the process exits anyway.
const SHUTDOWN_GRACE: Duration = Duration::from_secs(30);

/// Idle pause between nonblocking accept attempts; bounds shutdown latency
/// and keeps the idle accept loop to about twenty wakeups per second.
const ACCEPT_POLL: Duration = Duration::from_millis(50);

/// The shutdown request, recorded by the signal handler and observed by the
/// accept loop. The handler body is a single atomic store, so it stays
/// async-signal-safe.
static SHUTDOWN: AtomicBool = AtomicBool::new(false);

/// Number of accepted connections whose serving thread has not finished.
static ACTIVE_CONNECTIONS: AtomicUsize = AtomicUsize::new(0);

/// Everything the socket transport needs. `daemonize` is true only when the
/// user passed `--daemon` together with `--socket`.
pub(crate) struct DaemonConfig {
    pub state_dir: PathBuf,
    pub python: String,
    pub backend: PathBuf,
    pub socket: PathBuf,
    pub daemonize: bool,
}

/// Run the socket transport.
///
/// Values: returns `Ok(())` only after a clean shutdown (signal or listener
/// end). Errors: every refusal (live socket file, unusable socket path, state
/// directory in use, failed bind, failed detach) is a loud `Err(String)` that
/// `main` prints to stderr before a nonzero exit.
///
/// Pitfalls: `--daemon` re-executes the current executable, so a deleted or
/// replaced binary between parent and child start changes what actually runs.
/// Unix socket paths are limited by `sockaddr_un` (`sun_path`, typically 108
/// bytes); longer paths fail at bind time with a loud error.
pub(crate) fn run(config: DaemonConfig) -> Result<(), String> {
    if config.daemonize && std::env::var_os(DAEMON_CHILD_ENV).is_none() {
        return spawn_detached(&config);
    }
    if config.daemonize {
        let log = log_path(&config.socket);
        redirect_output(&log)?;
        loud(&format!(
            "detached daemon starting (pid {}); diagnostics append to {}",
            std::process::id(),
            log.display()
        ));
    }
    serve(config)
}

/// Parent side of `--daemon`: spawn a detached child running this same
/// executable with the same flags plus [`DAEMON_CHILD_ENV`], then wait until
/// the socket accepts connections.
///
/// Values: `Ok(())` once the socket is connectable; the parent then exits
/// successfully and the child keeps serving. Errors: child exit before
/// readiness, spawn failure, or [`DETACH_TIMEOUT`] elapsing (the child is
/// killed first) are loud `Err(String)`s.
///
/// Pitfalls: readiness is detected by connecting to the socket, which leaves
/// one short-lived probe connection in the daemon log; this is expected and
/// harmless. The child starts in its own process group, but it stays in the
/// parent's session; fully session-detached supervision should use `systemd`.
fn spawn_detached(config: &DaemonConfig) -> Result<(), String> {
    let executable = std::env::current_exe().map_err(|error| {
        format!("cannot locate the server executable for --daemon: {error}")
    })?;
    let mut child = std::process::Command::new(executable)
        .arg("--state-dir")
        .arg(&config.state_dir)
        .arg("--python")
        .arg(&config.python)
        .arg("--backend")
        .arg(&config.backend)
        .arg("--socket")
        .arg(&config.socket)
        .arg("--daemon")
        .env(DAEMON_CHILD_ENV, "1")
        .stdin(std::process::Stdio::null())
        // Detach from the launching terminal's job control; the child also
        // redirects its own output to the log file before serving.
        .process_group(0)
        .spawn()
        .map_err(|error| format!("cannot start the detached daemon: {error}"))?;
    let pid = child.id();
    let deadline = Instant::now() + DETACH_TIMEOUT;
    loop {
        // Readiness is a successful connect; the probe session is harmless.
        if let Ok(probe) = UnixStream::connect(&config.socket) {
            drop(probe);
            loud(&format!(
                "daemon is ready: socket {} (pid {pid}); diagnostics append to {}",
                config.socket.display(),
                log_path(&config.socket).display()
            ));
            return Ok(());
        }
        if let Some(status) = child
            .try_wait()
            .map_err(|error| format!("cannot watch the detached daemon: {error}"))?
        {
            return Err(format!(
                "the daemon exited before the socket was ready (status {status}); see {} for its diagnostics",
                log_path(&config.socket).display()
            ));
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!(
                "the daemon did not publish socket {} within {}s; see {} for its diagnostics",
                config.socket.display(),
                DETACH_TIMEOUT.as_secs(),
                log_path(&config.socket).display()
            ));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Child/foreground serving loop.
///
/// Startup order is deliberate and fail-closed: install the shutdown handlers
/// first; open the state (the exclusive state-directory lock rejects any
/// second server loudly) before touching the socket path; refuse a live
/// socket file; remove a dead socket file and its stale pidfile; bind with
/// mode `0600`; write the pidfile; announce readiness; accept connections.
///
/// Values: returns `Ok(())` after a clean `SIGTERM`/`SIGINT` shutdown or when
/// the listener can no longer accept. Errors: every failed startup step is a
/// loud `Err(String)`.
///
/// Pitfalls: each connection runs on its own thread, but all state access is
/// serialized through one global mutex, so a long verification request delays
/// every other connection; this preserves the single-server semantics.
fn serve(config: DaemonConfig) -> Result<(), String> {
    install_shutdown_handlers()?;
    let server = Server::open(&config.state_dir, &config.python, &config.backend)
        .map_err(|error| format!("{}: {}", error.code, error.message))?;
    let server = Arc::new(Mutex::new(server));
    prepare_socket_path(&config.socket)?;
    let listener = UnixListener::bind(&config.socket).map_err(|error| {
        format!("cannot bind socket {}: {error}", config.socket.display())
    })?;
    fs::set_permissions(&config.socket, Permissions::from_mode(0o600)).map_err(|error| {
        format!("cannot restrict socket {}: {error}", config.socket.display())
    })?;
    write_pidfile(&config.socket)?;
    if SHUTDOWN.load(Ordering::SeqCst) {
        // A signal arrived during startup; unwind cleanly without serving.
        drop(listener);
        remove_socket_files(&config.socket);
        return Ok(());
    }
    loud(&format!(
        "listening on {} (pid {}, state dir {}); send SIGTERM or SIGINT to stop",
        config.socket.display(),
        std::process::id(),
        config.state_dir.display()
    ));
    // std retries EINTR internally on a blocking accept, so a signal would
    // never wake it; a nonblocking listener with a short sleep observes the
    // shutdown flag within milliseconds instead.
    listener
        .set_nonblocking(true)
        .map_err(|error| format!("cannot unblock the listener: {error}"))?;
    loop {
        if SHUTDOWN.load(Ordering::SeqCst) {
            break;
        }
        match listener.accept() {
            Ok((stream, _)) => {
                if SHUTDOWN.load(Ordering::SeqCst) {
                    drop(stream);
                    break;
                }
                ACTIVE_CONNECTIONS.fetch_add(1, Ordering::SeqCst);
                let server = Arc::clone(&server);
                let spawned = std::thread::Builder::new()
                    .name("llmlang-mcp-connection".into())
                    .spawn(move || {
                        serve_connection(stream, server);
                        ACTIVE_CONNECTIONS.fetch_sub(1, Ordering::SeqCst);
                    });
                if let Err(error) = spawned {
                    // The accepted stream is dropped, so the client sees EOF.
                    ACTIVE_CONNECTIONS.fetch_sub(1, Ordering::SeqCst);
                    loud(&format!("cannot spawn a connection thread: {error}"));
                }
                continue;
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(error) => {
                loud(&format!("accept failed: {error}; retrying"));
            }
        }
        std::thread::sleep(ACCEPT_POLL);
    }
    drop(listener);
    loud("shutdown requested; the listener is closed");
    let active = ACTIVE_CONNECTIONS.load(Ordering::SeqCst);
    if active > 0 {
        loud(&format!(
            "waiting up to {}s for {active} active connection(s) to finish",
            SHUTDOWN_GRACE.as_secs()
        ));
    }
    let deadline = Instant::now() + SHUTDOWN_GRACE;
    while ACTIVE_CONNECTIONS.load(Ordering::SeqCst) > 0 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(50));
    }
    let remaining = ACTIVE_CONNECTIONS.load(Ordering::SeqCst);
    if remaining > 0 {
        loud(&format!(
            "forcing shutdown with {remaining} active connection(s) still open"
        ));
    }
    remove_socket_files(&config.socket);
    loud("stopped");
    Ok(())
}

/// Inspect a pre-existing file at the socket path before binding.
///
/// Values: `Ok(())` when the path is absent or was a dead socket (removed
/// together with its stale `<socket-path>.pid`). Errors: a live socket
/// (connect succeeds) or a non-socket file (never removed) refuse loudly.
///
/// Pitfalls: connect-based liveness probing races with concurrent starts; a
/// loser fails at bind time with `AddrInUse`, which is also loud.
fn prepare_socket_path(socket: &PathBuf) -> Result<(), String> {
    let metadata = match fs::symlink_metadata(socket) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => {
            return Err(format!(
                "cannot inspect socket path {}: {error}",
                socket.display()
            ))
        }
    };
    if !metadata.file_type().is_socket() {
        return Err(format!(
            "socket path {} exists and is not a socket; refusing to remove it",
            socket.display()
        ));
    }
    match UnixStream::connect(socket) {
        Ok(_probe) => Err(format!(
            "socket {} is served by a live process; refusing to start",
            socket.display()
        )),
        Err(error) => {
            loud(&format!(
                "removing dead socket {} (connect failed: {error})",
                socket.display()
            ));
            fs::remove_file(socket).map_err(|error| {
                format!("cannot remove dead socket {}: {error}", socket.display())
            })?;
            let pidfile = pidfile_path(socket);
            if pidfile.exists() {
                loud(&format!("removing stale pidfile {}", pidfile.display()));
                let _ = fs::remove_file(&pidfile);
            }
            Ok(())
        }
    }
}

/// Serve one accepted connection as an independent MCP session.
///
/// Values: reads line-delimited JSON-RPC requests, writes one response line
/// per request, and returns on EOF or a read/write error. Errors: a broken
/// client, invalid UTF-8, or a dropped stream ends only this connection with
/// a loud log line; the listener and other sessions continue.
///
/// Pitfalls: the session owns its `initialize` handshake state; reusing a
/// session across connections is impossible by construction.
fn serve_connection(stream: UnixStream, server: Arc<Mutex<Server>>) {
    let peer = stream
        .peer_addr()
        .ok()
        .and_then(|addr| addr.as_pathname().map(|path| path.display().to_string()))
        .unwrap_or_else(|| "an unnamed peer".into());
    loud(&format!("connection opened from {peer}"));
    let mut adapter = Adapter::new(server);
    let mut reader = std::io::BufReader::new(stream);
    let mut line = String::new();
    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {}
            Err(error) => {
                loud(&format!("connection from {peer} failed: {error}"));
                return;
            }
        }
        let request = line.trim_end_matches(['\r', '\n']);
        if let Some(reply) = adapter.request(request) {
            let sink = reader.get_mut();
            if let Err(error) = serde_json::to_writer(&mut *sink, &reply) {
                loud(&format!("cannot answer {peer}: {error}"));
                return;
            }
            if let Err(error) = sink.write_all(b"\n") {
                loud(&format!("cannot answer {peer}: {error}"));
                return;
            }
        }
    }
    loud(&format!("connection closed by {peer}"));
}

/// Install `SIGTERM`/`SIGINT` handlers that only record the shutdown request.
///
/// The handler body is async-signal-safe (one atomic store). The accept loop
/// polls a nonblocking listener, so it observes the flag within
/// [`ACCEPT_POLL`] instead of relying on `EINTR`, which std's blocking
/// `accept` would silently retry.
fn install_shutdown_handlers() -> Result<(), String> {
    SHUTDOWN.store(false, Ordering::SeqCst);
    let mut action: libc::sigaction = unsafe { std::mem::zeroed() };
    action.sa_sigaction = handle_shutdown_signal as extern "C" fn(libc::c_int) as libc::sighandler_t;
    // No SA_RESTART: a blocking accept must observe the shutdown flag.
    action.sa_flags = 0;
    if unsafe { libc::sigemptyset(&mut action.sa_mask) } != 0 {
        return Err("cannot initialize the shutdown signal mask".into());
    }
    for signal in [libc::SIGTERM, libc::SIGINT] {
        if unsafe { libc::sigaction(signal, &action, std::ptr::null_mut()) } != 0 {
            return Err(format!(
                "cannot install the shutdown handler for signal {signal}: {}",
                std::io::Error::last_os_error()
            ));
        }
    }
    Ok(())
}

extern "C" fn handle_shutdown_signal(_signal: libc::c_int) {
    // Async-signal-safe: one atomic store, no allocation, no locking.
    SHUTDOWN.store(true, Ordering::SeqCst);
}

/// Write `<socket-path>.pid` (mode `0600`) containing the current pid.
///
/// Values: the pidfile is written atomically (temporary file plus rename) in
/// both socket modes, foreground and daemon. Errors: an unwritable socket
/// directory fails loudly.
fn write_pidfile(socket: &PathBuf) -> Result<(), String> {
    let parent = socket.parent().unwrap_or_else(|| Path::new("."));
    let file = tempfile::Builder::new()
        .prefix(".llmlang-server-pid-")
        .tempfile_in(parent)
        .map_err(|error| {
            format!(
                "cannot create the pidfile next to {}: {error}",
                socket.display()
            )
        })?;
    // NamedTempFile already creates the file with mode 0600.
    file.as_file()
        .write_all(format!("{}\n", std::process::id()).as_bytes())
        .map_err(|error| format!("cannot write the pidfile: {error}"))?;
    file.persist(pidfile_path(socket)).map_err(|error| {
        format!(
            "cannot publish the pidfile at {}: {}",
            pidfile_path(socket).display(),
            error.error
        )
    })?;
    Ok(())
}

/// Remove the socket file and pidfile at shutdown.
///
/// Values: both files are removed only when the pidfile still names this
/// process; otherwise they are left alone with a loud warning (a successor
/// may own them). The pidfile is authoritative because a socket file alone
/// cannot identify its owner.
fn remove_socket_files(socket: &PathBuf) {
    let pidfile = pidfile_path(socket);
    let owner = fs::read_to_string(&pidfile)
        .ok()
        .and_then(|text| text.trim().parse::<u32>().ok());
    if owner != Some(std::process::id()) {
        loud(&format!(
            "not removing {} and {}: another process owns the pidfile",
            socket.display(),
            pidfile.display()
        ));
        return;
    }
    remove_quietly(socket);
    remove_quietly(&pidfile);
}

/// Remove one file, tolerating its absence, and report any other failure.
fn remove_quietly(path: &Path) {
    match fs::remove_file(path) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => loud(&format!("cannot remove {}: {error}", path.display())),
    }
}

/// Path of the daemon diagnostics log: `<socket-path>.log`.
fn log_path(socket: &PathBuf) -> PathBuf {
    socket.with_file_name(format!(
        "{}.log",
        socket
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
    ))
}

/// Path of the pidfile: `<socket-path>.pid`.
fn pidfile_path(socket: &PathBuf) -> PathBuf {
    socket.with_file_name(format!(
        "{}.pid",
        socket
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
    ))
}

/// Daemon-mode output redirection: append stdout and stderr to `log`.
///
/// Without this a detached child would either lose diagnostics or die on
/// `EIO` when its inherited terminal disappears. The log file is created with
/// mode `0600`.
fn redirect_output(log: &PathBuf) -> Result<(), String> {
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log)
        .map_err(|error| format!("cannot open the daemon log {}: {error}", log.display()))?;
    // A freshly created log already honors the umask-free default below; an
    // existing log keeps its mode unless tightening succeeds.
    let _ = fs::set_permissions(log, Permissions::from_mode(0o600));
    let source = file.as_raw_fd();
    for target in [libc::STDOUT_FILENO, libc::STDERR_FILENO] {
        if unsafe { libc::dup2(source, target) } < 0 {
            return Err(format!(
                "cannot redirect output to {}: {}",
                log.display(),
                std::io::Error::last_os_error()
            ));
        }
    }
    Ok(())
}

/// Print a diagnostic that must not be missed.
fn loud(message: &str) {
    eprintln!("llmlang-server: {message}");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::UnixListener;

    fn private_directory() -> tempfile::TempDir {
        tempfile::Builder::new()
            .permissions(fs::Permissions::from_mode(0o700))
            .tempdir()
            .unwrap()
    }

    #[test]
    fn log_path_sits_next_to_the_socket() {
        assert_eq!(log_path(&PathBuf::from("/run/llmlang/llmlang.sock")), PathBuf::from("/run/llmlang/llmlang.sock.log"));
    }

    #[test]
    fn a_dead_socket_file_is_removed_with_its_pidfile() {
        let directory = private_directory();
        let socket = directory.path().join("dead.sock");
        let stale = UnixListener::bind(&socket).unwrap();
        drop(stale);
        assert!(socket.exists());
        write_pidfile(&socket).unwrap();
        prepare_socket_path(&socket).unwrap();
        assert!(!socket.exists());
        assert!(!pidfile_path(&socket).exists());
    }

    #[test]
    fn a_live_socket_refuses_to_start_and_is_kept() {
        let directory = private_directory();
        let socket = directory.path().join("live.sock");
        // bind + listen is enough for a connect-based liveness probe to win.
        let _listener = UnixListener::bind(&socket).unwrap();
        let error = prepare_socket_path(&socket).unwrap_err();
        assert!(error.contains("live"), "{error}");
        assert!(socket.exists());
    }

    #[test]
    fn a_regular_file_at_the_socket_path_refuses_and_is_never_removed() {
        let directory = private_directory();
        let socket = directory.path().join("plain.sock");
        fs::write(&socket, b"not a socket").unwrap();
        let error = prepare_socket_path(&socket).unwrap_err();
        assert!(error.contains("not a socket"), "{error}");
        assert!(socket.exists());
    }

    #[test]
    fn pidfile_round_trip_and_owner_checked_cleanup() {
        let directory = private_directory();
        let socket = directory.path().join("owned.sock");
        let listener = UnixListener::bind(&socket).unwrap();
        drop(listener);
        write_pidfile(&socket).unwrap();
        let pidfile = pidfile_path(&socket);
        let mode = fs::metadata(&pidfile).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        assert_eq!(fs::read_to_string(&pidfile).unwrap().trim(), std::process::id().to_string());
        remove_socket_files(&socket);
        assert!(!socket.exists());
        assert!(!pidfile.exists());
    }

    #[test]
    fn cleanup_keeps_files_owned_by_another_process() {
        let directory = private_directory();
        let socket = directory.path().join("foreign.sock");
        let listener = UnixListener::bind(&socket).unwrap();
        drop(listener);
        let pidfile = pidfile_path(&socket);
        // A pid that is never ours; the file content alone decides ownership.
        fs::write(&pidfile, b"1\n").unwrap();
        remove_socket_files(&socket);
        assert!(socket.exists());
        assert!(pidfile.exists());
        fs::remove_file(&socket).unwrap();
        fs::remove_file(&pidfile).unwrap();
    }
}
