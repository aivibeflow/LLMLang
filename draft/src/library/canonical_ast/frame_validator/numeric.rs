//! Extract the checked numeric operations of the exact validator.
use super::{
    checked_calls, CheckedArithmetic, Comparison, ConversionMode, Expression, ScalarBody,
    ScalarType, Statement,
};
use crate::canonical_ast::{signed_opcode, stride_outcome, BodyType, Pattern};
use crate::{invalid, Result};
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Site {
    pub path: String,
    pub operation: Operation,
    pub operands: Vec<Operand>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Operation {
    Add,
    Subtract,
    Multiply,
    Divide,
    Convert {
        source: ScalarType,
        target: ScalarType,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Operand {
    Literal(u64),
    GuardedLength,
    FrameLength,
    Count,
    Record,
    Offset,
    SignedStride,
    SignedOpcode,
    ReaderByte,
    FrameByte,
    ClearCursor,
    NumericSite(String),
}

/// Recover numeric sites in dependency postorder. Range facts are separate proof inputs.
pub fn checked_numeric_sites(body: &ScalarBody) -> Result<Vec<Site>> {
    checked_calls(body)?;
    numeric_sites(body, Prefix::Checked)
}

/// Recover numeric sites for the exact ordinary comparison subject.
pub fn checked_ordinary_numeric_sites(body: &ScalarBody) -> Result<Vec<Site>> {
    if body.body_hash()? != super::ordinary_frame_body_hash() {
        return Err(invalid("ordinary validator arithmetic requires its exact typed body"));
    }
    numeric_sites(body, Prefix::Ordinary)
}

#[derive(Clone, Copy)]
enum Prefix {
    Checked,
    Ordinary,
}

fn numeric_sites(body: &ScalarBody, prefix: Prefix) -> Result<Vec<Site>> {
    let domains = Domains::from_body(body, prefix)?;
    let mut sites = Vec::new();
    collect(
        &serde_json::to_value(&body.statements)?,
        "/body/statements",
        &domains,
        &mut sites,
    )?;
    let conversions = sites
        .iter()
        .filter(|site| matches!(site.operation, Operation::Convert { .. }))
        .count();
    let expected_conversions = match prefix {
        Prefix::Checked => 10,
        Prefix::Ordinary => 9,
    };
    if conversions != expected_conversions || sites.len() - conversions != 17 {
        return Err(invalid(
            "frame validator numeric occurrence inventory differs",
        ));
    }
    Ok(sites)
}

struct Domains {
    input: u32,
    length: u32,
    frame_length_site: String,
    count: u32,
    record: u32,
    clear: u32,
    offset: u32,
    signed_stride: u32,
    stride_widening_site: String,
    signed_opcode: u32,
    opcode_narrowing_site: String,
    ordinal_narrowing: Option<(u32, String)>,
    opcode: u32,
    arity: u32,
    widened_bytes: BTreeSet<u32>,
}

impl Domains {
    fn from_body(body: &ScalarBody, prefix: Prefix) -> Result<Self> {
        let [Statement::Let {
            id: length,
            initializer: Expression::SliceLen { operand },
            ..
        }, Statement::If {
            condition:
                Expression::Compare {
                    operator: Comparison::Greater,
                    left,
                    right,
                },
            then_branch,
            else_branch,
        }, Statement::Let {
            initializer: narrowed,
            ..
        }, ..] = body.statements.as_slice()
        else {
            return Err(invalid("missing guarded frame length"));
        };
        let input = binding(operand)
            .ok_or_else(|| invalid("frame length must derive from the input binding"))?;
        if binding(left) != Some(*length)
            || size_literal(right) != Some(i32::MAX as u64)
            || !stride_outcome::false_return(then_branch)
            || !else_branch.is_empty()
            || !proof_binding(narrowed, ScalarType::Usize, ScalarType::I32, *length)
        {
            return Err(invalid(
                "frame length narrowing does not follow its exact upper guard",
            ));
        }

        let (outer, record, count, records) = body
            .statements
            .iter()
            .enumerate()
            .find_map(|(index, statement)| match statement {
                Statement::While { measure, body, .. } => {
                    Some((index, measure.counter, binding(&measure.bound)?, body))
                }
                _ => None,
            })
            .ok_or_else(|| invalid("missing frame validator record loop"))?;
        let count_site = body
            .statements
            .iter()
            .enumerate()
            .find_map(|(ordinal, statement)| match statement {
                Statement::Let {
                    id,
                    initializer:
                        Expression::CheckedArithmetic {
                            operator: CheckedArithmetic::Divide,
                            left,
                            right,
                        },
                    ..
                } if *id == count
                    && size_literal(right) == Some(5)
                    && stepped(left, CheckedArithmetic::Subtract, *length) == Some(4) =>
                {
                    Some(ordinal)
                }
                _ => None,
            })
            .ok_or_else(|| invalid("frame count does not derive from the validated length"))?;
        let arity = body
            .statements
            .iter()
            .find_map(|statement| match statement {
                Statement::Let {
                    id,
                    ty: BodyType::Scalar(ScalarType::U8),
                    initializer: Expression::Index { base, index },
                } if binding(base) == Some(input) && size_literal(index) == Some(3) => Some(*id),
                _ => None,
            })
            .ok_or_else(|| invalid("missing frame header arity binding"))?;

        let stride = StrideSites::check(records, prefix, outer, record)
            .ok_or_else(|| invalid("numeric sites disagree with exact stride and opcode guards"))?;
        let clear = records
            .iter()
            .find_map(|statement| match statement {
                Statement::If { then_branch, .. } => match then_branch.first() {
                    Some(Statement::While { measure, .. })
                        if binding(&measure.bound) == Some(record) =>
                    {
                        Some(measure.counter)
                    }
                    _ => None,
                },
                _ => None,
            })
            .ok_or_else(|| invalid("missing frame validator clearing cursor"))?;

        let mut widened_bytes = BTreeSet::new();
        let mut slots = BTreeSet::new();
        for statement in records {
            let Statement::Let {
                id,
                initializer:
                    Expression::IntegerConversion {
                        source: ScalarType::U8,
                        target: ScalarType::Usize,
                        mode: ConversionMode::Proof,
                        operand,
                    },
                ..
            } = statement
            else {
                continue;
            };
            let slot = input_operand_slot(operand, input, stride.offset)
                .ok_or_else(|| invalid("frame byte widening requires an exact input operand"))?;
            widened_bytes.insert(*id);
            slots.insert(slot);
        }
        if widened_bytes.len() != 3 || slots.len() != 3 {
            return Err(invalid("missing the three distinct widened frame bytes"));
        }
        Ok(Self {
            input,
            length: *length,
            frame_length_site: format!("/body/statements/{count_site}/initializer/left"),
            count,
            record,
            clear,
            offset: stride.offset,
            signed_stride: stride.signed_stride,
            stride_widening_site: stride.widening,
            signed_opcode: stride.signed_opcode,
            opcode_narrowing_site: stride.narrowing,
            ordinal_narrowing: stride.ordinal,
            opcode: stride.opcode,
            arity,
            widened_bytes,
        })
    }

    fn operand(
        &self,
        value: &Expression,
        path: String,
        site: &str,
        ty: ScalarType,
        sites: &[Site],
    ) -> Result<Operand> {
        let known = match value {
            Expression::Integer {
                ty: literal_ty,
                value,
            } if *literal_ty == ty => value.parse::<u64>().ok().map(Operand::Literal),
            Expression::Binding { id } => match ty {
                ScalarType::Usize if *id == self.length && site == self.frame_length_site => {
                    Some(Operand::FrameLength)
                }
                ScalarType::Usize
                    if *id == self.length && site == "/body/statements/2/initializer" =>
                {
                    Some(Operand::GuardedLength)
                }
                ScalarType::Usize if *id == self.count => Some(Operand::Count),
                ScalarType::Usize
                    if self.ordinal_narrowing.as_ref().is_some_and(|(ordinal, path)| {
                        ordinal == id && path == site
                    }) =>
                {
                    Some(Operand::Record)
                }
                ScalarType::Usize if *id == self.record => Some(Operand::Record),
                ScalarType::Usize if *id == self.offset => Some(Operand::Offset),
                ScalarType::Usize if *id == self.clear => Some(Operand::ClearCursor),
                ScalarType::Usize if self.widened_bytes.contains(id) => Some(Operand::FrameByte),
                ScalarType::I32
                    if *id == self.signed_stride && site == self.stride_widening_site =>
                {
                    Some(Operand::SignedStride)
                }
                ScalarType::I32
                    if *id == self.signed_opcode && site == self.opcode_narrowing_site =>
                {
                    Some(Operand::SignedOpcode)
                }
                ScalarType::U8 if *id == self.opcode => Some(Operand::ReaderByte),
                ScalarType::U8 if *id == self.arity => Some(Operand::FrameByte),
                _ => None,
            },
            Expression::Index { .. }
                if ty == ScalarType::U8
                    && input_operand_slot(value, self.input, self.offset).is_some() =>
            {
                Some(Operand::FrameByte)
            }
            Expression::CheckedArithmetic { .. } | Expression::IntegerConversion { .. } => sites
                .iter()
                .find(|dependency| {
                    dependency.path == path && dependency.operation.result_type() == ty
                })
                .map(|_| Operand::NumericSite(path)),
            _ => None,
        };
        known.ok_or_else(|| {
            invalid(format!(
                "unclassified frame validator numeric operand at {site}"
            ))
        })
    }
}

struct StrideSites {
    offset: u32,
    signed_stride: u32,
    signed_opcode: u32,
    opcode: u32,
    widening: String,
    narrowing: String,
    ordinal: Option<(u32, String)>,
}

impl StrideSites {
    fn check(records: &[Statement], prefix: Prefix, outer: usize, record: u32) -> Option<Self> {
        let path = |name| format!("/body/statements/{outer}/body/{name}/initializer");
        let (offset, signed_stride, signed_opcode, opcode, initializer, widening, narrow, ordinal) =
            match prefix {
                Prefix::Checked => {
                    let [
                        Statement::Match { scrutinee, arms, .. },
                        Statement::Let { id: offset, .. },
                        Statement::Let { id: signed, .. },
                        _,
                        Statement::Let { id: opcode, initializer, .. },
                        ..,
                    ] = records else { return None; };
                    if !stride_outcome::comparison_call(scrutinee)
                        || !stride_outcome::comparison_arms(arms)
                        || !signed_opcode::check_prefix(&records[..4], *signed)
                    {
                        return None;
                    }
                    let Pattern::Ok { payload } = &arms.first()?.pattern else { return None; };
                    let Pattern::Binding { id: stride } = payload.as_ref() else { return None; };
                    (*offset, *stride, *signed, *opcode, initializer,
                        path("0/arms/0/statements/1"), "4", None)
                }
                Prefix::Ordinary => {
                    let [
                        Statement::Let { id: ordinal, initializer: ordinal_input, .. },
                        _, _,
                        Statement::Let { id: stride, .. },
                        _,
                        Statement::Let { id: offset, .. },
                        Statement::Let { id: signed, .. },
                        _,
                        Statement::Let { id: opcode, initializer, .. },
                        ..,
                    ] = records else { return None; };
                    if binding(ordinal_input) != Some(record)
                        || !signed_opcode::check_ordinary_prefix(&records[..8], *signed)
                    {
                        return None;
                    }
                    (*offset, *stride, *signed, *opcode, initializer,
                        path("5"), "8", Some((*ordinal, path("2"))))
                }
            };
        proof_binding(initializer, ScalarType::I32, ScalarType::U8, signed_opcode).then(|| Self {
            offset,
            signed_stride,
            signed_opcode,
            opcode,
            widening,
            narrowing: path(narrow),
            ordinal,
        })
    }
}

impl Operation {
    fn result_type(self) -> ScalarType {
        match self {
            Self::Convert { target, .. } => target,
            _ => ScalarType::Usize,
        }
    }
}

fn collect(value: &Value, path: &str, domains: &Domains, sites: &mut Vec<Site>) -> Result<()> {
    match value {
        Value::Array(items) => {
            for (index, child) in items.iter().enumerate() {
                collect(child, &format!("{path}/{index}"), domains, sites)?;
            }
        }
        Value::Object(fields) => {
            for (field, child) in fields {
                collect(child, &format!("{path}/{field}"), domains, sites)?;
            }
            let operand = |expr: &Expression, field: &str, ty| {
                domains.operand(expr, format!("{path}/{field}"), path, ty, sites)
            };
            let (operation, operands) = match value["kind"].as_str() {
                Some("checked_arithmetic") => {
                    let Expression::CheckedArithmetic {
                        operator,
                        left,
                        right,
                    } = serde_json::from_value(value.clone())?
                    else {
                        return Err(invalid("invalid checked arithmetic expression"));
                    };
                    let operation = match operator {
                        CheckedArithmetic::Add => Operation::Add,
                        CheckedArithmetic::Subtract => Operation::Subtract,
                        CheckedArithmetic::Multiply => Operation::Multiply,
                        CheckedArithmetic::Divide => Operation::Divide,
                        _ => return Err(invalid("unexpected arithmetic in frame validator")),
                    };
                    (
                        operation,
                        vec![
                            operand(&left, "left", ScalarType::Usize)?,
                            operand(&right, "right", ScalarType::Usize)?,
                        ],
                    )
                }
                Some("integer_conversion") => {
                    let Expression::IntegerConversion {
                        source,
                        target,
                        mode: ConversionMode::Proof,
                        operand: value,
                    } = serde_json::from_value(value.clone())?
                    else {
                        return Err(invalid(
                            "frame validator numeric conversion must be in proof mode",
                        ));
                    };
                    (
                        Operation::Convert { source, target },
                        vec![operand(&value, "operand", source)?],
                    )
                }
                _ => return Ok(()),
            };
            sites.push(Site {
                path: path.into(),
                operation,
                operands,
            });
        }
        _ => {}
    }
    Ok(())
}

fn proof_binding(value: &Expression, from: ScalarType, to: ScalarType, id: u32) -> bool {
    matches!(value, Expression::IntegerConversion { source, target, mode: ConversionMode::Proof, operand }
        if *source == from && *target == to && binding(operand) == Some(id))
}

fn binding(value: &Expression) -> Option<u32> {
    match value {
        Expression::Binding { id } => Some(*id),
        _ => None,
    }
}

fn size_literal(value: &Expression) -> Option<u64> {
    match value {
        Expression::Integer {
            ty: ScalarType::Usize,
            value,
        } => value.parse().ok(),
        _ => None,
    }
}

fn stepped(value: &Expression, expected: CheckedArithmetic, base: u32) -> Option<u64> {
    let Expression::CheckedArithmetic {
        operator,
        left,
        right,
    } = value
    else {
        return None;
    };
    if *operator != expected || binding(left) != Some(base) {
        return None;
    }
    size_literal(right)
}

fn input_operand_slot(value: &Expression, input: u32, offset: u32) -> Option<u64> {
    let Expression::Index { base, index } = value else {
        return None;
    };
    if binding(base) != Some(input) {
        return None;
    }
    stepped(index, CheckedArithmetic::Add, offset).filter(|slot| (1..=3).contains(slot))
}
