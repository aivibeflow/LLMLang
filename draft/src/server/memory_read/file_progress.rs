//! Scalar consequences of the closed File candidate, also used by the
//! private staging comparison. Never discharges an external loan.
use crate::{
    hash,
    linear_certificate::{implies, Inequality},
    validation, Result,
};
use llmlang_spg::canonical_ast::{file_transfer::FileTransfer, DirectCall};
use serde_json::{json, Value};

/// Check the inclusive pointer-width bounds, positive update and false-guard completion.
pub(crate) fn geometry() -> Result<Value> {
    let max = i128::from(u64::MAX);
    let term = |coefficients, upper| Inequality {
        coefficients,
        upper,
    };
    // L = input slice length; p = current cursor; c = successful byte count.
    let length = [term([-1, 0, 0], 0), term([1, 0, 0], max)];
    let entry = [length[0], term([0, 1, 0], 0), term([0, -1, 0], 0)];
    let open = [
        length[1],
        term([0, -1, 0], 0),  // p >= 0
        term([-1, 1, 0], -1), // p < L
    ];
    let mut advance = open.to_vec();
    advance.extend([
        term([0, 0, -1], -1), // c > 0
        term([-1, 1, 1], 0),  // c <= L - p
    ]);
    let exit = [term([-1, 1, 0], 0), term([1, -1, 0], 0)];
    let goals = [
        (
            "initialize_cursor_within_length",
            entry.as_slice(),
            &[0, 1][..],
            term([-1, 1, 0], 0),
        ),
        (
            "initialize_cursor_nonnegative",
            &entry,
            &[2],
            term([0, -1, 0], 0),
        ),
        (
            "call_start_fits_usize",
            &open,
            &[0, 2],
            term([0, 1, 0], max - 1),
        ),
        ("call_extent_nonempty", &open, &[2], term([-1, 1, 0], -1)),
        (
            "call_extent_fits_usize",
            &open,
            &[0, 1],
            term([1, -1, 0], max),
        ),
        (
            "positive_step_strictly_advances",
            &advance,
            &[3],
            term([0, 0, -1], -1),
        ),
        (
            "new_cursor_nonnegative",
            &advance,
            &[1, 3],
            term([0, -1, -1], 0),
        ),
        (
            "new_cursor_within_length",
            &advance,
            &[4],
            term([-1, 1, 1], 0),
        ),
        (
            "new_cursor_fits_u64",
            &advance,
            &[0, 4],
            term([0, 1, 1], max),
        ),
        (
            "false_guard_has_no_remaining_bytes",
            &exit,
            &[1],
            term([1, -1, 0], 0),
        ),
        (
            "false_guard_has_no_overshoot",
            &exit,
            &[0],
            term([-1, 1, 0], 0),
        ),
    ];
    let mut checked = Vec::new();
    for (name, premises, steps, conclusion) in goals {
        if !implies(premises, steps, conclusion) {
            return Err(validation(format!("read_exact could not prove {name}")));
        }
        checked.push(json!({
            "name":name, "premises":premises, "steps":steps, "conclusion":conclusion,
        }));
    }
    #[cfg(test)]
    {
        assert!(!implies(&open, &[2], term([-1, 1, 0], -2)));
        assert!(!implies(&advance, &[0, 4], term([0, 1, 1], max - 1)));
        assert!(!implies(&advance, &[4], term([-1, 1, 1], -1)));
    }
    Ok(json!({"variables":["length","cursor","count"], "obligations":checked}))
}

