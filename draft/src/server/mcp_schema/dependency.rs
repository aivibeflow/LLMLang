//! Dependency receipts returned for a concrete call site. The matching
//! producer is dependency_upgrade::Gate::check_sites.

use super::{array, dictionary, digest, function_cases, imports, nullable, publication_inputs, record, records, string};
use serde_json::{json, Value};

fn conditional(backends: &[&str], hashes: &[&str]) -> Value {
    let mut fields = vec![
        ("backend", json!({"enum":backends})),
        ("status", json!({"const":"CHECKED_CONDITIONAL"})),
    ];
    fields.extend(hashes.iter().map(|name| (*name, digest())));
    record(&fields, &[], false)
}

fn checked_arithmetic() -> Value {
    // generic_arithmetic::Projection emits one ordered specialization per
    // integer width for each body and public interface it certifies.
    let kinds = ["I8", "I16", "I32", "I64", "U8", "U16", "U32", "U64"];
    let positions = kinds.map(|name| json!({"properties":{"integer_type":{"const":name}}}));
    let case = record(&[
        ("integer_type", string()), ("status", json!({"const":"VERIFIED"})),
        ("identity", record(&[
            ("implementation_hash", digest()), ("provided_contract_hash", digest()),
            ("required_or_public_contract_hash", digest()),
        ], &[], false)),
        ("contract_ir", record(&[
            ("schema", json!({"const":"llmlang-contract-ir/scalar-v1"})),
            ("parameters", array(json!({"type":"object"}))), ("returns", string()),
            ("requires", array(json!({"type":"object"}))), ("ensures", array(json!({"type":"object"}))),
            ("errors", json!({"type":"object"})),
        ], &[], false)),
        ("proof", record(&[
            ("function", string()), ("impl_hash", sha256()), ("domains", json!({"type":"object"})),
            ("body", string()), ("refinement", string()),
            ("provided_contract_hash", sha256()), ("public_contract_hash", sha256()),
        ], &[], true)),
    ], &[], false);
    let mut group = record(&[
        ("kind", string()), ("status", json!({"const":"VERIFIED"})),
        ("implementation_hash", digest()), ("contract_hash", digest()), ("interface_hash", nullable(digest())),
        ("specializations", json!({"type":"array", "minItems":kinds.len(), "maxItems":kinds.len(),
            "items":case, "allOf":[{"prefixItems":positions}]})),
    ], &[], false);
    let part = |kind: &str, interface: Value, section: &str| json!({"properties":{
        "kind":{"const":kind}, "interface_hash":interface,
        "specializations":{"items":{"properties":{"proof":{"properties":{(section):{"const":"verified"}}}}}}
    }});
    let body = part("body_conformance", json!({"type":"null"}), "body");
    let public = part("public_refinement", digest(), "refinement");
    group["oneOf"] = json!([body,public]);
    record(&[
        ("backend", json!({"const":"generic_arithmetic"})),
        ("checks", json!({"type":"array","items":group,"allOf":[{"contains":body},{"contains":public}]})),
    ], &[], false)
}

fn sequence_provider() -> Value {
    // prove_sequence_provider selects both checks, in this order. A body
    // proof alone never certifies the public interface.
    let check = |kind: &str| {
        let mut fields = vec![
            ("kind", json!({"const":kind})),
            ("status", json!({"const":"VERIFIED"})),
            ("implementation_hash", digest()),
            ("contract_hash", digest()),
            ("rule_hash", digest()),
            ("predicate", string()),
            ("solver_check", json!({"type":"boolean"})),
            ("solver", record(&[
                ("version", string()),
                ("fingerprint", record(&[
                    ("executable", string()), ("version", string()),
                    ("executable_digest", digest()), ("mapped_files", dictionary(digest())),
                ], &[], false)),
            ], &[], false)),
            ("history_query_digest", digest()),
            ("primitive_assumptions", array(string())),
        ];
        if kind == "public_refinement" {
            fields.push(("interface_hash", digest()));
        }
        // A check can carry replay details specific to the selected sequence operation.
        record(&fields, &["history_query_digest", "primitive_assumptions"], true)
    };
    record(&[
        ("backend", json!({"const":"Z3"})),
        ("checks", json!({"type":"array", "minItems":2, "maxItems":2,
            "prefixItems":[check("body_conformance"), check("public_refinement")]})),
    ], &[], false)
}

fn query(backend: &str, tools: &[&str]) -> Value {
    let identities: Vec<_> = tools.iter().map(|name| {
        (*name, record(&[("version", string()), ("executable_sha256", digest())], &[], false))
    }).collect();
    record(&[
        ("backend", json!({"const":backend})),
        ("query_hash", digest()),
        ("tools", record(&identities, &[], false)),
    ], &[], false)
}

fn source_target() -> Value {
    record(&[
        ("arch", json!({"const":""})),
        ("os", json!({"enum":["c-lang","rust-lang"]})),
    ], &[], false)
}

