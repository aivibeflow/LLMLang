//! Replay the staged read_exact against the combined File provider graph.
//! The all-return foreign frame remains a separate, unapproved premise.
use super::*;
use std::collections::BTreeMap;

const BUILTIN: &str = "6938aa721b85c7d28a5e7a09fea7a98f5081b1408ee8bae421b02128010878dc";
const SYSCALLS: &str = "e827c23eea2c12aad0b060fb77ce0e52331ef04db0886ba8633af48b8f4dfe7d";
const COMBINED: &str = llmlang_spg::canonical_ast::ordinary_run_frame::OPEN_STDLIB;

#[test]
#[ignore = "requires LLMLANG_FILE_CATALOG from regenerate_linux_catalog.py"]
fn combined_linux_read_exact_returns() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let mut server = Server::open(&temp.path().join("state"))?;
    let bytes = restore(&mut server, "LLMLANG_FILE_CATALOG", COMBINED)?;
    check_loop(&server, bytes)
}

pub(super) fn restore(server: &mut Server, variable: &str, stdlib: &str) -> Result<Vec<u8>> {
    let root = PathBuf::from(std::env::var_os(variable).expect(variable));
    let bytes = std::fs::read(root.join("replay.json"))?;
    let report: Value = serde_json::from_slice(&bytes)?;
    assert_eq!(report["schema"], "llmlang-first-block-regeneration/v1");
    assert_eq!(report["target"], json!({"arch":"x86_64","os":"linux"}));
    for (name, version, imports) in [
        ("builtin", BUILTIN, json!({})),
        (
            "syscalls",
            SYSCALLS,
            json!({"builtin:native_package":BUILTIN}),
        ),
        (
            "stdlib",
            stdlib,
            json!({"builtin:native_package":BUILTIN,"syscalls:native_package":SYSCALLS}),
        ),
    ] {
        let expected = &report["publications"][name];
        assert_eq!(expected["version_hash"], version);
        assert_eq!(expected["imports"], imports);
        let path = root.join("packages").join(name).join("@unified");
        let mut observed = BTreeMap::new();
        for entry in std::fs::read_dir(&path)? {
            let entry = entry?;
            assert!(entry.file_type()?.is_file());
            let sha = format!("{:x}", Sha256::digest(std::fs::read(entry.path())?));
            observed.insert(entry.file_name().into_string().unwrap(), sha);
        }
        assert_eq!(json!(observed), expected["archive_files"]);
        let selected = server.call("import_package", json!({"path":path}))?;
        assert_eq!(selected["version_hash"], version);
        assert_eq!(selected["imports"], imports);
    }
    Ok(bytes)
}

// An arbitrary byte i in a live allocation. The caller lends [base+p,base+n).
// On errno, a write anywhere within that suffix remains possible. No data
// equality inside it and no absence of deferred access follows from errno.
const STEP: &str = r#"
(declare-const size Int)
(declare-const base Int)
(declare-const p Int)
(declare-const n Int)
(declare-const i Int)
(declare-const r Int)
(declare-const retained Bool)
(declare-const interference Bool)
(declare-const immediate Bool)
(declare-const deferred Bool)
(declare-const before (_ BitVec 8))
(declare-const after (_ BitVec 8))
(declare-const later (_ BitVec 8))
(assert (and (<= 0 base) (<= 0 p) (< p n) (<= (+ base n) size)
             (<= size 9223372036854775807) (<= 0 i) (< i size)))
(define-fun lo () Int (+ base p))
(define-fun hi () Int (+ base n))
(define-fun outside () Bool (or (< i lo) (>= i hi)))
(define-fun progress () Int (ite (> r 0) (+ p r) p))
(assert (and (<= (- 4095) r) (<= r (- n p))))
(assert (=> (not immediate) (= before after)))
(assert (=> deferred retained))
(assert (=> (not (or deferred interference)) (= after later)))
; Approved success frame only concerns indices in the passed suffix.
(assert (=> (and (>= r 0) (<= (+ lo r) i) (< i hi)) (= before after)))
"#;

fn obligations() -> Result<Value> {
    use crate::z3_solver::{Outcome, Solver};
    use std::time::{Duration, Instant};
    let mut solver = Solver::spawn()?;
    let mut queries = BTreeMap::new();
    for (path, condition) in [
        ("progress", "(> r 0)"),
        ("eof", "(= r 0)"),
        ("retry", "(= r (- 4))"),
        ("error", "(and (< r 0) (distinct r (- 4)))"),
    ] {
        // Model the observation just before the next call or return, before
        // any subsequent intentional caller mutation. Remove each assumption
        // separately and demand a real model of prefix corruption.
        let frame = "(=> immediate (not outside))";
        let release = "(not retained)";
        let isolation = "(not interference)";
        let prefix = "(and (<= base i) (< i lo) (distinct before later))";
        let violation = "(or (< progress p) (> progress n) (and outside (distinct before later)))";
        let mut checks = vec![
            ("frame", frame, release, isolation, violation, false),
            ("unbounded_write", "true", release, isolation, prefix, true),
            ("deferred_write", frame, "true", isolation, prefix, true),
            ("interfering_write", frame, release, "true", prefix, true),
        ];
        if matches!(path, "retry" | "error") {
            checks.push((
                "dirty_suffix",
                frame,
                release,
                isolation,
                "(and (not outside) (distinct before later) (= progress p))",
                true,
            ));
        }
        for (case, a, b, c, goal, satisfiable) in checks {
            let query = format!("{STEP}\n(assert (and {condition} {a} {b} {c} {goal}))");
            let result =
                solver.check(&query, &[], false, Instant::now() + Duration::from_secs(5))?;
            if !matches!(
                (result, satisfiable),
                (Outcome::Sat(_), true) | (Outcome::Unsat(_), false)
            ) {
                return Err(validation(format!(
                    "unexpected read_exact frame result {path}/{case}"
                )));
            }
            queries.insert(
                format!("{path}/{case}"),
                json!({"query":hash(&query)?,
                "result": if satisfiable {"sat"} else {"unsat"}}),
            );
        }
    }
    Ok(json!(queries))
}

