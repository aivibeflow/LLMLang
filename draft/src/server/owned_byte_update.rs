//! Move an owned ByteVec to a mutable local, lend its initialized extent
//! to one synchronous local append, then consume that same owner on return.
use super::{
    byte_update, changes, native, obligations::ResolvedCall, unified_source, validation, Package,
    Result,
};
use llmlang_spg::{
    canonical_ast::ScalarBody, named_function_text::owned_update_reference,
    semantic_identity::SemanticFunction,
};
use serde_json::{json, Value};

const KIND: &str = "owned_byte_update";

pub(super) fn covers(signature: &Value) -> bool {
    signature["result"] == "ByteVec"
        && signature["parameters"].as_array().is_some_and(|args| {
            matches!(args.as_slice(), [owner, index, byte] if owner["type"] == "ByteVec"
            && index["type"] == "USize" && byte["type"] == "U8")
        })
}

pub(super) fn resolve(
    package: &Package,
    contract: &str,
    body: &ScalarBody,
) -> Result<ResolvedCall> {
    let reference = owned_update_reference(body).ok_or_else(|| {
        validation("expected one move, complete mutable loan and consuming return")
    })?;
    changes::check_exact_function_contract(package, contract)?;
    if contract
        != changes::contract_identity(
            &package.manifest,
            "function",
            &Value::Null,
            std::iter::empty(),
        )?
    {
        return Err(validation(
            "owned byte update requires the exact empty caller contract",
        ));
    }
    let row = package.tables["functions"]
        .get(&reference.impl_hash)
        .ok_or_else(|| validation("missing local byte writer"))?;
    let writer = SemanticFunction::from_row(&reference.impl_hash, row).map_err(validation)?;
    let declaration = package.function_signature(row).map_err(validation)?;
    native::check_direct_target(row)?;
    if writer.named_text.is_none()
        || writer.provided_contract_hash != reference.required_contract_hash
        || declaration.callable_kind() != llmlang_spg::CallableKind::Synchronous
        || declaration.typed.get("safety").is_some()
        || declaration.typed.get("type_parameters").is_some()
        || !byte_update::covers(&declaration.typed)
    {
        return Err(validation(
            "expected a named local exclusive byte writer with the exact required contract",
        ));
    }
    // Both possible writers take only the slice and two values. Neither
    // can change the descriptor, retain storage or escape a reference.
    byte_update::check_row(package, row, &declaration.typed)?;
    Ok(ResolvedCall {
        callee_impl_hash: reference.impl_hash.clone(),
        required_contract_hash: reference.required_contract_hash.clone(),
        binding: None,
    })
}

pub(super) fn checked_row(package: &Package, row: &Value) -> Result<Option<ResolvedCall>> {
    if !unified_source::is_unified_row(package, row)
        || row["canonical_body"]["body"]["parameters"][0] != "Vector<U8>"
        || row["canonical_body"]["body"]["result"] != "Vector<U8>"
    {
        return Ok(None);
    }
    let signature = package.function_signature(row).map_err(validation)?;
    if !covers(&signature.typed) {
        return Ok(None);
    }
    native::check_direct_target(row)?;
    let pin = row["impl_hash"]
        .as_str()
        .ok_or_else(|| validation("missing owner identity"))?;
    let caller = SemanticFunction::from_row(pin, row).map_err(validation)?;
    let text = caller
        .named_text
        .ok_or_else(|| validation("missing owned update text"))?;
    let body = text.owned_update(&signature).map_err(validation)?;
    if unified_source::decode_row(package, row)?.body != body {
        return Err(validation("owned update differs from its named projection"));
    }
    resolve(package, &caller.provided_contract_hash, &body).map(Some)
}

pub(super) fn lower(signature: &Value, call: &ResolvedCall) -> Result<syn::Block> {
    let param = |i: usize| -> Result<syn::Ident> {
        syn::parse_str(
            signature["parameters"][i]["name"]
                .as_str()
                .ok_or_else(|| validation("missing owner parameter"))?,
        )
        .map_err(validation)
    };
    let (owner, index, byte) = (param(0)?, param(1)?, param(2)?);
    let writer = native::source_symbol(&call.callee_impl_hash);
    // No allocation or clone. On propagated error Rust drops the sole
    // live local. On success it moves into the result after the loan ends.
    Ok(syn::parse_quote!({
        let (mut __owner, __at, __byte) = (#owner, #index, #byte);
        let __written = #writer(&mut __owner[..], __at, __byte)?;
        Ok(__owner)
    }))
}

// The typed ownership check fixes the descriptor and the unique owner.
// Model the writer's post-state on its actual view, then compare against
// the required update on the original initialized extent, including the
// zero-length case and any spare capacity.
fn conditions() -> &'static str {
    r#"(declare-const len Int)
       (declare-const capacity Int)
       (declare-const cursor Int)
       (declare-const byte Int)
       (declare-const storage (Array Int Int))
       (declare-const after (Array Int Int))
       (declare-const probe Int)
       (assert (and (<= 0 len capacity 18446744073709551615)
                    (<= 0 cursor 18446744073709551615) (<= 0 byte 255)))
       (define-fun extent () Int len)
       (define-fun inside () Bool (< cursor extent))
       (assert (= after (ite inside (store storage cursor byte) storage)))
       (assert (not (and (= extent len)
            (=> inside (and (< cursor len) (< cursor capacity)))
            (= (select after probe)
               (ite (and (= probe cursor) (< cursor len)) byte (select storage probe))))))"#
}

