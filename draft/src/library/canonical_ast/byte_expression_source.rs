//! Typed source operations shared by ordinary byte-oriented bodies.
//!
//! The caller supplies typed operands in source order. Range bounds and
//! checked arithmetic conditions remain verification obligations.

use super::{
    AuthoredExpression, BodyType, BorrowRole, CheckedArithmetic, Comparison, ConversionMode,
    ScalarType,
};
use proc_macro2::Span;
use syn::{spanned::Spanned, BinOp, Expr, ExprArray, ExprCall, ExprLit, Lit, RangeLimits, Type};

pub type Typed = (AuthoredExpression, BodyType);

#[derive(Debug)]
pub enum ProjectionError<E> {
    Source { span: Span, error: crate::Error },
    Operand(E),
}

fn source<E>(node: &impl Spanned, error: crate::Error) -> ProjectionError<E> {
    ProjectionError::Source {
        span: node.span(),
        error,
    }
}

fn source_message<E>(node: &impl Spanned, text: &str) -> ProjectionError<E> {
    source(node, crate::invalid(text))
}

/// Strip only wrappers that do not carry attributes.
pub fn unparenthesized(expression: &Expr) -> &Expr {
    match expression {
        Expr::Paren(wrapped) if wrapped.attrs.is_empty() => unparenthesized(&wrapped.expr),
        Expr::Group(wrapped) if wrapped.attrs.is_empty() => unparenthesized(&wrapped.expr),
        expression => expression,
    }
}

/// Require the complete immutable view, so a changed start or end is never
/// treated as a literal containing the whole byte string.
pub fn complete_static_bytes(expression: &Expr) -> Option<Vec<u8>> {
    let Expr::Reference(reference) = unparenthesized(expression) else {
        return None;
    };
    let Expr::Index(index) = unparenthesized(&reference.expr) else {
        return None;
    };
    let Expr::Range(range) = unparenthesized(&index.index) else {
        return None;
    };
    if !reference.attrs.is_empty()
        || reference.mutability.is_some()
        || !index.attrs.is_empty()
        || !range.attrs.is_empty()
        || range.start.is_some()
        || range.end.is_some()
        || !matches!(range.limits, RangeLimits::HalfOpen(_))
    {
        return None;
    }
    byte_string(unparenthesized(&index.expr))
}

fn byte_string(expression: &Expr) -> Option<Vec<u8>> {
    match expression {
        Expr::Lit(ExprLit {
            attrs,
            lit: Lit::ByteStr(bytes),
        }) if attrs.is_empty() && bytes.suffix().is_empty() => Some(bytes.value()),
        _ => None,
    }
}

/// A vector provider may take either a bare byte literal or a complete
/// shared literal view. Both preserve its exact input bytes.
pub fn shared_byte_string(expression: &Expr) -> Option<Vec<u8>> {
    let expression = unparenthesized(expression);
    byte_string(expression).or_else(|| complete_static_bytes(expression))
}

pub fn literal(literal: &ExprLit) -> crate::Result<Option<Typed>> {
    if !literal.attrs.is_empty() {
        return Err(crate::invalid(
            "attributes are outside the callable-source fragment",
        ));
    }
    let value = match &literal.lit {
        Lit::Bool(value) => (
            AuthoredExpression::Bool(value.value),
            BodyType::Scalar(ScalarType::Bool),
        ),
        Lit::Byte(value) if value.suffix().is_empty() => {
            integer(ScalarType::U8, value.value().to_string())
        }
        Lit::Int(value) => integer_literal(value, false)?,
        _ => return Ok(None),
    };
    Ok(Some(value))
}

/// A closed U8 repeat has two literal operands. Keep it compact, even
/// for a count too large to expand in the compiler. The caller checks
/// target addressability and whether its operation permits an empty array.
pub fn byte_repeat(array: &syn::ExprRepeat) -> crate::Result<(u8, u64)> {
    let (byte, n) = byte_repeat_literals(array)?;
    if !n.suffix().is_empty() {
        return Err(crate::invalid("expected an unsuffixed fixed length"));
    }
    Ok((byte, n.base10_parse().map_err(|_| crate::invalid("invalid fixed length"))?))
}

