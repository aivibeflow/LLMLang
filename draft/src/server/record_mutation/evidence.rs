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
        &row["declared_boundary"],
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
    early: bool,
) -> Result<()> {
    let boundary = if step.is_some() && !early {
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
        if let Some(slot) = job["mutation"]["result_slot"].as_u64() {
            if (whole == Some("whole_input")
                && Some(index) >= job["mutation"]["input_count"].as_u64())
                || (whole == Some("whole_result") && index != slot)
            {
                continue;
            }
        }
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
        if whole.is_some() {
            row["declared_boundary"] = rule["check_boundary"].clone();
        }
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
        if let Some(flow) = job.get("loan_update") {
            if whole.is_none() && !affected(rule, writes)? {
                continue;
            }
            row["loan_update"] = flow.clone();
        }
        if let Some(edge) = job.get("transfer_release") {
            row["transfer_release"] = edge.clone();
        }
        if let Some(flow) = job.get("immutable_exits") {
            row["immutable_exits"] = flow.clone();
        }
        expected.push(identity(&row)?);
    }
    Ok(())
}

// A checked prefix returns Err with the one complete owner still live.
// Each invariant row on that exit describes the same single release.
fn check_error_release(job: &Value, checks: &[Value]) -> Result<()> {
    let (Some(code), Some(selected)) = (job.get("early_error"), job.get("selected_cleanups")) else {
        return Ok(());
    };
    let Some([op]) = selected.as_array().map(Vec::as_slice) else { return Ok(()) };
    if op["component_path"] != json!([]) { return Ok(()) }
    let mut seen = [false; 2];
    for row in checks.iter().filter(|r| r["implementation_hash"] == job["implementation_hash"]) {
        let early = match row["exit"].as_str() {
            Some("early") => true,
            Some("normal") => false,
            _ => return Err(validation("missing owner exit")),
        };
        seen[early as usize] = true;
        if row.get("selected_cleanups") != Some(selected)
            || row.get("error_code") != early.then_some(code)
            || row.get("cleanup_sequence") != early.then_some(selected)
            || row["owner_exit"] != if early { "destroy" } else { "transfer" }
        {
            return Err(validation("incorrect owner release on Result exit"));
        }
    }
    if seen != [true, true] {
        return Err(validation("missing Result release evidence"));
    }
    Ok(())
}

pub(crate) fn check(jobs: &[Value], checks: &[Value]) -> Result<()> {
    for job in jobs { check_error_release(job, checks)?; }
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
        let whole = job["mutation"]["whole_value"] == true;
        if whole || job["mutation"].get("result_slot").is_some() {
            let fields = job["mutation"]["record_fields"]
                .as_array()
                .ok_or_else(|| validation("missing whole value fields"))?
                .iter()
                .map(|f| json!([f["name"]]))
                .collect::<Vec<_>>();
            let inputs = phase_reads(&job["mutation"], &fields, false)?;
            footprint(
                job,
                &[],
                &inputs,
                None,
                &mut expected,
                Some("whole_input"),
                false,
            )?;
            if whole {
                let outputs = phase_reads(&job["mutation"], &fields, true)?;
                footprint(
                    job,
                    &[],
                    &outputs,
                    None,
                    &mut expected,
                    Some("whole_result"),
                    false,
                )?;
                continue;
            }
        }
        for (index, assignment) in steps.iter().enumerate() {
            let inputs = assignment["reads"]
                .as_array()
                .ok_or_else(|| validation("missing record reads"))?;
            if assignment.get("early_return").is_some() {
                let mut path_reads = reads.clone();
                path_reads.extend_from_slice(inputs);
                footprint(
                    job,
                    &writes,
                    &path_reads,
                    Some(index + 1),
                    &mut expected,
                    None,
                    true,
                )?;
                continue;
            }
            reads.extend_from_slice(inputs);
            if let Some(write) = assignment.get("write") {
                footprint(
                    job,
                    std::slice::from_ref(write),
                    inputs,
                    Some(index + 1),
                    &mut expected,
                    None,
                    false,
                )?;
                writes.push(write.clone());
            }
        }
        if let Some(returned) = job["mutation"].get("return_reads") {
            reads.extend_from_slice(
                returned
                    .as_array()
                    .ok_or_else(|| validation("missing return reads"))?,
            );
        }
        footprint(job, &writes, &reads, None, &mut expected, None, false)?;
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
        "check_boundary":"operation_exit",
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
            "rule_kind":"invariant","declared_boundary":"operation_exit","check_boundary":phase,
            "writes":[],"reads":[["p0_left.x"]]
        }).as_object().unwrap().clone());
        row
    });
    let jobs = [job];
    check(&jobs, &valid).unwrap();
    let mut transfer = jobs.clone();
    transfer[0]["immutable_exits"] =
        json!({"owner":0,"moves":[[0,1]],"origins":[{"exit":"normal","transfer":1}]});
    assert!(check(&transfer, &valid).is_err());
    let mut moved = valid.clone();
    for row in &mut moved {
        row["immutable_exits"] = transfer[0]["immutable_exits"].clone();
    }
    check(&transfer, &moved).unwrap();
    moved[1]["immutable_exits"]["origins"][0]["transfer"] = json!(0);
    assert!(check(&transfer, &moved).is_err());
    assert!(check(&jobs, &valid[..1]).is_err());
    let mut missing = valid.clone();
    missing[0].as_object_mut().unwrap().remove("declared_boundary");
    assert!(check(&jobs, &missing).is_err());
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

