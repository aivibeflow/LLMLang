//! Project the validator's ordered opcode and helper-arity choices.
use super::{
    adapt_integer_literal, diagnostic, unparenthesized, AuthoredExpression as E, AuthoredPlace,
    AuthoredStatement as S, BodyType, Expr, Lower, Result, ScalarType,
};
use llmlang_spg::canonical_ast::Comparison;
use std::collections::BTreeMap;
use syn::{spanned::Spanned, Block, ExprMatch, Lit, Pat, Stmt};

fn literal_pattern(pattern: &Pat) -> Option<u8> {
    let Pat::Lit(syn::ExprLit {
        attrs,
        lit: Lit::Byte(literal),
    }) = pattern
    else {
        return None;
    };
    attrs.is_empty().then(|| literal.value())
}

fn numeric_pattern(pattern: &Pat) -> Option<u8> {
    let Pat::Lit(syn::ExprLit {
        attrs,
        lit: Lit::Int(literal),
    }) = pattern
    else {
        return None;
    };
    if !attrs.is_empty() || !literal.suffix().is_empty() {
        return None;
    }
    literal.base10_parse().ok()
}

fn false_literal(value: &Expr) -> bool {
    matches!(unparenthesized(value), Expr::Lit(syn::ExprLit { attrs, lit: Lit::Bool(value) })
        if attrs.is_empty() && !value.value)
}

fn false_return(value: &Expr) -> bool {
    matches!(unparenthesized(value), Expr::Return(value)
        if value.attrs.is_empty() && value.expr.as_deref().is_some_and(false_literal))
}

fn equals(discriminator: &str, value: u8) -> E {
    E::Compare {
        operator: Comparison::Equal,
        left: Box::new(E::Name(discriminator.into())),
        right: Box::new(E::Integer {
            ty: ScalarType::U8,
            value: value.to_string(),
        }),
    }
}

/// Build a value join without moving either branch's effects ahead of its condition.
fn choose(ty: &BodyType, condition: E, yes: (Vec<S>, E), no: (Vec<S>, E)) -> E {
    let (then_statements, then_value) = yes;
    let (else_statements, else_value) = no;
    E::ValueIf {
        ty: ty.clone(),
        condition: Box::new(condition),
        then_statements,
        then_value: Box::new(then_value),
        else_statements,
        else_value: Box::new(else_value),
    }
}

