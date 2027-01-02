//! One indivisible payload is represented by an arbitrary bit. All operations
//! on T in the reviewed writer are copies or selections, so this is a
//! pointwise equality argument, with the same selector for every bit.
use super::*;

const INPUTS: &[&str] = &[
    "old_bit",
    "new_bit",
    "busy",
    "has_value",
    "edit_value",
    "valid",
    "unwind_edit",
    "unwind_validation",
];
fn query(job: &Value) -> Result<(String, Vec<(&'static str, &'static str)>)> {
    let d = &job["protocol"]["decisions"];
    let flag = |name: &str| match d[name].as_str() {
        Some("true") => Ok("true"),
        Some("false") => Ok("false"),
        _ => Err(invalid("unknown managed control bit")),
    };
    let guard = |key: &str, a: &str, b: &str| -> Result<bool> {
        match text(&d[key])? {
            x if x == a => Ok(true),
            x if x == b => Ok(false),
            _ => Err(invalid("unknown managed control expression")),
        }
    };
    let mut s = String::new();
    for n in INPUTS {
        variable(&mut s, n.to_string(), "Bool")?;
    }
    let busy = if guard("busy", "published.editing", "!published.editing")? {
        "busy"
    } else {
        "(not busy)"
    };
    let candidate = if guard("slot", "candidate", "before")? {
        "new_bit"
    } else {
        "old_bit"
    };
    let filter = if guard("edit_filter", "!=", "==")? {
        "(not same)"
    } else {
        "same"
    };
    let rhs = if guard("short_circuit", "||", "&&")? {
        "(not filtered)"
    } else {
        "filtered"
    };
    let reject = if d["short_circuit"] == "||" {
        "(or filtered (not valid))"
    } else {
        "(and filtered (not valid))"
    };
    writeln!(s,"(define-fun initial () Bool {})
(define-fun refused () Bool {busy})
(define-fun staging () Bool (and (not refused) {}))
(define-fun same () Bool (and has_value (= edit_value {})))
(define-fun filtered () Bool {filter})
(define-fun validate () Bool (and (not refused) (not unwind_edit) {rhs}))
(define-fun interrupted () Bool (or (and (not refused) unwind_edit) (and validate unwind_validation)))
(define-fun rejected () Bool {reject})
(define-fun stored () Bool (and (not refused) (not interrupted) (not rejected)))
(define-fun published () Bool (ite stored {candidate} old_bit))
(define-fun editing_after () Bool (ite refused busy {}))
(define-fun answer () Bool (ite refused {} (ite rejected {} {})))
(define-fun eligible () Bool (and (not busy) (not unwind_edit) has_value edit_value))
(define-fun expected () Bool (and eligible (not unwind_validation) valid))",
 flag("initial")?,flag("reserve")?,flag("edit_value")?,flag("release")?,
 flag("busy_result")?,flag("rejected_result")?,flag("accepted_result")?).unwrap();
    Ok((s,vec![
 ("reservation","(and (not initial) (= refused busy) (= staging (not busy)))"),
 ("busy_refusal","(=> busy (and (not answer) (not validate) editing_after (= published old_bit)))"),
 ("validation_order","(= validate eligible)"),
 ("arithmetic_failure","(=> (not has_value) (and (not validate) (not stored) (= published old_bit)))"),
 ("edit_refusal","(=> (and has_value (not edit_value)) (and (not validate) (not stored) (= published old_bit)))"),
 ("invalid_candidate","(=> (not valid) (and (not stored) (= published old_bit)))"),
 ("publication","(and (= stored expected) (= published (ite expected new_bit old_bit)))"),
 ("normal_return","(=> (not interrupted) (= answer expected))"),
 ("unwind_discard","(=> interrupted (and (not stored) (= published old_bit) (not editing_after)))"),
 ("release","(= editing_after busy)"),
 ]))
}

pub(crate) fn bind_protocol(job: &mut Value) -> Result<()> {
    let (s, goals) = query(job)?;
    job["query_digest"] = json!(crate::hash(&(
        "managed-local-protocol/v1",
        &job["context_hash"],
        &job["protocol"],
        s,
        &goals
    ))?);
    job["properties"] = json!(goals.iter().map(|g| g.0).collect::<Vec<_>>());
    Ok(())
}

