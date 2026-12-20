//! Report the exact ordinary validator's typed length and capacity prefix on an authoring refusal.

use super::{ordinary_call_inventory, require_whole_body_verification, resolve_providers};
use crate::{hash, invalid, validation, Package, Result};
use llmlang_spg::{
    canonical_ast::{
        frame_validator::{vir_prefix, SIGNATURE},
        validator_calls_source::ResolvedCall as SourceCall,
        AstEnvelope, BodyType, DirectCall, DirectCallSignature, Expression, ScalarCallSignature,
        ScalarType, Statement, BOOTSTRAP_LENGTH_CONTRACT,
    },
    named_function_text::ordinary_validator::{
        decode_candidate, encode_candidate, CandidateScope, OWNER, TARGET,
    },
    FunctionSignature,
};
use serde_json::{json, Value};

pub(crate) fn require_source_verification(
    owner: &str,
    package: &Package,
    signature: &FunctionSignature,
    source: &str,
    provided: &str,
    target: (&str, &str),
) -> Result<String> {
    if owner == OWNER && target == TARGET && provided == BOOTSTRAP_LENGTH_CONTRACT {
        if let Ok(diagnostic) = project(package, signature, source) {
            return Err(
                invalid("frame validator whole-body verification is required")
                    .with_verification(json!({ "frame_validator": diagnostic })),
            );
        }
    }
    require_whole_body_verification(package, signature, source, provided, target)
}

fn project(package: &Package, signature: &FunctionSignature, source: &str) -> Result<Value> {
    let scope = CandidateScope {
        owner: OWNER,
        manifest: &package.manifest,
        target: TARGET,
    };
    let providers = resolve_providers(
        package,
        BOOTSTRAP_LENGTH_CONTRACT,
        &ordinary_call_inventory::expected_sites(),
    )?;
    let resolve = |reference: &_| resolve(package, &providers, reference);
    let mut fixture = package.clone();
    let signature_hash = fixture
        .stage_function_signature(&signature.typed)
        .map_err(validation)?;
    let (_, wire) =
        encode_candidate(scope, &signature_hash, source, resolve).map_err(validation)?;
    // The independent reader checks the whole normalized body identity and
    // matches every call against the resolved declarations and exact pins.
    let function = decode_candidate(scope, &wire, resolve).map_err(validation)?;
    let sites = ordinary_call_inventory::reopened_calls(&function.canonical_body)?;
    let admission = whole_body_boundary(&fixture, &function)?;
    let body: AstEnvelope = serde_json::from_value(function.canonical_body)?;
    let header = vir_prefix::header::project_header(&body.body).map_err(validation)?;
    if header.layout.reference != sites[2] {
        return Err(validation(
            "ordinary header layout decision uses a different selected provider",
        ));
    }
    if !matches!(
        body.body.statements.get(vir_prefix::header::FIRST_STATE),
        Some(Statement::Let {
            ty: BodyType::Array { element, length: 256 },
            initializer: Expression::ArrayLiteral { length: 256, .. },
            ..
        }) if **element == BodyType::Scalar(ScalarType::U8)
    ) {
        return Err(validation(
            "ordinary validator state boundary changed shape",
        ));
    }
    let length = llmlang_spg::canonical_ast::verification_ir::project_entry_slice_length(
        &body, signature, TARGET,
    ).map_err(validation)?;
    let extent_vc = vir_prefix::extent::generate(&header.capacity.extent, length);
    let checked_extent = vir_prefix::extent::check(&body.body, &extent_vc).map_err(validation)?;
    let record_digest = record_digest(&wire)?;
    let extent_obligation = hash(&(
        "llmlang-ordinary-validator-shared-extent-obligation/v1",
        vir_prefix::extent::RULE,
        vir_prefix::extent::PREMISE,
        OWNER,
        TARGET,
        &package.manifest.language_version,
        &package.manifest.language_component_registry_digest,
        &function.impl_hash,
        &function.body_hash,
        &function.function_signature_hash,
        &function.provided_contract_hash,
        &record_digest,
        &extent_vc,
    ))?;
    let capacity = header.capacity;
    Ok(json!({
        "status": "REQUIRES_WHOLE_BODY_VERIFICATION",
        "owner": OWNER,
        "target": { "arch": TARGET.0, "os": TARGET.1 },
        "language_version": package.manifest.language_version,
        "language_component_registry_digest": package.manifest.language_component_registry_digest,
        "signature": SIGNATURE,
        "function_signature_hash": function.function_signature_hash,
        "implementation_hash": function.impl_hash,
        "body_hash": function.body_hash,
        "provided_contract_hash": function.provided_contract_hash,
        "canonical_record_digest": record_digest,
        "call_sites": call_site_diagnostics(&sites),
        "providers": provider_diagnostics(package, &providers),
        "whole_body_boundary": admission,
        "vir_prefix": {
            "schema_version": 5,
            "status": "STRUCTURAL_PROJECTION",
            "extent": capacity.extent,
            "extent_obligation": {
                "status": "CHECKED_CONDITIONAL",
                "check_rule": vir_prefix::extent::RULE,
                "query_digest": extent_obligation,
                "claim": "value_preserving_proof_conversion",
                "premise": vir_prefix::extent::PREMISE,
                "source": "/body/statements/2/initializer",
                "canonical_obligation": extent_vc,
                "checked_interval": checked_extent,
            },
            "input": { "borrow_role": "shared", "element": "U8" },
            "length_source": llmlang_spg::canonical_ast::verification_ir::ENTRY_LENGTH_SOURCE,
            "rejection": {
                "guard": "/body/statements/1/condition",
                "branch": "/body/statements/1/then_branch/0",
                "returns": false,
            },
            "fallthrough": { "guard_result": false, "conversion": "/body/statements/2/initializer" },
            "capacity_calls": capacity.calls,
            "header": {
                "entry_guards": header.entry_guards,
                "reads": header.reads,
                "index_type": "usize",
                "element_type": "u8",
                "rejection": {
                    "fallthrough": header.header_rejection,
                    "returns": false,
                },
                "arity_binding": header.arity_binding,
                "count": header.count,
            },
            "layout": {
                "after_header_guard": header.header_rejection,
                "decision": header.layout,
            },
            "first_unprojected_statement": format!("/body/statements/{}", vir_prefix::header::FIRST_STATE),
            "residual_kind": "fixed_array_state_initialization",
        }
    }))
}

