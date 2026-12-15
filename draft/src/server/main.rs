mod documentation;
mod http;

use llmlang_server::{Server, ServerError, StateStore};
use serde_json::{json, Map, Value};
use std::env;
use std::ffi::OsString;
use std::fs::Permissions;
use std::net::SocketAddr;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::ExitCode;

const PROTOCOL_VERSION: &str = "2025-11-25";
const SUPPORTED_VERSIONS: &[&str] = &[PROTOCOL_VERSION, "2025-06-18"];
const USAGE: &str = "Usage: llmlang-server [--state-dir PATH]
  --state-store STORE          memory (default), json, or sqlite (env: LLMLANG_STATE_STORE)
  --state-dir PATH             Required for json and sqlite, optional for memory
  --daemon [--listen IP:PORT]   Serve MCP at /mcp and the SPG inspector at /spg (default 127.0.0.1:8765)
  --migrate-v{6,7,8,9,10,11}-copy   Migrate an offline copy of the state
  --migrate-unified-copy       Convert an offline copy of the state to the unified profile
  --migration-evidence PATH    The evidence document for the unified migration
  --migration-scope LIST       Comma-separated name@label pairs for the unified migration

Exactly one mode flag is required: --daemon serves MCP over HTTP, while the
migration flags migrate an offline copy of the state and exit.";

#[derive(Debug)]
enum Mode {
    Daemon,
    Migrate(u8),
    MigrateUnified {
        evidence: Option<PathBuf>,
        scope: Option<Vec<(String, String)>>,
    },
}

#[derive(Debug)]
struct Options {
    state_dir: Option<PathBuf>,
    state_store: StateStore,
    mode: Mode,
    listen: Option<SocketAddr>,
}

impl Options {
    fn parse() -> Result<Option<Self>, String> {
        Self::parse_from(env::args_os().skip(1))
    }

    fn parse_from(args: impl IntoIterator<Item = OsString>) -> Result<Option<Self>, String> {
        let mut args = args.into_iter();
        let mut state_dir = None;
        let mut state_store = None;
        let mut mode: Option<Mode> = None;
        let mut listen = None;
        let mut evidence = None;
        let mut scope = None;
        while let Some(flag) = args.next() {
            match flag.to_str() {
                Some("--help" | "-h") => return Ok(None),
                Some("--state-dir") if state_dir.is_none() => {
                    state_dir = Some(PathBuf::from(args.next().ok_or("missing state directory")?));
                }
                Some("--state-store") if state_store.is_none() => {
                    let value = args.next().ok_or("missing state store")?;
                    state_store = Some(parse_state_store(value.to_str())?);
                }
                Some("--daemon") if mode.is_none() => mode = Some(Mode::Daemon),
                Some("--listen") if listen.is_none() => {
                    listen = Some(
                        args.next()
                            .ok_or("missing listen address")?
                            .to_str()
                            .and_then(|address| address.parse().ok())
                            .ok_or("--listen requires an IP:PORT address")?,
                    );
                }
                Some("--migrate-v6-copy") if mode.is_none() => mode = Some(Mode::Migrate(6)),
                Some("--migrate-v7-copy") if mode.is_none() => mode = Some(Mode::Migrate(7)),
                Some("--migrate-v8-copy") if mode.is_none() => mode = Some(Mode::Migrate(8)),
                Some("--migrate-v9-copy") if mode.is_none() => mode = Some(Mode::Migrate(9)),
                Some("--migrate-v10-copy") if mode.is_none() => mode = Some(Mode::Migrate(10)),
                Some("--migrate-v11-copy") if mode.is_none() => mode = Some(Mode::Migrate(11)),
                Some("--migrate-unified-copy") if mode.is_none() => {
                    mode = Some(Mode::MigrateUnified {
                        evidence: None,
                        scope: None,
                    })
                }
                Some("--migration-evidence") if evidence.is_none() => {
                    evidence = Some(PathBuf::from(
                        args.next().ok_or("missing evidence document path")?,
                    ));
                }
                Some("--migration-scope") if scope.is_none() => {
                    let value = args.next().ok_or("missing migration scope")?;
                    scope = Some(parse_scope(
                        value.to_str().ok_or("invalid migration scope")?,
                    )?);
                }
                _ => return Err(format!("unexpected argument {}", flag.to_string_lossy())),
            }
        }
        if let Some(mode) = &mode {
            match mode {
                Mode::MigrateUnified { .. } => {}
                _ if evidence.is_some() || scope.is_some() => {
                    return Err(
                        "--migration-evidence and --migration-scope require --migrate-unified-copy"
                            .into(),
                    )
                }
                _ => {}
            }
        }
        if listen.is_some() && !matches!(mode, Some(Mode::Daemon)) {
            return Err("--listen requires --daemon".into());
        }
        let migrating = match &mode {
            Some(Mode::Migrate(_)) | Some(Mode::MigrateUnified { .. }) => true,
            _ => false,
        };
        let state_store = match state_store {
            Some(store) => store,
            None => match env::var_os("LLMLANG_STATE_STORE") {
                Some(value) => parse_state_store(value.to_str())?,
                None if migrating => StateStore::Json,
                None => StateStore::default(),
            },
        };
        if migrating && state_store != StateStore::Json {
            return Err("state migration requires the json state store".into());
        }
        if state_store != StateStore::Memory && state_dir.is_none() {
            return Err("--state-dir is required for json and sqlite".into());
        }
        let mode = mode.ok_or("no mode selected: pass --daemon (HTTP transport), --migrate-vN-copy or --migrate-unified-copy")?;
        // The unified migration options ride the already parsed mode.
        let mode = match mode {
            Mode::MigrateUnified { .. } => Mode::MigrateUnified { evidence, scope },
            other => other,
        };
        Ok(Some(Self {
            state_dir,
            state_store,
            mode,
            listen,
        }))
    }
}

fn parse_state_store(value: Option<&str>) -> Result<StateStore, String> {
    match value {
        Some("memory") => Ok(StateStore::Memory),
        Some("json") => Ok(StateStore::Json),
        Some("sqlite") => Ok(StateStore::Sqlite),
        _ => Err("state store must be memory, json, or sqlite".into()),
    }
}

/// The explicit migration scope: comma-separated `name@label` pairs (SC-2).
fn parse_scope(value: &str) -> Result<Vec<(String, String)>, String> {
    value
        .split(',')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (name, label) = pair
                .split_once('@')
                .ok_or("migration scope entries are name@label pairs")?;
            Ok((name.to_owned(), label.to_owned()))
        })
        .collect()
}

struct RpcError {
    code: i32,
    message: &'static str,
    domain: Option<ServerError>,
}

