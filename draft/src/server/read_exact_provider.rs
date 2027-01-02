use crate::Result;
use serde_json::Value;
use crate::memory_read::file_frame::STEP;
fn obligations() -> Result<Value> {
    crate::memory_read::file_frame::obligations(&mut crate::z3_solver::Solver::spawn()?)
}

fn prefix_induction() -> Result<Value> {
    crate::memory_read::file_frame::prefix_induction(&mut crate::z3_solver::Solver::spawn()?)
}

#[test]
fn all_return_frames_require_separate_foreign_premises() -> Result<()> {
    assert_eq!(obligations()?.as_object().unwrap().len(), 18);
    Ok(())
}

// No observable mutation is needed to refute an inference of nonretention.
// In particular a model with a retained pointer and no deferred write satisfies
// the prefix rule even if every observed byte is unchanged. Also distinguish
// both allocation margins from the previously transferred prefix.
#[test]
fn unchanged_bytes_do_not_establish_foreign_release() -> Result<()> {
    use crate::z3_solver::{Outcome, Solver};
    use std::time::{Duration, Instant};
    let mut solver = Solver::spawn()?;
    for outcome in ["(> r 0)", "(= r 0)", "(= r (- 4))", "(= r (- 5))"] {
        for counterexample in [
            "(and retained (not immediate) (not deferred) (= before after later))",
            "(and (< i base) (not retained) (distinct before later))",
            "(and (>= i hi) (not retained) (distinct before later))",
        ] {
            let query =
                format!("{STEP}\n(assert (and {outcome} (not interference) {counterexample}))");
            assert!(
                matches!(
                    solver.check(&query, &[], false, Instant::now() + Duration::from_secs(5))?,
                    Outcome::Sat(_)
                ),
                "{outcome}: {counterexample}"
            );
        }
    }
    Ok(())
}

#[test]
fn accumulated_prefix_is_conditional_on_every_return() -> Result<()> {
    assert_eq!(prefix_induction()?.as_object().unwrap().len(), 12);
    Ok(())
}

// The successful frame compares adjacent observations. A failed attempt
// may change a suffix byte which is never reported, even after a later
// successful short read followed by EOF. Model both retry -> EOF and
// retry -> short -> EOF without changing the historical review queries.
#[test]
fn retry_then_eof_preserves_reported_history_only() -> Result<()> {
    use crate::z3_solver::{Outcome, Solver};
    use std::time::{Duration, Instant};
    let mut solver = Solver::spawn()?;
    for next_call in ["(= k 0)", "(> k 0)"] {
        for (goal, sat) in [
            ("(and (< i lo) (distinct before final_byte))", false),
            ("(and (>= i hi) (distinct before final_byte))", false),
            (
                "(and (>= i cut) (< i hi) (distinct before final_byte))",
                true,
            ),
            ("(distinct reported (+ p k))", false),
        ] {
            let query = format!(
                "{STEP}
(assert (and (> p 0) (= r (- 4)) (=> immediate (not outside))
             (not retained) (not interference)))
(declare-const k Int)
(assert (and {next_call} (< k (- n progress))))
(define-fun cut () Int (+ base progress k))
(declare-const next_byte (_ BitVec 8))
(assert (=> (or (< i lo) (>= i cut)) (= next_byte later)))
; EOF preserves the state at its own entry.
(define-fun final_byte () (_ BitVec 8) next_byte)
(define-fun reported () Int (+ progress k))
(assert {goal})"
            );
            let outcome =
                solver.check(&query, &[], false, Instant::now() + Duration::from_secs(5))?;
            assert!(
                matches!(
                    (outcome, sat),
                    (Outcome::Sat(_), true) | (Outcome::Unsat(_), false)
                ),
                "{next_call} {goal}"
            );
        }
    }
    Ok(())
}
