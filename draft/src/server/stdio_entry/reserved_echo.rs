//! Compose the selected reserved join's prefix induction with the echo exit paths.
use super::{hash, validation, Plan, Result, Server};
use crate::{byte_output, sequence_proof};
use serde_json::{json, Value};

// The join step checks every segment, including separator insertion, against
// the same immutable argv. Instantiate its final boundary (later = 0) with
// one byte of spare. An empty argv starts and ends with a zero-byte prefix.
// The allocator and both I/O outcomes remain unconstrained.
const FINISH: &str = r#"
(declare-const payload Int)
(declare-const grant Bool)
(declare-const opened Bool)
(declare-const wrote Bool)
(declare-const i Int)
(declare-fun joined (Int) Int)
(define-fun limit () Int 18446744073709551615)
(assert (<= 0 payload))
(define-fun capacity () Int (+ payload 1))
(define-fun attempt () Bool (<= capacity limit))
(define-fun acquired () Bool (and attempt grant))
(define-fun moved () Bool (and acquired (<= payload capacity)))
(define-fun provider-error () Int (ite (not attempt) 1 (ite (not grant) 2 (ite moved 0 3))))
(define-fun pushed () Bool (and moved (< payload capacity)))
(define-fun initialized () Int (ite pushed (+ payload 1) 0))
(define-fun after ((j Int)) Int (ite (= j payload) 10 (joined j)))
(define-fun stdout () Bool pushed)
(define-fun write-call () Bool (and stdout opened))
(define-fun exit-code () Int (ite (and write-call wrote) 0 1))
(define-fun provider-drops () Int (ite (and acquired (not moved)) 1 0))
(define-fun caller-drops () Int (ite moved 1 0))
(assert (not (and
 (= attempt (< payload limit))
 (= provider-error (ite (>= payload limit) 1 (ite grant 0 2)))
 (= acquired (and grant (< payload limit)))
 (= acquired moved pushed)
 (=> acquired (and (<= 1 capacity limit) (= (- capacity payload) 1)
                   (= initialized capacity) (= initialized (+ payload 1))
                   (= (after payload) 10)
                   (=> (and (<= 0 i) (< i payload)) (= (after i) (joined i)))))
 (= (+ provider-drops caller-drops) (ite acquired 1 0))
 (=> (not acquired) (and (not stdout) (not write-call) (= initialized 0) (= exit-code 1)))
 (= write-call (and acquired opened))
 (= (= exit-code 0) (and acquired opened wrote)))))
"#;

pub(super) fn prove(
    server: &Server,
    plan: &Plan,
    caller: &str,
    row: &Value,
    manifest: &Value,
) -> Result<Value> {
    let Some(join) = &plan.entry.join else {
        return Err(validation("missing reserved join"));
    };
    let evidence = &plan.evidence;
    let provider = &evidence["join"];
    let induction = byte_output::conditions(byte_output::Operation::Join);
    let context = json!({
        "caller":caller,"body_hash":row["body_hash"],"contract_hash":row["provided_contract_hash"],
        "source_query_hash":evidence["query_hash"],"native_query_hash":evidence["native"]["query_hash"],
        (crate::receipt_fields::PROVIDER):evidence[crate::receipt_fields::PROVIDER]["version_hash"],"provider":provider,
        "required_contract_hash":join.required_contract_hash,"required_interface_hash":join.required_interface_hash,
        "finish_conditions_hash":hash(&FINISH)?,
    });
    let query = hash(&("llmlang-reserved-echo/v1", &context))?;
    let mut checks = [
        json!({"kind":"reserved_join_prefix","query_hash":query,"conditions":induction}),
        json!({"kind":"reserved_echo_finish","query_hash":query,"conditions":FINISH}),
    ];
    // Re-solve both obligations or consume their exact local receipts. A
    // stored conditions hash or an observed process case cannot discharge them.
    let directory = server.proof_directory(None)?;
    server.with_z3_solver(|solver| {
        sequence_proof::solve(&mut checks, solver, &directory, manifest, None)
    })?;
    if checks.iter().any(|check| check["status"] != "VERIFIED") {
        return Err(validation(
            "reserved echo requires the join induction and final initialized prefix proof",
        ));
    }
    Ok(json!({"context":context,"query_hash":query,"checks":checks}))
}

