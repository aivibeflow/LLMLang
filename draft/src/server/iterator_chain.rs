//! Exact local direct applications of the shared cursor, first event and
//! a structurally checked, nonescaping generic sum consumer.
use super::unified_source::SequenceOperation;
use super::{
    changes, native, obligations::ResolvedCall, structural_result, unified_source, validation,
    Package, Result,
};
use llmlang_spg::{
    canonical_ast::DirectCall,
    named_function_text::{iterator_chain as ast, parametric_sum},
};
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub(super) fn covers(row: &Value) -> bool {
    row["canonical_body"]["body"]["kind"] == ast::KIND
}

pub(super) fn validate(
    p: &Package,
    body: &Value,
    contract: &str,
    target: native::Target<'_>,
) -> Result<[DirectCall; 3]> {
    changes::check_exact_function_contract(p, contract)?;
    if target != native::LINUX_X86_64
        || p.tables["contract_rules"]
            .values()
            .any(|r| r["contract_hash"] == contract)
    {
        return Err(validation(
            "scoped iterator requires an empty Linux caller contract",
        ));
    }
    let calls = ast::decode(body).map_err(validation)?;
    for (i, edge) in calls.iter().enumerate() {
        let row = p.tables["functions"]
            .get(&edge.impl_hash)
            .ok_or_else(|| validation("missing iterator chain provider"))?;
        native::check_direct_target(row)?;
        if row["impl_hash"] != edge.impl_hash
            || row["provided_contract_hash"] != edge.required_contract_hash
        {
            return Err(validation(
                "wrong direct iterator contract or implementation",
            ));
        }
        if i < 2 {
            let profile = unified_source::SequenceProfile::decode(&row["canonical_body"])
                .filter(|profile| profile.operation == [SequenceOperation::SharedCursor, SequenceOperation::Advance][i])
                .ok_or_else(|| validation("wrong iterator source or event provider"))?;
            unified_source::sequence_source(p, row, profile)?;
        } else {
            let sig = p.function_signature(row).map_err(validation)?;
            let Some(t) = sig.typed["type_parameters"][0].as_str() else {
                return Err(validation("missing consumer binder"));
            };
            if contract != edge.required_contract_hash
                // The cursor passes the borrowed element first, then the owner.
                || parametric_sum::shared_input_slot(&sig.typed) != Some(0)
                || sig.typed["result"] != format!("Option<{t}>")
            {
                return Err(validation("expected a scoped shared Option consumer"));
            }
            structural_result::checked_generic_sum(p, row, &sig)?;
        }
    }
    Ok(calls)
}

fn checked(p: &Package, row: &Value) -> Result<[DirectCall; 3]> {
    let sig = p.function_signature(row).map_err(validation)?;
    let (named, body) = ast::project(
        &sig.typed,
        row["named_text"]["text"].as_str().unwrap_or_default(),
    )
    .map_err(validation)?;
    if serde_json::to_value(named)? != row["named_text"] || body != row["canonical_body"] {
        return Err(validation("changed scoped cursor caller"));
    }
    validate(
        p,
        &body,
        row["provided_contract_hash"].as_str().unwrap_or_default(),
        llmlang_spg::target_scope(row).map_err(validation)?,
    )
}

fn resolved(edge: &DirectCall) -> ResolvedCall {
    ResolvedCall {
        callee_impl_hash: edge.impl_hash.clone(),
        required_contract_hash: edge.required_contract_hash.clone(),
        binding: None,
    }
}

pub(super) fn references(p: &Package, row: &Value) -> Result<Value> {
    Ok(json!(checked(p, row)?.each_ref().map(resolved)))
}

pub(super) fn parameter(sig: &Value, slot: usize) -> Result<syn::Ident> {
    sig["parameters"][slot]["name"]
        .as_str()
        .and_then(llmlang_spg::canonical_ast::binding_ident)
        .ok_or_else(|| validation("missing sequence argument"))
}

pub(super) fn guarantee<'a>(p: &'a Package, contract: &str) -> Result<&'a Value> {
    let mut rules = p.tables["contract_rules"]
        .values()
        .filter(|r| r["contract_hash"] == contract);
    match (rules.next(), rules.next()) {
        (Some(rule), None) if rule["kind"] == "ensures" && rule["check_boundary"].is_null() => {
            Ok(rule)
        }
        _ => Err(validation("expected one sequence postcondition")),
    }
}

