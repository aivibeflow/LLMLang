//! Independent finite observation replay of the validator's two binary opcode arms.

use super::{resolve_providers, Result};
use crate::{callable_source::project_named_byte_body, hash, validation, Package};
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

const SCHEMA: &str = "llmlang-frame-validator-binary-opcodes/v1";
const FLAGS: usize = 5;
const CASES: usize = 256 << FLAGS;
const PREMISES: [&str; 3] = [
    "the preceding checked frame and signed-reader paths supply the opcode and trailing-zero fact",
    "the left and right kind bytes are the existing guarded observations of earlier records",
    "the selected and guard-profile booleans are the exact typed bindings at this dispatch",
];

#[derive(Clone, Serialize)]
struct Bindings {
    selected: u32,
    kind: u32,
    opcode: u32,
    guarded_profile: u32,
    left: u32,
    right: u32,
    trailing_zero: u32,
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
    arms: [(String, S); 2],
    bindings: Bindings,
    premises: [&'static str; 3],
}

fn let_id(statement: &S) -> Result<u32> {
    match statement {
        S::Let { id, .. } => Ok(*id),
        _ => Err(validation("missing validator binary observation binding")),
    }
}

fn derive(source: &str, signature: &FunctionSignature, package: &Package) -> Result<Query> {
    let bad = || validation("changed exact validator binary source or projection");
    if llmlang_spg::function_signature_text(&signature.typed).map_err(validation)? != SIGNATURE {
        return Err(bad());
    }
    let syntax: syn::Block = syn::parse_str(source).map_err(validation)?;
    let body = project_named_byte_body(package, signature.clone(), &syntax)?;
    let ordered_calls = checked_calls(&body).map_err(validation)?;
    let named = NamedFunctionText::render_frame_validator_candidate(&syntax).map_err(validation)?;
    let replay = project_named_byte_body(
        package,
        signature.clone(),
        &syn::parse_str(&named).map_err(validation)?,
    )?;
    if replay != body {
        return Err(bad());
    }
    let provider_edges = resolve_providers(package, BOOTSTRAP_LENGTH_CONTRACT, &ordered_calls)?;
    let providers = provider_edges.iter().map(|edge| {
        let row = &package.tables["functions"][&edge.callee_impl_hash];
        json!({"implementation":edge.callee_impl_hash, "body":row["body_hash"],
            "signature":row["function_signature_hash"], "required_contract":edge.required_contract_hash})
    }).collect();

    let dispatch = checked_dispatch(&body).map_err(validation)?;
    let wire = json!({"body": body});
    let path = |tags: &str| -> Result<(String, S)> {
        let found = dispatch
            .arms
            .iter()
            .find(|arm| arm.opcodes == tags)
            .ok_or_else(bad)?;
        let syntax = wire.pointer(&found.path).ok_or_else(bad)?;
        Ok((found.path.clone(), serde_json::from_value(syntax.clone())?))
    };
    let records = body
        .statements
        .iter()
        .find_map(|statement| match statement {
            S::While { body, .. } => Some(body.as_slice()),
            _ => None,
        })
        .ok_or_else(bad)?;
    let [_, _, _, _, opcode, _, _, _, _, trailing_zero, _, _, left, _, right, ..] = records else {
        return Err(bad());
    };
    let [.., kind, S::Block { statements: arms }, _, _, _, _] = records else {
        return Err(bad());
    };
    let selected = arms.first().ok_or_else(bad)?;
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
        arms: [path("+-*")?, path("<=")?],
        bindings: Bindings {
            selected: let_id(selected)?,
            kind: let_id(kind)?,
            opcode: let_id(opcode)?,
            guarded_profile: let_id(&body.statements[8])?,
            left: let_id(left)?,
            right: let_id(right)?,
            trailing_zero: let_id(trailing_zero)?,
        },
        premises: PREMISES,
    })
}

// The condition IR supports only operators whose observations are all
// represented in the finite partition. Any other operand use fails closed.
enum Predicate {
    Selected,
    GuardedProfile,
    TrailingZero,
    LeftInteger,
    RightInteger,
    OpcodeEquals(u8),
    Not(Box<Self>),
    And(Box<Self>, Box<Self>),
    Or(Box<Self>, Box<Self>),
}

