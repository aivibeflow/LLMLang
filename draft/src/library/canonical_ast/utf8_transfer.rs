//! Affine transfer from an allocation to either arm of an owned UTF-8 result.
use super::{
    BodyType, Expression, OwnerBorrow, OwnerKind, Pattern, ScalarBody, ScalarType, Statement,
};
use crate::{invalid, FunctionSignature, Result};
use serde_json::json;

pub const SOURCE_RESULT: &str = r#"{"result":["Text","Allocation<U8>"]}"#;

pub fn signature(declaration: &FunctionSignature) -> bool {
    let typed = &declaration.typed;
    typed["result"] == json!({"result":["Text","Allocation<U8>"]})
        && typed["parameters"].as_array().is_some_and(|parameters|
            matches!(parameters.as_slice(), [owner] if owner["type"] == "Allocation<U8>"))
        && typed.get("type_parameters").is_none()
        && declaration.callable_kind() == crate::CallableKind::Synchronous
        && typed.get("safety").is_none()
}

pub(crate) fn owner_type() -> BodyType {
    BodyType::Owner {
        element: Box::new(BodyType::Scalar(ScalarType::U8)),
        kind: OwnerKind::Allocation,
        borrow: OwnerBorrow::Owned,
    }
}

pub(crate) fn result_type() -> BodyType {
    BodyType::Result(Box::new(BodyType::Text), Box::new(owner_type()))
}

pub fn covers(body: &ScalarBody) -> bool {
    body.parameters == [owner_type()] && body.result == result_type()
}

/// At each point there is one usable value. An alias moves it to a new
/// slot. Conversion moves the allocation to the sum exactly once. An
/// unconsumed result cannot disappear or be replaced by a different owner.
pub fn check(body: &ScalarBody) -> Result<()> {
    let invalid_flow =
        || invalid("UTF-8 transfer requires one live owner and return of both outcomes");
    if !covers(body)
        || body.callable_form != Default::default()
        || body.callable_kind != Default::default()
    {
        return Err(invalid_flow());
    }
    let Some((returned, initializers)) = body.statements.split_last() else {
        return Err(invalid_flow());
    };
    let mut live = 0;
    let mut converted = false;
    let transfer = |expr: &Expression, live: u32, converted: bool| -> Result<bool> {
        match expr {
            Expression::Binding { id } if *id == live => Ok(converted),
            Expression::IntoUtf8 { owner }
                if !converted
                    && matches!(owner.as_ref(), Expression::Binding { id } if *id == live) =>
            {
                Ok(true)
            }
            _ => Err(invalid_flow()),
        }
    };
    for (slot, statement) in (1u32..).zip(initializers) {
        let Statement::Let {
            id,
            ty,
            initializer,
        } = statement
        else {
            return Err(invalid_flow());
        };
        converted = transfer(initializer, live, converted)?;
        if *id != slot
            || *ty
                != if converted {
                    result_type()
                } else {
                    owner_type()
                }
        {
            return Err(invalid_flow());
        }
        live = slot;
    }
    match returned {
        Statement::Return { value } if transfer(value, live, converted)? => Ok(()),
        Statement::Match {
            scrutinee,
            arms,
            temporary: None,
        } if transfer(scrutinee, live, converted)? => {
            let [first, second] = arms.as_slice() else {
                return Err(invalid_flow());
            };
            if std::mem::discriminant(&first.pattern) == std::mem::discriminant(&second.pattern) {
                return Err(invalid_flow());
            }
            for (offset, arm) in (1u32..).zip(arms) {
                let (payload, value) = match (&arm.pattern, arm.statements.as_slice()) {
                    (
                        Pattern::Ok { payload },
                        [Statement::Return {
                            value: Expression::Ok { operand },
                        }],
                    )
                    | (
                        Pattern::Err { payload },
                        [Statement::Return {
                            value: Expression::Err { operand },
                        }],
                    ) => (payload.as_ref(), operand.as_ref()),
                    _ => return Err(invalid_flow()),
                };
                let id = u32::try_from(initializers.len())
                    .ok()
                    .and_then(|n| n.checked_add(offset))
                    .ok_or_else(invalid_flow)?;
                if !matches!((payload, value), (Pattern::Binding { id: actual }, Expression::Binding { id: returned })
                    if *actual == id && *returned == id)
                {
                    return Err(invalid_flow());
                }
            }
            Ok(())
        }
        _ => Err(invalid_flow()),
    }
}