/// A checked provider has exactly one operation on its two arguments.
/// Transport that operation by slot. Each side keeps its own rule hash.
pub(super) fn check_forwarding(
    p: &Package,
    caller: (&Value, &str),
    provider: (&Value, &str),
) -> Result<()> {
    fn operation<'a>(signature: &Value, rule: &'a Value) -> Option<&'a str> {
        let [first, second] = signature["parameters"].as_array()?.as_slice() else {
            return None;
        };
        let args = format!(
            "({}, {})",
            first["name"].as_str()?,
            second["name"].as_str()?
        );
        rule["predicate"].as_str()?.strip_suffix(&args)
    }
    let expected = operation(provider.0, guarantee(p, provider.1)?);
    if expected.is_none() || operation(caller.0, guarantee(p, caller.1)?) != expected {
        return Err(validation(
            "expected exact forwarded postcondition in parameter order",
        ));
    }
    Ok(())
}

pub(super) fn lower(p: &Package, row: &Value) -> Result<(syn::Block, BTreeSet<ResolvedCall>)> {
    let calls = checked(p, row)?;
    let [iter, next, consume] = calls
        .each_ref()
        .map(|e| native::source_symbol(&e.impl_hash));
    let sig = p.function_signature(row).map_err(validation)?;
    let (source, item) = (parameter(&sig.typed, 0)?, parameter(&sig.typed, 1)?);
    let t =
        super::sum_call::native_type(row["canonical_body"]["body"]["element"].as_str().unwrap())?;
    // Projection checks each use against its lexical binding.
    let block: syn::Block =
        syn::parse_str(row["named_text"]["text"].as_str().unwrap()).map_err(validation)?;
    let [syn::Stmt::Local(local), syn::Stmt::Expr(syn::Expr::Match(m), None)] =
        block.stmts.as_slice()
    else {
        return Err(validation("missing iterator scope"));
    };
    let cursor = &local.pat;
    let syn::Pat::Ident(id) = cursor else {
        return Err(validation("missing cursor"));
    };
    let cursor = &id.ident;
    let syn::Pat::TupleStruct(pat) = &m.arms[0].pat else {
        return Err(validation("missing event"));
    };
    let view = &pat.elems[0];
    Ok((
        syn::parse_quote!({
            let mut #cursor=#iter::<#t>(#source);
            match #next::<&#t>(&mut #cursor){
                Some(#view)=>#consume::<#t>(#view,#item),
                None=>#item,
            }
        }),
        calls.each_ref().map(resolved).into_iter().collect(),
    ))
}

pub(super) fn argument(row: &Value, call: &ResolvedCall) -> Result<Value> {
    let body = &row["canonical_body"];
    let calls = ast::decode(body).map_err(validation)?;
    let i = calls
        .iter()
        .position(|e| resolved(e) == *call)
        .ok_or_else(|| validation("unselected iterator call"))?;
    Ok(json!([body["body"]["type_arguments"][i]]))
}

// The source projection proves the unique use sites, no escape or
// other operations. Instantiate the two existing sequence relations on
// the fresh cursor and check both paths for every possible source length.
const CONDITIONS: &str = r#"
(declare-const len Int)
(declare-const present Bool)
(declare-const after Int)
(declare-const index Int)
(assert (and (<= 0 len) (<= len 18446744073709551615)))
; enumerates_slice at initial cursor 0, first_iterator_event exactly once
(assert (= present (distinct len 0)))
(assert (= after (ite present 1 0)))
(assert (=> present (= index 0)))
(define-fun consumed () Int (ite present 1 0))
(define-fun returned () Int (ite present 0 1))
(assert (not (and
  (<= 0 after) (<= after len)
  (=> present (and (<= 0 index) (< index len) (= (+ index 1) after)))
  (=> (not present) (and (= len 0) (= after 0)))
  (= (+ consumed returned) 1))))
"#;

