use crate::{parse_message, Adapter, Session, StateStore, SUPPORTED_VERSIONS};
use axum::body::to_bytes;
use axum::extract::{FromRequest, Request, State};
use axum::http::{header, HeaderMap, HeaderValue, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::{
    routing::{any, get, post},
    Json, Router,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::env;
use std::fs;
use std::io::{self, Write};
use std::net::SocketAddr;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::process;
use std::sync::Arc;
use std::time::{Duration, Instant};
use subtle::ConstantTimeEq;
use tokio::net::TcpListener;
use tokio::signal::unix::{signal, SignalKind};
use tokio::sync::Mutex;

const SESSION_ID: &str = "mcp-session-id";
const VERSION: &str = "mcp-protocol-version";
const IDLE_TIMEOUT: Duration = Duration::from_secs(60 * 60);
const MAX_SESSIONS: usize = 1024;
const MAX_BODY_BYTES: usize = 16 * 1024 * 1024;
const SPG_COOKIE_MAX_AGE: u64 = 30 * 24 * 60 * 60;

/// File name, relative to the state directory, of the daemon's endpoint file.
const ENDPOINT_FILE: &str = "endpoint";

#[derive(Clone)]
struct HttpState {
    service: Arc<Mutex<Service>>,
    token_digest: [u8; 32],
    spg_cookie: SpgCookie,
}

#[derive(Clone)]
struct SpgCookie {
    name: String,
    value: String,
}

impl SpgCookie {
    fn accepts(&self, headers: &HeaderMap) -> bool {
        if headers.get("sec-fetch-site").is_some_and(|site| site != "same-origin") {
            return false;
        }
        headers
            .get_all(header::COOKIE)
            .iter()
            .filter_map(|header| header.to_str().ok())
            .flat_map(|header| header.split(';'))
            .filter_map(|item| item.trim().split_once('='))
            .any(|(name, value)| {
                name == self.name && bool::from(self.value.as_bytes().ct_eq(value.as_bytes()))
            })
    }

    fn set_header(&self) -> HeaderValue {
        let mut value = HeaderValue::from_str(&format!(
            "{}={}; Path=/spg/api; Max-Age={SPG_COOKIE_MAX_AGE}; HttpOnly; SameSite=Strict; Secure",
            self.name, self.value,
        ))
        .expect("SPG cookie uses only ASCII characters");
        value.set_sensitive(true);
        value
    }
}

struct Service {
    adapter: Adapter,
    sessions: HashMap<String, HttpSession>,
}

struct HttpSession {
    protocol: Session,
    last_used: Instant,
}

#[cfg(any(target_os = "linux", test))]
fn process_start_ticks(stat: &[u8]) -> io::Result<u64> {
    // The parenthesized process name can itself contain spaces and parentheses.
    let ticks = stat
        .iter()
        .rposition(|&byte| byte == b')')
        .and_then(|end| {
            stat[end + 1..]
                .split(|byte| byte.is_ascii_whitespace())
                .filter(|field| !field.is_empty())
                .nth(19) // Field 22, counting from the state at field 3.
        })
        .and_then(|field| std::str::from_utf8(field).ok())
        .and_then(|field| field.parse().ok());
    ticks.ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidData, "invalid process start time in /proc/self/stat")
    })
}

#[cfg(target_os = "macos")]
fn darwin_process_start_us() -> io::Result<u64> {
    let mut info = std::mem::MaybeUninit::<libc::proc_bsdinfo>::uninit();
    let size = std::mem::size_of::<libc::proc_bsdinfo>() as libc::c_int;
    // The buffer has the size and alignment required by PROC_PIDTBSDINFO.
    let written = unsafe {
        libc::proc_pidinfo(
            libc::getpid(),
            libc::PROC_PIDTBSDINFO,
            0,
            info.as_mut_ptr().cast(),
            size,
        )
    };
    if written == 0 {
        return Err(io::Error::last_os_error());
    }
    if written != size {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "incomplete macOS process record",
        ));
    }
    // A full record initializes the buffer.
    let info = unsafe { info.assume_init() };
    Ok(info.pbi_start_tvsec * 1_000_000 + info.pbi_start_tvusec)
}

