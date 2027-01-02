//! Compose the checked renderer bound with the two closed consumers.
//! Called after matching the actual linked bodies, provider items, moves
//! and exit scopes. A report supplied by a client cannot enter this path.
use super::{hash, native, validation, Program, Result, Server};
use llmlang_spg::canonical_ast::{
    byte_renderer_source::reserved::MAX_ADDITIONAL,
    ordinary_run_frame::dispatch,
    ordinary_project_helper::LiteralSpans,
};
use serde_json::{json, Value};

const HELPER: &str = include_str!("output_spans/helper.smt2");
const FRAME: &str = include_str!("output_spans/frame.smt2");

fn conditions(body: &str, spans: Option<&LiteralSpans>) -> String {
    let mut wire = format!("(define-fun bound () Int {MAX_ADDITIONAL})\n");
    if let Some(spans) = spans {
        for (name, bytes) in [
            ("width", spans.prefix.len() as u64),
            ("literal", spans.replacement.len() as u64),
            ("gap", spans.separator.len() as u64),
            ("fixed", spans.fixed),
        ] {
            wire.push_str(&format!("(define-fun {name} () Int {bytes})\n"));
        }
    }
    wire.push_str(body);
    wire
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
    let mut renderers = std::collections::BTreeSet::new();
    for id in output.ordinary_helpers.subjects.keys().chain(output.ordinary_frames.subjects.keys()) {
        let row = program.tables["functions"].get(id).ok_or_else(|| validation("missing output consumer"))?;
        let [_, renderer] = dispatch(&row["canonical_body"]).map_err(validation)?;
        renderers.insert(renderer.impl_hash);
    }
    let mut pins = renderers.iter();
    let pin = pins.next().filter(|_| pins.next().is_none())
        .ok_or_else(|| validation("ordinary consumers require the same renderer"))?.as_str();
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
            let spans = if kind == "helper_spans" {
                let spans = super::project_helper::literal_spans(&program.tables["functions"][id])?;
                if owner["renderer_receipt"] != renderer["digest"]
                    || owner["append_item_digest"] != subject["append_item"]
                    || owner["capacity"]["fixed"] != spans.fixed
                {
                    return Err(validation(
                        "helper requires the same renderer, append and fixed span",
                    ));
                }
                Some(spans)
            } else {
                None
            };
            let wire = conditions(body, spans.as_ref());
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
        let mut check = |body: &str, spans: Option<&LiteralSpans>| {
            solver
                .check(
                    &conditions(body, spans),
                    &[],
                    false,
                    Instant::now() + Duration::from_secs(5),
                )
                .unwrap()
        };
        let spans = LiteralSpans {
            prefix: vec![1, 2], replacement: vec![7], separator: vec![8, 9, 0], fixed: 4,
        };
        assert!(matches!(check(FRAME, None), Outcome::Unsat(_)));
        for plan in [&spans, &LiteralSpans {
            prefix: vec![], replacement: vec![0, 255], separator: vec![], fixed: 2,
        }] {
            assert!(matches!(check(HELPER, Some(plan)), Outcome::Unsat(_)));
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
            (HELPER, "(+ end2 gap)", "(+ end2 1)"),
            (HELPER, "(separator (- i end2))", "(separator (- i end1))"),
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
                matches!(check(&body.replacen(old, new, 1), (body == HELPER).then_some(&spans)), Outcome::Sat(_)),
                "{old}"
            );
        }
    }
}
