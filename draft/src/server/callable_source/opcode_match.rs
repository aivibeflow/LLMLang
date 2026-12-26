//! Adapt callable projection to the shared validator dispatch reader.

use super::{
    adapt_integer_literal, diagnostic, unparenthesized, AuthoredExpression as E,
    AuthoredStatement as S, BodyType, Expr, Lower, Result, ScalarType,
};
use llmlang_spg::canonical_ast::validator_dispatch_source::{self as dispatch, choose};
use std::collections::BTreeMap;
use syn::{spanned::Spanned, Block, ExprMatch, ExprPath, Stmt};

impl dispatch::Context for Lower<'_> {
    type Error = super::super::ServerError;

    fn result_type(&self) -> &BodyType {
        &self.result
    }

    fn binding_name(&self, path: &ExprPath) -> Result<String> {
        self.binding_path(path)
    }

    fn is_immutable_byte(&self, name: &str) -> bool {
        self.slot(name)
            .is_some_and(|slot| !slot.mutable && slot.ty == BodyType::Scalar(ScalarType::U8))
    }

    fn expression(&mut self, value: &Expr) -> Result<(E, BodyType)> {
        self.expr(value)
    }

    fn arm_value(&mut self, value: &Expr, expected: &BodyType) -> Result<(Vec<S>, E)> {
        self.validator_arm_value(value, expected)
    }
}

impl Lower<'_> {
    /// Lower a comparison-only byte dispatch using the existing callable scope.
    pub(super) fn validator_opcode_match(
        &mut self,
        branch: &ExprMatch,
    ) -> Result<Option<(Vec<S>, E, BodyType)>> {
        if !self.bootstrap_comparison {
            return Ok(None);
        }
        dispatch::project(branch, self).map_err(|error| match error {
            dispatch::ProjectionError::Source(span, message) => diagnostic(span, message),
            dispatch::ProjectionError::Context(error) => error,
        })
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