/// Publishes the daemon's connection details in the state directory.
///
/// # Purpose
///
/// After the HTTP listener binds successfully, the daemon writes
/// `<state-dir>/endpoint` so launchers and clients can discover how to reach
/// it without parsing log output. The file holds one JSON object:
///
/// ```json
/// {
///   "url": "http://<address>/mcp", "pid": 12345, "process_start_ticks": 23456,
///   "boot_id": "de305d54-75b4-431b-adb2-eb6b9e546014", "store": "json", "token": "..."
/// }
/// ```
///
/// `url` is the HTTP endpoint of the bound listener, `pid` is the daemon's
/// process ID, `process_start_ticks` identifies its start time in Linux clock
/// ticks since boot, and `boot_id` is the Linux kernel boot identifier.
/// macOS records `darwin_process_start_us` as microseconds since the Unix epoch.
/// `store` names the state store the daemon serves (`memory`, `json`, or
/// `sqlite`). The `token` carries the raw `LLMLANG_MCP_TOKEN` value or
/// `null` when no token is supplied to the file writer. The token is
/// captured before the variable is removed from the environment.
///
/// # Contract
///
/// The write is atomic: the payload goes to a temporary file in the same
/// directory with owner-only mode `0600` (it carries the raw bearer token),
/// and a rename replaces the endpoint path in one step.
///
/// # Stale files and crashes
///
/// A file left behind by a previous run is simply overwritten on the next
/// successful startup. If the daemon crashes without a graceful shutdown, the
/// file stays behind. Clients match the process ID and start time to detect
/// stale endpoints. On Linux they also match the boot identifier. The next
/// startup replaces the file.
/// During graceful shutdown the daemon removes the file on
/// a best-effort basis.
fn write_endpoint_file(path: &Path, url: &str, token: Option<&str>, store: StateStore) -> io::Result<()> {
    let store = match store {
        StateStore::Memory => "memory",
        StateStore::Sqlite => "sqlite",
    };
    let payload = json!({
        "url": url,
        "pid": process::id(),
        "store": store,
        "token": token,
    });
    #[cfg(target_os = "linux")]
    let payload = {
        let mut payload = payload;
        payload["process_start_ticks"] = json!(process_start_ticks(&fs::read("/proc/self/stat")?)?);
        let boot_id = fs::read_to_string("/proc/sys/kernel/random/boot_id")?;
        payload["boot_id"] = json!(boot_id.trim());
        payload
    };
    #[cfg(target_os = "macos")]
    let payload = {
        let mut payload = payload;
        payload["darwin_process_start_us"] = json!(darwin_process_start_us()?);
        payload
    };
    let payload = serde_json::to_vec(&payload)
        .map_err(|error| io::Error::other(format!("cannot serialize the endpoint file: {error}")))?;
    let temporary = path.with_file_name(format!("{ENDPOINT_FILE}.tmp.{}", process::id()));
    let mut file = fs::OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        // The payload carries the raw bearer token; keep it owner-only.
        .mode(0o600)
        .open(&temporary)?;
    file.write_all(&payload)?;
    file.flush()?;
    drop(file);
    fs::rename(&temporary, path)
}

/// Removes the endpoint file during graceful shutdown.
///
/// Removal is best effort: a missing file is fine, and failures (for example,
/// a removed state directory) are ignored so shutdown never fails because of
/// this cleanup.
fn remove_endpoint_file(path: &Path) {
    let _ = fs::remove_file(path);
}

// Take the credential before startup verification can spawn solver processes.
pub(crate) fn take_token() -> Result<String, String> {
    let token = env::var("LLMLANG_MCP_TOKEN").map_err(|_| "--daemon requires LLMLANG_MCP_TOKEN")?;
    if token.is_empty() || !token.bytes().all(|byte| byte.is_ascii_graphic()) {
        return Err("LLMLANG_MCP_TOKEN must contain only visible ASCII characters".into());
    }
    env::remove_var("LLMLANG_MCP_TOKEN");
    Ok(token)
}

