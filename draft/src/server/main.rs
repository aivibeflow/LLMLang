mod daemon;
mod documentation;

use llmlang_server::{Server, ServerError};
use serde_json::{json, Map, Value};
use std::env;
use std::io::{self, BufRead, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};

const PROTOCOL_VERSION: &str = "2025-11-25";
const SUPPORTED_VERSIONS: &[&str] = &[PROTOCOL_VERSION, "2025-06-18"];
const USAGE: &str = "Usage: llmlang-server --state-dir PATH [--python PROGRAM] [--backend PATH] [--migrate-v6-copy | --migrate-v7-copy | --migrate-v8-copy | --migrate-v9-copy] [--socket ABSOLUTE_PATH [--daemon]]";

#[derive(Debug)]
struct Options {
    state_dir: PathBuf,
    python: String,
    backend: PathBuf,
    migrate_from: Option<u8>,
    socket: Option<PathBuf>,
    daemonize: bool,
}

impl Options {
    fn parse() -> Result<Option<Self>, String> {
        Self::parse_from(env::args_os().skip(1))
    }

    fn parse_from(args: impl Iterator<Item = std::ffi::OsString>) -> Result<Option<Self>, String> {
        let mut args = args;
        let mut state_dir = None;
        let mut python = None;
        let mut backend = None;
        let mut migrate_from = None;
        let mut socket = None;
        let mut daemonize = false;
        while let Some(flag) = args.next() {
            match flag.to_str() {
                Some("--help" | "-h") => return Ok(None),
                Some("--state-dir") if state_dir.is_none() => {
                    state_dir = Some(PathBuf::from(args.next().ok_or("missing state directory")?));
                }
                Some("--python") if python.is_none() => {
                    python = Some(
                        args.next()
                            .ok_or("missing Python program")?
                            .into_string()
                            .map_err(|_| "Python program must be UTF-8")?,
                    );
                }
                Some("--backend") if backend.is_none() => {
                    backend = Some(PathBuf::from(args.next().ok_or("missing backend path")?));
                }
                Some("--migrate-v6-copy") if migrate_from.is_none() => migrate_from = Some(6),
                Some("--migrate-v7-copy") if migrate_from.is_none() => migrate_from = Some(7),
                Some("--migrate-v8-copy") if migrate_from.is_none() => migrate_from = Some(8),
                Some("--migrate-v9-copy") if migrate_from.is_none() => migrate_from = Some(9),
                Some("--socket") if socket.is_none() => {
                    let path = PathBuf::from(args.next().ok_or("missing socket path")?);
                    if !path.is_absolute() {
                        return Err("--socket requires an absolute path".into());
                    }
                    socket = Some(path);
                }
                Some("--daemon") if !daemonize => daemonize = true,
                _ => return Err(format!("unexpected argument {}", flag.to_string_lossy())),
            }
        }
        if daemonize && socket.is_none() {
            return Err("--daemon requires --socket".into());
        }
        if migrate_from.is_some() && (socket.is_some() || daemonize) {
            return Err("--socket and --daemon do not apply to offline migrations".into());
        }
        Ok(Some(Self {
            state_dir: state_dir.ok_or("--state-dir is required")?,
            python: python.unwrap_or_else(|| "python3".into()),
            backend: backend
                .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("scalar.py")),
            migrate_from,
            socket,
            daemonize,
        }))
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
    Initializing,
    Ready,
}

struct Adapter {
    // Shared behind one mutex so socket connections serialize their state
    // access; the stdio transport is the only holder and never contends.
    server: Arc<Mutex<Server>>,
    session: Session,
    tools: Vec<Value>,
}

impl Adapter {
    fn new(server: Arc<Mutex<Server>>) -> Self {
        Self {
            server,
            session: Session::default(),
            tools: tools(),
        }
    }