/// Bind the loan arithmetic to the exact typed call and its closed return paths.
pub(crate) fn checked_loan(body: &Value, reader: &DirectCall) -> Result<Value> {
    let wire = &body["body"];
    if wire["reader"] != json!({"kind":"direct_call","reference":reader})
        || wire["initial_transferred"] != json!({"type":"u64","value":0})
        || wire["length"] != json!({"intrinsic":"slice::len","parameter":1,"type":"u64"})
        || wire["guard"] != "transferred_lt_length"
        || wire["operands"]
            != json!([
                {"exclusive_file_parameter":0},
                {"exclusive_suffix_parameter":1,"start":"transferred","index_type":"usize"},
            ])
        || wire["branches"]
            != json!([
                {"bytes":"advance_by_count"},
                {"eof_or_empty_request":{"cause":"UnexpectedEof","transferred":"preserve"}},
                {"interrupted":"retry_without_advance"},
                {"other_error":{"cause":"propagate","transferred":"preserve"}},
            ])
        || wire["normal_completion"] != "ok_unit"
    {
        return Err(validation(
            "read_exact loan checker requires the exact guard, operands and branches",
        ));
    }
    Ok(json!({
        "source_site":"/body/reader",
        "scope":"valid_typed_inputs_and_returning_selected_reader",
        "raw_loan_requirement":"writable_requested_range",
        "scalar_model":"the reader returns typed outcomes without altering caller scalar state",
        "machine_widths":{"u64":64,"usize":64},
        "loans":[{"parameter":0,"mode":"exclusive","duration":"selected_call"},
                 {"parameter":1,"mode":"exclusive","range":"[cursor,length)","duration":"selected_call"}],
        "loan_result":"nominal_values_contain_no_borrow",
        "guard_false":"complete_without_new_loan",
        "interrupt":"end_call_loan_then_retry_at_same_cursor",
        "typed_error":"end_call_loan_then_return",
        "arithmetic":geometry()?,
        "errno_contents":"unproved",
        "raw_all_return_footprint":"unproved",
    }))
}

/// Certify the half-open split independently of which byte contents are observed.
pub(crate) fn partition() -> Result<Value> {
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

/// p' = p follows from the checked no-update branch. Substitute length - p
/// and length - p' for the two requests. Neither a return nor a memory
/// frame is a consequence of these scalar inequalities.
fn unchanged() -> Result<Value> {
    let row = |coefficients, upper| Inequality {
        coefficients,
        upper,
    };
    let max = i128::from(u64::MAX);
    let premises = [
        row([1, 0, 0], max),
        row([0, -1, 0], 0),
        row([-1, 1, 0], -1),
        row([0, -1, 1], 0),
        row([0, 1, -1], 0),
    ];
    let goals = [
        ("next_start_nonnegative", vec![1, 4], row([0, 0, -1], 0)),
        ("next_request_positive", vec![2, 3], row([-1, 0, 1], -1)),
        ("next_request_fits", vec![0, 1, 4], row([1, 0, -1], max)),
        ("next_start_fits", vec![0, 2, 3], row([0, 0, 1], max - 1)),
        ("next_request_no_larger", vec![4], row([0, 1, -1], 0)),
        ("next_request_no_smaller", vec![3], row([0, -1, 1], 0)),
    ];
    if !goals
        .iter()
        .all(|(_, terms, goal)| implies(&premises, terms, *goal))
    {
        return Err(validation("invalid retry cursor certificate"));
    }
    Ok(json!({"variables":["length","cursor","next_cursor"],"premises":premises,"goals":goals}))
}

pub(super) fn conditional(
    body: &Value,
    reader: &DirectCall,
    transfer: &FileTransfer,
    site: &Value,
) -> Result<Value> {
    let loan = checked_loan(body, reader)?;
    let mut interrupted = transfer
        .errno
        .iter()
        .filter(|arm| arm.variant == "Interrupted" || arm.values.contains(&-4));
    if !matches!(interrupted.next(), Some(arm) if arm.values == [-4] && arm.variant == "Interrupted")
        || interrupted.next().is_some()
        || transfer.otherwise == "Interrupted"
    {
        return Err(validation("expected unique EINTR reader mapping"));
    }
    let mut report = json!({
        "status":"CONDITIONAL_SCALAR_ONLY", "site_query":site, "candidate":body,
        "reader_call":transfer.call, "interrupted_errno":-4,
        "bounds":loan["arithmetic"], "partition":partition()?, "no_update":unchanged()?,
        "scope":loan["scope"], "assumption":loan["scalar_model"],
        "all_return_confinement":"unproved","release":"unproved","isolation":"unproved",
        "errno_contents":"unproved","termination":"unproved"
    });
    report["query_hash"] = json!(hash(&("linux-read-exact-progress/v1", &report))?);
    Ok(report)
}

#[test]
fn retry_must_not_use_positive_step_or_infer_progress() -> Result<()> {
    unchanged()?;
    let term = |coefficients, upper| Inequality {
        coefficients,
        upper,
    };
    let same = [term([0, -1, 1], 0), term([0, 1, -1], 0)];
    assert!(!implies(&same, &[0], term([0, -1, 1], -1)));
    assert!(!implies(&same, &[1], term([0, 1, -1], -1)));
    // Advancing or rewinding by one loses one half of request equality.
    assert!(!implies(&[term([0, -1, 1], 1)], &[0], same[0]));
    assert!(!implies(&[term([0, 1, -1], 1)], &[0], same[1]));
    Ok(())
}
