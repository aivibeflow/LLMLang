//! Typed evidence for selected record calls, callbacks and foreign forwarding.
use super::{digest, nullable, record, string};
use serde_json::{json, Value};

fn direct_call() -> Value {
    record(&[("impl_hash", digest()), ("required_contract_hash", digest())], &[], false)
}

pub(super) fn package_call() -> Value {
    record(&[
        ("package_slot", string()),
        ("qualified_interface", string()),
        ("required_interface_hash", digest()),
        ("required_contract_hash", digest()),
        ("function_signature_hash", digest()),
    ], &[], false)
}

// Both maps are keyed by structure implementation hash. A record boundary
// reaches at least one structure, even if only the result carries a record.
pub(super) fn record_types() -> Value {
    json!({"type":"object", "minProperties":1, "propertyNames":digest(), "additionalProperties":digest()})
}

pub(super) fn retained_callback() -> Value {
    let mut inputs = record(&[
        ("language", string()),
        ("registry", digest()),
        ("caller", digest()),
        ("consumer", direct_call()),
        ("requirement", package_call()),
        ("boundary", digest()),
        ("kind", json!({"enum":["scalar","unsafe_pointer_identity","owned_record"]})),
        ("layout", nullable(digest())),
    ], &[], false);
    inputs["if"] = json!({"properties":{"kind":{"const":"owned_record"}}});
    inputs["then"] = json!({"properties":{"layout":digest()}});
    inputs["else"] = json!({"properties":{"layout":{"type":"null"}}});
    record(&[("inputs", inputs), ("digest", digest())], &[], false)
}

// records::selection starts with the exact same Boogie receipt as the
// implication, then attaches the local construction and destruction facts.
pub(super) fn record_provider(mut query: Value) -> Value {
    query["properties"]["record_effects"] = record(&[
        ("scope", json!({"const":"owned_record_transform"})),
        ("features", json!({"type":"array","uniqueItems":true,"items":{"const":"lang.type.i64"}})),
        ("layouts", record_types()),
        ("calls", json!({"const":[]})),
        ("cleanup", json!({"const":[]})),
        ("body_hash", digest()),
        ("signature", digest()),
        ("public_contract", digest()),
        ("required_contract", digest()),
        ("target", json!({"const":["x86_64","linux"]})),
    ], &[], false);
    query["required"].as_array_mut().unwrap().push(json!("record_effects"));
    query
}

pub(super) fn pointer_identity() -> Value {
    record(&[
        ("backend", json!({"const":"pointer_identity"})),
        ("query_hash", digest()),
    ], &[], false)
}

pub(super) fn parametric_sum(provider: Value) -> Value {
    record(&[
        ("backend", json!({"const":"parametric_sum"})),
        ("provider", digest()),
        ("type_arguments", json!({"type":"array","minItems":1,"items":string()})),
        ("obligation_hash", digest()),
        ("provider_proof", provider),
    ], &["provider_proof"], false)
}

fn resolved_binding() -> Value {
    let interface = record(&[
        ("name", string()), ("version_hash", digest()), ("interface_hash", digest()),
        ("required_contract_hash", digest()),
    ], &[], false);
    record(&[
        ("target_arch", string()), ("target_os", string()),
        ("binding_arch", json!({"type":"string"})), ("binding_os", json!({"type":"string"})),
        ("interface", interface), ("provider_inputs_hash", digest()),
    ], &[], false)
}

fn resolved_call() -> Value {
    record(&[
        ("callee_impl_hash", digest()), ("required_contract_hash", digest()), ("binding", resolved_binding()),
    ], &[], false)
}

pub(super) fn numeric_io() -> Value {
    let provider = |first, second| record(&[
        ("implementation", digest()), ("catalog_digest", digest()),
        ("binding", resolved_binding()), (first, digest()), (second, digest()),
    ], &[], false);
    json!({"oneOf":[
        provider("ownership_query_hash", "cleanup"),
        provider("source_query_hash", "native_query_hash"),
    ]})
}

fn checked_callback(abi_contract: Value) -> Value {
    let call = |kind: &str, pin| record(&[
        ("kind", json!({"const":kind})), ("reference", pin),
    ], &[], false);
    let local = call("direct_call", direct_call());
    let external = call("package_call", package_call());
    let body = record(&[
        ("kind", json!({"const":"checked_apply"})),
        ("argument", json!({"const":{"kind":"binding","id":0}})),
        ("consumer", local.clone()),
        ("callback", json!({"oneOf":[local,external]})),
    ], &[], false);
    let abi = record(&[
        ("contract", abi_contract),
        ("slot", record(&[("parameter", json!({"type":"integer","minimum":0}))], &[], false)),
        ("spelling", string()),
    ], &[], false);
    let slot = record(&[
        ("obligation_hash", digest()), ("application", direct_call()), ("abi", abi), ("body", body),
    ], &[], false);
    // The single callback uses the object directly. Additional slots form an ordered array.
    json!({"oneOf":[{"type":"null"},slot,{"type":"array","minItems":2,"items":slot}]})
}

pub(super) fn foreign(native_resolution: Value, abi_contract: Value) -> Value {
    let mut proof = record(&[
        ("backend", json!({"enum":["typed_unsafe_package_tail","typed_unsafe_package_relay"]})),
        ("status", json!({"const":"CHECKED_CONDITIONAL"})),
        ("obligation_hash", digest()), ("query_hash", digest()),
        ("native_resolution", native_resolution),
        ("checked_callback", checked_callback(abi_contract)),
        ("selected_edge", resolved_call()),
        ("child_proof", json!({"$ref":"#/$defs/ForeignImplementation"})),
    ], &["checked_callback","selected_edge","child_proof"], false);
    proof["if"] = json!({"properties":{"backend":{"const":"typed_unsafe_package_tail"}}});
    proof["then"] = json!({"required":["checked_callback"],"properties":{"selected_edge":false,"child_proof":false}});
    proof["else"] = json!({"required":["selected_edge","child_proof"],"properties":{"checked_callback":false}});
    proof
}

