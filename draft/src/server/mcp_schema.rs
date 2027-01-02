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

fn function_cases() -> Value {
    array(record(
        &[
            ("role", json!({"enum":["provided","public","required"]})),
            ("rule_hash", digest()),
            ("status", string()),
            ("reason", string()),
            ("specification", string()),
            ("dependencies", array(json!({"type":"object"}))),
        ],
        &["reason", "specification", "dependencies"],
        true,
    ))
}

mod dependency;
mod records;

fn caller_selection() -> Value {
    record(
        &[("caller", publication_inputs()), ("providers", dictionary(publication_inputs()))],
        &[], false,
    )
}

// A new, changed or retired reverse dependency need not have a single
// call site. Preserve the complete selections on both sides of the edit.
fn dependency_failure() -> Value {
    let mut reverse = record(
        &[
            ("status", json!({"const":"REJECTED"})),
            ("code", json!({"const":"Conflict"})),
            ("message", string()),
            ("obligation", json!({"const":"reverify_affected_caller"})),
            ("caller_package", string()),
            ("previous_selection", nullable(caller_selection())),
            ("candidate_selection", nullable(caller_selection())),
        ],
        &[], false,
    );
    reverse["not"] = json!({"properties":{
        "previous_selection":{"type":"null"}, "candidate_selection":{"type":"null"}
    }});
    json!({"oneOf":[dependency::site(false), reverse]})
}

pub(super) fn dependency_upgrade() -> Value {
    record(
        &[
            ("ok", json!({"type":"boolean"})),
            ("feature_contexts", array(digest())),
            ("lifecycle_contexts", dictionary(digest())),
            ("providers", dictionary(publication_inputs())),
            ("affected_callers", dictionary(caller_selection())),
            ("checks", array(json!({"$ref":"#/$defs/DependencyCheck"}))),
            (
                "failures",
                array(json!({"$ref":"#/$defs/DependencyFailure"})),
            ),
            ("message", string()),
        ],
        &["message","feature_contexts","lifecycle_contexts","affected_callers"],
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
            ("function_cases", function_cases()),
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
            "function_cases",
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
            ("evidence_update", json!({"enum":["skipped","workspace","publication"]})),
            ("fresh_obligations", array(digest())),
            (
                "failures",
                array(json!({"oneOf":[
                    {"$ref":"#/$defs/ProofFailure"}, {"$ref":"#/$defs/DependencyFailure"}
                ]})),
            ),
        ],
        &["changed_package_pins", "dependency_upgrade", "run_ids","native_candidate","evidence_update","fresh_obligations"],
        true,
    )
}