impl RpcError {
    const fn new(code: i32, message: &'static str) -> Self {
        Self {
            code,
            message,
            domain: None,
        }
    }

    fn resource(error: ServerError) -> Self {
        let (code, message) = match error.code {
            "InvalidArguments" => (-32602, "Invalid resource URI"),
            "MissingReference" => (-32002, "Resource unavailable"),
            _ => (-32603, "Resource read failed"),
        };
        Self {
            code,
            message,
            domain: Some(error),
        }
    }

    fn response(self) -> Value {
        let mut error = json!({"code": self.code, "message": self.message});
        if let Some(domain) = self.domain {
            error["data"] = domain_error(&domain);
        }
        error
    }
}

const INVALID_REQUEST: RpcError = RpcError::new(-32600, "Invalid Request");
const INVALID_PARAMS: RpcError = RpcError::new(-32602, "Invalid params");
const METHOD_NOT_FOUND: RpcError = RpcError::new(-32601, "Method not found");

#[derive(Default, PartialEq, Eq)]
enum Session {
    #[default]
    New,
    Initializing(&'static str),
    Ready(&'static str),
}

impl Session {
    fn version(&self) -> Option<&'static str> {
        match self {
            Self::New => None,
            Self::Initializing(version) | Self::Ready(version) => Some(version),
        }
    }
}

struct Adapter {
    server: Server,
    tools: Vec<Value>,
}

impl Adapter {
    fn request(&mut self, session: &mut Session, request: Value) -> Option<Value> {
        let Some(request) = request.as_object() else {
            return Some(response(Value::Null, Err(INVALID_REQUEST)));
        };
        let id = request.get("id");
        let Some(method) = request.get("method").and_then(Value::as_str) else {
            return Some(response(Value::Null, Err(INVALID_REQUEST)));
        };
        if request.get("jsonrpc").and_then(Value::as_str) != Some("2.0")
            || id.is_some_and(|id| !(id.is_string() || id.is_i64() || id.is_u64()))
        {
            return Some(response(Value::Null, Err(INVALID_REQUEST)));
        }
        match id {
            None => {
                if method == "notifications/initialized" {
                    if let Session::Initializing(version) = *session {
                        *session = Session::Ready(version);
                    }
                }
                None
            }
            Some(id) => {
                let params = match request.get("params") {
                    None => Some(Map::new()),
                    Some(params) => params.as_object().cloned(),
                };
                let result = params
                    .ok_or(INVALID_PARAMS)
                    .and_then(|params| self.dispatch(session, method, &params));
                Some(response(id.clone(), result))
            }
        }
    }

    fn dispatch(
        &mut self,
        session: &mut Session,
        method: &str,
        params: &Map<String, Value>,
    ) -> Result<Value, RpcError> {
        match method {
            "initialize" => {
                if *session != Session::New {
                    return Err(RpcError::new(-32600, "Already initialized"));
                }
                let requested = required_string(params, "protocolVersion")?;
                let version = SUPPORTED_VERSIONS
                    .iter()
                    .copied()
                    .find(|version| *version == requested)
                    .unwrap_or(PROTOCOL_VERSION);
                *session = Session::Initializing(version);
                return Ok(json!({
                    "protocolVersion": version,
                    "serverInfo": {"name": "llmlang-server", "version": env!("CARGO_PKG_VERSION")},
                    "capabilities": {"tools": {}, "resources": {}},
                    "instructions": documentation::INSTRUCTIONS,
                }));
            }
            "ping" => return Ok(json!({})),
            _ if !matches!(session, Session::Ready(_)) => {
                return Err(RpcError::new(-32600, "Initialization required"));
            }
            _ => {}
        }
        match method {
            "tools/list" => Ok(json!({"tools": self.tools})),
            "tools/call" => {
                let name = required_string(params, "name")?;
                if !self
                    .tools
                    .iter()
                    .any(|tool| tool["name"].as_str() == Some(name))
                {
                    return Err(RpcError::new(-32602, "Unknown tool"));
                }
                let arguments = match params.get("arguments") {
                    None => json!({}),
                    Some(value) if value.is_object() => value.clone(),
                    Some(_) => return Err(INVALID_PARAMS),
                };
                Ok(tool_result(self.server.call(name, arguments)))
            }
            "resources/list" => Ok(json!({"resources": documentation::list()})),
            "resources/templates/list" => Ok(json!({"resourceTemplates": resource_templates()})),
            "resources/read" => {
                let uri = required_string(params, "uri")?;
                if let Some(path) = uri.strip_prefix(documentation::URI_PREFIX) {
                    return documentation::read(uri, path).ok_or_else(|| {
                        RpcError::resource(ServerError::new(
                            "MissingReference",
                            "Unknown documentation resource",
                        ))
                    });
                }
                let value = self.server.read_resource(uri).map_err(RpcError::resource)?;
                Ok(json!({"contents": [{
                    "uri": uri, "mimeType": "application/json", "text": value.to_string()
                }]}))
            }
            _ => Err(METHOD_NOT_FOUND),
        }
    }
}

fn required_string<'a>(params: &'a Map<String, Value>, key: &str) -> Result<&'a str, RpcError> {
    params
        .get(key)
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty())
        .ok_or(INVALID_PARAMS)
}

fn domain_error(error: &ServerError) -> Value {
    let mut result = json!({"code": error.code, "message": error.message});
    if let Some(verification) = &error.verification {
        result["verification"] = json!(verification);
    }
    result
}

fn tool_result(result: Result<Value, ServerError>) -> Value {
    match result {
        Ok(value) => json!({
            "content": [{"type": "text", "text": value.to_string()}],
            "structuredContent": value,
            "isError": false,
        }),
        Err(error) => json!({
            "content": [{"type": "text", "text": domain_error(&error).to_string()}],
            "isError": true,
        }),
    }
}

fn response(id: Value, result: Result<Value, RpcError>) -> Value {
    match result {
        Ok(value) => json!({"jsonrpc": "2.0", "id": id, "result": value}),
        Err(error) => json!({"jsonrpc": "2.0", "id": id, "error": error.response()}),
    }
}

fn parse_message(bytes: &[u8]) -> Result<Value, Value> {
    serde_json::from_slice(bytes)
        .map_err(|_| response(Value::Null, Err(RpcError::new(-32700, "Parse error"))))
}

fn record(properties: &[(&str, Value)], optional: &[&str], additional: bool) -> Value {
    let required: Vec<_> = properties
        .iter()
        .filter_map(|(key, _)| (!optional.contains(key)).then_some(*key))
        .collect();
    let properties: Map<String, Value> = properties
        .iter()
        .map(|(key, schema)| (key.to_string(), schema.clone()))
        .collect();
    json!({"type": "object", "properties": properties, "required": required, "additionalProperties": additional})
}