#[test]
fn copies_require_each_input_and_a_distinct_result() {
    let rules = [0, 2, 3].map(|slot| {
        json!({
            "kind":"invariant", "parameter_index":slot, "struct_impl_hash":"part",
            "check_boundary":"write",
            "contract_hash":"state", "rule_hash":"bound", "type_hash":"ty","layout_hash":"layout"
        })
    });
    let jobs = [json!({
        "implementation_hash":"caller","rules":rules,
        "record_call":{"callee_impl_hash":"provider","argument_slots":[2,1,0],"required_contract_hash":"public"},
        "mutation":{"record_fields":[{"name":"p0_x"},{"name":"p2_x"},{"name":"p3_x"}],
                    "steps":[],"whole_value":true,"input_count":3,"result_slot":3}
    })];
    let valid = [0, 2, 3].map(|slot| json!({
        "implementation_hash":"caller","callee_impl_hash":"provider","required_contract_hash":"public",
        "argument_slots":[2,1,0],"parameter_index":slot,
        "kind":"structure_mutation","rule_kind":"invariant","struct_impl_hash":"part",
        "contract_hash":"state","rule_hash":"bound","type_hash":"ty","layout_hash":"layout",
        "status":"VERIFIED","writes":[],"declared_boundary":"write",
        "check_boundary":if slot==3 {"whole_result"} else {"whole_input"},
        "reads":if slot==3 {json!([["p3_x"]])} else {json!([["p0_x"],["p2_x"]])}
    }));
    check(&jobs, &valid).unwrap();
    for (index, key, value) in [
        (0, "parameter_index", json!(2)),
        (1, "argument_slots", json!([0, 1, 2])),
        (2, "parameter_index", json!(0)),
        (2, "declared_boundary", json!("operation_exit")),
        (2, "reads", json!([["p0_x"]])),
    ] {
        let mut forged = valid.clone();
        forged[index][key] = value;
        assert!(check(&jobs, &forged).is_err());
    }
}

#[test]
fn whole_child_cannot_reuse_a_sibling_receipt() {
    let rules = ["left", "right"].map(|alias| json!({
        "kind":"invariant","check_boundary":"write","parameter_index":0,"struct_impl_hash":"part","contract_hash":"state",
        "type_hash":"part_type","layout_hash":"part_layout","rule_hash":"bound",
        "component_path":[alias],"root_struct_impl_hash":"pair",
        "root_type_hash":"pair_type","root_layout_hash":"pair_layout"
    }));
    let mut job = json!({
        "implementation_hash":"project", "rules":rules,
        "mutation":{"record_fields":[{"name":"p0_left.x","type":"I64"},{"name":"p0_right.x","type":"I64"}],
            "steps":[],"whole_value":true}
    });
    let checks = [0,1,0,1].into_iter().enumerate().map(|(i, slot)| {
        let mut row = rules[slot].clone();
        row.as_object_mut().unwrap().extend(json!({
            "kind":"structure_mutation","implementation_hash":"project","status":"VERIFIED",
            "rule_kind":"invariant","declared_boundary":"write","check_boundary":if i<2 {"whole_input"} else {"whole_result"},
            "writes":[],"reads":[["p0_left.x"],["p0_right.x"]]
        }).as_object().unwrap().clone());
        row
    }).collect::<Vec<_>>();
    check(std::slice::from_ref(&job), &checks).unwrap();
    assert!(check(std::slice::from_ref(&job), &checks[1..]).is_err());
    let mut forged = checks.clone();
    forged[2]["declared_boundary"] = json!("operation_exit");
    assert!(check(std::slice::from_ref(&job), &forged).is_err());
    job["rules"][0]["component_path"] = json!(["right"]);
    assert!(check(&[job], &checks).is_err());
}