/// Probe the ordinary projection and record codec in an isolated fixture.
fn whole_body_boundary(
    fixture: &Package,
    function: &llmlang_spg::semantic_identity::SemanticFunction,
) -> Result<Value> {
    let row = function.to_row().map_err(validation)?;
    let projection = match crate::unified_source::reference_ir(fixture, &row) {
        Err(error) => {
            let source = (error.code == "ValidationFailed"
                && error.message == "the unified AST lowering does not support the slice_len node in this increment")
                .then_some(llmlang_spg::canonical_ast::verification_ir::ENTRY_LENGTH_SOURCE);
            json!({
                "status": "REFUSED",
                "code": error.code,
                "message": error.message,
                "source": source,
            })
        }
        Ok(_) => json!({"status": "PROJECTED"}),
    };
    let storage = match llmlang_spg::unified_record_proto_json(
        &fixture.manifest, "functions", &function.impl_hash, &row,
    ) {
        Err(error) => json!({"status": "REFUSED", "message": error.to_string()}),
        Ok(_) => json!({"status": "ENCODED"}),
    };
    Ok(json!({"projection": projection, "storage": storage}))
}

/// Identify the canonical named record used for the structural diagnostic.
pub(in crate::frame_validator) fn record_digest(wire: &[u8]) -> Result<String> {
    hash(&("llmlang-ordinary-validator-preflight-record/v1", wire))
}

