//! Exact finite expansion for the closed scalar async projection. The stored
//! AST and all identities retain the original measured loop. Each occurrence
//! gets fresh bindings before proof, scheduling and native poll projection.
use super::*;

type Names = BTreeMap<u32, u32>;

fn rename(value: &mut Expression, names: &Names) -> Result<()> {
    use Expression::*;
    match value {
        Binding { id } => {
            *id = *names.get(id).ok_or_else(|| invalid("unavailable loop binding"))?;
        }
        Bool { .. } | I64 { .. } | Integer { .. } => (),
        Compare { left, right, .. } | CheckedArithmetic { left, right, .. } => {
            rename(left, names)?;
            rename(right, names)?;
        }
        DirectCall { arguments, .. } => {
            for argument in arguments {
                rename(argument, names)?;
            }
        }
        Await { operand } => rename(operand, names)?,
        _ => return Err(invalid("unsupported expression in counted computation")),
    }
    Ok(())
}

fn copy_block(steps: &[Statement], mut names: Names, next: &mut u32, budget: &mut u32) -> Result<Vec<Statement>> {
    let mut out = Vec::new();
    for (i, step) in steps.iter().enumerate() {
        if matches!(step, Statement::While { .. }) {
            out.extend(expand_loop(&steps[..i], step, &mut names, next, budget)?);
            continue;
        }
        let mut copy = step.clone();
        match &mut copy {
            Statement::Let { id, initializer, .. } => {
                rename(initializer, &names)?;
                names.insert(*id, *next);
                *id = *next;
                *next += 1;
            }
            Statement::Return { value } => rename(value, &names)?,
            Statement::If { condition, then_branch, else_branch } => {
                rename(condition, &names)?;
                *then_branch = copy_block(then_branch, names.clone(), next, budget)?;
                *else_branch = copy_block(else_branch, names.clone(), next, budget)?;
            }
            _ => return Err(invalid("unsupported counted computation control flow")),
        }
        out.push(copy);
    }
    Ok(out)
}

fn negated(value: Expression) -> Expression {
    Expression::Compare {
        operator: Comparison::Equal,
        left: Box::new(value),
        right: Box::new(Expression::Bool { value: false }),
    }
}

// Preserve the ownership join of a conditional exit. Work before the
// guard may own a computation. The exiting arm and the remaining path
// must settle it independently. A break nests subsequent trips only on
// the remaining path. Both arms of a continue rejoin at the next trip.
fn settlement_exit(tail: &[Statement]) -> Option<(Vec<Statement>, bool)> {
    for (i, step) in tail.iter().enumerate() {
        let Statement::If { condition, then_branch, else_branch } = step else { continue };
        let Some((exit, settlement)) = then_branch.split_last() else { continue };
        let breaks = match exit {
            Statement::Continue => false,
            Statement::Break => true,
            _ => continue,
        };
        // Keep the previous canonical projection of empty guard arms.
        if settlement.is_empty() && else_branch.is_empty()
            && (breaks && i + 1 == tail.len() || !breaks && i == 0)
        {
            return None;
        }
        let mut iteration = tail[..i].to_vec();
        let mut remaining = else_branch.clone();
        remaining.extend_from_slice(&tail[i + 1..]);
        iteration.push(Statement::If {
            condition: condition.clone(),
            then_branch: settlement.to_vec(),
            else_branch: remaining,
        });
        return Some((iteration, breaks));
    }
    None
}

