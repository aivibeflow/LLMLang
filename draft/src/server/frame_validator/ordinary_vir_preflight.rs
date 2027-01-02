//! Replay the named validator on an isolated candidate package.

use super::ordinary_vir;
use crate::{hash, validation, Package, Result};
use llmlang_spg::{
    canonical_ast::{
        validator_calls_source::ResolvedCall as SourceCall,
        DirectCall, DirectCallSignature, ScalarBody, empty_length_contract,
    },
    named_function_text::ordinary_validator::{
        decode_candidate, encode_declared, CandidateScope, TARGET,
    },
    FunctionSignature,
};
use serde_json::{json, Value};

/// Replay the named record on the workspace's isolated package before staging it.
pub(crate) fn author(
    owner: &str,
    package: &Package,
    signature: &FunctionSignature,
    source: &str,
    provided: &str,
    target: (&str, &str),
) -> Result<Option<llmlang_spg::semantic_identity::SemanticFunction>> {
    if target != TARGET || provided != empty_length_contract() {
        return Ok(None);
    }
    let scope = CandidateScope { owner, manifest: &package.manifest, target };
    // Resolve the references actually encountered by the parser. Reopen
    // the resulting candidate against the isolated declaration table before
    // decoding the wire with only the verified selection available.
    let mut staged = package.clone();
    let signature_hash = staged.stage_function_signature(&signature.typed).map_err(validation)?;
    let declaration = llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?;
    let (function, wire) = encode_declared(scope, &signature_hash, &declaration, source, |site| {
        resolve_site(package, site)
    }).map_err(validation)?;
    let row = function.to_row().map_err(validation)?;
    let selected = ordinary_vir::reopen(&staged, &row)?;
    let reopened = decode_candidate(scope, &wire, |site| {
        resolve(package, &selected.providers, site)
    }).map_err(validation)?;
    if row != reopened.to_row().map_err(validation)? {
        return Err(validation("ordinary validator changed during named-record replay"));
    }
    Ok(Some(reopened))
}

