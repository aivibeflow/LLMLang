//! Owned iterator events on a single exclusive input. Repeated calls share
//! ADR-029 compatibility but have ordered caller-local transfer evidence.
use super::unified_source::SequenceOperation;
use super::{
    changes, hash, native,
    obligations::{self, ResolvedCall},
    structural_result, unified_source, validation, Package, Result,
};
use llmlang_spg::{
    canonical_ast::DirectCall,
    named_function_text::{owned_event as ast, parametric_sum},
};
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub(super) fn covers(row: &Value) -> bool {
    row["canonical_body"]["body"]["kind"] == ast::KIND
}

// The empty consumer contract grants no choice or cleanup postcondition.
// Reproject both admitted selectors against the exact checked provider
// to identify the moved payload and the discarded independent owner.
fn preferred(p: &Package, row: &Value) -> Result<usize> {
    let sig = p.function_signature(row).map_err(validation)?;
    let bad = || validation("expected exact two-owner Option selector");
    let Some([t]) = sig.typed["type_parameters"].as_array().map(Vec::as_slice) else {
        return Err(bad());
    };
    let Some(params @ [_, _]) = sig.typed["parameters"].as_array().map(Vec::as_slice) else {
        return Err(bad());
    };
    if sig.typed["result"] != format!("Option<{}>", t.as_str().ok_or_else(bad)?)
        || params.iter().any(|v| v["type"] != sig.typed["result"])
    {
        return Err(bad());
    }
    structural_result::checked_generic_sum(p, row, &sig)?;
    for i in [0, 1] {
        let name = |j: usize| params[j]["name"].as_str().ok_or_else(bad);
        let sample = format!(
            "{{ match {} {{ Some(payload) => Some(payload), None => {} }} }}",
            name(i)?,
            name(1 - i)?
        );
        let (_, expected) = parametric_sum::project(&sig.typed, &sample).map_err(validation)?;
        if serde_json::to_value(expected)? == row["canonical_body"] {
            return Ok(i);
        }
    }
    Err(bad())
}

pub(super) fn validate(
    p: &Package,
    body: &Value,
    contract: &str,
    target: native::Target<'_>,
) -> Result<Option<usize>> {
    changes::check_exact_function_contract(p, contract)?;
    if target != native::LINUX_X86_64
        || p.tables["contract_rules"]
            .values()
            .any(|r| r["contract_hash"] == contract)
    {
        return Err(validation(
            "owned events require an empty Linux caller contract",
        ));
    }
    let calls = ast::decode(body).map_err(validation)?;
    let provider = |edge: &DirectCall| -> Result<&Value> {
        let row = p.tables["functions"]
            .get(&edge.impl_hash)
            .ok_or_else(|| validation("missing owned event provider"))?;
        native::check_direct_target(row)?;
        if row["impl_hash"] != edge.impl_hash
            || row["provided_contract_hash"] != edge.required_contract_hash
        {
            return Err(validation("wrong owned event provider contract"));
        }
        Ok(row)
    };
    // decode enforces identical next pins at both sites.
    let next = provider(&calls[0])?;
    let profile = unified_source::SequenceProfile::decode(&next["canonical_body"])
        .filter(|r| r.operation == SequenceOperation::Advance)
        .ok_or_else(|| validation("expected first_iterator_event provider"))?;
    unified_source::sequence_source(p, next, profile)?;
    if let Some(edge) = calls.get(2) {
        if edge.required_contract_hash != contract {
            return Err(validation("wrong selector requirement"));
        }
        return preferred(p, provider(edge)?).map(Some);
    }
    Ok(None)
}

fn checked(p: &Package, row: &Value) -> Result<(Vec<DirectCall>, Option<usize>)> {
    let sig = p.function_signature(row).map_err(validation)?;
    let (text, body) = ast::project(
        &sig.typed,
        row["named_text"]["text"].as_str().unwrap_or_default(),
    )
    .map_err(validation)?;
    if row["named_text"] != serde_json::to_value(text)? || row["canonical_body"] != body {
        return Err(validation("changed owned event source"));
    }
    let preference = validate(
        p,
        &body,
        row["provided_contract_hash"].as_str().unwrap_or_default(),
        llmlang_spg::target_scope(row).map_err(validation)?,
    )?;
    Ok((ast::decode(&body).map_err(validation)?, preference))
}

fn resolved(edge: &DirectCall) -> ResolvedCall {
    ResolvedCall {
        callee_impl_hash: edge.impl_hash.clone(),
        required_contract_hash: edge.required_contract_hash.clone(),
        binding: None,
    }
}
pub(super) fn references(p: &Package, row: &Value) -> Result<Value> {
    Ok(json!(checked(p, row)?
        .0
        .iter()
        .map(resolved)
        .collect::<Vec<_>>()))
}

