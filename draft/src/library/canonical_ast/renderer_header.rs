//! Project the frame renderer's header choice into ordered typed branches.

use super::{AuthoredExpression, AuthoredStatement, BodyType, BorrowRole, Comparison, ScalarType};
use syn::{Expr, ExprIf, Lit, Pat, Stmt};

#[derive(Debug, PartialEq, Eq)]
pub enum ProjectionError<E> {
    Shape,
    Expression(E),
}

/// Recognize the six ordered `(Bool, U8)` alternatives over complete shared
/// byte literals. The caller supplies its normal expression and view readers.
/// Both tuple operands are captured once, in order, inside the `else` branch.
pub fn project<E>(
    choice: &ExprIf,
    unparenthesized: fn(&Expr) -> &Expr,
    complete_static_view: fn(&Expr) -> Option<Vec<u8>>,
    mut expression: impl FnMut(&Expr) -> Result<(AuthoredExpression, BodyType), E>,
) -> Result<Option<(AuthoredExpression, BodyType)>, ProjectionError<E>> {
    let Some((_, otherwise)) = &choice.else_branch else {
        return Ok(None);
    };
    let Expr::Block(otherwise) = unparenthesized(otherwise) else {
        return Ok(None);
    };
    let [Stmt::Expr(otherwise_value, None)] = otherwise.block.stmts.as_slice() else {
        return Ok(None);
    };
    let Expr::Match(branch) = unparenthesized(otherwise_value) else {
        return Ok(None);
    };
    let Expr::Tuple(tuple) = unparenthesized(&branch.expr) else {
        return Ok(None);
    };
    if !choice.attrs.is_empty()
        || !otherwise.attrs.is_empty()
        || otherwise.label.is_some()
        || !branch.attrs.is_empty()
        || !tuple.attrs.is_empty()
        || tuple.elems.len() != 2
        || branch.arms.len() != 6
    {
        return Err(ProjectionError::Shape);
    }
    let [Stmt::Expr(reads_value, None)] = choice.then_branch.stmts.as_slice() else {
        return Err(ProjectionError::Shape);
    };
    let read_view = |value| {
        complete_static_view(value)
            .map(AuthoredExpression::ByteString)
            .ok_or(ProjectionError::Shape)
    };
    let reads_value = read_view(reads_value)?;
    let (reads, reads_type) = expression(&choice.cond).map_err(ProjectionError::Expression)?;
    let (helper, helper_type) = expression(&tuple.elems[0]).map_err(ProjectionError::Expression)?;
    let (arity, arity_type) = expression(&tuple.elems[1]).map_err(ProjectionError::Expression)?;
    let boolean = BodyType::Scalar(ScalarType::Bool);
    let byte = BodyType::Scalar(ScalarType::U8);
    if reads_type != boolean || helper_type != boolean || arity_type != byte {
        return Err(ProjectionError::Shape);
    }
    let shared = BodyType::Sequence {
        element: Box::new(byte.clone()),
        role: BorrowRole::Shared,
    };
    let mut arms = Vec::with_capacity(6);
    for (index, arm) in branch.arms.iter().enumerate() {
        let Pat::Tuple(pattern) = &arm.pat else {
            return Err(ProjectionError::Shape);
        };
        if arm.guard.is_some()
            || !arm.attrs.is_empty()
            || !pattern.attrs.is_empty()
            || pattern.elems.len() != 2
            || !matches!(&pattern.elems[0], Pat::Lit(literal)
                if literal.attrs.is_empty() && matches!(&literal.lit, Lit::Bool(value)
                    if value.value == (index < 3)))
        {
            return Err(ProjectionError::Shape);
        }
        match (index % 3, &pattern.elems[1]) {
            (2, Pat::Wild(wild)) if wild.attrs.is_empty() => {}
            (expected @ (0 | 1), Pat::Lit(literal))
                if literal.attrs.is_empty()
                    && matches!(&literal.lit, Lit::Int(value)
                    if value.suffix().is_empty() && value.base10_parse::<usize>().ok() == Some(expected)) =>
                {}
            _ => return Err(ProjectionError::Shape),
        }
        arms.push(read_view(&arm.body)?);
    }
    // These names cannot appear in source. Captures stay inside the reads=false arm.
    let helper_name = "$header_helper".to_owned();
    let arity_name = "$header_arity".to_owned();
    let at_arity = |value: &str, then_value, else_value| AuthoredExpression::ValueIf {
        ty: shared.clone(),
        condition: Box::new(AuthoredExpression::Compare {
            operator: Comparison::Equal,
            left: Box::new(AuthoredExpression::Name(arity_name.clone())),
            right: Box::new(AuthoredExpression::Integer {
                ty: ScalarType::U8,
                value: value.to_owned(),
            }),
        }),
        then_statements: Vec::new(),
        then_value: Box::new(then_value),
        else_statements: Vec::new(),
        else_value: Box::new(else_value),
    };
    let [helper_zero, helper_one, helper_many, scalar_zero, scalar_one, scalar_many] =
        arms.try_into().map_err(|_| ProjectionError::Shape)?;
    let selection = AuthoredExpression::ValueIf {
        ty: shared.clone(),
        condition: Box::new(AuthoredExpression::Name(helper_name.clone())),
        then_statements: Vec::new(),
        then_value: Box::new(at_arity(
            "0",
            helper_zero,
            at_arity("1", helper_one, helper_many),
        )),
        else_statements: Vec::new(),
        else_value: Box::new(at_arity(
            "0",
            scalar_zero,
            at_arity("1", scalar_one, scalar_many),
        )),
    };
    Ok(Some((
        AuthoredExpression::ValueIf {
            ty: shared.clone(),
            condition: Box::new(reads),
            then_statements: Vec::new(),
            then_value: Box::new(reads_value),
            else_statements: vec![
                AuthoredStatement::Let {
                    name: helper_name,
                    ty: boolean,
                    initializer: helper,
                },
                AuthoredStatement::Let {
                    name: arity_name,
                    ty: byte,
                    initializer: arity,
                },
            ],
            else_value: Box::new(selection),
        },
        shared,
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use quote::ToTokens;

    const HEADER: &str = r#"if reads() { &b"read"[..] } else {
        match (helper(), arity()) {
            (true, 0) => &b"helper zero"[..],
            (true, 1) => &b"helper one"[..],
            (true, _) => &b"helper many"[..],
            (false, 0) => &b"scalar zero"[..],
            (false, 1) => &b"scalar one"[..],
            (false, _) => &b"scalar many"[..],
        }
    }"#;

    fn unchanged(value: &Expr) -> &Expr {
        value
    }

    // The test supplies its own two-node view reader so it can exercise the
    // projection with the source types of the independent fixture only.
    fn literal_view(value: &Expr) -> Option<Vec<u8>> {
        let Expr::Reference(reference) = value else {
            return None;
        };
        let Expr::Index(index) = reference.expr.as_ref() else {
            return None;
        };
        if reference.mutability.is_some()
            || !matches!(index.index.as_ref(), Expr::Range(range)
                if range.start.is_none() && range.end.is_none())
        {
            return None;
        }
        let Expr::Lit(literal) = index.expr.as_ref() else {
            return None;
        };
        let Lit::ByteStr(bytes) = &literal.lit else {
            return None;
        };
        Some(bytes.value())
    }

    fn typed(value: &Expr) -> Result<(AuthoredExpression, BodyType), &'static str> {
        let rendered = value.to_token_stream().to_string();
        let (name, ty) = match rendered.as_str() {
            "reads ()" => ("reads", ScalarType::Bool),
            "helper ()" => ("helper", ScalarType::Bool),
            "arity ()" => ("arity", ScalarType::U8),
            _ => return Err("unsupported test expression"),
        };
        Ok((AuthoredExpression::Name(name.into()), BodyType::Scalar(ty)))
    }

    #[test]
    fn captures_tuple_operands_in_order_only_on_the_nonread_branch() {
        let choice = syn::parse_str(HEADER).unwrap();
        let mut evaluation = Vec::new();
        let (body, body_type) = project(&choice, unchanged, literal_view, |value| {
            evaluation.push(value.to_token_stream().to_string());
            typed(value)
        })
        .unwrap()
        .unwrap();
        assert_eq!(evaluation, ["reads ()", "helper ()", "arity ()"]);
        let AuthoredExpression::ValueIf {
            ty,
            condition,
            then_statements,
            then_value,
            else_statements,
            else_value,
        } = body
        else {
            panic!("header choice");
        };
        assert_eq!(
            body_type,
            crate::canonical_ast::parse_body_type_annotation("ByteSlice").unwrap()
        );
        assert_eq!(ty, body_type);
        assert_eq!(*condition, AuthoredExpression::Name("reads".into()));
        assert!(then_statements.is_empty());
        assert_eq!(
            *then_value,
            AuthoredExpression::ByteString(b"read".to_vec())
        );
        assert_eq!(
            else_statements,
            [
                AuthoredStatement::Let {
                    name: "$header_helper".into(),
                    ty: BodyType::Scalar(ScalarType::Bool),
                    initializer: AuthoredExpression::Name("helper".into())
                },
                AuthoredStatement::Let {
                    name: "$header_arity".into(),
                    ty: BodyType::Scalar(ScalarType::U8),
                    initializer: AuthoredExpression::Name("arity".into())
                },
            ]
        );
        assert!(
            matches!(*else_value, AuthoredExpression::ValueIf { condition, .. }
            if *condition == AuthoredExpression::Name("$header_helper".into()))
        );
    }

    #[test]
    fn rejects_noncanonical_shapes_and_keeps_expression_errors() {
        for (before, after) in [
            ("(true, 0)", "(true, 0_u8)"),
            ("(true, 1)", "(false, 1)"),
            ("(true, _)", "(true, _) if reads()"),
            ("&b\"read\"[..]", "&b\"read\"[1..]"),
            ("&b\"scalar zero\"[..]", "&mut b\"scalar zero\"[..]"),
        ] {
            let source = HEADER.replace(before, after);
            let choice = syn::parse_str(&source).unwrap();
            assert_eq!(
                project(&choice, unchanged, literal_view, typed),
                Err(ProjectionError::Shape)
            );
        }
        let choice = syn::parse_str(&HEADER.replace("helper()", "unknown()")).unwrap();
        assert_eq!(
            project(&choice, unchanged, literal_view, typed),
            Err(ProjectionError::Expression("unsupported test expression"))
        );
        let unrelated = syn::parse_str("if other { &b\"a\"[..] } else { &b\"b\"[..] }").unwrap();
        assert_eq!(
            project(&unrelated, unchanged, literal_view, typed),
            Ok(None)
        );
    }
}
