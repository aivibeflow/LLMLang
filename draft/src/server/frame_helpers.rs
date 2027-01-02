//! Local theorems about exact, empty-contract frame helpers. These are
//! implementation facts only. They never enter modular call assumptions.
use super::{changes, hash, unified_source, validation, Package, Result};
use llmlang_spg::{
    canonical_ast::{
        frame_validator::{
            reader_facts::checked_reader,
            scalar_facts::{checked_capacity, checked_stride},
        },
        portable_frame_signed_read, portable_frame_stride,
        empty_length_contract,
    },
    semantic_identity::SemanticFunction,
};
use serde_json::{json, Value};

// Source branches below are admitted only after the respective complete
// typed-body check. Compare each with the independent protocol relation.
const CAPACITY: &str = r#"
(declare-const length Int)
(declare-const capacity Int)
(define-fun result () Int (ite (< capacity length) 0 1))
(assert (not (= result (ite (<= length capacity) 1 0))))
"#;

const STRIDE: &str = r#"
(declare-const i Int)
(define-fun product () Int (* i 5))
(define-fun result () Int (ite (< i 0) (- 1) (ite (< 255 i) (- 1) (+ 4 product))))
(define-fun valid () Bool (and (<= 0 i) (< i 256)))
(assert (not (and
  (= (= result (- 1)) (not valid))
  (=> valid (and (<= 0 product 1275) (<= 4 result 1279)
                 (= (- result 4) (* 5 i))
                 (= (+ result 5) (+ 4 (* 5 (+ i 1)))))))))
"#;

// A shared input contributes one arbitrary U8 at the selected index on
// the valid branch. On both invalid branches the payload is unobserved.
const READER: &str = r#"
(declare-const offset Int)
(declare-const length Int)
(declare-const payload Int)
(assert (and (<= (- 2147483648) offset 2147483647) (<= 0 length) (<= 0 payload 255)))
(define-fun result () Int (ite (< offset 0) (- 1) (ite (>= offset length) (- 1) payload)))
(define-fun reads () Int (ite (< offset 0) 0 (ite (>= offset length) 0 1)))
(define-fun valid () Bool (and (<= 0 offset) (< offset length)))
(assert (not (and
  (=> (>= offset 0) (<= offset 4294967295))
  (= (>= result 0) valid)
  (=> valid (and (= reads 1) (= result payload) (<= 0 result 255)))
  (=> (not valid) (and (= reads 0) (= result (- 1)))))))
"#;

pub(super) fn proof_job(package: &Package, pin: &str, row: &Value) -> Result<Option<Value>> {
    let os = row["os"].as_str().unwrap_or_default();
    let source = row["arch"] == "" && llmlang_spg::source_member("", os);
    // Source members and portable functions share the same typed leaves.
    // Exclude unrelated rows before decoding their named grammar.
    if !source
        && (row["arch"] != "" || row["os"] != ""
            || row["provided_contract_hash"] != empty_length_contract()
            || row["named_text"].is_null()
            || row["canonical_body"]["body"]["result"] != "i32"
            || !row["canonical_body"]["body"]["statements"].is_array()
            || !unified_source::is_unified_row(package, row))
    {
        return Ok(None);
    }
    let function = SemanticFunction::from_row(pin, row).map_err(validation)?;
    // Portable scalar declarations can use the ordinary printer. Match
    // those by their validated typed body, independent of source notation.
    let leaf = if source {
        let Some(body) = function.named_text.as_ref().and_then(|text| text.frame_leaf()) else {
            return Ok(None);
        };
        Some(body)
    } else {
        None
    };
    package.function_signature(row).map_err(validation)?;
    if function.provided_contract_hash != empty_length_contract()
        || !unified_source::is_unified_row(package, row)
    {
        return Err(validation("frame helper changed its exact source identity"));
    }
    changes::check_exact_function_contract(package, empty_length_contract())?;
    let body = unified_source::decode_row(package, row)?.body;
    if leaf.as_ref().is_some_and(|expected| expected != &body) {
        return Err(validation("source frame leaf changed after named replay"));
    }
    let mut guarded = None;
    let (kind, facts, query) = if let Ok(fact) = checked_capacity(&body) {
        ("checked_frame_capacity", json!(fact), CAPACITY)
    } else if let Ok(fact) = checked_stride(&body) {
        ("checked_frame_stride", json!(fact), STRIDE)
    } else {
        let fact = match checked_reader(&body) {
            Ok(fact) => fact,
            Err(_) if !source => return Ok(None),
            Err(error) => return Err(validation(error)),
        };
        guarded = Some(crate::sequence_proof::typed_index::checked_guarded(
            &body,
            i128::from(fact.invalid_result),
            &json!([
                package.manifest.language_version,
                pin,
                function.function_signature_hash,
                function.provided_contract_hash,
                function.body_hash
            ]),
        )?);
        ("checked_frame_signed_read", json!(fact), READER)
    };
    if facts["body_hash"] != function.body_hash {
        return Err(validation("frame helper body identity mismatch"));
    }
    let mut job = json!({
        "kind":kind, "implementation_hash":pin,"body_hash":function.body_hash,
        "function_signature_hash":function.function_signature_hash,
        "contract_hash":function.provided_contract_hash, "source_facts":facts,
        "conditions":query,"query_digest":hash(&("llmlang-frame-source/v1",kind,query))?,
    });
    if source {
        job["source_member"] = json!(os);
        job["query_digest"] = json!(hash(&("llmlang-frame-member/v1", os, pin, kind, &facts, query))?);
    }
    if let Some(proof) = guarded {
        job["guarded_lookup"] = proof;
    }
    Ok(Some(job))
}

