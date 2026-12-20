//! Check the guards that dominate the pinned validator's direct memory accesses.
use super::super::{capacity_pair, stride_outcome, LoopDirection};
use super::memory::{checked_accesses, Access, Index};
use super::{
    binding, integer, BodyType, Comparison, ConversionMode, Expression as E, ScalarBody,
    ScalarType, Statement as S, ACTIVE_BOOTSTRAP_FRAME_LAYOUT,
};
use crate::{invalid, Result};
use serde::Serialize;

/// AST locations that supply the ranges used by direct memory checking.
#[derive(Serialize)]
pub struct MemoryPathFacts {
    pub length_guard: String,
    pub capacity_rejection: String,
    pub layout_rejection: String,
    pub record_loop: String,
    pub stride_match: String,
    pub negative_reader_rejection: String,
    pub clearing_loop: String,
    pub final_return: String,
}

/// Read a literal comparison whose failing branch exits the enclosing validator.
fn rejection_condition(statement: &S) -> Option<&E> {
    match statement {
        S::If {
            condition,
            then_branch,
            else_branch,
        } if stride_outcome::false_return(then_branch) && else_branch.is_empty() => Some(condition),
        _ => None,
    }
}

/// Recover the counter and block from an actual guard of the form `counter < bound`.
fn guarded_loop(statement: &S, bound: u32) -> Option<(u32, &[S])> {
    let S::While {
        condition,
        body,
        measure,
    } = statement
    else {
        return None;
    };
    if measure.direction != LoopDirection::IncrementToBound
        || measure.bound != binding(bound)
        || !matches!(condition, E::Compare { operator: Comparison::Less, left, right }
            if **left == binding(measure.counter) && **right == binding(bound))
    {
        return None;
    }
    Some((measure.counter, body))
}

fn top_statement(position: usize) -> String {
    format!("/body/statements/{position}")
}

/// Establish which guards must have succeeded for each direct memory site to be reached.
/// The values supplied by the successful calls are checked separately against their providers.
pub fn checked_memory_paths(body: &ScalarBody) -> Result<(Vec<Access>, MemoryPathFacts)> {
    let accesses = checked_accesses(body)?;
    let statements = &body.statements;
    let [S::Let { id: length, .. }, length_guard, _, S::Block {
        statements: capacity,
    }, ..] = statements.as_slice()
    else {
        return Err(invalid("missing frame validator prefix guards"));
    };
    if !matches!(rejection_condition(length_guard), Some(E::Compare { operator: Comparison::Greater, left, right })
        if **left == binding(*length) && **right == integer(ScalarType::Usize, i32::MAX as u64))
        || !capacity_pair::check(capacity)
    {
        return Err(invalid(
            "frame validator header requires the guarded length and both capacity results",
        ));
    }
    let layout_position = statements.iter().position(|stmt| {
        matches!(rejection_condition(stmt), Some(E::Compare { operator: Comparison::NotEqual, left, right })
            if **right == integer(ScalarType::I32, 1) && matches!(left.as_ref(), E::DirectCall { reference, .. }
                if reference.impl_hash == ACTIVE_BOOTSTRAP_FRAME_LAYOUT))
    }).filter(|position| *position > 3)
        .ok_or_else(|| invalid("layout rejection must dominate the frame validator record loop"))?;
    let (record_position, count) = statements
        .iter()
        .enumerate()
        .find_map(|(position, stmt)| match stmt {
            S::While { measure, .. } if position > layout_position => match &measure.bound {
                E::Binding { id } => Some((position, *id)),
                _ => None,
            },
            _ => None,
        })
        .ok_or_else(|| invalid("frame validator lacks the post-layout record loop"))?;
    let (record, records) = guarded_loop(&statements[record_position], count)
        .ok_or_else(|| invalid("frame validator record index must be guarded by count"))?;
    let [S::Match {
        scrutinee,
        arms,
        temporary: None,
    }, S::Let { .. }, S::Let { id: signed, .. }, read_guard, S::Let {
        ty: BodyType::Scalar(ScalarType::U8),
        initializer: narrowed,
        ..
    }, ..] = records
    else {
        return Err(invalid(
            "missing frame validator stride or reader rejection",
        ));
    };
    if !stride_outcome::comparison_call(scrutinee)
        || !stride_outcome::comparison_arms(arms)
        || !matches!(rejection_condition(read_guard), Some(E::Compare { operator: Comparison::Less, left, right })
            if **left == binding(*signed) && **right == integer(ScalarType::I32, 0))
        || !matches!(narrowed, E::IntegerConversion {
            source: ScalarType::I32, target: ScalarType::U8, mode: ConversionMode::Proof, operand,
        } if **operand == binding(*signed))
    {
        return Err(invalid("frame validator operands must follow successful stride and a nonnegative reader result"));
    }
    let clear_position = records
        .iter()
        .position(|stmt| match stmt {
            S::If { then_branch, .. } => then_branch
                .first()
                .and_then(|entry| guarded_loop(entry, record))
                .is_some(),
            _ => false,
        })
        .ok_or_else(|| {
            invalid("frame validator clearing cursor must be bounded by the current record")
        })?;
    let final_position = statements.len() - 1;
    if final_position <= record_position || !matches!(statements.last(), Some(S::Return { .. })) {
        return Err(invalid(
            "frame validator final slot must follow the guarded record loop",
        ));
    }

    let loop_path = top_statement(record_position);
    let clear_path = format!("{loop_path}/body/{clear_position}/then_branch/0");
    let final_path = top_statement(final_position);
    for access in &accesses {
        let position = access
            .path
            .strip_prefix("/body/statements/")
            .and_then(|rest| rest.split('/').next())
            .and_then(|value| value.parse::<usize>().ok());
        let in_record_after_reader = || {
            access
                .path
                .strip_prefix(&format!("{loop_path}/body/"))
                .and_then(|rest| rest.split('/').next())
                .and_then(|value| value.parse::<usize>().ok())
                .is_some_and(|position| position > 4)
        };
        let dominated = match access.index {
            Index::Header(_) => {
                position.is_some_and(|position| 3 < position && position < layout_position)
            }
            Index::Operand(_) | Index::OperandByte | Index::Record => in_record_after_reader(),
            Index::ClearCursor => access.path.starts_with(&format!("{clear_path}/body/")),
            Index::LastRecord => access.path.starts_with(&format!("{final_path}/value/")),
        };
        if !dominated {
            return Err(invalid(format!(
                "missing frame validator range guard for {}",
                access.path
            )));
        }
    }
    Ok((
        accesses,
        MemoryPathFacts {
            length_guard: top_statement(1),
            capacity_rejection: format!("{}/statements/4", top_statement(3)),
            layout_rejection: top_statement(layout_position),
            record_loop: loop_path.clone(),
            stride_match: format!("{loop_path}/body/0"),
            negative_reader_rejection: format!("{loop_path}/body/3"),
            clearing_loop: clear_path,
            final_return: final_path,
        },
    ))
}