pub(super) fn review(partition: &Value, plan: &Value) -> Result<Value> {
    let mut packet = json!({
        "status":"CONDITIONAL_ONLY_PENDING_FOREIGN_FRAME",
        "partition": partition,
        "reader":{"implementation": READ, "contract":PREFIX},
        "syscall_edge":plan["syscall_edge"],
        "primitive_edge":plan["primitive_edge"],
        "assumptions":["native_linux_x86_64","no_return_interposition"],
        "target":native::LINUX_X86_64,
        "scope":"same live allocation, original destination [base,base+n), p<n",
        "required_on_all_returns":[
            "writes confined to [base+p,base+n)",
            "no retained access or deferred work after the synchronous loan",
            "no concurrent, alias, signal or external mutation between observations"
        ],
        "errno_suffix":"unspecified",
        "checks":obligations()?,
        "conditional_prefix_induction":prefix_induction()?,
        "admission":false
    });
    packet["query_hash"] = json!(hash(&("llmlang-read-exact-outside-loan/v2", &packet))?);
    Ok(packet)
}

#[test]
fn all_return_frames_require_separate_foreign_premises() -> Result<()> {
    assert_eq!(obligations()?.as_object().unwrap().len(), 18);
    Ok(())
}

#[test]
#[ignore = "requires LLMLANG_NUMERIC_CATALOG from check_linux_arithmetic.py"]
fn numeric_linux_read_exact_returns() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let mut server = Server::open(&temp.path().join("state"))?;
    let bytes = restore(
        &mut server,
        "LLMLANG_NUMERIC_CATALOG",
        llmlang_spg::canonical_ast::ordinary_run_frame::NUMERIC_STDLIB,
    )?;
    check_loop(&server, bytes)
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

// Inductive step for an arbitrary byte in the original destination. The ghost
// history records only observed positive returns in order. At entry p=0 the
// invariant is empty. At p=n it covers the entire request. It says nothing
// about the contents of any still unreported suffix.
fn prefix_induction() -> Result<Value> {
    use crate::z3_solver::{Outcome, Solver};
    use std::time::{Duration, Instant};
    let mut solver = Solver::spawn()?;
    let mut results = BTreeMap::new();
    for (path, guard) in [
        ("progress", "(> r 0)"),
        ("eof", "(= r 0)"),
        ("retry", "(= r (- 4))"),
        ("error", "(and (< r 0) (distinct r (- 4)))"),
    ] {
        for (case, premises, goal, sat) in [
            (
                "preserve",
                "(and (=> immediate (not outside)) (not retained) (not interference))",
                "(and (< i (+ base progress)) (distinct later expected))",
                false,
            ),
            (
                "missing_frame",
                "(and (not retained) (not interference))",
                "(and (< i lo) (distinct later expected))",
                true,
            ),
            (
                "overreported_count",
                "(and (=> immediate (not outside)) (not retained) (not interference))",
                "(and (= i (+ base progress)) (distinct later expected))",
                true,
            ),
        ] {
            let query = format!(
                "{STEP}
(declare-const history (_ BitVec 8))
(declare-const unreported (_ BitVec 8))
(assert (and (<= base i) (< i hi) {guard} {premises}))
(assert (=> (< i lo) (= before history)))
(define-fun expected () (_ BitVec 8)
  (ite (< i lo) history (ite (< i (+ lo r)) after unreported)))
(assert {goal})"
            );
            let answer =
                solver.check(&query, &[], false, Instant::now() + Duration::from_secs(5))?;
            if !matches!(
                (answer, sat),
                (Outcome::Sat(_), true) | (Outcome::Unsat(_), false)
            ) {
                return Err(validation(format!(
                    "bad read_exact induction {path}/{case}"
                )));
            }
            results.insert(
                format!("{path}/{case}"),
                json!({"query":hash(&query)?,"result":if sat {"sat"} else {"unsat"}}),
            );
        }
    }
    Ok(json!(results))
}

#[test]
fn accumulated_prefix_is_conditional_on_every_return() -> Result<()> {
    assert_eq!(prefix_induction()?.as_object().unwrap().len(), 12);
    Ok(())
}

#[test]
#[ignore = "requires LLMLANG_RESIDUAL_CATALOG from check_linux_stdlib_closure.py"]
fn residual_linux_read_exact_returns() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let mut server = Server::open(&temp.path().join("state"))?;
    let bytes = restore(
        &mut server,
        "LLMLANG_RESIDUAL_CATALOG",
        "fda3e677bb767ab27d9b95501ff9e922da9f118988ad8070e31b64b6d27fa1b2",
    )?;
    check_loop(&server, bytes)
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