pub(crate) fn serve(
    adapter: Adapter,
    token: String,
    address: SocketAddr,
    state_dir: &Path,
    store: StateStore,
) -> Result<(), String> {
    let token_digest = Sha256::digest(token.as_bytes()).into();
    // Derive a credential for the inspector with its own scope and lifetime in the browser.
    let mut spg_key = Sha256::new();
    spg_key.update(b"LLMLang SPG cookie v1\0");
    spg_key.update(token.as_bytes());
    let endpoint_token = token;

    let endpoint_path = state_dir
        .canonicalize()
        .map_err(|error| error.to_string())?
        .join(ENDPOINT_FILE);
    let runtime = tokio::runtime::Builder::new_current_thread()
        // Blocking requests project and validate nested typed expressions.
        // In debug builds these recursive readers exceed the 2 MiB default.
        .thread_stack_size(16 * 1024 * 1024)
        .enable_all()
        .build()
        .map_err(|error| error.to_string())?;
    runtime
        .block_on(async move {
            let listener = TcpListener::bind(address).await?;
            let local_addr = listener.local_addr()?;
            spg_key.update(local_addr.port().to_be_bytes());
            let spg_cookie = SpgCookie {
                name: format!("llmlang_spg_{}", local_addr.port()),
                value: format!("{:x}", spg_key.finalize()),
            };
            let mut terminate = signal(SignalKind::terminate())?;
            let mut interrupt = signal(SignalKind::interrupt())?;
            let service = Arc::new(Mutex::new(Service {
                adapter,
                sessions: HashMap::new(),
            }));
            let app = Router::new()
                .route("/mcp", any(handle))
                .route("/spg", get(webview))
                .route("/spg/view.js", get(webview_script))
                .route("/spg/view.css", get(webview_styles))
                .route("/spg/api", post(inspect_spg))
                .with_state(HttpState {
                    service: Arc::clone(&service),
                    token_digest,
                    spg_cookie,
                });
            write_endpoint_file(
                &endpoint_path,
                &format!("http://{local_addr}/mcp"),
                Some(endpoint_token.as_str()),
                store,
            )
            .map_err(|error| {
                io::Error::other(format!("cannot write {}: {error}", endpoint_path.display()))
            })?;
            drop(endpoint_token);
            eprintln!("llmlang-server: listening on http://{local_addr}/mcp");
            let serve_result = axum::serve(listener, app)
                .with_graceful_shutdown(async move {
                    tokio::select! {
                        _ = terminate.recv() => {}
                        _ = interrupt.recv() => {}
                    }
                })
                .await;
            // A disconnected request can still own the service in a blocking task.
            // Drain that task and retain the catalog lock while withdrawing the endpoint.
            let _drained = service.lock().await;
            remove_endpoint_file(&endpoint_path);
            serve_result
        })
        .map_err(|error| error.to_string())
}

