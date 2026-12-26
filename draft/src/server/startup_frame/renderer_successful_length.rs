//! Logical output length of the guarded renderer under successful vector operations.

#[cfg(test)]
use super::{renderer_safety_comparison, renderer_source::VerifiedVectorLink};
use crate::{dependency_upgrade, validation, Result};
#[cfg(test)]
use crate::{hash, native};
use llmlang_spg::canonical_ast::{
    ArgumentRole, CheckedArithmetic, Comparison, Expression as E, LoopDirection, LoopMeasure,
    PackageCall, PackageCallSignature, Place, ScalarBody, ScalarType, Statement as S,
};
#[cfg(test)]
use quote::ToTokens;
use serde_json::{json, Value};
use std::collections::BTreeMap;
#[cfg(test)]
use syn::{parse_quote, Stmt};

#[cfg(test)]
const SAFETY_QUERY: &str = "llmlang-guarded-renderer-local-safety/v1";
#[cfg(test)]
const PAIRED_PROVIDER_QUERY: &str = "llmlang-frame-append-provider/v1";
const OWNER: u32 = 10;

#[derive(Clone, Copy)]
struct Site {
    minimum: u64,
    maximum: u64,
    kind: &'static str,
}

struct Lengths<'a> {
    sites: BTreeMap<String, Site>,
    typed_calls: BTreeMap<String, PackageCall>,
    requirements: [&'a PackageCall; 2],
    initial: Option<Site>,
    empty_returns: usize,
    owner_return: bool,
    loop_count: usize,
    appended: u64,
    contributions: Vec<Value>,
}

fn numeric(value: Option<&Value>) -> Result<u64> {
    value
        .and_then(Value::as_u64)
        .ok_or_else(|| validation("missing renderer length bound"))
}

fn word(value: u64) -> E {
    E::Integer {
        ty: ScalarType::Usize,
        value: value.to_string(),
    }
}

fn binding(id: u32) -> E {
    E::Binding { id }
}

#[cfg(test)]
fn checked_digest(domain: &str, evidence: &Value) -> Result<String> {
    let mut preimage = evidence.clone();
    let digest = preimage
        .as_object_mut()
        .and_then(|object| object.remove("query_hash"))
        .ok_or_else(|| validation("missing renderer premise query"))?;
    let expected = hash(&(domain, &preimage))?;
    if digest != expected {
        return Err(validation(
            "renderer premise differs from its exact query preimage",
        ));
    }
    Ok(expected)
}

#[cfg(test)]
fn matching_safety(expected: &Value, supplied: &Value) -> Result<String> {
    let digest = checked_digest(SAFETY_QUERY, supplied)?;
    if supplied != expected {
        return Err(validation(
            "guarded renderer length premise differs from rechecked safety",
        ));
    }
    Ok(digest)
}

