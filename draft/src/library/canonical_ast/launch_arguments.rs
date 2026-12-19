//! Read-only dispatch over the ADR-032 startup argument owner.
use super::{
    BodyType, Comparison, ConversionMode, DirectCall, Expression, ScalarBody, ScalarCallSignature,
    ScalarType, Statement, TEMPORARY_ID_BASE,
};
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

/// A mode-gated group of exact byte checks. Every read is dominated by
/// the argument-count facts of the arms that select this mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preflight {
    pub mode: u8,
    pub selector: ArgumentGuard,
    pub required: Vec<ArgumentGuard>,
    pub failure: i32,
}

/// Both forms share the count and borrow checks. A mode-producing arm
/// joins a U8 value; its fallback exits before that binding exists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntryDispatch {
    Exit(Dispatch),
    BindMode {
        dispatch: Dispatch,
        frame: Option<DirectCall>,
        preflight: Option<Preflight>,
    },
}

impl EntryDispatch {
    pub fn project(&self) -> Result<ScalarBody> {
        match self {
            Self::Exit(dispatch) => dispatch.project(),
            Self::BindMode {
                dispatch,
                frame,
                preflight,
            } => dispatch.project_mode(frame.as_ref(), preflight.as_ref()),
        }
    }

    pub fn frame(&self) -> Option<&DirectCall> {
        match self {
            Self::BindMode { frame, .. } => frame.as_ref(),
            Self::Exit(_) => None,
        }
    }

    pub fn from_body(body: &ScalarBody) -> Result<Self> {
        if matches!(
            body.statements.last(),
            Some(Statement::Return {
                value: Expression::IntegerConversion { .. }
            })
        ) {
            Dispatch::from_mode_body(body)
        } else {
            Dispatch::from_body(body).map(Self::Exit)
        }
    }
}

fn frame_branch(reference: &DirectCall) -> Result<Statement> {
    reference.validate()?;
    Ok(Statement::If {
        condition: equal(binding(2), integer(ScalarType::U8, 0)),
        then_branch: vec![Statement::Return {
            value: Expression::IntegerConversion {
                source: ScalarType::U8,
                target: ScalarType::I32,
                mode: ConversionMode::Proof,
                operand: Box::new(Expression::DirectCall {
                    reference: reference.clone(),
                    signature: ScalarCallSignature {
                        parameters: Vec::new(),
                        result: ScalarType::U8,
                    }
                    .into(),
                    arguments: Vec::new(),
                }),
            },
        }],
        else_branch: Vec::new(),
    })
}

fn read_frame_branch(statements: &[Statement]) -> (Option<DirectCall>, &[Statement]) {
    if let [Statement::If { then_branch, .. }, rest @ ..] = statements {
        if let [Statement::Return {
            value: Expression::IntegerConversion { operand, .. },
        }] = then_branch.as_slice()
        {
            if let Expression::DirectCall { reference, .. } = operand.as_ref() {
                return (Some(reference.clone()), rest);
            }
        }
    }
    (None, statements)
}

