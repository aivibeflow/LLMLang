//! Replay the exact typed mutable-declaration arm against an independent decision table.

use super::{resolve_providers, Result};
use crate::{
    callable_source::project_named_byte_body,
    hash,
    scalar_source::canonical_ast_tests::{evaluate, run},
    validation, Package,
};
use llmlang_spg::{
    canonical_ast::{
        frame_validator::{checked_calls, dispatch::checked_dispatch, SIGNATURE},
        Comparison, DirectCall, Expression as E, Place, ScalarType, Statement as S,
        BOOTSTRAP_LENGTH_CONTRACT,
    },
    named_function_text::NamedFunctionText,
    FunctionSignature,
};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;

const SCHEMA: &str = "llmlang-frame-validator-mutable-declarations/v1";
const EXTENT: usize = 256;
const OBSERVATIONS: usize = 256 * 16 * 3;
const PREMISES: [&str; 3] = [
    "the selected, loop-profile, end and unary observations are the exact typed dispatch bindings",
    "the observed left kind comes from the guarded earlier-record lookup or its zero fallback",
    "the record index is beneath the validated count and the count is at most 256",
];

#[derive(Clone, Serialize)]
struct Bindings {
    selected: u32,
    kind: u32,
    opcode: u32,
    loops: u32,
    end: u32,
    unary: u32,
    left: u32,
    mutable: u32,
    index: u32,
}

#[derive(Clone, Serialize)]
struct Query {
    source_hash: String,
    named_source_hash: String,
    body_hash: String,
    signature: &'static str,
    provided_contract: &'static str,
    manifest_scope: (String, String),
    target_scope: (&'static str, &'static str),
    ordered_calls: [DirectCall; 5],
    providers: Vec<Value>,
    arm_path: String,
    arm: S,
    bindings: Bindings,
    premises: [&'static str; 3],
}

fn local(statement: &S) -> Result<u32> {
    match statement {
        S::Let { id, .. } => Ok(*id),
        _ => Err(validation("missing validator mutable declaration binding")),
    }
}

/// Reconstruct the observation bindings and selected arm from the exact typed source.
fn derive(source: &str, signature: &FunctionSignature, package: &Package) -> Result<Query> {
    let bad = || validation("changed validator mutable declaration source or projection");
    if llmlang_spg::function_signature_text(&signature.typed).map_err(validation)? != SIGNATURE {
        return Err(bad());
    }
    let syntax = syn::parse_str(source).map_err(validation)?;
    let body = project_named_byte_body(package, signature.clone(), &syntax)?;
    let ordered_calls = checked_calls(&body).map_err(validation)?;
    let named = NamedFunctionText::render_frame_validator_candidate(&syntax).map_err(validation)?;
    let rendered = syn::parse_str(&named).map_err(validation)?;
    if NamedFunctionText::render_frame_validator_candidate(&rendered).map_err(validation)? != named
        || project_named_byte_body(package, signature.clone(), &rendered)? != body
    {
        return Err(bad());
    }
    let providers = resolve_providers(package, BOOTSTRAP_LENGTH_CONTRACT, &ordered_calls)?
        .iter()
        .map(|edge| {
            let row = &package.tables["functions"][&edge.callee_impl_hash];
            json!({
                "implementation": edge.callee_impl_hash, "body": row["body_hash"],
                "signature": row["function_signature_hash"], "required_contract": edge.required_contract_hash
            })
        })
        .collect();
    let dispatch = checked_dispatch(&body).map_err(validation)?;
    let arm_path = dispatch
        .arms
        .iter()
        .find(|arm| arm.opcodes == "mn")
        .ok_or_else(bad)?
        .path
        .clone();
    let wire = json!({"body": body});
    let arm: S = serde_json::from_value(wire.pointer(&arm_path).ok_or_else(bad)?.clone())?;
    let (outer, records, measure) = body
        .statements
        .iter()
        .enumerate()
        .find_map(|(position, statement)| match statement {
            S::While { body, measure, .. } => Some((position, body, measure)),
            _ => None,
        })
        .ok_or_else(bad)?;
    let [.., _, mutable, _, end, _, _, index] = &body.statements[..outer] else {
        return Err(bad());
    };
    let [_, _, _, _, opcode, _, _, _, _, _, unary, _, left, ..] = records.as_slice() else {
        return Err(bad());
    };
    let [.., chosen, S::Block { statements: arms }, _, _, _, _] = records.as_slice() else {
        return Err(bad());
    };
    let bindings = Bindings {
        selected: local(arms.first().ok_or_else(bad)?)?,
        kind: local(chosen)?,
        opcode: local(opcode)?,
        loops: local(body.statements.get(6).ok_or_else(bad)?)?,
        end: local(end)?,
        unary: local(unary)?,
        left: local(left)?,
        mutable: local(mutable)?,
        index: local(index)?,
    };
    if bindings.index != measure.counter {
        return Err(bad());
    }
    Ok(Query {
        source_hash: hash(&("llmlang-validator-source/v1", source))?,
        named_source_hash: hash(&("llmlang-validator-named/v1", named))?,
        body_hash: body.body_hash().map_err(validation)?,
        signature: SIGNATURE,
        provided_contract: BOOTSTRAP_LENGTH_CONTRACT,
        manifest_scope: (
            package.manifest.language_version.clone(),
            package.manifest.language_component_registry_digest.clone(),
        ),
        target_scope: ("", ""),
        ordered_calls,
        providers,
        arm_path,
        arm,
        bindings,
        premises: PREMISES,
    })
}

/// Establish that the finite observations represent the full domain of the guard.
fn uses_partition(expression: &E, ids: &Bindings) -> bool {
    match expression {
        E::Bool { .. } => true,
        E::Binding { id } => [ids.selected, ids.loops, ids.unary].contains(id),
        E::LogicalNot { operand } => uses_partition(operand, ids),
        E::LogicalAnd { left, right } | E::LogicalOr { left, right } => {
            uses_partition(left, ids) && uses_partition(right, ids)
        }
        E::Compare {
            operator: Comparison::Equal,
            left,
            right,
        } => {
            let (E::Binding { id }, E::Integer { ty, value }) = (left.as_ref(), right.as_ref())
            else {
                return false;
            };
            match ty {
                ScalarType::Usize => *id == ids.end && value == "0",
                ScalarType::U8 => value.parse::<u8>().is_ok_and(|byte| {
                    *id == ids.opcode || (*id == ids.left && matches!(byte, b'i' | b'b'))
                }),
                _ => false,
            }
        }
        _ => false,
    }
}

/// Check the complete local effect, including write order and the untouched fallthrough.
fn guard<'a>(arm: &'a S, ids: &Bindings) -> Result<&'a E> {
    let bad = || validation("changed validator mutable declaration state effect");
    let S::If {
        condition,
        then_branch,
        else_branch,
    } = arm
    else {
        return Err(bad());
    };
    let [S::Assign {
        place: Place::Element { base, index },
        value: E::Bool { value: true },
    }, S::Assign {
        place: Place::Local { id: kind },
        value: E::Binding { id: left },
    }, S::Assign {
        place: Place::Local { id: selected },
        value: E::Bool { value: true },
    }] = then_branch.as_slice()
    else {
        return Err(bad());
    };
    if !else_branch.is_empty()
        || **base != (E::Binding { id: ids.mutable })
        || **index != (E::Binding { id: ids.index })
        || (*kind, *left, *selected) != (ids.kind, ids.left, ids.selected)
        || !uses_partition(condition, ids)
    {
        return Err(bad());
    }
    Ok(condition)
}

