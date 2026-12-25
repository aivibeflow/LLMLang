//! Straight-line ownership of locally stored futures. Nested control flow
//! requires a join/loop ownership proof and is outside this projection.
use super::*;

pub(super) fn validate(body: &ScalarBody) -> Result<BTreeSet<u32>> {
    let locals: BTreeSet<_> = body
        .statements
        .iter()
        .filter_map(|s| match s {
            Statement::Let {
                id,
                ty: BodyType::Computation(_),
                ..
            } => Some(*id),
            _ => None,
        })
        .collect();
    if locals.is_empty() {
        return Ok(locals);
    }
    if body.callable_kind != ScalarCallableKind::Async
        || body.callable_form != ScalarCallableForm::Ordinary
    {
        return Err(invalid("cold locals require an async body"));
    }
    let mut live = BTreeSet::new();
    for step in &body.statements {
        let value = match step {
            Statement::Let { initializer, .. } => initializer,
            Statement::Return { value } => value,
            _ => return Err(invalid("unclassified control flow across a cold binding")),
        };
        if BoundaryFacts::scan(std::slice::from_ref(step)).awaits
            != usize::from(matches!(value, Expression::Await { .. }))
        {
            return Err(invalid(
                "a stored computation requires a distinct poll statement",
            ));
        }
        if let Expression::Await { operand } = value {
            if let Expression::Binding { id } = operand.as_ref() {
                if !live.remove(id) {
                    return Err(invalid("future is not live or was already consumed"));
                }
            }
        }
        if let Statement::Let {
            id,
            ty: BodyType::Computation(_),
            initializer,
        } = step
        {
            if !matches!(
                initializer,
                Expression::DirectCall {
                    signature: DirectCallSignature::Scalar(_),
                    ..
                }
            ) {
                return Err(invalid("expected a direct cold provider"));
            }
            live.insert(*id);
        }
    }
    if !live.is_empty() {
        return Err(invalid("unconsumed cold computation"));
    }
    Ok(locals)
}