/// A refusal carries one authoring diagnostic, sometimes with companion checks.
/// Keep these envelopes closed. A projection may grow new evidence, but must
/// carry the identity or refusal state emitted by its producer.
fn authoring_verification(dependency: Value) -> Value {
    let evidence = || json!({"type":"object", "minProperties":1});
    let projection = |key, value| record(&[(key, value)], &[], true);
    let tagged = |key, value| record(&[(key, value)], &[], false);
    let query = || projection("query_hash", digest());
    let status = || projection("status", string());
    let mut choices = vec![dependency];
    for (name, identity) in [
        ("application_abi", "query_hash"),
        ("scoped_record_abi", "query_hash"),
        ("compiler_launcher_receive", "query_hash"),
        ("dependent_syscall_abi", "projection_hash"),
        ("dependent_buffer_forwarding", "source_hash"),
        ("file_cleanup", "source_digest"),
        ("file_acquisition", "provided_contract_hash"),
        ("file_seek", "provided_contract_hash"),
        ("frame_validator", "body_hash"),
        ("guarded_renderer", "body_hash"),
    ] {
        let mut fields = vec![(identity, digest())];
        if matches!(name, "application_abi" | "scoped_record_abi") {
            fields.push(("query", evidence()));
        } else {
            fields.push(("status", string()));
        }
        choices.push(tagged(name, record(&fields, &[], true)));
    }
    choices.push(tagged(
        "fixed_output_operand",
        projection(
            "status",
            json!({"const":"REFUSED_MISSING_ACTIVE_PROVIDER_PREMISE"}),
        ),
    ));

    let operation = json!({"enum":["dispose","stdin","stdout","stderr","read","write",
        "close","seek","open","write_all","read_exact"]});
    let mut request = record(
        &[
            ("operation", operation),
            ("signature", evidence()),
            ("named", string()),
            ("contract", digest()),
            ("profile", evidence()),
            (
                "records",
                array(record(
                    &[
                        ("record", digest()),
                        ("layout", digest()),
                        ("type", digest()),
                    ],
                    &[],
                    false,
                )),
            ),
            ("import", nullable(evidence())),
            ("providers", array(evidence())),
            ("declarations", array(record(&[
                ("interface_hash", digest()),
                ("implementation_hash", digest()),
                ("declaration", evidence()),
                ("import", evidence()),
                ("effect", nullable(string())),
                ("contract_hash", digest()),
                ("abi", native_contract()),
            ], &[], false))),
            ("requirements", array(string())),
            ("local_transfer_interface", digest()),
        ],
        &["local_transfer_interface"],
        false,
    );
    request["if"] = json!({"properties":{"operation":{"enum":["write_all","read_exact"]}}});
    request["then"] = json!({"required":["local_transfer_interface"]});
    request["else"] = json!({"not":{"required":["local_transfer_interface"]}});
    let effects = [
        ("acquire_descriptor", "fresh_descriptor", "unspecified"),
        ("close_descriptor", "consumed", "consumed"),
        ("read_prefix", "written_prefix", "unspecified"),
    ].map(|(effect, nonnegative, negative)| record(&[
        ("status", json!({"const":"CHECKED_LOCAL_USE"})),
        ("interface_hash", digest()),
        ("rule_hash", digest()),
        ("effect", json!({"const":effect})),
        ("nonnegative", json!({"const":nonnegative})),
        ("negative", json!({"const":negative})),
        ("query_hash", digest()),
    ], &[], false));
    let mut darwin = record(
        &[
            ("status", json!({"const":"REQUIRES_PROOF"})),
            ("source_digest", digest()),
            ("request", request),
            ("effect_checks", array(json!({"oneOf":effects}))),
            (
                "release_helper",
                record(
                    &[
                        ("status", json!({"const":"CHECKED_HELPER"})),
                        ("query_hash", digest()),
                        ("record_impl_hash", digest()),
                        ("emitted_helper_hash", digest()),
                    ],
                    &[],
                    true,
                ),
            ),
            (
                "release_dispatch",
                record(
                    &[
                        ("status", json!({"const":"CHECKED_LOCAL_RELEASE"})),
                        ("source_digest", digest()),
                        ("helper_query_hash", digest()),
                        ("receiver", json!({"enum":["exclusive","owned"]})),
                        ("callback_interface_hash", digest()),
                        ("required_return_dispositions", json!({"const":["consumed"]})),
                        ("query_hash", digest()),
                    ],
                    &[],
                    false,
                ),
            ),
            (
                "acquisition_exits",
                record(
                    &[
                        ("status", json!({"const":"CHECKED_LOCAL_EXITS"})),
                        ("source_digest", digest()),
                        ("query_hash", digest()),
                        ("record_impl_hash", digest()),
                        ("acquisition_interface_hash", digest()),
                        ("inspection_interface_hashes", array(digest())),
                        ("required_cleanup", string()),
                        ("exits", array(record(&[
                            ("inspections", json!({"type":"integer","minimum":0})),
                            ("action", json!({"enum":["no_owner","requires_cleanup","transfer"]})),
                        ], &[], false))),
                    ],
                    &[],
                    false,
                ),
            ),
        ],
        &["release_helper", "release_dispatch", "acquisition_exits"],
        false,
    );
    darwin["if"] =
        json!({"properties":{"request":{"properties":{"operation":{"enum":["dispose","close"]}}}}});
    darwin["then"] = json!({"required":["release_helper","release_dispatch"]});
    darwin["else"] = json!({"not":{"anyOf":[{"required":["release_helper"]},{"required":["release_dispatch"]}]}});
    darwin["allOf"] = json!([{
        "if":{"properties":{"request":{"properties":{"operation":{"enum":["stdin","stdout","stderr","open"]}}}}},
        "then":{"required":["acquisition_exits"]},
        "else":{"not":{"required":["acquisition_exits"]}}
    }]);
    choices.push(tagged("darwin_file", darwin));

    for name in ["foreign_loan", "local_storage"] {
        choices.push(record(
            &[(name, query()), ("loan_review", query())],
            &[],
            false,
        ));
    }
    choices.push(record(
        &[
            (
                "linux_frame",
                record(
                    &[
                        ("kind", json!({"enum":["child","pipe","socket"]})),
                        ("source_hash", digest()),
                        ("application_admitted", json!({"const":false})),
                    ],
                    &[],
                    true,
                ),
            ),
            ("descriptor_ownership", projection("source_hash", digest())),
            ("pipe_memory", query()),
            ("pipe_requirements", evidence()),
            ("pipe_lowering", evidence()),
            ("pipe_root", evidence()),
        ],
        &[
            "descriptor_ownership",
            "pipe_memory",
            "pipe_requirements",
            "pipe_lowering",
            "pipe_root",
        ],
        false,
    ));
    choices.push(record(
        &[
            ("bounded_transfer", projection("source_hash", digest())),
            ("bounded_diagnostic", status()),
            ("transfer_launch", status()),
            ("transfer_access", evidence()),
        ],
        &["bounded_diagnostic", "transfer_launch", "transfer_access"],
        false,
    ));
    choices.push(record(
        &[
            ("site", query()),
            ("conditional_progress", query()),
            ("returning_frame", status()),
            ("caller_composition", evidence()),
            ("lexical_source", evidence()),
            ("lexical_check", status()),
            ("interval", status()),
        ],
        &[
            "caller_composition",
            "lexical_source",
            "lexical_check",
            "interval",
        ],
        false,
    ));

    // Entry and scoped source gates return their evidence directly.
    let list = || json!({"type":"array"});
    choices.push(record(
        &[
            ("status", json!({"const":"STAGED_ENTRY_REFUSED"})),
            ("query_hash", digest()),
            ("direct_call", list()),
            ("graph", digest()),
            ("root", evidence()),
            ("site", string()),
            ("participants", list()),
            ("unchecked_obligations", evidence()),
            ("resolved_calls", evidence()),
            ("cleanup", list()),
            ("links", list()),
            ("bindings", list()),
            ("dependencies", list()),
            ("environment", digest()),
            ("environment_applied", json!({"const":false})),
            ("startup", evidence()),
            ("stored", json!({"const":false})),
            ("admitted", json!({"const":false})),
        ],
        &[],
        false,
    ));
    choices.push(record(
        &[
            ("nomination", digest()),
            ("member", list()),
            ("candidate", evidence()),
            ("base", digest()),
            ("private_version", digest()),
            ("context", digest()),
            ("requirements", digest()),
            ("source_reserve", evidence()),
            ("premise_checks", list()),
            ("internal_lemmas", evidence()),
            ("features", array(string())),
            ("caller_sites", revision()),
            ("root_proof", json!({"type":"null"})),
            ("publication", json!({"const":"Unsupported"})),
            ("execution", json!({"const":"Unsupported"})),
        ],
        &[],
        false,
    ));
    json!({"oneOf": choices})
}

