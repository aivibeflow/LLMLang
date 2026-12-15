//! Resolve exact, portable byte-slice calls for the linked comparison.
//! The immutable caller names the implementation and contract directly.
use super::{
    canonical, diagnostic, shared_byte_string, unparenthesized, validation, ArgumentRole, AuthoredExpression,
    BodyType, DirectCall, Expr, Lower, OwnerBorrow, OwnerKind, Result, ScalarType,
};
use crate::{changes, native};
use canonical::DirectCallSignature;
use syn::{spanned::Spanned, ExprCall};

impl Lower<'_> {
    pub(super) fn borrowed_direct_call(
        &self,
        call: &ExprCall,
        implementation: &str,
        required: &str,
        operands: &[&Expr],
    ) -> Result<Option<(AuthoredExpression, BodyType)>> {
        let row = self.package.tables["functions"]
            .get(implementation)
            .ok_or_else(|| validation("missing direct callee row"))?;
        let declaration = self.package.function_signature(row).map_err(validation)?;
        if self.package.is_unified_profile()
            || declaration.callable_kind() != llmlang_spg::CallableKind::Synchronous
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
            (["ByteSlice", "ByteSlice"], "Bool" | "ByteVec")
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
                return Err(diagnostic(operand.span(), "expected a complete byte view or Usize input"));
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
