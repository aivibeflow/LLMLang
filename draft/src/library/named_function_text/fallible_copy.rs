//! Guarded reserve, one or two bounded copies and a single consuming return.
use crate::canonical_ast::*;

pub(super) const SOURCE: &str = r#"{
    let __count = slice::len(__input);
    if __count > 18446744073709551615usize - __spare { return Err(__failure); }
    let __reserved: Option<Allocation<U8>> = allocation::try_values(__spare + __count);
    match __reserved {
        Some(__storage) => {
            let mut __output = __storage;
            if !call("__writer", "__writer_contract", &mut __output, __input) { return Err(__failure); }
            Ok(allocation::into_values(__output))
        },
        None => Err(__failure),
    }
}"#;

pub(super) const PAIR: &str = r#"{
    let __count = slice::len(__input);
    if __count > 18446744073709551615usize - slice::len(__suffix) { return Err(__failure); }
    let __reserved: Option<Allocation<U8>> = allocation::try_values(slice::len(__suffix) + __count);
    match __reserved {
        Some(__storage) => {
            let mut __output = __storage;
            if !call("__writer", "__writer_contract", &mut __output, __input) { return Err(__failure); }
            if !call("__writer", "__writer_contract", &mut __output, __suffix) { return Err(__failure); }
            Ok(allocation::into_values(__output))
        },
        None => Err(__failure),
    }
}"#;

pub fn author(source: &str) -> crate::Result<super::NamedFunctionText> {
    if source.len() > 4096 {
        return Err(crate::invalid("oversized fallible copy body"));
    }
    // Printing the parsed type normalizes adjacent generic closers
    // before token comparison, including Option<Allocation<U8> >.
    let syntax = super::compound::parse(source)?;
    let normalized = super::compound::render(&syntax)?;
    super::NamedFunctionText::from_source_tokens(
        normalized
            .parse()
            .map_err(|_| crate::invalid("invalid copy expression"))?,
    )
}

pub(super) fn body(reference: DirectCall, pair: bool) -> ScalarBody {
    use Expression as E;
    use Statement as S;
    let bind = |id| Box::new(E::Binding { id });
    let fail = || S::Return {
        value: E::Err { operand: bind(2) },
    };
    let byte = BodyType::Scalar(ScalarType::U8);
    let size = BodyType::Scalar(ScalarType::Usize);
    let input = BodyType::Sequence {
        element: Box::new(byte.clone()),
        role: BorrowRole::Shared,
    };
    let owner = |kind, borrow| BodyType::Owner {
        element: Box::new(byte.clone()),
        kind,
        borrow,
    };
    let storage = owner(OwnerKind::Allocation, OwnerBorrow::Owned);
    let signature = DirectCallSignature::borrowed(
        vec![
            owner(OwnerKind::Allocation, OwnerBorrow::Exclusive),
            input.clone(),
        ],
        BodyType::Scalar(ScalarType::Bool),
    )
    .expect("bounded append signature");
    let extra = || {
        if pair {
            Box::new(E::SliceLen { operand: bind(1) })
        } else {
            bind(1)
        }
    };
    let append = |id| S::If {
        condition: E::LogicalNot {
            operand: Box::new(E::DirectCall {
                reference: reference.clone(),
                signature: signature.clone(),
                arguments: vec![*bind(6), *bind(id)],
            }),
        },
        then_branch: vec![fail()],
        else_branch: vec![],
    };
    let mut writes = vec![
        S::Let {
            id: 6,
            ty: storage.clone(),
            initializer: *bind(5),
        },
        append(0),
    ];
    if pair {
        writes.push(append(1));
    }
    writes.push(S::Return {
        value: E::Ok {
            operand: Box::new(E::IntoValues { owner: bind(6) }),
        },
    });
    ScalarBody {
        callable_kind: ScalarCallableKind::Synchronous,
        callable_form: ScalarCallableForm::Ordinary,
        parameters: vec![
            input.clone(),
            if pair { input } else { size.clone() },
            byte.clone(),
        ],
        result: BodyType::Result(
            Box::new(owner(OwnerKind::Vector, OwnerBorrow::Owned)),
            Box::new(byte),
        ),
        statements: vec![
            S::Let {
                id: 3,
                ty: size,
                initializer: E::SliceLen { operand: bind(0) },
            },
            S::If {
                condition: E::Compare {
                    operator: Comparison::Greater,
                    left: bind(3),
                    right: Box::new(E::CheckedArithmetic {
                        operator: CheckedArithmetic::Subtract,
                        left: Box::new(E::Integer {
                            ty: ScalarType::Usize,
                            value: u64::MAX.to_string(),
                        }),
                        right: extra(),
                    }),
                },
                then_branch: vec![fail()],
                else_branch: vec![],
            },
            S::Let {
                id: 4,
                ty: BodyType::Option(Box::new(storage.clone())),
                initializer: E::TryValues {
                    capacity: Box::new(E::CheckedArithmetic {
                        operator: CheckedArithmetic::Add,
                        left: extra(),
                        right: bind(3),
                    }),
                },
            },
            S::Match {
                scrutinee: *bind(4),
                temporary: None,
                arms: vec![
                    MatchArm {
                        pattern: Pattern::Some {
                            payload: Box::new(Pattern::Binding { id: 5 }),
                        },
                        statements: writes,
                    },
                    MatchArm {
                        pattern: Pattern::None,
                        statements: vec![fail()],
                    },
                ],
            },
        ],
    }
}