/// Retain the order and role of each checked call occurrence.
pub(in crate::frame_validator) fn call_site_diagnostics(sites: &[DirectCall; 5]) -> [Value; 5] {
    let roles = [
        "capacity_minimum",
        "capacity_maximum",
        "layout",
        "stride",
        "read",
    ];
    std::array::from_fn(|index| {
        let call = &sites[index];
        json!({
            "role": roles[index],
            "implementation_hash": call.impl_hash,
            "required_contract_hash": call.required_contract_hash,
        })
    })
}

/// Record the independently resolved provider identities in call order.
pub(in crate::frame_validator) fn provider_diagnostics(
    package: &Package,
    providers: &[crate::obligations::ResolvedCall; 4],
) -> [Value; 4] {
    providers.each_ref().map(|provider| {
        let row = &package.tables["functions"][&provider.callee_impl_hash];
        json!({
            "implementation_hash": provider.callee_impl_hash,
            "body_hash": row["body_hash"],
            "function_signature_hash": row["function_signature_hash"],
            "provided_contract_hash": provider.required_contract_hash,
        })
    })
}

#[cfg(test)]
pub(in crate::frame_validator) fn check_controls(
    package: &Package,
    signature: &FunctionSignature,
    source: &str,
) {
    use llmlang_spg::{
        canonical_ast::{
            frame_validator::ORDINARY_BODY_HASH, ACTIVE_BOOTSTRAP_CAPACITY,
            ACTIVE_BOOTSTRAP_FRAME_LAYOUT,
        },
        semantic_identity::SemanticFunction,
    };
    let refusal = |package, owner, source, provided, target| {
        require_source_verification(owner, package, signature, source, provided, target)
            .expect_err("the ordinary validator still requires whole-body verification")
    };
    let mut candidate = package.clone();
    let error = crate::changes::put_unified_function(
        OWNER,
        &mut candidate,
        signature,
        &json!(source),
        false,
        BOOTSTRAP_LENGTH_CONTRACT,
        TARGET,
    )
    .expect_err("ordinary authoring must refuse the incomplete validator");
    assert_eq!(candidate.tables, package.tables);
    assert_eq!(error.code, "InvalidArguments");
    let diagnostic = error.verification.expect("exact typed prefix")["frame_validator"].clone();
    assert_eq!(diagnostic["status"], "REQUIRES_WHOLE_BODY_VERIFICATION");
    assert_eq!(diagnostic["body_hash"], ORDINARY_BODY_HASH);
    assert_eq!(diagnostic["vir_prefix"]["status"], "STRUCTURAL_PROJECTION");
    assert_eq!(diagnostic["vir_prefix"]["extent"]["argument"], 0);
    assert_eq!(diagnostic["vir_prefix"]["extent"]["reject_above"], i32::MAX);
    assert_eq!(
        diagnostic["vir_prefix"]["first_unprojected_statement"],
        "/body/statements/16"
    );
    let prefix = &diagnostic["vir_prefix"];
    let calls = prefix["capacity_calls"].as_array().unwrap();
    assert_eq!(calls.len(), 2);
    assert_eq!(prefix["schema_version"], 5);
    assert_eq!(prefix["extent_obligation"]["status"], "CHECKED_CONDITIONAL");
    assert_eq!(
        prefix["extent_obligation"]["checked_interval"]["minimum"],
        0
    );
    assert_eq!(
        prefix["extent_obligation"]["checked_interval"]["maximum"],
        i32::MAX
    );
    assert_eq!(
        prefix["extent_obligation"]["canonical_obligation"]["length"]["shared_argument"],
        0
    );
    assert_eq!(
        prefix["extent_obligation"]["canonical_obligation"]["fallthrough"]["guard_result"],
        false
    );
    for (index, call) in calls.iter().enumerate() {
        assert_eq!(call["statement"], 3 + index);
        assert_eq!(call["reference"]["impl_hash"], ACTIVE_BOOTSTRAP_CAPACITY);
        assert_eq!(
            call["reference"]["required_contract_hash"],
            BOOTSTRAP_LENGTH_CONTRACT
        );
        assert_eq!(call["signature"]["result"], "i32");
        assert_eq!(call["rejection"]["statement"], 5 + index);
        assert_eq!(call["rejection"]["result_binding"], call["result_binding"]);
        assert_eq!(call["rejection"]["reject_if_not_equal"], 1);
        assert_eq!(call["rejection"]["returns"], false);
        let length = &call["arguments"][1 - index];
        assert_eq!(length["kind"], "narrowed_length_i32");
        assert_eq!(length["binding"], prefix["extent"]["narrowed_binding"]);
    }
    assert_eq!(calls[0]["arguments"][0]["value"], 9);
    assert_eq!(calls[1]["arguments"][1]["value"], 1284);
    let header = &prefix["header"];
    let reads = header["reads"].as_array().unwrap();
    assert_eq!(reads.len(), 11);
    assert_eq!(header["entry_guards"].as_array().unwrap().len(), 3);
    let layout = &prefix["layout"]["decision"];
    assert_eq!(
        layout["reference"]["impl_hash"],
        ACTIVE_BOOTSTRAP_FRAME_LAYOUT
    );
    assert_eq!(
        layout["reference"]["required_contract_hash"],
        BOOTSTRAP_LENGTH_CONTRACT
    );
    assert_eq!(
        layout["signature"]["argument_roles"],
        json!(["shared", "value"])
    );
    assert_eq!(
        layout["arguments"][0]["binding"],
        prefix["extent"]["argument"]
    );
    assert_eq!(
        layout["arguments"][1]["binding"],
        header["count"]["result_binding"]
    );
    assert_eq!(layout["arguments"][1]["source"], "usize");
    assert_eq!(layout["arguments"][1]["target"], "i32");
    assert_eq!(layout["arguments"][1]["mode"], "proof");
    assert_eq!(layout["call_path"], "/body/statements/15/condition/left");
    assert_eq!(layout["rejection"]["comparison"], "not_equal");
    assert_eq!(layout["rejection"]["expected_result"], 1);
    assert_eq!(
        layout["rejection"]["on_true_return"],
        "/body/statements/15/then_branch/0"
    );
    assert_eq!(layout["rejection"]["returns"], false);
    assert_eq!(layout["rejection"]["fallthrough"]["value"], false);
    assert_eq!(prefix["residual_kind"], "fixed_array_state_initialization");
    assert_eq!(
        header["count"]["length_binding"],
        prefix["extent"]["length_binding"]
    );
    assert_eq!(header["count"]["checked_subtract"], 4);
    assert_eq!(header["count"]["checked_divide"], 5);
    assert_eq!(
        reads
            .iter()
            .map(|read| read["access"]["index"]["header"].as_u64().unwrap())
            .collect::<Vec<_>>(),
        [2, 2, 2, 2, 2, 0, 1, 2, 3, 3, 3],
    );
    assert!(reads
        .iter()
        .all(|read| read["source_binding"] == prefix["extent"]["argument"]));
    assert_eq!(reads[5]["when"].as_array().unwrap().len(), 0);
    assert_eq!(reads[9]["when"][1]["value"], true);
    assert_eq!(
        reads[10]["when"][0]["condition"],
        "/body/statements/12/condition"
    );
    assert_eq!(reads[10]["when"][0]["value"], false);
    assert_eq!(diagnostic["call_sites"].as_array().unwrap().len(), 5);
    assert_eq!(diagnostic["providers"].as_array().unwrap().len(), 4);
    assert!(package.tables["functions"]
        .get(diagnostic["implementation_hash"].as_str().unwrap())
        .is_none());

    let mut rekeyed = package.clone();
    let providers = rekeyed.tables.get_mut("functions").unwrap();
    let original = providers.remove(ACTIVE_BOOTSTRAP_CAPACITY).unwrap();
    let original = SemanticFunction::from_row(ACTIVE_BOOTSTRAP_CAPACITY, &original).unwrap();
    let mut scoped = SemanticFunction::new(
        &original.function_signature_hash,
        original.canonical_body,
        &original.provided_contract_hash,
        TARGET.0,
        TARGET.1,
    )
    .unwrap();
    scoped.named_text = original.named_text;
    providers.insert(scoped.impl_hash.clone(), scoped.to_row().unwrap());
    let rekeyed_source = source.replace(ACTIVE_BOOTSTRAP_CAPACITY, &scoped.impl_hash);
    let narrowed_scope = source.replacen(" > ", " >= ", 1);
    assert_ne!(narrowed_scope, source);
    assert_ne!(rekeyed_source, source);
    for error in [
        refusal(package, "stdlib", source, BOOTSTRAP_LENGTH_CONTRACT, TARGET),
        refusal(
            package,
            OWNER,
            source,
            BOOTSTRAP_LENGTH_CONTRACT,
            ("aarch64", "macos"),
        ),
        refusal(package, OWNER, source, &"f".repeat(64), TARGET),
        refusal(
            package,
            OWNER,
            &narrowed_scope,
            BOOTSTRAP_LENGTH_CONTRACT,
            TARGET,
        ),
        refusal(&rekeyed, OWNER, source, BOOTSTRAP_LENGTH_CONTRACT, TARGET),
        refusal(
            &rekeyed,
            OWNER,
            &rekeyed_source,
            BOOTSTRAP_LENGTH_CONTRACT,
            TARGET,
        ),
    ] {
        assert_eq!(error.message, "the frame validator requires portable scope");
        assert!(error.verification.is_none());
    }
}

