//! Resolve exact, portable byte-slice calls for the linked comparison.
//! The immutable caller names the implementation and contract directly.
use super::{
    canonical, diagnostic, shared_byte_string, unparenthesized, validation, ArgumentRole, AuthoredExpression,
    BodyType, DirectCall, Expr, Lower, OwnerBorrow, OwnerKind, Result, ScalarType,
};
use crate::{changes, native};
use canonical::DirectCallSignature;
use syn::{spanned::Spanned, Block, ExprCall, ExprIf, Stmt};

/// Decode the complete shared byte view without admitting partial or mutable views.
fn complete_static_bytes(value: &Expr) -> Option<Vec<u8>> {
    let Expr::Lit(syn::ExprLit { attrs, lit: syn::Lit::ByteStr(bytes) }) =
        super::full_shared_view(unparenthesized(value))?
    else { return None; };
    (attrs.is_empty() && bytes.suffix().is_empty()).then(|| bytes.value())
}

fn complete_static_view(value: &Expr) -> Option<AuthoredExpression> {
    complete_static_bytes(value).map(AuthoredExpression::ByteString)
}

impl canonical::shared_byte_match::Context for Lower<'_> {
    type Error = crate::ServerError;

    fn binding_name(&self, path: &syn::ExprPath) -> Result<String> {
        self.binding_path(path)
    }

    fn is_immutable_byte(&self, name: &str) -> bool {
        self.slot(name)
            .is_some_and(|slot| !slot.mutable && slot.ty == BodyType::Scalar(ScalarType::U8))
    }

    fn expression(&mut self, value: &Expr) -> Result<(AuthoredExpression, BodyType)> {
        self.expr(value)
    }

    fn result_type(&self) -> &BodyType {
        &self.result
    }
}