// The caller's final comparison checks the call, arguments and exits.
// Also require the unique selected provider in the assembled translation
// unit, with exactly the checked two-pass lowering and parameter order.
pub(super) fn check_provider(source: &syn::File, implementation: &str) -> Result<()> {
    use quote::ToTokens;
    let symbol = crate::native::source_symbol(implementation);
    let nested = source
        .items
        .iter()
        .filter_map(|item| match item {
            syn::Item::Mod(module) => module.content.as_ref().map(|(_, items)| items),
            _ => None,
        })
        .flatten();
    let mut items = source
        .items
        .iter()
        .chain(nested)
        .filter_map(|item| match item {
            syn::Item::Fn(function) if function.sig.ident == symbol => Some(function),
            _ => None,
        });
    let Some(item) = items.next() else {
        return Err(validation("missing reserved join implementation"));
    };
    let expected = byte_output::lower(byte_output::Operation::Join);
    if items.next().is_some() || item.block.to_token_stream().to_string()!=expected.to_token_stream().to_string()
        || item.sig.inputs.len()!=3 || item.sig.inputs.iter().zip(["values","separator","spare"]).any(|(arg,name)|
            !matches!(arg,syn::FnArg::Typed(p) if matches!(&*p.pat,syn::Pat::Ident(id) if id.ident==name)))
    {
        return Err(validation("assembled reserved join differs from checked provider"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::z3_solver::{Outcome, Solver};
    use std::time::{Duration, Instant};

    #[test]
    fn assembled_join_requires_one_exact_provider() {
        use quote::ToTokens;
        let pin = "a".repeat(64);
        let symbol = crate::native::source_symbol(&pin);
        let block = byte_output::lower(byte_output::Operation::Join);
        let file: syn::File =
            syn::parse_quote!(fn #symbol(values:&[Vec<u8>],separator:u8,spare:u64) #block);
        check_provider(&file, &pin).unwrap();
        assert!(check_provider(&file, &"b".repeat(64)).is_err());
        let src = file.to_token_stream().to_string();
        for mutant in [
            format!("{src} {src}"),
            src.replace("spare ;", "0 ;"),
            src.replace("Err (2u8)", "Err (1u8)"),
            src.replace("capacity as usize", "0usize"),
            src.replace("output , separator", "output , 0u8"),
        ] {
            assert_ne!(mutant, src);
            assert!(check_provider(&syn::parse_str(&mutant).unwrap(), &pin).is_err());
        }
    }

    #[test]
    #[ignore = "requires Z3"]
    fn join_and_echo_exits_are_checked_independently() {
        let mut solver = Solver::spawn().unwrap();
        let mut check = |wire: &str| {
            solver
                .check(wire, &[], false, Instant::now() + Duration::from_secs(5))
                .unwrap()
        };
        let join = byte_output::conditions(byte_output::Operation::Join);
        for wire in [&join[..], FINISH] {
            assert!(matches!(check(wire), Outcome::Unsat(_)));
        }
        for (wire, old, new) in [
            (&join[..], "(+ measured width)", "measured"),
            (&join[..], "(segment (- i first))))", "(segment i)))"),
            (FINISH, "(+ payload 1)", "payload"),
            (FINISH, "(<= capacity limit)", "(< capacity limit)"),
            (FINISH, "(and attempt grant)", "attempt"),
            (FINISH, "(not grant) 2", "(not grant) 3"),
            (FINISH, "(= j payload)", "(<= j payload)"),
            (FINISH, "stdout () Bool pushed", "stdout () Bool true"),
            (FINISH, "(ite moved 1 0)", "(ite moved 2 0)"),
            (FINISH, "(and write-call wrote)", "write-call"),
        ] {
            assert!(
                matches!(check(&wire.replacen(old, new, 1)), Outcome::Sat(_)),
                "{old}"
            );
        }
    }
}
