//! Read the validator's fixed cell arrays and guarded prior-record choice.

use super::{
    byte_expression_source as bx, AuthoredExpression as E, AuthoredPlace, BodyType, ScalarType,
};
use syn::{BinOp, Expr, ExprIf, ExprLit, ExprPath, ExprRepeat, Lit, Stmt};

/// Read a literal repeat of the enclosing fragment's exact fixed length.
/// An effectful operand cannot be expanded into repeated evaluations.
pub fn repeat(repeated: &ExprRepeat, length: usize) -> crate::Result<Option<bx::Typed>> {
    let (Expr::Lit(value), Expr::Lit(count)) = (
        bx::unparenthesized(&repeated.expr),
        bx::unparenthesized(&repeated.len),
    ) else {
        return Ok(None);
    };
    let Lit::Int(count_value) = &count.lit else {
        return Ok(None);
    };
    if length == 0
        || !repeated.attrs.is_empty()
        || !value.attrs.is_empty()
        || !count.attrs.is_empty()
        || !count_value.suffix().is_empty()
        || count_value.base10_parse::<usize>().ok() != Some(length)
    {
        return Ok(None);
    }
    let supported = matches!(value.lit, Lit::Bool(_) | Lit::Byte(_))
        || matches!(&value.lit, Lit::Int(value) if value.suffix() == "u8");
    if !supported {
        return Ok(None);
    }
    let Some((value, element)) = bx::literal(value)? else {
        return Ok(None);
    };
    Ok(Some((
        E::ArrayLiteral {
            elements: vec![value; length],
        },
        BodyType::Array {
            element: Box::new(element),
            length: length as u64,
        },
    )))
}

/// Resolve the element type of a caller-owned fixed array.
pub fn array_write_type(array: &BodyType, mutable: bool) -> crate::Result<Option<&BodyType>> {
    match array {
        BodyType::Array { element, .. } if mutable => Ok(Some(element)),
        BodyType::Array { .. } => Err(crate::invalid(
            "writing an own array requires a mutable binding",
        )),
        _ => Ok(None),
    }
}

/// Form a binding-based element place from a type-checked index. The caller
/// resolves the binding and checks the write role before forming the place.
pub fn indexed_place(name: String, (index, ty): bx::Typed) -> crate::Result<AuthoredPlace> {
    if ty != BodyType::Scalar(ScalarType::Usize) {
        return Err(crate::invalid(
            "an indexed assignment requires a Usize index",
        ));
    }
    Ok(AuthoredPlace::Element {
        base: Box::new(E::Name(name)),
        index: Box::new(index),
    })
}

pub trait Context {
    type Error;

    fn binding(&self, path: &ExprPath) -> Result<(String, Option<BodyType>), Self::Error>;
    fn expression(&mut self, expression: &Expr) -> Result<bx::Typed, Self::Error>;
}