// The public adapter keeps the complete package reference and original
// positional arguments. Its certificate does not depend on provider code.
pub(super) fn public_forward() -> Value {
    let invocation = record(&[
        ("package_call", package_call()),
        ("arguments", json!({"type":"array","minItems":1,"items":{
            "type":"array","minItems":2,"maxItems":2,"prefixItems":[{"const":"var"},string()]
        }})),
    ], &[], false);
    record(&[
        ("caller_impl_hash", digest()), ("required", package_call()), ("rule_hash", digest()),
        ("predicate", string()), ("query_hash", digest()),
        ("projection", json!({"type":"array","minItems":1,"maxItems":1,"items":{
            "type":"array","minItems":2,"maxItems":2,"prefixItems":[{"const":"return"},invocation]
        }})),
    ], &[], false)
}

pub(super) fn errno_adapter() -> Value {
    use llmlang_spg::canonical_ast::errno_adapter::Op;
    let inequality = record(&[
        ("coefficients", json!({"type":"array","minItems":3,"maxItems":3,"items":{"type":"integer"}})),
        ("upper", json!({"type":"integer"})),
    ], &[], false);
    let bounds = record(&[
        ("guard", json!({"type":"array","minItems":2,"maxItems":2,"items":inequality})),
        ("stored", json!({"const":"-raw"})),
        ("unchanged", json!({"type":"array","minItems":1,"items":{
            "type":"array","minItems":2,"maxItems":2,"items":{"type":"integer"}
        }})),
        ("caller_premises", json!({"const":["exclusive_current_errno_slot","no_intervening_slot_change"]})),
        ("success", record(&[
            ("premises", json!({"type":"array","minItems":2,"maxItems":2,"items":inequality})),
            ("result", json!({"const":"raw as I32"})), ("errno", json!({"const":"unchanged"})),
        ], &[], false)),
    ], &["caller_premises","success"], false);
    let mut proof = record(&[
        ("status", json!({"const":"CHECKED_CONDITIONAL"})), ("rule_hash", digest()),
        ("operation", string()), ("query_hash", digest()),
        ("calls", json!({"type":"array","items":resolved_call()})),
        ("providers", json!({"type":"array","items":{"oneOf":[
            {"type":"object","required":["catalog_digest"],"properties":{"catalog_digest":digest()}},
            {"type":"object","required":["status","primitive_contract_hash","implementation_hash"],
             "properties":{"status":{"const":"ASSUMED"},"primitive_contract_hash":string(),"implementation_hash":digest()}}
        ]}})),
        ("assumptions", json!({"type":"array","items":string()})),
        ("selector", json!({"const":["non_null_task","fallback_non_null_thread"]})),
        ("bounds", nullable(bounds)),
    ], &[], false);
    // A syscall adds a third provider to the two errno slots. Converting its
    // result to I32 also requires the success bound and caller premises.
    let variant = |ops: &[Op], bounds: Value| {
        let count = ops[0].roles().len();
        let size = json!({"minItems":count, "maxItems":count});
        let roles: Vec<_> = ops.iter().map(|op| op.role()).collect();
        let operation = format!(r"^[^.\s]+(?:\.[^.\s]+)*\.({})$", roles.join("|"));
        json!({"properties":{"operation":{"pattern":operation}, "bounds":bounds,
            "calls":size,"providers":size,"assumptions":size}})
    };
    proof["oneOf"] = json!([
        variant(&[Op::Location, Op::Get, Op::Set], json!({"type":"null"})),
        variant(&[Op::Close, Op::Seek], json!({"type":"object",
            "properties":{"caller_premises":false,"success":false}})),
        variant(&[Op::Fchmod, Op::Ftruncate, Op::Fsync, Op::Dup3, Op::Dup],
            json!({"type":"object","required":["caller_premises","success"]})),
    ]);
    proof
}

// A complete record receipt also looks like a scalar Boogie receipt after
// stripping record_effects. Check the retained kind before choosing a shape.
pub(super) fn callback_requirements() -> Value {
    let kind = |name: &str| json!({"properties":{"inputs":{"properties":{"kind":{"const":name}}}}});
    json!({"oneOf":[
        {"properties":{"retained_callback":false, "importer_version":false,
            "implementation_proof":{"properties":{
                "record_effects":false, "backend":{"not":{"const":"pointer_identity"}}
            }}}},
        {"required":["retained_callback","importer_version","implementation_proof"],"properties":{
            "retained_callback":kind("owned_record"),
            "refinement_proof":{"type":"object"},
            "implementation_proof":{"required":["record_effects"]}
        }},
        {"required":["retained_callback","importer_version","implementation_proof"],"properties":{
            "retained_callback":kind("unsafe_pointer_identity"),
            "refinement_proof":{"const":"identical_empty_contract"},
            "implementation_proof":{"required":["backend"],"properties":{"backend":{"const":"pointer_identity"}}}
        }},
        {"required":["retained_callback","importer_version","implementation_proof"],"properties":{
            "retained_callback":kind("scalar"),
            "implementation_proof":{"required":["backend"],"properties":{"backend":{"const":"Boogie"},"record_effects":false}}
        }}
    ]})
}