fn sha256() -> Value {
    json!({"type":"string","pattern":"^sha256:[0-9a-f]{64}$"})
}

// A source-only vector clone has a language abort requirement. It does
// not establish a native trap or a runtime implementation of the primitive.
pub(super) fn source_abort() -> Value {
    record(&[
        ("kind", json!({"const":"source_requirement"})),
        ("execution", json!({"const":"Unsupported"})),
        ("execution_obligations", json!({"const":[
            "abort_without_return","fatal_reservation_failure","owned_buffer_lifetime"
        ]})),
        ("target", source_target()),
        ("caller", digest()),
        ("requirement", records::package_call()),
        ("implementation_hash", digest()),
        ("contract_hash", digest()),
        ("primitive", json!({"const":"builtin__trap"})),
        ("primitive_contract", record(&[
            ("primitive", json!({"const":"builtin__trap"})),
            ("provided_contract_hash", digest()),
            ("requires", json!({"const":[]})),
            ("outcomes", json!({"const":[{"kind":"aborts_process"}]})),
            ("effects", json!({"const":["terminate_process"]})),
        ], &[], false)),
        ("provider", publication_inputs()),
        ("language_version", string()),
        ("registry", digest()),
        ("source_requirement_hash", sha256()),
    ], &[], false)
}

pub(super) fn implementation() -> Value {
    let boogie = query("Boogie", &["Boogie", "Z3"]);
    let mut implementation = boogie.clone();
    implementation["properties"]["function_cases"] = function_cases();
    implementation["properties"]["trusted_runs"] = json!({
        "type":"array","minItems":1,"items":record(&[
            ("run_id",digest()), ("obligation_hash",digest()), ("trusted",json!({"const":true})),
            ("solver_check_avoided",json!({"const":true})), ("certificate_rechecked",json!({"const":false})),
        ], &[], false)
    });
    implementation["required"] = json!(["backend","query_hash"]);
    implementation["anyOf"] = json!([{"required":["tools"]},{"required":["trusted_runs"]}]);
    let primitive = record(
        &[
            ("backend", json!({"const":"primitive_registry"})),
            ("primitive_contract_hash", string()),
            ("correspondence_query_hash", digest()),
        ],
        &["correspondence_query_hash"],
        false,
    );
    let alternatives = vec![
        json!({"$ref":"#/$defs/SourceAbort"}),
        record(&[("status", json!({"const":"ASSUMED"})), ("runtime_digest", sha256())], &[], false),
        record(&[("backend", json!({"const":"exact_shared_length"})), ("body_hash", digest())], &[], false),
        records::record_provider(boogie),
        records::parametric_sum(implementation.clone()),
        records::pointer_identity(),
        records::errno_adapter(),
        json!({"$ref":"#/$defs/ForeignImplementation"}),
        implementation,
        primitive,
        // Shared forwarding carries a digest of the selected leaf proof.
        query("Z3", &["Z3"]),
        record(&[
            ("backend", json!({"const":"floating"})),
            ("status", json!({"const":"VERIFIED"})),
            ("context_hash", digest()),
            ("obligation_hash", digest()),
            ("toolchain_digest", digest()),
        ], &[], false),
        sequence_provider(),
        records::numeric_io(),
        checked_arithmetic(),
        conditional(&["checked_file_read", "checked_file_write", "checked_hosted_stdio"],
            &["source_query_hash", "native_query_hash"]),
        conditional(&["checked_file_release", "checked_file_seek"], &["obligation_hash", "query_hash"]),
        conditional(&["checked_stdio_acquisition"],
            &["fcntl_return_hash", "cleanup_impl_hash", "ownership_query_hash"]),
        conditional(&["checked_file_open", "checked_literal_write"], &["query_hash"]),
        conditional(&["checked_owned_close"], &["obligation_hash", "cleanup_impl_hash"]),
        conditional(&["checked_bootstrap_read_tail"], &["obligation_hash", "read_query_hash"]),
        conditional(&["checked_bootstrap_write_all_tail"], &["obligation_hash", "write_query_hash"]),
        conditional(&["checked_bootstrap_stdin_tail", "checked_bootstrap_stdout_tail"],
            &["obligation_hash", "ownership_query_hash"]),
    ];
    json!({"oneOf":alternatives})
}