/// The callers already checked the exact provider bodies and declarations.
/// Read the resolved type signature from those package rows for each use.
pub(in crate::frame_validator) fn resolve(
    package: &Package,
    providers: &[crate::obligations::ResolvedCall; 4],
    reference: &DirectCall,
) -> llmlang_spg::Result<Option<SourceCall>> {
    let Some(provider) = providers.iter().find(|provider| {
        provider.callee_impl_hash == reference.impl_hash
            && provider.required_contract_hash == reference.required_contract_hash
            && provider.binding.is_none()
    }) else {
        return Ok(None);
    };
    let invalid = |message: &str| llmlang_spg::Error::Invalid(message.into());
    let row = package.tables["functions"]
        .get(&provider.callee_impl_hash)
        .ok_or_else(|| invalid("missing resolved validator provider row"))?;
    let signature = package.function_signature(row)?;
    let read_type = |value: &serde_json::Value| {
        let spelling = value
            .as_str()
            .ok_or_else(|| invalid("missing provider type"))?;
        llmlang_spg::canonical_ast::parse_body_type_annotation(spelling)
    };
    let parameters = signature.typed["parameters"]
        .as_array()
        .ok_or_else(|| invalid("missing validator provider parameters"))?
        .iter()
        .map(|parameter| read_type(&parameter["type"]))
        .collect::<llmlang_spg::Result<Vec<_>>>()?;
    let result = read_type(&signature.typed["result"])?;
    let call_signature = match (parameters.as_slice(), &result) {
        (
            [BodyType::Scalar(ScalarType::I32), BodyType::Scalar(ScalarType::I32)],
            BodyType::Scalar(ScalarType::I32),
        ) => ScalarCallSignature {
            parameters: vec![ScalarType::I32; 2],
            result: ScalarType::I32,
        }
        .into(),
        ([BodyType::Scalar(ScalarType::I32)], BodyType::Scalar(ScalarType::I32)) => {
            ScalarCallSignature {
                parameters: vec![ScalarType::I32],
                result: ScalarType::I32,
            }
            .into()
        }
        _ => DirectCallSignature::borrowed(parameters, result)?,
    };
    Ok(Some(SourceCall {
        reference: DirectCall {
            impl_hash: provider.callee_impl_hash.clone(),
            required_contract_hash: provider.required_contract_hash.clone(),
        },
        signature: call_signature,
    }))
}