#[derive(Clone, Copy)]
struct Observation {
    opcode: u8,
    selected: bool,
    loop_profile: bool,
    active_block: bool,
    unary: bool,
    left: u8,
}

impl Observation {
    fn at(ordinal: usize) -> Self {
        let flags = ordinal / 3;
        Self {
            opcode: (flags >> 4) as u8,
            selected: flags & 1 != 0,
            loop_profile: flags & 2 != 0,
            active_block: flags & 4 != 0,
            unary: flags & 8 != 0,
            // Every other byte is equivalent because the typed guard compares only i and b.
            left: [b'i', b'b', b'a'][ordinal % 3],
        }
    }

    fn environment(self, ids: &Bindings) -> BTreeMap<u32, Value> {
        BTreeMap::from([
            (ids.opcode, json!(self.opcode)),
            (ids.selected, json!(self.selected)),
            (ids.loops, json!(self.loop_profile)),
            (ids.end, json!(u64::from(self.active_block))),
            (ids.unary, json!(self.unary)),
            (ids.left, json!(self.left)),
        ])
    }

    /// Reference decision table from the archive's two mutable declarations.
    fn selects(self) -> bool {
        matches!((self.opcode, self.left), (b'm', b'i') | (b'n', b'b'))
            && !self.selected
            && self.loop_profile
            && !self.active_block
            && self.unary
    }
}

#[derive(Clone, Serialize)]
struct Certificate {
    query_hash: String,
    guard_results: Vec<bool>,
}

fn issue(query: &Query) -> Result<Certificate> {
    Ok(Certificate {
        query_hash: hash(&(SCHEMA, query))?,
        guard_results: (0..OBSERVATIONS)
            .map(|index| Observation::at(index).selects())
            .collect(),
    })
}

