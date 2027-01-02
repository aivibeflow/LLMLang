//! Lower validated value-if joins in a transient proof/native copy only.
//! Branch-final TempLets bind one fresh id, invisible in either initializer.
//! Thus the inert storage seed is unobservable, and only the selected arm
//! evaluates operands. No source-level array alias is introduced.
use super::{unsupported, BodyType, Expression, Result, ScalarType, Statement};
use llmlang_spg::canonical_ast::Place;
use std::collections::BTreeSet;

fn zero(kind: ScalarType) -> Expression {
    match kind {
        ScalarType::Bool => Expression::Bool { value: false },
        ScalarType::I64 => Expression::I64 { value: 0 },
        ty => Expression::Integer {
            ty,
            value: "0".into(),
        },
    }
}

fn index(n: usize) -> Box<Expression> {
    Box::new(Expression::Integer {
        ty: ScalarType::Usize,
        value: n.to_string(),
    })
}

fn storage(ty: &BodyType) -> Result<Expression> {
    match ty {
        BodyType::Scalar(kind) => Ok(zero(*kind)),
        BodyType::Array { element, length } if (1..=256).contains(length) => {
            if let BodyType::Scalar(kind) = element.as_ref() {
                return Ok(Expression::ArrayLiteral {
                    length: *length,
                    elements: vec![zero(*kind); *length as usize],
                });
            }
            Err(unsupported("non-scalar array choice"))
        }
        _ => Err(unsupported("non-scalar choice")),
    }
}

pub(crate) fn contains(items: &[Statement]) -> bool {
    items.iter().any(|item| match item {
        Statement::TempLet { .. } => true,
        Statement::If {
            then_branch,
            else_branch,
            ..
        } => contains(then_branch) || contains(else_branch),
        Statement::While { body, .. }
        | Statement::For { body, .. }
        | Statement::Block { statements: body } => contains(body),
        _ => false,
    })
}

pub(crate) fn lower(items: &mut Vec<Statement>) -> Result<()> {
    if !contains(items) {
        return Ok(());
    }
    // Canonical ids are globally unique and lexical scope is already checked.
    fn block(items: &mut Vec<Statement>, arrays: &mut BTreeSet<u32>) -> Result<()> {
        for mut item in std::mem::take(items) {
            match &mut item {
                Statement::If {
                    then_branch,
                    else_branch,
                    ..
                } => {
                    if let (
                        Some(Statement::TempLet { id, ty, .. }),
                        Some(Statement::TempLet {
                            id: other,
                            ty: kind,
                            ..
                        }),
                    ) = (then_branch.last(), else_branch.last())
                    {
                        if id != other || ty != kind {
                            return Err(unsupported("inconsistent scalar join"));
                        }
                        let initializer = storage(ty)?;
                        if matches!(ty, BodyType::Array { .. }) {
                            arrays.insert(*id);
                        }
                        items.push(Statement::Let {
                            id: *id,
                            ty: ty.clone(),
                            initializer,
                        });
                    }
                    block(then_branch, arrays)?;
                    block(else_branch, arrays)?;
                }
                Statement::While { body, .. }
                | Statement::For { body, .. }
                | Statement::Block { statements: body } => block(body, arrays)?,
                Statement::Let {
                    ty, initializer, ..
                }
                | Statement::TempLet {
                    ty, initializer, ..
                } => {
                    if let (BodyType::Array { length, .. }, Expression::Binding { id }) =
                        (ty, &*initializer)
                    {
                        if arrays.contains(id) {
                            let elements = (0..*length as usize)
                                .map(|n| Expression::Index {
                                    base: Box::new(Expression::Binding { id: *id }),
                                    index: index(n),
                                })
                                .collect();
                            *initializer = Expression::ArrayLiteral {
                                length: *length,
                                elements,
                            };
                        }
                    }
                }
                _ => {}
            }
            match item {
                Statement::TempLet {
                    id,
                    initializer: Expression::ArrayLiteral { elements, .. },
                    ..
                } => {
                    for (n, value) in elements.into_iter().enumerate() {
                        items.push(Statement::Assign {
                            place: Place::Element {
                                base: Box::new(Expression::Binding { id }),
                                index: index(n),
                            },
                            value,
                        });
                    }
                }
                Statement::TempLet {
                    id,
                    ty: BodyType::Scalar(_),
                    initializer,
                    ..
                } => items.push(Statement::Assign {
                    place: Place::Local { id },
                    value: initializer,
                }),
                other => items.push(other),
            }
        }
        Ok(())
    }
    block(items, &mut BTreeSet::new())
}
