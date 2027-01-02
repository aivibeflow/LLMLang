//! Three closed schemas. Match the complete original token stream before
//! reducing any array or function term. The remaining existential integer
//! counterexamples are refuted by the ordinary checked cuts.
use super::{Id, Terms};

fn tokens(s: &str) -> String {
    s.replace('(', " ( ")
        .replace(')', " ) ")
        .split_ascii_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

// P(n,A) states that for every j in [0,n), the callback index is j,
// outcome is false, and (only for an iterator) j was yielded.
fn observation(iterator: bool) -> (String, String) {
    let limit = if iterator { "max_usize" } else { "len" };
    let available = if iterator {
        "(select yielded cursor)"
    } else {
        "(< cursor len)"
    };
    let yielded = if iterator {
        "(select yielded j)"
    } else {
        "true"
    };
    let prefix = |n: &str, a: &str| {
        format!(
            "(forall ((j Int)) (=> (and (<= 0 j) (< j {n}))
        (and {yielded} (= (select {a} j) j) (not (select outcomes j)))))"
        )
    };
    let inv = |c: &str, n: &str, a: &str| {
        format!(
            "(and (<= 0 {c}) (<= {c} {limit}) (= {n} {c}) {})",
            prefix(n, a)
        )
    };
    let store = "(store indices calls cursor)";
    let old = inv("cursor", "calls", "indices");
    let step = format!("{old} {available}");
    let miss = format!("{step} (not (select outcomes calls))");
    let valid = if iterator {
        "(and (= cursor cursor) (select yielded cursor))"
    } else {
        available
    };
    let recorded =
        "(= (+ calls 1) (+ cursor 1)) (= (select (store indices calls cursor) cursor) cursor)";
    let advance = "(<= (+ cursor 1) max_usize)";
    let mut arms = vec![];
    let mut arm = |guard: &str, goal: &str| arms.push(format!("(and true {guard} (not {goal}))"));
    arm("", "(<= 0 max_usize)");
    arm("", &inv("0", "0", "indices"));
    if !iterator {
        arm(&step, "(and (<= 0 cursor) (< cursor len))");
    }
    arm(
        &format!("{step} (select outcomes calls)"),
        &format!(
            "(and (<= 0 cursor) {valid} {recorded} (select outcomes cursor) {})",
            prefix("cursor", store)
        ),
    );
    arm(&miss, "(<= 1 max_usize)");
    let next = if iterator {
        arm(&miss,&format!("(or {advance} (and (= cursor max_usize) {recorded} (not (select outcomes cursor))))"));
        format!("{miss} {advance}")
    } else {
        arm(&miss, advance);
        miss
    };
    arm(&next, &inv("(+ cursor 1)", "(+ calls 1)", store));
    arm(&next, "(> (+ cursor 1) cursor)");
    let done = if iterator {
        format!(
            "(and (= calls cursor) (not {available}) {})",
            prefix("cursor", "indices")
        )
    } else {
        format!("(and (= calls len) {})", prefix("len", "indices"))
    };
    arm(&format!("{old} (not {available})"), &done);
    let ints = "(define-fun max_usize () Int 18446744073709551615)
        (declare-const len Int) (declare-const cursor Int) (declare-const calls Int)";
    let range = "(and (<= 0 len) (<= len max_usize))";
    let original = format!(
        "{ints} (declare-const outcomes (Array Int Bool))
        (declare-const yielded (Array Int Bool)) (declare-const indices (Array Int Int))
        (assert {range}) (assert (or {}))",
        arms.join(" ")
    );

    // With calls=cursor, read-over-write gives cursor at the new slot.
    // For j<cursor all old entries survive. The new entry additionally
    // satisfies P on miss by the explicit outcome and yield guards.
    // P(0,_) is vacuous. Reduce the quantified conclusions to the
    // necessary index partition for an arbitrary counterexample j.
    let base = format!("(and (<= 0 cursor) (<= cursor {limit}) (= calls cursor))");
    let can_step = if iterator { "true" } else { available };
    let safe = if iterator { advance } else { "true" };
    let overflow = if iterator {
        "(= cursor max_usize)"
    } else {
        "false"
    };
    let end = if iterator {
        "false"
    } else {
        "(and (not (< cursor len)) (not (= calls len)))"
    };
    let reduced = format!(
        "{ints} (declare-const j Int)
        (assert (and {range} (or
          (not (and (<= 0 {limit}) (<= 1 max_usize)))
          (and (<= 0 j) (< j 0))
          (and {base} (or {end}
            (and {can_step} (or
              (not (= (+ calls 1) (+ cursor 1)))
              (and (<= 0 j) (< j cursor) (not (< j calls)))
              (not (or {advance} {overflow}))
              (and {safe} (or
                (not (and (<= 0 (+ cursor 1)) (<= (+ cursor 1) {limit}) (> (+ cursor 1) cursor)))
                (and (<= 0 j) (< j (+ calls 1)) (not (or (< j calls) (= j calls)))))))))))))"
    );
    (original, reduced)
}

