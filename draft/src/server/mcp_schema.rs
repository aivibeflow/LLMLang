//! MCP verification and publication responses. The success schema remains
//! the schema of structuredContent. The named ToolError definition describes
//! the JSON text and _meta copy returned on an unsuccessful tool call.

use super::{cache_stats_schema, nullable, package_pins_schema, record, revision, string};
use serde_json::{json, Value};

fn array(items: Value) -> Value {
    json!({"type": "array", "items": items})
}

fn dictionary(items: Value) -> Value {
    json!({"type": "object", "additionalProperties": items})
}

pub(super) fn digest() -> Value {
    json!({"type": "string", "pattern": "^[0-9a-f]{64}$"})
}

pub(super) fn imports() -> Value {
    dictionary(nullable(string()))
}

pub(super) fn publication_inputs() -> Value {
    record(&[("version_hash", digest()), ("imports", imports())], &[], false)
}

fn tool_versions() -> Value {
    dictionary(record(
        &[("version", string()), ("executable_sha256", digest())],
        &[],
        true,
    ))
}

// Early resolution failures may precede selection of a caller, target or
// implementation. A passing proof must identify all three and its context.
fn dependency_site(verified: bool) -> Value {
    let resolved = |schema: Value| if verified { schema } else { nullable(schema) };
    let target = record(&[("arch", string()), ("os", string())], &[], false);
    let query = record(
        &[("backend", string()), ("query_hash", digest())],
        &[],
        false,
    );
    let implementation = record(
        &[
            ("backend", string()),
            ("query_hash", digest()),
            ("tools", tool_versions()),
        ],
        &[],
        false,
    );
    let primitive = record(
        &[
            ("backend", json!({"const":"primitive_registry"})),
            ("primitive_contract_hash", string()),
            ("correspondence_query_hash", digest()),
        ],
        &["correspondence_query_hash"],
        false,
    );
    let transfer = record(
        &[
            (
                "backend",
                json!({"enum":["checked_file_read","checked_file_write"]}),
            ),
            ("status", json!({"const":"CHECKED_CONDITIONAL"})),
            ("source_query_hash", digest()),
            ("native_query_hash", digest()),
        ],
        &[],
        false,
    );
    let mut site = record(
        &[
            ("package_slot", string()),
            ("previous_version", nullable(digest())),
            ("previous_imports", nullable(imports())),
            ("candidate_version", resolved(digest())),
            ("candidate_imports", resolved(imports())),
            ("caller_package", string()),
            ("caller_impl_hash", resolved(digest())),
            ("call_site", resolved(string())),
            ("target", resolved(target)),
            ("qualified_interface", resolved(string())),
            ("required_interface_hash", resolved(digest())),
            ("required_contract_hash", resolved(digest())),
            ("function_signature_hash", resolved(digest())),
            ("candidate_interface_hash", resolved(digest())),
            ("candidate_contract_hash", resolved(digest())),
            ("candidate_function_signature_hash", resolved(digest())),
            (
                "binding_scope",
                json!({"type":"array", "minItems":2, "maxItems":2,
                "items":{"type":"string"}, "description":"Architecture then OS. Empty fields are wildcards."}),
            ),
            ("impl_hash", digest()),
            ("provided_contract_hash", digest()),
            ("verification_context_hash", digest()),
            ("assumptions", json!({"type":"array"})),
            ("obligation", string()),
            (
                "refinement_proof",
                json!({"oneOf":[{"enum":["identical_scalar_contract_ir","identical_empty_contract","exact_required_contract"]}, query]}),
            ),
            ("implementation_proof", json!({"oneOf":[implementation, primitive, transfer]})),
            ("callable_boundary_hash", digest()),
            ("feature_context", digest()),
            ("source_effects", record(&[
                ("features", array(string())),
                ("feature_paths", dictionary(array(string()))),
                ("registry_digest", digest()),
                ("analysis_contexts", dictionary(digest())),
                ("startup_graph", digest()),
                ("inline_calls", dictionary(array(string()))),
                ("publication_inputs", dictionary(publication_inputs())),
                ("scheduling_scope", json!({"const":"typed_scalar_source"})),
                ("excluded_source_effects", array(string())),
            ], &["startup_graph"], false)),
            ("loan_frame", record(&[
                ("entry_loan", json!({"type":"object"})),
                ("transfer", json!({"type":"object"})),
                ("catalog_digest", digest()),
                ("correspondence_query_hash", digest()),
            ], &[], false)),
        ],
        &[
            "candidate_function_signature_hash",
            "binding_scope",
            "impl_hash",
            "provided_contract_hash",
            "verification_context_hash",
            "refinement_proof",
            "implementation_proof",
            "callable_boundary_hash",
            "feature_context",
            "source_effects",
            "loan_frame",
        ],
        false,
    );
    let fields = site["properties"].as_object_mut().unwrap();
    let extra: &[&str] = if verified {
        fields.insert("status".into(), json!({"const": "VERIFIED"}));
        &[
            "status",
            "candidate_function_signature_hash",
            "binding_scope",
            "impl_hash",
            "provided_contract_hash",
            "verification_context_hash",
            "refinement_proof",
            "implementation_proof",
        ]
    } else {
        fields.insert("status".into(), json!({"const": "REJECTED"}));
        fields.insert("code".into(), string());
        fields.insert("message".into(), string());
        fields.insert("active_version".into(), nullable(digest()));
        fields.insert("active_imports".into(), nullable(imports()));
        fields.insert("dependency_path".into(), string());
        &["status", "code", "message"]
    };
    site["required"]
        .as_array_mut()
        .unwrap()
        .extend(extra.iter().map(|name| json!(name)));
    site
}

