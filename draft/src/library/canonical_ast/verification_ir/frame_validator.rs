//! Structured verification IR for the exact ordinary Linux frame validator.

use super::{project_entry_slice_length, EntrySliceLength};
use crate::{
    canonical_ast::{
        frame_validator::{dispatch, state, vir_prefix, ordinary_frame_body_hash},
        AstEnvelope, BodyType, CheckedArithmetic, Comparison, ConversionMode, DirectCall,
        DirectCallSignature, Expression as E, LoopDirection, Place, ScalarType, Statement as S,
    },
    invalid, FunctionSignature, Result,
};
use serde::Serialize;

mod correspondence;
pub mod entry_composition;
mod ranges;
mod source_check;

pub use correspondence::check_entry_deductions;

/// Operations retain their source evaluation order. A branch evaluates its
/// condition once and only evaluates the selected term.
#[derive(Serialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum Term<'a> {
    Atom { value: &'a E },
    EntryLength { loan: EntrySliceLength },
    Read { base: Box<Self>, index: Box<Self> },
    Array { elements: Vec<Self> },
    Convert { source: ScalarType, target: ScalarType, mode: ConversionMode, operand: Box<Self> },
    Compare { operator: Comparison, left: Box<Self>, right: Box<Self> },
    Arithmetic { operator: CheckedArithmetic, left: Box<Self>, right: Box<Self> },
    Select { condition: Box<Self>, on_true: Box<Self>, on_false: Box<Self> },
    Call { reference: &'a DirectCall, signature: &'a DirectCallSignature, arguments: Vec<Self> },
}

