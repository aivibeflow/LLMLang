//! Checked concrete transfer of generic vector guarantees at exact direct pins.
use super::{
    changes,
    iterator_chain::{check_forwarding, guarantee, parameter},
    native,
    obligations::{self, ResolvedCall},
    unified_source, validation, Package, Result,
};
use ast::Form::*;
use llmlang_spg::named_function_text::vector_call as ast;
use quote::ToTokens;
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub(super) fn covers(row: &Value) -> bool {
    row["canonical_body"]["body"]["kind"] == ast::KIND
}

fn edges(body: &Value) -> Result<(ast::Mode, Vec<ResolvedCall>)> {
    let (m, pins) = ast::decode(body).map_err(validation)?;
    Ok((
        m,
        pins.into_iter()
            .map(|p| ResolvedCall {
                callee_impl_hash: p.impl_hash,
                required_contract_hash: p.required_contract_hash,
                binding: None,
            })
            .collect(),
    ))
}

pub(super) fn validate(
    p: &Package,
    signature: &Value,
    body: &Value,
    contract: &str,
    target: native::Target<'_>,
) -> Result<(ast::Mode, Vec<ResolvedCall>)> {
    changes::check_exact_function_contract(p, contract)?;
    use llmlang_spg::named_function_text::{self as text, NamedFunctionText};
    let (m, calls) = edges(body)?;
    if m.form == Indexed {
        changes::check_intrinsic_path(p, native::SLICE_LEN)?;
    }
    if target != native::LINUX_X86_64
        || !m.forwarding()
            && p.tables["contract_rules"]
                .values()
                .any(|r| r["contract_hash"] == contract)
    {
        return Err(validation(
            "expected exact forwarded or local vector contract on Linux",
        ));
    }
    for (role, edge) in m.roles().iter().zip(&calls) {
        let bad = || validation("expected exact vector body, signature, operands and rule");
        let r = p.tables["functions"]
            .get(&edge.callee_impl_hash)
            .ok_or_else(bad)?;
        let req = &edge.required_contract_hash;
        if r["impl_hash"] != edge.callee_impl_hash || r["provided_contract_hash"] != *req {
            return Err(bad());
        }
        native::check_direct_target(r)?;
        let sig = p.function_signature(r).map_err(validation)?;
        let block = syn::parse_str::<syn::Block>(r["named_text"]["text"].as_str().ok_or_else(bad)?)
            .map_err(validation)?
            .to_token_stream();
        let (named, tree) = match role {
            Push if text::vector_push_parameters(&sig.typed).is_some() => {
                unified_source::check_vector_push_contract(p, req, &sig.typed)?;
                (
                    NamedFunctionText::from_vector_push(block, &sig),
                    llmlang_spg::canonical_ast::vector_push_body(),
                )
            }
            Extend if text::vector_extend_parameters(&sig.typed).is_some() => {
                unified_source::check_vector_contract(p, req, &sig.typed, false)?;
                (
                    NamedFunctionText::from_vector_extend(block, &sig),
                    llmlang_spg::canonical_ast::vector_extend_body(),
                )
            }
            _ => return Err(bad()),
        };
        if r["canonical_body"] != tree
            || r["named_text"] != serde_json::to_value(named.map_err(validation)?)?
        {
            return Err(bad());
        }
        if m.forwarding() {
            check_forwarding(p, (signature, contract), (&sig.typed, req))?;
        }
    }
    Ok((m, calls))
}