async fn handle(State(state): State<HttpState>, request: Request) -> Response {
    let (parts, body) = request.into_parts();
    let headers = parts.headers;
    if headers.contains_key(header::ORIGIN) {
        return (StatusCode::FORBIDDEN, "Browser origins are not supported").into_response();
    }
    if !authorized(&headers, &state.token_digest) {
        return unauthorized();
    }

    let version = match headers.get(VERSION) {
        Some(value) => match value.to_str() {
            Ok(version) if SUPPORTED_VERSIONS.contains(&version) => Some(version),
            _ => {
                return (StatusCode::BAD_REQUEST, "Unsupported MCP protocol version")
                    .into_response()
            }
        },
        None => None,
    };
    let session_id = match headers.get(SESSION_ID) {
        Some(value) => match value.to_str() {
            Ok(id) if !id.is_empty() => Some(id),
            _ => return (StatusCode::BAD_REQUEST, "Invalid MCP session ID").into_response(),
        },
        None => None,
    };

    let message = match parts.method {
        Method::POST => {
            if !media_type(&headers, header::CONTENT_TYPE, &["application/json"]) {
                return StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response();
            }
            if headers.contains_key(header::ACCEPT)
                && !media_type(
                    &headers,
                    header::ACCEPT,
                    &["application/json", "application/*", "*/*"],
                )
            {
                return StatusCode::NOT_ACCEPTABLE.into_response();
            }
            let bytes =
                match tokio::time::timeout(Duration::from_secs(30), to_bytes(body, MAX_BODY_BYTES))
                    .await
                {
                    Ok(Ok(bytes)) => bytes,
                    Ok(Err(_)) => return StatusCode::PAYLOAD_TOO_LARGE.into_response(),
                    Err(_) => return StatusCode::REQUEST_TIMEOUT.into_response(),
                };
            match parse_message(&bytes) {
                Ok(message) => Some(message),
                Err(error) => return (StatusCode::BAD_REQUEST, Json(error)).into_response(),
            }
        }
        Method::DELETE => None,
        _ => {
            return (
                StatusCode::METHOD_NOT_ALLOWED,
                [(header::ALLOW, "POST, DELETE")],
            )
                .into_response()
        }
    };

    // The domain server and its blocking toolchain share one state directory.
    // Keep ownership through the operation even if the HTTP caller disconnects.
    let mut service = state.service.lock_owned().await;
    let session_id = session_id.map(str::to_owned);
    let version = version.map(str::to_owned);
    match run_blocking_request(move || {
        service.dispatch(session_id.as_deref(), version.as_deref(), message)
    })
    .await
    {
        Ok(response) => response,
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn run_blocking_request<T: Send + 'static>(
    request: impl FnOnce() -> T + Send + 'static,
) -> Result<T, tokio::task::JoinError> {
    tokio::task::spawn_blocking(move || {
        // Parsing spans are local to one request. Reused blocking workers
        // must discard earlier source locations before parsing again.
        proc_macro2::extra::invalidate_current_thread_spans();
        request()
    })
    .await
}

fn authorized(headers: &HeaderMap, token_digest: &[u8; 32]) -> bool {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split_once(' '))
        .is_some_and(|(scheme, token)| {
            if !scheme.eq_ignore_ascii_case("Bearer") {
                return false;
            }
            let digest: [u8; 32] = Sha256::digest(token.as_bytes()).into();
            bool::from(digest.ct_eq(token_digest))
        })
}

fn unauthorized() -> Response {
    (
        StatusCode::UNAUTHORIZED,
        [(header::WWW_AUTHENTICATE, "Bearer")],
        "A valid bearer token is required",
    )
        .into_response()
}

async fn webview() -> Response {
    web_asset("text/html; charset=utf-8", include_str!("webview.html"))
}

async fn webview_script() -> Response {
    web_asset("text/javascript; charset=utf-8", include_str!("webview.js"))
}

async fn webview_styles() -> Response {
    web_asset("text/css; charset=utf-8", include_str!("webview.css"))
}

fn web_asset(content_type: &'static str, body: &'static str) -> Response {
    (
        [
            (header::CONTENT_TYPE, content_type),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (header::REFERRER_POLICY, "no-referrer"),
            (
                header::CONTENT_SECURITY_POLICY,
                "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
            ),
        ],
        body,
    )
        .into_response()
}

