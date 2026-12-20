//! Comparison-only projection of an exclusive whole-array ABI address.
//!
//! This proves operand identity and target geometry for an initialized array.
//! The caller supplies the resolved binding and allocation event. Complete
//! live-loan facts and a returning, non-retaining provider remain separate.

use super::{AllocationOrigin, FixedOperand, LocalAllocation};
use crate::canonical_ast::{ArgumentRole, BodyType, Expression, ScalarType, Statement};
use crate::{invalid, Result};
use syn::{parse_quote, Expr, Ident, LitInt, Type};

/// Minimum byte extent and alignment from the selected ABI operand contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Geometry {
    pub bytes: u64,
    pub alignment: u64,
}

#[derive(Debug)]
pub(super) struct ArrayAddress {
    local: Ident,
    binding: Expression,
    origin: AllocationOrigin,
    element: ScalarType,
    length: u64,
    pub geometry: Geometry,
}

fn word(ty: ScalarType) -> Result<(u64, &'static str)> {
    match ty {
        ScalarType::U8 => Ok((1, "u8")),
        ScalarType::U16 => Ok((2, "u16")),
        ScalarType::U32 => Ok((4, "u32")),
        ScalarType::U64 => Ok((8, "u64")),
        _ => Err(invalid("fixed ABI address requires an unsigned word array")),
    }
}

fn unparenthesized(mut value: &Expr) -> &Expr {
    while let Expr::Paren(paren) = value {
        if !paren.attrs.is_empty() {
            break;
        }
        value = &paren.expr;
    }
    value
}

fn exclusive_local(value: &Expr) -> Option<&Ident> {
    let Expr::Reference(loan) = unparenthesized(value) else {
        return None;
    };
    let Expr::Path(place) = unparenthesized(&loan.expr) else {
        return None;
    };
    if loan.mutability.is_none()
        || !loan.attrs.is_empty()
        || !place.attrs.is_empty()
        || place.qself.is_some()
    {
        return None;
    }
    place.path.get_ident()
}

impl ArrayAddress {
    /// Require a whole borrow of the current mutable binding at byte zero.
    pub(super) fn project(
        target: (&str, &str),
        minimum: Geometry,
        allocation: LocalAllocation<'_>,
        argument: &Expr,
        resolve: impl FnOnce(&Ident) -> Option<u32>,
    ) -> Result<Self> {
        if target != ("x86_64", "linux") {
            return Err(invalid("fixed ABI address requires Linux x86-64 LP64"));
        }
        if minimum.bytes == 0 || !minimum.alignment.is_power_of_two() {
            return Err(invalid("invalid fixed ABI output geometry"));
        }
        let Statement::Let {
            id,
            ty: BodyType::Array { element, length },
            initializer:
                Expression::ArrayLiteral {
                    length: initialized,
                    elements,
                },
        } = allocation.declaration
        else {
            return Err(invalid(
                "fixed ABI output requires a directly initialized array binding",
            ));
        };
        let bad_loan = || {
            invalid("fixed ABI output requires a whole exclusive borrow of its own mutable binding")
        };
        let local = exclusive_local(argument).ok_or_else(bad_loan)?;
        if !allocation.mutable || resolve(local) != Some(*id) {
            return Err(bad_loan());
        }
        let BodyType::Scalar(element) = **element else {
            return Err(invalid("fixed ABI address requires a scalar element"));
        };
        let (stride, _) = word(element)?;
        let bytes = length
            .checked_mul(stride)
            .filter(|bytes| (minimum.bytes..=i64::MAX as u64).contains(bytes))
            .ok_or_else(|| {
                invalid("fixed ABI output has insufficient or unrepresentable capacity")
            })?;
        if stride % minimum.alignment != 0 {
            return Err(invalid(
                "fixed ABI output has insufficient natural alignment",
            ));
        }
        if initialized != length || u64::try_from(elements.len()).ok() != Some(*length) {
            return Err(invalid(
                "fixed ABI output requires every array element to be initialized",
            ));
        }
        for initializer in elements {
            let Expression::Integer { ty, value } = initializer else {
                return Err(invalid(
                    "fixed ABI output requires typed integer initializers",
                ));
            };
            if *ty != element {
                return Err(invalid("fixed ABI initializer changes the array word type"));
            }
            element.validate_integer(value)?;
        }
        Ok(Self {
            local: local.clone(),
            binding: Expression::Binding { id: *id },
            origin: allocation.origin,
            element,
            length: *length,
            geometry: Geometry {
                bytes,
                alignment: stride,
            },
        })
    }