#[test]
fn branch_receipts_bind_loan_exit_and_selected_provider() {
    let job = json!({
        "implementation_hash":"caller","loan_update":{"transfer":null},
        "record_call":{"callee_impl_hash":"selected","argument_slots":[1,0],"guard_value":true},
        "mutation":{"record_fields":[{"name":"p1_other.base.id","type":"I64"}],
            "steps":[{"write":["p1_other.base.id"],"reads":[]},{"early_return":2,"reads":[]}]},
        "rules":[{"kind":"invariant","check_boundary":"operation_exit","parameter_index":1,
            "predicate":{"op":"field","path":["id"]},"component_path":["other","base"],
            "root_struct_impl_hash":"child","root_type_hash":"root","root_layout_hash":"outer",
            "struct_impl_hash":"base","contract_hash":"contract","rule_hash":"rule",
            "type_hash":"type","layout_hash":"layout"}]
    });
    let row = json!({
        "kind":"structure_mutation","implementation_hash":"caller","status":"VERIFIED",
        "loan_update":{"transfer":null},"callee_impl_hash":"selected","argument_slots":[1,0],"guard_value":true,
        "write":["p1_other.base.id"],"writes":[["p1_other.base.id"]],"reads":[],
        "rule_kind":"invariant","check_boundary":"operation_exit","parameter_index":1,
        "component_path":["other","base"],"root_struct_impl_hash":"child","root_type_hash":"root",
        "root_layout_hash":"outer","struct_impl_hash":"base","contract_hash":"contract","rule_hash":"rule",
        "type_hash":"type","layout_hash":"layout"
    });
    let jobs = [job];
    let mut rows = [row.clone(), row];
    rows[0]["step"] = json!(2);
    check(&jobs, &rows).unwrap();
    assert!(check(&jobs, &rows[1..]).is_err());
    for (key, value) in [
        ("step", json!(1)),
        ("component_path", json!(["left", "base"])),
        ("root_layout_hash", json!("stale")),
        ("guard_value", json!(false)),
        ("argument_slots", json!([0, 1])),
        ("callee_impl_hash", json!("old")),
        ("loan_update", json!({"transfer":1})),
    ] {
        let mut changed = rows.clone();
        changed[0][key] = value;
        assert!(check(&jobs, &changed).is_err(), "{key}");
    }
}

#[test]
fn single_release_tracks_both_result_exits() {
    let ops = json!([{"component_path":[],"callee_impl_hash":"selected"}]);
    let job = json!({"implementation_hash":"try","early_error":23,"selected_cleanups":ops});
    let rows = [
        json!({"implementation_hash":"try","exit":"normal","owner_exit":"transfer","selected_cleanups":ops}),
        json!({"implementation_hash":"try","exit":"early","owner_exit":"destroy","selected_cleanups":ops,
               "cleanup_sequence":ops,"error_code":23}),
    ];
    check_error_release(&job, &rows).unwrap();
    assert!(check_error_release(&job, &rows[..1]).is_err());
    for (i,key,value) in [(0,"cleanup_sequence",ops.clone()),(1,"cleanup_sequence",json!([])),
        (1,"cleanup_sequence",json!([ops[0],ops[0]])),(1,"owner_exit",json!("transfer")),
        (1,"error_code",json!(24)),(0,"selected_cleanups",json!([]))] {
        let mut wrong = rows.clone();
        wrong[i][key] = value;
        assert!(check_error_release(&job, &wrong).is_err());
    }
}