impl Lengths<'_> {
    fn remove(&mut self, path: &str, kind: &'static str) -> Result<Site> {
        let Some(site) = self.sites.remove(path) else {
            return Err(validation(format!(
                "missing checked {kind} evidence at {path}"
            )));
        };
        if site.kind != kind || site.minimum > site.maximum {
            return Err(validation(format!(
                "wrong checked {kind} evidence at {path}"
            )));
        }
        Ok(site)
    }

    fn vector(&mut self, value: &E, path: &str, index: usize) -> Result<Site> {
        let E::PackageCall {
            reference,
            signature,
            arguments,
        } = value
        else {
            return Err(validation("expected a counted renderer vector site"));
        };
        let expected = self.requirements[index];
        if reference != expected
            || self.typed_calls.remove(path).as_ref() != Some(expected)
            || PackageCallSignature::byte_vector(expected).map_err(validation)? != *signature
        {
            return Err(validation(format!(
                "renderer vector site or typed requirement changed at {path}"
            )));
        }
        let roles = match signature {
            PackageCallSignature::Specialized { argument_roles, .. } => argument_roles.as_slice(),
            _ => {
                return Err(validation(
                    "renderer vector call lacks exact specialization",
                ))
            }
        };
        match (index, roles, arguments.as_slice()) {
            (0, [ArgumentRole::Shared], [_]) => self.remove(path, "clone"),
            (1, [ArgumentRole::Exclusive, ArgumentRole::Shared], [E::Binding { id: OWNER }, _]) => {
                self.remove(path, "append")
            }
            _ => Err(validation(format!(
                "wrong renderer owner or vector roles at {path}"
            ))),
        }
    }

    fn loop_factor(
        &mut self,
        condition: &E,
        body: &[S],
        measure: &LoopMeasure,
        path: &str,
    ) -> Result<u64> {
        let (kind, comparison, bound, minimum, maximum) = match measure.counter {
            11 => ("record_loop", Comparison::Less, binding(4), 0, 255),
            25 => ("byte_loop", Comparison::LessOrEqual, word(4), 1, 4),
            _ => return Err(validation("unexpected guarded renderer length loop")),
        };
        let guard = E::Compare {
            operator: comparison,
            left: Box::new(binding(measure.counter)),
            right: Box::new(bound.clone()),
        };
        let step = S::Assign {
            place: Place::Local {
                id: measure.counter,
            },
            value: E::CheckedArithmetic {
                operator: CheckedArithmetic::Add,
                left: Box::new(binding(measure.counter)),
                right: Box::new(word(1)),
            },
        };
        if *condition != guard
            || measure.bound != bound
            || measure.direction != LoopDirection::IncrementToBound
            || body.last() != Some(&step)
        {
            return Err(validation("guarded renderer length induction changed"));
        }
        let checked = self.remove(path, kind)?;
        if (checked.minimum, checked.maximum) != (minimum, maximum) {
            return Err(validation("checked renderer induction extrema differ"));
        }
        self.loop_count += 1;
        Ok(checked.maximum - checked.minimum + 1)
    }

    fn block(&mut self, statements: &[S], path: &str, repeat: u64, top: bool) -> Result<()> {
        for (index, statement) in statements.iter().enumerate() {
            let path = format!("{path}/{index}");
            match statement {
                S::Let {
                    id: OWNER,
                    initializer,
                    ..
                } if top && repeat == 1 && self.initial.is_none() => {
                    self.initial =
                        Some(self.vector(initializer, &format!("{path}/initializer"), 0)?);
                }
                S::Let { id: OWNER, .. }
                | S::TempLet { id: OWNER, .. }
                | S::Assign {
                    place: Place::Local { id: OWNER },
                    ..
                } => return Err(validation("renderer logical output owner is reinitialized")),
                S::Let { .. }
                | S::TempLet { .. }
                | S::Assign {
                    place: Place::Local { .. },
                    ..
                } => {}
                S::Block { statements } => {
                    self.block(statements, &format!("{path}/statements"), repeat, false)?
                }
                S::If {
                    then_branch,
                    else_branch,
                    ..
                } => {
                    self.block(then_branch, &format!("{path}/then_branch"), repeat, false)?;
                    self.block(else_branch, &format!("{path}/else_branch"), repeat, false)?;
                }
                S::Match { arms, .. } => {
                    for (index, arm) in arms.iter().enumerate() {
                        self.block(
                            &arm.statements,
                            &format!("{path}/arms/{index}/statements"),
                            repeat,
                            false,
                        )?;
                    }
                }
                S::While {
                    condition,
                    body,
                    measure,
                } => {
                    let trip_count = self.loop_factor(condition, body, measure, &path)?;
                    let repeats = repeat
                        .checked_mul(trip_count)
                        .ok_or_else(|| validation("renderer length loop product overflowed"))?;
                    self.block(body, &format!("{path}/body"), repeats, false)?;
                }
                S::Discard { value } if self.initial.is_some() => {
                    let path = format!("{path}/value");
                    let checked = self.vector(value, &path, 1)?;
                    let weighted = checked
                        .maximum
                        .checked_mul(repeat)
                        .ok_or_else(|| validation("renderer append length product overflowed"))?;
                    self.appended = self
                        .appended
                        .checked_add(weighted)
                        .ok_or_else(|| validation("renderer append length sum overflowed"))?;
                    self.contributions.push(json!({
                        "path": path, "maximum_slice_bytes": checked.maximum,
                        "maximum_executions": repeat, "maximum_contribution_bytes": weighted,
                    }));
                }
                S::Return {
                    value: E::Binding { id: OWNER },
                } if top && index + 1 == statements.len() && self.initial.is_some() => {
                    self.owner_return = true;
                }
                S::Return { value } => {
                    let E::PackageCall { arguments, .. } = value else {
                        return Err(validation("renderer early return is not an empty clone"));
                    };
                    if !matches!(arguments.as_slice(), [E::ByteString { length: 0, bytes }] if bytes.is_empty())
                    {
                        return Err(validation(
                            "renderer early return does not clone the empty slice",
                        ));
                    }
                    let checked = self.vector(value, &format!("{path}/value"), 0)?;
                    if (checked.minimum, checked.maximum) != (0, 0) {
                        return Err(validation(
                            "renderer early return lacks a checked zero extent",
                        ));
                    }
                    self.empty_returns += 1;
                }
                _ => {
                    return Err(validation(format!(
                        "unsupported renderer length statement at {path}"
                    )))
                }
            }
        }
        Ok(())
    }
}