/// Retain the length token for contexts with an explicit index type.
pub(crate) fn byte_repeat_literals(array: &syn::ExprRepeat) -> crate::Result<(u8, &syn::LitInt)> {
    let bad = || crate::invalid("expected a literal U8 repeat and integer count");
    let (Expr::Lit(element), Expr::Lit(count)) = (&*array.expr, &*array.len) else {
        return Err(bad());
    };
    let Lit::Int(n) = &count.lit else { return Err(bad()) };
    if !array.attrs.is_empty() || !count.attrs.is_empty() {
        return Err(bad());
    }
    let Some((AuthoredExpression::Integer { ty: ScalarType::U8, value }, _)) =
        literal(element)? else { return Err(bad()) };
    Ok((value.parse().map_err(|_| bad())?, n))
}

/// Apply the sign before checking the declared width. A signed minimum
/// has no positive counterpart in that width. An absent suffix defaults to I64.
pub fn integer_literal(value: &syn::LitInt, negative: bool) -> crate::Result<Typed> {
    let ty = match value.suffix() {
        "" | "i64" => ScalarType::I64,
        "i8" => ScalarType::I8,
        "i16" => ScalarType::I16,
        "i32" => ScalarType::I32,
        "u8" => ScalarType::U8,
        "u16" => ScalarType::U16,
        "u32" => ScalarType::U32,
        "u64" => ScalarType::U64,
        "usize" => ScalarType::Usize,
        suffix => return Err(crate::invalid(format!("unsupported integer suffix {suffix}"))),
    };
    if negative && !ty.integer_contains(-1) {
        return Err(crate::invalid("unsigned integer cannot be negative"));
    }
    let parsed = value
        .base10_parse::<i128>()
        .map_err(|_| crate::invalid("invalid integer literal"))?;
    let number = if negative {
        parsed.checked_neg().ok_or_else(|| crate::invalid("scalar literal out of range"))?
    } else {
        parsed
    };
    if !ty.integer_contains(number) {
        return Err(crate::invalid("scalar literal out of range"));
    }
    Ok(if ty == ScalarType::I64 {
        (AuthoredExpression::I64(number as i64), BodyType::Scalar(ty))
    } else {
        integer(ty, number.to_string())
    })
}

fn integer(ty: ScalarType, value: String) -> Typed {
    (
        AuthoredExpression::Integer { ty, value },
        BodyType::Scalar(ty),
    )
}

/// Unsuffixed literals and explicit `i64` share a node. Check the source
/// before allowing a nonnegative literal to inherit a contextual width.
pub fn adapt_integer_literal(source: &Expr, (value, ty): Typed, expected: &BodyType) -> Typed {
    if !matches!(unparenthesized(source), Expr::Lit(ExprLit {
        attrs, lit: Lit::Int(number)
    }) if attrs.is_empty() && number.suffix().is_empty()) {
        return (value, ty);
    }
    let BodyType::Scalar(expected) = expected else {
        return (value, ty);
    };
    let AuthoredExpression::I64(number) = value else {
        return (value, ty);
    };
    if ty == BodyType::Scalar(ScalarType::I64)
        && *expected != ScalarType::I64
        && number >= 0
        && expected.integer_contains(i128::from(number))
    {
        integer(*expected, number.to_string())
    } else {
        (AuthoredExpression::I64(number), ty)
    }
}

