//! ADR-045 first_observation and pairs_in_order transported through one closed, typed tail call.
use super::{
    changes,
    iterator_chain::{check_forwarding, guarantee, parameter as binding},
    native,
    obligations::{self, ResolvedCall},
    unified_source, validation, Package, Result,
};
use llmlang_spg::named_function_text::observation_call as ast;
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub(super) fn covers(row: &Value) -> bool {
    matches!(
        row["canonical_body"]["body"]["kind"].as_str(),
        Some(ast::KIND | ast::ZIP_KIND)
    )
}

fn edge(body: &Value) -> Result<(ast::Mode, ResolvedCall)> {
    let (mode, pin) = ast::decode(body).map_err(validation)?;
    Ok((
        mode,
        ResolvedCall {
            callee_impl_hash: pin.impl_hash,
            required_contract_hash: pin.required_contract_hash,
            binding: None,
        },
    ))
}
pub(super) fn validate(
    p: &Package,
    signature: &Value,
    body: &Value,
    contract: &str,
    target: native::Target<'_>,
) -> Result<(ast::Mode, ResolvedCall)> {
    let (mode, call) = edge(body)?;
    let bad = || validation("expected exact traversal provider, target and observation rule");
    let row = p.tables["functions"]
        .get(&call.callee_impl_hash)
        .ok_or_else(bad)?;
    let profile =
        unified_source::SequenceProfile::decode(&row["canonical_body"]).ok_or_else(bad)?;
    if target != native::LINUX_X86_64
        || profile.operation != mode.operation()
        || row["impl_hash"] != call.callee_impl_hash
        || row["provided_contract_hash"] != call.required_contract_hash
    {
        return Err(bad());
    }
    native::check_direct_target(row)?;
    unified_source::sequence_source(p, row, profile)?;
    changes::check_exact_function_contract(p, contract)?;
    let provider = p.function_signature(row).map_err(validation)?;
    check_forwarding(
        p,
        (signature, contract),
        (&provider.typed, &call.required_contract_hash),
    )?;
    Ok((mode, call))
}
fn checked(p: &Package, row: &Value) -> Result<(ast::Mode, ResolvedCall)> {
    let sig = p.function_signature(row).map_err(validation)?;
    let (text, body) = ast::project(
        &sig.typed,
        row["named_text"]["text"].as_str().unwrap_or_default(),
    )
    .map_err(validation)?;
    if row["canonical_body"] != body || row["named_text"] != serde_json::to_value(text)? {
        return Err(validation("changed traversal application"));
    }
    validate(
        p,
        &sig.typed,
        &body,
        row["provided_contract_hash"].as_str().unwrap_or_default(),
        llmlang_spg::target_scope(row).map_err(validation)?,
    )
}
pub(super) fn references(p: &Package, row: &Value) -> Result<Value> {
    Ok(json!([checked(p, row)?.1]))
}
pub(super) fn argument(row: &Value, call: &ResolvedCall) -> Result<Value> {
    let (m, expected) = edge(&row["canonical_body"])?;
    if &expected != call {
        return Err(validation("wrong traversal specialization"));
    }
    Ok(json!(m.arguments()))
}
pub(super) fn parameter(row: &Value, index: usize) -> Result<syn::Type> {
    let (m, _) = edge(&row["canonical_body"])?;
    use super::sum_call::native_type;
    match m {
        ast::Mode::Zip { left, right } => match index {
            0 => {
                let a = native_type(left)?;
                Ok(syn::parse_quote!(impl core::iter::Iterator<Item=#a>))
            }
            1 => {
                let b = native_type(right)?;
                Ok(syn::parse_quote!(impl core::iter::IntoIterator<Item=#b>))
            }
            _ => Err(validation("wrong zip arity")),
        },
        ast::Mode::Position { iterator, element } => {
            let t = native_type(element)?;
            Ok(match (iterator, index) {
                (true, 0) => syn::parse_quote!(&mut impl core::iter::Iterator<Item=#t>),
                (true, 1) => syn::parse_quote!(impl FnMut(#t)->bool),
                (false, 0) => syn::parse_quote!(&[#t]),
                (false, 1) => syn::parse_quote!(impl FnMut(&#t)->bool),
                _ => return Err(validation("wrong traversal arity")),
            })
        }
    }
}
pub(super) fn result(row: &Value) -> Result<syn::Type> {
    let (m, _) = edge(&row["canonical_body"])?;
    Ok(match m {
        ast::Mode::Zip { left, right } => {
            let a = super::sum_call::native_type(left)?;
            let b = super::sum_call::native_type(right)?;
            syn::parse_quote!(impl core::iter::Iterator<Item=(#a,#b)>)
        }
        ast::Mode::Position { .. } => syn::parse_quote!(Option<u64>),
    })
}
pub(super) fn lower(p: &Package, row: &Value) -> Result<(syn::Block, BTreeSet<ResolvedCall>)> {
    let (m, call) = checked(p, row)?;
    let f = native::source_symbol(&call.callee_impl_hash);
    let sig = p.function_signature(row).map_err(validation)?.typed;
    let (first, second) = (binding(&sig, 0)?, binding(&sig, 1)?);
    let body = match m {
        ast::Mode::Zip { left, right } => {
            let a = super::sum_call::native_type(left)?;
            let b = super::sum_call::native_type(right)?;
            syn::parse_quote!({#f::<#a,#b>(#first,#second)})
        }
        ast::Mode::Position { element, .. } => {
            let t = super::sum_call::native_type(element)?;
            syn::parse_quote!({#f::<#t>(#first,#second)})
        }
    };
    Ok((body, BTreeSet::from([call])))
}

// One arbitrary normally returning pull after any finite prefix. The
// selected provider proves the ordered event relation. Its typed capture
// and the unchanged tail call transfer the two inputs exactly once.
// Prefix counts start at zero, with one conversion and no input pulls.
// A latent right tag does not authorize a right pull on a left miss.
const ZIP_CONDITIONS: &str = r#"
(declare-const pulls Int)
(declare-const rights Int)
(declare-const pairs Int)
(declare-const drops Int)
(declare-const l Bool)
(declare-const r Bool)
(define-fun bit ((p Bool)) Int (ite p 1 0))
(define-fun valid ((n Int) (m Int) (p Int) (d Int)) Bool
 (and (<= 0 p) (<= 0 d) (= m (+ p d)) (<= m n)))
(assert (valid pulls rights pairs drops))
(define-fun left_step () Int (+ pulls 1))
(define-fun right_step () Int (+ rights (bit l)))
(define-fun paired () Bool (and l r))
(define-fun discarded () Bool (and l (not r)))
(define-fun emitted () Int (+ pairs (bit paired)))
(define-fun released () Int (+ drops (bit discarded)))
(assert (not (and
 (valid 0 0 0 0)
 (valid left_step right_step emitted released)
 (= (- right_step rights) (bit l))
 (= (- emitted pairs) (bit (and l r)))
 (= (+ (- emitted pairs) (- released drops)) (bit l))
 (=> (not l) (and (= right_step rights) (= emitted pairs) (= released drops)))
 (=> (and l (not r)) (and (= released (+ drops 1)) (= emitted pairs)))
 (=> paired (and (= released drops) (= emitted (+ pairs 1)))))))
"#;

// The provider invariant supplies an arbitrary false prefix, then either
// one true callback or exhaustion. Count mathematical events, not USize
// increments. The overflow trap has no normal return transition.
fn conditions(iterator: bool) -> String {
    let terminal = if iterator { "(+ prefix 1)" } else { "calls" };
    let length = if iterator {
        "true"
    } else {
        "(ite hit (< prefix length) (= prefix length))"
    };
    format!(
        r#"
(declare-const prefix Int)
(declare-const hit Bool)
(declare-const length Int)
(declare-const j Int)
(define-fun max_index () Int 18446744073709551615)
(assert (and (<= 0 prefix) (<= prefix max_index) (<= 0 length) (<= length max_index) {length}))
(define-fun calls () Int (+ prefix (ite hit 1 0)))
(define-fun observations () Int {terminal})
(define-fun result () Int (ite hit prefix (- 1)))
(define-fun callback ((i Int)) Bool (and (<= 0 i) (< i calls)))
(define-fun outcome ((i Int)) Bool (and (callback i) (= i prefix)))
(define-fun empty_event ((i Int)) Bool (and (<= 0 i) (< i observations) (not (callback i))))
(assert (not (and
 (= (callback j) (or (and (<= 0 j) (< j prefix)) (and hit (= j prefix))))
 (= (outcome j) (and (<= 0 result) (= j result)))
 (= (empty_event j) (and {iterator} (not hit) (= j prefix)))
 (=> (>= result 0) (and (<= result max_index) (= calls (+ result 1))))
 (=> (= result (- 1)) (= calls prefix))
 (=> (and (callback j) (not (outcome j))) (<= (+ j 1) max_index)))))
"#
    )
}
pub(super) fn proof(p: &Package, id: &str, rule: &Value, job: &mut Value) -> Result<()> {
    let row = &p.tables["functions"][id];
    let (mode, call) = checked(p, row)?;
    let contract = row["provided_contract_hash"].as_str().unwrap_or_default();
    if rule != guarantee(p, contract)?
        || job["contract_hash"] != contract
        || job["rule_hash"] != rule["rule_hash"]
    {
        return Err(validation("wrong observation rule"));
    }
    let map = obligations::rows(
        p,
        &[(id.to_owned(), BTreeSet::from([call.clone()]))]
            .into_iter()
            .collect(),
    )?;
    let (key, value) = map
        .first_key_value()
        .ok_or_else(|| validation("missing traversal obligation"))?;
    if p.tables["verification_obligations"].get(key) != Some(value) {
        return Err(validation("stale traversal obligation"));
    }
    let provider = guarantee(p, &call.required_contract_hash)?;
    job["iterator_providers"] = json!([{"implementation_hash":call.callee_impl_hash,"contract_hash":call.required_contract_hash,"rule_hash":provider["rule_hash"]}]);
    match mode {
        ast::Mode::Position { iterator, element } => {
            job["observation_call"] =
                json!({"profile":mode.operation(),"type_argument":element,"obligation_hash":key});
            job["conditions"] = json!(conditions(iterator));
        }
        ast::Mode::Zip { .. } => {
            job["zip_call"] = json!({"profile":mode.operation(),"type_arguments":mode.arguments(),"obligation_hash":key});
            job["conditions"] = json!(ZIP_CONDITIONS);
        }
    }
    Ok(())
}

#[test]
#[ignore = "requires Z3"]
fn transport_countermodels() {
    use super::z3_solver::{Outcome, Solver};
    use std::time::{Duration, Instant};
    let mut solver = Solver::spawn().unwrap();
    let mut verify = |q: &str| {
        solver
            .check(q, &[], false, Instant::now() + Duration::from_secs(5))
            .unwrap()
    };
    for iterator in [true, false] {
        let query = conditions(iterator);
        assert!(matches!(verify(&query), Outcome::Unsat(_)));
        for (a, b) in [
            ("(+ prefix (ite hit 1 0))", "(+ prefix (ite hit 2 0))"),
            ("(ite hit prefix (- 1))", "(ite hit (+ prefix 1) (- 1))"),
            (
                "(define-fun observations () Int (+ prefix 1))",
                "(define-fun observations () Int calls)",
            ),
            (
                "(define-fun observations () Int calls)",
                "(define-fun observations () Int (+ calls 1))",
            ),
        ] {
            if query.contains(a) {
                assert!(
                    matches!(verify(&query.replace(a, b)), Outcome::Sat(_)),
                    "{a}"
                );
            }
        }
    }
}

#[test]
fn traversal_requires_matching_provider_and_application() {
    let pin = json!({"implementation_hash":"search","contract_hash":"first","rule_hash":"rule"});
    let jobs = vec![
        json!({"implementation_hash":"caller","kind":"body_conformance","status":"VERIFIED","iterator_providers":[pin],"observation_call":{"profile":"slice_position"}}),
    ];
    require_exact_provider(pin, jobs);
}

#[cfg(test)]
fn require_exact_provider(pin: Value, mut jobs: Vec<Value>) {
    for kind in ["body_conformance", "call_refinement"] {
        let mut j = pin.clone();
        j["kind"] = json!(kind);
        j["status"] = json!("VERIFIED");
        j["caller_impl_hash"] = jobs[0]["implementation_hash"].clone();
        jobs.push(j);
    }
    super::iterator_chain::reconcile(&mut jobs);
    assert_eq!(jobs[0]["status"], "VERIFIED");
    for (index, key) in [
        (1, "status"),
        (1, "implementation_hash"),
        (1, "rule_hash"),
        (2, "contract_hash"),
        (2, "caller_impl_hash"),
        (2, "status"),
    ] {
        let mut altered = jobs.clone();
        altered[index][key] = json!("unrelated");
        super::iterator_chain::reconcile(&mut altered);
        assert_eq!(altered[0]["status"], "UNKNOWN");
    }
}

#[test]
#[ignore = "requires Z3"]
fn zip_transfer_countermodels() {
    use super::z3_solver::{Outcome, Solver};
    use std::time::{Duration, Instant};
    let mut solver = Solver::spawn().unwrap();
    let mut verify = |q: &str| {
        solver
            .check(q, &[], false, Instant::now() + Duration::from_secs(5))
            .unwrap()
    };
    assert!(matches!(verify(ZIP_CONDITIONS), Outcome::Unsat(_)));
    for (old, new) in [
        ("(+ rights (bit l))", "(+ rights 1)"),
        ("(+ rights (bit l))", "(+ rights (* 2 (bit l)))"),
        ("(+ drops (bit discarded))", "drops"),
        ("(+ pairs (bit paired))", "(+ pairs (bit l))"),
    ] {
        assert!(
            matches!(verify(&ZIP_CONDITIONS.replace(old, new)), Outcome::Sat(_)),
            "{old}"
        );
    }
}

#[test]
fn zip_requires_caller_specific_refinement() {
    let pin = json!({"implementation_hash":"zip","contract_hash":"pairs","rule_hash":"rule"});
    let jobs = vec![
        json!({"implementation_hash":"left_owned","kind":"public_refinement","status":"VERIFIED","iterator_providers":[pin],"zip_call":{"profile":"zip"}}),
    ];
    require_exact_provider(pin, jobs);
}