// The layout's induction uses both normal-return relations. A cached
// induction verdict alone cannot discharge a missing leaf.
pub(super) fn layout_ready(layout: &Value, checks: &[Value]) -> bool {
    let Some(providers) = layout["providers"].as_array() else {
        return false;
    };
    let [stride, read] = match &layout["source_member"] {
        Value::Null => [portable_frame_stride(), portable_frame_signed_read()],
        Value::String(os) => match llmlang_spg::canonical_ast::source_layout_pins(os) {
            Ok(pins) => pins,
            Err(_) => return false,
        },
        _ => return false,
    };
    let expected = [
        (stride, "stride", "checked_frame_stride"),
        (
            read,
            "signed_read",
            "checked_frame_signed_read",
        ),
    ];
    providers.len() == 2
        && providers
            .iter()
            .zip(expected)
            .all(|(provider, (pin, role, kind))| {
                provider["callee_impl_hash"] == pin
                    && provider["required_contract_hash"] == empty_length_contract()
                    && provider["binding"].is_null()
                    && checks.iter().any(|leaf| {
                        leaf["kind"] == kind && leaf["source_member"] == layout["source_member"]
                            && leaf["status"] == "VERIFIED"
                            && leaf["implementation_hash"] == pin
                            && leaf["contract_hash"] == empty_length_contract()
                            && leaf["source_facts"] == layout["source_facts"][role]
                            && leaf["body_hash"] == layout["source_facts"][role]["body_hash"]
                    })
            })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::z3_solver::{Outcome, Solver};
    use std::time::{Duration, Instant};

    #[test]
    fn selected_reader_evidence_matches_both_maintained_callers() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../packages/bootstrap_rust_compiller");
        let package = llmlang_spg::load(&root, crate::VERSIONS, Default::default()).unwrap();
        let functions = &package.tables["functions"];
        let layout = &functions[llmlang_spg::canonical_ast::portable_frame_layout()];
        let [_, reader] = crate::frame_layout::checked_row(&package, layout).unwrap().unwrap();
        let function = SemanticFunction::from_row(
            llmlang_spg::canonical_ast::portable_frame_layout(), layout,
        ).unwrap();
        let (_, references) = function.named_text.unwrap().frame_layout_body().unwrap().unwrap();
        // An archived provider has the same call shape. Neither a single
        // substitution nor the old pair may enter the active graph.
        let archived = [
            "40241c204762e55e99cf2df233668edabb2bb669f8d7d4f87aa52c7fdc827139",
            "c9a88278ef7f90135613ec97fd04e9b72b4a1e0fa30ca75d4006778351fa150c",
        ];
        for mask in 1..=3 {
            let mut changed = references.clone();
            for index in 0..2 {
                if mask & (1 << index) != 0 {
                    changed[index].impl_hash = archived[index].into();
                }
            }
            let error = crate::frame_layout::calls(&package, empty_length_contract(), &changed, ("", ""))
                .unwrap_err();
            assert!(error.message.contains("exact stride and signed read"));
        }
        let validator = functions
            .values()
            .find(|row| crate::frame_validator::ordinary_covers(row))
            .unwrap();
        let calls = crate::frame_validator::ordinary_reference_ir(&package, validator).unwrap();
        assert!(calls.as_array().unwrap().iter().any(|call| {
            call["callee_impl_hash"] == reader.callee_impl_hash
                && call["required_contract_hash"] == reader.required_contract_hash
        }));
        let pin = &reader.callee_impl_hash;
        let job = proof_job(&package, pin, &functions[pin]).unwrap().unwrap();
        assert_eq!(job["contract_hash"], reader.required_contract_hash);
        let proof = &job["guarded_lookup"];
        assert_eq!(proof["vc"]["body_hash"], job["body_hash"]);
        let cert = &proof["evidence"];
        let key = cert["certificate_evidence"]["query_digest"]
            .as_str()
            .unwrap();
        let expected_key = hash(&(
            "guarded-lookup/v1",
            (
                &package.manifest.language_version,
                pin,
                &functions[pin]["function_signature_hash"],
                &reader.required_contract_hash,
                &job["body_hash"],
            ),
            job["source_facts"]["invalid_result"].as_i64().unwrap(),
            &proof["vc"],
        ))
        .unwrap();
        assert_eq!(key, expected_key);
        let wire = proof["vc"]["query"].as_str().unwrap();
        let certificate = serde_json::from_value(cert["checked_certificate"].clone()).unwrap();
        let fragments =
            cert["checked_certificate"]["format"] == crate::sequence_certificates::FRAGMENTS;
        assert!(crate::sequence_certificates::replay(
            wire,
            key,
            &certificate,
            fragments,
            &mut json!({})
        ));
        assert!(!crate::sequence_certificates::replay(
            wire,
            "stale",
            &certificate,
            fragments,
            &mut json!({})
        ));

        // The same indexed read, with a different local binding, needs its
        // own evidence key. It cannot discharge the original layout call.
        let f = SemanticFunction::from_row(pin, &functions[pin]).unwrap();
        let mut named = f.named_text.unwrap();
        named.text = named.text.replace("index", "position");
        let other = SemanticFunction::from_projection(
            &f.function_signature_hash, f.canonical_body, &f.provided_contract_hash,
            &f.arch, &f.os, Some(named),
        ).unwrap();
        let other = proof_job(&package, &other.impl_hash, &other.to_row().unwrap()).unwrap().unwrap();
        assert_eq!(other["source_facts"], job["source_facts"]);
        assert_ne!(other["implementation_hash"], *pin);
        let other_key = other["guarded_lookup"]["evidence"]["certificate_evidence"]["query_digest"]
            .as_str()
            .unwrap();
        assert_ne!(other_key, key);
    }

    #[test]
    #[ignore = "requires Z3"]
    fn mutated_frame_relations_have_counterexamples() {
        let mut solver = Solver::spawn().unwrap();
        let mut solve = |wire: &str| {
            solver
                .check(wire, &[], false, Instant::now() + Duration::from_secs(5))
                .unwrap()
        };
        for (wire, old, new) in [
            (CAPACITY, "(< capacity length)", "(<= capacity length)"),
            (STRIDE, "(< 255 i)", "(< 254 i)"),
            (STRIDE, "(* i 5)", "(* i 4)"),
            (READER, "(>= offset length)", "(> offset length)"),
            (READER, "(- 1) payload", "(- 1) 0"),
            (READER, "(>= offset length) 0 1", "(>= offset length) 1 1"),
        ] {
            assert!(matches!(solve(wire), Outcome::Unsat(_)));
            let bad = wire.replacen(old, new, 1);
            assert_ne!(bad, wire);
            assert!(matches!(solve(&bad), Outcome::Sat(_)));
        }
    }

    #[test]
    fn cached_layout_needs_both_exact_proofs() {
        let mut providers = vec![];
        let mut facts = json!({});
        let mut checks = vec![];
        for (role, pin) in [
            ("stride", portable_frame_stride()),
            ("signed_read", portable_frame_signed_read()),
        ] {
            providers.push(json!({"callee_impl_hash":pin,"required_contract_hash":empty_length_contract(),"binding":null}));
            facts[role] = json!({"body_hash":role});
            checks.push(
                json!({"kind":format!("checked_frame_{role}"),"implementation_hash":pin,
                "contract_hash":empty_length_contract(),"body_hash":role,
                "source_facts":facts[role],"status":"VERIFIED"}),
            );
        }
        let layout = json!({"kind":"checked_frame_layout","providers":providers,"source_facts":facts,"status":"VERIFIED"});
        assert!(layout_ready(&layout, &checks));
        assert!(!layout_ready(&layout, &checks[..1]));
        for i in 0..2 {
            for field in [
                "status",
                "implementation_hash",
                "body_hash",
                "contract_hash",
                "source_facts",
            ] {
                let mut bad = checks.clone();
                bad[i][field] = json!("UNKNOWN");
                bad.push(layout.clone());
                let mut reply = json!({"ok":true,"report":{}});
                crate::sequence_proof::attach(&mut reply, bad);
                assert_eq!(reply["ok"], false);
                assert_eq!(reply["report"]["sequence_checks"][2]["status"], "UNKNOWN");
            }
        }
    }
}