/// Ordinary scalar operators preserve short-circuiting and the order of
/// arithmetic operands. Unsupported operator families can use another
/// projection without adopting their comparison-only meanings here.
pub fn binary(operator: &BinOp, left: Typed, right: Typed) -> crate::Result<Option<Typed>> {
    use AuthoredExpression as E;
    let (left, left_type) = left;
    let (right, right_type) = right;
    let (BodyType::Scalar(left_type), BodyType::Scalar(right_type)) = (left_type, right_type)
    else {
        return Ok(None);
    };
    let left = Box::new(left);
    let right = Box::new(right);
    let boolean = BodyType::Scalar(ScalarType::Bool);
    if matches!(operator, BinOp::And(_) | BinOp::Or(_)) {
        let conjunction = matches!(operator, BinOp::And(_));
        if left_type != ScalarType::Bool || right_type != ScalarType::Bool {
            return Err(crate::invalid(if conjunction {
                "logical conjunction requires boolean operands"
            } else {
                "logical disjunction requires boolean operands"
            }));
        }
        let value = if conjunction {
            E::LogicalAnd { left, right }
        } else {
            E::LogicalOr { left, right }
        };
        return Ok(Some((value, boolean)));
    }
    let comparison = match operator {
        BinOp::Eq(_) => Some(Comparison::Equal),
        BinOp::Ne(_) => Some(Comparison::NotEqual),
        BinOp::Lt(_) => Some(Comparison::Less),
        BinOp::Le(_) => Some(Comparison::LessOrEqual),
        BinOp::Gt(_) => Some(Comparison::Greater),
        BinOp::Ge(_) => Some(Comparison::GreaterOrEqual),
        _ => None,
    };
    if let Some(operator) = comparison {
        if left_type != right_type {
            return Err(crate::invalid(
                "comparison operands must have the same type",
            ));
        }
        return Ok(Some((
            E::Compare {
                operator,
                left,
                right,
            },
            boolean,
        )));
    }
    let operator = match operator {
        BinOp::Add(_) => CheckedArithmetic::Add,
        BinOp::Sub(_) => CheckedArithmetic::Subtract,
        BinOp::Mul(_) => CheckedArithmetic::Multiply,
        BinOp::Div(_) => CheckedArithmetic::Divide,
        _ => return Ok(None),
    };
    if left_type != right_type || !left_type.integer_contains(0) {
        return Err(crate::invalid(
            "arithmetic operands must have the same integer type",
        ));
    }
    Ok(Some((
        E::CheckedArithmetic {
            operator,
            left,
            right,
        },
        BodyType::Scalar(left_type),
    )))
}

pub fn widen_byte_to_index((operand, ty): Typed) -> crate::Result<Typed> {
    if ty != BodyType::Scalar(ScalarType::U8) {
        return Err(crate::invalid("index widening requires U8"));
    }
    Ok((
        AuthoredExpression::IntegerConversion {
            source: ScalarType::U8,
            target: ScalarType::Usize,
            mode: ConversionMode::Proof,
            operand: Box::new(operand),
        },
        BodyType::Scalar(ScalarType::Usize),
    ))
}

/// Construct a sequence or array read. The index width is checked here.
/// Neither this operation nor `slice_len` proves any subsequent access safe.
pub fn index((base, base_type): Typed, index: Typed) -> crate::Result<Typed> {
    let (index, index_type) = index;
    if index_type != BodyType::Scalar(ScalarType::Usize) {
        return Err(crate::invalid("an indexed read requires a USize index"));
    }
    let element = match base_type {
        BodyType::Sequence { element, .. } | BodyType::Array { element, .. } => *element,
        _ => {
            return Err(crate::invalid(
                "an indexed read requires a sequence or array base",
            ))
        }
    };
    Ok((
        AuthoredExpression::Index {
            base: Box::new(base),
            index: Box::new(index),
        },
        element,
    ))
}

pub fn slice_len((operand, ty): Typed) -> crate::Result<Typed> {
    if !matches!(
        ty,
        BodyType::Sequence { .. } | BodyType::Array { .. } | BodyType::Owner { .. }
    ) {
        return Err(crate::invalid(
            "slice::len requires a sequence, array or owner operand",
        ));
    }
    Ok((
        AuthoredExpression::SliceLen {
            operand: Box::new(operand),
        },
        BodyType::Scalar(ScalarType::Usize),
    ))
}