/// Identify the canonical named record used for the structural diagnostic.
pub(in crate::frame_validator) fn record_digest(wire: &[u8]) -> Result<String> {
    hash(&("llmlang-ordinary-validator-preflight-record/v1", wire))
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

/// The callers already checked the exact provider bodies and declarations.
/// Read the resolved type signature from those package rows for each use.
pub(in crate::frame_validator) fn resolve(
    package: &Package,
    providers: &[crate::obligations::ResolvedCall; 4],
    reference: &DirectCall,
) -> llmlang_spg::Result<Option<SourceCall>> {
    if !providers.iter().any(|provider| {
        provider.callee_impl_hash == reference.impl_hash
            && provider.required_contract_hash == reference.required_contract_hash
            && provider.binding.is_none()
    }) {
        return Ok(None);
    }
    resolve_site(package, reference)
}

/// Read a local declaration without granting the call. The complete body
/// must pass provider, target, contract and ordered occurrence checks.
fn resolve_site(
    package: &Package,
    reference: &DirectCall,
) -> llmlang_spg::Result<Option<SourceCall>> {
    let invalid = |message: &str| llmlang_spg::Error::Invalid(message.into());
    let row = package.tables["functions"]
        .get(&reference.impl_hash)
        .ok_or_else(|| invalid("missing resolved validator provider row"))?;
    if row["provided_contract_hash"] != reference.required_contract_hash {
        return Err(invalid("validator call requires a different contract"));
    }
    let signature = package.function_signature(row)?;
    let body: llmlang_spg::canonical_ast::AstEnvelope =
        serde_json::from_value(row["canonical_body"].clone())?;
    body.validate()?;
    let call_signature = checked_signature(&signature, &body.body)?;
    Ok(Some(SourceCall {
        reference: reference.clone(),
        signature: call_signature,
    }))
}

/// Check the resolved declaration against the provider's actual operand and
/// result types before projecting call roles. Generic instantiation is separate.
pub(super) fn checked_signature(
    signature: &FunctionSignature,
    body: &ScalarBody,
) -> llmlang_spg::Result<DirectCallSignature> {
    let invalid = |message: &str| llmlang_spg::Error::Invalid(message.into());
    if signature.typed.get("type_parameters").is_some() {
        return Err(invalid("validator providers require concrete declarations"));
    }
    let read_type = |value: &serde_json::Value| {
        let spelling = value
            .as_str()
            .ok_or_else(|| invalid("missing provider type"))?;
        llmlang_spg::canonical_ast::parse_unified_body_type_annotation_in(spelling, &[])
    };
    let parameters = signature.typed["parameters"]
        .as_array()
        .ok_or_else(|| invalid("missing validator provider parameters"))?
        .iter()
        .map(|parameter| read_type(&parameter["type"]))
        .collect::<llmlang_spg::Result<Vec<_>>>()?;
    let result = read_type(&signature.typed["result"])?;
    if parameters != body.parameters || result != body.result {
        return Err(invalid("validator provider declaration differs from its body"));
    }
    DirectCallSignature::ordinary(parameters, result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use llmlang_spg::canonical_ast::{
        BodyType, ScalarCallSignature, ScalarCallableForm, ScalarCallableKind, ScalarType,
    };

    #[test]
    fn validator_replays_declared_names_but_binds_the_new_signature() {
        use llmlang_spg::canonical_ast::frame_validator::ordinary_frame_body_hash;
        let mut package = llmlang_spg::load(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/bootstrap_rust_compiller"),
            crate::VERSIONS, Default::default(),
        ).unwrap();
        let prior = package.tables["functions"].values().find(|row|
            row["body_hash"] == ordinary_frame_body_hash() && row["arch"] == TARGET.0 && row["os"] == TARGET.1
        ).unwrap().clone();
        let source = prior["named_text"]["text"].as_str().unwrap();
        let declaration = llmlang_spg::parse_function_signature(
            &package.manifest, "(packet_bytes: ByteSlice, argument_count: U8) -> Bool",
        ).unwrap();
        assert!(author("packet", &package, &declaration, source, empty_length_contract(), TARGET).is_err());
        let renamed = source.replace("input", "packet_bytes").replace("callee_arity", "argument_count");
        let id = crate::changes::put_unified_function(
            "packet", &mut package, &declaration, &json!(renamed), None, empty_length_contract(), TARGET,
        ).unwrap();
        let row = &package.tables["functions"][&id];
        assert_eq!(row["canonical_body"], prior["canonical_body"]);
        assert_ne!(row["function_signature_hash"], prior["function_signature_hash"]);
        assert_ne!(row["impl_hash"], prior["impl_hash"]);
        let original = ordinary_vir::check(&package, &prior).unwrap();
        let fresh = ordinary_vir::check(&package, row).unwrap();
        assert_ne!(original.rust_digest, fresh.rust_digest);
        assert_ne!(original.canonical_record_digest, fresh.canonical_record_digest);
        let mut stale = row.clone();
        stale["function_signature_hash"] = prior["function_signature_hash"].clone();
        assert!(ordinary_vir::reopen(&package, &stale).is_err());
        let changed = renamed.replacen("2_147_483_647", "2_147_483_646", 1);
        assert_ne!(changed, renamed);
        assert!(author("packet", &package, &declaration, &changed, empty_length_contract(), TARGET).is_err());
    }

    #[test]
    fn provider_projection_uses_all_declared_types_and_preserves_roles() {
        use ScalarType::{I16, U64, U8, Usize};
        let mut declaration = FunctionSignature { typed: json!({
            "parameters": [{"name":"width","type":"USize"}, {"name":"tag","type":"U8"},
                           {"name":"delta","type":"I16"}], "result":"U64"
        }) };
        let mut body = ScalarBody {
            callable_form: ScalarCallableForm::Ordinary,
            callable_kind: ScalarCallableKind::Synchronous,
            parameters: vec![Usize, U8, I16].into_iter().map(BodyType::Scalar).collect(),
            result: BodyType::Scalar(U64),
            statements: vec![],
        };
        assert_eq!(checked_signature(&declaration, &body).unwrap(), ScalarCallSignature {
            parameters: vec![Usize, U8, I16], result: U64,
        }.into());
        body.parameters.swap(0, 1);
        assert!(checked_signature(&declaration, &body).is_err());
        declaration.typed["parameters"] = json!([{"name":"view","type":"ByteSlice"}]);
        body.parameters = vec![llmlang_spg::canonical_ast::parse_body_type_annotation("ByteSlice").unwrap()];
        assert!(checked_signature(&declaration, &body).is_err());
        declaration.typed["result"] = json!("U8");
        assert!(checked_signature(&declaration, &body).is_err());
        body.result = BodyType::Scalar(U8);
        assert!(matches!(checked_signature(&declaration, &body).unwrap(),
            DirectCallSignature::Borrowed { argument_roles, .. }
                if argument_roles == [llmlang_spg::canonical_ast::ArgumentRole::Shared]));
    }
}