impl Lower<'_> {
    pub(super) fn shared_byte_match(
        &mut self, branch: &syn::ExprMatch,
    ) -> Result<Option<(AuthoredExpression, BodyType)>> {
        use canonical::shared_byte_match::{project, ProjectionError};
        project(branch, unparenthesized, complete_static_bytes, self)
            .map_err(|error| match error {
                ProjectionError::Shape => diagnostic(
                    branch.span(), "expected an ordered match over a U8 binding with static byte views",
                ),
                ProjectionError::LiteralPattern(span) => diagnostic(
                    span, "expected a byte literal in a static byte view match",
                ),
                ProjectionError::Context(error) => error,
            })
    }

    /// Split the renderer's fixed tuple patterns after capturing both operands in order.

    /// Project a shared view of the selected whole byte literal.
    pub(super) fn borrowed_byte_choice(&mut self, choice: &ExprIf) -> Result<(AuthoredExpression, BodyType)> {
        let unsupported = || diagnostic(choice.span(), "expression outside the callable-source fragment");
        let Some((_, otherwise)) = &choice.else_branch else { return Err(unsupported()) };
        let Expr::Block(otherwise) = unparenthesized(otherwise) else { return Err(unsupported()) };
        if !choice.attrs.is_empty() || !otherwise.attrs.is_empty() || otherwise.label.is_some() {
            return Err(unsupported());
        }
        let literal = |block: &Block| {
            let [Stmt::Expr(value, None)] = block.stmts.as_slice() else { return Err(unsupported()) };
            complete_static_view(value).map(Box::new).ok_or_else(unsupported)
        };
        let then_value = literal(&choice.then_branch)?;
        let else_value = literal(&otherwise.block)?;
        let supported_condition = match unparenthesized(&choice.cond) {
            Expr::Path(path) => path.attrs.is_empty() && path.qself.is_none()
                && path.path.get_ident().is_some(),
            Expr::Binary(test) => test.attrs.is_empty()
                && matches!(unparenthesized(&test.left), Expr::Path(_))
                && matches!(unparenthesized(&test.right), Expr::Lit(syn::ExprLit {
                    attrs, lit
                }) if attrs.is_empty() && (matches!(lit, syn::Lit::Byte(_))
                    || matches!(lit, syn::Lit::Int(number) if matches!(number.suffix(), "" | "usize")))),
            _ => false,
        };
        if !supported_condition {
            return Err(unsupported());
        }
        let (condition, test_type) = self.expr(&choice.cond)?;
        if test_type != BodyType::Scalar(ScalarType::Bool) {
            return Err(diagnostic(choice.cond.span(), "a shared byte literal choice requires a boolean condition"));
        }
        let ty = canonical::parse_body_type_annotation("ByteSlice").map_err(validation)?;
        Ok((AuthoredExpression::ValueIf {
            ty: ty.clone(),
            condition: Box::new(condition),
            then_statements: Vec::new(),
            then_value,
            else_statements: Vec::new(),
            else_value,
        }, ty))
    }

    pub(super) fn borrowed_direct_call(
        &mut self,
        call: &ExprCall,
        implementation: &str,
        required: &str,
        operands: &[&Expr],
    ) -> Result<Option<(AuthoredExpression, BodyType)>> {
        let row = self.package.tables["functions"]
            .get(implementation)
            .ok_or_else(|| validation("missing direct callee row"))?;
        let declaration = self.package.function_signature(row).map_err(validation)?;
        if self.package.is_unified_profile() {
            return Ok(None);
        }
        if declaration.callable_kind() != llmlang_spg::CallableKind::Synchronous
            || declaration.typed.get("safety").is_some()
            || declaration.typed.get("type_parameters").is_some()
            || row["impl_hash"] != implementation
            || row["provided_contract_hash"] != required
            || changes::function_identity(&declaration.typed, &row["canonical_body"], required, ("", ""))?
                != implementation
        {
            return Err(validation("inconsistent direct byte callee or contract"));
        }
        native::check_direct_target(row)?;
        changes::check_exact_function_contract(self.package, required)?;
        let inputs =
            declaration.typed["parameters"].as_array().ok_or_else(|| validation("missing callee parameters"))?;
        let kinds: Vec<_> = inputs.iter().map(|p| p["type"].as_str().unwrap_or_default()).collect();
        let result = declaration.typed["result"].as_str().unwrap_or_default();
        if !matches!(
            (kinds.as_slice(), result),
            (["ByteSlice"], "ByteVec")
                | (["ByteSlice", "ByteSlice"], "Bool" | "ByteVec")
                | (["ByteSlice", "Usize", "ByteSlice"], "Usize")
                | (["ByteSlice", "Usize"], "U8")
        ) {
            return Ok(None);
        }
        let parameters = kinds
            .into_iter()
            .map(canonical::parse_body_type_annotation)
            .collect::<llmlang_spg::Result<Vec<_>>>()
            .map_err(validation)?;
        let result = canonical::parse_body_type_annotation(result).map_err(validation)?;
        let signature = DirectCallSignature::borrowed(parameters, result.clone()).map_err(validation)?;
        let DirectCallSignature::Borrowed { parameters, argument_roles, .. } = &signature else {
            return Err(validation("missing borrowed signature"));
        };
        if operands.len() != parameters.len() {
            return Err(diagnostic(call.span(), "direct call argument count mismatch"));
        }
        let mut arguments = Vec::new();
        for ((operand, expected), role) in operands.iter().zip(parameters).zip(argument_roles) {
            let operand = unparenthesized(operand);
            if *role == ArgumentRole::Shared {
                if let Some(bytes) = shared_byte_string(operand) {
                    arguments.push(AuthoredExpression::ByteString(bytes));
                    continue;
                }
            }
            let (input, full_view) = match super::full_shared_view(operand) {
                Some(base) if *role == ArgumentRole::Shared => (base, true),
                _ => (operand, false),
            };
            if let Expr::Lit(syn::ExprLit { attrs, lit: syn::Lit::Int(n) }) = input {
                if *role == ArgumentRole::Value && attrs.is_empty() && matches!(n.suffix(), "" | "usize") {
                    arguments.push(AuthoredExpression::Integer {
                        ty: ScalarType::Usize,
                        value: n.base10_digits().into(),
                    });
                    continue;
                }
            }
            if let Expr::Array(array) = input {
                if full_view && array.attrs.is_empty() && array.elems.len() == 1 {
                    if let Expr::Path(path) = unparenthesized(&array.elems[0]) {
                        let name = self.binding_path(path)?;
                        if self.slot(&name).is_some_and(|slot| slot.ty == BodyType::Scalar(ScalarType::U8)) {
                            arguments.push(AuthoredExpression::ArrayLiteral {
                                elements: vec![AuthoredExpression::Name(name)],
                            });
                            continue;
                        }
                    }
                }
            }
            let Expr::Path(path) = input else {
                return Err(diagnostic(operand.span(), "expected a complete byte view or USize input"));
            };
            let name = self.binding_path(path)?;
            let slot = self.slot(&name).ok_or_else(|| diagnostic(path.span(), "unbound direct input"))?;
            // Rust does not implicitly turn a vector value into a slice.
            // The canonical checker also checks the original owner binding.
            let compatible = if full_view {
                matches!(&slot.ty, BodyType::Owner {
                    kind: OwnerKind::Vector, borrow: OwnerBorrow::Owned, element
                } if **element == BodyType::Scalar(ScalarType::U8))
                    || &slot.ty == expected
            } else {
                &slot.ty == expected
            };
            if !compatible {
                return Err(diagnostic(operand.span(), "invalid direct byte input or borrow"));
            }
            arguments.push(AuthoredExpression::Name(name));
        }
        let reference = DirectCall { impl_hash: implementation.into(), required_contract_hash: required.into() };
        Ok(Some((AuthoredExpression::DirectCall { reference, signature, arguments }, result)))
    }

}
