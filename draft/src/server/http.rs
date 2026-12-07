use crate::{parse_message, Adapter, Session, SUPPORTED_VERSIONS};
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
use std::net::SocketAddr;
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

pub(crate) fn serve(adapter: Adapter, address: SocketAddr) -> Result<(), String> {
    let token = env::var("LLMLANG_MCP_TOKEN").map_err(|_| "--daemon requires LLMLANG_MCP_TOKEN")?;
    if token.is_empty() || !token.bytes().all(|byte| byte.is_ascii_graphic()) {
        return Err("LLMLANG_MCP_TOKEN must contain only visible ASCII characters".into());
    }
    let token_digest = Sha256::digest(token.as_bytes()).into();
    // Derive a credential for the inspector with its own scope and lifetime in the browser.
    let mut spg_key = Sha256::new();
    spg_key.update(b"LLMLang SPG cookie v1\0");
    spg_key.update(token.as_bytes());
    // Read the credential before starting threads and keep it out of toolchain subprocesses.
    env::remove_var("LLMLANG_MCP_TOKEN");
    drop(token);

    let runtime = tokio::runtime::Builder::new_current_thread()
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
            let app = Router::new()
                .route("/mcp", any(handle))
                .route("/spg", get(webview))
                .route("/spg/view.js", get(webview_script))
                .route("/spg/view.css", get(webview_styles))
                .route("/spg/api", post(inspect_spg))
                .with_state(HttpState {
                    service: Arc::new(Mutex::new(Service {
                        adapter,
                        sessions: HashMap::new(),
                    })),
                    token_digest,
                    spg_cookie,
                });
            eprintln!(
                "llmlang-server: listening on http://{}/mcp",
                local_addr
            );
            axum::serve(listener, app)
                .with_graceful_shutdown(async move {
                    tokio::select! {
                        _ = terminate.recv() => {}
                        _ = interrupt.recv() => {}
                    }
                })
                .await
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
    match tokio::task::spawn_blocking(move || {
        service.dispatch(session_id.as_deref(), version.as_deref(), message)
    })
    .await
    {
        Ok(response) => response,
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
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
                match tokio::task::spawn_blocking(move || {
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
