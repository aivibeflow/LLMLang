//! Derive and replay the canonical named File.seek row and its exact caller edge.

use super::{
    derive, file_seek_active, pin, validation, NativeFileSeek, Program, Result, SemanticFunction,
    Server, Value,
};
use llmlang_spg::named_function_text::NamedFunctionText;

/// Derive the native inputs before the caller obligation is generated.
pub(super) fn derive_row(
    server: &Server,
    owner: &Program,
    implementation: &str,
    row: &Value,
) -> Result<NativeFileSeek> {
    let mut package = owner.package();
    if !package.is_unified_profile() || package.tables["functions"].get(implementation) != Some(row)
    {
        return Err(validation("missing exact staged File seek function row"));
    }
    let candidate = SemanticFunction::from_row(implementation, row).map_err(validation)?;
    let operation =
        file_seek_active::FileSeek::from_body(&candidate.canonical_body).map_err(validation)?;
    let signature = package.function_signature(row).map_err(validation)?;
    let signature_hash = package
        .stage_function_signature(&signature.typed)
        .map_err(validation)?;
    if signature_hash != candidate.function_signature_hash {
        return Err(validation("staged File seek signature is not canonical"));
    }
    let named = candidate
        .named_text
        .as_ref()
        .ok_or_else(|| validation("staged File seek requires retained named text"))?;
    let (canonical_text, canonical_body) =
        NamedFunctionText::from_file_seek(&named.text, &signature, operation.lseek)
            .map_err(validation)?;
    let mut expected = SemanticFunction::new(
        &signature_hash,
        canonical_body,
        &candidate.provided_contract_hash,
        &candidate.arch,
        &candidate.os,
    )
    .map_err(validation)?;
    expected.named_text = Some(canonical_text);
    if expected.to_row().map_err(validation)? != *row {
        return Err(validation("staged File seek function row is not canonical"));
    }

    derive(server, owner, &expected, &signature, &named.text)
}

/// Re-derive the caller and verify its exact keyed obligation in the same graph.
pub(super) fn replay_staged(
    server: &Server,
    owner: &Program,
    implementation: &str,
    row: &Value,
) -> Result<NativeFileSeek> {
    let plan = derive_row(server, owner, implementation, row)?;
    let obligation = &plan.evidence["candidate_call_compatibility"];
    let key = pin(&obligation["obligation_hash"])?;
    let obligations = &owner.tables["verification_obligations"];
    let mut caller_rows = obligations
        .iter()
        .filter(|(_, entry)| {
            entry["kind"] == "call_compatibility" && entry["caller_impl_hash"] == implementation
        })
        .map(|(stored_key, entry)| (stored_key.as_str(), entry));
    if caller_rows.next() != Some((key, obligation)) || caller_rows.next().is_some() {
        return Err(validation(
            "staged File seek differs from its exact keyed caller obligation",
        ));
    }
    Ok(plan)
}

#[cfg(test)]
use super::FunctionSignature;

/// Exercise the replay with a temporary graph snapshot and no public binding.
#[cfg(test)]
pub(super) fn check_fixture(
    server: &Server,
    owner: &Program,
    candidate: &SemanticFunction,
    signature: &FunctionSignature,
    source: &str,
) -> Result<()> {
    use serde_json::json;

    let operation =
        file_seek_active::FileSeek::from_body(&candidate.canonical_body).map_err(validation)?;
    let (named, body) = NamedFunctionText::from_file_seek(source, signature, operation.lseek)
        .map_err(validation)?;
    assert_eq!(body, candidate.canonical_body);

    let mut candidate = candidate.clone();
    candidate.named_text = Some(named);
    let row = candidate.to_row().map_err(validation)?;
    let key = &candidate.impl_hash;
    let mut package = owner.package();
    assert_eq!(
        package
            .stage_function_signature(&signature.typed)
            .map_err(validation)?,
        candidate.function_signature_hash
    );
    llmlang_spg::unified_record_proto_json(&owner.manifest, "functions", key, &row)
        .map_err(validation)?;

    let mut scratch = owner.clone();
    scratch.tables = package.tables;
    let plan = derive(server, owner, &candidate, signature, source)?;
    let obligation = plan.evidence["candidate_call_compatibility"].clone();
    let obligation_key = pin(&obligation["obligation_hash"])?;
    scratch
        .tables
        .get_mut("functions")
        .expect("fixture function table")
        .insert(key.clone(), row.clone());
    scratch
        .tables
        .get_mut("verification_obligations")
        .expect("fixture obligation table")
        .insert(obligation_key.into(), obligation.clone());

    // Exercise the same representation from a serialized graph snapshot.
    let scratch: Program = serde_json::from_slice(&serde_json::to_vec(&scratch)?)?;
    let replayed = replay_staged(server, &scratch, key, &row)?;
    assert_eq!(replayed.call, plan.call);
    assert_eq!(replayed.primitive, plan.primitive);
    assert_eq!(replayed.cleanup, plan.cleanup);
    assert_eq!(replayed.layout.layout_hash(), plan.layout.layout_hash());
    assert_eq!(
        replayed.evidence["candidate_call_compatibility"],
        obligation
    );

    let mut different = row.clone();
    different["canonical_body"]["body"]["otherwise"] = json!("Interrupted");
    assert!(replay_staged(server, &scratch, key, &different).is_err());

    let mut missing_signature = scratch.clone();
    missing_signature
        .tables
        .get_mut("function_signatures")
        .expect("fixture signature table")
        .remove(&candidate.function_signature_hash);
    assert!(replay_staged(server, &missing_signature, key, &row).is_err());

    for named_text in [
        Value::Null,
        {
            let mut text = row["named_text"].clone();
            text["text"] = json!("{ return Ok(0u64); }");
            text
        },
        {
            let mut text = row["named_text"].clone();
            text["package_references"] = json!([]);
            text
        },
    ] {
        let mut changed = scratch.clone();
        let mut wrong_row = row.clone();
        if named_text.is_null() {
            wrong_row
                .as_object_mut()
                .expect("fixture row")
                .remove("named_text");
        } else {
            wrong_row["named_text"] = named_text;
        }
        changed
            .tables
            .get_mut("functions")
            .expect("fixture function table")
            .insert(key.clone(), wrong_row.clone());
        assert!(replay_staged(server, &changed, key, &wrong_row).is_err());
    }

    for replacement in [
        None,
        Some(("01".repeat(32), obligation.clone())),
        Some((obligation_key.to_owned(), {
            let mut stale = obligation.clone();
            stale["verification_context_hash"] = json!("02".repeat(32));
            stale
        })),
    ] {
        let mut changed = scratch.clone();
        let rows = changed
            .tables
            .get_mut("verification_obligations")
            .expect("fixture obligation table");
        rows.remove(obligation_key);
        if let Some((other_key, other_row)) = replacement {
            rows.insert(other_key, other_row);
        }
        let error = replay_staged(server, &changed, key, &row)
            .err()
            .expect("refuse missing, rekeyed or stale caller obligation");
        assert!(error.to_string().contains("exact keyed caller obligation"));
    }

    let mut duplicate = scratch.clone();
    duplicate
        .tables
        .get_mut("verification_obligations")
        .expect("fixture obligation table")
        .insert("03".repeat(32), obligation);
    assert!(replay_staged(server, &duplicate, key, &row).is_err());
    Ok(())
}
