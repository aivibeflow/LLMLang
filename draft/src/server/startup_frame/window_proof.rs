//! Check arithmetic for the exact ordered frame header and subframe guards.

use super::{hash, validation, Result, RECEIVE_CAPACITY};
use crate::linear_certificate::{implies, Inequality};
use serde_json::{json, Value};

/// Tie the frame-window proof to the matched source and the replayed receive bound.
pub(super) fn check(source_hash: &Value, receive: &Value) -> Result<Value> {
    let exact_hash = |value: &Value| -> Result<String> {
        let digest = value
            .as_str()
            .ok_or_else(|| validation("missing compiler frame window premise"))?;
        llmlang_spg::check_hash(digest).map_err(validation)?;
        Ok(digest.to_owned())
    };
    if receive["status"] != "CHECKED_CONDITIONAL" || receive["capacity"] != RECEIVE_CAPACITY {
        return Err(validation(
            "compiler frame windows require the replayed receive capacity",
        ));
    }
    let source_hash = exact_hash(source_hash)?;
    let receive_query_hash = exact_hash(&receive["query_hash"])?;
    let mut evidence = json!({
        "status": "CHECKED_CONDITIONAL",
        "source_hash": source_hash,
        "receive_query_hash": receive_query_hash,
        "arithmetic": check_arithmetic()?,
    });
    evidence["query_hash"] = json!(hash(&("llmlang-frame-window-bounds/v1", &evidence))?);
    Ok(evidence)
}

/// Replay the length inequalities for both views. The matched source guard checks
/// `end <= used` before it evaluates `used - end`.
fn check_arithmetic() -> Result<Value> {
    const HEADER: i128 = 5;
    const RECORD_MIN: i128 = 9;
    let bound = |coefficients, upper| Inequality {
        coefficients,
        upper,
    };
    let checks = [
        (
            "dispatch_tag_reads",
            vec![bound([-1, 0, 0], -3)],
            vec![0],
            bound([-1, 0, 0], -3),
        ),
        (
            "encoded_length_reads",
            vec![bound([-1, 0, 0], -HEADER)],
            vec![0],
            bound([-1, 0, 0], -HEADER),
        ),
        (
            "helper_tag_and_arity",
            vec![bound([0, -1, 0], -HEADER - RECORD_MIN)],
            vec![0],
            bound([0, -1, 0], -HEADER - 4),
        ),
        (
            "caller_tag",
            vec![bound([-1, 1, 0], -RECORD_MIN)],
            vec![0],
            bound([-1, 1, 0], -3),
        ),
        (
            "two_minimum_records",
            vec![
                bound([0, -1, 0], -HEADER - RECORD_MIN),
                bound([-1, 1, 0], -RECORD_MIN),
            ],
            vec![0, 1],
            bound([-1, 0, 0], -HEADER - 2 * RECORD_MIN),
        ),
        (
            "window_end_within_receive",
            vec![
                bound([1, 0, 0], i128::from(RECEIVE_CAPACITY)),
                bound([-1, 1, 0], 0),
            ],
            vec![0, 1],
            bound([0, 1, 0], i128::from(RECEIVE_CAPACITY)),
        ),
    ];
    if !checks
        .iter()
        .all(|(_, premises, terms, goal)| implies(premises, terms, *goal))
    {
        return Err(validation(
            "invalid compiler frame window arithmetic certificate",
        ));
    }
    // Both bytes are widened to USize before multiplying or adding in the matched expression.
    let byte_max = u64::from(u8::MAX);
    let encoded_max = byte_max * 256 + byte_max;
    let end_max = 5_u64 + encoded_max;
    Ok(json!({
        "variables": ["used", "end", "unused"],
        "certificates": checks,
        "encoded_u16_max": encoded_max,
        "end_before_guards_max": end_max,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checked_windows_match_independent_slice_bounds() {
        let arithmetic = check_arithmetic().unwrap();
        let mut max_end = 0;
        let bytes = vec![0; RECEIVE_CAPACITY as usize];
        for length in 0..=usize::from(u16::MAX) {
            let [hi, lo] = (length as u16).to_be_bytes();
            let end = 5 + usize::from(hi) * 256 + usize::from(lo);
            assert_eq!(end, 5 + length);
            max_end = max_end.max(end);
            for used in [0, end, end + 8, end + 9, bytes.len()] {
                let expected = bytes.get(..used).is_some_and(|view| {
                    view.get(5..end).is_some_and(|helper| helper.len() >= 9)
                        && view.get(end..).is_some_and(|caller| caller.len() >= 9)
                });
                let guarded =
                    used >= 5 && used <= bytes.len() && end >= 14 && end <= used && used - end >= 9;
                assert_eq!(guarded, expected);
            }
        }
        assert_eq!(arithmetic["end_before_guards_max"], max_end);
        assert!(implies(
            &[Inequality {
                coefficients: [-1, 1, 0],
                upper: -9
            }],
            &[0],
            Inequality {
                coefficients: [-1, 1, 0],
                upper: -3
            }
        ));
        assert!(!implies(
            &[Inequality {
                coefficients: [-1, 1, 0],
                upper: -2
            }],
            &[0],
            Inequality {
                coefficients: [-1, 1, 0],
                upper: -3
            }
        ));
    }

    #[test]
    fn exact_source_and_receive_scope_are_bound() {
        let source = json!("ab".repeat(32));
        let mut receive = json!({"status": "CHECKED_CONDITIONAL", "capacity": RECEIVE_CAPACITY,
                                 "query_hash": "cd".repeat(32)});
        let checked = check(&source, &receive).unwrap();
        assert_eq!(checked["receive_query_hash"], receive["query_hash"]);
        assert_ne!(
            checked["query_hash"],
            check(&json!("ff".repeat(32)), &receive).unwrap()["query_hash"]
        );
        receive["query_hash"] = json!("ee".repeat(32));
        assert_ne!(
            checked["query_hash"],
            check(&source, &receive).unwrap()["query_hash"]
        );
        receive["capacity"] = json!(RECEIVE_CAPACITY - 1);
        assert!(check(&source, &receive).is_err());
        assert!(check(&source, &Value::Null).is_err());
    }
}