fn tool(name: &str, description: &str, input: Value, output: Value) -> Value {
    json!({"name": name, "description": description, "inputSchema": input, "outputSchema": output})
}

fn string() -> Value {
    json!({"type": "string", "minLength": 1})
}

fn cache_stats_schema() -> Value {
    let count = || json!({"type": "integer", "minimum": 0});
    let lookups = || record(&[("hits", count()), ("misses", count())], &[], false);
    record(&[
        ("direct_z3_checks_started", count()),
        ("generation", lookups()),
        ("verdicts", lookups()),
        ("native_cleanup_proofs", lookups()),
        ("certificates", record(&[("generated", count()), ("replayed", count())], &[], false)),
        ("verification_runs", record(&[
            ("package_rows", count()),
            ("local_rows", count()),
            ("certificates_rechecked", count()),
            ("solver_checks_avoided", count()),
            ("package_solver_checks_avoided", count()),
            ("lookups", lookups()),
        ], &[], false)),
    ], &["native_cleanup_proofs"], false)
}

fn revision() -> Value {
    json!({"type": "integer", "minimum": 0})
}

/// Wire schema of the non-blocking authoring advisories carried in the
/// `diagnostics` array of the apply_change_set result (ADR-074). The
/// candidate compatibility status is established only from immutable
/// identities; `not_checked` makes no equivalence claim.
fn duplicate_warning_schema() -> Value {
    let candidate = record(
        &[
            ("impl_hash", string()),
            ("function_signature_hash", string()),
            ("provided_contract_hash", string()),
            ("arch", json!({"type": "string", "pattern": "^[A-Za-z0-9_-]*$"})),
            ("os", json!({"type": "string", "pattern": "^[A-Za-z0-9_-]*$"})),
            ("exact_identity", json!({"type": "boolean"})),
            ("compatibility", json!({
                "enum": ["proven", "incompatible", "not_checked"],
                "description": "Established only from immutable identities: proven marks the exact ImplHash match; incompatible marks a differing signature or contract identity; not_checked marks the same body under a different target scope and claims no equivalence.",
            })),
            ("context", json!({"oneOf": [
                record(&[
                    ("package", string()),
                    ("version", string()),
                    ("interface", string()),
                ], &["interface"], false),
                {"type": "null"},
            ], "description":
                "Published location of the candidate among packages accessible to the caller: the package name, its binding version and, when a binding publishes the implementation, the interface name. Present only for a candidate with a published row; only names and versions are disclosed, never a body or contract content. Import that package and call through the qualified spelling or reuse the exact identity instead of staging a second copy."})),
        ],
        &["context"],
        false,
    );
    record(
        &[
            ("code", string()),
            ("severity", string()),
            ("body_hash", string()),
            ("candidates", json!({"type": "array", "items": candidate})),
            ("recommendation", string()),
        ],
        &[],
        false,
    )
}

fn nullable(schema: Value) -> Value {
    json!({"anyOf": [schema, {"type": "null"}]})
}

/// Wire schema of the diagnostic-only `changed_package_pins` report carried
/// by the verify and commit responses (plan item 070, ADR-073): the sorted
/// added, removed and changed `native_package` import pins of a unified
/// candidate relative to its workspace base snapshot. Diagnostic-only data —
/// it never fails a revision and is not a publication path.
fn package_pins_schema() -> Value {
    let names = || json!({"type": "array", "items": string()});
    json!({"oneOf": [
        record(&[
            ("available", json!({"const": true})),
            ("added", names()),
            ("removed", names()),
            ("changed", names()),
        ], &[], false),
        record(&[
            ("available", json!({"const": false})),
            ("reason", string()),
        ], &[], false),
    ], "description":
        "Report of the candidate's `native_package` import pins relative to the workspace base snapshot (unified candidates only; historical candidates carry no pin report): the sorted added, removed and changed library names, or `available: false` with a `reason` when the comparison could not run."})
}

fn object_ref() -> Value {
    json!({"oneOf": [
        string(),
        record(&[("local", string())], &[], false),
    ]})
}

fn operation(name: &str, fields: &[(&str, Value)], optional: &[&str]) -> Value {
    let mut properties = vec![("op", json!({"const": name}))];
    properties.extend_from_slice(fields);
    record(&properties, optional, false)
}

fn tuple(parts: &[Value]) -> Value {
    json!({
        "type": "array", "minItems": parts.len(), "maxItems": parts.len(),
        "prefixItems": parts,
    })
}

fn c_signature_schema() -> Value {
    let aliases = ["int", "size_t", "ssize_t", "off_t", "mode_t", "int_ptr",
                   "void_ptr", "const_void_ptr", "const_char_ptr"];
    let alias = json!({"enum": aliases});
    let default_or_alias = json!({"anyOf": [alias, {"type": "null"}]});
    let named_parameter = record(&[
        ("name", json!({"type": "string", "pattern": "^[A-Za-z_][A-Za-z0-9_]*$"})),
        ("alias", json!({"enum": aliases})),
    ], &["alias"], false);
    record(&[
        ("parameters", json!({"type": "array", "items": {"oneOf": [default_or_alias, named_parameter]}})),
        ("result", default_or_alias),
    ], &[], false)
}

