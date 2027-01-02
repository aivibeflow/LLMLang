//! Typed traversal facts shared by contract checking and VC projection.
//! The caller still checks the declared contract and selected intrinsics.
use crate::canonical_ast::{
    BodyType, BorrowRole, CheckedArithmetic, Comparison, Expression as E, LoopDirection, Place,
    ScalarBody, ScalarCallableForm, ScalarCallableKind,
    ScalarType::{Usize, U8},
    Statement as S,
};
use crate::{invalid, Result};

/// The observed comparison, checked offsets and progress of an immutable scan.
pub struct Traversal {
    pub start: u64,
    pub equal: bool,
    pub offset: Option<u64>,
    pub stride: u64,
}

fn is_binding(e: &E, id: u32) -> bool {
    matches!(e, E::Binding { id: bound } if *bound == id)
}

fn literal(e: &E) -> Result<u64> {
    if let E::Integer { ty: Usize, value } = e {
        if let Ok(n) = value.parse() {
            return Ok(n);
        }
    }
    Err(invalid("expected USize literal"))
}

fn step(e: &E, id: u32) -> Result<u64> {
    if let E::CheckedArithmetic {
        operator: CheckedArithmetic::Add,
        left,
        right,
    } = e
    {
        if is_binding(left, id) {
            return literal(right);
        }
    }
    Err(invalid("unsupported checked scan offset"))
}

/// Read the entire loop, including the measure, destination and both exits.
pub fn traversal(body: &ScalarBody) -> Result<Traversal> {
    let fail = || invalid("unsupported typed byte scan");
    body.validate()?;
    if body.callable_form != ScalarCallableForm::Ordinary
        || body.callable_kind != ScalarCallableKind::Synchronous
        || body.result != BodyType::Option(Box::new(BodyType::Scalar(Usize)))
        || !matches!(body.parameters.as_slice(), [
            BodyType::Sequence { element, role: BorrowRole::Shared }, BodyType::Scalar(U8)
        ] if **element == BodyType::Scalar(U8))
    {
        return Err(fail());
    }

    let [S::Let {
        id,
        ty: BodyType::Scalar(Usize),
        initializer,
    }, S::Let {
        id: end,
        ty: BodyType::Scalar(Usize),
        initializer: E::SliceLen { operand },
    }, S::While {
        condition:
            E::Compare {
                operator: Comparison::Less,
                left,
                right,
            },
        measure,
        body: loop_body,
    }, S::Return {
        value: E::OptionNone { payload: Usize },
    }] = body.statements.as_slice()
    else {
        return Err(fail());
    };
    if !is_binding(operand, 0)
        || !is_binding(left, *id)
        || !is_binding(right, *end)
        || measure.counter != *id
        || !is_binding(&measure.bound, *end)
        || measure.direction != LoopDirection::IncrementToBound
    {
        return Err(fail());
    }
    let [S::If {
        condition:
            E::Compare {
                operator,
                left: read,
                right: needle,
            },
        then_branch,
        else_branch,
    }, S::Assign {
        place: Place::Local { id: destination },
        value: update,
    }] = loop_body.as_slice()
    else {
        return Err(fail());
    };
    // Equality and inequality commute here: one operand is a read
    // from a shared slice, the other an immutable scalar binding.
    let (read, needle) = if is_binding(read, 1) {
        (needle, read)
    } else {
        (read, needle)
    };
    let E::Index { base, index } = read.as_ref() else {
        return Err(fail());
    };
    let [S::Return {
        value: E::SomeInteger {
            payload: Usize,
            operand: position,
        },
    }] = then_branch.as_slice()
    else {
        return Err(fail());
    };
    if !else_branch.is_empty()
        || destination != id
        || !is_binding(base, 0)
        || !is_binding(index, *id)
        || !is_binding(needle, 1)
    {
        return Err(fail());
    }
    let equal = match operator {
        Comparison::Equal => true,
        Comparison::NotEqual => false,
        _ => return Err(fail()),
    };
    let offset = if is_binding(position, *id) {
        None
    } else {
        Some(step(position, *id)?)
    };
    Ok(Traversal {
        start: literal(initializer)?,
        equal,
        offset,
        stride: step(update, *id)?,
    })
}

/// Check both paths of a guarded write to the first uninitialized element.
/// A comparison may reverse operands or put the no-space branch first.
/// Only the in-bounds path may write or evaluate the checked increment.
pub fn guarded_write(body: &ScalarBody) -> bool {
    if body.validate().is_err()
        || body.callable_form != ScalarCallableForm::Ordinary
        || body.callable_kind != ScalarCallableKind::Synchronous
        || body.result != BodyType::Scalar(Usize)
        || !matches!(body.parameters.as_slice(), [
            BodyType::Sequence { element, role: BorrowRole::Exclusive },
            BodyType::Scalar(Usize), BodyType::Scalar(U8)
        ] if **element == BodyType::Scalar(U8))
    {
        return false;
    }
    let [S::Let {
        id: bound,
        ty: BodyType::Scalar(Usize),
        initializer: E::SliceLen { operand },
    }, S::If {
        condition: E::Compare {
            operator,
            left,
            right,
        },
        then_branch,
        else_branch,
    }] = body.statements.as_slice()
    else {
        return false;
    };
    if !is_binding(operand, 0) {
        return false;
    }
    let (write, unchanged) = match operator {
        Comparison::Less if is_binding(left, 1) && is_binding(right, *bound) => {
            (then_branch, else_branch)
        }
        Comparison::Greater if is_binding(right, 1) && is_binding(left, *bound) => {
            (then_branch, else_branch)
        }
        Comparison::GreaterOrEqual if is_binding(left, 1) && is_binding(right, *bound) => {
            (else_branch, then_branch)
        }
        Comparison::LessOrEqual if is_binding(right, 1) && is_binding(left, *bound) => {
            (else_branch, then_branch)
        }
        _ => return false,
    };
    matches!(unchanged.as_slice(), [S::Return { value }] if is_binding(value,1))
        && matches!(write.as_slice(), [
            S::Assign { place: Place::Element {base,index},value },
            S::Return { value: next },
        ] if is_binding(base,0) && is_binding(index,1) && is_binding(value,2) && step(next,1).ok()==Some(1))
}

