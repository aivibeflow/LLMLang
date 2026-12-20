//! Prospective Linux read_exact staging plan. The active SPG does not consume it.

use super::{
    named_replay::CheckedNamed, native_comparison::CheckedNative, return_layout, PREFIX,
    READ_INTERFACE, READ_SIGNATURE,
};
use crate::{
    changes, hash,
    linear_certificate::{implies, Inequality},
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

/// Check the inclusive pointer-width bounds, positive update and false-guard completion.
fn geometry() -> Result<Value> {
    let max = i128::from(u64::MAX);
    let term = |coefficients, upper| Inequality {
        coefficients,
        upper,
    };
    // L = input slice length; p = current cursor; c = successful byte count.
    let length = [term([-1, 0, 0], 0), term([1, 0, 0], max)];
    let entry = [length[0], term([0, 1, 0], 0), term([0, -1, 0], 0)];
    let open = [
        length[1],
        term([0, -1, 0], 0),  // p >= 0
        term([-1, 1, 0], -1), // p < L
    ];
    let mut advance = open.to_vec();
    advance.extend([
        term([0, 0, -1], -1), // c > 0
        term([-1, 1, 1], 0),  // c <= L - p
    ]);
    let exit = [term([-1, 1, 0], 0), term([1, -1, 0], 0)];
    let goals = [
        (
            "initialize_cursor_within_length",
            entry.as_slice(),
            &[0, 1][..],
            term([-1, 1, 0], 0),
        ),
        (
            "initialize_cursor_nonnegative",
            &entry,
            &[2],
            term([0, -1, 0], 0),
        ),
        (
            "call_start_fits_usize",
            &open,
            &[0, 2],
            term([0, 1, 0], max - 1),
        ),
        ("call_extent_nonempty", &open, &[2], term([-1, 1, 0], -1)),
        (
            "call_extent_fits_usize",
            &open,
            &[0, 1],
            term([1, -1, 0], max),
        ),
        (
            "positive_step_strictly_advances",
            &advance,
            &[3],
            term([0, 0, -1], -1),
        ),
        (
            "new_cursor_nonnegative",
            &advance,
            &[1, 3],
            term([0, -1, -1], 0),
        ),
        (
            "new_cursor_within_length",
            &advance,
            &[4],
            term([-1, 1, 1], 0),
        ),
        (
            "new_cursor_fits_u64",
            &advance,
            &[0, 4],
            term([0, 1, 1], max),
        ),
        (
            "false_guard_has_no_remaining_bytes",
            &exit,
            &[1],
            term([1, -1, 0], 0),
        ),
        (
            "false_guard_has_no_overshoot",
            &exit,
            &[0],
            term([-1, 1, 0], 0),
        ),
    ];
    let mut checked = Vec::new();
    for (name, premises, steps, conclusion) in goals {
        if !implies(premises, steps, conclusion) {
            return Err(validation(format!("read_exact could not prove {name}")));
        }
        checked.push(json!({
            "name":name, "premises":premises, "steps":steps, "conclusion":conclusion,
        }));
    }
    // These are distinct rejected goals under the real premises.
    assert!(!implies(&open, &[2], term([-1, 1, 0], -2)));
    assert!(!implies(&advance, &[0, 4], term([0, 1, 1], max - 1)));
    assert!(!implies(&advance, &[4], term([-1, 1, 1], -1)));
    Ok(json!({"variables":["length","cursor","count"], "obligations":checked}))
}

/// Bind the loan arithmetic to the exact typed call and its closed return paths.
fn checked_loan(body: &Value, reader: &DirectCall) -> Result<Value> {
    let wire = &body["body"];
    if wire["reader"] != json!({"kind":"direct_call","reference":reader})
        || wire["initial_transferred"] != json!({"type":"u64","value":0})
        || wire["length"] != json!({"intrinsic":"slice::len","parameter":1,"type":"u64"})
        || wire["guard"] != "transferred_lt_length"
        || wire["operands"]
            != json!([
                {"exclusive_file_parameter":0},
                {"exclusive_suffix_parameter":1,"start":"transferred","index_type":"usize"},
            ])
        || wire["branches"]
            != json!([
                {"bytes":"advance_by_count"},
                {"eof_or_empty_request":{"cause":"UnexpectedEof","transferred":"preserve"}},
                {"interrupted":"retry_without_advance"},
                {"other_error":{"cause":"propagate","transferred":"preserve"}},
            ])
        || wire["normal_completion"] != "ok_unit"
    {
        return Err(validation(
            "read_exact loan checker requires the exact guard, operands and branches",
        ));
    }
    Ok(json!({
        "source_site":"/body/reader",
        "scope":"valid_typed_inputs_and_returning_selected_reader",
        "raw_loan_requirement":"writable_requested_range",
        "scalar_model":"the reader returns typed outcomes without altering caller scalar state",
        "machine_widths":{"u64":64,"usize":64},
        "loans":[{"parameter":0,"mode":"exclusive","duration":"selected_call"},
                 {"parameter":1,"mode":"exclusive","range":"[cursor,length)","duration":"selected_call"}],
        "loan_result":"nominal_values_contain_no_borrow",
        "guard_false":"complete_without_new_loan",
        "interrupt":"end_call_loan_then_retry_at_same_cursor",
        "typed_error":"end_call_loan_then_return",
        "arithmetic":geometry()?,
        "errno_contents":"unproved",
        "raw_all_return_footprint":"unproved",
    }))
}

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