pub(super) fn dependency_upgrade() -> Value {
    record(
        &[
            ("ok", json!({"type":"boolean"})),
            ("feature_contexts", array(digest())),
            ("lifecycle_contexts", dictionary(digest())),
            ("providers", dictionary(publication_inputs())),
            ("checks", array(json!({"$ref":"#/$defs/DependencyCheck"}))),
            (
                "failures",
                array(json!({"$ref":"#/$defs/DependencyFailure"})),
            ),
            ("message", string()),
        ],
        &["message","feature_contexts","lifecycle_contexts"],
        false,
    )
}

// Normal proof failures expose the actual SPG rows. Some state checks
// identify only a contract or a structure and have no function or role.
fn proof_failure() -> Value {
    let function = record(
        &[
            ("impl_hash", digest()),
            ("function_signature_hash", digest()),
            ("provided_contract_hash", digest()),
            ("function_signature", json!({"type":"object"})),
            ("provided_contract", json!({"type":"object"})),
        ],
        &[],
        true,
    );
    let contract = record(
        &[
            ("contract_hash", digest()),
            ("rules", array(json!({"type":"object"}))),
        ],
        &[],
        true,
    );
    let evidence = json!({"type":"object", "properties":{
        "kind": string(), "status": string(), "rule_hash": digest(),
        "implementation_hash": digest(), "contract_hash": digest()
    }});
    record(
        &[
            ("kind", string()),
            ("evidence", evidence),
            ("contract_role", string()),
            ("function", function.clone()),
            ("callee", function),
            ("contract", contract.clone()),
            ("comparison_contract", contract),
            ("structure", json!({"type":"object"})),
        ],
        &[
            "contract_role",
            "function",
            "callee",
            "contract",
            "comparison_contract",
            "structure",
        ],
        false,
    )
}