impl Lower<'_> {
    /// Lower a comparison-only byte dispatch, keeping selected writes and rejects in their original arms.
    pub(super) fn validator_opcode_match(
        &mut self,
        branch: &ExprMatch,
    ) -> Result<Option<(Vec<S>, E, BodyType)>> {
        if !self.bootstrap_comparison || self.result != BodyType::Scalar(ScalarType::Bool) {
            return Ok(None);
        }
        let [cases @ .., fallback] = branch.arms.as_slice() else {
            return Ok(None);
        };
        let opcode = false_return(&fallback.body)
            && cases.first().is_some_and(|arm| {
                literal_pattern(&arm.pat).is_some() || matches!(&arm.pat, Pat::Or(_))
            });
        let arity = false_literal(&fallback.body)
            && cases.len() == 3
            && cases
                .iter()
                .enumerate()
                .all(|(index, arm)| numeric_pattern(&arm.pat) == Some(index as u8));
        if !opcode && !arity {
            return Ok(None);
        }
        let error = || {
            diagnostic(
                branch.span(),
                "expected an ordered validator opcode or arity choice",
            )
        };
        let Expr::Path(discriminator) = unparenthesized(&branch.expr) else {
            return Err(error());
        };
        let discriminator = self.binding_path(discriminator)?;
        if !branch.attrs.is_empty()
            || !self
                .slot(&discriminator)
                .is_some_and(|slot| !slot.mutable && slot.ty == BodyType::Scalar(ScalarType::U8))
            || !fallback.attrs.is_empty()
            || fallback.guard.is_some()
            || !matches!(&fallback.pat, Pat::Wild(wild) if wild.attrs.is_empty())
        {
            return Err(error());
        }
        let result = BodyType::Scalar(if opcode {
            ScalarType::U8
        } else {
            ScalarType::Bool
        });
        let mut ordered = Vec::with_capacity(cases.len());
        for arm in cases {
            if !arm.attrs.is_empty() || arity && arm.guard.is_some() {
                return Err(error());
            }
            let mut condition = if opcode {
                if let Pat::Or(alternatives) = &arm.pat {
                    if !alternatives.attrs.is_empty() {
                        return Err(error());
                    }
                    let mut tags = alternatives.cases.iter().map(literal_pattern);
                    let first = tags.next().flatten().ok_or_else(error)?;
                    tags.try_fold(equals(&discriminator, first), |left, tag| -> Result<E> {
                        Ok(E::LogicalOr {
                            left: Box::new(left),
                            right: Box::new(equals(&discriminator, tag.ok_or_else(error)?)),
                        })
                    })?
                } else {
                    equals(&discriminator, literal_pattern(&arm.pat).ok_or_else(error)?)
                }
            } else {
                equals(&discriminator, numeric_pattern(&arm.pat).ok_or_else(error)?)
            };
            if let Some((_, guard)) = &arm.guard {
                let (guard, ty) = self.expr(guard)?;
                if ty != BodyType::Scalar(ScalarType::Bool) {
                    return Err(diagnostic(
                        arm.span(),
                        "validator opcode guard must be Bool",
                    ));
                }
                condition = E::LogicalAnd {
                    left: Box::new(condition),
                    right: Box::new(guard),
                };
            }
            ordered.push((condition, self.validator_arm_value(&arm.body, &result)?));
        }
        if opcode {
            const SELECTED: &str = "$opcode_selected";
            const VALUE: &str = "$opcode_value";
            let unselected = || E::LogicalNot {
                operand: Box::new(E::Name(SELECTED.into())),
            };
            let assign = |name: &str, value| S::Assign {
                place: AuthoredPlace::Local(name.into()),
                compound: None,
                value,
            };
            let mut dispatch = vec![S::Let {
                name: SELECTED.into(),
                ty: BodyType::Scalar(ScalarType::Bool),
                initializer: E::Bool(false),
            }];
            for (condition, (mut statements, value)) in ordered {
                statements.push(assign(VALUE, value));
                statements.push(assign(SELECTED, E::Bool(true)));
                dispatch.push(S::If {
                    condition: E::LogicalAnd {
                        left: Box::new(unselected()),
                        right: Box::new(condition),
                    },
                    then_branch: statements,
                    else_branch: Vec::new(),
                });
            }
            // The fallback runs before the caller's result binding is read.
            dispatch.push(S::If {
                condition: unselected(),
                then_branch: vec![S::Return(E::Bool(false))],
                else_branch: Vec::new(),
            });
            let prelude = vec![
                S::Let {
                    name: VALUE.into(),
                    ty: result.clone(),
                    initializer: E::Integer {
                        ty: ScalarType::U8,
                        value: "0".into(),
                    },
                },
                S::Block(dispatch),
            ];
            return Ok(Some((prelude, E::Name(VALUE.into()), result)));
        }
        let mut selection = (Vec::new(), E::Bool(false));
        for (condition, selected) in ordered.into_iter().rev() {
            selection = (Vec::new(), choose(&result, condition, selected, selection));
        }
        Ok(Some((Vec::new(), selection.1, result)))
    }

    /// Resolve one scoped arm's prefix before its typed tail.
    fn validator_arm_value(&mut self, value: &Expr, expected: &BodyType) -> Result<(Vec<S>, E)> {
        if let Expr::Block(block) = unparenthesized(value) {
            if block.attrs.is_empty() && block.label.is_none() {
                return self.validator_arm_block(&block.block, expected);
            }
        }
        Ok((Vec::new(), self.validator_value_tail(value, expected)?))
    }

    fn validator_arm_block(&mut self, block: &Block, expected: &BodyType) -> Result<(Vec<S>, E)> {
        let [prefix @ .., Stmt::Expr(value, None)] = block.stmts.as_slice() else {
            return Err(diagnostic(
                block.span(),
                "validator arm requires a typed tail expression",
            ));
        };
        self.slots.push(BTreeMap::new());
        let lowered = (|| {
            let mut returns = Vec::new();
            let prefix = self.statements(prefix, false, &mut returns)?;
            if returns
                .iter()
                .any(|ty| *ty != BodyType::Scalar(ScalarType::Bool))
            {
                return Err(diagnostic(
                    block.span(),
                    "validator arm exits must return Bool",
                ));
            }
            let value = self.validator_value_tail(value, expected)?;
            Ok((prefix, value))
        })();
        self.slots.pop();
        lowered
    }

    fn validator_value_tail(&mut self, value: &Expr, expected: &BodyType) -> Result<E> {
        if let Expr::If(choice) = unparenthesized(value) {
            let Some((_, otherwise)) = &choice.else_branch else {
                return Err(diagnostic(
                    value.span(),
                    "validator value choice requires an else branch",
                ));
            };
            let (condition, ty) = self.expr(&choice.cond)?;
            if !choice.attrs.is_empty() || ty != BodyType::Scalar(ScalarType::Bool) {
                return Err(diagnostic(
                    value.span(),
                    "validator value choice requires a Bool condition",
                ));
            }
            let yes = self.validator_arm_block(&choice.then_branch, expected)?;
            let no = self.validator_arm_value(otherwise, expected)?;
            return Ok(choose(expected, condition, yes, no));
        }
        let (lowered, ty) = self.expr_in(value, Some(expected))?;
        let (lowered, ty) = adapt_integer_literal(lowered, ty, expected);
        if &ty != expected {
            return Err(diagnostic(
                value.span(),
                "validator arm tail has a different type",
            ));
        }
        Ok(lowered)
    }
}