fn row(job: &Value, property: &Value) -> Value {
    json!({"kind":"managed_region_update","phase":"runtime_protocol","check_boundary":"transaction_commit",
 "implementation_hash":job["implementation_hash"],"struct_impl_hash":job["struct_impl_hash"],
 "contract_hash":job["contract_hash"],"role_mapping":job["role_mapping"],
 "protocol_context":job["context_hash"],"protocol_query":job["query_digest"],
 "property":property,"premises":job["protocol"]["premises"]})
}

pub(crate) fn verified_protocol(job: &Value, rows: &[Value]) -> bool {
    let Some(properties) = job["properties"].as_array() else {
        return false;
    };
    let replay = rows
        .first()
        .is_some_and(|r| r.get("verification_run_reuse").is_some());
    let mut ids = std::collections::BTreeSet::new();
    let mut obligations = std::collections::BTreeSet::new();
    !properties.is_empty()
        && rows.len() == properties.len()
        && properties.iter().zip(rows).all(|(p, r)| {
            let mut expected = row(job, p);
            expected["status"] = json!("VERIFIED");
            let mut supplied = r.clone();
            if let Some(fields) = supplied.as_object_mut() {
                if replay {
                    let reuse = &r["verification_run_reuse"];
                    let (Some(id), Some(obligation)) =
                        (reuse["run_id"].as_str(), reuse["obligation_hash"].as_str())
                    else {
                        return false;
                    };
                    let mut marker = json!({
                        "run_id":id, "obligation_hash":obligation, "source":"local",
                        "certificate_rechecked":false, "solver_check_avoided":true
                    });
                    if reuse["trusted"] == true {
                        marker["source"] = json!("package");
                        marker["trusted"] = json!(true);
                        if fields.remove("solver_check") != Some(json!(false)) { return false; }
                    }
                    if !ids.insert(id)
                        || !obligations.insert(obligation)
                        || *reuse != marker
                    {
                        return false;
                    }
                    fields.remove("verification_run_reuse");
                } else {
                    fields.remove("local_run_proof_key");
                }
            }
            supplied == expected
        })
}

// A successful whole-job key cannot stand in for another property's
// marker, even if the lookup finds a valid run of the same implementation.
fn property_key(key: &str, check: &Value) -> Result<String> {
    crate::hash(&("llmlang-local-region-property/v1", key, &check["property"]))
}

pub(super) fn resolve(
    job: &Value,
    solver: &mut Solver,
    deadline: Instant,
    key: Option<&str>,
    history: Option<&crate::verification_runs::History<'_>>,
) -> Result<Vec<Value>> {
    if let Some(owner) = history.filter(|h| h.policy.is_some()) {
        let mut hits = Vec::new();
        for property in list(&job["properties"])? {
            let mut check = row(job, property);
            let Some(run) = owner.trusted_state(&check, false) else { break };
            owner.accept(&mut check, run);
            hits.push(check);
        }
        if verified_protocol(job, &hits) { return Ok(hits); }
    }
    if let (Some(history), Some(key)) = (history, key) {
        let mut hits = Vec::new();
        for property in list(&job["properties"])? {
            let mut check = row(job, property);
            check["status"] = json!("VERIFIED");
            let proof_key = property_key(key, &check)?;
            let mut saw_candidate = false;
            let hit = history
                .protocol(&check)
                .any(|run| { saw_candidate = true; history.verdict_hit(&mut check, run, &proof_key) });
            crate::cache_stats::history_lookup(hit, saw_candidate, hit);
            if !hit {
                break;
            }
            hits.push(check);
        }
        if verified_protocol(job, &hits) {
            return Ok(hits);
        }
    }
    let mut rows = evaluate(job, solver, deadline)?;
    if let Some(key) = key.filter(|_| verified_protocol(job, &rows)) {
        for check in &mut rows {
            check["local_run_proof_key"] = json!(property_key(key, check)?);
        }
    }
    Ok(rows)
}

