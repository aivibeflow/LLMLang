//! Compose the checked renderer bound with the two closed consumers.
//! Called after matching the actual linked bodies, provider items, moves
//! and exit scopes. A report supplied by a client cannot enter this path.
use super::{hash, native, validation, Program, Result, Server};
use llmlang_spg::canonical_ast::{
    byte_renderer_source::reserved::MAX_ADDITIONAL,
    ordinary_project_helper::{FIXED_BYTES, PREFIX, REPLACEMENT},
    ordinary_run_frame::DISPATCH,
};
use serde_json::{json, Value};

const HELPER: &str = include_str!("output_spans/helper.smt2");
const FRAME: &str = include_str!("output_spans/frame.smt2");

fn conditions(body: &str) -> String {
    format!(
        "(define-fun bound () Int {MAX_ADDITIONAL})\n\
         (define-fun width () Int {})\n\
         (define-fun literal () Int {})\n\
         (define-fun fixed () Int {FIXED_BYTES})\n{body}",
        PREFIX.len(),
        REPLACEMENT.len()
    )
}

fn linked(receipt: &Value, tag: &str, id: &str, sha: &str) -> Result<()> {
    let subject = &receipt["subject"];
    if receipt["status"] != "CHECKED_LINKED_RUST"
        || subject["implementation_hash"] != id
        || subject["rust_sha256"] != sha
        || receipt["digest"] != hash(&(tag, subject))?
    {
        return Err(validation(
            "missing or stale linked compiler output evidence",
        ));
    }
    Ok(())
}

pub(crate) fn check(server: &Server, program: &Program, output: &mut native::Output) -> Result<()> {
    if output.ordinary_helpers.subjects.is_empty() && output.ordinary_frames.subjects.is_empty() {
        return Ok(());
    }
    let sha = output
        .reserved_renderers
        .source_sha256
        .as_deref()
        .ok_or_else(|| validation("compiler output requires a checked Rust source"))?;
    let pin = DISPATCH[1].2;
    let renderer = output
        .reserved_renderers
        .subjects
        .get(pin)
        .ok_or_else(|| validation("compiler output requires the selected renderer"))?;
    linked(
        renderer,
        "llmlang-reserved-renderer-linked-rust/v1",
        pin,
        sha,
    )?;
    let subject = &renderer["subject"];
    if subject["source_capacity"]["reference_lengths"]["one_output_maximum_bytes"] != MAX_ADDITIONAL
    {
        return Err(validation(
            "compiler output requires the exact one-frame bound",
        ));
    }
    let inputs = program.publication_inputs()?;
    let directory = server.proof_directory(None)?;
    for (kind, tag, body, consumers) in [
        (
            "helper_spans",
            "llmlang-ordinary-project-helper/v1",
            HELPER,
            &mut output.ordinary_helpers,
        ),
        (
            "frame_spans",
            "llmlang-ordinary-run-frame-linked-rust/v1",
            FRAME,
            &mut output.ordinary_frames,
        ),
    ] {
        for (id, receipt) in &mut consumers.subjects {
            linked(receipt, tag, id, sha)?;
            let owner = &receipt["subject"];
            if kind == "helper_spans"
                && (owner["renderer_receipt"] != renderer["digest"]
                    || owner["append_item_digest"] != subject["append_item"]
                    || owner["capacity"]["fixed"] != FIXED_BYTES)
            {
                return Err(validation(
                    "helper requires the same renderer, append and fixed span",
                ));
            }
            let wire = conditions(body);
            let context = json!({
                "publication_inputs": inputs, "kind":kind, "implementation_hash":id,
                "contract_hash":program.tables["functions"][id]["provided_contract_hash"],
                "body_hash":owner["body_hash"], "rust_sha256":sha, "target":subject["target"],
                "consumer_digest":receipt["digest"], "renderer_digest":renderer["digest"],
                "conditions_hash":hash(&wire)?,
            });
            let query = hash(&("llmlang-compiler-output-spans/v1", &context))?;
            let mut checks = [json!({"kind":kind,"query_hash":query,"conditions":wire})];
            server.with_z3_solver(|solver| {
                crate::sequence_proof::solve(
                    &mut checks,
                    solver,
                    &directory,
                    &json!(program.manifest),
                    None,
                )
            })?;
            if checks[0]["status"] != "VERIFIED" {
                return Err(validation("compiler output spans not proved"));
            }
            receipt["output_spans"] = json!({"context":context,"query_hash":query,"checks":checks});
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::z3_solver::{Outcome, Solver};
    use std::time::{Duration, Instant};

    #[test]
    fn rejects_missing_stale_or_unlinked_subject() {
        let subject = json!({"implementation_hash":"callee","rust_sha256":"unit","capacity":11});
        let tag = "test";
        let proof = json!({"status":"CHECKED_LINKED_RUST","subject":subject,"digest":hash(&(tag,&subject)).unwrap()});
        linked(&proof, tag, "callee", "unit").unwrap();
        assert!(linked(&Value::Null, tag, "callee", "unit").is_err());
        assert!(linked(&proof, tag, "other", "unit").is_err());
        assert!(linked(&proof, tag, "callee", "different").is_err());
        assert!(linked(&proof, "wrong", "callee", "unit").is_err());
        let mut stale = proof.clone();
        stale["subject"]["capacity"] = json!(10);
        assert!(linked(&stale, tag, "callee", "unit").is_err());
        stale = proof;
        stale["status"] = json!("UNKNOWN");
        assert!(linked(&stale, tag, "callee", "unit").is_err());
    }

    #[test]
    #[ignore = "requires Z3"]
    fn bounded_writes_and_failure_exits() {
        let mut solver = Solver::spawn().unwrap();
        let mut check = |body: &str| {
            solver
                .check(
                    &conditions(body),
                    &[],
                    false,
                    Instant::now() + Duration::from_secs(5),
                )
                .unwrap()
        };
        for body in [HELPER, FRAME] {
            assert!(matches!(check(body), Outcome::Unsat(_)));
        }
        for (body, old, new) in [
            (HELPER, "(>= r3 suffix)", "(>= (+ r3 1) suffix)"),
            (HELPER, "(>= r3 suffix)", "(> r3 suffix)"),
            (HELPER, "(- limit (+ base a))", "(- limit base)"),
            (
                HELPER,
                "(source (+ width (- i end4)))",
                "(source (- i end4))",
            ),
            (HELPER, "(impl (- i end1))", "(contract (- i end1))"),
            (HELPER, "(<= old i)", "(<= 0 i)"),
            (HELPER, "(ite (not grant) 2", "(ite (not grant) 0"),
            (HELPER, "(ite converted 1 0)", "0"),
            (FRAME, "(* 2 bound)", "(- (* 2 bound) 1)"),
            (FRAME, "(second (- i a))", "(second i)"),
            (FRAME, "(ite (and again (not done)) 1 0)", "0"),
            (FRAME, "(ite (not done) second-status", "(ite (not done) 0"),
            (FRAME, "(ite (and opened wrote) 0 2)", "(ite opened 0 2)"),
        ] {
            assert!(body.contains(old));
            assert!(
                matches!(check(&body.replacen(old, new, 1)), Outcome::Sat(_)),
                "{old}"
            );
        }
    }
}
