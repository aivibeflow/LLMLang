mod documentation;
mod http;
mod mcp_schema;
mod prompts;
mod strict_json;

use llmlang_server::{Server, ServerError, StateStore, VerificationPolicy};
use serde_json::{json, Map, Value};
use std::env;
use std::ffi::OsString;
use std::fs::Permissions;
use std::net::SocketAddr;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const PROTOCOL_VERSION: &str = "2025-11-25";
const SUPPORTED_VERSIONS: &[&str] = &[PROTOCOL_VERSION];
const USAGE: &str = "Usage: llmlang-server --daemon [--state-dir PATH]
  --config PATH                JSON file with the default verification_policy for import, verify and commit
  --state-store STORE          memory (default); sqlite is disabled
  --state-dir PATH             Optional private directory for workspace artifacts
  --packages-dir PATH          Unified package directory; defaults to packages if present
  --daemon [--listen IP:PORT]   Serve MCP at /mcp and the SPG inspector at /spg (default 127.0.0.1:8765)

For MCP authoring use prompts/list, prompts/get and llmlang://doc/server.md.
Check tools/list for the active profile before creating a workspace.";

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    verification_policy: VerificationPolicy,
}

impl Config {
    fn load(path: &Path) -> Result<Self, String> {
        let bytes = std::fs::read(path)
            .map_err(|error| format!("cannot read --config {}: {error}", path.display()))?;
        let invalid = |error| format!("invalid --config {}: {error}", path.display());
        let value = strict_json::from_slice(&bytes).map_err(invalid)?;
        if !value["verification_policy"].is_string() {
            return Err(format!("--config {} requires a verification_policy string", path.display()));
        }
        serde_json::from_value(value).map_err(invalid)
    }
}

#[derive(Debug)]
struct Options {
    config: Option<PathBuf>,
    state_dir: Option<PathBuf>,
    packages_dir: Option<PathBuf>,
    state_store: StateStore,
    listen: Option<SocketAddr>,
}

impl Options {
    fn parse() -> Result<Option<Self>, String> {
        Self::parse_from(env::args_os().skip(1))
    }

    fn parse_from(args: impl IntoIterator<Item = OsString>) -> Result<Option<Self>, String> {
        let mut args = args.into_iter();
        let mut config = None;
        let mut state_dir = None;
        let mut packages_dir = None;
        let mut state_store = None;
        let mut daemon = false;
        let mut listen = None;
        while let Some(flag) = args.next() {
            match flag.to_str() {
                Some("--help" | "-h") => return Ok(None),
                Some("--config") if config.is_none() => {
                    config = Some(PathBuf::from(args.next().ok_or("missing --config path")?));
                }
                Some("--state-dir") if state_dir.is_none() => {
                    state_dir = Some(PathBuf::from(args.next().ok_or("missing state directory")?));
                }
                Some("--packages-dir") if packages_dir.is_none() => {
                    packages_dir = Some(PathBuf::from(args.next().ok_or("missing packages directory")?));
                }
                Some("--state-store") if state_store.is_none() => {
                    let value = args.next().ok_or("missing state store")?;
                    state_store = Some(parse_state_store(value.to_str())?);
                }
                Some("--daemon") if !daemon => daemon = true,
                Some("--listen") if listen.is_none() => {
                    listen = Some(
                        args.next()
                            .ok_or("missing listen address")?
                            .to_str()
                            .and_then(|address| address.parse().ok())
                            .ok_or("--listen requires an IP:PORT address")?,
                    );
                }
                _ => return Err(format!("unexpected argument {}", flag.to_string_lossy())),
            }
        }
        if listen.is_some() && !daemon {
            return Err("--listen requires --daemon".into());
        }
        let state_store = match state_store {
            Some(store) => store,
            None => match env::var_os("LLMLANG_STATE_STORE") {
                Some(value) => parse_state_store(value.to_str())?,
                None => StateStore::default(),
            },
        };
        if !daemon {
            return Err("no mode selected: pass --daemon (HTTP transport)".into());
        }
        Ok(Some(Self {
            config,
            state_dir,
            packages_dir,
            state_store,
            listen,
        }))
    }
}

fn parse_state_store(value: Option<&str>) -> Result<StateStore, String> {
    match value {
        Some("memory") => Ok(StateStore::Memory),
        Some("sqlite") => Err("SQLite state storage is disabled".into()),
        _ => Err("state store must be memory".into()),
    }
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
                    "capabilities": {"tools": {}, "resources": {}, "prompts": {}},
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
            "prompts/list" => prompts::list(params),
            "prompts/get" => prompts::get(params),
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
        Err(error) => {
            let detail = domain_error(&error);
            json!({
                "content": [{"type": "text", "text": detail.to_string()}],
                "_meta": {"llmlang/toolError": detail},
                "isError": true,
            })
        }
    }
}

