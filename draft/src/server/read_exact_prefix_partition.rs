//! Logical region partition of the exact caller. No provider effect is inferred from it.

use super::{selected_domain, PREFIX, READ};
use crate::{
    hash,
    linear_certificate::{implies, Inequality},
    native, read_prefix, validation, Result,
};
use serde_json::{json, Value};

const PLAN_DOMAIN: &str = "llmlang-read-exact-staged-plan/v1";

/// Certify the half-open split independently of which byte contents are observed.
fn geometry() -> Result<Value> {
    let bound = |coefficients, upper| Inequality {
        coefficients,
        upper,
    };
    // Variables are [upper, cut, index]. Each range uses an inclusive start
    // and exclusive end. A gap is an index in the parent outside both parts.
    let before = bound([0, -1, 1], -1);
    let at_or_after = bound([0, 1, -1], 0);
    let cut_within_upper = bound([-1, 1, 0], 0);
    let contradiction = bound([0, 0, 0], -1);
    let split = [before, at_or_after];
    let inclusion = [before, cut_within_upper];
    let end_empty = [
        at_or_after,
        bound([-1, 0, 1], -1), // index < upper
        bound([1, -1, 0], 0),  // upper <= cut at an equal end
    ];
    let goals = [
        (
            "parts_cannot_overlap",
            split.as_slice(),
            &[0, 1][..],
            contradiction,
        ),
        // Negating the shared cut conditions swaps the same integer inequalities.
        (
            "parent_index_cannot_miss_both_parts",
            &split,
            &[1, 0],
            contradiction,
        ),
        (
            "left_part_stays_below_upper",
            &inclusion,
            &[0, 1],
            bound([-1, 0, 1], -1),
        ),
        (
            "cut_at_upper_leaves_no_right_index",
            &end_empty,
            &[0, 1, 2],
            contradiction,
        ),
    ];
    let mut checked = Vec::new();
    for (name, premises, steps, conclusion) in goals {
        if !implies(premises, steps, conclusion) {
            return Err(validation(format!(
                "read_exact partition could not prove {name}"
            )));
        }
        checked
            .push(json!({"name":name,"premises":premises,"steps":steps,"conclusion":conclusion}));
    }
    Ok(json!({"variables":["upper","cut","index"],"obligations":checked}))
}

