//! Verify coverage of flat record jobs independently of the aggregate solver
//! verdict. In particular, a provider check cannot cover a caller reborrow.
use super::*;
use crate::verification_runs::state_context;
use std::collections::BTreeSet;

fn identity(row: &Value) -> Result<String> {
    crate::hash(&(
        &row["implementation_hash"],
        &row["struct_impl_hash"],
        &row["rule_kind"],
        &row["write"],
        state_context(row),
    ))
}

fn footprint(
    job: &Value,
    writes: &[Value],
    reads: &[Value],
    step: Option<usize>,
    expected: &mut Vec<String>,
    whole: Option<&str>,
) -> Result<()> {
    let boundary = if step.is_some() {
        "write"
    } else {
        "operation_exit"
    };
    for rule in job["rules"]
        .as_array()
        .ok_or_else(|| validation("missing record rules"))?
    {
        if whole.is_none() && rule["check_boundary"] != boundary {
            continue;
        }
        let index = rule["parameter_index"]
            .as_u64()
            .ok_or_else(|| validation("missing record slot"))?;
        let prefix = format!("p{index}_");
        if whole.is_none()
            && !writes.iter().any(|w| {
                w[0].as_str()
                    .is_some_and(|field| field.starts_with(&prefix))
            })
        {
            continue;
        }
        let mut row = json!({
            "kind":"structure_mutation", "implementation_hash":job["implementation_hash"],
            "rule_kind":rule["kind"], "check_boundary":whole.unwrap_or(boundary), "step":step,
            "writes":writes, "reads":reads,
        });
        if let [write] = writes {
            row["write"] = write.clone();
        }
        for key in [
            "parameter_index",
            "struct_impl_hash",
            "layout_hash",
            "type_hash",
            "contract_hash",
            "rule_hash",
        ] {
            row[key] = rule[key].clone();
        }
        if rule.get("component_path").is_some() {
            for key in [
                "component_path",
                "root_struct_impl_hash",
                "root_type_hash",
                "root_layout_hash",
            ] {
                row[key] = rule[key].clone();
            }
        }
        if let Some(call) = job.get("record_call") {
            for key in [
                "callee_impl_hash",
                "required_contract_hash",
                "argument_slots",
                "guard_value",
            ] {
                if let Some(value) = call.get(key) {
                    row[key] = value.clone();
                }
            }
        }
        expected.push(identity(&row)?);
    }
    Ok(())
}

pub(crate) fn check(jobs: &[Value], checks: &[Value]) -> Result<()> {
    let mut implementations = BTreeSet::new();
    let mut expected = Vec::new();
    for job in jobs
        .iter()
        .filter(|j| j["mutation"].get("record_fields").is_some())
    {
        implementations.insert(
            job["implementation_hash"]
                .as_str()
                .ok_or_else(|| validation("missing record owner"))?,
        );
        let mut writes = Vec::new();
        let mut reads = Vec::new();
        let steps = job["mutation"]["steps"]
            .as_array()
            .ok_or_else(|| validation("missing record steps"))?;
        if job["mutation"]["whole_value"] == true {
            let fields = job["mutation"]["record_fields"]
                .as_array()
                .ok_or_else(|| validation("missing whole value fields"))?
                .iter()
                .map(|f| json!([f["name"]]))
                .collect::<Vec<_>>();
            for phase in ["whole_input", "whole_result"] {
                footprint(job, &[], &fields, None, &mut expected, Some(phase))?;
            }
            continue;
        }
        for (index, assignment) in steps.iter().enumerate() {
            let inputs = assignment["reads"]
                .as_array()
                .ok_or_else(|| validation("missing record reads"))?;
            reads.extend_from_slice(inputs);
            if let Some(write) = assignment.get("write") {
                footprint(
                    job,
                    std::slice::from_ref(write),
                    inputs,
                    Some(index + 1),
                    &mut expected,
                    None,
                )?;
                writes.push(write.clone());
            }
        }
        footprint(job, &writes, &reads, None, &mut expected, None)?;
    }
    if implementations.is_empty() {
        return Ok(());
    }
    let mut actual = Vec::new();
    for check in checks.iter().filter(|r| {
        r["implementation_hash"]
            .as_str()
            .is_some_and(|h| implementations.contains(h))
    }) {
        if !matches!(
            check["status"].as_str(),
            Some("VERIFIED" | "UNKNOWN" | "REJECTED")
        ) {
            return Err(validation("invalid flat record verdict"));
        }
        actual.push(identity(check)?);
    }
    expected.sort_unstable();
    actual.sort_unstable();
    if actual != expected {
        return Err(validation(
            "record checks differ from selected mutation footprints",
        ));
    }
    Ok(())
}