fn verifier_report() -> Value {
    // Each backend can supply additional evidence. Keep the common status
    // and the typed fields of scalar proof checks visible to all clients.
    let checks = array(json!({"type": "object", "properties":{
        "function":string(), "impl_hash":string(), "public_contract_hash":string(),
        "provided_contract_hash":string(), "body":string(), "refinement":string(),
        "modular_query_hash":digest(), "reused_procedures":array(string()),
        "body_procedure":string(), "refinement_procedure":string(),
        "body_counterexamples":array(json!({"type":"object"})),
        "refinement_counterexamples":array(json!({"type":"object"}))
    }}));
    let process_case = record(
        &[
            ("implementation_hash", digest()),
            ("contract_hash", digest()),
            ("contract_role", string()),
            ("rule_hash", digest()),
            ("case", json!({"type":"object"})),
            ("status", string()),
            ("observed", json!({"type":"object"})),
        ],
        &["status", "observed"],
        false,
    );
    let mut report = record(
        &[
            ("status", string()),
            ("checks", checks),
            ("identities", dictionary(record(&[
                ("implementation_hash", digest()),
                ("provided_contract_hash", digest()),
                ("required_or_public_contract_hash", digest()),
            ], &[], false))),
            ("boogie_source_sha256", digest()),
            ("tools", tool_versions()),
            ("diagnostic", json!({"type":"string"})),
            ("no_behavioral_obligations", array(string())),
            ("formal_status", string()),
            ("process_target", string()),
            (
                "process_status",
                json!({"enum":["NOT_RUN", "PASSED", "FAILED"]}),
            ),
            ("process_cases", array(process_case)),
            (
                "primitive_boundaries",
                array(json!({"type":"object", "properties":{
                    "primitive": string(), "status": string(), "kind": string(),
                    "implementation_hash": digest(), "contract_hash": digest(),
                    "primitive_contract_hash": string(), "primitive_contract": {"type":"object"},
                    "target": {"type":"object"}, "reason": string()
                }})),
            ),
            ("unsupported", array(json!({"type":"object"}))),
        ],
        &[
            "checks",
            "identities",
            "boogie_source_sha256",
            "tools",
            "diagnostic",
            "no_behavioral_obligations",
            "formal_status",
            "process_target",
            "process_status",
            "process_cases",
            "primitive_boundaries",
            "unsupported",
        ],
        true,
    );
    for section in [
        "floating_checks",
        "record_result_checks",
        "generic_arithmetic_checks",
        "syscall_checks",
        "concurrency_checks",
        "sequence_checks",
        "pointer_origin_checks",
        "native_cleanup_checks",
        "managed_region_checks",
        "state_construction_checks",
        "state_mutation_checks",
    ] {
        report["properties"][section] = array(json!({"$ref":"#/$defs/ProofCheck"}));
    }
    record(
        &[
            ("ok", json!({"type":"boolean"})),
            ("report", report),
            ("code", string()),
            ("message", string()),
        ],
        &["code", "message"],
        true,
    )
}

fn publication() -> Value {
    let unavailable = record(
        &[("available", json!({"const":false})), ("reason", string())],
        &[],
        false,
    );
    let target = record(
        &[
            ("available", json!({"const":true})),
            ("implementations", dictionary(array(digest()))),
            ("package_pins", dictionary(dictionary(string()))),
            ("package_pin_errors", dictionary(string())),
        ],
        &[],
        true,
    );
    let closures = record(
        &[
            ("available", json!({"const":true})),
            ("targets", dictionary(json!({"oneOf":[target,unavailable]}))),
        ],
        &[],
        false,
    );
    let mut projection = record(
        &[
            ("available", json!({"type":"boolean"})),
            ("build_closures", json!({"oneOf":[closures,unavailable]})),
            ("projection", json!({"type":"object"})),
            ("version_hash", digest()),
            ("reason", string()),
        ],
        &["projection", "version_hash", "reason"],
        false,
    );
    projection["oneOf"] = json!([
        {"properties":{"available":{"const":true}}, "required":["projection","version_hash"]},
        {"properties":{"available":{"const":false}}, "required":["reason"]}
    ]);
    projection
}

