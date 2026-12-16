//! Read-only dispatch over the ADR-032 startup argument owner.
use super::{BodyType, Comparison, Expression, ScalarBody, ScalarType, Statement};
use crate::{invalid, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArgumentGuard {
    pub index: u64,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arm {
    pub count: u64,
    pub guard: Option<ArgumentGuard>,
    pub status: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dispatch {
    pub arms: Vec<Arm>,
    pub fallback: i32,
}

fn binding(id: u32) -> Expression {
    Expression::Binding { id }
}

fn integer(ty: ScalarType, value: impl ToString) -> Expression {
    Expression::Integer {
        ty,
        value: value.to_string(),
    }
}

fn equal(left: Expression, right: Expression) -> Expression {
    Expression::Compare {
        operator: Comparison::Equal,
        left: Box::new(left),
        right: Box::new(right),
    }
}

fn exit(status: i32) -> Statement {
    Statement::Return {
        value: integer(ScalarType::I32, status),
    }
}

impl Dispatch {
    pub fn project(&self) -> Result<ScalarBody> {
        let mut statements = vec![Statement::Let {
            id: 1,
            ty: BodyType::Scalar(ScalarType::Usize),
            initializer: Expression::SliceLen {
                operand: Box::new(binding(0)),
            },
        }];
        for arm in &self.arms {
            let count = equal(binding(1), integer(ScalarType::Usize, arm.count));
            let condition = if let Some(guard) = &arm.guard {
                if guard.index >= arm.count {
                    return Err(invalid(
                        "startup argument index must be below the matched count",
                    ));
                }
                let argument = Expression::Index {
                    base: Box::new(binding(0)),
                    index: Box::new(integer(ScalarType::Usize, guard.index)),
                };
                let view = Expression::RangeSlice {
                    base: Box::new(argument),
                    start: Box::new(integer(ScalarType::Usize, 0)),
                    end: None,
                };
                Expression::LogicalAnd {
                    left: Box::new(count),
                    right: Box::new(equal(
                        view,
                        Expression::ByteString {
                            length: guard.bytes.len() as u64,
                            bytes: guard.bytes.clone(),
                        },
                    )),
                }
            } else {
                count
            };
            statements.push(Statement::If {
                condition,
                then_branch: vec![exit(arm.status)],
                else_branch: Vec::new(),
            });
        }
        statements.push(exit(self.fallback));
        Ok(ScalarBody {
            callable_form: Default::default(),
            callable_kind: Default::default(),
            parameters: vec![BodyType::LaunchArgs],
            result: BodyType::Scalar(ScalarType::I32),
            statements,
        })
    }

    pub fn from_body(body: &ScalarBody) -> Result<Self> {
        let invalid_dispatch = || invalid("invalid canonical LaunchArgs dispatch");
        let [_, arms @ .., Statement::Return { value: fallback }] = body.statements.as_slice()
        else {
            return Err(invalid_dispatch());
        };
        let parse_arm = |statement: &Statement| -> Result<Arm> {
            let Statement::If {
                condition,
                then_branch,
                ..
            } = statement
            else {
                return Err(invalid_dispatch());
            };
            let [Statement::Return { value }] = then_branch.as_slice() else {
                return Err(invalid_dispatch());
            };
            let (count, guard) = if let Expression::LogicalAnd { left, right } = condition {
                let Expression::Compare {
                    left: window,
                    right: literal,
                    ..
                } = right.as_ref()
                else {
                    return Err(invalid_dispatch());
                };
                let Expression::RangeSlice { base, .. } = window.as_ref() else {
                    return Err(invalid_dispatch());
                };
                let Expression::Index { index, .. } = base.as_ref() else {
                    return Err(invalid_dispatch());
                };
                let Expression::ByteString { bytes, .. } = literal.as_ref() else {
                    return Err(invalid_dispatch());
                };
                let guard = ArgumentGuard {
                    index: unsigned(index)?,
                    bytes: bytes.clone(),
                };
                (left.as_ref(), Some(guard))
            } else {
                (condition, None)
            };
            let Expression::Compare { right: count, .. } = count else {
                return Err(invalid_dispatch());
            };
            Ok(Arm {
                count: unsigned(count)?,
                guard,
                status: status(value)?,
            })
        };
        let dispatch = Self {
            arms: arms.iter().map(parse_arm).collect::<Result<_>>()?,
            fallback: status(fallback)?,
        };
        // Reconstruct every node. This both checks its type and proves that
        // each read of the immutable owner follows its exact length guard.
        if dispatch.project()? != *body {
            return Err(invalid_dispatch());
        }
        Ok(dispatch)
    }
}

fn unsigned(value: &Expression) -> Result<u64> {
    if let Expression::Integer {
        ty: ScalarType::Usize,
        value,
    } = value
    {
        return value
            .parse()
            .map_err(|_| invalid("invalid startup argument bound"));
    }
    Err(invalid("missing startup argument bound"))
}

fn status(value: &Expression) -> Result<i32> {
    if let Expression::Integer {
        ty: ScalarType::I32,
        value,
    } = value
    {
        return value
            .parse()
            .map_err(|_| invalid("invalid startup exit status"));
    }
    Err(invalid("missing startup exit status"))
}
