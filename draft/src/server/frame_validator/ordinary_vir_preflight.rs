//! Report the exact ordinary validator's typed length prefix on an authoring refusal.

use super::{require_whole_body_verification, resolve_providers};
use crate::{hash, invalid, validation, Package, Result};
use llmlang_spg::{
    canonical_ast::{
        frame_validator::{vir_prefix, SIGNATURE},
        validator_calls_source::ResolvedCall as SourceCall,
        AstEnvelope, BodyType, DirectCall, DirectCallSignature, ScalarCallSignature, ScalarType,
        ACTIVE_BOOTSTRAP_CAPACITY, ACTIVE_BOOTSTRAP_FRAME_LAYOUT, ACTIVE_BOOTSTRAP_SIGNED_READ,
        ACTIVE_BOOTSTRAP_STRIDE, BOOTSTRAP_LENGTH_CONTRACT,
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
    let sites = [
        ACTIVE_BOOTSTRAP_CAPACITY,
        ACTIVE_BOOTSTRAP_CAPACITY,
        ACTIVE_BOOTSTRAP_FRAME_LAYOUT,
        ACTIVE_BOOTSTRAP_STRIDE,
        ACTIVE_BOOTSTRAP_SIGNED_READ,
    ]
    .map(|implementation| DirectCall {
        impl_hash: implementation.into(),
        required_contract_hash: BOOTSTRAP_LENGTH_CONTRACT.into(),
    });
    let providers = resolve_providers(package, BOOTSTRAP_LENGTH_CONTRACT, &sites)?;
    let resolve = |reference: &_| resolve(package, &providers, reference);
    let signature_hash = package
        .clone()
        .stage_function_signature(&signature.typed)
        .map_err(validation)?;
    let (_, wire) =
        encode_candidate(scope, &signature_hash, source, resolve).map_err(validation)?;
    // The independent reader checks the whole normalized body identity and
    // matches every call against the resolved declarations and exact pins.
    let function = decode_candidate(scope, &wire, resolve).map_err(validation)?;
    let body: AstEnvelope = serde_json::from_value(function.canonical_body)?;
    let extent = vir_prefix::project(&body.body).map_err(validation)?;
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
        "canonical_record_digest": record_digest(&wire)?,
        "call_sites": call_site_diagnostics(&sites),
        "providers": provider_diagnostics(package, &providers),
        "vir_prefix": {
            "schema_version": 1,
            "status": "STRUCTURAL_PROJECTION",
            "extent": extent,
            "input": { "borrow_role": "shared", "element": "U8" },
            "length_source": "/body/statements/0/initializer",
            "rejection": {
                "guard": "/body/statements/1/condition",
                "branch": "/body/statements/1/then_branch/0",
                "returns": false,
            },
            "fallthrough": { "guard_result": false, "conversion": "/body/statements/2/initializer" },
            "first_unprojected_statement": "/body/statements/3",
        }
    }))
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
        canonical_ast::frame_validator::ORDINARY_BODY_HASH, semantic_identity::SemanticFunction,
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
        "/body/statements/3"
    );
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