/// Project an ordered array, adapting integer literals only when an element
/// type is supplied by the caller. A vector call supplies its byte type here.
pub fn array<E>(
    array: &ExprArray,
    expected: Option<&BodyType>,
    mut operand: impl FnMut(&Expr) -> Result<Typed, E>,
) -> Result<Typed, ProjectionError<E>> {
    if !array.attrs.is_empty() {
        return Err(source_message(
            array,
            "attributes are outside the callable-source fragment",
        ));
    }
    let mut elements = Vec::new();
    let mut inferred = expected.cloned();
    for element in &array.elems {
        let typed = operand(element).map_err(ProjectionError::Operand)?;
        let (value, ty) = match expected {
            Some(expected) => adapt_integer_literal(element, typed, expected),
            None => typed,
        };
        match &inferred {
            Some(expected) if *expected != ty => {
                return Err(source_message(
                    element,
                    "array literal elements must share one type",
                ));
            }
            Some(_) => {}
            None => inferred = Some(ty),
        }
        elements.push(value);
    }
    let element = inferred
        .ok_or_else(|| source_message(array, "an array literal requires at least one element"))?;
    let ty = BodyType::Array {
        element: Box::new(element),
        length: elements.len() as u64,
    };
    Ok((AuthoredExpression::ArrayLiteral { elements }, ty))
}

pub(super) fn slice_len_call(call: &ExprCall) -> bool {
    let Expr::Path(path) = call.func.as_ref() else {
        return false;
    };
    call.attrs.is_empty()
        && path.attrs.is_empty()
        && path.qself.is_none()
        && path.path.leading_colon.is_none()
        && path.path.segments.len() == 2
        && path
            .path
            .segments
            .iter()
            .all(|segment| segment.arguments.is_empty())
        && path.path.segments[0].ident == "slice"
        && path.path.segments[1].ident == "len"
}

fn ordinary_scalar_operator(operator: &BinOp) -> bool {
    matches!(
        operator,
        BinOp::Add(_)
            | BinOp::Sub(_)
            | BinOp::Mul(_)
            | BinOp::Div(_)
            | BinOp::Eq(_)
            | BinOp::Ne(_)
            | BinOp::Lt(_)
            | BinOp::Le(_)
            | BinOp::Gt(_)
            | BinOp::Ge(_)
            | BinOp::And(_)
            | BinOp::Or(_)
    )
}

