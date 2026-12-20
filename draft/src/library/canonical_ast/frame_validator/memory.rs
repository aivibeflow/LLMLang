//! Extract direct indexed access sites from the exact typed validator.
use super::{
    checked_calls, BodyType, CheckedArithmetic, ConversionMode, Expression, ScalarBody, ScalarType,
    Statement,
};
use crate::{invalid, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// A direct indexed occurrence and its typed extent and index roles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Access {
    pub path: String,
    pub kind: AccessKind,
    pub extent: Extent,
    pub index: Index,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccessKind {
    Read,
    Write,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Extent {
    Input,
    Array(u64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Index {
    Header(u64),
    Operand(u64),
    OperandByte,
    Record,
    ClearCursor,
    LastRecord,
}

/// Recover the exact indexed occurrences. Bounds and reachability are separate evidence.
pub fn checked_accesses(body: &ScalarBody) -> Result<Vec<Access>> {
    checked_calls(body)?;
    classified_accesses(body, RecordPrefix::CheckedJoin)
}

/// Classify the exact ordinary comparison subject. The caller must derive bounds
/// and dominance separately for its new typed paths.
pub fn checked_ordinary_accesses(body: &ScalarBody) -> Result<Vec<Access>> {
    const ORDINARY_BODY: &str = "8ebbc4d8c335ad8faf328f61436dca7c9d82c61b9781c724b5cee4140f768e65";
    if body.body_hash()? != ORDINARY_BODY {
        return Err(invalid("ordinary validator accesses require their exact typed body"));
    }
    classified_accesses(body, RecordPrefix::Ordinary)
}

enum RecordPrefix {
    CheckedJoin,
    Ordinary,
}

fn classified_accesses(body: &ScalarBody, prefix: RecordPrefix) -> Result<Vec<Access>> {
    let bindings = Bindings::from_body(body, prefix)?;
    let mut accesses = Vec::new();
    extract(
        &serde_json::to_value(&body.statements)?,
        "/body/statements",
        &bindings,
        &mut accesses,
    )?;
    if accesses.len() != 26
        || accesses
            .iter()
            .filter(|site| site.kind == AccessKind::Write)
            .count()
            != 3
    {
        return Err(invalid(
            "frame validator memory occurrence inventory differs",
        ));
    }
    Ok(accesses)
}

struct Bindings {
    input: u32,
    count: u32,
    record: u32,
    clear: u32,
    offset: u32,
    arrays: BTreeMap<u32, u64>,
    byte_operands: BTreeSet<u32>,
}

impl Bindings {
    fn from_body(body: &ScalarBody, prefix: RecordPrefix) -> Result<Self> {
        let [Statement::Let {
            initializer: Expression::SliceLen { operand },
            ..
        }, ..] = body.statements.as_slice()
        else {
            return Err(invalid("missing frame validator input length binding"));
        };
        let Expression::Binding { id: input } = operand.as_ref() else {
            return Err(invalid(
                "frame validator input length requires an input binding",
            ));
        };
        let (record, count, records) = body
            .statements
            .iter()
            .find_map(|statement| match statement {
                Statement::While { body, measure, .. } => match &measure.bound {
                    Expression::Binding { id } => Some((measure.counter, *id, body)),
                    _ => None,
                },
                _ => None,
            })
            .ok_or_else(|| invalid("missing frame validator record loop bindings"))?;
        let offset_binding = match prefix {
            RecordPrefix::CheckedJoin if matches!(records.first(), Some(Statement::Match { .. })) => records.get(1),
            RecordPrefix::Ordinary if matches!(records.get(5), Some(Statement::Let {
                initializer: Expression::IntegerConversion {
                    source: ScalarType::I32, target: ScalarType::Usize, mode: ConversionMode::Proof, ..
                }, ..
            })) && matches!(records.get(6), Some(Statement::Let { id: signed, .. })
                if records.get(..8).is_some_and(|prefix| super::super::signed_opcode::check_ordinary_prefix(prefix, *signed))) => records.get(5),
            _ => None,
        };
        let Some(Statement::Let {
            id: offset,
            ty: BodyType::Scalar(ScalarType::Usize),
            ..
        }) = offset_binding
        else {
            return Err(invalid("missing frame validator checked record offset"));
        };
        let clear = records
            .iter()
            .find_map(|statement| match statement {
                Statement::If { then_branch, .. } => match then_branch.first() {
                    Some(Statement::While { measure, .. })
                        if measure.bound == (Expression::Binding { id: record }) =>
                    {
                        Some(measure.counter)
                    }
                    _ => None,
                },
                _ => None,
            })
            .ok_or_else(|| invalid("missing frame validator clearing cursor"))?;

        let arrays: BTreeMap<_, _> = body
            .statements
            .iter()
            .filter_map(|statement| match statement {
                Statement::Let {
                    id,
                    ty: BodyType::Array { element, length },
                    initializer: Expression::ArrayLiteral { .. },
                } if matches!(
                    element.as_ref(),
                    BodyType::Scalar(ScalarType::U8 | ScalarType::Bool)
                ) =>
                {
                    Some((*id, *length))
                }
                _ => None,
            })
            .collect();
        if arrays.len() != 2 || arrays.values().any(|length| *length != 256) {
            return Err(invalid(
                "frame validator requires two fixed 256-element state arrays",
            ));
        }

        let mut byte_operands = BTreeSet::new();
        let mut operand_slots = BTreeSet::new();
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
            let Expression::Index { base, index } = operand.as_ref() else {
                return Err(invalid(
                    "frame validator operand widening requires an input byte",
                ));
            };
            if binding(base) != Some(*input) {
                return Err(invalid(
                    "frame validator operand widening requires the same input",
                ));
            }
            let slot = stepped_index(index, CheckedArithmetic::Add, *offset)
                .filter(|slot| (1..=3).contains(slot))
                .ok_or_else(|| {
                    invalid("frame validator operand byte is not in slots one to three")
                })?;
            byte_operands.insert(*id);
            operand_slots.insert(slot);
        }
        if byte_operands.len() != 3 || operand_slots.len() != 3 {
            return Err(invalid(
                "frame validator requires one widened binding for each byte operand",
            ));
        }
        Ok(Self {
            input: *input,
            count,
            record,
            clear,
            offset: *offset,
            arrays,
            byte_operands,
        })
    }

    fn classify(
        &self,
        base: &Expression,
        index: &Expression,
        kind: AccessKind,
    ) -> Result<(Extent, Index)> {
        let base =
            binding(base).ok_or_else(|| invalid("frame validator index base must be a binding"))?;
        if base == self.input && kind == AccessKind::Read {
            if let Some(position) = size_literal(index).filter(|position| *position < 4) {
                return Ok((Extent::Input, Index::Header(position)));
            }
            if let Some(slot) = stepped_index(index, CheckedArithmetic::Add, self.offset)
                .filter(|slot| (1..=4).contains(slot))
            {
                return Ok((Extent::Input, Index::Operand(slot)));
            }
        } else if let Some(length) = self.arrays.get(&base) {
            let extent = Extent::Array(*length);
            if kind == AccessKind::Write {
                if binding(index) == Some(self.record) {
                    return Ok((extent, Index::Record));
                }
                if binding(index) == Some(self.clear) {
                    return Ok((extent, Index::ClearCursor));
                }
            } else {
                if binding(index).is_some_and(|id| self.byte_operands.contains(&id)) {
                    return Ok((extent, Index::OperandByte));
                }
                if stepped_index(index, CheckedArithmetic::Subtract, self.count) == Some(1) {
                    return Ok((extent, Index::LastRecord));
                }
            }
        }
        Err(invalid("unexpected typed memory access in frame validator"))
    }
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

fn stepped_index(value: &Expression, expected: CheckedArithmetic, base: u32) -> Option<u64> {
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

fn extract(
    value: &Value,
    path: &str,
    bindings: &Bindings,
    accesses: &mut Vec<Access>,
) -> Result<()> {
    match value {
        Value::Array(items) => {
            for (ordinal, item) in items.iter().enumerate() {
                extract(item, &format!("{path}/{ordinal}"), bindings, accesses)?;
            }
        }
        Value::Object(fields) => {
            let kind = match value["kind"].as_str() {
                Some("index") => Some(AccessKind::Read),
                Some("element") if path.ends_with("/place") => Some(AccessKind::Write),
                _ => None,
            };
            if let Some(kind) = kind {
                let base = serde_json::from_value(value["base"].clone())?;
                let index = serde_json::from_value(value["index"].clone())?;
                let (extent, index) = bindings.classify(&base, &index, kind)?;
                accesses.push(Access {
                    path: path.into(),
                    kind,
                    extent,
                    index,
                });
            }
            for (field, child) in fields {
                extract(child, &format!("{path}/{field}"), bindings, accesses)?;
            }
        }
        _ => {}
    }
    Ok(())
}