fn replay(expected: &Query, claimed: &Query, certificate: &Certificate) -> Result<(usize, usize)> {
    let exact = hash(&(SCHEMA, expected))?;
    if exact != certificate.query_hash
        || exact != hash(&(SCHEMA, claimed))?
        || certificate.guard_results.len() != OBSERVATIONS
    {
        return Err(validation(
            "stale or incomplete validator mutable-arm certificate",
        ));
    }
    let ids = &claimed.bindings;
    let predicate = S::Return {
        value: guard(&claimed.arm, ids)?.clone(),
    };
    let mut selected = 0;
    let mut writes = 0;
    for (ordinal, &witness) in certificate.guard_results.iter().enumerate() {
        let observation = Observation::at(ordinal);
        let environment = observation.environment(ids);
        let evaluated = evaluate(std::slice::from_ref(&predicate), environment.clone());
        if evaluated != Some(json!(witness)) || witness != observation.selects() {
            return Err(validation(format!(
                "mutable declaration guard differs at row {ordinal}"
            )));
        }
        if !witness {
            continue;
        }
        selected += 1;
        for index in 0..EXTENT {
            for phase in 0..2 {
                let mut cells: Vec<_> = (0..EXTENT).map(|slot| (slot + phase) % 2 == 0).collect();
                let mut initial = environment.clone();
                initial.extend([
                    (ids.kind, json!(b'z')),
                    (ids.index, json!(index)),
                    (ids.mutable, json!(cells)),
                ]);
                let mut expected = initial.clone();
                cells[index] = true;
                expected.extend([
                    (ids.kind, json!(observation.left)),
                    (ids.selected, json!(true)),
                    (ids.mutable, json!(cells)),
                ]);
                let (returned, actual) = run(std::slice::from_ref(&claimed.arm), initial);
                if returned.is_some() || actual != expected {
                    return Err(validation(format!(
                        "mutable declaration writes differ at row {ordinal}, index {index}"
                    )));
                }
                writes += 1;
            }
        }
    }
    Ok((selected, writes))
}

/// Exercise exact replay, withheld observations, substituted effects and re-keyed metadata.
pub(crate) fn check_controls(
    source: &str,
    signature: &FunctionSignature,
    package: &Package,
) -> Result<()> {
    let query = derive(source, signature, package)?;
    let witness = issue(&query)?;
    let (selected, writes) = replay(&query, &query, &witness)?;
    assert_eq!((selected, writes), (2, 1024));
    for (original, replacement) in [
        (
            "opcode == b'n' && left == b'b'",
            "opcode == b'n' && left == b'i'",
        ),
        ("mutable[index] = true;", "mutable[index] = false;"),
    ] {
        let changed = source.replace(original, replacement);
        assert_ne!(changed, source);
        assert!(derive(&changed, signature, package).is_err());
    }

    let mut missing = witness.clone();
    missing.guard_results.pop();
    assert!(replay(&query, &query, &missing).is_err());
    let mut wrong_result = witness.clone();
    let one = wrong_result
        .guard_results
        .iter_mut()
        .find(|value| **value)
        .unwrap();
    *one = false;
    assert!(replay(&query, &query, &wrong_result).is_err());

    let mut stale = query.clone();
    stale.providers[0]["body"] = json!("ff".repeat(32));
    assert!(replay(&query, &stale, &issue(&stale)?).is_err());

    let mut wrong_guard = query.clone();
    let S::If { condition, .. } = &mut wrong_guard.arm else {
        unreachable!()
    };
    *condition = E::Bool { value: true };
    assert!(replay(&wrong_guard, &wrong_guard, &issue(&wrong_guard)?).is_err());

    let mut wrong_slot = query.clone();
    let S::If { then_branch, .. } = &mut wrong_slot.arm else {
        unreachable!()
    };
    let S::Assign {
        place: Place::Element { index, .. },
        ..
    } = &mut then_branch[0]
    else {
        unreachable!()
    };
    **index = E::Binding {
        id: wrong_slot.bindings.end,
    };
    assert!(replay(&wrong_slot, &wrong_slot, &issue(&wrong_slot)?).is_err());

    let mut wrong_order = query.clone();
    let S::If { then_branch, .. } = &mut wrong_order.arm else {
        unreachable!()
    };
    then_branch.swap(0, 1);
    assert!(replay(&wrong_order, &wrong_order, &issue(&wrong_order)?).is_err());

    println!(
        "Exact validator mutable-arm replay {}: {OBSERVATIONS} guard observations, {selected} selections, {writes} complementary state writes",
        witness.query_hash,
    );
    Ok(())
}