impl Predicate {
    fn from_typed(expression: &E, ids: &Bindings) -> Result<Self> {
        let bad = || validation("unsupported typed condition in validator binary arms");
        let lift = |e: &E| Self::from_typed(e, ids).map(Box::new);
        match expression {
            E::Binding { id } if *id == ids.selected => Ok(Self::Selected),
            E::Binding { id } if *id == ids.guarded_profile => Ok(Self::GuardedProfile),
            E::Binding { id } if *id == ids.trailing_zero => Ok(Self::TrailingZero),
            E::LogicalNot { operand } => Ok(Self::Not(lift(operand)?)),
            E::LogicalAnd { left, right } => Ok(Self::And(lift(left)?, lift(right)?)),
            E::LogicalOr { left, right } => Ok(Self::Or(lift(left)?, lift(right)?)),
            E::Compare {
                operator: Comparison::Equal,
                left,
                right,
            } => {
                let E::Binding { id } = left.as_ref() else {
                    return Err(bad());
                };
                let byte = literal_byte(right).ok_or_else(bad)?;
                match *id {
                    id if id == ids.opcode => Ok(Self::OpcodeEquals(byte)),
                    id if id == ids.left && byte == b'i' => Ok(Self::LeftInteger),
                    id if id == ids.right && byte == b'i' => Ok(Self::RightInteger),
                    _ => Err(bad()),
                }
            }
            _ => Err(bad()),
        }
    }

    fn evaluate(&self, input: Input) -> bool {
        match self {
            Self::Selected => input.selected,
            Self::GuardedProfile => input.guarded_profile,
            Self::TrailingZero => input.trailing_zero,
            Self::LeftInteger => input.left_integer,
            Self::RightInteger => input.right_integer,
            Self::OpcodeEquals(byte) => input.opcode == *byte,
            Self::Not(operand) => !operand.evaluate(input),
            Self::And(left, right) => left.evaluate(input) && right.evaluate(input),
            Self::Or(left, right) => left.evaluate(input) || right.evaluate(input),
        }
    }
}

fn literal_byte(e: &E) -> Option<u8> {
    match e {
        E::Integer {
            ty: ScalarType::U8,
            value,
        } => value.parse().ok(),
        _ => None,
    }
}

struct Arm {
    condition: Predicate,
    result_kind: u8,
}

impl Arm {
    fn from_typed(statement: &S, bindings: &Bindings) -> Result<Self> {
        let bad = || validation("changed validator binary state effect");
        let S::If {
            condition,
            then_branch,
            else_branch,
        } = statement
        else {
            return Err(bad());
        };
        let [S::Assign {
            place: Place::Local { id: kind },
            value,
        }, S::Assign {
            place: Place::Local { id: selected },
            value: E::Bool { value: true },
        }] = then_branch.as_slice()
        else {
            return Err(bad());
        };
        if !else_branch.is_empty() || *kind != bindings.kind || *selected != bindings.selected {
            return Err(bad());
        }
        Ok(Self {
            condition: Predicate::from_typed(condition, bindings)?,
            result_kind: literal_byte(value).ok_or_else(bad)?,
        })
    }
}

#[derive(Clone, Copy)]
struct Input {
    opcode: u8,
    selected: bool,
    guarded_profile: bool,
    trailing_zero: bool,
    left_integer: bool,
    right_integer: bool,
}