fn body_schema() -> Value {
    let expression = || json!({"$ref": "#/$defs/expression"});
    let statement = || json!({"$ref": "#/$defs/statement"});
    let tag = |name: &str| json!({"const": name});
    let predicate = || json!({"$ref": "#/$defs/state_predicate"});
    let path = json!({"type": "array", "minItems": 1, "items": string()});
    json!({
        "state_predicate": {"oneOf": [
            record(&[("op", tag("bool")), ("value", json!({"type": "boolean"}))], &[], false),
            record(&[("op", tag("int")), ("value", json!({"type": "integer", "minimum": i64::MIN, "maximum": i64::MAX}))], &[], false),
            record(&[("op", tag("field")), ("role", string()), ("path", path),
                ("state", json!({"enum": ["current", "before", "after"]}))], &[], false),
            record(&[("op", tag("not")), ("operand", predicate())], &[], false),
            record(&[("op", tag("binary")),
                ("operator", json!({"enum": ["and", "or", "eq", "ne", "lt", "le", "gt", "ge", "add", "sub"]})),
                ("left", predicate()), ("right", predicate())], &[], false),
        ]},
        "expression": {"oneOf": [
            tuple(&[tag("i64"), json!({
                "type": "integer", "minimum": i64::MIN, "maximum": i64::MAX
            })]),
            tuple(&[tag("i8"), json!({"type":"integer", "minimum":i8::MIN, "maximum":i8::MAX})]),
            tuple(&[tag("i16"), json!({"type":"integer", "minimum":i16::MIN, "maximum":i16::MAX})]),
            tuple(&[tag("i32"), json!({"type":"integer", "minimum":i32::MIN, "maximum":i32::MAX})]),
            tuple(&[tag("u8"), json!({"type":"integer", "minimum":0, "maximum":u8::MAX})]),
            tuple(&[tag("u16"), json!({"type":"integer", "minimum":0, "maximum":u16::MAX})]),
            tuple(&[tag("u32"), json!({"type":"integer", "minimum":0, "maximum":u32::MAX})]),
            tuple(&[tag("u64"), json!({"type":"integer", "minimum":0, "maximum":u64::MAX})]),
            tuple(&[tag("bool"), json!({"type": "boolean"})]),
            tuple(&[tag("var"), string()]),
            tuple(&[
                tag("bin"),
                json!({"enum": ["+", "-", "*", "/", "==", "!=", "<", "<=", ">", ">="]}),
                expression(),
                expression(),
            ]),
            record(&[
                ("callee_impl_hash", object_ref()),
                ("required_contract_hash", object_ref()),
                ("arguments", json!({"type": "array", "items": expression()})),
            ], &[], false),
        ]},
        "statement": {"oneOf": [
            tuple(&[tag("let"), string(), expression()]),
            tuple(&[tag("return"), expression()]),
            tuple(&[tag("fail"), json!({"enum": ["ArithmeticOverflow", "DivisionByZero", "InvalidInput"]})]),
            tuple(&[
                tag("if"),
                expression(),
                json!({"type": "array", "minItems": 1, "items": statement()}),
                json!({"type": "array", "items": statement()}),
            ]),
        ]},
    })
}