#[derive(Serialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum Operation<'a> {
    Bind { id: u32, ty: &'a BodyType, value: Term<'a>, joins: bool },
    SetLocal { id: u32, value: Term<'a> },
    SetElement { base: Term<'a>, index: Term<'a>, value: Term<'a> },
    Scope { body: Vec<Instruction<'a>> },
    Branch { condition: Term<'a>, on_true: Vec<Instruction<'a>>, on_false: Vec<Instruction<'a>> },
    While { condition: Term<'a>, body: Vec<Instruction<'a>>, rank: Rank },
    Return { value: Term<'a> },
}

#[derive(Serialize)]
struct Instruction<'a> {
    source: String,
    #[serde(flatten)]
    operation: Operation<'a>,
}

/// Mathematical rank bound minus counter, measured on continuing edges.
#[derive(Serialize)]
struct Rank {
    counter: u32,
    bound: u32,
    width: u8,
}

#[derive(Serialize)]
struct Site {
    source: String,
    kind: &'static str,
}

#[derive(Default)]
struct Lower<'a> {
    obligations: Vec<Site>,
    calls: Vec<(&'a DirectCall, String)>,
    loops: Vec<String>,
}

static TRUE: E = E::Bool { value: true };
static FALSE: E = E::Bool { value: false };

impl<'a> Lower<'a> {
    fn obligation(&mut self, source: &str, kind: &'static str) {
        self.obligations.push(Site { source: source.into(), kind });
    }

    fn term(&mut self, expr: &'a E, source: &str) -> Result<Term<'a>> {
        let mut child = |expr, field| self.term(expr, &format!("{source}/{field}")).map(Box::new);
        let term = match expr {
            E::Bool { .. } | E::I64 { .. } | E::Integer { .. } | E::Binding { .. } =>
                Term::Atom { value: expr },
            E::Index { base, index } => {
                let term = Term::Read { base: child(base, "base")?, index: child(index, "index")? };
                self.obligation(source, "read_bounds");
                term
            }
            E::ArrayLiteral { elements, .. } => Term::Array {
                elements: elements.iter().enumerate().map(|(id, item)| {
                    self.term(item, &format!("{source}/elements/{id}"))
                }).collect::<Result<_>>()?,
            },
            E::IntegerConversion { source: from, target, mode, operand } => {
                let term = Term::Convert { source: *from, target: *target, mode: *mode, operand: child(operand, "operand")? };
                let ConversionMode::Proof = mode else {
                    return Err(invalid("ordinary validator VIR requires proof conversions"));
                };
                self.obligation(source, "conversion_range");
                term
            }
            E::Compare { operator, left, right } => Term::Compare {
                operator: *operator, left: child(left, "left")?, right: child(right, "right")?,
            },
            E::CheckedArithmetic { operator, left, right } => {
                let term = Term::Arithmetic {
                    operator: *operator, left: child(left, "left")?, right: child(right, "right")?,
                };
                self.obligation(source, "checked_arithmetic");
                term
            }
            E::LogicalAnd { left, right } => Term::Select {
                condition: child(left, "left")?, on_true: child(right, "right")?,
                on_false: Box::new(Term::Atom { value: &FALSE }),
            },
            E::LogicalOr { left, right } => Term::Select {
                condition: child(left, "left")?, on_true: Box::new(Term::Atom { value: &TRUE }),
                on_false: child(right, "right")?,
            },
            E::LogicalNot { operand } => Term::Select {
                condition: child(operand, "operand")?, on_true: Box::new(Term::Atom { value: &FALSE }),
                on_false: Box::new(Term::Atom { value: &TRUE }),
            },
            E::DirectCall { reference, signature, arguments } => {
                let arguments = arguments.iter().enumerate().map(|(id, argument)| {
                    self.term(argument, &format!("{source}/arguments/{id}"))
                }).collect::<Result<_>>()?;
                self.calls.push((reference, source.into()));
                self.obligation(source, "provider_conformance_and_return");
                Term::Call { reference, signature, arguments }
            }
            _ => return Err(invalid(format!("unsupported ordinary validator VIR expression at {source}"))),
        };
        Ok(term)
    }

    fn block(&mut self, statements: &'a [S], parent: &str, start: usize) -> Result<Vec<Instruction<'a>>> {
        statements.iter().enumerate().map(|(index, stmt)| {
            self.instruction(stmt, format!("{parent}/{}", index + start))
        }).collect()
    }

    fn instruction(&mut self, stmt: &'a S, source: String) -> Result<Instruction<'a>> {
        let operation = match stmt {
            S::Let { id, ty, initializer } | S::TempLet { id, ty, initializer } => Operation::Bind {
                id: *id, ty, value: self.term(initializer, &format!("{source}/initializer"))?,
                joins: matches!(stmt, S::TempLet { .. }),
            },
            S::Assign { place: Place::Local { id }, value } => Operation::SetLocal {
                id: *id, value: self.term(value, &format!("{source}/value"))?,
            },
            S::Assign { place: Place::Element { base, index }, value } => {
                // Assignment evaluates its value before resolving the destination.
                let value = self.term(value, &format!("{source}/value"))?;
                let base = self.term(base, &format!("{source}/place/base"))?;
                let index = self.term(index, &format!("{source}/place/index"))?;
                self.obligation(&format!("{source}/place"), "write_bounds");
                Operation::SetElement { base, index, value }
            }
            S::Block { statements } => Operation::Scope {
                body: self.block(statements, &format!("{source}/statements"), 0)?,
            },
            S::If { condition, then_branch, else_branch } => Operation::Branch {
                condition: self.term(condition, &format!("{source}/condition"))?,
                on_true: self.block(then_branch, &format!("{source}/then_branch"), 0)?,
                on_false: self.block(else_branch, &format!("{source}/else_branch"), 0)?,
            },
            S::While { condition, body, measure } => {
                let E::Binding { id: bound } = measure.bound else {
                    return Err(invalid("ordinary validator VIR requires a binding as the loop bound"));
                };
                if measure.direction != LoopDirection::IncrementToBound {
                    return Err(invalid("ordinary validator VIR requires an increasing loop counter"));
                }
                self.loops.push(source.clone());
                for kind in ["loop_initialization", "loop_preservation", "loop_exit", "loop_decrease"] {
                    self.obligation(&source, kind);
                }
                Operation::While {
                    condition: self.term(condition, &format!("{source}/condition"))?,
                    body: self.block(body, &format!("{source}/body"), 0)?,
                    rank: Rank { counter: measure.counter, bound, width: 64 },
                }
            }
            S::Return { value } => {
                let value = self.term(value, &format!("{source}/value"))?;
                self.obligation(&source, "boolean_outcome");
                Operation::Return { value }
            }
            _ => return Err(invalid(format!("unsupported ordinary validator VIR statement at {source}"))),
        };
        Ok(Instruction { source, operation })
    }
}

/// A typed verification view. Its sites are obligation inputs awaiting
/// symbolic state and resolved provider proofs.
#[derive(Serialize)]
pub struct FrameVir<'a> {
    schema_version: u32,
    parameters: &'a [BodyType],
    result: &'a BodyType,
    entry: Vec<Instruction<'a>>,
    entry_narrowing: EntryNarrowing,
    state: state::LoopState,
    bounded_state: state::StateFact,
    dispatch: dispatch::DispatchFact,
    obligations: Vec<Site>,
    calls: Vec<(&'a DirectCall, String)>,
}

#[derive(Serialize)]
struct EntryNarrowing {
    source: &'static str,
    premise: &'static str,
    obligation: vir_prefix::extent::NarrowingVc,
    interval: vir_prefix::extent::CheckedNarrowing,
}

impl FrameVir<'_> {
    pub fn calls(&self) -> impl Iterator<Item = (&DirectCall, &str)> {
        self.calls.iter().map(|(reference, source)| (*reference, source.as_str()))
    }
}

/// Derive typed verification operations from the canonical named-body replay.
pub fn project<'a>(
    body: &'a AstEnvelope,
    signature: &FunctionSignature,
    target: (&str, &str),
) -> Result<FrameVir<'a>> {
    let length = project_entry_slice_length(body, signature, target)?;
    lower(body, length)
}

/// Construct fresh terms from a named source replay, independently of the
/// Linux entry point. Keep this internal to the selected-provider checker.
pub(crate) fn project_language<'a>(
    body: &'a AstEnvelope,
    signature: &FunctionSignature,
) -> Result<FrameVir<'a>> {
    let length = super::typed_entry_length(body, signature, || invalid("invalid source entry loan"))?;
    lower(body, length)
}

fn lower(body: &AstEnvelope, length: EntrySliceLength) -> Result<FrameVir<'_>> {
    if body.body.body_hash()? != ordinary_frame_body_hash() {
        return Err(invalid("ordinary validator VIR requires the exact typed body"));
    }
    let state = state::project_loop_state(&body.body)?;
    let dispatch = dispatch::checked_ordinary_dispatch(&body.body)?;
    let extent = vir_prefix::project(&body.body)?;
    let obligation = vir_prefix::extent::generate(&extent, length.clone());
    let entry_narrowing = EntryNarrowing {
        source: "/body/statements/2/initializer",
        premise: vir_prefix::extent::PREMISE,
        interval: vir_prefix::extent::check(&body.body, &obligation)?,
        obligation,
    };
    let S::Let { id, ty, .. } = &body.body.statements[0] else {
        return Err(invalid("ordinary validator VIR requires an entry length binding"));
    };
    let mut lower = Lower::default();
    let mut entry = vec![Instruction {
        source: "/body/statements/0".into(),
        operation: Operation::Bind {
            id: *id,
            ty,
            value: Term::EntryLength { loan: length },
            joins: false,
        },
    }];
    entry.extend(lower.block(&body.body.statements[1..], "/body/statements", 1)?);
    if lower.loops != [state.record.statement.as_str(), state.clearing.statement.as_str()] {
        return Err(invalid("ordinary validator VIR did not preserve both loop paths"));
    }
    Ok(FrameVir {
        schema_version: 1,
        parameters: &body.body.parameters,
        result: &body.body.result,
        entry,
        entry_narrowing,
        state,
        bounded_state: state::checked_ordinary_state(&body.body)?,
        dispatch,
        obligations: lower.obligations,
        calls: lower.calls,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn indexed_right_operand_stays_in_its_short_circuit_branch() -> Result<()> {
        let condition = Box::new(E::Binding { id: 1 });
        let right = Box::new(E::Compare {
            operator: Comparison::Equal,
            left: Box::new(E::Index {
                base: Box::new(E::Binding { id: 0 }),
                index: Box::new(E::Integer { ty: ScalarType::Usize, value: "2".into() }),
            }),
            right: Box::new(E::Integer { ty: ScalarType::U8, value: "0".into() }),
        });
        let and = E::LogicalAnd { left: condition.clone(), right: right.clone() };
        let or = E::LogicalOr { left: condition, right };
        for (expression, selected, skipped, skip_value) in [
            (&and, "on_true", "on_false", false),
            (&or, "on_false", "on_true", true),
        ] {
            let mut lowering = Lower::default();
            let term = serde_json::to_value(lowering.term(expression, "/condition")?)?;
            assert_eq!(term["condition"], json!({"op":"atom","value":{"kind":"binding","id":1}}));
            assert_eq!(term[selected]["left"]["op"], "read");
            assert_eq!(term[skipped], json!({"op":"atom","value":{"kind":"bool","value":skip_value}}));
            assert_eq!(serde_json::to_value(&lowering.obligations)?, json!([
                {"source":"/condition/right/left","kind":"read_bounds"}
            ]));
        }
        Ok(())
    }
}
