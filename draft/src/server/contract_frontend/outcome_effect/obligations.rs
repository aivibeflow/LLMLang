//! ADR-091 test-only. Mathematical counterexample queries for the initialized
//! exclusive slice. A source trace remains conditional on valid entry access.
use super::*;
use crate::sequence_proof::outcome_trace::{trace, Trace};
use crate::{
    byte_update,
    sequence_proof::failed_requirements,
    z3_solver::{Outcome as Answer, Solver},
};
use std::time::{Duration, Instant};

// Same 64-bit entry model and exit relation as sequence_proof's byte update.
// A free index witnesses an interval or frame violation. The scalar outcome
// is fixed before considering any guard, so effects cannot remove an exit.
const APPEND: &str = r#"
(define-fun max_usize () Int 18446744073709551615)
(declare-const len Int)
(declare-const cursor Int)
(declare-const byte Int)
(declare-const storage (Array Int Int))
(declare-const index Int)
(assert (and (<= 0 len max_usize) (<= 0 cursor max_usize) (<= 0 byte 255)))
(assert (=> (and (<= 0 index) (< index len)) (<= 0 (select storage index) 255)))
(define-fun next () Int (ite (< cursor len) (+ cursor 1) cursor))
(define-fun after () (Array Int Int) (ite (< cursor len) (store storage cursor byte) storage))
"#;

// Only emit fixed SMT symbols and parsed decimal literals.
fn lower(term: &Term) -> Check<String> {
    Ok(match term {
        Term::Bool(b) => b.to_string(),
        Term::Int(n) => n.clone(),
        Term::Variable(name, _, _) => match name.as_str() {
            "prefix" => "cursor",
            "result" => "next",
            "byte" => "byte",
            _ => return Err(Unsupported),
        }
        .into(),
        Term::EntryLength(name, _) if name == "dst" => "len".into(),
        Term::Apply(op, _, args, _) => {
            let op = match *op {
                "==" => "=",
                "!=" => "distinct",
                "negate" => "-",
                "+" | "-" | "<" | "<=" | ">" | ">=" | "and" | "or" | "not" => *op,
                _ => return Err(Unsupported),
            };
            let terms = args.iter().map(lower).collect::<Check<Vec<_>>>()?;
            format!("({op} {})", terms.join(" "))
        }
        _ => return Err(Unsupported),
    })
}

fn obligations(signature: &Value, rule: &Value, blocks: &[Block]) -> Check<String> {
    with_trace(signature, rule, blocks, None)
}

fn with_trace(signature: &Value, rule: &Value, blocks: &[Block], event: Option<&Trace>) -> Check<String> {
    let (expected, predicate) = append_declaration();
    if signature != &expected
        || rule != &predicate
        || !byte_update::covers(signature)
        || !byte_update::matches_rule(signature, rule)
        || blocks.is_empty()
    {
        return Err(Unsupported);
    }
    let scope = Scope::from_signature(signature)?;
    let mut symbols = scope.entries.clone();
    symbols.bind_result(scope.result.ok_or(Unsupported)?);
    let mut guards = Vec::<String>::new();
    let mut failures = Vec::new();
    for Block(outcome, condition, clauses) in blocks {
        if !matches!(outcome, Success) || clauses.iter().any(|c| matches!(c, Owner(..))) {
            return Err(Unsupported);
        }
        let guard = lower(&scope.expression(&symbols, condition, Sort::Bool)?)?;
        let mut claims = vec![format!("(not (or false {}))", guards.join(" "))];
        let mut writes = Vec::new();
        let mut initialized = Vec::new();
        for (kind, name, lo, hi) in scope.checked_clauses(&symbols, clauses)?.regions {
            if name != "dst" {
                return Err(Unsupported);
            }
            let (lo, hi) = (lower(&lo)?, lower(&hi)?);
            claims.push(format!("(<= 0 {lo} {hi} len)"));
            let member = format!("(and (<= {lo} index) (< index {hi}))");
            match kind {
                Reads => {} // entry bytes are already initialized
                Writes => writes.push(member),
                Initializes => initialized.push(member),
            }
        }
        let writable = format!("(or false {})", writes.join(" "));
        if let Some(event) = event {
            // Check the observed store even if it reproduces the old byte.
            claims.push(format!(
                "(=> (and {} (= index {})) {writable})",
                event.write_guard, event.write_index
            ));
        }
        claims.push(format!("(=> (or false {}) {writable})", initialized.join(" ")));
        claims.push(format!("(=> (and (<= 0 index) (< index len) (not {writable})) (= (select after index) (select storage index)))"));
        failures.push(failed_requirements(vec![guard.clone()], &claims).map_err(|_| Unsupported)?);
        guards.push(guard);
    }
    failures
        .push(failed_requirements(vec![], &[format!("(or {})", guards.join(" "))]).map_err(|_| Unsupported)?);
    if let Some(event) = event {
        failures.extend(event.access_failures.iter().cloned());
    }
    Ok(format!(
        "{APPEND}(declare-const base Int)\n(assert (or {}))",
        failures.join(" ")
    ))
}