fn operation_schema() -> Value {
    let kind = json!({"enum": ["requires", "ensures", "error_declaration", "error_guard", "process_case", "conversion_check", "syscall_boundary", "foreign_effect", "foreign_abi"]});
    let rule = record(
        &[
            ("kind", kind),
            ("error_label", string()),
            (
                "predicate",
                json!({"oneOf": [
                    {"type":"string"}, {"type":"boolean"},
                    record(&[("syscall_boundary", json!({"type": "object"}))], &[], false),
                    record(&[
                        ("variadic_after", json!({"type": "integer", "minimum": 1})),
                        ("pointer_only", json!({"type": "array", "items": {"type": "integer", "minimum": 0}, "uniqueItems": true})),
                    ], &["variadic_after", "pointer_only"], false),
                    record(&[("binding", string()), ("level", json!({"enum":["runtime","disable"]}))], &[], false),
                    record(&[
                        ("id", string()),
                        ("requirements", json!({"type":"array", "minItems":1, "uniqueItems":true, "items":string()})),
                        ("args", json!({"type":"array", "items":{"type":"string", "pattern":"^([0-9a-f]{2})*$"}})),
                        ("stdin", json!({"type":"string", "pattern":"^([0-9a-f]{2})*$"})),
                        ("stdout_sink", json!({"enum":["capture", "full", "broken_pipe"]})),
                        ("stdout", json!({"type":"string", "pattern":"^([0-9a-f]{2})*$"})),
                        ("stderr", json!({"type":"string", "pattern":"^([0-9a-f]{2})*$"})),
                        ("exit", json!({"oneOf":[{"type":"integer","minimum":0,"maximum":255},{"const":"nonzero"}]})),
                    ], &["stdout", "stderr"], false)
                ]}),
            ),
        ],
        &["error_label", "predicate"],
        false,
    );
    let put = |name: &str, columns: &[(&str, Value)], optional: &[&str]| {
        let mut fields = vec![
            ("id", string()),
            ("previous", nullable(string())),
            ("expected_hash", nullable(string())),
        ];
        fields.extend_from_slice(columns);
        let mut optional_fields = vec!["previous", "expected_hash"];
        optional_fields.extend_from_slice(optional);
        operation(name, &fields, &optional_fields)
    };
    let exact_structure = record(&[("struct_impl_hash", object_ref())], &[], false);
    let state_field = record(&[
        ("path", json!({"type": "array", "minItems": 1, "items": string()})),
        ("type", json!({"oneOf": [string(), exact_structure]})),
    ], &[], false);
    let role = record(&[
        ("name", string()),
        ("shape", json!({"oneOf": [
            record(&[("struct_impl_hash", object_ref())], &[], false),
            record(&[("fields", json!({"type": "array", "items": state_field}))], &[], false),
        ]})),
    ], &[], false);
    let import_declaration = record(&[
            ("abi", json!({"enum": [llmlang_spg::LINUX_X86_64_C_ABI, llmlang_spg::MACOS_AARCH64_C_ABI]})),
            ("symbol", json!({"type": "string", "pattern": "^[A-Za-z_][A-Za-z0-9_]*$"})),
            ("linkage", json!({"enum": ["static_archive", "system_library"]})),
            ("library", string()),
            ("effect", json!({"enum": ["acquire_descriptor", "close_descriptor", "read_prefix"]})),
            ("signature", c_signature_schema()),
        ], &["effect", "signature"], false);
    let mut function = put("put_function", &[
        ("signature", string()),
        ("canonical_body", json!({"oneOf": [
            json!({"type": "string", "minLength": 1, "description":
                "Canonical source body. On a unified candidate it must be a braced scalar source body: the server lowers it into the canonical AST and stores only the resolved AST, with qualified package calls resolved against the candidate's declared IMPORTS slots (the spelling is never kept as source text)."}),
            {"type": "array", "minItems": 1, "items": {"$ref": "#/$defs/statement"}},
            record(&[("foreign", json!({"oneOf": [
                record(&[("import", object_ref()), ("symbol", string())], &[], false),
                record(&[
                    ("library", string()),
                    ("type", json!({"enum": [
                        "shared_library_only", "shared_library_first",
                        "static_library_only", "static_library_first",
                    ]})),
                    ("symbol", json!({"type": "string", "pattern": "^[A-Za-z_][A-Za-z0-9_]*$"})),
                    ("callingConvention", json!({"const": "C"})),
                ], &[], false),
            ], "description":
                "Historical profiles declare the `import` reference shape. A unified-profile candidate declares the ADR-073 fields (a native-library import policy, the exact symbol and the C calling convention); the declaration must resolve its exact `(library, type)` IMPORTS row."}))], &[], false),
        ]})),
        ("c_import", {
            let mut declaration = import_declaration;
            declaration["description"] = json!(
                "Historical C import declaration; a unified-profile function cannot declare a C import.");
            declaration
        }),
        ("provided_contract", object_ref()),
        ("arch", json!({"type": "string", "pattern": "^[A-Za-z0-9_-]*$", "default": ""})),
        ("os", json!({"type": "string", "pattern": "^[A-Za-z0-9_-]*$", "default": ""})),
    ], &["arch", "os", "canonical_body", "c_import"]);
    function["oneOf"] = json!([{"required": ["canonical_body"]}, {"required": ["c_import"]}]);
    let import_provider = record(&[
        ("abi", json!({"enum": [llmlang_spg::LINUX_X86_64_C_ABI, llmlang_spg::MACOS_AARCH64_C_ABI]})),
        ("linkage", json!({"enum": ["static_archive", "system_library"]})),
        ("library", string()),
    ], &[], false);
    // The unified IMPORTS authoring shapes (plan item 101): one canonical
    // flat row keyed by `(library, type)`, with the optional exact version
    // pin. `put_import` creates the row or replaces it in place; the type
    // selects the linkage policy from the closed ADR-073 list.
    let import_type = json!({"enum": [
        "native_package", "shared_library_only", "shared_library_first",
        "static_library_only", "static_library_first",
    ]});
    let unified_import = operation("put_import", &[
        ("library", string()),
        ("type", import_type.clone()),
        ("version", json!({"type": "string", "minLength": 1, "description":
            "Exact selected version: the provider VersionHash for native_package, the stored native-library version for the native-library types."})),
    ], &["version"]);
    let remove_unified_import = operation("remove_import", &[
        ("library", string()), ("type", import_type),
    ], &[]);
    json!({"oneOf": [
        operation("set_version", &[
            ("version", json!({"type": "string", "description": "Label for the package's binding set. Optional for a unified candidate: it records an alias label for the historical resolver and human-readable listings and never enters the content-addressed identity."})),
            ("expected_version", nullable(string())),
        ], &[]),
        operation("pin_dependency", &[
            ("name", string()),
            ("version", json!({"type": "string", "description": "Exact binding version of the named dependency."})),
            ("expected_version", nullable(string())),
        ], &[]),
        operation("unpin_dependency", &[("name", string()), ("expected_version", string())], &[]),
        put("put_contract", &[
            ("rules", json!({"type": "array", "items": rule})),
            ("user_request_texts", json!({"type": "array", "items": {"type": "string"}})),
        ], &["user_request_texts"]),
        operation("put_state_contract", &[
            ("id", string()),
            ("kind", json!({"enum": ["structure", "domain"]})),
            ("state_signature", record(&[
                ("roles", json!({"type": "array", "minItems": 1, "items": role})),
                ("compatibility", json!({"enum": ["static", "runtime", "disabled"]})),
            ], &["compatibility"], false)),
            ("rules", json!({"type": "array", "items": record(&[
                ("kind", json!({"enum": ["invariant", "transition"]})),
                ("check_boundary", json!({"enum": ["write", "operation_exit", "transaction_commit"]})),
                ("predicate", json!({"$ref": "#/$defs/state_predicate"})),
            ], &[], false)})),
        ], &[]),
        function,
        operation("put_import", &[("id", string()), ("provider", import_provider)], &[]),
        unified_import,
        remove_unified_import,
        put("put_interface", &[
            ("name", string()), ("public_contract", object_ref()),
            ("signature", string()), ("function_signature_hash", string()),
        ], &["signature", "function_signature_hash"]),
        operation("put_export", &[
            ("interface", object_ref()),
            ("declaration", record(&[
                ("abi", json!({"const": llmlang_spg::LINUX_X86_64_C_ABI})),
                ("symbol", json!({"type": "string", "pattern": "^llmlang_c_[A-Za-z0-9_]+$"})),
                ("signature", c_signature_schema()),
            ], &["signature"], false)),
        ], &[]),
        operation("remove_export", &[("interface", object_ref())], &[]),
        operation("put_constant", &[
            ("id", string()), ("name", string()),
            ("type", json!({"enum": ["Bool", "I8", "I16", "I32", "I64", "U8", "U16", "U32", "U64"]})),
            ("value", json!({"oneOf": [
                {"type": "boolean"},
                {"type": "string", "pattern": "^(0|-?[1-9][0-9]*)$"}
            ]})),
        ], &[]),
        operation("put_enum", &[
            ("id", string()), ("name", string()),
            ("copy_policy", json!({"enum": ["copyable", "forbidden"]})),
            ("variants", json!({"type": "array", "minItems": 1, "items": record(&[
                ("name", string()), ("payload", json!({"type": "array", "items": string()})),
            ], &[], false)})),
        ], &[]),
        put("put_static_variable", &[
            ("name", json!({"type": "string", "pattern": "^[A-Za-z_][A-Za-z0-9_]*$"})),
            ("structure", object_ref()),
            ("canonical_initializer", json!({"type": "string", "minLength": 1,
                "description": "Unified packages only. Supply a closed literal in declaration order, such as Pair { first: 0, second: 1 }. To replace a declaration supply previous and expected_hash."})),
        ], &[]),
        operation("put_structure", &[
            ("id", string()), ("name", string()),
            ("fields", json!({"type": "array", "items": record(&[
                ("name", string()),
                ("type", json!({"oneOf": [
                    string(),
                    record(&[("struct_impl_hash", object_ref())], &[], false),
                    record(&[("constant_hash", object_ref())], &[], false),
                ]})),
            ], &[], false)})),
            ("parents", json!({"type": "array", "items": record(&[
                ("name", string()), ("struct_impl_hash", object_ref()),
            ], &[], false)})),
            ("copy_policy", json!({"enum": ["copyable", "forbidden"]})),
            ("cleanup", json!({"type": "string", "pattern": "^[A-Za-z_][A-Za-z0-9_]*$"})),
            ("resource", record(&[
                ("field", string()),
                ("profile", json!({"enum": ["linux_file_descriptor", "darwin_file_descriptor"]})),
            ], &[], false)),
            ("contract_hash", object_ref()),
        ], &["cleanup", "contract_hash", "resource"]),
        operation("bind_structure", &[
            ("name", string()), ("structure", object_ref()), ("expected_structure", nullable(string())),
            ("arch", json!({"type": "string", "pattern": "^[A-Za-z0-9_-]*$", "default": ""})),
            ("os", json!({"type": "string", "pattern": "^[A-Za-z0-9_-]*$", "default": ""})),
        ], &["arch", "os"]),
        operation("unbind_structure", &[
            ("name", string()), ("expected_structure", string()),
            ("arch", json!({"type": "string", "pattern": "^[A-Za-z0-9_-]*$", "default": ""})),
            ("os", json!({"type": "string", "pattern": "^[A-Za-z0-9_-]*$", "default": ""})),
        ], &["arch", "os"]),
        operation("bind", &[
            ("interface", object_ref()), ("implementation", object_ref()), ("expected_implementation", nullable(string())),
            ("arch", json!({"type": "string", "pattern": "^[A-Za-z0-9_-]*$", "default": ""})),
            ("os", json!({"type": "string", "pattern": "^[A-Za-z0-9_-]*$", "default": ""})),
        ], &["arch", "os"]),
        operation("unbind", &[("name", string()), ("expected_implementation", string()),
            ("arch", json!({"type": "string", "pattern": "^[A-Za-z0-9_-]*$", "default": ""})),
            ("os", json!({"type": "string", "pattern": "^[A-Za-z0-9_-]*$", "default": ""})),
        ], &["arch", "os"]),
        operation("set_entry_point", &[
            ("implementation", nullable(object_ref())), ("expected_implementation", nullable(string())),
        ], &[]),
        operation("remove_object", &[
            ("table", json!({"enum": ["contracts", "functions", "imports", "interfaces", "static_variables"]})),
            ("identity", string()), ("expected_hash", string()),
        ], &[]),
    ]})
}