/// Which observation of the provider's result controls access after the loan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    Different,
    Increased,
}

/// Check the post-call storage effects separately from provider selection.
/// The provider must still establish the initialized-prefix contract on the
/// actual view. The caller's VCs then prove access safety and the final frame.
pub fn post_call_write(body: &ScalarBody) -> Option<(&super::DirectCall, Progress)> {
    body.validate().ok()?;
    if body.callable_form != ScalarCallableForm::Ordinary
        || body.callable_kind != ScalarCallableKind::Synchronous
        || body.result != BodyType::Scalar(Usize)
        || !matches!(body.parameters.as_slice(),[
            BodyType::Sequence {element,role:BorrowRole::Exclusive},
            BodyType::Scalar(Usize),BodyType::Scalar(U8)
        ] if **element==BodyType::Scalar(U8))
    {
        return None;
    }
    let [S::Let {
        id: next,
        ty: BodyType::Scalar(Usize),
        initializer:
            E::DirectCall {
                reference,
                signature,
                arguments,
            },
    }, S::If {
        condition: E::Compare {
            operator,
            left,
            right,
        },
        then_branch,
        else_branch,
    }, S::Return { value: result }] = body.statements.as_slice()
    else {
        return None;
    };
    if *signature
        != super::DirectCallSignature::borrowed(body.parameters.clone(), body.result.clone())
            .ok()?
        || !matches!(arguments.as_slice(), [base,cursor,E::Integer{ty:U8,value}]
            if is_binding(base,0)&& is_binding(cursor,1) && value=="0")
        || !is_binding(result, *next)
        || !else_branch.is_empty()
    {
        return None;
    }
    let forward = is_binding(left, *next) && is_binding(right, 1);
    let reverse = is_binding(right, *next) && is_binding(left, 1);
    let progress = match operator {
        Comparison::NotEqual if forward || reverse => Progress::Different,
        Comparison::Greater if forward => Progress::Increased,
        Comparison::Less if reverse => Progress::Increased,
        _ => return None,
    };
    let [S::Assign {
        place: Place::Element { base, index },
        value:
            E::CheckedArithmetic {
                operator: CheckedArithmetic::Add,
                left,
                right,
            },
    }] = then_branch.as_slice()
    else {
        return None;
    };
    if !is_binding(base, 0)
        || !is_binding(index, 1)
        || !is_binding(right, 2)
        || !matches!(left.as_ref(),E::Index{base:src,index:at} if src==base && at==index)
    {
        return None;
    }
    Some((reference, progress))
}

/// Walk a linear sequence of whole-vector moves with a single synchronous
/// mutation. Each move consumes the previous binding. The callee sees only
/// the initialized extent, cannot keep the loan, and returns a scalar.
/// This runs during validation, so binding freshness is checked separately
/// by the enclosing canonical block validator.
pub fn owned_loan(body: &ScalarBody) -> Option<(&super::DirectCall, u32)> {
    use super::{DirectCallSignature, OwnerBorrow, OwnerKind};
    let [owner, position, byte] = body.parameters.as_slice() else {
        return None;
    };
    if body.callable_kind != ScalarCallableKind::Synchronous
        || body.callable_form != ScalarCallableForm::Ordinary
        || !matches!(owner,BodyType::Owner {element,kind:OwnerKind::Vector,borrow:OwnerBorrow::Owned} if **element==BodyType::Scalar(U8))
        || *position != BodyType::Scalar(Usize)
        || *byte != BodyType::Scalar(U8)
        || body.result != *owner
    {
        return None;
    }
    let (S::Return { value }, steps) = body.statements.split_last()? else {
        return None;
    };
    let mut live = 0;
    let mut loan = None;
    for step in steps {
        match step {
            S::Let {
                id,
                ty,
                initializer: E::Binding { id: source },
            } if ty == owner && *source == live => {
                live = *id;
            }
            S::Let {
                ty,
                initializer:
                    E::DirectCall {
                        reference,
                        signature,
                        arguments,
                    },
                ..
            } if ty == position && live != 0 && loan.is_none() => {
                let view = BodyType::Sequence {
                    element: Box::new(byte.clone()),
                    role: BorrowRole::Exclusive,
                };
                let expected = DirectCallSignature::borrowed(
                    vec![view, position.clone(), byte.clone()],
                    position.clone(),
                )
                .ok()?;
                if signature != &expected
                    || !matches!(arguments.as_slice(),[storage,index,value]
                    if is_binding(storage,live) && is_binding(index,1) && is_binding(value,2))
                {
                    return None;
                }
                loan = Some((reference, live));
            }
            _ => return None,
        }
    }
    if !is_binding(value, live) {
        return None;
    }
    loan
}
