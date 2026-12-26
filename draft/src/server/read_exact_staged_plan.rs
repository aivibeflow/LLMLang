//! Prospective Linux read_exact staging plan. The active SPG does not consume it.

use super::{
    named_replay::CheckedNamed, native_comparison::CheckedNative, return_layout, PREFIX,
    READ_INTERFACE, READ_SIGNATURE,
};
use crate::{
    changes, hash,
    memory_read::file_progress::{checked_loan, geometry},
    native,
    obligations::ResolvedCall,
    read_prefix, validation, Program, Result, Server,
};
use llmlang_spg::{
    canonical_ast::DirectCall, named_function_text::NamedFunctionText,
    semantic_identity::SemanticFunction,
};
use serde_json::{json, Value};

const DOMAIN: &str = "llmlang-read-exact-staged-plan/v1";
const PLAIN: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";

struct BoundInputs<'a> {
    named: &'a Value,
    source_query: &'a str,
    layout: &'a Value,
    native: &'a CheckedNative,
}

/// Replay a candidate receipt against independently recomputed exact inputs.
fn check_receipt(expected: &Value, candidate: &Value) -> Result<()> {
    if expected != candidate {
        return Err(validation(
            "read_exact staged receipt differs from exact recomputed evidence",
        ));
    }
    Ok(())
}

/// Derive a candidate local edge and inspect it with the same cold policy as ordinary transfers.
pub(super) fn check(
    server: &Server,
    owner: &Program,
    reader: &DirectCall,
    named: &CheckedNamed,
    source_query: &str,
    layout: &Value,
    native: &CheckedNative,
) -> Result<Value> {
    let named = named.evidence();
    let inputs = BoundInputs {
        named,
        source_query,
        layout,
        native,
    };
    let receipt = derive(server, owner, reader, &inputs)?;
    let persisted: Value = serde_json::from_slice(&serde_json::to_vec(&receipt)?)?;
    let expected = derive(server, owner, reader, &inputs)?;
    check_receipt(&expected, &persisted)?;
    let native_evidence = native.evidence();
    let body = &named["typed_candidate"];
    let mut wrong = body.clone();
    wrong["body"]["operands"][1]["start"] = json!("zero");
    assert!(checked_loan(&wrong, reader).is_err());
    wrong = body.clone();
    wrong["body"]["guard"] = json!("transferred_le_length");
    assert!(checked_loan(&wrong, reader).is_err());
    wrong = body.clone();
    wrong["body"]["branches"][2]["interrupted"] = json!("retry_after_advance");
    assert!(checked_loan(&wrong, reader).is_err());

    let mut stale_layout = layout.clone();
    stale_layout["query_hash"] = json!(&native_evidence["query_hash"]);
    assert!(derive(
        server,
        owner,
        reader,
        &BoundInputs {
            layout: &stale_layout,
            ..inputs
        }
    )
    .is_err());
    for (key, value) in [
        (
            "local_edge",
            json!({"callee_impl_hash":"0".repeat(64),"required_contract_hash":PREFIX}),
        ),
        ("errno_contents", json!("preserved")),
        ("ordinary_native_correspondence", json!("verified")),
    ] {
        let mut forged = receipt.clone();
        forged
            .as_object_mut()
            .expect("candidate staging plan")
            .remove("query_hash");
        forged[key] = value;
        forged["query_hash"] = json!(hash(&(DOMAIN, &forged))?);
        assert!(check_receipt(&expected, &forged).is_err());
    }
    Ok(receipt)
}