fn change_set_schema() -> Value {
    let mut schema = record(
        &[
            ("workspace_id", string()),
            ("expected_revision", revision()),
            ("idempotency_key", string()),
            (
                "operations",
                json!({"type": "array", "minItems": 1, "items": operation_schema()}),
            ),
        ],
        &[],
        false,
    );
    schema["$defs"] = body_schema();
    schema
}

fn spg_inspection_tool() -> Value {
    let mut input = record(
        &[
            ("snapshot_id", string()),
            ("workspace_id", string()),
            ("mode", json!({"enum": ["raw", "inline"], "default": "raw"})),
            ("table", string()),
            ("key", string()),
            ("include_record_graph", json!({"type": "boolean", "default": false})),
        ],
        &["snapshot_id", "workspace_id", "mode", "table", "key", "include_record_graph"],
        false,
    );
    input["dependentRequired"] = json!({"key": ["table"]});
    input["oneOf"] = json!([
        {"not": {"anyOf": [
            {"required": ["snapshot_id"]},
            {"required": ["workspace_id"]},
            {"required": ["table"]},
        ]}},
        {"required": ["snapshot_id"], "not": {"required": ["workspace_id"]}},
        {"required": ["workspace_id"], "not": {"required": ["snapshot_id"]}},
    ]);
    let package = record(
        &[
            ("name", string()),
            ("version", string()),
            ("snapshot_id", string()),
        ],
        &[],
        false,
    );
    let node = record(
        &[
            ("id", string()),
            ("name", string()),
            ("package", string()),
            ("package_level", json!({"type": "integer", "minimum": 0})),
        ],
        &[],
        true,
    );
    let edge = record(
        &[
            ("caller", string()),
            ("callee", string()),
            ("required_contract_hash", string()),
        ],
        &[],
        true,
    );
    let call_graph = record(
        &[
            ("nodes", json!({"type": "array", "items": node})),
            ("edges", json!({"type": "array", "items": edge})),
        ],
        &[],
        true,
    );
    let inspection = record(
        &[
            ("name", string()),
            ("version", nullable(string())),
            ("revision", revision()),
            ("manifest", json!({"type": "object"})),
            (
                "tables",
                json!({"type": "object", "additionalProperties": {
                    "type": "object", "additionalProperties": {"type": "object"}
                }}),
            ),
            ("call_graph", call_graph),
            ("record_graph", json!({"type": "object"})),
            ("record_graph_error", string()),
        ],
        &["revision", "record_graph", "record_graph_error"],
        true,
    );
    tool(
        "inspect_spg",
        "List published package snapshots or inspect the SPG tables and call graph of a snapshot or workspace. Inline mode resolves function signatures, contracts, and verification records. For a full raw selection, include_record_graph adds typed references between records and their pinned dependency targets.",
        input,
        json!({"type": "object", "oneOf": [
            record(&[("packages", json!({"type": "array", "items": package}))], &[], false),
            inspection,
        ]}),
    )
}

fn parameter_discovery_tool() -> Value {
    let scope = json!({"oneOf": [
        record(&[("snapshot_id", string())], &[], false),
        record(&[("workspace_id", string()), ("expected_revision", revision())], &[], false),
    ]});
    let kind = json!({"oneOf": [
        record(&[("descriptor", json!({"type": ["string", "object", "array"]}))], &[], false),
        record(&[("name", string())], &[], false),
    ]});
    let parameter = record(&[
        ("type", kind),
        ("passing", json!({"enum": ["any", "value", "shared", "exclusive"], "default": "any"})),
    ], &["passing"], false);
    let matched = record(&[
        ("package_name", string()),
        ("binding_version", string()),
        ("interface_name", string()),
        ("impl_hash", string()),
        ("function_signature_hash", string()),
        ("function_signature_content", string()),
        ("contract_hash", string()),
    ], &["binding_version", "interface_name"], false);
    let mut definition = tool(
        "find_functions_by_parameter_types",
        "Find visible concrete functions in a pinned snapshot or workspace revision by their whole parameter type multiset. Results retain the original signature order and exact function and contract identities. Omit target to search portable selections.",
        record(&[
            ("scope", scope),
            ("parameters", json!({"type": "array", "items": parameter})),
            ("target", string()),
            ("limit", json!({"type": "integer", "minimum": 1, "maximum": 100, "default": 50})),
            ("cursor", string()),
        ], &["target", "limit", "cursor"], false),
        record(&[
            ("matches", json!({"type": "array", "items": matched})),
            ("next_cursor", string()),
        ], &["next_cursor"], false),
    );
    definition["annotations"] = json!({"readOnlyHint": true});
    definition
}

