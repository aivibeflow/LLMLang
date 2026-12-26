//! Guarded, single-reservation copy into an owned ByteVec.
use super::{
    bounded_byte_append, byte_reservation, byte_update, native, obligations::ResolvedCall,
    unified_source, validation, Package, Result,
};
use llmlang_spg::{
    canonical_ast::ScalarBody, named_function_text::fallible_copy::reference,
    semantic_identity::SemanticFunction,
};
use serde_json::{json, Value};

const KIND: &str = "fallible_byte_copy";

pub(super) fn covers(signature: &Value) -> bool {
    signature["result"] == json!({"result":["ByteVec","U8"]})
        && signature["parameters"].as_array().is_some_and(|args| {
            matches!(args.as_slice(), [input, spare, error]
                if input["type"] == "ByteSlice" && (spare["type"] == "USize" || spare["type"] == "ByteSlice") && error["type"] == "U8")
        })
}

pub(super) fn resolve(
    package: &Package,
    contract: &str,
    target: native::Target<'_>,
    body: &ScalarBody,
) -> Result<ResolvedCall> {
    byte_reservation::check_contract(package, contract, target)?;
    let pin = reference(body).ok_or_else(|| validation("expected a guarded byte copy"))?;
    let row = package.tables["functions"]
        .get(&pin.impl_hash)
        .ok_or_else(|| validation("missing local append"))?;
    let function = SemanticFunction::from_row(&pin.impl_hash, row).map_err(validation)?;
    let signature = package.function_signature(row).map_err(validation)?;
    native::check_direct_target(row)?;
    if function.named_text.is_none()
        || function.provided_contract_hash != pin.required_contract_hash
        || signature.callable_kind() != llmlang_spg::CallableKind::Synchronous
        || signature.typed.get("safety").is_some()
        || signature.typed.get("type_parameters").is_some()
        || !bounded_byte_append::covers(&signature.typed)
        || bounded_byte_append::row_byte(package, row, &signature.typed)?.is_some()
    {
        return Err(validation("expected the exact local bounded input copy"));
    }
    Ok(ResolvedCall {
        callee_impl_hash: pin.impl_hash.clone(),
        required_contract_hash: pin.required_contract_hash.clone(),
        binding: None,
    })
}

pub(super) fn checked_row(package: &Package, row: &Value) -> Result<Option<ResolvedCall>> {
    if !unified_source::is_unified_row(package, row)
        || row["canonical_body"]["body"]["parameters"][0] != "Sequence<U8>"
    {
        return Ok(None);
    }
    let signature = package.function_signature(row).map_err(validation)?;
    if !covers(&signature.typed) {
        return Ok(None);
    }
    let caller = SemanticFunction::from_row(
        row["impl_hash"]
            .as_str()
            .ok_or_else(|| validation("missing copy identity"))?,
        row,
    )
    .map_err(validation)?;
    let text = caller
        .named_text
        .ok_or_else(|| validation("missing copy text"))?;
    let body = text.fallible_copy(&signature).map_err(validation)?;
    if unified_source::decode_row(package, row)?.body != body {
        return Err(validation("copy differs from its named projection"));
    }
    resolve(
        package,
        &caller.provided_contract_hash,
        llmlang_spg::target_scope(row).map_err(validation)?,
        &body,
    )
    .map(Some)
}

pub(super) fn check_intrinsics(package: &Package, catalog: &native::Catalog) -> Result<()> {
    byte_reservation::check_intrinsic(package, catalog)?;
    if !["slice::len", "allocation::into_values"]
        .into_iter()
        .all(|op| {
            native::collection_operation_is_intrinsic(
                op,
                &package.manifest.language_version,
                catalog,
            )
        })
    {
        return Err(validation(
            "byte copy requires intrinsic length and ownership transfer",
        ));
    }
    Ok(())
}