fn response(id: Value, result: Result<Value, RpcError>) -> Value {
    match result {
        Ok(value) => json!({"jsonrpc": "2.0", "id": id, "result": value}),
        Err(error) => json!({"jsonrpc": "2.0", "id": id, "error": error.response()}),
    }
}

fn parse_message(bytes: &[u8]) -> Result<Value, Value> {
    strict_json::from_slice(bytes)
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
    json!({"name": name, "description": description, "inputSchema": input, "outputSchema": mcp_schema::output(name, output)})
}

fn string() -> Value {
    json!({"type": "string", "minLength": 1})
}

fn package_name() -> Value {
    json!({"type": "string", "minLength": 1, "not": {"pattern": "[^ -~]"},
        "description": "Package name containing only printable ASCII characters."})
}

fn cache_stats_schema() -> Value {
    let count = || json!({"type": "integer", "minimum": 0});
    let lookups = || record(&[("hits", count()), ("misses", count())], &[], false);
    record(&[
        ("direct_z3_checks_started", count()),
        ("generation", lookups()),
        ("generation_disk", lookups()),
        ("boogie_batches_started", count()),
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
            ("impl_hash", mcp_schema::digest()),
            ("function_signature_hash", mcp_schema::digest()),
            ("provided_contract_hash", mcp_schema::digest()),
            ("arch", json!({"type": "string", "pattern": "^[A-Za-z0-9_-]*$"})),
            ("os", json!({"type": "string", "pattern": "^[A-Za-z0-9_-]*$"})),
            ("exact_identity", json!({"type": "boolean"})),
            ("compatibility", json!({
                "enum": ["proven", "incompatible", "not_checked"],
                "description": "proven means an exact ImplHash match. incompatible means a different signature or contract identity. not_checked means the same BodyHash, signature and contract with different canonical text or target scope. It makes no equivalence claim.",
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
            ("code", json!({"const":"DuplicateFunctionBody"})),
            ("severity", json!({"const":"warning"})),
            ("body_hash", mcp_schema::digest()),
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
/// candidate relative to its workspace base publication. Diagnostic-only data —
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
        "Report of the candidate's `native_package` import pins relative to the workspace base publication (unified candidates only; historical candidates carry no pin report): the sorted added, removed and changed library names, or `available: false` with a `reason` when the comparison could not run."})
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

// Sum constructors spend one level. A record shares its remaining
// depth with each field, including at depth zero.
fn case_literal_schema(depth: usize) -> Value {
    let mut arms = vec![
        json!({"type":"boolean"}),
        json!({"type":"integer","minimum":i64::MIN,"maximum":u64::MAX}),
    ];
    if depth > 0 {
        let child = json!({"$ref":format!("#/$defs/case_literal_{}", depth - 1)});
        arms.extend([
            record(&[("some", child.clone())], &[], false),
            record(&[("none", json!({"const":true}))], &[], false),
            record(&[("ok", child.clone())], &[], false),
            record(&[("err", child)], &[], false),
        ]);
    }
    arms.push(record(&[("record", json!({"$ref":format!("#/$defs/case_record_{depth}")}))], &[], false));
    json!({"oneOf":arms})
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
    let limit = record(
        &[
            ("kind", json!({"const":"only_features"})),
            ("allowed_features", json!({"type":"array","items":{"enum":llmlang_spg::capabilities::NAMES},"uniqueItems":true})),
        ],
        &[],
        false,
    );
    let scheduling = record(&[
        ("kind", json!({"const":"scheduling_effects"})),
        ("predicate", json!({"type":"string","description":"ADR-070 effects clause, e.g. effects { allows() }"})),
    ], &[], false);
    let literal = case_literal_schema(llmlang_spg::MAX_FUNCTION_CASE_DEPTH);
    let case = record(&[
        ("kind", json!({"const":"function_case"})),
        ("predicate", record(&[
            ("args", json!({"type":"array","items":literal})),
            ("expect", json!({"oneOf":[
                record(&[("ok", literal)], &[], false),
                record(&[("error", string())], &[], false),
            ]})),
        ], &[], false)),
    ], &[], false);
    let rule = json!({"oneOf":[rule,limit,scheduling,case]});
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
    let signature = |description: &str| {
        let mut schema = string();
        schema["description"] = json!(description);
        schema
    };
    let mut function = put("put_function", &[
        ("signature", signature(
            "Concrete implementation signature. Use exact structure declarations or resolve Structure<pkg.Record> at authoring.",
        )),
        ("canonical_body", json!({"oneOf": [
            json!({"type": "string", "minLength": 1, "description":
                "Canonical source body. Unified candidates accept supported braced implementations and printed extern declarations. For a unified foreign function, inline inspect_spg returns the reusable put_function fields in foreign_source."}),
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
                    ("callingConvention", json!({"enum": [
                        llmlang_spg::abi_contract::C_CALLING_CONVENTION,
                        llmlang_spg::abi_contract::WIN64_CALLING_CONVENTION,
                    ]})),
                ], &[], false),
            ], "description":
                "Historical profiles declare the `import` reference shape. Unified declarations select an exact (library, type) row and a calling convention per symbol. C uses the target default. Win64 requires Linux x86_64 and a fixed signature of 32- or 64-bit integers, with Unit also allowed as the result."}))], &[], false),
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
            ("rules", json!({"type": "array", "items": {"oneOf": [record(&[
                ("kind", json!({"enum": ["invariant", "transition"]})),
                ("check_boundary", json!({"enum": ["write", "operation_exit", "transaction_commit"]})),
                ("predicate", json!({"$ref": "#/$defs/state_predicate"})),
            ], &[], false), limit]}})),
        ], &[]),
        function,
        operation("put_import", &[("id", string()), ("provider", import_provider)], &[]),
        unified_import,
        remove_unified_import,
        put("put_interface", &[
            ("name", string()), ("public_contract", object_ref()),
            ("signature", signature(
                "Unified interfaces require this prototype or function_signature_hash. Edition 2.5.8.1.1 permits StructureByName<pkg.Record> for selection by version and target ABI.",
            )),
            ("function_signature_hash", string()),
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
        // The current static constructor names a local layout and type.
        // Binding a public structure type remains a separate capability.
        operation("put_structure_layout", &[
            ("id", string()), ("structure", object_ref()),
            ("target_abi_profile", record(&[
                ("abi", json!({"type":"string", "pattern":"^[^:]+$"})),
                ("version", json!({"type":"integer", "minimum":1, "maximum":u64::MAX})),
            ], &[], false)),
            ("fields", json!({"type":"array", "items":record(&[
                ("name", string()),
                ("options", json!({"type":"array", "items":{"oneOf":[
                    record(&[("byte_order", json!({"enum":["le","be","net","host"]}))], &[], false),
                    record(&[("layout_hash", object_ref())], &[], false),
                ]}})),
            ], &[], false)})),
        ], &["fields"]),
        operation("put_structure_type", &[("id", string()), ("layout", object_ref())], &[]),
        put("put_static_variable", &[
            ("name", json!({"type": "string", "pattern": "^[A-Za-z_][A-Za-z0-9_]*$"})),
            ("structure", object_ref()),
            ("canonical_initializer", json!({"type": "string", "minLength": 1,
                "description": "Unified packages only. Supply call(\"implementation_hash\", \"required_contract_hash\") with full pins for a pure nullary exact structure constructor. To replace a declaration supply previous and expected_hash."})),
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
    // A one-key sum is a literal, not shorthand for a field called
    // some/none/ok/err. Flat paths still address fields with these names.
    let field = r"[A-Za-z_][A-Za-z0-9_]*(?:\[(?:0|[1-9][0-9]*)\])*";
    for depth in 0..=llmlang_spg::MAX_FUNCTION_CASE_DEPTH {
        let value = json!({"$ref":format!("#/$defs/case_record_value_{depth}")});
        schema["$defs"][format!("case_literal_{depth}")] = case_literal_schema(depth);
        schema["$defs"][format!("case_record_{depth}")] = json!({
            "type":"object",
            "description":"Record fields as paths such as left.x and a[0], or nested objects and arrays.",
            "propertyNames":{"pattern":format!(r"^{field}(?:\.{field})*$")},
            "additionalProperties":value
        });
        schema["$defs"][format!("case_record_value_{depth}")] = json!({
            "if":{"type":"object","not":{
                "maxProperties":1,"propertyNames":{"enum":["some","none","ok","err"]}
            }},
            "then":{"$ref":format!("#/$defs/case_record_{depth}"),"minProperties":1},
            "else":{"oneOf":[
                {"$ref":format!("#/$defs/case_literal_{depth}")},
                {"type":"array","minItems":1,"items":value}
            ]}
        });
    }
    schema
}

/// Unified tools select the live package by name. A historical request
/// cannot also select a live publication or specify unified build pins.
fn package_scope(mut schema: Value) -> Value {
    let fields = schema["properties"].as_object_mut().expect("package schema");
    fields.remove("snapshot_id");
    let required = schema["required"].as_array_mut().expect("required fields");
    if !required.contains(&json!("package_name")) {
        required.push(json!("package_name"));
    }
    schema
}

fn workspace_schema(mut schema: Value) -> Value {
    schema["properties"].as_object_mut().expect("workspace schema").remove("snapshot_id");
    schema["properties"].as_object_mut().expect("workspace schema").remove("base_snapshot");
    let required = schema["required"].as_array_mut().expect("required fields");
    if !required.contains(&json!("package_name")) {
        required.push(json!("package_name"));
    }
    schema
}

fn publication_schema(mut schema: Value) -> Value {
    schema["properties"].as_object_mut().expect("publication schema").remove("snapshot_id");
    let required = schema["required"].as_array_mut().expect("required fields");
    for name in ["package_name", "version_hash", "imports"] {
        if !required.contains(&json!(name)) {
            required.push(json!(name));
        }
    }
    if schema["properties"].get("build_inputs").is_some() {
        schema["dependentRequired"] = json!({
            "package_name": ["build_inputs", "resolved_dependencies"],
        });
    }
    schema
}

fn spg_inspection_tool() -> Value {
    let mut input = record(
        &[
            ("package_name", package_name()),
            ("workspace_id", string()),
            ("mode", json!({"enum": ["raw", "inline"], "default": "raw"})),
            ("table", string()),
            ("key", string()),
            ("include_record_graph", json!({"type": "boolean", "default": false})),
        ],
        &["package_name", "workspace_id", "mode", "table", "key", "include_record_graph"],
        false,
    );
    input["dependentRequired"] = json!({"key": ["table"]});
    input["oneOf"] = json!([
        {"not": {"anyOf": [
            {"required": ["package_name"]},
            {"required": ["workspace_id"]},
            {"required": ["table"]},
            {"properties": {"include_record_graph": {"const": true}}, "required": ["include_record_graph"]},
        ]}},
        {"required": ["package_name"]},
        {"required": ["workspace_id"]},
    ]);
    input["if"] = json!({"required":["include_record_graph"],
        "properties":{"include_record_graph":{"const":true}}});
    input["then"] = json!({"properties":{"mode":{"const":"raw"}}, "not":{"required":["table"]}});
    let package = record(&[
        ("name", string()), ("version", nullable(string())),
        ("version_hash", mcp_schema::digest()), ("imports", mcp_schema::imports()),
    ], &[], false);
    let node = record(
        &[
            ("id", mcp_schema::digest()),
            ("name", string()),
            ("package", string()),
            ("package_level", json!({"type": "integer", "minimum": 0})),
        ],
        &[],
        true,
    );
    let edge = record(
        &[
            ("caller", mcp_schema::digest()),
            ("callee", mcp_schema::digest()),
            ("required_contract_hash", mcp_schema::digest()),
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
    let mut inspection = record(
        &[
            ("name", string()),
            ("version", nullable(string())),
            ("revision", revision()),
            ("version_hash", mcp_schema::digest()),
            ("imports", mcp_schema::imports()),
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
        &["revision", "version_hash", "imports", "record_graph", "record_graph_error"],
        true,
    );
    inspection["dependentRequired"] = json!({"imports":["version_hash"], "version_hash":["imports"],
        "record_graph_error":["record_graph","revision"]});
    inspection["not"] = json!({"required":["revision","version_hash"]});
    tool(
        "inspect_spg",
        "List published packages or inspect the SPG tables and call graph of a unified package by name or a workspace. Select function_features in a unified package for direct capability summaries keyed by impl_hash:analysis_context_digest. Inline mode resolves function signatures, contracts, and verification records. For a full raw selection, include_record_graph adds typed references between records and their pinned dependency targets.",
        input,
        json!({"type": "object", "oneOf": [
            record(&[("packages", json!({"type": "array", "items": package}))], &[], false),
            inspection,
        ]}),
    )
}

fn parameter_discovery_tool() -> Value {
    let scope = json!({"oneOf": [
        record(&[("package_name", package_name())], &[], false),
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
    let mut matched = record(&[
        ("package_name", string()),
        ("binding_version", string()),
        ("interface_name", string()),
        ("version_hash", mcp_schema::digest()),
        ("interface_hash", mcp_schema::digest()),
        ("binding_target", record(&[("arch", json!({"type":"string"})), ("os", json!({"type":"string"}))], &[], false)),
        ("impl_hash", mcp_schema::digest()),
        ("function_signature_hash", mcp_schema::digest()),
        ("function_signature_content", string()),
        ("contract_hash", mcp_schema::digest()),
        ("eligibility", record(&[
            ("required_features",json!({"type":"array","items":{"enum":llmlang_spg::capabilities::NAMES}})),
            ("capability_graph_digest",mcp_schema::digest()), ("verification_context_hash",mcp_schema::digest())
        ], &[], false)),
    ], &["binding_version", "interface_name", "version_hash", "interface_hash", "binding_target", "eligibility"], false);
    // Private matches omit binding fields. Historical bindings lack unified pins.
    matched["dependentRequired"] = json!({
        "interface_name":["binding_version"], "binding_version":["interface_name"],
        "binding_target":["interface_hash"], "interface_hash":["version_hash","binding_target","interface_name"],
        "eligibility":["interface_hash"]
    });
    matched["if"] = json!({"required":["version_hash","interface_name"]});
    matched["then"] = json!({"required":["interface_hash"]});
    let mut definition = tool(
        "find_functions_by_parameter_types",
        "Find visible concrete functions in a unified package or workspace revision by their whole parameter type multiset. Results retain the original signature order and exact function and contract identities. Unified rows include the owner VersionHash. Public unified rows also report the interface hash and selected binding target, with empty components for unrestricted dimensions. Omit target to search portable selections. Supply runtime_profile auto and an exact native target for verified public scalar, concrete sum and checked record providers. Optional only_features restricts the selected closure.",
        record(&[
            ("scope", scope),
            ("parameters", json!({"type": "array", "items": parameter})),
            ("target", string()),
            ("runtime_profile",json!({"const":"auto"})),
            ("only_features",json!({"type":"array","items":{"enum":llmlang_spg::capabilities::NAMES},"uniqueItems":true})),
            ("limit", json!({"type": "integer", "minimum": 1, "maximum": 100, "default": 50})),
            ("cursor", string()),
        ], &["target", "runtime_profile", "only_features", "limit", "cursor"], false),
        record(&[
            ("matches", json!({"type": "array", "items": matched})),
            ("next_cursor", string()),
        ], &["next_cursor"], false),
    );
    definition["inputSchema"]["dependentRequired"] = json!({
        "runtime_profile":["target"], "only_features":["runtime_profile"]
    });
    definition["annotations"] = json!({"readOnlyHint": true});
    definition
}

fn tools() -> Vec<Value> {
    let policy = || json!({"type":"string","enum":["trust","certificate_trust","verify","paranoid"]});
    let overrides = || json!({"type":"object","additionalProperties":policy()});
    // create, open, inspect and apply all serialize the same workspace view.
    let workspace = |extra: &[(&str, Value)]| {
        let mut fields = vec![
            ("verification_policy", policy()), ("import_verification_policies", overrides()),
            ("workspace_id", string()),
            ("package_name", string()),
            ("base_snapshot", string()),
            ("snapshot_id", nullable(string())),
            ("revision", revision()),
            ("state", json!({"enum":["open","committed"]})),
            ("package", string()),
            ("version", nullable(string())),
            ("manifest", json!({"type":"object"})),
            ("structure_bindings", json!({"type":"array","items":{"type":"object"}})),
            ("constants", json!({"type":"array","items":{"type":"object"}})),
            ("exports", json!({"type":"array","items":record(&[
                ("name",string()), ("interface_hash",mcp_schema::digest()), ("impl_hash",mcp_schema::digest()),
                ("arch",json!({"type":"string"})), ("os",json!({"type":"string"})),
            ], &[], false)})),
            ("entry_point", nullable(mcp_schema::digest())),
            ("resource_uri", string()),
        ];
        fields.extend_from_slice(extra);
        workspace_schema(record(&fields,
            &["package_name", "base_snapshot", "snapshot_id", "structure_bindings", "constants", "function_features",
              "verification_policy", "import_verification_policies"], false))
    };
    let provider_selection = || record(&[
        ("policy", json!({"type":"string", "enum":["fresh", "candidate", "retained"]})),
        ("target", string()), ("interface_name", string()), ("base_snapshot", string()),
        ("base_impl_hash", string()), ("base_contract_hash", string()),
        ("interface_hash", string()), ("contract_hash", string()),
    ], &[], false);
    let mutation = || {
        record(
            &[
                ("workspace_id", string()),
                ("expected_revision", revision()),
                (
                    "native_candidate", mcp_schema::native_candidate_request(),
                ),
                (
                    "run_process_cases",
                    json!({"type":"boolean","default":false}),
                ),
                ("event_inventory", json!({"type":"string","pattern":"^[0-9a-f]{64}$"})),
            ],
            &["run_process_cases", "native_candidate", "event_inventory"],
            false,
        )
    };
    vec![
        tool(
            "create_package",
            "Open an empty unified workspace.",
            record(&[("name", package_name()), ("language_version", string()),
                ("unified", json!({"const":true})), ("verification_policy", policy()), ("import_verification_policies", overrides())],
                &["language_version", "unified", "verification_policy", "import_verification_policies"], false),
            workspace(&[]),
        ),
        tool(
            "import_package",
            "Validate and import a package. To replace a unified publication, supply its current version_hash and import pins in expected_current.",
            record(&[("path", string()), ("expected_current", mcp_schema::publication_inputs()),
                ("verification_policy", policy())], &["expected_current", "verification_policy"], false),
            publication_schema(record(
                &[
                    ("package_name", string()),
                    ("version_hash", mcp_schema::digest()),
                    ("imports", mcp_schema::imports()),
                    ("snapshot_id", string()),
                    ("version", nullable(string())),
                    ("verification_status", json!({"enum":["unchecked","accepted"]})),
                    ("verification_policy", policy()),
                    ("contract_verification", json!({"type":"object"})),
                    ("versions", json!({"type": "array","items":string()})),
                ],
                &["package_name", "version_hash", "imports", "snapshot_id", "verification_policy", "contract_verification"],
                true,
            )),
        ),
        tool(
            "open_workspace",
            "Open an isolated workspace on a unified package by name.",
            package_scope(record(&[("package_name", package_name()), ("snapshot_id", string()),
                ("verification_policy", policy()), ("import_verification_policies", overrides())],
                &["package_name", "snapshot_id", "verification_policy", "import_verification_policies"], false)),
            workspace(&[]),
        ),
        tool(
            "inspect_workspace",
            "Inspect a workspace revision, package selection, and graph views.",
            record(&[("workspace_id", string())], &[], false),
            workspace(&[]),
        ),
        spg_inspection_tool(),
        parameter_discovery_tool(),
        tool(
            "apply_change_set",
            "Validate and apply a batch to an exact workspace revision.",
            change_set_schema(),
            workspace(&[
                ("identities", json!({"type":"object","additionalProperties":string()})),
                ("function_features", json!({"type":"array","items":record(&[
                    ("impl_hash",mcp_schema::digest()), ("analysis_context_digest",mcp_schema::digest()),
                    ("status",json!({"enum":["complete","incomplete"]})),
                    ("direct_features",json!({"type":["null","array"],"items":{"type":"string"}})),
                    ("diagnostics",json!({"type":"array","items":{"type":"string"}}))
                ],&[],false)})),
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
            ]),
        ),
        tool(
            "verify_workspace",
            "Verify the exact revision. Inspect report.ok and failures. Optional native_candidate checks exact Linux C build inputs without publishing an artifact. Commit rechecks the selection.",
            {
                let mut schema = mutation();
                schema["properties"]["event_inventory"]["pattern"] = json!("^(inspect|[0-9a-f]{64})$");
                let digest = || json!({"type":"string","pattern":"^[a-f0-9]{64}$"});
                schema["properties"]["review_obligations"] = json!({"enum":["remaining","double_remaining","state"]});
                let selected_obligations = record(
                    &[
                        ("obligation_hashes", json!({"type":"array","items":digest(),
                            "minItems":1,"uniqueItems":true,
                            "description":"Exact current function cases, sequence bodies, or scalar bodies in plans without sequence jobs. Select one kind per request. Regenerates and checks each selected obligation."})),
                    ],
                    &[], false,
                );
                let scalar_contracts = record(&[("scalar_contracts", json!({"const":true,
                    "description":"Reprove the scalar batch and function cases without running processes. Requires skip_update:true."}))], &[], false);
                schema["properties"]["force_verify"] = json!({"oneOf":[selected_obligations, scalar_contracts]});
                schema["properties"]["skip_update"] = json!({"type":"boolean","default":false,
                    "description":"Only with force_verify. Skip evidence updates. By default update the matching open unified publication or retain evidence on the edited workspace."});
                schema["properties"]["required_boolean_replay"] = record(
                    &[
                        ("format", json!({"enum":["llmlang-bool-enumeration/v1"]})),
                        ("implementation_hash", digest()),
                        ("obligation_hash", digest()),
                        ("run_id", digest()),
                        ("query_digest", digest()),
                    ],
                    &[],
                    false,
                );
                schema
            },
            mcp_schema::verification(),
        ),
        tool(
            "commit_workspace",
            "Reverify and publish the exact revision. Unified publications return a package name, version_hash and import pins. The version label is optional.",
            {
                let mut schema = mutation();
                schema["properties"]["provider_selection"] = provider_selection();
                schema["properties"]["required_obligations"] = record(
                    &[("profile", string()), ("subject", string()), ("ids", json!({"type":"array","items":string()}))], &[], false,
                );
                schema
            },
            publication_schema(record(
                &[
                    ("package_name", string()),
                    ("version_hash", mcp_schema::digest()),
                    ("imports", mcp_schema::imports()),
                    ("snapshot_id", string()),
                    ("version", nullable(string())),
                    ("changed_package_pins", package_pins_schema()),
                    ("dependency_upgrade", mcp_schema::dependency_upgrade()),
                    ("package_path", string()),
                    ("revision", revision()),
                    ("cache_stats", cache_stats_schema()),
                    ("provider_selection", record(&[
                        ("request", provider_selection()), ("workspace_id", string()),
                        ("revision", revision()), ("version_hash", string()),
                        ("arch", json!({"type":"string"})), ("os", json!({"type":"string"})),
                        ("impl_hash", string()), ("function_signature_hash", string()),
                        ("provided_contract_hash", string()),
                    ], &[], false)),
                ],
                &["package_name", "version_hash", "imports", "snapshot_id", "changed_package_pins", "dependency_upgrade", "provider_selection"],
                true,
            )),
        ),
        tool(
            "build_package",
            "Build the current unified package by name. For exact replay of a unified build, repeat the request with build_inputs as expected_build_inputs.",
            package_scope(record(
                &[("package_name", package_name()), ("snapshot_id", string()), ("target", string()),
                  ("expected_build_inputs", mcp_schema::build_inputs()),
                  ("expected_imports", mcp_schema::imports()),
                  ("expected_dependencies", mcp_schema::resolved_dependencies()),
                  ("expected_native_resolutions", mcp_schema::native_resolutions()),
                  ("artifact_kind", json!({"enum": ["native", "c_shared"]})),
                  ("runtime_profile", json!({"enum": ["auto", "independent"]})),
                  ("optimize", json!({"type": "boolean"})),
                  ("pinned_heavy_loop", json!({"type": "string", "description":
                      "Opt in to the experimental pinned countdown for this fully qualified export."})),
                  ("pinned_heavy_quantum_ns", json!({"type": "integer", "enum": [100_000, 200_000],
                      "description": "CPU nanoseconds for a rotating pinned countdown, default 200000."})),
                  ("pinned_heavy_policy", json!({"enum": ["fifo", "uniform", "fair-share"],
                      "description": "Explicit one-worker policy for an opted-in pinned countdown."}))],
                &["package_name", "snapshot_id", "expected_build_inputs", "expected_imports", "expected_dependencies",
                  "expected_native_resolutions", "artifact_kind", "runtime_profile", "optimize",
                  "pinned_heavy_loop", "pinned_heavy_quantum_ns", "pinned_heavy_policy"],
                false,
            )),
            publication_schema(record(
                &[
                    ("artifact", string()),
                    ("verification_status", json!({"const":"unchecked"})),
                    ("exports", json!({"type":"object","additionalProperties":string()})),
                    ("build_inputs", mcp_schema::build_inputs()),
                    ("imports", mcp_schema::imports()),
                    ("package_name", string()),
                    ("version_hash", mcp_schema::digest()),
                    ("debug_artifact", string()),
                    ("resolved_dependencies", mcp_schema::resolved_dependencies()),
                    ("native_resolutions", mcp_schema::native_resolutions()),
                    ("verification_context", mcp_schema::build_verification_context()),
                    ("header", string()),
                    ("runtime_provider", record(&[("soname", string()), ("artifact", string())], &[], false)),
                    ("native_providers", json!({"type": "array", "items":
                        record(&[("soname", string()), ("artifact", string())], &[], false)})),
                    ("snapshot_id", string()),
                    ("target", string()),
                ],
                &["package_name", "snapshot_id", "build_inputs", "version_hash", "imports", "debug_artifact", "header", "runtime_provider",
                  "native_providers", "native_resolutions", "resolved_dependencies", "verification_context"],
                true,
            )),
        ),
    ]
}

fn resource_templates() -> Value {
    json!([
        {"name": "workspace", "uriTemplate": "llmlang://workspace/{workspace_id}", "mimeType": "application/json"},
        {"name": "workspace_object", "uriTemplate": "llmlang://workspace/{workspace_id}/object/{table}/{id}", "mimeType": "application/json"},
        {"name": "package_object", "uriTemplate": "llmlang://package/{package_name}/object/{table}/{id}", "mimeType": "application/json"},
        {"name": "verification", "uriTemplate": "llmlang://workspace/{workspace_id}/verification/{revision}", "mimeType": "application/json"}
    ])
}

fn run(options: Options) -> Result<(), String> {
    // Validate operator input before opening or recovering persistent state.
    let config = options.config.as_deref().map(Config::load).transpose()?;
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
    let local_packages = Path::new("packages");
    let packages = options.packages_dir.as_deref().or_else(|| local_packages.is_dir().then_some(local_packages));
    let server = match packages {
        Some(path) => Server::open_with_packages_dir(state_dir, options.state_store, path),
        None => Server::open_with_store(state_dir, options.state_store),
    }
        .map_err(|error| format!("{}: {}", error.code, error.message))?;
    let server = match config {
        Some(config) => server.with_default_verification_policy(config.verification_policy),
        None => server,
    };
    let adapter = Adapter {
        server,
        tools: tools(),
    };
    http::serve(
        adapter,
        http::take_token()?,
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

    #[test]
    fn only_features_schema_preserves_ordinary_rules() {
        let discovery = parameter_discovery_tool();
        let input = &discovery["inputSchema"]["properties"];
        assert_eq!(input["runtime_profile"]["const"], "auto");
        assert_eq!(input["only_features"]["items"]["enum"],json!(llmlang_spg::capabilities::NAMES));
        let matched = &discovery["outputSchema"]["properties"]["matches"]["items"]["properties"];
        assert_eq!(matched["eligibility"]["properties"]["required_features"]["items"]["enum"], input["only_features"]["items"]["enum"]);
        let operations = operation_schema();
        let contract = operations["oneOf"].as_array().unwrap().iter()
            .find(|op| op["properties"]["op"]["const"] == "put_contract").unwrap();
        let choices = &contract["properties"]["rules"]["items"]["oneOf"];
        assert_eq!(choices[0]["required"], json!(["kind"]));
        assert_eq!(choices[2]["required"], json!(["kind","predicate"]));
        assert_eq!(choices[2]["properties"]["kind"]["const"], "scheduling_effects");
        assert_eq!(choices[2]["properties"]["predicate"]["type"], "string");
        assert_eq!(choices[1]["required"], json!(["kind","allowed_features"]));
        assert_eq!(choices[1]["properties"]["allowed_features"]["items"]["enum"],
            json!(llmlang_spg::capabilities::NAMES));
    }

    #[test]
    fn function_case_schema_exposes_exact_outcome_and_preserves_integer_limits() {
        let schema = change_set_schema();
        let operations = &schema["properties"]["operations"]["items"];
        let contract = operations["oneOf"].as_array().unwrap().iter()
            .find(|op| op["properties"]["op"]["const"] == "put_contract").unwrap();
        let rule = contract["properties"]["rules"]["items"]["oneOf"].as_array().unwrap().iter()
            .find(|rule| rule["properties"]["kind"]["const"] == "function_case").unwrap();
        assert_eq!(rule["required"], json!(["kind", "predicate"]));
        let predicate = &rule["properties"]["predicate"];
        assert_eq!(predicate["required"], json!(["args","expect"]));
        let items = &predicate["properties"]["args"]["items"];
        assert_eq!(items["oneOf"][1]["maximum"], u64::MAX);
        assert_eq!(items["oneOf"][1]["minimum"], i64::MIN);
        for depth in 0..=llmlang_spg::MAX_FUNCTION_CASE_DEPTH {
            let level = &schema["$defs"][format!("case_literal_{depth}")];
            if depth == llmlang_spg::MAX_FUNCTION_CASE_DEPTH {
                assert_eq!(level, items);
            }
            let literals = level["oneOf"].as_array().unwrap();
            assert_eq!(literals.len(), if depth == 0 { 3 } else { 7 });
            assert_eq!(&literals[..2], &items["oneOf"].as_array().unwrap()[..2]);
            let record = literals.last().unwrap();
            assert_eq!(record["required"], json!(["record"]));
            assert_eq!(record["additionalProperties"], false);
            let target = format!("#/$defs/case_record_{depth}");
            assert_eq!(record["properties"]["record"]["$ref"], target);
            let fields = &schema["$defs"][format!("case_record_{depth}")];
            assert_eq!(fields["type"], "object");
            assert!(fields["propertyNames"]["pattern"].is_string());
            let value = json!({"$ref":format!("#/$defs/case_record_value_{depth}")});
            assert_eq!(fields["additionalProperties"], value);
            let field = &schema["$defs"][format!("case_record_value_{depth}")];
            assert_eq!(field["then"]["$ref"], target);
            assert_eq!(field["then"]["minProperties"], 1);
            assert_eq!(field["else"]["oneOf"][0]["$ref"], format!("#/$defs/case_literal_{depth}"));
            assert_eq!(field["else"]["oneOf"][1]["items"], value);
            if depth == 0 {
                continue;
            }
            for name in ["some", "none", "ok", "err"] {
                let arm = literals.iter().find(|arm| arm["required"] == json!([name])).unwrap();
                assert_eq!(arm["additionalProperties"], false);
                let payload = if name == "none" {
                    json!({"const":true})
                } else {
                    json!({"$ref":format!("#/$defs/case_literal_{}", depth - 1)})
                };
                assert_eq!(arm["properties"], json!({(name):payload}));
            }
        }
        let tags = &predicate["properties"]["expect"]["oneOf"];
        assert_eq!(tags[0]["properties"]["ok"], *items);
        assert_eq!(tags[1]["required"], json!(["error"]));
        assert_eq!(tags[1]["properties"]["error"], string());
        assert!(parse_message(br#"{"args":[],"expect":{"ok":0,"ok":1}}"#).is_err());
        assert!(parse_message(br#"{"args":[{"some":0,"some":1}],"expect":{"ok":{"err":0}}}"#).is_err());
        assert!(parse_message(br#"{"record":{"a[1]":0,"a[1]":1}}"#).is_err());
    }

    fn options(args: &[&str]) -> Result<Option<Options>, String> {
        Options::parse_from(args.iter().map(OsString::from))
    }

    #[test]
    fn bare_invocation_is_rejected() {
        let error = options(&[]).unwrap_err();
        assert_eq!(error, "no mode selected: pass --daemon (HTTP transport)");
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
        assert_eq!(parsed.state_dir, None);
        assert_eq!(parsed.state_store, StateStore::Memory);
    }

    #[test]
    fn daemon_mode_parses_without_listen_address() {
        let parsed = options(&["--daemon", "--state-dir", "state"])
            .unwrap()
            .unwrap();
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
        assert_eq!(
            parsed.listen,
            Some(SocketAddr::from(([127, 0, 0, 1], 9000)))
        );
    }
}