/// Parse the reusable ordinary byte-expression forms. `operand` provides
/// the caller's local name resolution or recursive expression typing. The
/// size spelling follows the caller's source profile.
pub fn project<E>(
    expression: &Expr,
    size_spelling: &str,
    mut operand: impl FnMut(&Expr) -> Result<Typed, E>,
) -> Result<Option<Typed>, ProjectionError<E>> {
    let expression = unparenthesized(expression);
    let typed = match expression {
        Expr::Lit(lit) => return literal(lit).map_err(|error| source(lit, error)),
        Expr::Reference(_) => complete_static_bytes(expression).map(|bytes| {
            (
                AuthoredExpression::ByteString(bytes),
                BodyType::Sequence {
                    element: Box::new(BodyType::Scalar(ScalarType::U8)),
                    role: BorrowRole::Shared,
                },
            )
        }),
        Expr::Binary(node) if node.attrs.is_empty() && ordinary_scalar_operator(&node.op) => {
            let left = operand(&node.left).map_err(ProjectionError::Operand)?;
            let right = operand(&node.right).map_err(ProjectionError::Operand)?;
            let left = adapt_integer_literal(&node.left, left, &right.1);
            let right = adapt_integer_literal(&node.right, right, &left.1);
            binary(&node.op, left, right).map_err(|error| source(node, error))?
        }
        Expr::Index(node)
            if node.attrs.is_empty() && !matches!(unparenthesized(&node.index), Expr::Range(_)) =>
        {
            let base = operand(&node.expr).map_err(ProjectionError::Operand)?;
            let offset = operand(&node.index).map_err(ProjectionError::Operand)?;
            let offset = adapt_integer_literal(&node.index, offset, &BodyType::Scalar(ScalarType::Usize));
            Some(index(base, offset).map_err(|error| source(node, error))?)
        }
        Expr::Cast(node)
            if node.attrs.is_empty()
                && matches!(node.ty.as_ref(), Type::Path(path)
                if path.qself.is_none() && path.path.is_ident(size_spelling)) =>
        {
            let value = operand(&node.expr).map_err(ProjectionError::Operand)?;
            Some(widen_byte_to_index(value).map_err(|error| source(node, error))?)
        }
        Expr::Array(node) => Some(array(node, None, operand)?),
        Expr::Call(call) if slice_len_call(call) => {
            if call.args.len() != 1 {
                return Err(source_message(
                    call,
                    "slice::len takes exactly one argument",
                ));
            }
            let argument = &call.args[0];
            let value = operand(argument).map_err(ProjectionError::Operand)?;
            Some(slice_len(value).map_err(|error| source(argument, error))?)
        }
        _ => None,
    };
    Ok(typed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canonical_ast::{parse_body_type_annotation, AuthoredStatement, ScalarBody};
    use std::collections::BTreeMap;

    fn lower(value: &Expr, bindings: &BTreeMap<&str, BodyType>) -> crate::Result<Typed> {
        let plain = unparenthesized(value);
        if let Expr::Path(path) = plain {
            let binding = path.path.get_ident().unwrap().to_string();
            let ty = bindings.get(binding.as_str()).unwrap().clone();
            return Ok((AuthoredExpression::Name(binding), ty));
        }
        let projection = project(plain, "USize", |operand| lower(operand, bindings));
        projection
            .map_err(|error| match error {
                ProjectionError::Source { error, .. } | ProjectionError::Operand(error) => error,
            })?
            .ok_or_else(|| crate::invalid("unsupported test expression"))
    }

    fn expression(text: &str, bindings: &BTreeMap<&str, BodyType>) -> crate::Result<Typed> {
        lower(&syn::parse_str(text).unwrap(), bindings)
    }

    #[test]
    fn ordinary_record_geometry_matches_independently_authored_ast() {
        let input = parse_body_type_annotation("ByteSlice").unwrap();
        let size = BodyType::Scalar(ScalarType::Usize);
        let env = BTreeMap::from([
            ("input", input.clone()),
            ("index", size.clone()),
            ("length", size.clone()),
        ]);
        let parameters = [
            ("input".to_owned(), input),
            ("index".to_owned(), size.clone()),
            ("length".to_owned(), size.clone()),
        ];
        let name = |value: &str| Box::new(AuthoredExpression::Name(value.to_owned()));
        let number = |value: &str| {
            Box::new(AuthoredExpression::Integer {
                ty: ScalarType::Usize,
                value: value.to_owned(),
            })
        };
        let arithmetic = |operator, left, right| {
            Box::new(AuthoredExpression::CheckedArithmetic {
                operator,
                left,
                right,
            })
        };
        let cases = [
            (
                "slice::len(input)",
                AuthoredExpression::SliceLen {
                    operand: name("input"),
                },
                size.clone(),
            ),
            (
                "(length - 4) / 5",
                *arithmetic(
                    CheckedArithmetic::Divide,
                    arithmetic(CheckedArithmetic::Subtract, name("length"), number("4")),
                    number("5"),
                ),
                size.clone(),
            ),
            (
                "input[4 + index * 5]",
                AuthoredExpression::Index {
                    base: name("input"),
                    index: arithmetic(
                        CheckedArithmetic::Add,
                        number("4"),
                        arithmetic(CheckedArithmetic::Multiply, name("index"), number("5")),
                    ),
                },
                BodyType::Scalar(ScalarType::U8),
            ),
            (
                "input[2] as USize",
                AuthoredExpression::IntegerConversion {
                    source: ScalarType::U8,
                    target: ScalarType::Usize,
                    mode: ConversionMode::Proof,
                    operand: Box::new(AuthoredExpression::Index {
                        base: name("input"),
                        index: number("2"),
                    }),
                },
                size,
            ),
        ];
        for (text, expected, result) in cases {
            let (actual, ty) = expression(text, &env).unwrap();
            assert_eq!(ty, result, "{text}");
            let normalize = |value| {
                ScalarBody::normalize(
                    &parameters,
                    result.clone(),
                    &[AuthoredStatement::Return(value)],
                )
                .unwrap()
            };
            assert_eq!(
                normalize(actual).body_hash().unwrap(),
                normalize(expected).body_hash().unwrap(),
                "{text}"
            );
        }
    }

    #[test]
    fn preserves_operand_order_contextual_widths_and_short_circuit_nodes() {
        let env = BTreeMap::from([
            ("first", BodyType::Scalar(ScalarType::U8)),
            ("reads", BodyType::Scalar(ScalarType::Bool)),
        ]);
        let (value, _) = expression("reads && first == 0", &env).unwrap();
        assert!(
            matches!(value, AuthoredExpression::LogicalAnd { left, right }
            if *left == AuthoredExpression::Name("reads".into())
                && matches!(right.as_ref(), AuthoredExpression::Compare { operator: Comparison::Equal, left, right }
                    if **left == AuthoredExpression::Name("first".into())
                        && **right == AuthoredExpression::Integer {ty: ScalarType::U8, value: "0".into()}))
        );
        assert!(expression("first + 255", &env).is_ok());
        for text in ["first + 256", "first + 1i64", "((1i64)) == first"] {
            assert!(expression(text, &env).is_err(), "{text}");
        }
        assert!(expression("reads + true", &env).is_err());
        assert!(expression("first % 16", &env).is_err());
        assert!(expression("first as Usize", &env).is_err());
        assert!(expression("first as USize", &env).is_ok());

        let fixed = syn::parse_str("[b'a', 98, b'c']").unwrap();
        let expected = BodyType::Scalar(ScalarType::U8);
        let (actual, ty) = array(&fixed, Some(&expected), |element| lower(element, &env)).unwrap();
        assert_eq!(
            ty,
            BodyType::Array {
                element: Box::new(expected),
                length: 3
            }
        );
        assert_eq!(
            actual,
            AuthoredExpression::ArrayLiteral {
                elements: b"abc"
                    .iter()
                    .map(|byte| {
                        AuthoredExpression::Integer {
                            ty: ScalarType::U8,
                            value: byte.to_string(),
                        }
                    })
                    .collect()
            }
        );
    }

    #[test]
    fn complete_static_views_reject_partial_or_mutable_borrows() {
        for source in [r#"&b"\xff"[..]"#, r#"(&b"\xff"[..])"#] {
            assert_eq!(
                complete_static_bytes(&syn::parse_str(source).unwrap()),
                Some(vec![255])
            );
        }
        assert_eq!(
            shared_byte_string(&syn::parse_str(r#"b"\xff""#).unwrap()),
            Some(vec![255])
        );
        for source in [
            r#"&b"abc"[1..]"#,
            r#"&b"abc"[..2]"#,
            r#"&mut b"abc"[..]"#,
            r#"b"abc""#,
        ] {
            assert_eq!(
                complete_static_bytes(&syn::parse_str(source).unwrap()),
                None
            );
        }
        let env = BTreeMap::from([("input", parse_body_type_annotation("ByteSlice").unwrap())]);
        for text in ["input[1u64]", "input[((1i64))]"] {
            assert!(expression(text, &env).is_err(), "{text}");
        }
        assert!(expression("input[1]", &env).is_ok());
        assert!(expression("slice::len(input, input)", &env).is_err());
    }
}