    fn request(&mut self, line: &str) -> Option<Value> {
        let request: Value = match serde_json::from_str(line) {
            Ok(request) => request,
            Err(_) => {
                return Some(response(
                    Value::Null,
                    Err(RpcError::new(-32700, "Parse error")),
                ))
            }
        };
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
                if method == "notifications/initialized" && self.session == Session::Initializing {
                    self.session = Session::Ready;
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
                    .and_then(|params| self.dispatch(method, &params));
                Some(response(id.clone(), result))
            }
        }
    }

    fn dispatch(&mut self, method: &str, params: &Map<String, Value>) -> Result<Value, RpcError> {
        match method {
            "initialize" => {
                if self.session != Session::New {
                    return Err(RpcError::new(-32600, "Already initialized"));
                }
                let requested = required_string(params, "protocolVersion")?;
                let version = if SUPPORTED_VERSIONS.contains(&requested) {
                    requested
                } else {
                    PROTOCOL_VERSION
                };
                self.session = Session::Initializing;
                return Ok(json!({
                    "protocolVersion": version,
                    "serverInfo": {"name": "llmlang-server", "version": env!("CARGO_PKG_VERSION")},
                    "capabilities": {"tools": {}, "resources": {}},
                    "instructions": documentation::INSTRUCTIONS,
                }));
            }
            "ping" => return Ok(json!({})),
            _ if self.session != Session::Ready => {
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
                Ok(tool_result(lock_server(&self.server).call(name, arguments)))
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
                let value = lock_server(&self.server)
                    .read_resource(uri)
                    .map_err(RpcError::resource)?;
                Ok(json!({"contents": [{
                    "uri": uri, "mimeType": "application/json", "text": value.to_string()
                }]}))
            }
            _ => Err(METHOD_NOT_FOUND),
        }
    }
}

/// Lock the shared server state, recovering from a poisoned mutex so one
/// panicked request cannot take down every other connection.
fn lock_server(server: &Arc<Mutex<Server>>) -> std::sync::MutexGuard<'_, Server> {
    server.lock().unwrap_or_else(|error| {
        eprintln!("llmlang-server: recovering from a panicked request: {error}");
        error.into_inner()
    })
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

fn revision() -> Value {
    json!({"type": "integer", "minimum": 0})
}