fn join() -> (String, String) {
    let common = "(define-fun maximum () Int 18446744073709551615)
        (declare-const measured Int) (declare-const used Int)
        (declare-const count Int) (declare-const later Int)";
    let output = "(ite copied (segment (- index start)) (ite separated separator (before index)))";
    let original = format!("{common} (declare-const separator Int) (declare-const previous Bool)
        (declare-const index Int) (declare-fun before (Int) Int) (declare-fun segment (Int) Int)
        (define-fun width () Int (ite previous 1 0)) (define-fun start () Int (+ used width))
        (define-fun limit () Int (+ start count)) (define-fun cap () Int (+ limit later))
        (define-fun copied () Bool (and (<= start index) (< index limit)))
        (define-fun separated () Bool (and previous (= used index)))
        (define-fun actual () Int {output}) (define-fun expected () Int {output})
        (assert (and (<= 0 measured maximum) (<= 0 used) (<= 0 count) (<= 0 later) (<= 0 separator 255)))
        (assert (or (and (or (not previous) (< measured maximum))
            (<= count (- maximum (+ measured width))) (> (+ measured width count) maximum))
          (and (<= cap maximum) (not (and (=> previous (< used cap))
            (<= count (- cap start)) (= actual expected))))))");
    // Output equality is reflexive for every index. Drop unused bounds and
    // relax width to any integer, retaining width=1 in the previous case.
    let reduced = format!("{common} (declare-const width Int)
        (define-fun start () Int (+ used width))
        (define-fun cap () Int (+ (+ start count) later))
        (assert (or (and (<= count (- maximum (+ measured width))) (> (+ (+ measured width) count) maximum))
            (and (<= 0 count) (<= 0 later) (or (and (= width 1) (not (< used cap)))
                (not (<= count (- cap start)))))))");
    (original, reduced)
}

fn lower(wire: &str) -> Option<(Terms, Vec<Id>)> {
    if wire.len() > 4096
        || !(wire.starts_with("(define-fun max_usize ") || wire.starts_with("(define-fun maximum "))
        || !wire
            .bytes()
            .all(|c| c.is_ascii_graphic() || matches!(c, b' ' | b'\t' | b'\n' | b'\r'))
    {
        return None;
    }
    let (schema, reduced) = if wire.starts_with("(define-fun maximum ") {
        join()
    } else {
        observation(wire.contains("(select yielded cursor)"))
    };
    if tokens(wire) != tokens(&schema) {
        return None;
    }
    Terms::parse_mode(&reduced, true)
}

pub(super) fn issue(wire: &str) -> Option<Vec<u8>> {
    let (pool, claims) = lower(wire)?;
    super::issue(&pool, &claims)
}

pub(super) fn check(wire: &str, proof: &[u8]) -> Option<()> {
    if proof.len() > 4096 {
        return None;
    }
    let (pool, claims) = lower(wire)?;
    super::check(&pool, &claims, proof)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_grammar_and_complete_cuts() {
        let schemas = [observation(false).0, observation(true).0, join().0];
        for wire in &schemas {
            let trace = issue(wire).unwrap();
            check(wire, &trace).unwrap();
            for end in 0..trace.len() {
                assert!(check(wire, &trace[..end]).is_none());
            }
            for wrong in &schemas {
                if wire != wrong {
                    assert!(check(wrong, &trace).is_none());
                }
            }
            let mut trailing = trace.clone();
            trailing.push(0);
            assert!(check(wire, &trailing).is_none());
            assert!(check(wire, &[0; 4097]).is_none());
            for malformed in [
                wire.repeat(5),
                format!("{wire}(assert true)"),
                wire.replace(" Int)", " Real)"),
                wire[..wire.len() - 1].into(),
            ] {
                assert!(check(&malformed, &trace).is_none());
                assert!(issue(&malformed).is_none());
            }
        }
    }

    #[test]
    #[ignore = "requires independent Z3"]
    fn traversal_counterexamples() {
        use crate::z3_solver::{Outcome, Solver};
        use std::time::{Duration, Instant};
        let mut solver = Solver::spawn().unwrap();
        let mut solve = |wire: &str| {
            solver
                .check(wire, &[], false, Instant::now() + Duration::from_secs(5))
                .unwrap()
        };
        for (wire, from, to, extra) in [
            (
                observation(false).0,
                "(< cursor len) (not (and",
                "(<= cursor len) (not (and",
                "(assert (= cursor 0))(assert (= len 0))",
            ),
            (
                observation(false).0,
                "(store indices calls cursor)",
                "(store indices calls (+ cursor 1))",
                "(assert (= cursor 0))",
            ),
            (
                observation(true).0,
                "(select outcomes cursor)",
                "(not (select outcomes cursor))",
                "(assert (= cursor 0))",
            ),
            (
                observation(true).0,
                "(> (+ cursor 1) cursor)",
                "(> cursor cursor)",
                "(assert (= cursor 0))",
            ),
            (
                join().0,
                "(<= count (- maximum (+ measured width)))",
                "(<= count (- maximum measured))",
                "",
            ),
            (
                join().0,
                "(ite separated separator (before index))",
                "(ite separated 256 (before index))",
                "",
            ),
        ] {
            assert!(matches!(solve(&wire), Outcome::Unsat(_)));
            let changed = wire.replacen(from, to, 1);
            assert_ne!(wire, changed);
            assert!(issue(&changed).is_none());
            assert!(check(&changed, &issue(&wire).unwrap()).is_none());
            assert!(
                matches!(solve(&format!("{changed}\n{extra}")), Outcome::Sat(_)),
                "{from}"
            );
        }
    }
}