/// Recover the staged proof from exact declarations and independently replayed providers.
fn derive(
    server: &Server,
    owner: &Program,
    reader: &DirectCall,
    inputs: &BoundInputs<'_>,
) -> Result<Value> {
    let fail = || {
        validation("read_exact staged plan lost its exact source, layout, call or native evidence")
    };
    let (transfer, row) = super::selected_reader(owner, reader)?;
    let selected = read_prefix::replay_staged(server, owner, &reader.impl_hash, row)?;
    let domain = super::selected_domain(&selected.evidence, selected.result_domain)?;
    let authored = super::checked_authored_source(owner)?;
    let mut package = owner.package();
    if !owner.unified
        || owner.name != "stdlib"
        || !native::slice_len_is_intrinsic(
            &owner.manifest.language_version,
            &Server::native_catalog(owner)?,
        )
    {
        return Err(fail());
    }
    changes::check_exact_function_contract(&package, PLAIN)?;
    if package.tables["contract_rules"]
        .values()
        .any(|rule| rule["contract_hash"] == PLAIN)
    {
        return Err(fail());
    }
    let named: NamedFunctionText = serde_json::from_value(inputs.named["named"].clone())?;
    let body = named
        .replay_file_read_exact_candidate(&owner.manifest, &authored.signature, reader, &transfer)
        .map_err(validation)?;
    let expected = NamedFunctionText::project_file_read_exact_candidate(
        &owner.manifest,
        &authored.text,
        &authored.signature,
        reader.clone(),
    )
    .map_err(validation)?;
    let (wrapper_obligation, wrapper_row) =
        selected.obligation(&package, &reader.impl_hash, PREFIX)?;
    let signature = package
        .stage_function_signature(&authored.signature.typed)
        .map_err(validation)?;
    let layout = return_layout::check(&package, &authored.signature.typed, row)?;
    let rust = inputs.native.evidence();
    if named != expected
        || inputs.named["typed_candidate"] != body
        || inputs.named["version"] != 1
        || inputs.named["status"] != "CHECKED_NAMED_COMPARISON"
        || inputs.named["owner"] != owner.publication_inputs()?
        || inputs.named["target"] != json!(native::LINUX_X86_64)
        || inputs.named["candidate_signature_hash"] != signature
        || inputs.named["source_query_hash"] != inputs.source_query
        || inputs.named["layout_query_hash"] != layout["query_hash"]
        || layout != *inputs.layout
        || inputs.named["reader"]
            != json!({"local_call":reader, "public_interface":READ_INTERFACE,
            "signature_hash":READ_SIGNATURE, "stored_wrapper_obligation":wrapper_obligation,
            "conditional_query_hash":selected.evidence["query_hash"]})
        || inputs.named["errno_frame"] != "unproved"
        || inputs.named["termination"] != "unproved"
        || inputs.named["production_spg_admission"] != "pending"
        || package.tables["verification_obligations"].get(&wrapper_obligation) != Some(&wrapper_row)
        || rust["source_query"] != inputs.source_query
        || rust["selected_reader_query"] != selected.evidence["query_hash"]
        || rust["selected_reader_native_query"] != selected.native["query_hash"]
        || rust["selected_reader_call"] != serde_json::to_value(&selected.call)?
        || rust["selected_primitive_call"] != serde_json::to_value(&selected.primitive)?
        || rust["target"] != json!(native::LINUX_X86_64)
        || rust["errno_frame"] != "unproved"
        || rust["termination"] != "unproved"
    {
        return Err(fail());
    }
    if SemanticFunction::new(&signature, body.clone(), PLAIN, "x86_64", "linux").is_ok() {
        return Err(validation(
            "candidate staging unexpectedly admitted an ordinary read_exact function",
        ));
    }
    let local_edge = ResolvedCall {
        callee_impl_hash: reader.impl_hash.clone(),
        required_contract_hash: reader.required_contract_hash.clone(),
        binding: None,
    };
    let mut plan = json!({
        "version":1, "status":"CHECKED_CONDITIONAL_STAGED_CANDIDATE",
        "target":native::LINUX_X86_64, "owner":"stdlib", "candidate_prototype":signature,
        "provided_contract":PLAIN, "public_contract":PLAIN,
        "public_refinement":"identical_contract_requires_active_provided_proof",
        "named_query_hash":inputs.named["query_hash"],
        "source_query_hash":inputs.source_query,
        "layout_query_hash":layout["query_hash"],
        "local_edge":local_edge, "reader_wrapper_obligation":wrapper_obligation,
        "reader_source_query_hash":selected.evidence["query_hash"],
        "reader_native_query_hash":selected.native["query_hash"],
        "syscall_edge":selected.call, "primitive_edge":selected.primitive, "result_domain":domain,
        "exclusive_loan":checked_loan(&body, reader)?,
        "private_assembled_query_hash":rust["query_hash"],
        "ordinary_native_correspondence":"required",
        "ordinary_cold_import":"required",
        "production_spg_admission":"pending",
        "errno_contents":"unproved",
        "termination":"unproved",
    });
    plan["query_hash"] = json!(hash(&(DOMAIN, &plan))?);
    Ok(plan)
}

#[test]
fn symbolic_read_exact_geometry_has_all_entry_and_return_goals() -> Result<()> {
    let query = geometry()?;
    assert_eq!(
        query["obligations"]
            .as_array()
            .expect("checked goals")
            .len(),
        11
    );
    // Independent wider-integer endpoints include the exact-width addition boundary.
    for (length, cursor, count) in [
        (1_u64, 0_u64, 1_u64),
        (u64::MAX, u64::MAX - 1, 1),
        (u64::MAX, u64::MAX - 0x7fff_f000, 0x7fff_f000),
        (u64::MAX, 0, 0x7fff_f000),
    ] {
        assert!(cursor < length && count > 0 && count <= length - cursor);
        assert!(u128::from(cursor) + u128::from(count) <= u128::from(length));
    }
    Ok(())
}