pub(super) fn lower(p: &Package, row: &Value) -> Result<(syn::Block, BTreeSet<ResolvedCall>)> {
    let (calls, _) = checked(p, row)?;
    let sig = p.function_signature(row).map_err(validation)?;
    let receiver =
        syn::parse_str::<syn::Ident>(ast::cursor(&sig.typed).unwrap()).map_err(validation)?;
    let next = native::source_symbol(&calls[0].impl_hash);
    let pull: syn::Expr = syn::parse_quote!(#next::<Vec<u8>>(&mut *#receiver));
    let block = if let Some(edge) = calls.get(2) {
        let select = native::source_symbol(&edge.impl_hash);
        // No source local is required by the lowering. Left-to-right
        // evaluation completes the first reborrow before starting the next.
        syn::parse_quote!({ #select::<Vec<u8>>(#pull,#pull) })
    } else {
        syn::parse_quote!({ #pull })
    };
    Ok((block, calls.iter().map(resolved).collect()))
}

pub(super) fn argument(row: &Value, call: &ResolvedCall) -> Result<Value> {
    if !ast::decode(&row["canonical_body"])
        .map_err(validation)?
        .iter()
        .any(|e| resolved(e) == *call)
    {
        return Err(validation("unselected owned event call"));
    }
    Ok(json!(["ByteVec"]))
}

// Independent event tags (no fusion). Identities 1 and 2 denote distinct
// yielded ownership slots, never byte contents or allocation addresses.
fn conditions(preference: Option<usize>) -> String {
    let (chosen, choice, cleanup) = match preference {
        // No second event is observed or constrained in a one-pull body.
        None => {
            return r#"
(declare-const present Bool)
(define-fun moved () Int (ite present 1 0))
(assert (not (and (= (= moved 1) present) (= (= moved 0) (not present)))))
"#
            .into()
        }
        Some(0) => (
            "(=> yield1 (= out 1))",
            "(ite yield1 a b)",
            "(ite yield1 b 0)",
        ),
        Some(1) => (
            "(=> yield2 (= out 2))",
            "(ite yield2 b a)",
            "(ite yield2 a 0)",
        ),
        _ => unreachable!(),
    };
    format!(
        r#"
(declare-const yield1 Bool)
(declare-const yield2 Bool)
(define-fun a () Int (ite yield1 1 0))
(define-fun b () Int (ite yield2 2 0))
(define-fun out () Int {choice})
(define-fun released () Int {cleanup})
(define-fun occurrences ((owner Int)) Int
 (+ (ite (= owner out) 1 0) (ite (= owner released) 1 0)))
(assert (not (and
 {chosen}
 (= (occurrences 1) (ite yield1 1 0))
 (= (occurrences 2) (ite yield2 1 0))
 (= (= out 0) (not (or yield1 yield2)))
 (= (distinct released 0) (and yield1 yield2)))))
"#
    )
}

pub(super) fn job(p: &Package, id: &str, row: &Value) -> Result<Value> {
    let (calls, pref) = checked(p, row)?;
    let mut sites = vec![];
    for (i, edge) in calls.iter().enumerate() {
        let edges = BTreeSet::from([resolved(edge)]);
        let map = obligations::rows(p, &[(id.to_owned(), edges)].into_iter().collect())?;
        let (k, v) = map
            .first_key_value()
            .ok_or_else(|| validation("missing owned call"))?;
        if p.tables["verification_obligations"].get(k) != Some(v) {
            return Err(validation("wrong owned event obligation"));
        }
        let transition = if i < 2 {
            row["canonical_body"]["body"]["events"][i].clone()
        } else {
            row["canonical_body"]["body"]["exit"].clone()
        };
        let digest = hash(&("owned-iterator-site/v1", id, i, k, &transition))?;
        sites.push(
            json!({"ordinal":i,"obligation_hash":k,"transition":transition,"site_hash":digest}),
        );
    }
    let next = &calls[0];
    let rule = p.tables["contract_rules"]
        .values()
        .find(|r| r["contract_hash"] == next.required_contract_hash)
        .ok_or_else(|| validation("missing first-event rule"))?;
    Ok(
        json!({"kind":ast::KIND,"implementation_hash":id,"contract_hash":row["provided_contract_hash"],
        "iterator_providers":[{"implementation_hash":next.impl_hash,"contract_hash":next.required_contract_hash,"rule_hash":rule["rule_hash"]}],
        "applications":sites,"preferred_event":pref,"conditions":conditions(pref)}),
    )
}

#[test]
fn wrong_event_or_caller_cannot_supply_the_receiver_premise() {
    let requirement =
        json!({"implementation_hash":"next","contract_hash":"event","rule_hash":"one"});
    let mut checks = vec![
        json!({"kind":ast::KIND,"implementation_hash":"twice","status":"VERIFIED","iterator_providers":[requirement]}),
    ];
    for kind in ["body_conformance", "call_refinement"] {
        let mut r = requirement.clone();
        r["kind"] = json!(kind);
        r["status"] = json!("VERIFIED");
        r["caller_impl_hash"] = json!("twice");
        checks.push(r);
    }
    super::iterator_chain::reconcile(&mut checks);
    assert_eq!(checks[0]["status"], "VERIFIED");
    for (i, key) in [
        (1, "rule_hash"),
        (2, "caller_impl_hash"),
        (2, "contract_hash"),
        (1, "status"),
    ] {
        let mut stale = checks.clone();
        stale[i][key] = json!("other");
        super::iterator_chain::reconcile(&mut stale);
        assert_eq!(stale[0]["status"], "UNKNOWN");
    }
}