pub(super) fn evaluate(job: &Value, solver: &mut Solver, deadline: Instant) -> Result<Vec<Value>> {
    let (script, goals) = query(job)?;
    let args = INPUTS
        .iter()
        .map(|n| (n.to_string(), n.to_string()))
        .collect::<BTreeMap<_, _>>();
    goals
        .into_iter()
        .map(|(property, goal)| {
            let mut evidence = row(job, &json!(property));
            prove(
                solver,
                &script,
                goal.into(),
                &[("control", &args)],
                &mut evidence,
                deadline,
                None,
            )?;
            Ok(evidence)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_region::protocol::extract;
    const RUNTIME: &str = include_str!("../native_region_runtime.rs");

    #[test]
    fn source_mutants_have_control_witnesses_and_receipts_are_exact() -> Result<()> {
        let mut solver = Solver::spawn()?;
        let deadline = Instant::now() + BATCH_LIMIT;
        let job = |source: &str| -> Result<Value> {
            let mut j = json!({"context_hash":crate::hash(&source)?,"protocol":{"decisions":extract(source)?}});
            bind_protocol(&mut j)?;
            Ok(j)
        };
        let actual = job(RUNTIME)?;
        let rows = evaluate(&actual, &mut solver, deadline)?;
        assert!(verified_protocol(&actual, &rows));
        assert!(!verified_protocol(&actual, &rows[1..]));
        let mut swapped = rows.clone();
        swapped.swap(0, 1);
        assert!(!verified_protocol(&actual, &swapped));
        assert_ne!(
            property_key("job", &rows[0])?,
            property_key("job", &rows[1])?
        );
        let mut replay = rows.clone();
        for (i, r) in replay.iter_mut().enumerate() {
            r["verification_run_reuse"] = json!({"run_id":i.to_string(), "obligation_hash":i.to_string(),
                "source":"local", "certificate_rechecked":false,"solver_check_avoided":true});
        }
        assert!(verified_protocol(&actual, &replay));
        replay[1]["verification_run_reuse"] = replay[0]["verification_run_reuse"].clone();
        assert!(!verified_protocol(&actual, &replay));
        let mut duplicate = rows.clone();
        duplicate[2] = duplicate[0].clone();
        assert!(!verified_protocol(&actual, &duplicate));
        for (before, after, property) in [
            (
                "published.editing = false",
                "published.editing = true",
                "release",
            ),
            ("editing: false", "editing: true", "reservation"),
            (
                "if published.editing",
                "if !published.editing",
                "reservation",
            ),
            (
                "                return false;",
                "                return true;",
                "busy_refusal",
            ),
            (
                "published.editing = true",
                "published.editing = false",
                "reservation",
            ),
            ("!= Some(true)", "== Some(true)", "validation_order"),
            ("!= Some(true)", "!= Some(false)", "validation_order"),
            ("|| !(region", "&& !(region", "validation_order"),
            (
                "            return false;\n        }\n        lease",
                "            return true;\n        }\n        lease",
                "normal_return",
            ),
            (
                "lease.accepted = Some(candidate)",
                "lease.accepted = Some(before)",
                "publication",
            ),
            (
                "        true\n    }\n}",
                "        false\n    }\n}",
                "normal_return",
            ),
        ] {
            let changed = job(&RUNTIME.replacen(before, after, 1))?;
            assert_ne!(changed["query_digest"], actual["query_digest"], "{before}");
            assert!(!verified_protocol(&changed, &rows));
            let mutant = evaluate(&changed, &mut solver, deadline)?;
            assert!(
                mutant.iter().any(|r| r["property"] == property
                    && r["status"] == "REJECTED"
                    && r["control"].is_object()),
                "{before}: {mutant:?}"
            );
        }
        for (before, after) in [
            ("published.value = candidate;", "let _ = candidate;"),
            ("valid(&candidate).then_some", "true.then_some"),
            (
                "view(&version)",
                "view(&region.published.lock().unwrap().value)",
            ),
            ("(&before, &candidate)", "(&candidate, &candidate)"),
            ("self.checked_add(right)", "self.wrapping_add(right).into()"),
        ] {
            assert!(
                extract(&RUNTIME.replacen(before, after, 1)).is_err(),
                "{before}"
            );
        }
        Ok(())
    }
}