#[test]
fn append_outcome_counterexamples() {
    let (sig, rule) = append_declaration();
    let mut solver = Solver::spawn().unwrap();
    let mut counterexample = |first: &str, second: &str, effects: &[Clause]| {
        let query = obligations(
            &sig,
            &rule,
            &[Block(Success, first, effects), Block(Success, second, &[])],
        )
        .unwrap();
        match solver
            .check_record_result(&query, &[], Instant::now() + Duration::from_secs(5))
            .unwrap()
        {
            Answer::Sat(_) => true,
            Answer::Unsat(_) => false,
            Answer::Unknown(reason) => panic!("unresolved obligations: {reason}"),
        }
    };
    let room = "prefix < len(dst)";
    let full = "prefix >= len(dst)";
    let write = Region(Writes, "dst", "prefix", "prefix + 1");
    let init = Region(Initializes, "dst", "prefix", "result");
    assert!(!counterexample(
        room,
        full,
        &[write, Region(Initializes, "dst", "prefix", "prefix + 1")]
    ));
    assert!(!counterexample(room, full, &[write, init]));
    // The continuation is empty even at the largest possible prefix.
    assert!(!counterexample(
        "result != prefix",
        "result == prefix",
        &[write, init]
    ));
    assert!(counterexample(room, "prefix > len(dst)", &[write, init])); // gap
                                                                        // At equality both branches have empty valid footprints. Only overlap fails.
    assert!(counterexample(
        "prefix <= len(dst)",
        full,
        &[Region(Writes, "dst", "prefix", "result")]
    ));
    assert!(counterexample(
        room,
        full,
        &[Region(Writes, "dst", "prefix", "prefix + 2")]
    )); // bounds
    assert!(counterexample(
        room,
        full,
        &[write, Region(Initializes, "dst", "0", "result")]
    )); // subset
    assert!(counterexample(room, full, &[])); // frame
}

#[test]
fn unresolved_append_context_has_no_query() {
    let (mut sig, mut rule) = append_declaration();
    let blocks = [Block(Success, "True", &[])];
    assert_eq!(
        obligations(
            &sig,
            &rule,
            &[Block(Success, "True", &[Owner(Consume, &["byte"])])]
        ),
        Err(Unsupported)
    );
    assert_eq!(
        obligations(&sig, &rule, &[Block(Success, "quotient(prefix, 2) == 0", &[])]),
        Err(Unsupported)
    );
    rule["predicate"] = json!("append_initialized_byte(dst, byte, prefix)");
    assert_eq!(obligations(&sig, &rule, &blocks), Err(Unsupported));
    sig["parameters"][0]["type"] = json!("&[U8]");
    assert_eq!(
        obligations(&sig, &append_declaration().1, &blocks),
        Err(Unsupported)
    );
}

// The two queries belong to the same checked source. Neither can stand in
// for the other: the first establishes the exit relation used by the second.
fn source_queries(signature: &Value, rule: &Value, source: &str, blocks: &[Block]) -> Check<[String; 2]> {
    let observed = trace(&manifest(), signature, rule, source).map_err(|_| Unsupported)?;
    let effects = with_trace(signature, rule, blocks, Some(&observed))?;
    Ok([observed.body_query, effects])
}