// Early resolution failures may precede selection of a caller, target or
// implementation. A passing proof must identify all three and its context.
pub(super) fn site(verified: bool) -> Value {
    let resolved = |schema: Value| if verified { schema } else { nullable(schema) };
    let native = record(&[("arch", string()), ("os", string())], &[], false);
    let target = json!({"oneOf":[native,source_target()]});
    let query = query("Boogie", &["Boogie", "Z3"]);
    let cases = json!({"enum":["identical_public_case_contract", "required_public_cases_preserved"]});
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
                json!({"oneOf":[{"enum":[
                    "identical_scalar_contract_ir","identical_empty_contract","exact_required_contract",
                    "identical_exact_contract","identical_sequence_contract","identical_record_result_contract",
                    "identical_selected_read_prefix","identical_file_contract","identical_checked_contract",
                    "verified_call_refinement"
                ]}, cases, query]}),
            ),
            ("implementation_proof", json!({"$ref":"#/$defs/DependencyImplementation"})),
            ("retained_callback", records::retained_callback()),
            ("importer_version", digest()),
            ("selected_record_types", json!({"oneOf":[records::record_types(), {"const":{}}]})),
            ("resolved_structures", dictionary(record(&[
                ("struct_impl_hash", digest()),
                ("layout_hash", digest()),
                ("type_hash", digest()),
            ], &[], false))),
            ("public_forward", records::public_forward()),
            ("execution", json!({"const":"Unsupported"})),
            ("source_requirement", json!({"$ref":"#/$defs/SourceAbort"})),
            ("provider_inputs_hash", digest()),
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
            "retained_callback", "importer_version", "selected_record_types", "public_forward",
            "resolved_structures",
            "provider_inputs_hash", "execution", "source_requirement",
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
    // A mixed expression may call a scalar function. Only that kind of
    // case refinement can carry an empty record map and no named leaves.
    site["if"] = json!({"required":["selected_record_types"],
        "properties":{"selected_record_types":{"const":{}}}});
    site["then"] = json!({"required":["refinement_proof"],
        "properties":{"refinement_proof":cases, "resolved_structures":false}});
    if verified {
        site["allOf"] = json!([
            records::callback_requirements(),
            {
                "if":{"required":["implementation_proof"],"properties":{
                    "implementation_proof":{"required":["backend"],"properties":{"backend":{"const":"floating"}}}
                }},
                "then":{"required":["callable_boundary_hash"],"properties":{
                    "target":{"const":{"arch":"x86_64","os":"linux"}},
                    "binding_scope":{"const":["",""]}, "assumptions":{"const":[]},
                    "obligation":{"const":"dependency_compatibility"},
                    "refinement_proof":{"enum":["identical_empty_contract","verified_call_refinement"]},
                    "source_effects":false, "feature_context":false, "loan_frame":false
                }},
                "else":{"properties":{"refinement_proof":{"not":{"const":"verified_call_refinement"}}}}
            },
            {
                "if":{"required":["implementation_proof"],"properties":{
                    "implementation_proof":{"required":["selector"]}
                }},
                "then":{"oneOf":[
                    {"required":["public_forward"],"properties":{"refinement_proof":{"const":"identical_exact_contract"}}},
                    {"properties":{"public_forward":false,"refinement_proof":{"const":"identical_empty_contract"}}}
                ]},
                "else":{"properties":{"public_forward":false}}
            },
            {
                "if":{"properties":{"target":source_target()}},
                "then":{"required":["execution"]},
                "else":{"properties":{"execution":false,"source_requirement":false}}
            },
            {
                "if":{"required":["source_requirement"]},
                "then":{"required":["implementation_proof"],"properties":{
                    "implementation_proof":{"$ref":"#/$defs/SourceAbort"},
                    "refinement_proof":false,"qualified_interface":{"pattern":r"^[^.]+(?:\.[^.]+)+$"}
                }},
                "else":{"required":["refinement_proof"],"properties":{
                    "implementation_proof":{"not":{"required":["source_requirement_hash"]}}
                }}
            }
        ]);
        // The ordinary frame reuses the unchanged, proved I/O publication.
        // Its receipt selects provider inputs instead of repeating the proof.
        site["oneOf"] = json!([
            {"required":["implementation_proof"],
             "properties":{"provider_inputs_hash":false,"selected_record_types":false,
                 "refinement_proof":{"not":cases}}},
            // A mixed call needs both the selected types and the proof of
            // the provider's public cases. Neither establishes the other.
            {"required":["selected_record_types","refinement_proof","implementation_proof","callable_boundary_hash"],
             "properties":{
                 "target":{"const":{"arch":"x86_64","os":"linux"}},
                 "binding_scope":{"const":["x86_64","linux"]},
                 "provider_inputs_hash":false, "refinement_proof":cases,
                 "implementation_proof":{"required":["backend","function_cases"],"properties":{
                     "backend":{"const":"Boogie"},
                     "function_cases":{"contains":{
                         "required":["implementation_hash","contract_hash","query_hash"],
                         "properties":{"role":{"const":"public"},"status":{"const":"VERIFIED"},
                             "implementation_hash":digest(),"contract_hash":digest(),"query_hash":digest()}
                     }}
                 }}
             }},
            {"required":["provider_inputs_hash"],
             "properties":{"refinement_proof":{"const":"identical_exact_contract"},
                 "implementation_proof":false,"selected_record_types":false}},
            {"required":["selected_record_types"],
             "properties":{"refinement_proof":{"enum":["identical_empty_contract","identical_record_result_contract"]},
                 "implementation_proof":false,"provider_inputs_hash":false}},
        ]);
    }
    site
}