fn case(ordinal: usize) -> Input {
    let bit = |number: u32| ordinal & (1usize << number) != 0usize;
    Input {
        opcode: (ordinal >> FLAGS) as u8,
        selected: bit(0),
        guarded_profile: bit(1),
        trailing_zero: bit(2),
        left_integer: bit(3),
        right_integer: bit(4),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
enum Transition {
    Preserve,
    SelectKind(u8),
}

fn execute(arms: &[Arm; 2], mut input: Input) -> Result<Transition> {
    let mut outcome = Transition::Preserve;
    for arm in arms {
        if arm.condition.evaluate(input) {
            if outcome != Transition::Preserve {
                return Err(validation("validator binary dispatch selected two arms"));
            }
            outcome = Transition::SelectKind(arm.result_kind);
            input.selected = true;
        }
    }
    Ok(outcome)
}

/// Reference rules for the two binary families, independent of typed branch structure.
fn specification(input: Input) -> Transition {
    if input.selected || !input.trailing_zero || !input.left_integer || !input.right_integer {
        return Transition::Preserve;
    }
    match input.opcode {
        b'+' | b'-' | b'*' => Transition::SelectKind(b'i'),
        b'<' | b'=' if input.guarded_profile => Transition::SelectKind(b'b'),
        _ => Transition::Preserve,
    }
}

#[derive(Clone, Serialize)]
struct Certificate {
    query_hash: String,
    transitions: Vec<Transition>,
}

fn issue(query: &Query) -> Result<Certificate> {
    Ok(Certificate {
        query_hash: hash(&(SCHEMA, query))?,
        transitions: (0..CASES)
            .map(|ordinal| specification(case(ordinal)))
            .collect(),
    })
}

fn replay(expected: &Query, claimed: &Query, certificate: &Certificate) -> Result<()> {
    let identity = hash(&(SCHEMA, expected))?;
    if identity != certificate.query_hash
        || identity != hash(&(SCHEMA, claimed))?
        || certificate.transitions.len() != CASES
    {
        return Err(validation(
            "stale or incomplete validator binary certificate",
        ));
    }
    let [first, second] = &claimed.arms;
    let arms = [
        Arm::from_typed(&first.1, &claimed.bindings)?,
        Arm::from_typed(&second.1, &claimed.bindings)?,
    ];
    for (ordinal, &witness) in certificate.transitions.iter().enumerate() {
        let input = case(ordinal);
        if witness != specification(input) || execute(&arms, input)? != witness {
            return Err(validation(format!(
                "validator binary transition differs at row {ordinal}"
            )));
        }
    }
    Ok(())
}

fn evidence(query: &Query, certificate: &Certificate) -> Value {
    let integer = certificate
        .transitions
        .iter()
        .filter(|&&step| step == Transition::SelectKind(b'i'))
        .count();
    let boolean = certificate
        .transitions
        .iter()
        .filter(|&&step| step == Transition::SelectKind(b'b'))
        .count();
    json!({
        "status":"CHECKED_BINARY_ARMS_UNDER_OBSERVATION_PREMISES",
        "query_hash":certificate.query_hash,
        "body_hash":query.body_hash,
        "scope":"canonical AST arms only",
        "arm_paths":query.arms.iter().map(|(path, _)| path).collect::<Vec<_>>(),
        "cases":CASES,
        "preserved":CASES - integer - boolean,
        "selected_integer":integer,
        "selected_boolean":boolean,
        "premises":query.premises,
    })
}

/// Check the exact source, typed observation partition and binary arm transitions.
pub(crate) fn check(
    source: &str,
    signature: &FunctionSignature,
    package: &Package,
) -> Result<Value> {
    let query = derive(source, signature, package)?;
    let certificate = issue(&query)?;
    replay(&query, &query, &certificate)?;
    Ok(evidence(&query, &certificate))
}

/// Exercise missing witness rows, stale identities and independently re-keyed semantic mutations.
#[cfg(test)]
pub(crate) fn check_controls(
    source: &str,
    signature: &FunctionSignature,
    package: &Package,
) -> Result<()> {
    let report = check(source, signature, package)?;
    assert_eq!(report["cases"], 8192);
    assert_eq!(report["preserved"], 8184);
    assert_eq!(report["selected_integer"], 6);
    assert_eq!(report["selected_boolean"], 2);
    let query = derive(source, signature, package)?;
    let certificate = issue(&query)?;

    let mut incomplete = certificate.clone();
    incomplete.transitions.pop();
    assert!(replay(&query, &query, &incomplete).is_err());
    let mut changed_observation = certificate.clone();
    let picked = changed_observation
        .transitions
        .iter_mut()
        .find(|step| **step == Transition::SelectKind(b'b'))
        .unwrap();
    *picked = Transition::SelectKind(b'i');
    assert!(replay(&query, &query, &changed_observation).is_err());

    let mut stale_provider = query.clone();
    stale_provider.providers[0]["body"] = json!("ff".repeat(32));
    assert!(replay(&query, &stale_provider, &issue(&stale_provider)?).is_err());

    let mut wrong_result = query.clone();
    let S::If { then_branch, .. } = &mut wrong_result.arms[1].1 else {
        unreachable!()
    };
    let S::Assign { value, .. } = &mut then_branch[0] else {
        unreachable!()
    };
    *value = E::Integer {
        ty: ScalarType::U8,
        value: b'i'.to_string(),
    };
    assert!(replay(&wrong_result, &wrong_result, &issue(&wrong_result)?).is_err());

    let mut wrong_order = query.clone();
    let S::If { then_branch, .. } = &mut wrong_order.arms[0].1 else {
        unreachable!()
    };
    then_branch.swap(0, 1);
    assert!(replay(&wrong_order, &wrong_order, &issue(&wrong_order)?).is_err());

    let mut wrong_gate = query.clone();
    let S::If { condition, .. } = &mut wrong_gate.arms[1].1 else {
        unreachable!()
    };
    *condition = E::LogicalOr {
        left: Box::new(condition.clone()),
        right: Box::new(E::Compare {
            operator: Comparison::Equal,
            left: Box::new(E::Binding {
                id: query.bindings.opcode,
            }),
            right: Box::new(E::Integer {
                ty: ScalarType::U8,
                value: b'<'.to_string(),
            }),
        }),
    };
    assert!(replay(&wrong_gate, &wrong_gate, &issue(&wrong_gate)?).is_err());
    println!(
        "Exact validator binary opcode semantic proof {}",
        report["query_hash"]
    );
    Ok(())
}