fn provider(package: &Package, call: &ResolvedCall) -> Result<Value> {
    let rule = package.tables["contract_rules"]
        .values()
        .find(|rule| rule["contract_hash"] == call.required_contract_hash)
        .ok_or_else(|| validation("missing exclusive update rule"))?;
    Ok(
        json!({"implementation_hash":call.callee_impl_hash, "contract_hash":call.required_contract_hash,
              "rule_hash":rule["rule_hash"]}),
    )
}

pub(super) fn proof_job(package: &Package, row: &Value) -> Result<Option<Value>> {
    let Some(call) = checked_row(package, row)? else {
        return Ok(None);
    };
    Ok(Some(json!({
        "kind": KIND, "implementation_hash":row["impl_hash"], "body_hash":row["body_hash"],
        "contract_hash":row["provided_contract_hash"], "owned_byte_provider":provider(package, &call)?,
        "conditions":conditions(),
    })))
}

pub(super) fn missing_proof<'a>(
    package: &Package,
    selected: impl Iterator<Item = &'a str>,
    report: &Value,
) -> Result<bool> {
    for pin in selected {
        let row = &package.tables["functions"][pin];
        let Some(call) = checked_row(package, row)? else {
            continue;
        };
        let expected = provider(package, &call)?;
        if !report["sequence_checks"].as_array().is_some_and(|checks| {
            checks.iter().any(|check| {
                check["status"] == "VERIFIED"
                    && check["kind"] == KIND
                    && check["implementation_hash"] == pin
                    && check["body_hash"] == row["body_hash"]
                    && check["contract_hash"] == row["provided_contract_hash"]
                    && check["owned_byte_provider"] == expected
            })
        }) || byte_update::missing_proof(
            package,
            std::iter::once(call.callee_impl_hash.as_str()),
            report,
        )? {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_writer_and_leaf_are_both_required() {
        let receipt = |id: &str| {
            json!({
                "kind":"body_conformance", "status":"VERIFIED", "implementation_hash": id,
                "contract_hash":"append", "rule_hash":"frame",
            })
        };
        let link = |id: &str| json!({"implementation_hash":id,"contract_hash":"append","rule_hash":"frame"});
        let mut writer = receipt("writer");
        writer["byte_update_provider"] = link("leaf");
        let owner = json!({"kind":KIND,"status":"VERIFIED","implementation_hash":"owner",
            "owned_byte_provider":link("writer")});
        let verify = |evidence: Vec<Value>, expected: bool| {
            let mut result = json!({"ok":true,"report":{}});
            crate::sequence_proof::attach(
                &mut result,
                std::iter::once(owner.clone()).chain(evidence).collect(),
            );
            assert_eq!(result["ok"], expected);
            assert_eq!(
                result["report"]["sequence_checks"][0]["status"],
                if expected { "VERIFIED" } else { "UNKNOWN" }
            );
        };
        let leaf = receipt("leaf");
        verify(vec![writer.clone(), leaf.clone()], true);
        verify(vec![writer.clone()], false);
        verify(vec![leaf.clone()], false);
        for (field, bad) in [
            ("kind", "call_refinement"),
            ("contract_hash", "stale"),
            ("rule_hash", "other"),
            ("status", "UNKNOWN"),
            ("implementation_hash", "sibling"),
        ] {
            let mut damaged = writer.clone();
            damaged[field] = json!(bad);
            verify(vec![damaged, leaf.clone()], false);
        }
    }

    #[test]
    #[ignore = "requires Z3"]
    fn owned_update_proves_initialized_extent_and_frame() {
        use crate::z3_solver::{Outcome, Solver};
        use std::time::{Duration, Instant};
        let mut solver = Solver::spawn().unwrap();
        let mut verify = |wire: &str| {
            solver
                .check(wire, &[], false, Instant::now() + Duration::from_secs(5))
                .unwrap()
        };
        let original = conditions();
        assert!(matches!(verify(original), Outcome::Unsat(_)));
        for (before, after) in [
            ("extent () Int len", "extent () Int capacity"),
            ("(< cursor extent)", "(<= cursor extent)"),
            (
                "(store storage cursor byte)",
                "(store storage (+ cursor 1) byte)",
            ),
            (
                "(store storage cursor byte)",
                "(store (store storage cursor byte) 0 1)",
            ),
        ] {
            assert!(
                matches!(verify(&original.replace(before, after)), Outcome::Sat(_)),
                "{after}"
            );
        }
    }
}