#[test]
fn actual_append_source_accesses() {
    let (mut sig, rule, source) = crate::sequence_proof::outcome_trace::stdlib_byte("stdlib.append_byte");
    let effects = [
        Region(Writes, "dst", "prefix", "prefix+1"),
        Region(Initializes, "dst", "prefix", "prefix+1"),
    ];
    let blocks = [
        Block(Success, "prefix < len(dst)", &effects),
        Block(Success, "prefix >= len(dst)", &[]),
    ];
    let queries = source_queries(&sig, &rule, source, &blocks).unwrap();
    let mut solver = Solver::spawn().unwrap();
    for query in queries {
        assert!(matches!(
            solver
                .check_record_result(&query, &[], Instant::now() + Duration::from_secs(5))
                .unwrap(),
            Answer::Unsat(_)
        ));
    }
    // A forbidden store is observable even when it writes the same byte.
    let empty = [Block(Success, "True", &[])];
    let frame_only = obligations(&sig, &rule, &empty).unwrap();
    let [_, traced] = source_queries(&sig, &rule, source, &empty).unwrap();
    for (query, expect_store) in [(frame_only, false), (traced, true)] {
        let same = format!("{query}\n(assert (and (< cursor len) (= (select storage cursor) byte)))");
        match solver
            .check_record_result(&same, &[], Instant::now() + Duration::from_secs(5))
            .unwrap()
        {
            Answer::Sat(_) => assert!(expect_store),
            Answer::Unsat(_) => assert!(!expect_store),
            Answer::Unknown(reason) => panic!("unresolved access: {reason}"),
        }
    }
    for mutation in [
        "dst[prefix + 1] = byte;",
        "dst[0] = byte; dst[prefix] = byte;",
        "dst[prefix] = dst[0];",
    ] {
        let changed = source.replace("dst[prefix] = byte;", mutation);
        assert_ne!(changed, source);
        assert_eq!(source_queries(&sig, &rule, &changed, &blocks), Err(Unsupported));
    }
    sig["parameters"][0]["type"] = json!("&[U8]");
    assert_eq!(source_queries(&sig, &rule, source, &blocks), Err(Unsupported));
}

// The original writer is pinned to its one-rule contract. Check additional
// footprint requirements on that same observed body without reinterpreting
// the pin as a contract containing the proposed blocks.
#[test]
fn append_effect_is_independent_of_the_pinned_value_and_owner_queries() {
    let (sig, rule, source) = crate::sequence_proof::outcome_trace::stdlib_byte("stdlib.append_byte");
    let m = manifest();
    let writer = trace(&m, &sig, &rule, source).unwrap();
    let typed = llmlang_spg::FunctionSignature { typed: sig.clone() };
    let mut solver = Solver::spawn().unwrap();
    let mut counterexample = |query: &str| {
        match solver.check_record_result(query, &[], Instant::now() + Duration::from_secs(5)).unwrap() {
            Answer::Unsat(_) => false,
            Answer::Sat(_) => true,
            Answer::Unknown(reason) => panic!("unresolved query: {reason}"),
        }
    };

    // All three are necessary. None checks the additional effect contract.
    let [body, access, returned] =
        crate::owned_byte_update::append_caller_queries(&m, &writer).unwrap();
    assert!(!counterexample(&body));
    assert!(!counterexample(&access));
    let effects = [
        Region(Writes, "dst", "prefix", "prefix + 1"),
        Region(Initializes, "dst", "prefix", "prefix + 1"),
    ];
    let room = || Block(Success, "prefix < len(dst)", &effects);
    let full = || Block(Success, "prefix >= len(dst)", &[]);
    let inspect_and_generate = |blocks: &[Block]| {
        // Require structural validation before emitting the trace query.
        let Inspection::Unsupported { canonical_rules } = inspect_signature(&typed, &[], blocks)
            .map_err(|e| match e.code {
                "UnsupportedProfile" => Unsupported,
                "ValidationFailed" => Invalid,
                _ => panic!("unexpected inspection error: {e}"),
            })?;
        assert_eq!(canonical_rules.len(), blocks.len());
        with_trace(&sig, &rule, blocks, Some(&writer))
    };

    let complete = inspect_and_generate(&[room(), full()]).unwrap();
    assert!(!counterexample(&complete));
    assert!(!counterexample(&returned));

    // Keep all three earlier queries and their direct call fixed. At equality
    // the missing return case violates coverage even without a memory access.
    let gap = inspect_and_generate(&[room(), Block(Success, "prefix > len(dst)", &[])]).unwrap();
    assert!(counterexample(&format!("{gap}\n(assert (= cursor len max_usize))")));
    // A full loan authorizes access but does not widen the declared frame.
    let empty = inspect_and_generate(&[Block(Success, "True", &[])]).unwrap();
    assert!(counterexample(&format!(
        "{empty}\n(assert (and (= cursor 0) (= len 1) (= (select storage 0) byte)))"
    )));
    assert_eq!(inspect_and_generate(&[]), Err(Invalid));
    assert_eq!(inspect_and_generate(&[room(), room(), full()]), Err(Invalid));
    assert_eq!(inspect_and_generate(&[Block(Success, "prefix", &[])]), Err(Invalid));
    assert_eq!(
        inspect_and_generate(&[Block(Success, "True", &[Owner(Consume, &["byte"])])]),
        Err(Unsupported)
    );
    assert_eq!(
        inspect_and_generate(&[Block(Success, "quotient(prefix, 2) == 0", &[])]),
        Err(Unsupported)
    );
}