/// Read a previous kind on the branch whose test bounds its index. A
/// different binding in the subscript or fallback requires another rule.
pub fn prior_kind<C: Context>(
    choice: &ExprIf,
    length: u64,
    context: &mut C,
) -> Result<Option<bx::Typed>, C::Error> {
    use ScalarType::{Bool, Usize, U8};
    let Some((_, otherwise)) = &choice.else_branch else {
        return Ok(None);
    };
    let (Expr::Block(otherwise), Expr::Binary(test)) = (
        bx::unparenthesized(otherwise),
        bx::unparenthesized(&choice.cond),
    ) else {
        return Ok(None);
    };
    let ([Stmt::Expr(then_value, None)], [Stmt::Expr(else_value, None)]) = (
        choice.then_branch.stmts.as_slice(),
        otherwise.block.stmts.as_slice(),
    ) else {
        return Ok(None);
    };
    let (
        Expr::Index(read),
        Expr::Path(limited),
        Expr::Path(bound),
        Expr::Lit(ExprLit {
            attrs,
            lit: Lit::Int(zero),
        }),
    ) = (
        bx::unparenthesized(then_value),
        bx::unparenthesized(&test.left),
        bx::unparenthesized(&test.right),
        bx::unparenthesized(else_value),
    )
    else {
        return Ok(None);
    };
    let (Expr::Path(base), Expr::Path(index)) = (
        bx::unparenthesized(&read.expr),
        bx::unparenthesized(&read.index),
    ) else {
        return Ok(None);
    };
    if !choice.attrs.is_empty()
        || !otherwise.attrs.is_empty()
        || otherwise.label.is_some()
        || !test.attrs.is_empty()
        || !matches!(test.op, BinOp::Lt(_))
        || !attrs.is_empty()
        || !matches!(zero.suffix(), "" | "u8")
        || zero.base10_digits() != "0"
    {
        return Ok(None);
    }
    let (index, index_type) = context.binding(index)?;
    let (_, base_type) = context.binding(base)?;
    let (_, bound_type) = context.binding(bound)?;
    let (limited, _) = context.binding(limited)?;
    if index != limited
        || index_type != Some(BodyType::Scalar(Usize))
        || bound_type != Some(BodyType::Scalar(Usize))
        || !matches!(base_type, Some(BodyType::Array { element, length: actual })
            if *element == BodyType::Scalar(U8) && actual == length)
    {
        return Ok(None);
    }
    let (condition, condition_type) = context.expression(&choice.cond)?;
    let (value, ty) = context.expression(then_value)?;
    if condition_type != BodyType::Scalar(Bool) || ty != BodyType::Scalar(U8) {
        return Ok(None);
    }
    Ok(Some((
        E::ValueIf {
            ty: ty.clone(),
            condition: Box::new(condition),
            then_statements: Vec::new(),
            then_value: Box::new(value),
            else_statements: Vec::new(),
            else_value: Box::new(E::Integer {
                ty: U8,
                value: "0".into(),
            }),
        },
        ty,
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Bindings;

    impl Context for Bindings {
        type Error = crate::Error;

        fn binding(&self, path: &ExprPath) -> crate::Result<(String, Option<BodyType>)> {
            let name = path
                .path
                .get_ident()
                .ok_or_else(|| crate::invalid("expected a local name"))?
                .to_string();
            let ty = match name.as_str() {
                "kinds" => Some(array(ScalarType::U8)),
                "locals" => Some(array(ScalarType::Bool)),
                "input" => Some(super::super::parse_body_type_annotation("ByteSlice")?),
                "operand" | "other" | "current" => Some(BodyType::Scalar(ScalarType::Usize)),
                _ => None,
            };
            Ok((name, ty))
        }

        fn expression(&mut self, expr: &Expr) -> crate::Result<bx::Typed> {
            if let Expr::Path(path) = expr {
                let (name, ty) = self.binding(path)?;
                let ty = ty.ok_or_else(|| crate::invalid("missing binding type"))?;
                return Ok((E::Name(name), ty));
            }
            bx::project(expr, "USize", |operand| self.expression(operand))
                .map_err(|error| match error {
                    bx::ProjectionError::Source { error, .. }
                    | bx::ProjectionError::Operand(error) => error,
                })?
                .ok_or_else(|| crate::invalid("unexpected cell expression"))
        }
    }

    fn array(element: ScalarType) -> BodyType {
        BodyType::Array {
            element: Box::new(BodyType::Scalar(element)),
            length: 256,
        }
    }

    #[test]
    fn replay_preserves_repeat_order_and_write_surface() {
        for (source, element, predicate) in [
            (
                "[0_u8; 256]",
                ScalarType::U8,
                (|value| matches!(value, E::Integer { ty: ScalarType::U8, value } if value == "0"))
                    as fn(&E) -> bool,
            ),
            ("[false; 256]", ScalarType::Bool, |value| {
                matches!(value, E::Bool(false))
            }),
        ] {
            let syntax = syn::parse_str(source).unwrap();
            let (initializer, ty) = repeat(&syntax, 256).unwrap().unwrap();
            assert_eq!(ty, array(element));
            assert!(matches!(initializer, E::ArrayLiteral { elements }
                if elements.len() == 256 && elements.iter().all(predicate)));
            assert_eq!(
                array_write_type(&ty, true).unwrap(),
                Some(&BodyType::Scalar(element))
            );
            assert!(array_write_type(&ty, false).is_err());
        }
        for source in ["[f(); 256]", "[false; 255]", "[0_i32; 256]"] {
            assert!(repeat(&syn::parse_str(source).unwrap(), 256)
                .unwrap()
                .is_none());
        }
        let shared = super::super::parse_body_type_annotation("ByteSlice").unwrap();
        assert_eq!(array_write_type(&shared, true).unwrap(), None);
        let place = indexed_place(
            "locals".into(),
            (
                E::Name("operand".into()),
                BodyType::Scalar(ScalarType::Usize),
            ),
        )
        .unwrap();
        assert!(matches!(place, AuthoredPlace::Element { base, index }
            if matches!(base.as_ref(), E::Name(name) if name == "locals")
            && matches!(index.as_ref(), E::Name(name) if name == "operand")));
        assert!(indexed_place(
            "locals".into(),
            (E::I64(0), BodyType::Scalar(ScalarType::I64))
        )
        .is_err());
    }

    #[test]
    fn replay_keeps_prior_kind_read_inside_exact_guard() {
        let source = "if operand < current { kinds[operand] } else { 0 }";
        let mut slots = Bindings;
        let (lowered, ty) = prior_kind(&syn::parse_str(source).unwrap(), 256, &mut slots)
            .unwrap()
            .unwrap();
        assert_eq!(ty, BodyType::Scalar(ScalarType::U8));
        let E::ValueIf {
            condition,
            then_statements,
            then_value,
            else_statements,
            else_value,
            ..
        } = lowered
        else {
            panic!("expected a conditional value");
        };
        assert!(then_statements.is_empty() && else_statements.is_empty());
        assert!(
            matches!(condition.as_ref(), E::Compare { operator: super::super::Comparison::Less, left, right }
            if matches!(left.as_ref(), E::Name(name) if name == "operand")
            && matches!(right.as_ref(), E::Name(name) if name == "current"))
        );
        assert!(matches!(then_value.as_ref(), E::Index { base, index }
            if matches!(base.as_ref(), E::Name(name) if name == "kinds")
            && matches!(index.as_ref(), E::Name(name) if name == "operand")));
        assert!(
            matches!(else_value.as_ref(), E::Integer { ty: ScalarType::U8, value } if value == "0")
        );
        for mutation in [
            "if operand < current { kinds[other] } else { 0 }",
            "if operand <= current { kinds[operand] } else { 0 }",
            "if operand < current { kinds[operand] } else { 1 }",
            "if operand < current { locals[operand] } else { 0 }",
            "if operand < current { input[operand] } else { 0 }",
        ] {
            assert!(
                prior_kind(&syn::parse_str(mutation).unwrap(), 256, &mut slots)
                    .unwrap()
                    .is_none(),
                "{mutation}"
            );
        }
        assert!(
            prior_kind(&syn::parse_str(source).unwrap(), 255, &mut slots)
                .unwrap()
                .is_none()
        );
    }
}