async fn inspect_spg(State(state): State<HttpState>, request: Request) -> Response {
    let headers = request.headers();
    let bearer = authorized(headers, &state.token_digest);
    let cookie = !headers.contains_key(header::AUTHORIZATION) && state.spg_cookie.accepts(headers);
    let mut response = if bearer || cookie {
        match Json::<Value>::from_request(request, &state).await {
            Ok(Json(input)) => {
                let mut service = state.service.lock_owned().await;
                match run_blocking_request(move || {
                    service.adapter.server.call("inspect_spg", input)
                })
                .await
                {
                    Ok(Ok(value)) => Json(value).into_response(),
                    Ok(Err(error)) => {
                        let status = match error.code {
                            "InvalidArguments" => StatusCode::BAD_REQUEST,
                            "MissingReference" => StatusCode::NOT_FOUND,
                            _ => StatusCode::INTERNAL_SERVER_ERROR,
                        };
                        (
                            status,
                            Json(json!({"code": error.code, "message": error.message})),
                        )
                            .into_response()
                    }
                    Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
                }
            }
            Err(error) => error.into_response(),
        }
    } else {
        unauthorized()
    };
    if bearer && response.status().is_success() {
        response.headers_mut().insert(header::SET_COOKIE, state.spg_cookie.set_header());
    }
    (
        [
            (header::CACHE_CONTROL, "no-store"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        response,
    )
        .into_response()
}

fn media_type(headers: &HeaderMap, name: header::HeaderName, supported: &[&str]) -> bool {
    headers
        .get_all(name)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .any(|value| {
            value.split(',').any(|entry| {
                let mime = entry.split(';').next().unwrap_or_default().trim();
                supported.iter().any(|kind| mime.eq_ignore_ascii_case(kind))
            })
        })
}

impl Service {
    fn dispatch(
        &mut self,
        session_id: Option<&str>,
        version: Option<&str>,
        message: Option<Value>,
    ) -> Response {
        self.sessions
            .retain(|_, session| session.last_used.elapsed() < IDLE_TIMEOUT);
        let Some(id) = session_id else {
            return match message {
                Some(message)
                    if message.get("method").and_then(Value::as_str) == Some("initialize") =>
                {
                    self.initialize(message)
                }
                _ => (StatusCode::BAD_REQUEST, "Missing MCP session ID").into_response(),
            };
        };

        let Some(session) = self.sessions.get_mut(id) else {
            return (StatusCode::NOT_FOUND, "Unknown or expired MCP session").into_response();
        };
        if version.is_some() && version != session.protocol.version() {
            return (
                StatusCode::BAD_REQUEST,
                "MCP protocol version differs from the session",
            )
                .into_response();
        }
        let Some(message) = message else {
            self.sessions.remove(id);
            return StatusCode::NO_CONTENT.into_response();
        };
        let reply = self.adapter.request(&mut session.protocol, message);
        session.last_used = Instant::now();
        match reply {
            Some(reply) => Json(reply).into_response(),
            None => StatusCode::ACCEPTED.into_response(),
        }
    }

    fn initialize(&mut self, message: Value) -> Response {
        if self.sessions.len() >= MAX_SESSIONS {
            return (StatusCode::SERVICE_UNAVAILABLE, "MCP session limit reached").into_response();
        }
        let mut protocol = Session::default();
        let reply = self.adapter.request(&mut protocol, message);
        let Some(reply) = reply else {
            return (StatusCode::BAD_REQUEST, "Initialize requires a request ID").into_response();
        };
        let mut response = Json(reply).into_response();
        if protocol.version().is_some() {
            let mut random = [0; 24];
            if getrandom::getrandom(&mut random).is_err() {
                return StatusCode::INTERNAL_SERVER_ERROR.into_response();
            }
            let id: String = random.iter().map(|byte| format!("{byte:02x}")).collect();
            response
                .headers_mut()
                .insert(SESSION_ID, HeaderValue::from_str(&id).unwrap());
            self.sessions.insert(
                id,
                HttpSession {
                    protocol,
                    last_used: Instant::now(),
                },
            );
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn blocking_requests_reset_parser_spans_on_a_reused_worker() {
        fn marker() -> (std::thread::ThreadId, String) {
            let ident: syn::Ident = syn::parse_str("\n  marker").unwrap();
            let span = ident.span();
            let start = span.start();
            assert_eq!((start.line, start.column), (2, 2));
            assert_eq!(span.source_text().as_deref(), Some("marker"));
            (std::thread::current().id(), format!("{span:?}"))
        }

        let runtime = tokio::runtime::Builder::new_current_thread()
            .max_blocking_threads(1)
            .build()
            .unwrap();
        runtime.block_on(async {
            let first = run_blocking_request(|| {
                let first = marker();
                let second = marker();
                assert_ne!(first.1, second.1);
                first
            })
            .await
            .unwrap();
            let next = run_blocking_request(marker).await.unwrap();
            assert_eq!(first, next);
        });
    }

    fn read_endpoint(path: &Path) -> Value {
        let bytes = fs::read(path).expect("endpoint file must exist");
        serde_json::from_slice(&bytes).expect("endpoint file must hold valid JSON")
    }

    fn directory_entries(directory: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(directory)
            .expect("state directory must be readable")
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn endpoint_file_holds_json_with_owner_only_permissions() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join(ENDPOINT_FILE);
        write_endpoint_file(&path, "http://127.0.0.1:8765/mcp", Some("secret"), StateStore::Memory)
            .unwrap();

        let endpoint = read_endpoint(&path);
        assert_eq!(endpoint["url"], "http://127.0.0.1:8765/mcp");
        assert_eq!(endpoint["pid"], json!(process::id()));
        #[cfg(target_os = "linux")]
        {
            let stat = fs::read("/proc/self/stat").unwrap();
            assert_eq!(
                endpoint["process_start_ticks"],
                json!(process_start_ticks(&stat).unwrap())
            );
            let boot_id = fs::read_to_string("/proc/sys/kernel/random/boot_id").unwrap();
            assert_eq!(endpoint["boot_id"], boot_id.trim());
        }
        #[cfg(target_os = "macos")]
        {
            let started = darwin_process_start_us().unwrap();
            assert!(started > 0);
            assert_eq!(endpoint["darwin_process_start_us"], json!(started));
            assert!(endpoint.get("process_start_ticks").is_none());
            assert!(endpoint.get("boot_id").is_none());
        }
        assert_eq!(endpoint["store"], "memory");
        assert_eq!(endpoint["token"], "secret");

        let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        // The temporary write file must be gone after the rename.
        assert_eq!(directory_entries(directory.path()), vec![ENDPOINT_FILE]);
    }

    #[test]
    fn process_start_ticks_skips_the_parenthesized_name() {
        let stat = b"123 (daemon ) with spaces) S 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 23456 23";
        assert_eq!(process_start_ticks(stat).unwrap(), 23456);
    }

    #[test]
    fn process_start_ticks_rejects_a_truncated_stat_record() {
        let error = process_start_ticks(b"123 (daemon) S 4 5 6").unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    }

    #[test]
    fn endpoint_file_records_each_state_store_label() {
        let directory = tempfile::tempdir().unwrap();
        for (store, label) in [
            (StateStore::Memory, "memory"),
            (StateStore::Sqlite, "sqlite"),
        ] {
            let path = directory.path().join(ENDPOINT_FILE);
            write_endpoint_file(&path, "http://127.0.0.1:8765/mcp", None, store).unwrap();
            assert_eq!(read_endpoint(&path)["store"], label);
        }
    }

    #[test]
    fn endpoint_file_without_token_records_null() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join(ENDPOINT_FILE);
        write_endpoint_file(&path, "http://127.0.0.1:8765/mcp", None, StateStore::Memory).unwrap();
        assert_eq!(read_endpoint(&path)["token"], Value::Null);
    }

    #[test]
    fn endpoint_file_write_replaces_a_stale_file_atomically() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join(ENDPOINT_FILE);
        // A leftover file from a previous run.
        write_endpoint_file(&path, "http://127.0.0.1:1/mcp", Some("previous"), StateStore::Memory)
            .unwrap();

        write_endpoint_file(&path, "http://127.0.0.1:2/mcp", None, StateStore::Memory).unwrap();

        let endpoint = read_endpoint(&path);
        assert_eq!(endpoint["url"], "http://127.0.0.1:2/mcp");
        assert_eq!(endpoint["store"], "memory");
        assert_eq!(endpoint["token"], Value::Null);
        // No temporary files remain next to the replaced endpoint file.
        assert_eq!(directory_entries(directory.path()), vec![ENDPOINT_FILE]);
    }

    #[test]
    fn endpoint_file_removal_is_best_effort() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join(ENDPOINT_FILE);
        write_endpoint_file(&path, "http://127.0.0.1:8765/mcp", None, StateStore::Memory).unwrap();

        remove_endpoint_file(&path);
        assert!(!path.exists());
        // Removing a missing file must stay silent.
        remove_endpoint_file(&path);
    }
}