pub(super) fn job(p: &Package, id: &str, row: &Value) -> Result<Value> {
    let calls = checked(p, row)?;
    let edges = BTreeSet::from(calls.each_ref().map(resolved));
    let obligations = super::obligations::rows(p, &[(id.to_owned(), edges)].into_iter().collect())?;
    if obligations.len() != 3
        || obligations
            .iter()
            .any(|(k, v)| p.tables["verification_obligations"].get(k) != Some(v))
    {
        return Err(validation("missing exact iterator application receipts"));
    }
    let mut providers = vec![];
    for edge in &calls[..2] {
        let rule = p.tables["contract_rules"]
            .values()
            .find(|r| r["contract_hash"] == edge.required_contract_hash)
            .ok_or_else(|| validation("missing iterator provider rule"))?;
        providers.push(json!({"implementation_hash":edge.impl_hash,"contract_hash":edge.required_contract_hash,"rule_hash":rule["rule_hash"]}));
    }
    Ok(
        json!({"kind":ast::KIND,"implementation_hash":id,"contract_hash":row["provided_contract_hash"],
        "iterator_providers":providers,"call_obligations":obligations.keys().collect::<Vec<_>>(),
        "shared_consumer":calls[2],"conditions":CONDITIONS}),
    )
}

pub(super) fn reconcile(checks: &mut [Value]) {
    for i in 0..checks.len() {
        let vector = checks[i].get("vector_call").is_some();
        let count = match checks[i]["kind"].as_str() {
            _ if vector => match checks[i]["vector_call"]["form"].as_str() {
                Some("both") => 2,
                Some("push" | "extend" | "indexed") => 1,
                _ => {
                    checks[i]["status"] = json!("UNKNOWN");
                    checks[i]["reason"] = json!("missing vector transfer form");
                    continue;
                }
            },
            Some(llmlang_spg::named_function_text::zip_consumer::KIND) => 2,
            Some(ast::KIND) => 2,
            Some(llmlang_spg::named_function_text::owned_event::KIND) => 1,
            _ if checks[i].get("observation_call").is_some() || checks[i].get("zip_call").is_some() => 1,
            _ => continue,
        };
        if checks[i]["status"] != "VERIFIED" {
            continue;
        }
        let field = if vector { "vector_providers" } else { "iterator_providers" };
        if !checks[i][field]
            .as_array()
            .is_some_and(|providers| {
                providers.len() == count
                    && (!vector || count == 1
                        || providers[0]["implementation_hash"] != providers[1]["implementation_hash"])
                    && providers.iter().all(|p| {
                        ["body_conformance", "call_refinement"].iter().all(|kind| {
                            checks.iter().any(|c| {
                                c["kind"] == *kind
                                    && (*kind == "body_conformance"
                                        || c["caller_impl_hash"]
                                            == checks[i]["implementation_hash"])
                                    && c["status"] == "VERIFIED"
                                    && c["implementation_hash"] == p["implementation_hash"]
                                    && c["contract_hash"] == p["contract_hash"]
                                    && c["rule_hash"] == p["rule_hash"]
                            })
                        })
                    })
            })
        {
            checks[i]["status"] = json!("UNKNOWN");
            checks[i]["reason"] = json!(if vector {
                "missing exact vector provider or caller proof"
            } else {
                "missing exact cursor or first-event body or caller proof"
            });
        }
    }
}

#[test]
fn proof_requires_both_exact_bodies_and_both_caller_refinements() {
    let providers = ["cursor", "event"].map(|id| {
        json!({
            "implementation_hash":id, "contract_hash": format!("{id}-contract"),
            "rule_hash":format!("{id}-rule")
        })
    });
    let mut rows = vec![json!({
        "kind":ast::KIND, "implementation_hash":"caller", "status":"VERIFIED",
        "iterator_providers":providers
    })];
    for provider in providers {
        for kind in ["body_conformance", "call_refinement"] {
            let mut row = provider.clone();
            row["kind"] = json!(kind);
            row["caller_impl_hash"] = json!("caller");
            row["status"] = json!("VERIFIED");
            rows.push(row);
        }
    }
    reconcile(&mut rows);
    assert_eq!(rows[0]["status"], "VERIFIED");
    for i in 1..rows.len() {
        let mut missing = rows.clone();
        missing.remove(i);
        reconcile(&mut missing);
        assert_eq!(missing[0]["status"], "UNKNOWN");
        for field in [
            "contract_hash",
            "implementation_hash",
            "rule_hash",
            "status",
            "caller_impl_hash",
        ] {
            if field == "caller_impl_hash" && rows[i]["kind"] == "body_conformance" {
                continue;
            }
            let mut stale = rows.clone();
            stale[i][field] = json!("other");
            reconcile(&mut stale);
            assert_eq!(stale[0]["status"], "UNKNOWN");
        }
    }
}