/// Bind the logical partition to in-process staged source and selected-reader replays.
pub(super) fn check(plan: &Value, reader: &read_prefix::NativeFileTransfer) -> Result<Value> {
    let domain = selected_domain(&reader.evidence, reader.result_domain)?;
    let mut preimage = plan.clone();
    let plan_hash = preimage
        .as_object_mut()
        .and_then(|fields| fields.remove("query_hash"))
        .ok_or_else(|| validation("missing exact read_exact staging query"))?;
    let loan = &plan["exclusive_loan"];
    if plan_hash != json!(hash(&(PLAN_DOMAIN, &preimage))?)
        || plan["status"] != "CHECKED_CONDITIONAL_STAGED_CANDIDATE"
        || plan["target"] != json!(native::LINUX_X86_64)
        || plan["local_edge"] != json!({"callee_impl_hash":READ,"required_contract_hash":PREFIX,"binding":null})
        || plan["reader_source_query_hash"] != reader.evidence["query_hash"]
        || plan["reader_native_query_hash"] != reader.native["query_hash"]
        || plan["syscall_edge"] != serde_json::to_value(&reader.call)?
        || plan["primitive_edge"] != serde_json::to_value(&reader.primitive)?
        || plan["result_domain"] != serde_json::to_value(domain)?
        || loan["source_site"] != "/body/reader"
        || loan["loans"]
            != json!([
                {"parameter":0,"mode":"exclusive","duration":"selected_call"},
                {"parameter":1,"mode":"exclusive","range":"[cursor,length)","duration":"selected_call"},
            ])
        || loan["loan_result"] != "nominal_values_contain_no_borrow"
        || loan["raw_all_return_footprint"] != "unproved"
        || plan["errno_contents"] != "unproved"
        || plan["termination"] != "unproved"
    {
        return Err(validation(
            "read_exact partition evidence differs from exact staged source or reader",
        ));
    }
    let mut evidence = json!({
        "status":"CHECKED_LOGICAL_REGION_PARTITION_CONDITIONAL_READER",
        "target":native::LINUX_X86_64,
        "staged_query_hash":plan_hash,
        "reader_source_query_hash":reader.evidence["query_hash"],
        "reader_native_query_hash":reader.native["query_hash"],
        "region":{"parameter":1,"whole":"[0,L)","accumulated":"[0,p)","call_loan":"[p,L)"},
        "preserves_logical_region_identity":"same_parameter_on_entry_and_retry",
        "bounds_source":"/exclusive_loan/arithmetic",
        "partition_certificate":geometry()?,
        "return_paths":[
            {"case":"guard_false","call":false,"cursor":"p=L","this_step_writes":"none"},
            {"case":"wrapper_invalid_access","syscall":false,"cursor":"p","this_call_buffer":"unchanged"},
            {"case":"wrapper_empty_request","syscall":false,"reachable":false,"reason":"p<L implies nonempty loan"},
            {"case":"raw_positive_count","syscall":true,"cursor":"p+c","within_loan":{
                "potentially_written":"[p,p+c)","unchanged":"[p+c,L)"
            },"outside_loan":"unproved"},
            {"case":"raw_zero","syscall":true,"cursor":"p","within_loan":"unchanged","outside_loan":"unproved"},
            {"case":"raw_interrupted","syscall":true,"cursor":"p","next":"retry","within_loan":"unproved","outside_loan":"unproved"},
            {"case":"raw_other_errno","syscall":true,"cursor":"p","next":"return_cause","within_loan":"unproved","outside_loan":"unproved"},
        ],
        "nominal_outcome_ends_typed_loan":true,
        "foreign_nonretention_and_noninterference":"unproved",
        "all_return_earlier_prefix_preservation":"unproved",
        "whole_loop_prefix_contents":"unproved",
        "termination":"unproved",
        "publication_admission":"pending",
    });
    evidence["query_hash"] = json!(hash(&(
        "llmlang-read-exact-prefix-partition/v1",
        &evidence
    ))?);
    Ok(evidence)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_open_split_covers_geometry_without_claiming_contents() -> Result<()> {
        assert_eq!(geometry()?["obligations"].as_array().unwrap().len(), 4);
        let input = [0_u64, 1, 2, 11, u64::MAX - 1, u64::MAX];
        for upper in input {
            for cut in input.into_iter().filter(|&cut| cut <= upper) {
                // Test exact boundary values, without allocating a buffer of
                // the endpoint size. The witness uses independent membership.
                for index in input
                    .into_iter()
                    .chain([cut, upper])
                    .chain(cut.checked_sub(1))
                {
                    let point = u128::from(index);
                    let left = (0..u128::from(cut)).contains(&point);
                    let right = (u128::from(cut)..u128::from(upper)).contains(&point);
                    assert_ne!((left, right), (true, true));
                    assert_eq!(left || right, index < upper);
                    if cut == upper {
                        assert!(!right);
                    }
                }
            }
        }
        let before_inclusive = Inequality {
            coefficients: [0, -1, 1],
            upper: 0,
        };
        let at_or_after = Inequality {
            coefficients: [0, 1, -1],
            upper: 0,
        };
        let impossible = Inequality {
            coefficients: [0, 0, 0],
            upper: -1,
        };
        assert!(!implies(
            &[before_inclusive, at_or_after],
            &[0, 1],
            impossible
        ));
        assert!(!implies(&[at_or_after], &[0, 1], impossible));
        Ok(())
    }
}
