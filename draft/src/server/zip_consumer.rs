//! Composition at a local iterator. The two input owners move into zip.
//! Only its result is ever reborrowed. No public predicate names this local.
use super::unified_source::SequenceOperation;
use super::{
    changes, hash, native,
    obligations::{self, ResolvedCall},
    unified_source, validation, Package, Result,
};
use llmlang_spg::named_function_text::zip_consumer as ast;
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub(super) fn covers(row: &Value) -> bool {
    row["canonical_body"]["body"]["kind"] == ast::KIND
}

fn edges(body: &Value) -> Result<(ast::Mode, [ResolvedCall; 2])> {
    let (m, pins) = ast::decode(body).map_err(validation)?;
    Ok((
        m,
        pins.map(|p| ResolvedCall {
            callee_impl_hash: p.impl_hash,
            required_contract_hash: p.required_contract_hash,
            binding: None,
        }),
    ))
}

pub(super) fn validate(
    p: &Package,
    body: &Value,
    contract: &str,
    target: native::Target<'_>,
) -> Result<(ast::Mode, [ResolvedCall; 2])> {
    changes::check_exact_function_contract(p, contract)?;
    if target != native::LINUX_X86_64
        || p.tables["contract_rules"]
            .values()
            .any(|r| r["contract_hash"] == contract)
    {
        return Err(validation(
            "local zip consumption requires an empty Linux caller contract",
        ));
    }
    let (m, calls) = edges(body)?;
    let consumer = if m.search {
        SequenceOperation::IteratorPosition
    } else {
        SequenceOperation::Advance
    };
    for (role, call) in [SequenceOperation::Zip, consumer].into_iter().zip(&calls) {
        let bad = || validation(format!("expected exact {role:?} provider and rule"));
        let row = p.tables["functions"]
            .get(&call.callee_impl_hash)
            .ok_or_else(bad)?;
        let profile = unified_source::SequenceProfile::decode(&row["canonical_body"])
            .filter(|r| r.operation == role)
            .ok_or_else(bad)?;
        if row["impl_hash"] != call.callee_impl_hash
            || row["provided_contract_hash"] != call.required_contract_hash
        {
            return Err(bad());
        }
        native::check_direct_target(row)?;
        unified_source::sequence_source(p, row, profile)?;
    }
    Ok((m, calls))
}

