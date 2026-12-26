//! Validate the complete comparison form of the eager archived capacity tests.
use super::{
    BodyType, Comparison, DirectCall, DirectCallSignature, Expression, MatchArm, Pattern,
    ScalarType, Statement, ACTIVE_BOOTSTRAP_CAPACITY, ARCHIVED_BOOTSTRAP_CAPACITY,
    BOOTSTRAP_LENGTH_CONTRACT,
};

pub(super) fn check(statements: &[Statement]) -> bool {
    let [first, Statement::Let {
        id: accepted_first,
        ty: first_ty,
        initializer: Expression::Binding { id: first_join },
    }, second, Statement::Let {
        id: accepted_second,
        ty: second_ty,
        initializer: Expression::Binding { id: second_join },
    }, Statement::If {
        condition: Expression::LogicalNot { operand },
        then_branch,
        else_branch,
    }] = statements
    else {
        return false;
    };
    let Some((first_reference, first_input, first_temp)) = outcome(first, true) else {
        return false;
    };
    let Some((second_reference, second_input, second_temp)) = outcome(second, false) else {
        return false;
    };
    first_reference == second_reference
        && first_input == second_input
        && first_temp == *first_join
        && second_temp == *second_join
        && *first_ty == BodyType::boolean()
        && *second_ty == BodyType::boolean()
        && matches!(operand.as_ref(), Expression::LogicalAnd { left, right }
            if binding(left) == Some(*accepted_first) && binding(right) == Some(*accepted_second))
        && matches!(
            then_branch.as_slice(),
            [Statement::Return {
                value: Expression::Bool { value: false }
            }]
        )
        && else_branch.is_empty()
}

/// Recover the size and the joined success flag of one exact checked call.
fn outcome(statement: &Statement, first: bool) -> Option<(&DirectCall, u32, u32)> {
    let Statement::Match {
        scrutinee:
            Expression::DirectCall {
                reference,
                signature: DirectCallSignature::Checked { checked_scalar },
                arguments,
            },
        arms,
        temporary: None,
    } = statement
    else {
        return None;
    };
    if !matches!(
        reference.impl_hash.as_str(),
        ACTIVE_BOOTSTRAP_CAPACITY | ARCHIVED_BOOTSTRAP_CAPACITY
    ) || reference.required_contract_hash != BOOTSTRAP_LENGTH_CONTRACT
        || checked_scalar.parameters != [ScalarType::I32, ScalarType::I32]
        || checked_scalar.result != ScalarType::I32
    {
        return None;
    }
    let [left, right] = arguments.as_slice() else {
        return None;
    };
    let (size, limit, expected) = if first {
        (right, left, "9")
    } else {
        (left, right, "1284")
    };
    if !matches!(limit, Expression::Integer { ty: ScalarType::I32, value } if value == expected) {
        return None;
    }
    let [MatchArm {
        pattern: Pattern::Ok { payload: ok },
        statements: success,
    }, MatchArm {
        pattern: Pattern::Err { payload: err },
        statements: failure,
    }] = arms.as_slice()
    else {
        return None;
    };
    let Pattern::Binding { id: result } = ok.as_ref() else {
        return None;
    };
    let [Statement::TempLet {
        id: yes,
        ty: yes_type,
        initializer:
            Expression::Compare {
                operator: Comparison::Equal,
                left,
                right,
            },
    }] = success.as_slice()
    else {
        return None;
    };
    let [Statement::TempLet {
        id: no,
        ty: no_type,
        initializer: Expression::Bool { value: false },
    }] = failure.as_slice()
    else {
        return None;
    };
    if **err != Pattern::Wildcard
        || yes != no
        || *yes_type != BodyType::boolean()
        || *no_type != BodyType::boolean()
        || binding(left) != Some(*result)
        || !matches!(right.as_ref(), Expression::Integer { ty: ScalarType::I32, value } if value == "1")
    {
        return None;
    }
    Some((reference, binding(size)?, *yes))
}

fn binding(value: &Expression) -> Option<u32> {
    match value {
        Expression::Binding { id } => Some(*id),
        _ => None,
    }
}