pub(super) fn derive(
    body: &ScalarBody,
    requirements: [&PackageCall; 2],
    safety: &Value,
) -> Result<Value> {
    let mut checked = BTreeMap::new();
    for row in safety["sites"]
        .as_array()
        .ok_or_else(|| validation("missing renderer safety site inventory"))?
    {
        let kind = match row["kind"].as_str() {
            Some("clone") => "clone",
            Some("append") => "append",
            Some("record_loop") => "record_loop",
            Some("byte_loop") => "byte_loop",
            _ => continue,
        };
        let path = row["path"]
            .as_str()
            .ok_or_else(|| validation("missing renderer length site path"))?;
        let minimum = numeric(row.get("minimum"))?;
        let maximum = numeric(row.get("maximum"))?;
        if checked
            .insert(
                path.to_owned(),
                Site {
                    minimum,
                    maximum,
                    kind,
                },
            )
            .is_some()
        {
            return Err(validation("repeated renderer length site"));
        }
    }
    let mut typed_calls = Vec::new();
    dependency_upgrade::sites(&serde_json::to_value(body)?, "", &mut typed_calls)?;
    let typed_count = typed_calls.len();
    let typed_calls: BTreeMap<_, _> = typed_calls.into_iter().collect();
    if typed_count != 103 || typed_calls.len() != typed_count {
        return Err(validation(
            "renderer length proof requires all 103 typed vector sites",
        ));
    }
    let mut proof = Lengths {
        sites: checked,
        typed_calls,
        requirements,
        initial: None,
        empty_returns: 0,
        owner_return: false,
        loop_count: 0,
        appended: 0,
        contributions: vec![],
    };
    proof.block(&body.statements, "/statements", 1, true)?;
    if !(proof.owner_return
        && proof.empty_returns == 6
        && proof.loop_count == 2
        && proof.contributions.len() == 96
        && proof.sites.is_empty()
        && proof.typed_calls.is_empty())
    {
        return Err(validation(
            "renderer length proof did not consume its exact classified sites and exits",
        ));
    }
    let header = proof
        .initial
        .ok_or_else(|| validation("missing initial renderer output clone"))?;
    let maximum = header
        .maximum
        .checked_add(proof.appended)
        .ok_or_else(|| validation("renderer result length bound overflowed"))?;
    Ok(json!({
        "initial_clone_maximum_bytes": header.maximum,
        "append_maximum_bytes": proof.appended,
        "one_output_maximum_bytes": maximum,
        "zero_length_early_returns": proof.empty_returns,
        "append_contributions": proof.contributions,
    }))
}

#[cfg(test)]
fn verified_vectors(links: &[VerifiedVectorLink; 2]) -> Result<Value> {
    let mut proofs = Vec::new();
    for link in links {
        let checks = link.proof["implementation_proof"]["checks"]
            .as_array()
            .ok_or_else(|| validation("missing active vector sequence proof"))?;
        let [body, refinement] = checks.as_slice() else {
            return Err(validation("unexpected active vector sequence check count"));
        };
        for (check, kind) in [
            (body, "body_conformance"),
            (refinement, "public_refinement"),
        ] {
            if check["kind"] != kind
                || check["status"] != "VERIFIED"
                || check["implementation_hash"] != link.call.callee_impl_hash
                || check["contract_hash"] != link.call.required_contract_hash
            {
                return Err(validation(
                    "active vector proof differs from the selected call receipt",
                ));
            }
        }
        proofs.push(json!({"call": link.call, "provider_proof": link.proof}));
    }
    Ok(json!(proofs))
}

#[cfg(test)]
fn paired_proof(
    append_site: &Stmt,
    append_replay: &Value,
    required: &PackageCall,
    selected: &VerifiedVectorLink,
    single_query: &Value,
    one_output: u64,
) -> Result<Value> {
    let expected: Stmt = parse_quote!(stdlib::extend_from_slice(module, &caller_output[..]););
    let source = append_site.to_token_stream().to_string();
    if expected.to_token_stream().to_string() != source
        || append_replay["status"] != "CHECKED_CONDITIONAL"
        || append_replay["target"] != json!(native::LINUX_X86_64)
        || append_replay["source_hash"] != hash(&source)?
        || append_replay["requirement"] != json!(required)
        || append_replay["call"] != json!(&selected.call)
        || append_replay["proof"] != selected.proof
    {
        return Err(validation(
            "paired append replay differs from the exact source and active receipt",
        ));
    }
    let append_query = checked_digest(PAIRED_PROVIDER_QUERY, append_replay)?;
    let maximum = one_output
        .checked_add(one_output)
        .ok_or_else(|| validation("paired renderer length exceeds U64"))?;
    let mut report = json!({
        "status": "CHECKED_PAIRED_LENGTH_UNDER_SUCCESSFUL_APPEND",
        "single_renderer_length_query_hash": single_query,
        "paired_append_query_hash": append_query,
        "target": native::LINUX_X86_64,
        "successful_pair_maximum_bytes": maximum,
        "premises": [
            "both renderer calls return normally with separately owned results",
            "the paired append reserves successfully and concatenates the complete caller slice",
        ],
    });
    report["query_hash"] = json!(hash(&(
        "llmlang-guarded-renderer-paired-append-length/v1",
        &report
    ))?);
    Ok(report)
}