fn checked(p: &Package, row: &Value) -> Result<(ast::Mode, [ResolvedCall; 2])> {
    let sig = p.function_signature(row).map_err(validation)?;
    let (text, body) = ast::project(
        &sig.typed,
        row["named_text"]["text"].as_str().unwrap_or_default(),
    )
    .map_err(validation)?;
    if row["canonical_body"] != body || row["named_text"] != serde_json::to_value(text)? {
        return Err(validation("changed local zip source"));
    }
    validate(
        p,
        &body,
        row["provided_contract_hash"].as_str().unwrap_or_default(),
        llmlang_spg::target_scope(row).map_err(validation)?,
    )
}
pub(super) fn references(p: &Package, row: &Value) -> Result<Value> {
    Ok(json!(checked(p, row)?.1))
}
pub(super) fn argument(row: &Value, call: &ResolvedCall) -> Result<Value> {
    let (m, [zip, consumer]) = edges(&row["canonical_body"])?;
    if *call == zip {
        return Ok(json!([m.left, m.right]));
    }
    if *call == consumer {
        return Ok(json!([m.pair()]));
    }
    Err(validation("unselected zip consumer"))
}
fn types(m: ast::Mode) -> Result<(syn::Type, syn::Type)> {
    Ok((
        super::sum_call::native_type(m.left)?,
        super::sum_call::native_type(m.right)?,
    ))
}
pub(super) fn native_type(row: &Value, index: Option<usize>) -> Result<syn::Type> {
    let (m, _) = edges(&row["canonical_body"])?;
    let (a, b) = types(m)?;
    Ok(match index {
        Some(0) => syn::parse_quote!(impl core::iter::Iterator<Item=#a>),
        Some(1) => syn::parse_quote!(impl core::iter::IntoIterator<Item=#b>),
        Some(2) if m.search => syn::parse_quote!(impl FnMut((#a,#b))->bool),
        None if m.search => syn::parse_quote!(Option<u64>),
        None => syn::parse_quote!(Option<(#a,#b)>),
        _ => return Err(validation("wrong zip consumer arity")),
    })
}
pub(super) fn lower(p: &Package, row: &Value) -> Result<(syn::Block, BTreeSet<ResolvedCall>)> {
    let (m, calls) = checked(p, row)?;
    let (a, b) = types(m)?;
    let [zip, consume] = calls
        .each_ref()
        .map(|c| native::source_symbol(&c.callee_impl_hash));
    let sig = p.function_signature(row).map_err(validation)?;
    let param = |i: usize| {
        syn::parse_str::<syn::Ident>(
            sig.typed["parameters"][i]["name"]
                .as_str()
                .unwrap_or_default(),
        )
        .map_err(validation)
    };
    let (left, right) = (param(0)?, param(1)?);
    let block =
        syn::parse_str::<syn::Block>(row["named_text"]["text"].as_str().unwrap_or_default())
            .map_err(validation)?;
    let local = |i: usize| -> Result<syn::Ident> {
        if let Some(syn::Stmt::Local(local)) = block.stmts.get(i) {
            if let syn::Pat::Ident(id) = &local.pat {
                return Ok(id.ident.clone());
            }
        }
        Err(validation("missing checked zip binding"))
    };
    let cursor = local(0)?;
    let init: syn::Stmt = syn::parse_quote!(let mut #cursor=#zip::<#a,#b>(#left,#right););
    let body = if m.search {
        let predicate = param(2)?;
        syn::parse_quote!({#init #consume::<(#a,#b)>(&mut #cursor,#predicate)})
    } else {
        let previous = local(1)?;
        syn::parse_quote!({#init let #previous=#consume::<(#a,#b)>(&mut #cursor); #consume::<(#a,#b)>(&mut #cursor)})
    };
    Ok((body, calls.into_iter().collect()))
}

// Distinct yield identities by event and side, even for equal elements.
// The right tag is latent on a left miss. Both tags are independent again
// on the second pull. The previous option is dropped on normal scope exit.
const TWO: &str = r#"
(declare-const l0 Bool)
(declare-const r0 Bool)
(declare-const l1 Bool)
(declare-const r1 Bool)
(define-fun bit ((p Bool)) Int (ite p 1 0))
(define-fun previous () Int (ite (and l0 r0) 1 0))
(define-fun returned () Int (ite (and l1 r1) 2 0))
(define-fun uses ((slot Int)) Int (+ (bit (= previous slot)) (bit (= returned slot))))
(define-fun discard0 () Int (bit (and l0 (not r0))))
(define-fun discard1 () Int (bit (and l1 (not r1))))
(define-fun rights () Int (+ (bit l0) (bit l1)))
(assert (not (and
 (= (+ (uses 1) discard0) (bit l0)) (= (uses 1) (bit (and l0 r0)))
 (= (+ (uses 2) discard1) (bit l1)) (= (uses 2) (bit (and l1 r1)))
 (= rights (+ (uses 1) (uses 2) discard0 discard1))
 (= (= returned 2) (and l1 r1)) (= (= returned 0) (not (and l1 r1))))))
"#;

// first_observation supplies n ordered false pairs, then one hit or one
// absent zip event. On normal return it cannot increment past USize::MAX.
const SEARCH: &str = r#"
(declare-const n Int)
(declare-const j Int)
(declare-const left Bool)
(declare-const right Bool)
(define-fun max_index () Int 18446744073709551615)
(assert (and (<= 0 n) (<= n max_index)))
(define-fun hit () Bool (and left right))
(define-fun left_steps () Int (+ n 1))
(define-fun right_steps () Int (+ n (ite left 1 0)))
(define-fun callbacks () Int (+ n (ite hit 1 0)))
(define-fun discarded () Int (ite (and left (not right)) 1 0))
(define-fun forwarded () Bool (and (<= 0 j) (< j callbacks)))
(define-fun observed () Bool (and (<= 0 j) (< j left_steps) (or (< j n) hit)))
(assert (not (and
 (= forwarded observed)
 (= right_steps (+ callbacks discarded))
 (= (= callbacks left_steps) hit)
 (=> (not left) (and (= callbacks n) (= right_steps n)))
 (=> (and (<= 0 j) (< j n)) (<= (+ j 1) max_index))
 (=> hit (= callbacks (+ n 1))))))
"#;

pub(super) fn job(p: &Package, id: &str, row: &Value) -> Result<Value> {
    let (m, calls) = checked(p, row)?;
    let mut providers = vec![];
    let mut keys = vec![];
    for edge in &calls {
        let map = obligations::rows(
            p,
            &[(id.to_owned(), BTreeSet::from([edge.clone()]))]
                .into_iter()
                .collect(),
        )?;
        let (k, v) = map
            .first_key_value()
            .ok_or_else(|| validation("missing zip edge"))?;
        if p.tables["verification_obligations"].get(k) != Some(v) {
            return Err(validation("wrong zip obligation"));
        }
        keys.push(k.clone());
        let rule = p.tables["contract_rules"]
            .values()
            .find(|r| r["contract_hash"] == edge.required_contract_hash)
            .ok_or_else(|| validation("missing zip provider rule"))?;
        providers.push(json!({"implementation_hash":edge.callee_impl_hash,"contract_hash":edge.required_contract_hash,"rule_hash":rule["rule_hash"]}));
    }
    let mut applications = vec![];
    for (i, site) in row["canonical_body"]["body"]["sites"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
    {
        let k = &keys[usize::from(i != 0)];
        let digest = hash(&("zip-consumer-site/v1", id, i, k, site))?;
        applications
            .push(json!({"ordinal":i,"obligation_hash":k,"transition":site,"site_hash":digest}));
    }
    Ok(
        json!({"kind":ast::KIND,"implementation_hash":id,"contract_hash":row["provided_contract_hash"],"iterator_providers":providers,"applications":applications,"conditions":if m.search{SEARCH}else{TWO}}),
    )
}

#[test]
#[ignore = "requires Z3"]
fn pair_transfer_countermodels() {
    use super::z3_solver::{Outcome, Solver};
    use std::time::{Duration, Instant};
    let mut solver = Solver::spawn().unwrap();
    let mut solve = |script: &str| {
        solver
            .check(script, &[], false, Instant::now() + Duration::from_secs(5))
            .unwrap()
    };
    for q in [TWO, SEARCH] {
        assert!(matches!(solve(q), Outcome::Unsat(_)));
    }
    for (q, from, to) in [
        (TWO, "(and l1 r1) 2", "(and l1 r1) 1"),
        (TWO, "(and l1 r1) 2", "(and l0 r0 l1 r1) 2"),
        (TWO, "(bit (and l0 (not r0)))", "0"),
        (TWO, "(+ (bit l0) (bit l1))", "2"),
        (SEARCH, "(+ n (ite hit 1 0))", "(+ n (ite hit 2 0))"),
        (SEARCH, "(+ n (ite left 1 0))", "(+ n 1)"),
        (SEARCH, "(ite (and left (not right)) 1 0)", "0"),
        (SEARCH, "(+ n (ite hit 1 0))", "(+ n 1)"),
    ] {
        assert!(
            matches!(solve(&q.replace(from, to)), Outcome::Sat(_)),
            "{from}"
        );
    }
}

#[test]
fn both_body_and_caller_proofs_are_required() {
    let providers=["zip","next"].map(|name|json!({"implementation_hash":name,"contract_hash":format!("{name}_contract"),"rule_hash":format!("{name}_rule")}));
    let mut checks = vec![
        json!({"kind":ast::KIND,"implementation_hash":"caller","status":"VERIFIED","iterator_providers":providers}),
    ];
    for provider in providers {
        for kind in ["body_conformance", "call_refinement"] {
            let mut check = provider.clone();
            check["kind"] = json!(kind);
            check["status"] = json!("VERIFIED");
            check["caller_impl_hash"] = json!("caller");
            checks.push(check);
        }
    }
    super::iterator_chain::reconcile(&mut checks);
    assert_eq!(checks[0]["status"], "VERIFIED");
    for i in 1..checks.len() {
        for key in [
            "implementation_hash",
            "contract_hash",
            "rule_hash",
            "status",
            "caller_impl_hash",
        ] {
            if key == "caller_impl_hash" && checks[i]["kind"] == "body_conformance" {
                continue;
            }
            let mut wrong = checks.clone();
            wrong[i][key] = json!("unrelated");
            super::iterator_chain::reconcile(&mut wrong);
            assert_eq!(wrong[0]["status"], "UNKNOWN");
        }
    }
}