fn expand_loop(
    prefix: &[Statement], step: &Statement, names: &mut Names, next: &mut u32, budget: &mut u32,
) -> Result<Vec<Statement>> {
    let Statement::While { condition, body, measure } = step else { unreachable!() };
    let counter = measure.counter;
    let Some(Statement::Let { id, initializer: Expression::Integer { ty: ScalarType::U32, value }, .. }) = prefix.last()
    else { return Err(invalid("expected an adjacent U32 loop counter")) };
    if *id != counter || value != "0" || measure.direction != LoopDirection::IncrementToBound
        || !matches!(condition, Expression::Compare { operator: Comparison::Less, left, right }
            if **left == (Expression::Binding { id: counter }) && **right == measure.bound)
    {
        return Err(invalid("expected a zero-based counted computation"));
    }
    // A dynamic limit is accepted only with a dominating source guard.
    // It cannot change between the guard and the loop, or in the loop
    // (the measured-loop validator independently checks the latter).
    let (value, dynamic) = match &measure.bound {
        Expression::Integer { ty: ScalarType::U32, value } => (value, None),
        Expression::Binding { id } if *id != counter => {
            let [.., Statement::If {
                condition: Expression::Compare { operator: Comparison::Greater, left, right },
                then_branch, else_branch,
            }, _] = prefix else { return Err(invalid("missing computation bound guard: a loop measure does not supply a scalar invariant")) };
            if **left != measure.bound || !matches!(then_branch.as_slice(), [Statement::Return { .. }])
                || !else_branch.is_empty()
            {
                return Err(invalid("expected a returning computation bound guard"));
            }
            let Expression::Integer { ty: ScalarType::U32, value } = right.as_ref() else {
                return Err(invalid("expected a literal computation bound guard"));
            };
            (value, Some(*names.get(id).ok_or_else(|| invalid("missing computation bound"))?))
        }
        _ => return Err(invalid("unsupported computation bound")),
    };
    let bound = value.parse::<u32>().ok().filter(|n| (1..=8).contains(n))
        .ok_or_else(|| invalid("computation bound must be in 1..=8"))?;
    // validate() independently reconstructs the unique increment by one.
    let [Statement::Assign { place: Place::Local { id }, .. }, tail @ ..] = body.as_slice()
    else { return Err(invalid("increment the computation counter before any exit")) };
    if *id != counter {
        return Err(invalid("wrong computation counter"));
    }
    *budget = budget.checked_sub(bound).ok_or_else(|| invalid("nested computation expansion budget exceeded"))?;
    let mut out = Vec::new();
    let mut current = &mut out;
    let mut has_break = false;
    for n in 1..=bound {
        if let Some(limit) = dynamic {
            // Trip n executes iff limit >= n. Nesting guards preserves
            // zero trips and all intervening early exits.
            current.push(Statement::If {
                condition: Expression::Compare {
                    operator: Comparison::GreaterOrEqual,
                    left: Box::new(Expression::Binding { id: limit }),
                    right: Box::new(Expression::Integer { ty: ScalarType::U32, value: n.to_string() }),
                },
                then_branch: vec![], else_branch: vec![],
            });
            let Some(Statement::If { then_branch, .. }) = current.last_mut() else { unreachable!() };
            current = then_branch;
        }
        // The pre-increment value is n-1. n <= 8 makes overflow impossible.
        current.push(Statement::Let {
            id: *next, ty: BodyType::Scalar(ScalarType::U32),
            initializer: Expression::Integer { ty: ScalarType::U32, value: n.to_string() },
        });
        names.insert(counter, *next);
        *next += 1;
        if let Some((iteration, breaks)) = settlement_exit(tail) {
            current.extend(copy_block(&iteration, names.clone(), next, budget)?);
            if breaks {
                has_break = true;
                let Some(Statement::If { else_branch, .. }) = current.last_mut() else { unreachable!() };
                current = else_branch;
            }
            continue;
        }
        let mut iteration = tail.to_vec();
        // A leading continue guard skips exactly this iteration's work.
        if let [Statement::If { condition, then_branch, else_branch }, work @ ..] = tail {
            if matches!(then_branch.as_slice(), [Statement::Continue]) && else_branch.is_empty() {
                iteration = vec![Statement::If {
                    condition: negated(condition.clone()), then_branch: work.to_vec(), else_branch: vec![],
                }];
            }
        }
        // A trailing break guard skips all remaining iterations. Retain
        // its evaluation even on the last trip, including checked errors.
        if let Some(Statement::If { then_branch, else_branch, .. }) = iteration.last_mut() {
            if matches!(then_branch.as_slice(), [Statement::Break]) && else_branch.is_empty() {
                then_branch.clear();
                has_break = true;
            }
        }
        current.extend(copy_block(&iteration, names.clone(), next, budget)?);
        if has_break {
            let Some(Statement::If { condition, .. }) = current.pop() else { unreachable!() };
            if n == bound {
                current.push(Statement::Let {
                    id: *next, ty: BodyType::Scalar(ScalarType::Bool), initializer: condition,
                });
                *next += 1;
            } else {
                current.push(Statement::If {
                    condition: negated(condition), then_branch: vec![], else_branch: vec![],
                });
                let Some(Statement::If { then_branch, .. }) = current.last_mut() else { unreachable!() };
                current = then_branch;
            }
        }
    }
    if has_break {
        names.remove(&counter);
    } else if let Some(limit) = dynamic {
        names.insert(counter, limit);
    }
    Ok(out)
}