pub(super) fn native_candidate_request() -> Value {
    record(&[("target",json!({"const":"linux-x86_64"})),("artifact_kind",json!({"const":"c_shared"})),
        ("optimize",json!({"type":"boolean"}))],&[],false)
}

pub(super) fn verification() -> Value {
    record(
        &[
            ("workspace_id", string()),
            ("revision", revision()),
            ("report", verifier_report()),
            ("native_candidate",record(&[("request",native_candidate_request()),("build_inputs",build_inputs()),
                ("status",json!({"const":"INPUTS_CHECKED"})),("foreign_assumptions",json!({"const":"ASSUMED"}))],&[],false)),
            ("publication_projection", publication()),
            ("changed_package_pins", package_pins_schema()),
            ("dependency_upgrade", dependency_upgrade()),
            ("cache_stats", cache_stats_schema()),
            ("run_ids", array(digest())),
            (
                "failures",
                array(json!({"oneOf":[
                    {"$ref":"#/$defs/ProofFailure"}, {"$ref":"#/$defs/DependencyFailure"}
                ]})),
            ),
        ],
        &["changed_package_pins", "dependency_upgrade", "run_ids","native_candidate"],
        true,
    )
}

/// Reuse the same verification shape for commit rejection and preview.
/// No extra fields are required from a tool error before proof planning.
pub(super) fn output(name: &str, mut success: Value) -> Value {
    let mut error = record(
        &[
            ("code", string()),
            ("message", string()),
            ("verification", json!({"type":"object"})),
        ],
        &["verification"],
        false,
    );
    let mut definitions = json!({});
    if matches!(
        name,
        "verify_workspace"
            | "commit_workspace"
            | "import_package"
            | "build_package"
            | "apply_change_set"
    ) {
        definitions["DependencyCheck"] = dependency_site(true);
        definitions["DependencyFailure"] = dependency_site(false);
        if name != "apply_change_set" {
            definitions["ProofFailure"] = proof_failure();
            definitions["ProofCheck"] = json!({"type":"object", "properties":{
                "kind":string(), "status":string(), "implementation_hash":digest(),
                "contract_hash":digest(), "rule_hash":digest(), "primitive_assumptions": array(string())
            }});
        }
        let early = record(&[("dependency_upgrade", dependency_upgrade())], &[], false);
        let report = match name {
            "apply_change_set" => None,
            "build_package" => Some(record(
                &[
                    ("report", verifier_report()),
                    ("failures", array(json!({"$ref":"#/$defs/ProofFailure"}))),
                ],
                &[],
                false,
            )),
            _ => Some(verification()),
        };
        error["properties"]["verification"] = match report {
            Some(full) => json!({"oneOf":[early, full]}),
            None => early,
        };
    }
    definitions["ToolError"] = error;
    success["$defs"] = definitions;
    success
}

pub(super) fn build_verification_context() -> Value {
    record(
        &[
            ("native_resolutions_digest", digest()),
            ("foreign_assumptions", json!({"const":"ASSUMED"})),
        ],
        &[],
        false,
    )
}

// publication::static_image::static_evidence, including target layout pins.
fn static_startup() -> Value {
    let count = || json!({"type":"integer","minimum":0});
    let padding = record(&[("offset", count()), ("size", count())], &[], false);
    let geometry = record(&[
        ("field_offsets", array(count())), ("size", count()), ("alignment", count()),
        ("internal_padding", array(padding)), ("trailing_padding", count()), ("array_stride", count()),
    ], &[], false);
    let layout = record(&[
        ("struct_impl_hash", digest()), ("layout_hash", digest()), ("layout_descriptor", geometry),
        ("target_abi_profile", json!({"const":{"abi":"linux-x86_64-sysv","version":1}})),
    ], &[], false);
    let invariant = record(&[
        ("component_path", array(string())), ("component_ordinal", count()),
        ("struct_impl_hash", digest()), ("contract_hash", digest()), ("state", dictionary(json!({"type":["boolean","integer"]}))),
    ], &[], false);
    let slot = record(&[
        ("package", string()), ("name", string()), ("content_hash", digest()),
        ("owner", string()), ("struct_impl_hash", digest()), ("layout_hash", digest()),
        ("canonical_initializer", string()), ("invariants", array(invariant)),
    ], &[], false);
    let image = record(&[
        ("target", json!({"const":["x86_64","linux"]})), ("owners", dictionary(publication_inputs())),
        ("dependencies", dictionary(array(string()))), ("layouts", dictionary(layout)),
        ("slots", array(slot)),
    ], &[], false);
    record(&[("digest", digest()), ("image", image)], &[], false)
}

