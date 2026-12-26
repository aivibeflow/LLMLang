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

fn copy_block(steps: &[Statement], mut names: Names, next: &mut u32) -> Result<Vec<Statement>> {
    let mut out = Vec::new();
    for step in steps {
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
                *then_branch = copy_block(then_branch, names.clone(), next)?;
                *else_branch = copy_block(else_branch, names.clone(), next)?;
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

impl ScalarBody {
    /// Expand one measured, top-level U32 loop with a literal positive bound.
    /// No dynamic iteration limit or truncation is used. Reject unsupported
    /// shapes, including uses of a path-dependent counter after a break.
    pub fn expand_counted_computation(&mut self) -> Result<()> {
        let Some(index) = self.statements.iter().position(|s| matches!(s, Statement::While { .. }))
        else { return Ok(()) };
        if self.callable_kind != ScalarCallableKind::Async {
            return Err(invalid("counted computation requires an async body"));
        }
        self.validate()?;
        let (prefix, rest) = self.statements.split_at(index);
        let [Statement::While { condition, body, measure }, suffix @ ..] = rest else { unreachable!() };
        let counter = measure.counter;
        let Some(Statement::Let { id, initializer: Expression::Integer { ty: ScalarType::U32, value }, .. }) = prefix.last()
        else { return Err(invalid("expected an adjacent U32 loop counter")) };
        if *id != counter || value != "0" || measure.direction != LoopDirection::IncrementToBound
            || !matches!(condition, Expression::Compare { operator: Comparison::Less, left, right }
                if **left == (Expression::Binding { id: counter }) && **right == measure.bound)
        {
            return Err(invalid("expected a zero-based counted computation"));
        }
        let Expression::Integer { ty: ScalarType::U32, value } = &measure.bound else {
            return Err(invalid("expected a literal computation bound"));
        };
        let bound = value.parse::<u32>().ok().filter(|n| (1..=8).contains(n))
            .ok_or_else(|| invalid("computation bound must be in 1..=8"))?;
        // validate() independently reconstructs the unique increment by one.
        let [Statement::Assign { place: Place::Local { id }, .. }, tail @ ..] = body.as_slice()
        else { return Err(invalid("increment the computation counter before any exit")) };
        if *id != counter {
            return Err(invalid("wrong computation counter"));
        }
        let mut out = prefix.to_vec();
        // Normalization allocates binding IDs in lexical order, including
        // branch locals. The immediately preceding counter is the last one.
        let mut names: Names = (0..=counter).map(|id| (id, id)).collect();
        let mut next = counter + 1;
        let mut current = &mut out;
        let mut has_break = false;
        for n in 1..=bound {
            // The pre-increment value is n-1. n <= 8 makes overflow impossible.
            current.push(Statement::Let {
                id: next, ty: BodyType::Scalar(ScalarType::U32),
                initializer: Expression::Integer { ty: ScalarType::U32, value: n.to_string() },
            });
            names.insert(counter, next);
            next += 1;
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
            current.extend(copy_block(&iteration, names.clone(), &mut next)?);
            if has_break {
                let Some(Statement::If { condition, .. }) = current.pop() else { unreachable!() };
                if n == bound {
                    current.push(Statement::Let {
                        id: next, ty: BodyType::Scalar(ScalarType::Bool), initializer: condition,
                    });
                    next += 1;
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
        }
        out.extend(copy_block(suffix, names, &mut next)?);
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