    /// Share the checked operand with the metadata geometry/ambient-loan model.
    pub(super) fn operand(&self) -> FixedOperand<'_> {
        FixedOperand {
            expression: &self.binding,
            role: ArgumentRole::Exclusive,
            origin: self.origin,
            offset_bytes: 0,
        }
    }

    /// Lower only the checked base address, preserving the full native array type.
    pub(super) fn lower(&self) -> Result<Expr> {
        let local = &self.local;
        let (_, rust_word) = word(self.element)?;
        let rust_word = Ident::new(rust_word, local.span());
        let length = LitInt::new(&self.length.to_string(), local.span());
        Ok(parse_quote!(((&mut #local) as *mut [#rust_word; #length]) as *mut u8 as usize))
    }

    /// Independently check emitted casts, element type, length and exact base place.
    pub(super) fn check_lowered(&self, expression: &Expr) -> Result<()> {
        fn cast(expr: &Expr) -> Option<(&Type, &Expr)> {
            let Expr::Cast(cast) = unparenthesized(expr) else {
                return None;
            };
            cast.attrs
                .is_empty()
                .then_some((cast.ty.as_ref(), cast.expr.as_ref()))
        }
        fn pointer(ty: &Type) -> Option<&Type> {
            let Type::Ptr(pointer) = ty else { return None };
            pointer
                .mutability
                .is_some()
                .then_some(pointer.elem.as_ref())
        }
        fn named(ty: &Type, name: &str) -> bool {
            matches!(ty, Type::Path(path) if path.qself.is_none() && path.path.is_ident(name))
        }
        let error = || invalid("lowered fixed ABI address changes the whole-array base");
        let (address, bytes) = cast(expression).ok_or_else(error)?;
        let (bytes, array) = cast(bytes).ok_or_else(error)?;
        let (array, loan) = cast(array).ok_or_else(error)?;
        let Some(Type::Array(array)) = pointer(array) else {
            return Err(error());
        };
        let Expr::Lit(length) = &array.len else {
            return Err(error());
        };
        let (_, rust_word) = word(self.element)?;
        if !named(address, "usize")
            || !pointer(bytes).is_some_and(|ty| named(ty, "u8"))
            || !named(&array.elem, rust_word)
            || !length.attrs.is_empty()
            || !matches!(&length.lit, syn::Lit::Int(value) if value.suffix().is_empty() && value.base10_parse::<u64>().ok() == Some(self.length))
            || exclusive_local(loan) != Some(&self.local)
        {
            return Err(error());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn allocation(element: ScalarType, length: u64) -> Statement {
        Statement::Let {
            id: 7,
            ty: BodyType::Array {
                element: Box::new(BodyType::Scalar(element)),
                length,
            },
            initializer: Expression::ArrayLiteral {
                length,
                elements: vec![
                    Expression::Integer {
                        ty: element,
                        value: "0".into()
                    };
                    length as usize
                ],
            },
        }
    }

    fn project(
        target: (&str, &str),
        minimum: Geometry,
        declaration: &Statement,
        mutable: bool,
        operand: Expr,
    ) -> Result<ArrayAddress> {
        ArrayAddress::project(
            target,
            minimum,
            LocalAllocation {
                declaration,
                mutable,
                origin: AllocationOrigin(12),
            },
            &operand,
            |name| (name == "output").then_some(7),
        )
    }

    const LINUX: (&str, &str) = ("x86_64", "linux");

    #[test]
    fn fixed_abi_addresses_preserve_each_unsigned_word_geometry() -> Result<()> {
        for (ty, count, alignment, rust_type) in [
            (ScalarType::U8, 144, 1, "u8"),
            (ScalarType::U16, 72, 2, "u16"),
            (ScalarType::U32, 36, 4, "u32"),
            (ScalarType::U64, 18, 8, "u64"),
        ] {
            let declaration = allocation(ty, count);
            let minimum = Geometry {
                bytes: 144,
                alignment,
            };
            let address = project(
                LINUX,
                minimum,
                &declaration,
                true,
                parse_quote!((&mut (output))),
            )?;
            assert_eq!(address.geometry, minimum);
            let operand = address.operand();
            assert_eq!(*operand.expression, Expression::Binding { id: 7 });
            assert_eq!(operand.role, ArgumentRole::Exclusive);
            assert_eq!(operand.origin, AllocationOrigin(12));
            assert_eq!(operand.offset_bytes, 0);
            let expected: Expr = syn::parse_str(&format!(
                "((&mut output) as *mut [{rust_type}; {count}]) as *mut u8 as usize"
            ))
            .unwrap();
            let lowered = address.lower()?;
            assert_eq!(
                quote::ToTokens::to_token_stream(&expected).to_string(),
                quote::ToTokens::to_token_stream(&lowered).to_string()
            );
            address.check_lowered(&lowered)?;
        }
        Ok(())
    }

    #[test]
    fn fixed_abi_addresses_refuse_geometry_alias_and_address_changes() -> Result<()> {
        let minimum = Geometry {
            bytes: 144,
            alignment: 8,
        };
        let valid = allocation(ScalarType::U64, 18);
        assert!(project(
            ("aarch64", "linux"),
            minimum,
            &valid,
            true,
            parse_quote!(&mut output)
        )
        .is_err());
        assert!(project(
            LINUX,
            Geometry {
                bytes: 144,
                alignment: 3
            },
            &valid,
            true,
            parse_quote!(&mut output)
        )
        .is_err());
        assert!(project(
            LINUX,
            minimum,
            &allocation(ScalarType::U64, 17),
            true,
            parse_quote!(&mut output)
        )
        .is_err());
        assert!(project(
            LINUX,
            minimum,
            &allocation(ScalarType::U32, 36),
            true,
            parse_quote!(&mut output)
        )
        .is_err());
        assert!(project(
            LINUX,
            minimum,
            &allocation(ScalarType::I64, 18),
            true,
            parse_quote!(&mut output)
        )
        .is_err());
        assert!(project(LINUX, minimum, &valid, false, parse_quote!(&mut output)).is_err());
        let mut incomplete = valid.clone();
        let Statement::Let {
            initializer: Expression::ArrayLiteral { elements, .. },
            ..
        } = &mut incomplete
        else {
            unreachable!()
        };
        elements.pop();
        assert!(project(LINUX, minimum, &incomplete, true, parse_quote!(&mut output)).is_err());
        let Statement::Let {
            ty: BodyType::Array { length, .. },
            ..
        } = &mut incomplete
        else {
            unreachable!()
        };
        *length = u64::MAX;
        assert!(project(LINUX, minimum, &incomplete, true, parse_quote!(&mut output)).is_err());
        for expression in [
            parse_quote!(&output),
            parse_quote!(&mut other),
            parse_quote!(&mut output[1..]),
            parse_quote!(output),
        ] {
            assert!(project(LINUX, minimum, &valid, true, expression).is_err());
        }
        let checked = project(LINUX, minimum, &valid, true, parse_quote!(&mut output))?;
        for lowered in [
            parse_quote!(((&mut output) as *mut [u64; 18] as *mut u8).wrapping_add(8) as usize),
            parse_quote!(((&mut other) as *mut [u64; 18]) as *mut u8 as usize),
            parse_quote!(((&mut output) as *mut [u32; 36]) as *mut u8 as usize),
            parse_quote!(((&output) as *const [u64; 18]) as *const u8 as usize),
        ] {
            assert!(checked.check_lowered(&lowered).is_err());
        }
        Ok(())
    }
}