/// A stale replacement compares the proposed publication with the live slot.
/// A slot can be absent even when the client supplied an expected selection.
fn publication_conflict() -> Value {
    let comparison = record(
        &[
            ("package_name", string()),
            ("previous", nullable(publication_inputs())),
            ("candidate", publication_inputs()),
        ],
        &[],
        false,
    );
    record(&[("publication", comparison)], &[], false)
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
        definitions["SourceAbort"] = dependency::source_abort();
        definitions["DependencyImplementation"] = dependency::implementation();
        definitions["ForeignImplementation"] = records::foreign(native_resolution(), native_contract());
        definitions["DependencyCheck"] = dependency::site(true);
        definitions["DependencyFailure"] = dependency_failure();
        if name != "apply_change_set" {
            definitions["ProofFailure"] = proof_failure();
            definitions["ProofCheck"] = json!({"type":"object", "properties":{
                "kind":string(), "status":string(), "implementation_hash":digest(),
                "contract_hash":digest(), "rule_hash":digest(), "primitive_assumptions": array(string()),
                "fresh_obligation_hash":digest()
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
            Some(full) if matches!(name, "verify_workspace" | "commit_workspace" | "import_package") => {
                json!({"oneOf":[early, full, publication_conflict()]})
            }
            Some(full) => json!({"oneOf":[early, full]}),
            None => authoring_verification(early),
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

// native_region::protocol::attachment indexes transactions by implementation
// and their selected layouts by structure. Replay checks the exact values.
fn managed_protocols() -> Value {
    let by_hash = |item: Value| json!({
        "type":"object", "minProperties":1, "propertyNames":digest(), "additionalProperties":item
    });
    let layout = record(&[("type_hash", digest()), ("layout_hash", digest())], &[], false);
    let flag = || json!({"enum":["true","false"]});
    let decisions = record(&[
        ("release", flag()), ("initial", flag()),
        ("busy", json!({"enum":["published.editing","!published.editing"]})),
        ("busy_result", flag()), ("reserve", flag()),
        ("edit_filter", json!({"enum":["!=","=="]})), ("edit_value", flag()),
        ("short_circuit", json!({"enum":["||","&&"]})), ("rejected_result", flag()),
        ("slot", json!({"enum":["candidate","before"]})), ("accepted_result", flag()),
    ], &[], false);
    let protocol = record(&[
        ("runtime_sha256", digest()), ("lowered_body", digest()), ("decisions", decisions),
        ("calls", json!({"type":"array", "minItems":2,
            "prefixItems":[{"const":"admit"},{"const":"update"}],
            "items":{"enum":["checked_add","checked_sub","read"]}})),
        ("premises", json!({"type":"array","minItems":1,"items":string()})),
    ], &[], false);
    let mut abi = native_contract();
    abi["properties"]["target_abi"] = json!({"const":llmlang_spg::LINUX_X86_64_C_ABI});
    abi["properties"]["calling_convention"] = json!({"const":llmlang_spg::abi_contract::C_CALLING_CONVENTION});
    abi["properties"]["result"] = json!({"type":"object"});
    by_hash(record(&[
        ("context_hash", digest()), ("query_digest", digest()), ("function_abi", abi),
        ("layouts", by_hash(layout)), ("protocol", protocol),
    ], &[], false))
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
            ("managed_protocols", managed_protocols()),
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
        &["feature_contexts","refinement_contexts","word_receipts","generated_header_sha256","native_compiler",
          "hosted_link_sha256","static_startup","managed_protocols"],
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

// A receipt describes each symbol's calling convention independently of
// its library. The backend rederives the complete classification on replay.
fn native_contract() -> Value {
    use llmlang_spg::abi_contract::{target_profile, C_CALLING_CONVENTION, WIN64_CALLING_CONVENTION};
    let object = || json!({"type": "object"});
    let profiles: Vec<_> = llmlang_spg::native_candidates::SUPPORTED_ABI_TARGETS
        .iter()
        .map(|abi| {
            let profile = target_profile(abi).expect("registered native target ABI");
            json!({"properties": {
                "target_abi": {"const": profile.abi},
                "arch": {"const": profile.arch},
                "os": {"const": profile.os},
                "data_model": {"const": profile.data_model},
                "formula_version": {"const": profile.formula_version},
            }})
        })
        .collect();
    let mut contract = record(
        &[
            ("target_abi", string()),
            ("arch", string()),
            ("os", string()),
            ("calling_convention", json!({"enum": [C_CALLING_CONVENTION, WIN64_CALLING_CONVENTION]})),
            ("formula_version", json!({"type": "integer"})),
            ("data_model", string()),
            ("attributes", object()),
            ("parameters", array(object())),
            ("result", nullable(object())),
            ("callbacks", json!({"type": "array", "minItems": 1, "items": object()})),
        ],
        &["callbacks"],
        false,
    );
    contract["oneOf"] = Value::Array(profiles);
    contract["if"] = json!({"properties": {"calling_convention": {"const": WIN64_CALLING_CONVENTION}}});
    contract["then"] = json!({"properties": {
        "target_abi": {"const": llmlang_spg::LINUX_X86_64_C_ABI},
        "attributes": {"maxProperties": 0}, "callbacks": false,
    }});
    contract
}

fn native_resolution() -> Value {
    record(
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
            ("contract", native_contract()),
            ("layouts", dictionary(json!({"type":"object"}))),
            ("owners", dictionary(digest())),
            ("impl_hash", digest()),
            ("assumed_contract_hash", digest()),
        ],
        &["layouts", "metadata_sha256", "shared_inventory"],
        true,
    )
}

pub(super) fn native_resolutions() -> Value {
    let mut receipt = array(native_resolution());
    receipt["description"] = json!("To check only native resolutions, supply native_resolutions as expected_native_resolutions. Use [] to require no native artifacts.");
    receipt
}