fn invalid_dispatch() -> crate::Error {
    invalid("invalid canonical LaunchArgs dispatch")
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

impl ArgumentGuard {
    fn test(&self, operator: Comparison) -> Expression {
        let window = Expression::RangeSlice {
            base: Box::new(Expression::Index {
                base: Box::new(binding(0)),
                index: Box::new(integer(ScalarType::Usize, self.index)),
            }),
            start: Box::new(integer(ScalarType::Usize, 0)),
            end: None,
        };
        Expression::Compare {
            operator,
            left: Box::new(window),
            right: Box::new(Expression::ByteString {
                length: self.bytes.len() as u64,
                bytes: self.bytes.clone(),
            }),
        }
    }

    fn from_test(test: &Expression) -> Result<Self> {
        let Expression::Compare { left, right, .. } = test else {
            return Err(invalid_dispatch());
        };
        let Expression::RangeSlice { base, .. } = left.as_ref() else {
            return Err(invalid_dispatch());
        };
        let Expression::Index { index, .. } = base.as_ref() else {
            return Err(invalid_dispatch());
        };
        let Expression::ByteString { bytes, .. } = right.as_ref() else {
            return Err(invalid_dispatch());
        };
        Ok(Self {
            index: unsigned(index)?,
            bytes: bytes.clone(),
        })
    }
}

impl Preflight {
    fn statements(&self, dispatch: &Dispatch) -> Result<[Statement; 2]> {
        let minimum = dispatch
            .arms
            .iter()
            .filter(|arm| arm.status == i32::from(self.mode))
            .map(|arm| arm.count)
            .min()
            .ok_or_else(|| invalid("startup preflight requires a reachable mode"))?;
        if std::iter::once(&self.selector)
            .chain(&self.required)
            .any(|test| test.index >= minimum)
        {
            return Err(invalid(
                "startup preflight argument index exceeds a selected mode's count",
            ));
        }
        let mismatch = self
            .required
            .iter()
            .map(|pin| pin.test(Comparison::NotEqual))
            .reduce(|left, right| Expression::LogicalOr {
                left: Box::new(left),
                right: Box::new(right),
            })
            .ok_or_else(invalid_dispatch)?;
        Ok([
            Statement::Let {
                id: 3,
                ty: BodyType::Scalar(ScalarType::Bool),
                initializer: Expression::LogicalAnd {
                    left: Box::new(equal(binding(2), integer(ScalarType::U8, self.mode))),
                    right: Box::new(self.selector.test(Comparison::Equal)),
                },
            },
            Statement::If {
                condition: Expression::LogicalAnd {
                    left: Box::new(binding(3)),
                    right: Box::new(mismatch),
                },
                then_branch: vec![exit(self.failure)],
                else_branch: Vec::new(),
            },
        ])
    }

    fn from_statements(statements: &[Statement]) -> Result<Option<Self>> {
        if statements.is_empty() {
            return Ok(None);
        }
        let [Statement::Let {
            initializer: Expression::LogicalAnd { left, right },
            ..
        }, Statement::If {
            condition: Expression::LogicalAnd {
                right: mismatch, ..
            },
            then_branch,
            ..
        }] = statements
        else {
            return Err(invalid_dispatch());
        };
        let Expression::Compare { right: mode, .. } = left.as_ref() else {
            return Err(invalid_dispatch());
        };
        let [Statement::Return { value: failure }] = then_branch.as_slice() else {
            return Err(invalid_dispatch());
        };
        // The canonical disjunction is left-associated and must be re-created
        // in the original order. Full reconstruction checks every operator.
        let mut required = Vec::new();
        let mut test = mismatch.as_ref();
        while let Expression::LogicalOr { left, right } = test {
            required.push(ArgumentGuard::from_test(right)?);
            test = left;
        }
        required.push(ArgumentGuard::from_test(test)?);
        required.reverse();
        Ok(Some(Self {
            mode: mode_value(mode)?,
            selector: ArgumentGuard::from_test(right)?,
            required,
            failure: status(failure)?,
        }))
    }
}

impl Arm {
    fn condition(&self) -> Result<Expression> {
        let count = equal(binding(1), integer(ScalarType::Usize, self.count));
        Ok(if let Some(guard) = &self.guard {
            if guard.index >= self.count {
                return Err(invalid(
                    "startup argument index must be below the matched count",
                ));
            }
            Expression::LogicalAnd {
                left: Box::new(count),
                right: Box::new(guard.test(Comparison::Equal)),
            }
        } else {
            count
        })
    }
}

fn count_arguments() -> Statement {
    Statement::Let {
        id: 1,
        ty: BodyType::Scalar(ScalarType::Usize),
        initializer: Expression::SliceLen {
            operand: Box::new(binding(0)),
        },
    }
}

fn startup_body(statements: Vec<Statement>) -> ScalarBody {
    ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: vec![BodyType::LaunchArgs],
        result: BodyType::Scalar(ScalarType::I32),
        statements,
    }
}

impl Dispatch {
    pub fn project(&self) -> Result<ScalarBody> {
        let mut statements = vec![count_arguments()];
        for arm in &self.arms {
            let condition = arm.condition()?;
            statements.push(Statement::If {
                condition,
                then_branch: vec![exit(arm.status)],
                else_branch: Vec::new(),
            });
        }
        statements.push(exit(self.fallback));
        Ok(startup_body(statements))
    }