fn nullable(schema: Value) -> Value {
    json!({"anyOf": [schema, {"type": "null"}]})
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

fn body_schema() -> Value {
    let expression = || json!({"$ref": "#/$defs/expression"});
    let statement = || json!({"$ref": "#/$defs/statement"});
    let tag = |name: &str| json!({"const": name});
    json!({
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

fn structure_type_descriptor() -> Value {
    json!({"oneOf": [
        string(),
        record(&[("struct_impl_hash", string())], &[], false),
        record(&[("local", string())], &[], false),
        json!({"type": "array", "items": {"$ref": "#/$defs/structure_type_descriptor"}}),
    ]})
}

fn state_shape() -> Value {
    let field = record(
        &[
            (
                "name",
                string(),
            ),
            (
                "type",
                json!({"oneOf": [
                    string(),
                    record(&[("struct_impl_hash", string())], &[], false),
                    record(&[("local", string())], &[], false),
                ]}),
            ),
        ],
        &[],
        false,
    );
    let view = record(
        &[("fields", json!({"type": "array", "items": field}))],
        &[],
        false,
    );
    json!({"oneOf": [
        view,
        record(&[("struct_impl_hash", string())], &[], false),
        record(&[("local", string())], &[], false),
    ]})
}

fn operation_schema() -> Value {
    let kind = json!({"enum": ["requires", "ensures", "error_declaration", "error_guard", "process_case", "conversion_check"]});
    let rule = record(
        &[
            ("kind", kind),
            ("error_label", string()),
            (
                "predicate",
                json!({"oneOf": [
                    {"type":"string"}, {"type":"boolean"},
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
    json!({"oneOf": [
        operation("set_version", &[("version", string()), ("expected_version", nullable(string()))], &[]),
        operation("pin_dependency", &[
            ("name", string()), ("snapshot_id", string()), ("expected_snapshot_id", nullable(string())),
        ], &[]),
        operation("unpin_dependency", &[("name", string()), ("expected_snapshot_id", string())], &[]),
        put("put_contract", &[
            ("rules", json!({"type": "array", "items": rule})),
            ("user_request_texts", json!({"type": "array", "items": {"type": "string"}})),
        ], &["user_request_texts"]),
        put("put_function", &[
            ("signature", string()), ("canonical_body", json!({"oneOf": [string(), {"type": "array", "minItems": 1, "items": {"$ref": "#/$defs/statement"}}]})),
            ("provided_contract", object_ref()),
            ("arch", json!({"type": "string", "pattern": "^[A-Za-z0-9_-]*$", "default": ""})),
            ("os", json!({"type": "string", "pattern": "^[A-Za-z0-9_-]*$", "default": ""})),
        ], &["arch", "os"]),
        put("put_interface", &[("name", string()), ("public_contract", object_ref())], &[]),
        operation("put_state_contract", &[
            ("id", string()),
            ("kind", json!({"enum": ["structure", "domain"]})),
            ("state_signature", record(&[
                ("roles", json!({"type": "array", "minItems": 1, "items": record(&[
                    ("name", string()), ("shape", state_shape()),
                ], &[], false)})),
                ("compatibility", json!({"enum": ["static", "runtime", "disabled"]})),
            ], &[], false)),
            ("rules", json!({"type": "array", "items": record(&[
                ("kind", json!({"enum": ["invariant", "transition"]})),
                ("predicate", json!({"oneOf": [{"type": "string"}, {"type": "boolean"}]})),
                ("check_boundary", json!({"enum": ["write", "operation_exit", "transaction_commit"]})),
            ], &[], false)})),
        ], &[]),
        operation("put_structure", &[
            ("id", string()),
            ("name", string()),
            ("fields", json!({"type": "array", "items": record(&[
                ("name", string()), ("type", json!({"$ref": "#/$defs/structure_type_descriptor"})),
            ], &[], false)})),
            ("parents", json!({"type": "array", "items": record(&[
                ("name", string()), ("struct_impl_hash", object_ref()),
            ], &[], false)})),
            ("field_access", json!({"enum": ["open", "owner"]})),
            ("copy_policy", json!({"enum": ["structural", "forbidden"]})),
            ("contract_hash", nullable(object_ref())),
            ("representation_requirements", json!({"type": "object"})),
        ], &["contract_hash"]),
        operation("bind_structure", &[
            ("name", string()), ("structure", object_ref()), ("expected_structure", nullable(string())),
        ], &[]),
        operation("unbind_structure", &[
            ("name", string()), ("expected_structure", string()),
        ], &[]),
        operation("put_protocol", &[
            ("id", string()),
            ("name", string()),
            ("slots", json!({"type": "array", "minItems": 1, "items": record(&[
                ("name", string()),
                ("signature", string()),
                ("public_contract", object_ref()),
            ], &[], false)})),
        ], &[]),
        operation("put_protocol_implementation", &[
            ("id", string()),
            ("protocol", object_ref()),
            ("structure", object_ref()),
            // The total provider map: slot name to a function reference.
            ("providers", json!({"type": "object", "minProperties": 1,
                                 "additionalProperties": object_ref()})),
        ], &[]),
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
            ("table", json!({"enum": ["contracts", "functions", "interfaces"]})),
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
    let mut defs = body_schema();
    defs["structure_type_descriptor"] = structure_type_descriptor();
    schema["$defs"] = defs;
    schema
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
            "Open an empty in-memory scalar workspace.",
            record(
                &[("name", string()), ("language_version", string())],
                &[],
                false,
            ),
            workspace(),
        ),
        tool(
            "import_package",
            "Read and validate a committed package from its directory.",
            record(&[("path", string())], &[], false),
            record(
                &[
                    ("snapshot_id", string()),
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
                ],
                &[],
                true,
            ),
        ),
        tool(
            "verify_workspace",
            "Preview verification on an exact workspace revision.",
            mutation(),
            record(
                &[
                    ("workspace_id", string()),
                    ("revision", revision()),
                    ("report", object()),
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
                &[],
                true,
            ),
        ),
        tool(
            "commit_workspace",
            "Verify and publish a persistable workspace.",
            mutation(),
            record(
                &[
                    ("snapshot_id", string()),
                    ("package_path", string()),
                    ("revision", revision()),
                ],
                &[],
                true,
            ),
        ),
        tool(
            "build_package",
            "Build a selected snapshot for a supported target.",
            record(
                &[("snapshot_id", string()), ("target", string())],
                &[],
                false,
            ),
            record(
                &[
                    ("artifact", string()),
                    ("debug_artifact", string()),
                    ("snapshot_id", string()),
                    ("target", string()),
                    ("structures", json!({})),
                ],
                &["debug_artifact", "structures"],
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
    if let Some(format) = options.migrate_from {
        let result = Server::migrate_copy(
            &options.state_dir,
            &options.python,
            &options.backend,
            format,
        )
        .map_err(|error| error.to_string())?;
        println!("{result}");
        return Ok(());
    }
    if options.socket.is_some() {
        return daemon::run(daemon::DaemonConfig {
            state_dir: options.state_dir,
            python: options.python,
            backend: options.backend,
            socket: options.socket.unwrap(),
            daemonize: options.daemonize,
        });
    }
    let server = Server::open(&options.state_dir, &options.python, &options.backend)
        .map_err(|error| format!("{}: {}", error.code, error.message))?;
    let mut adapter = Adapter::new(Arc::new(Mutex::new(server)));
    let mut stdout = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        if let Some(reply) = adapter.request(&line.map_err(|error| error.to_string())?) {
            serde_json::to_writer(&mut stdout, &reply).map_err(|error| error.to_string())?;
            stdout
                .write_all(b"\n")
                .and_then(|()| stdout.flush())
                .map_err(|error| error.to_string())?;
        }
    }
    Ok(())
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
    use std::ffi::OsString;
    use std::path::Path;

    fn parse(args: &[&str]) -> Result<Option<Options>, String> {
        Options::parse_from(args.iter().map(OsString::from))
    }

    #[test]
    fn stdio_defaults_stay_unchanged() {
        let options = parse(&["--state-dir", "/tmp/state"]).unwrap().unwrap();
        assert!(options.socket.is_none());
        assert!(!options.daemonize);
        assert_eq!(options.migrate_from, None);
        assert_eq!(options.python, "python3");
    }

    #[test]
    fn socket_and_daemon_flags_parse_together() {
        let options = parse(&[
            "--state-dir",
            "/tmp/state",
            "--python",
            "py",
            "--socket",
            "/run/llmlang/test.sock",
            "--daemon",
        ])
        .unwrap()
        .unwrap();
        assert_eq!(
            options.socket.as_deref(),
            Some(Path::new("/run/llmlang/test.sock"))
        );
        assert!(options.daemonize);
    }

    #[test]
    fn daemon_requires_socket() {
        let error = parse(&["--state-dir", "/tmp/state", "--daemon"]).unwrap_err();
        assert!(error.contains("--daemon requires --socket"), "{error}");
    }

    #[test]
    fn socket_requires_an_absolute_path() {
        for path in ["relative.sock", "./local.sock", "sock"] {
            let error = parse(&["--state-dir", "/tmp/state", "--socket", path]).unwrap_err();
            assert!(error.contains("absolute path"), "{path}: {error}");
        }
    }

    #[test]
    fn socket_flags_do_not_apply_to_offline_migrations() {
        for extra in [
            vec!["--socket", "/run/llmlang.sock"],
            vec!["--socket", "/run/llmlang.sock", "--daemon"],
        ] {
            let mut args = vec!["--state-dir", "/tmp/state", "--migrate-v8-copy"];
            args.extend(extra);
            let error = parse(&args).unwrap_err();
            assert!(error.contains("do not apply to offline migrations"), "{error}");
        }
    }

    #[test]
    fn duplicate_and_unknown_flags_are_rejected() {
        assert!(parse(&["--state-dir", "/a", "--socket", "/b.sock", "--socket", "/c.sock"]).is_err());
        assert!(parse(&["--state-dir", "/a", "--migrate-v8-copy", "--migrate-v9-copy"]).is_err());
        assert!(parse(&["--state-dir", "/a", "--unix-socket", "/b.sock"]).is_err());
        assert!(parse(&["--socket"]).is_err());
    }
}
