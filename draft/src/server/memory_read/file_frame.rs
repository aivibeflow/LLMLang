//! Conditional, returning-call induction for the pinned Linux File candidate.
//! Does not admit the candidate, issue a descriptor, or establish liveness.
use crate::{
    hash, native, read_prefix, validation,
    z3_solver::{Outcome, Solver},
    Program, Result, Server, ServerError,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;

// An arbitrary byte i in a live allocation. The caller lends [base+p,base+n).
// On errno, a write anywhere within that suffix remains possible. No data
// equality inside it and no absence of deferred access follows from errno.
pub(crate) const STEP: &str = r#"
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
(assert (and (<= (- 4095) r) (<= r (- n p)) (<= r 2147479552)))
(assert (=> (not immediate) (= before after)))
(assert (=> deferred retained))
(assert (=> (not (or deferred interference)) (= after later)))
; Approved success frame only concerns indices in the passed suffix.
(assert (=> (and (>= r 0) (<= (+ lo r) i) (< i hi)) (= before after)))
"#;

pub(crate) fn obligations(solver: &mut Solver) -> Result<Value> {
    use std::time::{Duration, Instant};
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

// Inductive step for an arbitrary byte in the original destination. The ghost
// history records only observed positive returns in order. At entry p=0 the
// invariant is empty. At p=n it covers the entire request. It says nothing
// about the contents of any still unreported suffix.
pub(crate) fn prefix_induction(solver: &mut Solver) -> Result<Value> {
    use std::time::{Duration, Instant};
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

// This callback sees only a failed typed projection. It can attach
// evidence, never turn a failed edit into an admitted operation.
pub(crate) fn with_selection(
    server: &Server,
    owner: &Program,
    mut error: ServerError,
) -> ServerError {
    if let Some(report) = error
        .verification
        .as_deref_mut()
        .filter(|v| v.get("conditional_progress").is_some())
    {
        match replay(server, owner, report) {
            Ok((frame, plan)) => {
                report["caller_composition"] = crate::native_resource::affine::read_site::compare(
                    server,
                    owner,
                    &report["site"],
                    &plan,
                    &frame,
                )
                .unwrap_or_else(|e| json!({"status":"REJECTED","message":e.message}));
                report["returning_frame"] = frame;
                if report.get("lexical_source").is_some() {
                    report["lexical_check"] =
                        super::lexical::attach(server, &owner.package(), report)
                            .unwrap_or_else(|e| json!({"status":"REJECTED","message":e.message}));
                    report["interval"] = super::interval::check(server, owner, report)
                        .unwrap_or_else(|e| json!({"status":"REJECTED","message":e.message}));
                }
            }
            Err(e) => report["returning_frame"] = json!({"status":"REJECTED","message":e.message}),
        }
    }
    error
}

fn site_signature(
    manifest: &llmlang_spg::Manifest,
    site: &Value,
) -> Result<llmlang_spg::FunctionSignature> {
    let fail = || validation("invalid read_exact loan prototype");
    let text = site["source"]["scalar_signature"]
        .as_str()
        .ok_or_else(fail)?;
    let signature = llmlang_spg::parse_function_signature(manifest, text).map_err(validation)?;
    if signature.typed != site["signature"] || !super::ast::loop_signature(&signature.typed) {
        return Err(fail());
    }
    Ok(signature)
}

fn replay(
    server: &Server,
    owner: &Program,
    report: &Value,
) -> Result<(Value, read_prefix::NativeFileTransfer)> {
    let package = owner.package();
    let site = &report["site"];
    let signature = site_signature(&package.manifest, site)?;
    let edge = serde_json::from_value(site["reader"].clone()).map_err(validation)?;
    let (pin, _) = super::selected(&package, &signature.typed, &super::ast::ReaderTarget::Pinned(edge))?;
    let row = &package.tables["functions"][&pin.impl_hash];
    // The stored loop pins its direct callee. Replay that canonical text
    // against the current selection, without reauthoring a qualified call.
    let named = serde_json::from_value(site["source"].clone()).map_err(validation)?;
    let (expected, progress) = super::file_site(&package, &signature, named, &pin, row)?;
    if site != &expected || progress != report["conditional_progress"] {
        return Err(validation("read_exact requires unchanged staged reader"));
    }
    // replay_staged reconstructs the proof digest from the selected reader,
    // exact import, catalog, syscall correspondence, rule and byte-count domain.
    // Only the reviewed kernel boundary is independent of this publication.
    let plan = read_prefix::replay_staged(server, owner, &pin.impl_hash, row)?;
    if plan.call.callee_impl_hash
        != crate::syscall_contracts::descriptor_implementation("read")?
        || plan.primitive.callee_impl_hash != crate::syscall_contracts::primitive_implementation()?
        || plan.evidence["status"] != "CHECKED_CONDITIONAL"
        || plan.evidence["caller_impl_hash"] != pin.impl_hash
        || plan.evidence["call"] != json!(plan.call)
        || plan.evidence["primitive"] != json!(plan.primitive)
        || plan.native["source_query_hash"] != plan.evidence["query_hash"]
        || plan.native["caller_impl_hash"] != pin.impl_hash
        || plan.native["provider_impl_hash"] != plan.call.callee_impl_hash
    {
        return Err(validation(
            "read_exact requires approved synchronous read correspondence",
        ));
    }
    let loan = super::file_progress::checked_loan(&progress["candidate"], &pin)?;
    let mut premise = json!({
        "status":"ASSUMED","scope":"native synchronous Linux read, no interposition, excluding direct and asynchronous IO",
        "target":native::LINUX_X86_64,"provider_query":plan.evidence["query_hash"],
        "call":plan.call,"primitive":plan.primitive,
        "every_normal_return":{"writes_only":"[base+p,base+n)","retained":false,"deferred":false},
        "errno_suffix":"unspecified","success_count_max":"min(n-p,0x7ffff000)","errno":[-4095,-1]
    });
    premise["query_hash"] = json!(hash(&("adr059/synchronous-read/v1", &premise))?);
    let mut result = server.with_z3_solver(|solver| {
        let checks = obligations(solver)?;
        let induction = prefix_induction(solver)?;
        if solver.fingerprint.is_none() || solver.toolchain_changed() {
            return Err(validation("read frame requires stable solver identity"));
        }
        Ok(json!({
            "status":"CHECKED_CONDITIONAL","admitted":false,
            "solver":solver.version,"fingerprint":solver.fingerprint,
            "kernel":premise,"progress_query":progress["query_hash"],
            "caller_requires":site["conditional_bounds"]["required_entry"],
            "invalid_access":"return without kernel loan or prefix change",
            "normal_return":"foreign access ends before matching the owned outcome",
            "positive":"release then advance by the reported count",
            "loan_scope":loan["loans"],"result":loan["loan_result"],
            "retry":loan["interrupt"],"error":loan["typed_error"],"complete":loan["guard_false"],
            "checks":checks,"prefix_induction":induction,
            "termination":"unproved","stream_position_and_content_isolation":"unproved"
        }))
    })?;
    result["query_hash"] = json!(hash(&("adr060/conditional-read-frame/v1", &result))?);
    Ok((result, plan))
}

#[test]
fn synchronous_read_caller_controls() -> Result<()> {
    use std::time::{Duration, Instant};
    let mut solver = Solver::spawn()?;
    // A nonzero cursor and nonzero allocation offset distinguish passing
    // the whole allocation, the original slice, or its exact suffix.
    let base = format!(
        "{STEP}
        (assert (and (> base 0) (> p 0) (< hi size) (= r (- 4))))
        (declare-const start Int)
        (declare-const extent Int)
        (assert (=> immediate (and (<= start i) (< i (+ start extent)))))
        (define-fun exact () Bool (and (= start lo) (= extent (- n p))))
        (define-fun quiet () Bool (and (not retained) (not interference)))
        (define-fun damage () Bool (and outside (distinct before later)))"
    );
    for (name, case, sat) in [
        ("same retry", "(and exact quiet (or damage (distinct (+ base progress) start) (distinct (- n progress) extent)))",false),
        ("not pilot bounded","(and exact quiet (> extent 16384))",true),
        ("missing allocation offset","(and quiet (= start p) (= extent (- n p)) damage)",true),
        ("original start","(and quiet (= start base) (= extent (- n p)) damage)",true),
        ("full length","(and quiet (= start lo) (= extent n) (= i hi) damage)",true),
        ("alias","(and exact (not retained) interference (< i lo) damage)",true),
        ("retained without write","(and exact retained (not deferred) (not immediate) (= before after later))",true),
        ("deferred after retry","(and exact (not interference) deferred (< i lo) damage)",true),
        ("dirty suffix","(and exact quiet (= i lo) (distinct before later))",true),
    ] {
        let result = solver.check(&format!("{base}\n(assert {case})"), &[], false, Instant::now()+Duration::from_secs(5))?;
        assert!(matches!((result,sat),(Outcome::Sat(_),true)|(Outcome::Unsat(_),false)), "{name}");
    }
    Ok(())
}

#[test]
fn read_site_requires_exact_agreement_of_named_and_logical_prototype() -> Result<()> {
    let manifest = llmlang_spg::Manifest {
        language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    };
    let typed = super::ast::exact_signature(&"ab".repeat(32), &"ac".repeat(32));
    let text = llmlang_spg::function_signature_text(&typed).map_err(validation)?;
    let mut site = json!({"source":{"scalar_signature":text},"signature":typed});
    assert_eq!(site_signature(&manifest, &site)?.typed, typed);
    site["signature"]["parameters"][0]["type"]["borrow"] = json!("shared");
    assert!(site_signature(&manifest, &site).is_err());
    site["signature"] = typed;
    site["source"]["scalar_signature"] = json!("() -> Unit");
    assert!(site_signature(&manifest, &site).is_err());
    Ok(())
}