fn tools() -> Vec<Value> {
    let workspace = || {
        record(
            &[
                ("workspace_id", string()),
                ("base_snapshot", string()),
                ("revision", revision()),
            ],
            &[],
            true,
        )
    };
    let mutation = || {
        record(
            &[
                ("workspace_id", string()),
                ("expected_revision", revision()),
                (
                    "run_process_cases",
                    json!({"type":"boolean","default":false}),
                ),
            ],
            &["run_process_cases"],
            false,
        )
    };
    let object = || json!({"type": "object"});
    vec![
        tool(
            "create_package",
            "Open an empty in-memory scalar workspace. See llmlang://doc/server.md.",
            {
                let mut fields = vec![("name", string()), ("language_version", string())];
                if cfg!(feature = "unified-conformance") {
                    fields.push(("unified", json!({"type": "boolean", "description":
                        "Exercise unified profile conformance on 2.5.8.1.1."})));
                }
                record(&fields, &["unified"], false)
            },
            workspace(),
        ),
        tool(
            "import_package",
            "Read and validate a committed package and its selected binding version.",
            record(&[("path", string()), ("expected_snapshot_id", json!({
                "type": "string", "description": "Current snapshot ID required to replace a unified publication."
            }))], &["expected_snapshot_id"], false),
            record(
                &[
                    ("snapshot_id", string()),
                    ("version", string()),
                    ("versions", json!({"type": "array"})),
                ],
                &[],
                true,
            ),
        ),
        tool(
            "open_workspace",
            "Open an isolated workspace on an immutable snapshot.",
            record(&[("snapshot_id", string())], &[], false),
            workspace(),
        ),
        tool(
            "inspect_workspace",
            "Inspect a workspace revision, package selection, and graph views.",
            record(&[("workspace_id", string())], &[], false),
            record(
                &[
                    ("workspace_id", string()),
                    ("base_snapshot", string()),
                    ("revision", revision()),
                    ("state", string()),
                    ("manifest", object()),
                    ("exports", json!({})),
                    ("entry_point", json!({})),
                ],
                &[],
                true,
            ),
        ),
        spg_inspection_tool(),
        parameter_discovery_tool(),
        tool(
            "apply_change_set",
            "Validate and apply a batch to an exact workspace revision.",
            change_set_schema(),
            record(
                &[
                    ("workspace_id", string()),
                    ("revision", revision()),
                    ("identities", object()),
                    (
                        "affected_functions",
                        json!({"type": "array", "items": string()}),
                    ),
                    (
                        "diagnostics",
                        json!({
                            "type": "array",
                            "items": duplicate_warning_schema(),
                            "description": "Non-blocking authoring advisories; currently DuplicateFunctionBody duplicate recommendations (ADR-074). They never reject a change set and require no waiver.",
                        }),
                    ),
                ],
                &[],
                true,
            ),
        ),
        tool(
            "verify_workspace",
            "Verify an exact workspace revision and record the results.",
            mutation(),
            record(
                &[
                    ("workspace_id", string()),
                    ("revision", revision()),
                    ("report", object()),
                    (
                        "publication_projection",
                        json!({"type": "object", "description":
                            "Diagnostic-only ADR-075 membership projection: `available: true` with the stamped `version_hash` and canonical `projection`, or `available: false` with a `reason`; `build_closures` reports the per-target required build closure. Never written to the wire or a publication path."}),
                    ),
                    ("changed_package_pins", package_pins_schema()),
                    ("cache_stats", cache_stats_schema()),
                    ("run_ids", json!({"type": "array", "items": string()})),
                    (
                        "failures",
                        json!({"type": "array", "items": {
                            "type": "object",
                            "required": ["kind", "contract_role", "function", "contract", "evidence"],
                            "properties": {
                                "kind": {"enum": ["body-postcondition", "provider-precondition",
                                    "provider-guarantee", "callee-precondition", "empty-domain", "process-case", "narrowing-range"]},
                                "contract_role": {"enum": ["provided", "public_or_required", "required"]},
                                "function": {"type": "object"}, "contract": {"type": "object"},
                                "evidence": {"type": "object"}, "comparison_contract": {"type": "object"},
                                "callee": {"type": "object"}
                            },
                            "additionalProperties": false
                        }}),
                    ),
                ],
                &["changed_package_pins", "run_ids"],
                true,
            ),
        ),
        tool(
            "commit_workspace",
            "Verify and publish a workspace under its package name and binding version.",
            mutation(),
            record(
                &[
                    ("snapshot_id", json!({"type": "string", "minLength": 1, "description":
                        "Content-derived Snapshot ID. A unified destination follows the Snapshot ID, so republishing identical content reuses the published package instead of conflicting."})),
                    ("version", nullable(json!({"type": "string", "description":
                        "Binding-version alias label recorded by `set_version`; null when the unified publication never set one. A unified publication does not require a label — the identity follows the content-addressed Snapshot ID and VersionHash."}))),
                    ("version_hash", json!({"type": "string", "description":
                        "Content-addressed VersionHash stamped into the published VERSIONS row (unified publications); absent for a historical publication."})),
                    ("changed_package_pins", package_pins_schema()),
                    ("package_path", string()),
                    ("revision", revision()),
                    ("cache_stats", cache_stats_schema()),
                ],
                &["version_hash", "changed_package_pins"],
                true,
            ),
        ),
        tool(
            "build_package",
            "Build a selected snapshot for a supported target.",
            record(
                &[("snapshot_id", string()), ("target", string()),
                  ("expected_dependencies", json!({"type": "array", "description":
                      "Use the resolved_dependencies receipt from an earlier unified build for exact replay."})),
                  ("artifact_kind", json!({"enum": ["native", "c_shared"]})),
                  ("runtime_profile", json!({"enum": ["auto", "independent"]})),
                  ("optimize", json!({"type": "boolean"})),
                  ("pinned_heavy_loop", json!({"type": "string", "description":
                      "Opt in to the experimental pinned countdown for this fully qualified export."})),
                  ("pinned_heavy_quantum_ns", json!({"type": "integer", "enum": [100_000, 200_000],
                      "description": "CPU nanoseconds for a rotating pinned countdown, default 200000."})),
                  ("pinned_heavy_policy", json!({"enum": ["fifo", "uniform", "fair-share"],
                      "description": "Explicit one-worker policy for an opted-in pinned countdown."}))],
                &["expected_dependencies", "artifact_kind", "runtime_profile", "optimize",
                  "pinned_heavy_loop", "pinned_heavy_quantum_ns", "pinned_heavy_policy"],
                false,
            ),
            record(
                &[
                    ("artifact", string()),
                    ("debug_artifact", string()),
                    ("header", string()),
                    ("runtime_provider", record(&[("soname", string()), ("artifact", string())], &[], false)),
                    ("snapshot_id", string()),
                    ("target", string()),
                ],
                &["debug_artifact", "header", "runtime_provider"],
                true,
            ),
        ),
    ]
}

fn resource_templates() -> Value {
    json!([
        {"name": "workspace", "uriTemplate": "llmlang://workspace/{workspace_id}", "mimeType": "application/json"},
        {"name": "workspace_object", "uriTemplate": "llmlang://workspace/{workspace_id}/object/{table}/{id}", "mimeType": "application/json"},
        {"name": "snapshot_object", "uriTemplate": "llmlang://snapshot/{snapshot_id}/object/{table}/{id}", "mimeType": "application/json"},
        {"name": "verification", "uriTemplate": "llmlang://workspace/{workspace_id}/verification/{revision}", "mimeType": "application/json"}
    ])
}