fn checked(p: &Package, row: &Value) -> Result<(ast::Mode, Vec<ResolvedCall>)> {
    let sig = p.function_signature(row).map_err(validation)?;
    let (text, body) = ast::project(
        &sig.typed,
        row["named_text"]["text"].as_str().unwrap_or_default(),
    )
    .map_err(validation)?;
    if row["canonical_body"] != body || row["named_text"] != serde_json::to_value(text)? {
        return Err(validation("changed vector source"));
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
    Ok(json!(checked(p, row)?.1))
}
pub(super) fn argument(row: &Value, call: &ResolvedCall) -> Result<Value> {
    let (m, edges) = edges(&row["canonical_body"])?;
    if !edges.contains(call) {
        return Err(validation("unselected vector provider"));
    }
    Ok(json!([m.item]))
}
pub(super) fn forwarding(row: &Value) -> Result<bool> {
    Ok(edges(&row["canonical_body"])?.0.forwarding())
}
pub(super) fn native_type(row: &Value, index: Option<usize>) -> Result<syn::Type> {
    let (m, _) = edges(&row["canonical_body"])?;
    let t = super::sum_call::native_type(m.item)?;
    Ok(match index {
        Some(0) => syn::parse_quote!(&mut Vec<#t>),
        Some(1) if m.form == Push => t,
        Some(1) => syn::parse_quote!(&[#t]),
        Some(2) if m.form == Both => t,
        Some(2) if m.form == Indexed => syn::parse_quote!(u64),
        None if m.form == Indexed => syn::parse_quote!(bool),
        None => syn::parse_quote!(()),
        _ => return Err(validation("invalid vector caller arity")),
    })
}
fn intrinsic(p: &Package, m: ast::Mode, catalog: Option<&native::Catalog>) -> Result<()> {
    if m.form == Indexed
        && !catalog.is_some_and(|c| native::slice_len_is_intrinsic(&p.manifest.language_version, c))
    {
        return Err(validation(
            "indexed transfer requires intrinsic slice length",
        ));
    }
    Ok(())
}
pub(super) fn lower(
    p: &Package,
    row: &Value,
    catalog: Option<&native::Catalog>,
) -> Result<(syn::Block, BTreeSet<ResolvedCall>)> {
    let (m, calls) = checked(p, row)?;
    intrinsic(p, m, catalog)?;
    let t = super::sum_call::native_type(m.item)?;
    let first = native::source_symbol(&calls[0].callee_impl_hash);
    let sig = p.function_signature(row).map_err(validation)?.typed;
    let (output, input) = (parameter(&sig, 0)?, parameter(&sig, 1)?);
    let body = match m.form {
        Push | Extend => syn::parse_quote!({#first::<#t>(&mut *#output,#input)}),
        Both => {
            let value = parameter(&sig, 2)?;
            let second = native::source_symbol(&calls[1].callee_impl_hash);
            syn::parse_quote!({#first::<#t>(&mut *#output,#input);#second::<#t>(&mut *#output,#value)})
        }
        Indexed => {
            let index = parameter(&sig, 2)?;
            let length = super::primitive_contracts::sequence_length(syn::parse_quote!(#input));
            syn::parse_quote!({
                if #index < #length as u64 {
                    #first::<#t>(&mut *#output,#input[#index as usize]);
                    return true;
                }
                false
            })
        }
    };
    Ok((body, calls.into_iter().collect()))
}

// Compose the two normal-return poststates at an arbitrary output slot.
// "cloned" denotes a clone event indexed by its source position, never an
// assumption that arbitrary payloads are equal or Copy. Successful reserve
// bounds only the selected path. The miss does not even require spare space.
fn conditions(form: ast::Form) -> String {
    let extend = matches!(form, Extend | Both);
    let push = matches!(form, Push | Both);
    let indexed = form == Indexed;
    format!(
        r#"
(declare-const old Int)
(declare-const n Int)
(declare-const index Int)
(declare-const slot Int)
(declare-sort Element 0)
(declare-const value Element)
(declare-fun before (Int) Element)
(declare-fun clone_at (Int Element) Element)
(declare-fun input (Int) Element)
(define-fun cloned ((i Int)) Element (clone_at i (input i)))
(define-fun fits ((x Int)) Bool (and (<= 0 x) (<= x 18446744073709551615)))
(assert (and (fits old) (fits n) (fits index)))
(define-fun read_now () Bool (and {indexed} (< index n)))
(define-fun transfer () Bool (or {push} read_now))
(define-fun middle () Int (+ old (ite {extend} n 0)))
(define-fun after () Int (+ middle (ite transfer 1 0)))
(assert (fits after))
(define-fun intermediate () Element (ite (< slot old) (before slot) (cloned (- slot old))))
(define-fun output () Element (ite (and transfer (= slot middle)) (ite read_now (input index) value) intermediate))
(assert (not (and
 (fits middle)
 (= read_now (and {indexed} (<= 0 index) (< index n)))
 (=> (and {indexed} (>= index n)) (and (not transfer) (= after old)))
 (= (- after old) (+ (ite {extend} n 0) (ite {push} 1 (ite (and {indexed} (< index n)) 1 0))))
 (=> (and (<= 0 slot) (< slot old)) (= output (before slot)))
 (=> (and {extend} (<= old slot) (< slot (+ old n)))
   (and (< (- slot old) n) (= output (cloned (- slot old)))))
 (=> (and {push} (= slot (- after 1))) (= output value))
 (=> (and {indexed} (< index n) (= slot old)) (= output (input index))))))"#
    )
}
pub(super) fn proof(
    p: &Package,
    id: &str,
    rule: Option<&Value>,
    catalog: Option<&native::Catalog>,
    job: &mut Value,
) -> Result<()> {
    let row = &p.tables["functions"][id];
    let (m, calls) = checked(p, row)?;
    intrinsic(p, m, catalog)?;
    if rule.is_some() != m.forwarding() {
        return Err(validation("vector rule mismatch"));
    }
    if let Some(rule) = rule {
        let contract = row["provided_contract_hash"].as_str().unwrap_or_default();
        if rule != guarantee(p, contract)?
            || job["contract_hash"] != contract
            || job["rule_hash"] != rule["rule_hash"]
        {
            return Err(validation("wrong forwarded vector guarantee"));
        }
    }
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
            .ok_or_else(|| validation("missing vector edge"))?;
        if p.tables["verification_obligations"].get(k) != Some(v) {
            return Err(validation("wrong vector obligation"));
        }
        keys.push(k.clone());
        let rule = guarantee(p, &edge.required_contract_hash)?;
        providers.push(json!({"implementation_hash":edge.callee_impl_hash,"contract_hash":edge.required_contract_hash,"rule_hash":rule["rule_hash"]}));
    }
    let form = match m.form {
        Push => "push",
        Extend => "extend",
        Both => "both",
        Indexed => "indexed",
    };
    job["vector_call"] = json!({"form":form,"type_argument":m.item,"obligations":keys});
    job["vector_providers"] = json!(providers);
    job["conditions"] = json!(conditions(m.form));
    Ok(())
}
#[test]
#[ignore = "requires Z3"]
fn transfer_countermodels() {
    use super::z3_solver::{Outcome, Solver};
    use std::time::{Duration, Instant};
    let mut solver = Solver::spawn().unwrap();
    let mut solve = |script: &str| {
        solver
            .check(script, &[], false, Instant::now() + Duration::from_secs(5))
            .unwrap()
    };
    for (form, from, to) in [
        (Indexed, "(< index n)", "(<= index n)"),
        (Indexed, "(input index)", "(input 0)"),
        (Extend, "(cloned (- slot old))", "(cloned slot)"),
        (Push, "(= slot middle)", "(= slot after)"),
        (Both, "(= slot middle)", "(= slot old)"),
        (Both, "(before slot)", "value"),
    ] {
        let q = conditions(form);
        assert!(matches!(solve(&q), Outcome::Unsat(_)));
        assert!(matches!(solve(&q.replacen(from, to, 1)), Outcome::Sat(_)));
    }
}

#[test]
fn exact_body_and_each_refinement_required() {
    let providers=["extend","push"].map(|pin|json!({"implementation_hash":pin,"contract_hash":format!("{pin}_contract"),"rule_hash":format!("{pin}_rule")}));
    let mut checks = vec![
        json!({"kind":ast::KIND,"implementation_hash":"caller","status":"VERIFIED","vector_call":{"form":"both"},"vector_providers":providers}),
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
    let mut duplicate = checks.clone();
    duplicate[0]["vector_providers"][1] = checks[0]["vector_providers"][0].clone();
    super::iterator_chain::reconcile(&mut duplicate);
    assert_eq!(duplicate[0]["status"], "UNKNOWN");
    for i in 1..checks.len() {
        for key in [
            "status",
            "contract_hash",
            "rule_hash",
            "implementation_hash",
            "caller_impl_hash",
        ] {
            if key == "caller_impl_hash" && checks[i]["kind"] == "body_conformance" {
                continue;
            }
            let mut bad = checks.clone();
            bad[i][key] = json!("wrong");
            super::iterator_chain::reconcile(&mut bad);
            assert_eq!(bad[0]["status"], "UNKNOWN");
        }
    }
}