pub fn reference(ast: &ScalarBody) -> Option<&DirectCall> {
    let Statement::Match { arms, .. } = ast.statements.get(3)? else {
        return None;
    };
    let Statement::If {
        condition: Expression::LogicalNot { operand },
        ..
    } = arms.first()?.statements.get(1)?
    else {
        return None;
    };
    let Expression::DirectCall { reference, .. } = operand.as_ref() else {
        return None;
    };
    (ast == &body(
        reference.clone(),
        matches!(ast.parameters.get(1), Some(BodyType::Sequence { .. })),
    ))
        .then_some(reference)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_loans_must_replay_in_order_on_the_same_fresh_owner() {
        let ast = body(
            DirectCall {
                impl_hash: "a".repeat(64),
                required_contract_hash: "b".repeat(64),
            },
            true,
        );
        ast.validate().unwrap();
        for change in 0..5 {
            let mut changed = ast.clone();
            let Statement::Match { arms, .. } = &mut changed.statements[3] else {
                unreachable!()
            };
            let steps = &mut arms[0].statements;
            match change {
                0 => steps.swap(1, 2),
                1 => {
                    steps.remove(2);
                }
                _ => {
                    let Statement::If {
                        condition: Expression::LogicalNot { operand },
                        ..
                    } = &mut steps[2]
                    else {
                        unreachable!()
                    };
                    let Expression::DirectCall {
                        reference,
                        arguments,
                        ..
                    } = operand.as_mut()
                    else {
                        unreachable!()
                    };
                    match change {
                        2 => arguments[0] = Expression::Binding { id: 5 },
                        3 => arguments[1] = Expression::Binding { id: 0 },
                        _ => reference.required_contract_hash = "c".repeat(64),
                    }
                }
            }
            assert!(reference(&changed).is_none());
            assert!(changed.validate().is_err());
        }
    }

    #[test]
    fn fresh_loan_requires_complete_guarded_owner_path() {
        let ast = body(
            DirectCall {
                impl_hash: "a".repeat(64),
                required_contract_hash: "b".repeat(64),
            },
            false,
        );
        ast.validate().unwrap();
        let mut short = ast.clone();
        let Statement::Let {
            initializer: Expression::TryValues { capacity },
            ..
        } = &mut short.statements[2]
        else {
            unreachable!()
        };
        **capacity = Expression::Binding { id: 1 };
        assert!(short.validate().is_err());
        let mut moved = ast;
        let Statement::Match { arms, .. } = &mut moved.statements[3] else {
            unreachable!()
        };
        let Statement::Return {
            value: Expression::Ok { operand },
        } = &mut arms[0].statements[2]
        else {
            unreachable!()
        };
        **operand = Expression::IntoValues {
            owner: Box::new(Expression::Binding { id: 5 }),
        };
        assert!(moved.validate().is_err());
    }
}