fn run(options: Options) -> Result<(), String> {
    if let Mode::Migrate(format) = options.mode {
        let state_dir = options.state_dir.as_deref().ok_or("--state-dir is required")?;
        let result = Server::migrate(state_dir, format).map_err(|error| error.to_string())?;
        println!("{result}");
        return Ok(());
    }
    if let Mode::MigrateUnified { evidence, scope } = options.mode {
        let state_dir = options.state_dir.as_deref().ok_or("--state-dir is required")?;
        let document = match &evidence {
            Some(path) => {
                let text = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
                // EV-1: the document bytes are canonical JSON. A single
                // trailing newline is the file convention and does not
                // participate.
                let trimmed = text.strip_suffix('\n').unwrap_or(&text);
                let document: Value = serde_json::from_str(trimmed)
                    .map_err(|error| format!("migration evidence document: {error}"))?;
                if serde_json::to_string(&document).map_err(|error| error.to_string())? != trimmed
                {
                    return Err("migration evidence document is not canonical JSON".into());
                }
                Some(document)
            }
            None => None,
        };
        let result = Server::migrate_unified_copy(state_dir, document.as_ref(), scope.as_deref())
            .map_err(|error| error.to_string())?;
        println!("{result}");
        return Ok(());
    }
    let temporary_directory;
    let state_dir = match options.state_dir.as_deref() {
        Some(path) => path,
        None => {
            temporary_directory = tempfile::Builder::new()
                .prefix("llmlang-server-")
                .permissions(Permissions::from_mode(0o700))
                .tempdir()
                .map_err(|error| error.to_string())?;
            temporary_directory.path()
        }
    };
    let server = Server::open_with_store(state_dir, options.state_store)
        .map_err(|error| format!("{}: {}", error.code, error.message))?;
    let adapter = Adapter {
        server,
        tools: tools(),
    };
    http::serve(
        adapter,
        options.listen.unwrap_or(([127, 0, 0, 1], 8765).into()),
        state_dir,
        options.state_store,
    )
}

fn main() -> ExitCode {
    match Options::parse() {
        Ok(None) => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        Ok(Some(options)) => match run(options) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("llmlang-server: {error}");
                ExitCode::FAILURE
            }
        },
        Err(error) => {
            eprintln!("llmlang-server: {error}\n{USAGE}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options(args: &[&str]) -> Result<Option<Options>, String> {
        Options::parse_from(args.iter().map(OsString::from))
    }

    #[test]
    fn bare_invocation_is_rejected() {
        let error = options(&[]).unwrap_err();
        assert!(
            error.contains(
                "no mode selected: pass --daemon (HTTP transport), --migrate-vN-copy or --migrate-unified-copy",
            ),
            "{error}"
        );
    }

    #[test]
    fn stdio_flag_is_unknown() {
        let error = options(&["--stdio", "--state-dir", "state"]).unwrap_err();
        assert!(error.contains("unexpected argument --stdio"), "{error}");
    }

    #[test]
    fn listen_requires_daemon() {
        let error = options(&["--state-dir", "state", "--listen", "127.0.0.1:9000"]).unwrap_err();
        assert!(error.contains("--listen requires --daemon"), "{error}");
    }

    #[test]
    fn daemon_defaults_to_the_memory_store_without_a_state_dir() {
        let parsed = options(&["--daemon"]).unwrap().unwrap();
        assert!(matches!(parsed.mode, Mode::Daemon));
        assert_eq!(parsed.state_dir, None);
        assert_eq!(parsed.state_store, StateStore::Memory);
    }

    #[test]
    fn daemon_mode_parses_without_listen_address() {
        let parsed = options(&["--daemon", "--state-dir", "state"])
            .unwrap()
            .unwrap();
        assert!(matches!(parsed.mode, Mode::Daemon));
        assert_eq!(parsed.listen, None);
    }

    #[test]
    fn daemon_mode_parses_listen_address() {
        let parsed = options(&[
            "--state-dir",
            "state",
            "--daemon",
            "--listen",
            "127.0.0.1:9000",
        ])
        .unwrap()
        .unwrap();
        assert!(matches!(parsed.mode, Mode::Daemon));
        assert_eq!(
            parsed.listen,
            Some(SocketAddr::from(([127, 0, 0, 1], 9000)))
        );
    }

    #[test]
    fn migrate_modes_parse() {
        for (flag, format) in [
            ("--migrate-v6-copy", 6u8),
            ("--migrate-v7-copy", 7),
            ("--migrate-v8-copy", 8),
            ("--migrate-v9-copy", 9),
            ("--migrate-v10-copy", 10),
            ("--migrate-v11-copy", 11),
        ] {
            let parsed = options(&[flag, "--state-dir", "state"]).unwrap().unwrap();
            assert!(
                matches!(parsed.mode, Mode::Migrate(actual) if actual == format),
                "{flag}"
            );
        }
    }

    #[test]
    fn unified_migration_mode_parses_with_evidence_and_scope() {
        let parsed = options(&["--migrate-unified-copy", "--state-dir", "state"])
            .unwrap()
            .unwrap();
        assert!(matches!(
            parsed.mode,
            Mode::MigrateUnified { evidence: None, scope: None }
        ));
        assert_eq!(parsed.state_store, StateStore::Json);
        let parsed = options(&[
            "--migrate-unified-copy",
            "--state-dir",
            "state",
            "--migration-scope",
            "builtin@0.4.32,stdlib@0.9.42",
        ])
        .unwrap()
        .unwrap();
        match parsed.mode {
            Mode::MigrateUnified { evidence: None, scope: Some(scope) } => {
                assert_eq!(
                    scope,
                    vec![
                        ("builtin".to_owned(), "0.4.32".to_owned()),
                        ("stdlib".to_owned(), "0.9.42".to_owned()),
                    ]
                );
            }
            other => panic!("unexpected mode {other:?}"),
        }
        // The evidence and scope options belong to the unified migration
        // mode only.
        let error = options(&["--daemon", "--migration-scope", "a@1"]).unwrap_err();
        assert!(
            error.contains("--migration-evidence and --migration-scope require --migrate-unified-copy"),
            "{error}"
        );
        let error = options(&["--migrate-unified-copy", "--migration-scope", "a"]).unwrap_err();
        assert!(error.contains("name@label pairs"), "{error}");
    }
}
