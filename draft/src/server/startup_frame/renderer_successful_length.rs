//! Logical output length of the guarded renderer under successful vector operations.

use crate::{dependency_upgrade, validation, Result};
use llmlang_spg::canonical_ast::{
    ArgumentRole, Expression as E, LoopMeasure,
    PackageCall, PackageCallSignature, Place, ScalarBody, ScalarType, Statement as S,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;

fn returned_vector(body: &ScalarBody) -> Result<u32> {
    use llmlang_spg::canonical_ast::{BodyType, OwnerBorrow, OwnerKind};
    let Some(S::Return { value: E::Binding { id } }) = body.statements.last() else {
        return Err(validation("missing returned output binding"));
    };
    let vector = BodyType::Owner {
        element: Box::new(BodyType::Scalar(ScalarType::U8)),
        kind: OwnerKind::Vector,
        borrow: OwnerBorrow::Owned,
    };
    if body.result != vector || (*id as usize) < body.parameters.len() {
        return Err(validation("expected a locally constructed byte vector"));
    }
    Ok(*id)
}

#[derive(Clone, Copy)]
struct Site {
    minimum: u64,
    maximum: u64,
    kind: &'static str,
}

struct Lengths<'a> {
    owner: u32,
    records: u32,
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
            (1, [ArgumentRole::Exclusive, ArgumentRole::Shared], [E::Binding { id }, _]) if *id == self.owner => {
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
        let rule = super::renderer_safety_comparison::induction(
            self.records, condition, body, measure,
        )?;
        let checked = self.remove(path, rule.kind)?;
        if checked.minimum != rule.first || checked.maximum != rule.first + (rule.trips - 1) {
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
                    id,
                    initializer,
                    ..
                } if *id == self.owner && top && repeat == 1 && self.initial.is_none() => {
                    self.initial =
                        Some(self.vector(initializer, &format!("{path}/initializer"), 0)?);
                }
                S::Let { id, .. }
                | S::TempLet { id, .. }
                | S::Assign {
                    place: Place::Local { id },
                    ..
                } if *id == self.owner => return Err(validation("renderer logical output owner is reinitialized")),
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
                    value: E::Binding { id },
                } if *id == self.owner && top && index + 1 == statements.len() && self.initial.is_some() => {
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
    // Reconcile the independently classified safety paths with the actual
    // calls, then consume both maps during the length derivation below.
    let count = |kind| checked.values().filter(|site| site.kind == kind).count();
    let clones = count("clone");
    let appends = count("append");
    let loops = count("byte_loop") + count("record_loop");
    let mut typed_calls = Vec::new();
    dependency_upgrade::sites(&serde_json::to_value(body)?, "", &mut typed_calls)?;
    let typed_count = typed_calls.len();
    let typed_calls: BTreeMap<_, _> = typed_calls.into_iter().collect();
    if clones == 0 || typed_count != clones + appends || typed_calls.len() != typed_count
        || typed_calls.keys().any(|path| !checked.get(path)
            .is_some_and(|site| matches!(site.kind, "clone" | "append")))
    {
        return Err(validation(
            "renderer safety paths disagree with typed vector calls",
        ));
    }
    let mut proof = Lengths {
        owner: returned_vector(body)?,
        records: super::renderer_safety_comparison::record_binding(body)?,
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
        && proof.empty_returns + 1 == clones
        && proof.loop_count == loops
        && proof.contributions.len() == appends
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