#[test]
fn flat_checks_are_per_caller_slot_and_selection() {
    let job = json!({
        "implementation_hash":"caller", "record_call":{
            "callee_impl_hash":"selected", "required_contract_hash":"public", "argument_slots":[1,0]},
        "mutation":{"record_fields":[{"name":"p0_x","type":"I64"},{"name":"p1_x","type":"I64"}],
            "steps":[{"bind_local":"v2","reads":[["p0_x"]]},
                     {"write":["p0_x"],"reads":[["p1_x"]]}]},
        "rules":[{"kind":"invariant","check_boundary":"operation_exit","parameter_index":0,
            "struct_impl_hash":"shape","contract_hash":"contract","rule_hash":"rule",
            "type_hash":"type","layout_hash":"layout"}]
    });
    let row = json!({
        "kind":"structure_mutation","implementation_hash":"caller","status":"VERIFIED",
        "callee_impl_hash":"selected","required_contract_hash":"public","argument_slots":[1,0],
        "write":["p0_x"],"writes":[["p0_x"]],"reads":[["p0_x"],["p1_x"]],
        "rule_kind":"invariant","check_boundary":"operation_exit","parameter_index":0,
        "struct_impl_hash":"shape","contract_hash":"contract","rule_hash":"rule",
        "type_hash":"type","layout_hash":"layout"
    });
    let mut other = job.clone();
    other["implementation_hash"] = json!("other");
    let mut second = row.clone();
    second["implementation_hash"] = json!("other");
    let jobs = [job, other];
    let valid = [second, row.clone()];
    check(&jobs, &valid).unwrap();
    assert!(check(&jobs, &valid[..1]).is_err());
    assert!(check(&jobs, &[row.clone(), row]).is_err());
    for key in [
        "callee_impl_hash",
        "required_contract_hash",
        "argument_slots",
        "parameter_index",
        "struct_impl_hash",
        "contract_hash",
        "rule_hash",
        "type_hash",
        "layout_hash",
        "writes",
        "reads",
        "step",
        "guard_value",
        "status",
    ] {
        let mut stale = valid.clone();
        stale[0][key] = json!("changed");
        assert!(check(&jobs, &stale).is_err(), "{key}");
    }
}

#[test]
fn whole_record_checks_bind_both_phases_and_each_occurrence() {
    let rule = json!({
        "kind":"invariant","parameter_index":0,"struct_impl_hash":"part","contract_hash":"state",
        "type_hash":"part_type","layout_hash":"part_layout","rule_hash":"bound",
        "component_path":["left"],"root_struct_impl_hash":"pair",
        "root_type_hash":"pair_type","root_layout_hash":"pair_layout"
    });
    let job = json!({
        "implementation_hash":"caller", "record_call":{
            "callee_impl_hash":"selected", "required_contract_hash":"public", "argument_slots":[0]},
        "mutation":{"record_fields":[{"name":"p0_left.x","type":"I64"}],"steps":[],"whole_value":true},
        "rules":[rule]
    });
    let valid = ["whole_input", "whole_result"].map(|phase| {
        let mut row = rule.clone();
        row.as_object_mut().unwrap().extend(json!({
            "kind":"structure_mutation","implementation_hash":"caller","status":"VERIFIED",
            "callee_impl_hash":"selected","required_contract_hash":"public","argument_slots":[0],
            "rule_kind":"invariant","check_boundary":phase,"writes":[],"reads":[["p0_left.x"]]
        }).as_object().unwrap().clone());
        row
    });
    let jobs = [job];
    check(&jobs, &valid).unwrap();
    assert!(check(&jobs, &valid[..1]).is_err());
    for key in [
        "component_path",
        "root_struct_impl_hash",
        "root_layout_hash",
        "root_type_hash",
        "rule_hash",
        "callee_impl_hash",
        "required_contract_hash",
        "check_boundary",
    ] {
        let mut stale = valid.clone();
        stale[1][key] = json!("other");
        assert!(check(&jobs, &stale).is_err(), "{key}");
    }
}