impl ScalarBody {
    /// Preserve the measured AST in storage. Expand whole loops only after
    /// checking their affine backedges and exits, then validate fresh IDs.
    pub fn expand_counted_computation(&mut self) -> Result<()> {
        let Some(index) = self.statements.iter().position(|s| matches!(s, Statement::While { .. }))
        else { return Ok(()) };
        if self.callable_kind != ScalarCallableKind::Async {
            return Err(invalid("counted computation requires an async body"));
        }
        self.validate()?;
        let (prefix, rest) = self.statements.split_at(index);
        let [step @ Statement::While { measure, .. }, suffix @ ..] = rest else { unreachable!() };
        let counter = measure.counter;
        let mut out = prefix.to_vec();
        let mut names: Names = (0..=counter).map(|id| (id, id)).collect();
        let mut next = counter + 1;
        let mut budget = 16;
        out.extend(expand_loop(prefix, step, &mut names, &mut next, &mut budget)?);
        out.extend(copy_block(suffix, names, &mut next, &mut budget)?);
        self.statements = out;
        self.validate()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counted() -> ScalarBody {
        let literal = |n: u32| Expression::Integer { ty: ScalarType::U32, value: n.to_string() };
        let counter = || Box::new(Expression::Binding { id: 0 });
        ScalarBody {
            callable_form: ScalarCallableForm::Ordinary,
            callable_kind: ScalarCallableKind::Async,
            parameters: vec![],
            result: BodyType::Scalar(ScalarType::U32),
            statements: vec![
                Statement::Let { id: 0, ty: BodyType::Scalar(ScalarType::U32), initializer: literal(0) },
                Statement::While {
                    condition: Expression::Compare {
                        operator: Comparison::Less, left: counter(), right: Box::new(literal(3)),
                    },
                    measure: LoopMeasure {
                        counter: 0, bound: literal(3), direction: LoopDirection::IncrementToBound,
                    },
                    body: vec![
                        Statement::Assign { place: Place::Local { id: 0 }, value: Expression::CheckedArithmetic {
                            operator: CheckedArithmetic::Add, left: counter(), right: Box::new(literal(1)),
                        }},
                        Statement::Let { id: 1, ty: BodyType::Computation(ScalarType::U32),
                            initializer: Expression::DirectCall {
                                reference: DirectCall { impl_hash: "a".repeat(64), required_contract_hash: "b".repeat(64) },
                                signature: DirectCallSignature::Scalar(ScalarCallSignature {
                                    parameters: vec![ScalarType::U32], result: ScalarType::U32,
                                }),
                                arguments: vec![*counter()],
                            },
                        },
                        Statement::Let { id: 2, ty: BodyType::Scalar(ScalarType::U32),
                            initializer: Expression::Await { operand: Box::new(Expression::Binding { id: 1 }) },
                        },
                    ],
                },
                Statement::Return { value: *counter() },
            ],
        }
    }

    #[test]
    fn distinct_captures_and_polls_per_iteration() {
        let mut body = counted();
        body.expand_counted_computation().unwrap();
        assert_eq!(body.statements.len(), 11);
        for n in 0..3 {
            let i = 1 + 3 * n;
            let Statement::Let { initializer: Expression::Integer { value, .. }, .. } = &body.statements[i]
                else { panic!("missing counter") };
            assert_eq!(value, &(n + 1).to_string());
            let Statement::Let { initializer: Expression::DirectCall { arguments, .. }, .. } = &body.statements[i+1]
                else { panic!("missing provider") };
            assert_eq!(arguments, &[Expression::Binding { id: i as u32 }]);
            let Statement::Let { initializer: Expression::Await { operand }, .. } = &body.statements[i+2]
                else { panic!("missing poll") };
            assert_eq!(**operand, Expression::Binding { id: i as u32 + 1 });
        }
        assert_eq!(body.statements[10], Statement::Return { value: Expression::Binding { id: 7 } });
    }

    #[test]
    fn stale_measure_and_lost_iteration_owner_are_refused() {
        let mut stale = counted();
        let Statement::While { measure, .. } = &mut stale.statements[1] else { unreachable!() };
        measure.counter = 1;
        assert!(stale.expand_counted_computation().unwrap_err().to_string().contains("measure"));
        let mut lost = counted();
        let Statement::While { body, .. } = &mut lost.statements[1] else { unreachable!() };
        body.pop();
        assert!(lost.expand_counted_computation().unwrap_err().to_string().contains("backedge"));
    }
}
