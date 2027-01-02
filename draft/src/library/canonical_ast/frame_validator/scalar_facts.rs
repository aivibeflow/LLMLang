//! Scoped facts derived by checking the scalar providers' complete typed bodies.
use super::super::{
    BodyType, CheckedArithmetic, Comparison, Expression, ScalarBody, ScalarCallableForm,
    ScalarCallableKind, ScalarType, Statement,
};
use crate::{invalid, Result};
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CapacityRelation {
    LowerLessOrEqualUpper,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CapacityFact {
    pub body_hash: String,
    pub lower_argument: u8,
    pub upper_argument: u8,
    pub relation: CapacityRelation,
    pub accepted_result: i32,
    pub rejected_result: i32,
    pub arithmetic_can_fail: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StrideFact {
    pub body_hash: String,
    pub index_argument: u8,
    pub index_min: i32,
    pub index_max: i32,
    pub base: i32,
    pub stride: i32,
    pub product_min: i32,
    pub product_max: i32,
    pub result_min: i32,
    pub result_max: i32,
    pub rejected_result: i32,
    pub arithmetic_can_fail: bool,
}

/// Check both capacity return paths for every pair of I32 arguments.
pub fn checked_capacity(body: &ScalarBody) -> Result<CapacityFact> {
    let error =
        || invalid("capacity provider must compare upper < lower and return exactly 0 or 1");
    if !ordinary_i32(body, 2) {
        return Err(error());
    }
    let [test, Statement::Return { value: accepted }] = body.statements.as_slice() else {
        return Err(error());
    };
    let (upper, lower, rejected_result) = less_guard(test).ok_or_else(error)?;
    if binding(upper) != Some(1)
        || binding(lower) != Some(0)
        || rejected_result != 0
        || literal(accepted) != Some(1)
    {
        return Err(error());
    }
    // A same-width comparison cannot overflow, and both paths return I32 constants.
    Ok(CapacityFact {
        body_hash: body.body_hash()?,
        lower_argument: 0,
        upper_argument: 1,
        relation: CapacityRelation::LowerLessOrEqualUpper,
        accepted_result: 1,
        rejected_result,
        arithmetic_can_fail: false,
    })
}

/// Check the stride's two rejection guards and both checked arithmetic stages.
pub fn checked_stride(body: &ScalarBody) -> Result<StrideFact> {
    let error =
        || invalid("stride provider must reject outside 0..=255 and return exactly 4 + 5*i");
    if !ordinary_i32(body, 1) {
        return Err(error());
    }
    let [below, above, Statement::Return { value }] = body.statements.as_slice() else {
        return Err(error());
    };
    let (lower_input, lower, rejected_result) = less_guard(below).ok_or_else(error)?;
    let (upper, upper_input, upper_rejected) = less_guard(above).ok_or_else(error)?;
    let index_min = literal(lower).ok_or_else(error)?;
    let index_max = literal(upper).ok_or_else(error)?;
    if binding(lower_input) != Some(0)
        || binding(upper_input) != Some(0)
        || (index_min, index_max, rejected_result, upper_rejected) != (0, 255, -1, -1)
    {
        return Err(error());
    }
    let Expression::CheckedArithmetic {
        operator: CheckedArithmetic::Add,
        left: base,
        right: product,
    } = value
    else {
        return Err(error());
    };
    let Expression::CheckedArithmetic {
        operator: CheckedArithmetic::Multiply,
        left: index,
        right: stride,
    } = product.as_ref()
    else {
        return Err(error());
    };
    let base = literal(base).ok_or_else(error)?;
    let stride = literal(stride).ok_or_else(error)?;
    if binding(index) != Some(0) || (base, stride) != (4, 5) {
        return Err(error());
    }

    // The guards return before either arithmetic instruction on rejection.
    // On continuation, multiplying by a positive constant and adding a
    // constant are monotone. Their inclusive extrema occur at the input
    // endpoints; check each instruction's I32 range independently.
    let (product_min, product_max, result_min, result_max) =
        checked_affine_endpoints(index_min, index_max, base, stride)?;
    Ok(StrideFact {
        body_hash: body.body_hash()?,
        index_argument: 0,
        index_min,
        index_max,
        base,
        stride,
        product_min,
        product_max,
        result_min,
        result_max,
        rejected_result,
        arithmetic_can_fail: false,
    })
}

fn ordinary_i32(body: &ScalarBody, parameters: usize) -> bool {
    body.callable_form == ScalarCallableForm::Ordinary
        && body.callable_kind == ScalarCallableKind::Synchronous
        && body.result == BodyType::Scalar(ScalarType::I32)
        && body.parameters.len() == parameters
        && body
            .parameters
            .iter()
            .all(|ty| *ty == BodyType::Scalar(ScalarType::I32))
}

fn less_guard(statement: &Statement) -> Option<(&Expression, &Expression, i32)> {
    let Statement::If {
        condition:
            Expression::Compare {
                operator: Comparison::Less,
                left,
                right,
            },
        then_branch,
        else_branch,
    } = statement
    else {
        return None;
    };
    let [Statement::Return { value }] = then_branch.as_slice() else {
        return None;
    };
    if !else_branch.is_empty() {
        return None;
    }
    Some((left, right, literal(value)?))
}

fn binding(value: &Expression) -> Option<u32> {
    match value {
        Expression::Binding { id } => Some(*id),
        _ => None,
    }
}

fn literal(value: &Expression) -> Option<i32> {
    match value {
        Expression::Integer {
            ty: ScalarType::I32,
            value,
        } => value.parse().ok(),
        _ => None,
    }
}

fn checked_affine_endpoints(
    low: i32,
    high: i32,
    base: i32,
    stride: i32,
) -> Result<(i32, i32, i32, i32)> {
    if low > high || stride <= 0 {
        return Err(invalid(
            "stride interval must be ordered with a strictly positive multiplier",
        ));
    }
    let product = |endpoint: i32| {
        i32::try_from(i64::from(endpoint) * i64::from(stride))
            .map_err(|_| invalid("stride multiplication exceeds I32"))
    };
    let sum = |endpoint: i32| {
        i32::try_from(i64::from(base) + i64::from(endpoint))
            .map_err(|_| invalid("stride addition exceeds I32"))
    };
    let product_min = product(low)?;
    let product_max = product(high)?;
    Ok((
        product_min,
        product_max,
        sum(product_min)?,
        sum(product_max)?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn int(value: i32) -> Expression {
        Expression::Integer {
            ty: ScalarType::I32,
            value: value.to_string(),
        }
    }

    fn ret(value: i32) -> Statement {
        Statement::Return { value: int(value) }
    }

    fn test(left: Expression, right: Expression, failure: i32) -> Statement {
        Statement::If {
            condition: Expression::Compare {
                operator: Comparison::Less,
                left: Box::new(left),
                right: Box::new(right),
            },
            then_branch: vec![ret(failure)],
            else_branch: Vec::new(),
        }
    }

    fn body(parameter_count: usize, statements: Vec<Statement>) -> ScalarBody {
        ScalarBody {
            callable_form: ScalarCallableForm::Ordinary,
            callable_kind: ScalarCallableKind::Synchronous,
            parameters: vec![BodyType::Scalar(ScalarType::I32); parameter_count],
            result: BodyType::Scalar(ScalarType::I32),
            statements,
        }
    }

    #[test]
    fn capacity_facts_check_operand_order_and_both_outcomes() {
        let lower = Expression::Binding { id: 0 };
        let upper = Expression::Binding { id: 1 };
        let mut candidate = body(2, vec![test(upper.clone(), lower.clone(), 0), ret(1)]);
        let fact = checked_capacity(&candidate).unwrap();
        assert_eq!(
            (
                fact.lower_argument,
                fact.upper_argument,
                fact.accepted_result,
                fact.rejected_result
            ),
            (0, 1, 1, 0)
        );
        candidate.statements[0] = test(lower, upper, 0);
        assert!(checked_capacity(&candidate).is_err());
        candidate.statements[0] = test(
            Expression::Binding { id: 1 },
            Expression::Binding { id: 0 },
            0,
        );
        candidate.statements[1] = ret(0);
        assert!(checked_capacity(&candidate).is_err());
    }

    #[test]
    fn stride_facts_check_guards_coefficients_and_each_arithmetic_stage() {
        let index = Expression::Binding { id: 0 };
        let affine = |stride| Statement::Return {
            value: Expression::CheckedArithmetic {
                operator: CheckedArithmetic::Add,
                left: Box::new(int(4)),
                right: Box::new(Expression::CheckedArithmetic {
                    operator: CheckedArithmetic::Multiply,
                    left: Box::new(index.clone()),
                    right: Box::new(int(stride)),
                }),
            },
        };
        let mut candidate = body(
            1,
            vec![
                test(index.clone(), int(0), -1),
                test(int(255), index.clone(), -1),
                affine(5),
            ],
        );
        let fact = checked_stride(&candidate).unwrap();
        assert_eq!(
            (
                fact.product_min,
                fact.product_max,
                fact.result_min,
                fact.result_max
            ),
            (0, 1275, 4, 1279)
        );
        candidate.statements[1] = test(int(256), index.clone(), -1);
        assert!(checked_stride(&candidate).is_err());
        candidate.statements[1] = test(int(255), index.clone(), -1);
        candidate.statements[2] = affine(6);
        assert!(checked_stride(&candidate).is_err());
        assert!(checked_affine_endpoints(0, 2, i32::MIN, i32::MAX).is_err());
        assert!(checked_affine_endpoints(0, 1, i32::MAX, 1).is_err());
    }
}