    pub fn from_body(body: &ScalarBody) -> Result<Self> {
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
            let (count, guard) = read_condition(condition)?;
            Ok(Arm {
                count,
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

    fn project_mode(
        &self,
        frame: Option<&DirectCall>,
        preflight: Option<&Preflight>,
    ) -> Result<ScalarBody> {
        if self.arms.is_empty() {
            return Err(invalid("startup mode requires a value-producing arm"));
        }
        let mut tail = vec![exit(self.fallback)];
        for arm in self.arms.iter().rev() {
            let mode =
                u8::try_from(arm.status).map_err(|_| invalid("startup mode arm is outside U8"))?;
            tail = vec![Statement::If {
                condition: arm.condition()?,
                then_branch: vec![Statement::TempLet {
                    id: TEMPORARY_ID_BASE,
                    ty: BodyType::Scalar(ScalarType::U8),
                    initializer: integer(ScalarType::U8, mode),
                }],
                else_branch: tail,
            }];
        }
        // The count has one evaluation. Only successful arms reach the
        // named local, and they all supply the same typed join temporary.
        let mut statements = vec![count_arguments()];
        statements.extend(tail);
        statements.push(Statement::Let {
            id: 2,
            ty: BodyType::Scalar(ScalarType::U8),
            initializer: binding(TEMPORARY_ID_BASE),
        });
        if let Some(frame) = frame {
            statements.push(frame_branch(frame)?);
        }
        if let Some(preflight) = preflight {
            statements.extend(preflight.statements(self)?);
        }
        statements.push(Statement::Return {
            value: Expression::IntegerConversion {
                source: ScalarType::U8,
                target: ScalarType::I32,
                mode: ConversionMode::Proof,
                operand: Box::new(binding(2)),
            },
        });
        Ok(startup_body(statements))
    }

    fn from_mode_body(body: &ScalarBody) -> Result<EntryDispatch> {
        let [_, first, Statement::Let { .. }, preflight @ .., Statement::Return { .. }] =
            body.statements.as_slice()
        else {
            return Err(invalid_dispatch());
        };
        let mut branch = first;
        let mut arms = Vec::new();
        while let Statement::If {
            condition,
            then_branch,
            else_branch,
        } = branch
        {
            let [Statement::TempLet {
                initializer:
                    Expression::Integer {
                        ty: ScalarType::U8,
                        value,
                    },
                ..
            }] = then_branch.as_slice()
            else {
                return Err(invalid_dispatch());
            };
            let [next] = else_branch.as_slice() else {
                return Err(invalid_dispatch());
            };
            let (count, guard) = read_condition(condition)?;
            arms.push(Arm {
                count,
                guard,
                status: i32::from(value.parse::<u8>().map_err(|_| invalid_dispatch())?),
            });
            branch = next;
        }
        let Statement::Return { value } = branch else {
            return Err(invalid_dispatch());
        };
        let dispatch = Self {
            arms,
            fallback: status(value)?,
        };
        let (frame, preflight) = read_frame_branch(preflight);
        let entry = EntryDispatch::BindMode {
            dispatch,
            frame,
            preflight: Preflight::from_statements(preflight)?,
        };
        if entry.project()? != *body {
            return Err(invalid_dispatch());
        }
        Ok(entry)
    }
}

fn read_condition(condition: &Expression) -> Result<(u64, Option<ArgumentGuard>)> {
    let (count, guard) = if let Expression::LogicalAnd { left, right } = condition {
        (left.as_ref(), Some(ArgumentGuard::from_test(right)?))
    } else {
        (condition, None)
    };
    let Expression::Compare { right: count, .. } = count else {
        return Err(invalid_dispatch());
    };
    Ok((unsigned(count)?, guard))
}

fn mode_value(value: &Expression) -> Result<u8> {
    let Expression::Integer {
        ty: ScalarType::U8,
        value,
    } = value
    else {
        return Err(invalid_dispatch());
    };
    value.parse().map_err(|_| invalid_dispatch())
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