pub(super) fn build_inputs() -> Value {
    let binding = record(
        &[
            ("package_name", string()),
            ("interface_hash", digest()),
            ("impl_hash", digest()),
        ],
        &[],
        false,
    );
    let mut inputs = record(
        &[
            ("package_name", string()),
            ("version_hash", digest()),
            ("imports", imports()),
            ("resolved_dependencies", resolved_dependencies()),
            ("native_resolutions", native_resolutions()),
            ("bindings", array(binding)),
            ("target", string()),
            ("language_version", string()),
            ("language_component_registry_digest", digest()),
            ("rustc", string()),
            ("generated_source_sha256", digest()),
            ("capability_graph_digest", digest()),
            ("generated_header_sha256", digest()),
            ("hosted_link_sha256", digest()),
            ("static_startup", static_startup()),
            ("native_compiler",record(&[("version",string()),("verbose",string()),
                ("launcher_sha256",digest()),("compiler_sha256",digest())],&[],false)),
            ("artifact_kind", json!({"enum": ["native", "c_shared"]})),
            ("runtime_profile", json!({"enum": ["auto", "independent"]})),
            ("optimize", json!({"type": "boolean"})),
            ("pinned_heavy_loop", nullable(string())),
            ("pinned_heavy_quantum_ns", nullable(json!({"type": "integer"}))),
            ("pinned_heavy_policy", nullable(string())),
            ("word_receipts", dictionary(json!({"type":"object"}))),
            ("feature_contexts", array(digest())),
            ("refinement_contexts", array(digest())),
        ],
        &["feature_contexts","refinement_contexts","word_receipts","generated_header_sha256","native_compiler","hosted_link_sha256","static_startup"],
        false,
    );
    inputs["description"] = json!("Repeat the same build request with the complete build_inputs object as expected_build_inputs to check all inputs for equality.");
    inputs
}

pub(super) fn resolved_dependencies() -> Value {
    let mut receipt = array(record(
        &[
            ("importer", string()),
            ("library", string()),
            ("version_hash", digest()),
            ("imports", imports()),
        ],
        &[],
        false,
    ));
    receipt["description"] = json!("To check only the package dependency selection, supply resolved_dependencies as expected_dependencies.");
    receipt
}

pub(super) fn native_resolutions() -> Value {
    let mut receipt = array(record(
        &[
            ("library", string()),
            ("type", string()),
            ("symbol", string()),
            ("abi", string()),
            ("linkage", string()),
            ("identity", digest()),
            ("provenance", string()),
            ("metadata_sha256", digest()),
            ("shared_inventory", json!({"type":"object"})),
            ("version", nullable(string())),
            ("contract", json!({"type":"object"})),
            ("layouts", dictionary(json!({"type":"object"}))),
            ("owners", dictionary(digest())),
            ("impl_hash", digest()),
            ("assumed_contract_hash", digest()),
        ],
        &["layouts", "metadata_sha256", "shared_inventory"],
        true,
    ));
    receipt["description"] = json!("To check only native resolutions, supply native_resolutions as expected_native_resolutions. Use [] to require no native artifacts.");
    receipt
}