#[cfg(test)]
pub(super) fn check(
    body: &ScalarBody,
    requirements: [&PackageCall; 2],
    links: &[VerifiedVectorLink; 2],
    safety: &Value,
    append_site: &Stmt,
    append_replay: &Value,
) -> Result<Value> {
    let receipts = [&links[0].call, &links[1].call];
    let checked = renderer_safety_comparison::check(body, requirements, receipts)?;
    let safety_query = matching_safety(&checked, safety)?;
    let proofs = verified_vectors(links)?;
    let lengths = derive(body, requirements, safety)?;
    let maximum = numeric(lengths.get("one_output_maximum_bytes"))?;
    let mut single = json!({
        "status": "CHECKED_LOGICAL_LENGTH_UNDER_SUCCESSFUL_VECTOR_OPERATIONS",
        "body_hash": checked["body_hash"],
        "target": native::LINUX_X86_64,
        "local_safety_query_hash": safety_query,
        "local_safety_evidence_hash": hash(safety)?,
        "active_vector_proof_context": proofs,
        "lengths": lengths,
        "premises": [
            "selected clone returns a fresh vector with exactly the source bytes",
            "selected append returns with exactly the old bytes followed by the complete source",
            "allocation and reservation succeed in the selected hosted runtime",
        ],
    });
    single["query_hash"] = json!(hash(&(
        "llmlang-guarded-renderer-successful-length/v1",
        &single
    ))?);
    let paired = paired_proof(
        append_site,
        append_replay,
        requirements[1],
        &links[1],
        &single["query_hash"],
        maximum,
    )?;
    Ok(json!({"single": single, "paired": paired}))
}

#[cfg(test)]
pub(super) fn check_negative_controls(
    body: &ScalarBody,
    requirements: [&PackageCall; 2],
    links: &[VerifiedVectorLink; 2],
    safety: &Value,
    append_replay: &Value,
    length: &Value,
) -> Result<()> {
    let mut moved_site = safety.clone();
    let rows = moved_site["sites"].as_array_mut().expect("length sites");
    let site = rows
        .iter_mut()
        .find(|site| site["kind"] == "append")
        .expect("append site");
    site["path"] = json!("/statements/0/appended");
    let error =
        derive(body, requirements, &moved_site).expect_err("a moved length site failed coverage");
    assert!(error.message.contains("missing checked append evidence"));

    let mut understated = safety.clone();
    let rows = understated["sites"].as_array_mut().expect("length sites");
    let site = rows
        .iter_mut()
        .find(|site| site["kind"] == "clone" && site["maximum"] == 51)
        .expect("initial clone length");
    site["maximum"] = json!(50);
    understated.as_object_mut().unwrap().remove("query_hash");
    understated["query_hash"] = json!(hash(&(SAFETY_QUERY, &understated))?);
    let error =
        matching_safety(safety, &understated).expect_err("rehashed max cannot replace the replay");
    assert_eq!(
        error.message,
        "guarded renderer length premise differs from rechecked safety"
    );

    let mut wrong_loop = safety.clone();
    let rows = wrong_loop["sites"].as_array_mut().expect("length sites");
    let site = rows
        .iter_mut()
        .find(|site| site["kind"] == "record_loop")
        .expect("record loop");
    site["maximum"] = json!(256);
    let error = derive(body, requirements, &wrong_loop).expect_err("a changed loop maximum failed");
    assert_eq!(error.message, "checked renderer induction extrema differ");

    let mut changed = body.clone();
    let S::While { body: outer, .. } = &mut changed.statements[11] else {
        return Err(validation("missing negative record loop"));
    };
    let Some(S::Assign {
        value: E::CheckedArithmetic { right, .. },
        ..
    }) = outer.last_mut()
    else {
        return Err(validation("missing negative record step"));
    };
    **right = word(2);
    let error =
        derive(&changed, requirements, safety).expect_err("a changed typed loop step failed");
    assert_eq!(error.message, "guarded renderer length induction changed");

    let retargeted: Stmt = parse_quote!(stdlib::extend_from_slice(caller_output, &module[..]););
    let single = &length["single"];
    let maximum = numeric(single["lengths"].get("one_output_maximum_bytes"))?;
    assert!(paired_proof(
        &retargeted,
        append_replay,
        requirements[1],
        &links[1],
        &single["query_hash"],
        maximum
    )
    .is_err());
    Ok(())
}