pub(super) fn lower(signature: &Value, call: &ResolvedCall) -> Result<syn::Block> {
    let param = |i: usize| -> Result<syn::Ident> {
        syn::parse_str(
            signature["parameters"][i]["name"]
                .as_str()
                .ok_or_else(|| validation("missing copy parameter"))?,
        )
        .map_err(validation)
    };
    let (input, spare, failure) = (param(0)?, param(1)?, param(2)?);
    let writer = native::source_symbol(&call.callee_impl_hash);
    if signature["parameters"][1]["type"] == "ByteSlice" {
        return Ok(syn::parse_quote!({
            let (__input, __suffix, __failure) = (#input, #spare, #failure);
            let __count = __input.len();
            if __count > usize::MAX - __suffix.len() { return Ok(Err(__failure)); }
            Ok(match crate::llmlang_allocate_values::<u8>(__suffix.len() + __count) {
                Some(mut __output) => {
                    if !#writer(&mut __output, __input)? { return Ok(Err(__failure)); }
                    if !#writer(&mut __output, __suffix)? { return Ok(Err(__failure)); }
                    Ok(crate::llmlang_allocation_into_values(__output))
                },
                None => Err(__failure),
            })
        }));
    }
    // USize and native usize have equal width on this checked target.
    Ok(syn::parse_quote!({
        let (__input, __spare, __failure) = (#input, #spare, #failure);
        let __count = __input.len();
        if __count > usize::MAX - (__spare as usize) { return Ok(Err(__failure)); }
        Ok(match crate::llmlang_allocate_values::<u8>((__spare as usize) + __count) {
            Some(mut __output) => {
                if !#writer(&mut __output, __input)? { return Ok(Err(__failure)); }
                Ok(crate::llmlang_allocation_into_values(__output))
            },
            None => Err(__failure),
        })
    }))
}

// The exact append body proves the prefix step. Instantiate it at a fresh
// empty owner, with arbitrary allocator refusal, and check the result frame.
fn conditions() -> &'static str {
    r#"(declare-const n Int)
(declare-const spare Int)
(declare-const grant Bool)
(declare-const input (Array Int Int))
(declare-const output (Array Int Int))
(declare-const i Int)
(define-fun maxsize () Int 18446744073709551615)
(assert (and (<= 0 n maxsize) (<= 0 spare maxsize)))
(define-fun attempt () Bool (<= n (- maxsize spare)))
(define-fun capacity () Int (+ spare n))
(define-fun acquired () Bool (and attempt grant))
(define-fun copied () Bool (and acquired (<= n (- capacity 0))))
(define-fun initialized () Int (ite copied (+ 0 n) 0))
(assert (=> (and copied (<= 0 i) (< i n)) (= (select output i) (select input i))))
(define-fun moved () Int (ite copied 1 0))
(define-fun dropped () Int (ite (and acquired (not copied)) 1 0))
(assert (not (and
 (= attempt (<= (+ n spare) maxsize))
 (=> attempt (<= 0 capacity maxsize))
 (= copied (and grant (<= (+ n spare) maxsize)))
 (= (+ moved dropped) (ite acquired 1 0))
 (=> copied (and (= initialized n) (= (- capacity initialized) spare)
   (=> (and (<= 0 i) (< i initialized))
     (and (< i capacity) (< i n) (= (select output i) (select input i))))))
 (=> (not copied) (and (= initialized 0) (= moved 0))))))"#
}
// The second call is reached only after the first loan ends. Instantiate
// the selected append rule twice at one arbitrary final byte, with the
// intermediate length and prefix from the first postcondition.
const PAIR: &str = r#"
(declare-const a Int)
(declare-const b Int)
(declare-const i Int)
(declare-const error Int)
(declare-const grant Bool)
(declare-fun left (Int) Int)
(declare-fun right (Int) Int)
(declare-fun initial (Int) Int)
(define-fun limit () Int 18446744073709551615)
(assert (and (<= 0 a limit) (<= 0 b limit) (<= 0 error 255)))
(define-fun attempt () Bool (<= a (- limit b)))
(define-fun cap () Int (+ b a))
(define-fun owned () Bool (and attempt grant))
(define-fun first () Bool (and owned (<= a cap)))
(define-fun used () Int (ite first a 0))
(define-fun second () Bool (and first (<= b (- cap used))))
(define-fun len () Int (ite second (+ used b) used))
(define-fun mid () Int (ite (and first (<= 0 i) (< i used)) (left i) (initial i)))
(define-fun final-byte () Int (ite (and second (<= used i) (< i len)) (right (- i used)) mid))
(define-fun moved () Int (ite second 1 0))
(define-fun dropped () Int (ite (and owned (not second)) 1 0))
(define-fun result () Int (ite second (- 1) error))
(assert (not (and
 (= attempt (<= (+ a b) limit))
 (=> attempt (<= 0 cap limit))
 (= owned first second (and grant (<= (+ a b) limit)))
 (= (+ moved dropped) (ite owned 1 0))
 (=> (not owned) (and (= result error) (= len 0) (= moved 0)))
 (=> second (and (= used a) (= (- cap used) b) (= len cap (+ a b))
    (=> (and (<= 0 i) (< i len))
        (and (< i cap) (= final-byte (ite (< i a) (left i) (right (- i a)))))))))))
"#;

fn provider(package: &Package, call: &ResolvedCall) -> Result<Value> {
    let rule = package.tables["contract_rules"]
        .values()
        .find(|rule| rule["contract_hash"] == call.required_contract_hash)
        .ok_or_else(|| validation("missing bounded append rule"))?;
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
        "conditions":if row["canonical_body"]["body"]["parameters"][1] == "Sequence<U8>" {
            PAIR
        } else { conditions() },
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
        if !verified(pin, row, &expected, report) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn verified(pin: &str, row: &Value, expected: &Value, report: &Value) -> bool {
    report["sequence_checks"].as_array().is_some_and(|checks| {
        checks.iter().any(|check| {
            check["status"] == "VERIFIED"
                && check["kind"] == KIND
                && check["implementation_hash"] == pin
                && check["body_hash"] == row["body_hash"]
                && check["contract_hash"] == row["provided_contract_hash"]
                && check["owned_byte_provider"] == *expected
        }) && checks.iter().any(|receipt| {
            byte_update::verified(
                receipt,
                &expected["implementation_hash"],
                &expected["contract_hash"],
                &expected["rule_hash"],
            )
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_receipts_must_match_the_selected_operation() {
        let provider =
            json!({"implementation_hash":"writer","contract_hash":"append","rule_hash":"rule"});
        let row = json!({"body_hash":"body","provided_contract_hash":"plain"});
        let report = json!({"sequence_checks":[
            {"status":"VERIFIED","kind":KIND,"implementation_hash":"copy","contract_hash":"plain",
                "body_hash":"body","owned_byte_provider":provider},
            {"status":"VERIFIED","kind":"body_conformance","implementation_hash":"writer",
                "contract_hash":"append","rule_hash":"rule"}
        ]});
        let accepts = |report: &Value| verified("copy", &row, &provider, report);
        assert!(accepts(&report));
        for idx in 0..2 {
            let mut missing = report.clone();
            missing["sequence_checks"]
                .as_array_mut()
                .unwrap()
                .remove(idx);
            assert!(!accepts(&missing));
            for key in report["sequence_checks"][idx].as_object().unwrap().keys() {
                let mut damaged = report.clone();
                damaged["sequence_checks"][idx][key] = json!("stale");
                assert!(!accepts(&damaged), "{idx} {key}");
            }
        }
    }

    #[test]
    #[ignore = "requires Z3"]
    fn copy_checks_capacity_transfer_and_frame() {
        use crate::z3_solver::{Outcome, Solver};
        use std::time::{Duration, Instant};
        let mut solver = Solver::spawn().unwrap();
        let mut verify = |wire: &str| {
            solver
                .check(wire, &[], false, Instant::now() + Duration::from_secs(5))
                .unwrap()
        };
        assert!(matches!(verify(PAIR), Outcome::Unsat(_)));
        for (from, to) in [
            ("(<= a (- limit b))", "(<= a limit)"),
            ("(+ b a)", "a"),
            ("(right (- i used))", "(right i)"),
            ("(<= used i)", "(<= 0 i)"),
            ("(ite second (- 1) error)", "(ite second (- 1) 0)"),
            ("(ite second 1 0)", "(ite second 2 0)"),
        ] {
            assert!(
                matches!(verify(&PAIR.replace(from, to)), Outcome::Sat(_)),
                "{from}"
            );
        }
        let original = conditions();
        assert!(matches!(verify(original), Outcome::Unsat(_)));
        for (before, after) in [
            ("(<= n (- maxsize spare))", "(< n (- maxsize spare))"),
            ("(+ spare n)", "n"),
            ("(and attempt grant)", "attempt"),
            ("(+ 0 n)", "capacity"),
            ("(ite copied 1 0)", "(ite copied 2 0)"),
            (
                "(select input i))))\n(define-fun moved",
                "(select input (+ i 1)))))\n(define-fun moved",
            ),
        ] {
            assert!(
                matches!(verify(&original.replace(before, after)), Outcome::Sat(_)),
                "{after}"
            );
        }
    }
}
