//! Ownership across moves and control-flow joins. Only continuing paths
//! participate in a join. Every normal exit must consume its live futures.
use super::*;

type Live = BTreeSet<u32>;

fn collect(steps: &[Statement], locals: &mut Live) {
    for step in steps {
        match step {
            Statement::Let {
                id,
                ty: BodyType::Computation(_),
                ..
            } => {
                locals.insert(*id);
            }
            Statement::While { body, .. } => collect(body, locals),
            Statement::If {
                then_branch,
                else_branch,
                ..
            } => {
                collect(then_branch, locals);
                collect(else_branch, locals);
            }
            _ => (),
        }
    }
}

pub(super) fn validate(body: &ScalarBody) -> Result<Live> {
    let mut locals = Live::new();
    collect(&body.statements, &mut locals);
    if locals.is_empty() {
        return Ok(locals);
    }
    if body.callable_kind != ScalarCallableKind::Async
        || body.callable_form != ScalarCallableForm::Ordinary
    {
        return Err(invalid("cold locals require an async body"));
    }
    if flow(&body.statements, Live::new(), None)?.is_some_and(|live| !live.is_empty()) {
        return Err(invalid("unconsumed cold computation"));
    }
    Ok(locals)
}

fn take(live: &mut Live, id: &u32) -> Result<()> {
    if !live.remove(id) {
        return Err(invalid("future is not live or was already consumed"));
    }
    Ok(())
}

fn flow(steps: &[Statement], mut live: Live, entry: Option<&Live>) -> Result<Option<Live>> {
    for step in steps {
        if let Statement::If { condition, .. } | Statement::While { condition, .. } = step {
            let mut facts = BoundaryFacts::default();
            facts.expr(condition);
            if facts.awaits != 0 {
                return Err(invalid("a poll cannot be hidden in a control-flow condition"));
            }
        }
        let value = match step {
            Statement::While { body, .. } => {
                if flow(body, live.clone(), Some(&live))?.is_some_and(|after| after != live) {
                    return Err(invalid("future ownership changed on loop backedge"));
                }
                continue;
            }
            Statement::Break | Statement::Continue => {
                if entry != Some(&live) {
                    return Err(invalid("future ownership changed at loop exit"));
                }
                return Ok(None);
            }
            Statement::Assign { place: Place::Local { id }, value }
                if entry.is_some() && is_increment_by_one(value, *id) => continue,
            Statement::If {
                then_branch,
                else_branch,
                ..
            } => {
                let yes = flow(then_branch, live.clone(), entry)?;
                let no = flow(else_branch, live, entry)?;
                live = match (yes, no) {
                    (Some(a), Some(b)) if a != b => {
                        return Err(invalid("inconsistent future ownership at branch join"))
                    }
                    (Some(a), _) | (_, Some(a)) => a,
                    (None, None) => return Ok(None),
                };
                continue;
            }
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
                take(&mut live, id)?;
            }
        }
        if let Statement::Let {
            id,
            ty: BodyType::Computation(_),
            ..
        } = step
        {
            match value {
                Expression::DirectCall {
                    signature: DirectCallSignature::Scalar(_),
                    ..
                } => (),
                Expression::Binding { id: source } => take(&mut live, source)?,
                _ => return Err(invalid("expected a direct cold provider or move")),
            }
            live.insert(*id);
        }
        if matches!(step, Statement::Return { .. }) {
            if !live.is_empty() {
                return Err(invalid("unconsumed cold computation"));
            }
            return Ok(None);
        }
    }
    Ok(Some(live))
}
