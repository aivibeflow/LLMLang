//! Exact finite expansion shared by proof and native scalar lowering.
//! The stored AST and its call references remain unexpanded.
use super::{
    expression, statement, unsupported, validation, Comparison, Expression, Result, Statement,
};
use llmlang_spg::canonical_ast::{LoopDirection, Place, ScalarCallableKind};
use serde_json::{json, Value};

fn literal(expr: &Expression) -> Result<i128> {
    match expr {
        Expression::Integer { value, .. } => value.parse().map_err(validation),
        Expression::I64 { value } => Ok(i128::from(*value)),
        _ => Err(unsupported("nonliteral counted loop endpoint")),
    }
}

pub(crate) fn contains(items: &[Statement]) -> bool {
    items.iter().any(|item| match item {
        Statement::While { .. } => true,
        Statement::If {
            then_branch,
            else_branch,
            ..
        } => contains(then_branch) || contains(else_branch),
        Statement::Block { statements } => contains(statements),
        _ => false,
    })
}

// The canonical validator has independently re-derived the measure. Requiring
// adjacent initialization excludes any intervening write. A strict comparison
// makes the last increment representable even at the maximum literal bound.
pub(crate) fn expand(
    items: &[Statement],
    parameters: &[String],
    kind: ScalarCallableKind,
) -> Result<Vec<Value>> {
    if kind != ScalarCallableKind::Synchronous {
        return Err(unsupported("counted loop across a suspension boundary"));
    }
    let mut budget = 256;
    block(items, parameters, &mut budget, None)
}

struct Iteration<'a> {
    live: &'a str,
    counter: u32,
    advanced: bool,
    guards: usize,
}

fn block(
    items: &[Statement],
    parameters: &[String],
    budget: &mut usize,
    mut iteration: Option<Iteration<'_>>,
) -> Result<Vec<Value>> {
    let mut out = Vec::new();
    for (index, item) in items.iter().enumerate() {
        *budget = budget
            .checked_sub(1)
            .ok_or_else(|| unsupported("counted loop expansion budget"))?;
        match item {
            Statement::While {
                condition,
                body,
                measure,
            } => {
                let counter = measure.counter;
                let Some(Statement::Let {
                    id, initializer, ..
                }) = items[..index].last()
                else {
                    return Err(unsupported("nonadjacent counter initialization"));
                };
                let Expression::Compare {
                    operator: Comparison::Less,
                    left,
                    right,
                } = condition
                else {
                    return Err(unsupported("non-strict counted loop guard"));
                };
                if *id != counter
                    || measure.direction != LoopDirection::IncrementToBound
                    || **left != (Expression::Binding { id: counter })
                    || **right != measure.bound
                {
                    return Err(unsupported("non-unit counted loop"));
                }
                let n = literal(right)? - literal(initializer)?;
                if !(1..=64).contains(&n) {
                    return Err(unsupported(
                        "counted loop outside the 1..=64 expansion range",
                    ));
                }
                let mut live = format!("loop_live_{counter}");
                while parameters.contains(&live) {
                    live.push('_');
                }
                let breaks = body.iter().any(|s| {
                    matches!(s, Statement::If { then_branch, .. }
                    if matches!(then_branch.as_slice(), [Statement::Break]))
                });
                let mut test = expression(condition, parameters)?;
                if breaks {
                    out.push(json!(["let", live, ["bool", true]]));
                    test = json!(["bin", "&&", ["var", live], test]);
                }
                // Exactly n possible iterations. Every fallthrough and
                // continue executes the unique increment. A break disables
                // this loop only. Its suffix is never evaluated.
                for _ in 0..n {
                    let state = Iteration {
                        live: &live,
                        counter,
                        advanced: false,
                        guards: 0,
                    };
                    let steps = block(body, parameters, budget, Some(state))?;
                    out.push(json!(["if", test, steps, []]));
                }
            }
            Statement::If {
                condition,
                then_branch,
                else_branch,
            } => {
                let test = expression(condition, parameters)?;
                if let Some(state) = iteration.as_mut() {
                    if else_branch.is_empty()
                        && matches!(
                            then_branch.as_slice(),
                            [Statement::Break] | [Statement::Continue]
                        )
                    {
                        state.guards += 1;
                        if state.guards > 12 {
                            return Err(unsupported("counted guard nesting limit"));
                        }
                        let stop = matches!(then_branch.as_slice(), [Statement::Break]);
                        if !stop && !state.advanced {
                            return Err(unsupported("continue before counted progress"));
                        }
                        let rest = &items[index + 1..];
                        if stop {
                            let set = json!(["assign", state.live, ["bool", false]]);
                            let suffix = block(rest, parameters, budget, iteration)?;
                            out.push(json!(["if", test, [set], suffix]));
                        } else {
                            if rest.is_empty() {
                                return Err(unsupported("empty continue suffix"));
                            }
                            let suffix = block(rest, parameters, budget, iteration)?;
                            out.push(json!([
                                "if",
                                ["bin", "==", test, ["bool", false]],
                                suffix,
                                []
                            ]));
                        }
                        return Ok(out);
                    }
                }
                let yes = block(then_branch, parameters, budget, None)?;
                let no = block(else_branch, parameters, budget, None)?;
                out.push(json!(["if", test, yes, no]));
            }
            Statement::Block { .. } => {
                return Err(unsupported("standalone block in counted projection"))
            }
            _ => {
                if let (
                    Some(state),
                    Statement::Assign {
                        place: Place::Local { id },
                        ..
                    },
                ) = (&mut iteration, item)
                {
                    if state.counter == *id {
                        state.advanced = true;
                    }
                }
                out.push(statement(item, parameters)?);
            }
        }
    }
    Ok(out)
}
