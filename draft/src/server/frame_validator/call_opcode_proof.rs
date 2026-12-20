//! Check the validator's C arm over a complete quotient of its typed observations.

use super::{resolve_providers, Result};
use crate::{callable_source::project_named_byte_body, hash, validation, Package};
use llmlang_spg::{
    canonical_ast::{
        frame_validator::{checked_calls, dispatch::checked_dispatch, SIGNATURE},
        BodyType, Comparison, DirectCall, Expression as E, Place, ScalarType, Statement as S,
        BOOTSTRAP_LENGTH_CONTRACT,
    },
    named_function_text::NamedFunctionText,
    FunctionSignature,
};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;

const SCHEMA: &str = "llmlang-frame-validator-call-opcode/v1";
const FLAG_COUNT: usize = 10;
const CASES: usize = 4 << FLAG_COUNT;

#[derive(Clone, Serialize)]
struct Bindings {
    selected: u32,
    opcode: u32,
    wide: u32,
    first: u32,
    last_zero: u32,
    second: u32,
    third: u32,
    right: u32,
    current: u32,
    kinds: u32,
    output: u32,
    callee_arity: u32,
}

#[derive(Clone, Serialize)]
struct Query {
    source_hash: String,
    named_source_hash: String,
    body_hash: String,
    ordered_calls: [DirectCall; 5],
    providers: Vec<Value>,
    manifest_scope: (String, String),
    signature: &'static str,
    provided_contract: &'static str,
    target_scope: (&'static str, &'static str),
    arm_path: String,
    arm: S,
    bindings: Bindings,
    premises: [&'static str; 3],
}

fn binding_id(statement: &S) -> Result<u32> {
    match statement {
        S::Let { id, .. } => Ok(*id),
        _ => Err(validation("missing validator C observation binding")),
    }
}

fn derive(source: &str, signature: &FunctionSignature, package: &Package) -> Result<Query> {
    let reject = || validation("changed exact validator C source or projection");
    if llmlang_spg::function_signature_text(&signature.typed).map_err(validation)? != SIGNATURE {
        return Err(reject());
    }
    let syntax: syn::Block = syn::parse_str(source).map_err(validation)?;
    let body = project_named_byte_body(package, signature.clone(), &syntax)?;
    let ordered_calls = checked_calls(&body).map_err(validation)?;
    let named = NamedFunctionText::render_frame_validator_candidate(&syntax).map_err(validation)?;
    let canonical: syn::Block = syn::parse_str(&named).map_err(validation)?;
    if project_named_byte_body(package, signature.clone(), &canonical)? != body {
        return Err(reject());
    }
    let providers = resolve_providers(package, BOOTSTRAP_LENGTH_CONTRACT, &ordered_calls)?
        .iter().map(|call| {
            let row = &package.tables["functions"][&call.callee_impl_hash];
            json!({"implementation": call.callee_impl_hash, "body": row["body_hash"],
                   "signature": row["function_signature_hash"], "required_contract": call.required_contract_hash})
        }).collect();
    let dispatch = checked_dispatch(&body).map_err(validation)?;
    let arm_path = dispatch
        .arms
        .iter()
        .find(|arm| arm.opcodes == "C")
        .ok_or_else(reject)?
        .path
        .clone();
    let wire = json!({"body": body});
    let arm = serde_json::from_value(wire.pointer(&arm_path).ok_or_else(reject)?.clone())?;
    let (position, records, current) = body
        .statements
        .iter()
        .enumerate()
        .find_map(|(pos, statement)| match statement {
            S::While { body, measure, .. } => Some((pos, body, measure.counter)),
            _ => None,
        })
        .ok_or_else(reject)?;
    let [.., kinds, _, _, _, _, _, _] = &body.statements[..position] else {
        return Err(reject());
    };
    let [_, _, _, _, opcode, first, second, third, last_zero, _, _, _, _, _, right, ..] =
        records.as_slice()
    else {
        return Err(reject());
    };
    let [.., output, S::Block { statements: arms }, _, _, _, _] = records.as_slice() else {
        return Err(reject());
    };
    let selected = arms.first().ok_or_else(reject)?;
    Ok(Query {
        source_hash: hash(&("llmlang-validator-source/v1", source))?,
        named_source_hash: hash(&("llmlang-validator-named/v1", named))?,
        body_hash: body.body_hash().map_err(validation)?,
        ordered_calls,
        providers,
        manifest_scope: (package.manifest.language_version.clone(), package.manifest.language_component_registry_digest.clone()),
        signature: SIGNATURE,
        provided_contract: BOOTSTRAP_LENGTH_CONTRACT,
        target_scope: ("", ""),
        arm_path,
        arm,
        bindings: Bindings {
            selected: binding_id(selected)?, opcode: binding_id(opcode)?, wide: binding_id(&body.statements[4])?,
            first: binding_id(first)?, last_zero: binding_id(last_zero)?, second: binding_id(second)?,
            third: binding_id(third)?, right: binding_id(right)?, current, kinds: binding_id(kinds)?,
            output: binding_id(output)?, callee_arity: 1,
        },
        premises: [
            "the earlier guard and provider paths supply this record's typed observations",
            "right is the existing guarded second-operand kind and third-kind is observed only at a prior slot",
            "the quotient includes conservative combinations; arm skipping does not model the outer dispatch fallback",
        ],
    })
}

#[derive(Clone, Copy)]
struct Input {
    arity: u8,
    selected: bool,
    opcode_c: bool,
    wide: bool,
    first_zero: bool,
    last_zero: bool,
    second_zero: bool,
    third_zero: bool,
    right_int: bool,
    third_prior: bool,
    third_int: bool,
}

fn case(ordinal: usize) -> Input {
    let bit = |number: u32| (ordinal & (1_usize << number)) != 0;
    Input {
        arity: [0, 1, 2, 255][ordinal >> FLAG_COUNT],
        selected: bit(0),
        opcode_c: bit(1),
        wide: bit(2),
        first_zero: bit(3),
        last_zero: bit(4),
        second_zero: bit(5),
        third_zero: bit(6),
        right_int: bit(7),
        third_prior: bit(8),
        third_int: bit(9),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Effect {
    Skipped,
    Rejected,
    SelectedInteger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
struct Outcome {
    effect: Effect,
    third_reads: u8,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Write {
    Kind,
    Selected,
}

/// Independent contract for the C arm over its observable predicates.
fn oracle(c: Input) -> Outcome {
    if c.selected || !c.opcode_c || !c.wide || !c.first_zero || !c.last_zero {
        return Outcome {
            effect: Effect::Skipped,
            third_reads: 0,
        };
    }
    let (accept, third_reads) = match c.arity {
        0 => (c.second_zero && c.third_zero, 0),
        1 => (c.right_int && c.third_zero, 0),
        2 if c.right_int && c.third_prior => (c.third_int, 1),
        _ => (false, 0),
    };
    Outcome {
        effect: if accept {
            Effect::SelectedInteger
        } else {
            Effect::Rejected
        },
        third_reads,
    }
}

fn binding(expression: &E) -> Option<u32> {
    if let E::Binding { id } = expression {
        Some(*id)
    } else {
        None
    }
}

fn integer(expression: &E, ty: ScalarType) -> Option<u8> {
    match expression {
        E::Integer { ty: actual, value } if *actual == ty => value.parse().ok(),
        _ => None,
    }
}

struct Replay<'a> {
    input: Input,
    ids: &'a Bindings,
    booleans: BTreeMap<u32, bool>,
    writes: Vec<Write>,
    reads: u8,
}

impl Replay<'_> {
    /// Refuse every scalar operation outside the stated quotient, even for a matching value.
    fn evaluate(&mut self, expression: &E) -> Result<bool> {
        let reject = || validation("unsupported observation in the validator C quotient");
        let v = self.input;
        let id = self.ids;
        match expression {
            E::Bool { value } => Ok(*value),
            E::Binding { id: key } if *key == id.selected => Ok(v.selected),
            E::Binding { id: key } if *key == id.wide => Ok(v.wide),
            E::Binding { id: key } if *key == id.last_zero => Ok(v.last_zero),
            E::Binding { id: key } => self.booleans.get(key).copied().ok_or_else(reject),
            E::LogicalNot { operand } => Ok(!self.evaluate(operand)?),
            E::LogicalAnd { left, right } => Ok(self.evaluate(left)? && self.evaluate(right)?),
            E::Compare {
                operator: Comparison::Less,
                left,
                right,
            } if binding(left) == Some(id.third) && binding(right) == Some(id.current) => {
                Ok(v.third_prior)
            }
            E::Compare {
                operator: Comparison::Equal,
                left,
                right,
            } => {
                let variable = binding(left);
                let u8_value = integer(right, ScalarType::U8);
                let zero = integer(right, ScalarType::Usize) == Some(0);
                match variable {
                    Some(key) if key == id.callee_arity && matches!(u8_value, Some(0..=2)) => {
                        Ok(u8_value == Some(v.arity))
                    }
                    Some(key) if key == id.opcode && u8_value == Some(b'C') => Ok(v.opcode_c),
                    Some(key) if key == id.right && u8_value == Some(b'i') => Ok(v.right_int),
                    Some(key) if key == id.first && zero => Ok(v.first_zero),
                    Some(key) if key == id.second && zero => Ok(v.second_zero),
                    Some(key) if key == id.third && zero => Ok(v.third_zero),
                    None if matches!(left.as_ref(), E::Index {base, index}
                        if binding(base) == Some(id.kinds) && binding(index) == Some(id.third))
                        && u8_value == Some(b'i')
                        && v.third_prior =>
                    {
                        self.reads = self.reads.checked_add(1).ok_or_else(reject)?;
                        Ok(v.third_int)
                    }
                    _ => Err(reject()),
                }
            }
            _ => Err(reject()),
        }
    }

    fn steps(&mut self, statements: &[S]) -> Result<bool> {
        for statement in statements {
            match statement {
                S::If {
                    condition,
                    then_branch,
                    else_branch,
                } => {
                    let chosen = if self.evaluate(condition)? {
                        then_branch
                    } else {
                        else_branch
                    };
                    if !self.steps(chosen)? {
                        return Ok(false);
                    }
                }
                S::Let {
                    id,
                    ty: BodyType::Scalar(ScalarType::Bool),
                    initializer,
                }
                | S::TempLet {
                    id,
                    ty: BodyType::Scalar(ScalarType::Bool),
                    initializer,
                } => {
                    let value = self.evaluate(initializer)?;
                    if self.booleans.insert(*id, value).is_some() {
                        return Err(validation("rebound temporary in the validator C arm"));
                    }
                }
                S::Return {
                    value: E::Bool { value: false },
                } => return Ok(false),
                S::Assign {
                    place: Place::Local { id },
                    value,
                } if *id == self.ids.output && integer(value, ScalarType::U8) == Some(b'i') => {
                    self.writes.push(Write::Kind);
                }
                S::Assign {
                    place: Place::Local { id },
                    value: E::Bool { value: true },
                } if *id == self.ids.selected => self.writes.push(Write::Selected),
                _ => return Err(validation("unsupported effect in the validator C quotient")),
            }
        }
        Ok(true)
    }
}

fn execute(arm: &S, bindings: &Bindings, input: Input) -> Result<Outcome> {
    let mut replay = Replay {
        input,
        ids: bindings,
        booleans: BTreeMap::new(),
        writes: Vec::new(),
        reads: 0,
    };
    let continuing = replay.steps(std::slice::from_ref(arm))?;
    let effect = match (continuing, replay.writes.as_slice()) {
        (true, []) => Effect::Skipped,
        (false, []) => Effect::Rejected,
        (true, [Write::Kind, Write::Selected]) => Effect::SelectedInteger,
        _ => return Err(validation("validator C selected-state writes differ")),
    };
    Ok(Outcome {
        effect,
        third_reads: replay.reads,
    })
}

#[derive(Clone, Serialize)]
struct Certificate {
    query_hash: String,
    outcomes: Vec<Outcome>,
}

fn issue(query: &Query) -> Result<Certificate> {
    Ok(Certificate {
        query_hash: hash(&(SCHEMA, query))?,
        outcomes: (0..CASES).map(|ordinal| oracle(case(ordinal))).collect(),
    })
}

fn replay(expected: &Query, candidate: &Query, certificate: &Certificate) -> Result<()> {
    let query_hash = hash(&(SCHEMA, expected))?;
    if query_hash != certificate.query_hash
        || query_hash != hash(&(SCHEMA, candidate))?
        || certificate.outcomes.len() != CASES
    {
        return Err(validation(
            "stale or incomplete validator C semantic certificate",
        ));
    }
    for (ordinal, expected) in certificate.outcomes.iter().enumerate() {
        if execute(&candidate.arm, &candidate.bindings, case(ordinal))? != *expected {
            return Err(validation(format!(
                "validator C observation differs at partition row {ordinal}"
            )));
        }
    }
    Ok(())
}

/// Check every partition row and reject altered semantics, coverage and identities.
pub(crate) fn check_controls(
    source: &str,
    signature: &FunctionSignature,
    package: &Package,
) -> Result<()> {
    let query = derive(source, signature, package)?;
    let certificate = issue(&query)?;
    replay(&query, &query, &certificate)?;
    assert_eq!(certificate.outcomes.len(), 4096);
    let count = |effect| {
        certificate
            .outcomes
            .iter()
            .filter(|outcome| outcome.effect == effect)
            .count()
    };
    assert_eq!(
        (
            count(Effect::Skipped),
            count(Effect::Rejected),
            count(Effect::SelectedInteger)
        ),
        (3968, 108, 20)
    );
    assert_eq!(
        certificate
            .outcomes
            .iter()
            .filter(|row| row.third_reads != 0)
            .count(),
        8
    );

    // Re-keyed claim changes must never become a query for the original exact source.
    let mut stale = query.clone();
    stale.providers[0]["body"] = json!("ff".repeat(32));
    assert!(replay(&query, &stale, &issue(&stale)?).is_err());
    let formatted = derive(&format!("{source}\n"), signature, package)?;
    assert_eq!(query.body_hash, formatted.body_hash);
    assert_eq!(query.named_source_hash, formatted.named_source_hash);
    assert!(replay(&formatted, &query, &certificate).is_err());
    let mut absent_row = certificate.clone();
    absent_row.outcomes.pop();
    assert!(replay(&query, &query, &absent_row).is_err());
    let mut wrong_read = certificate.clone();
    let observed = wrong_read
        .outcomes
        .iter_mut()
        .find(|row| row.third_reads > 0)
        .unwrap();
    observed.third_reads = 0;
    assert!(replay(&query, &query, &wrong_read).is_err());

    // Independently prove that re-keying a semantic edit cannot fool the checker even when
    // the isolated mutant is presented as its own claim instead of the authentic projection.
    let mut forced_rejection = query.clone();
    let S::If { then_branch, .. } = &mut forced_rejection.arm else {
        unreachable!()
    };
    then_branch.clear();
    then_branch.push(S::Return {
        value: E::Bool { value: false },
    });
    assert!(replay(
        &forced_rejection,
        &forced_rejection,
        &issue(&forced_rejection)?
    )
    .is_err());

    for (original, replacement) in [
        (
            "0 => second == 0 && third == 0",
            "0 => second == 1 && third == 0",
        ),
        (
            "2 => right == b'i' && third < index",
            "2 => right == b'i' && third <= index",
        ),
        ("match callee_arity", "match arity"),
    ] {
        let mutated = source.replacen(original, replacement, 1);
        assert_ne!(mutated, source, "missing C source control {original}");
        assert!(derive(&mutated, signature, package).is_err());
    }
    println!(
        "Exact validator C opcode semantic proof {}",
        certificate.query_hash
    );
    Ok(())
}
