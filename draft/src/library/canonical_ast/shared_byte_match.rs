//! Project an ordered match over a byte binding into shared byte views.

use super::{AuthoredExpression, AuthoredStatement, BodyType, BorrowRole, Comparison, ScalarType};
use proc_macro2::Span;
use syn::{spanned::Spanned, Expr, ExprMatch, ExprPath, Lit, Pat};

pub trait Context {
    type Error;

    fn binding_name(&self, path: &ExprPath) -> Result<String, Self::Error>;
    fn is_immutable_byte(&self, name: &str) -> bool;
    fn expression(&mut self, value: &Expr) -> Result<(AuthoredExpression, BodyType), Self::Error>;
    fn result_type(&self) -> &BodyType;
}

#[derive(Debug)]
pub enum ProjectionError<E> {
    Shape,
    LiteralPattern(Span),
    Context(E),
}

/// Recognize byte alternatives and a final wildcard. A guard only executes
/// after its byte pattern matches. The exact empty-vector return remains in
/// the selected miss branch.
pub fn project<C: Context>(
    branch: &ExprMatch,
    unparenthesized: fn(&Expr) -> &Expr,
    complete_static_view: fn(&Expr) -> Option<Vec<u8>>,
    context: &mut C,
) -> Result<Option<(AuthoredExpression, BodyType)>, ProjectionError<C::Error>> {
    if !branch
        .arms
        .iter()
        .any(|arm| complete_static_view(&arm.body).is_some())
    {
        return Ok(None);
    }
    let [cases @ .., fallback] = branch.arms.as_slice() else {
        return Err(ProjectionError::Shape);
    };
    let Expr::Path(path) = unparenthesized(&branch.expr) else {
        return Err(ProjectionError::Shape);
    };
    let name = context
        .binding_name(path)
        .map_err(ProjectionError::Context)?;
    if !branch.attrs.is_empty()
        || cases.is_empty()
        || !context.is_immutable_byte(&name)
        || !fallback.attrs.is_empty()
        || fallback.guard.is_some()
        || !matches!(&fallback.pat, Pat::Wild(wild) if wild.attrs.is_empty())
    {
        return Err(ProjectionError::Shape);
    }
    let shared = BodyType::Sequence {
        element: Box::new(BodyType::Scalar(ScalarType::U8)),
        role: BorrowRole::Shared,
    };
    let equal_byte = |pattern: &Pat| {
        let Pat::Lit(syn::ExprLit {
            attrs,
            lit: Lit::Byte(byte),
        }) = pattern
        else {
            return Err(ProjectionError::LiteralPattern(pattern.span()));
        };
        if !attrs.is_empty() {
            return Err(ProjectionError::Shape);
        }
        Ok(AuthoredExpression::Compare {
            operator: Comparison::Equal,
            left: Box::new(AuthoredExpression::Name(name.clone())),
            right: Box::new(AuthoredExpression::Integer {
                ty: ScalarType::U8,
                value: byte.value().to_string(),
            }),
        })
    };
    let read_view = |value| complete_static_view(value).map(AuthoredExpression::ByteString);
    let mut arms = Vec::with_capacity(cases.len());
    for arm in cases {
        if !arm.attrs.is_empty() {
            return Err(ProjectionError::Shape);
        }
        let mut condition = if let Pat::Or(pattern) = &arm.pat {
            if !pattern.attrs.is_empty() {
                return Err(ProjectionError::Shape);
            }
            let mut alternatives = pattern.cases.iter().map(equal_byte);
            let first = alternatives.next().ok_or(ProjectionError::Shape)??;
            alternatives.try_fold(first, |left, right| {
                Ok(AuthoredExpression::LogicalOr {
                    left: Box::new(left),
                    right: Box::new(right?),
                })
            })?
        } else {
            equal_byte(&arm.pat)?
        };
        if let Some((_, guard)) = &arm.guard {
            let (guard, ty) = context
                .expression(guard)
                .map_err(ProjectionError::Context)?;
            if ty != BodyType::Scalar(ScalarType::Bool) {
                return Err(ProjectionError::Shape);
            }
            condition = AuthoredExpression::LogicalAnd {
                left: Box::new(condition),
                right: Box::new(guard),
            };
        }
        arms.push((
            condition,
            read_view(&arm.body).ok_or(ProjectionError::Shape)?,
        ));
    }
    let (mut selection, mut miss_check) = if let Some(fallback) = read_view(&fallback.body) {
        (fallback, Vec::new())
    } else {
        let Expr::Return(exit) = unparenthesized(&fallback.body) else {
            return Err(ProjectionError::Shape);
        };
        let Some(value) = &exit.expr else {
            return Err(ProjectionError::Shape);
        };
        let Expr::Call(call) = unparenthesized(value) else {
            return Err(ProjectionError::Shape);
        };
        let Expr::Path(callee) = unparenthesized(&call.func) else {
            return Err(ProjectionError::Shape);
        };
        let Some(Expr::Lit(syn::ExprLit {
            attrs,
            lit: Lit::ByteStr(bytes),
        })) = call.args.first().map(unparenthesized)
        else {
            return Err(ProjectionError::Shape);
        };
        let expected_callee = callee.path.segments.len() == 2
            && callee.path.segments[0].ident == "stdlib"
            && callee.path.segments[1].ident == "to_vec";
        // Type the complete expression below with the caller's ordinary path
        // and package-call checks after matching these two operation names.
        if !exit.attrs.is_empty()
            || !call.attrs.is_empty()
            || !callee.attrs.is_empty()
            || callee.qself.is_some()
            || !expected_callee
            || call.args.len() != 1
            || !attrs.is_empty()
            || !bytes.suffix().is_empty()
            || !bytes.value().is_empty()
            || cases.len() < 2
            || cases.iter().any(|arm| arm.guard.is_some())
        {
            return Err(ProjectionError::Shape);
        }
        let (returned, ty) = context
            .expression(value)
            .map_err(ProjectionError::Context)?;
        if &ty != context.result_type() {
            return Err(ProjectionError::Shape);
        }
        let (condition, last_value) = arms.pop().ok_or(ProjectionError::Shape)?;
        // Reject the miss before binding the last view. Each continuing
        // branch still supplies a shared value for the join.
        (
            last_value,
            vec![AuthoredStatement::If {
                condition: AuthoredExpression::LogicalNot {
                    operand: Box::new(condition),
                },
                then_branch: vec![AuthoredStatement::Return(returned)],
                else_branch: Vec::new(),
            }],
        )
    };
    for (condition, value) in arms.into_iter().rev() {
        selection = AuthoredExpression::ValueIf {
            ty: shared.clone(),
            condition: Box::new(condition),
            then_statements: Vec::new(),
            then_value: Box::new(value),
            else_statements: std::mem::take(&mut miss_check),
            else_value: Box::new(selection),
        };
    }
    Ok(Some((selection, shared)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use quote::ToTokens;

    fn byte_view(value: &Expr) -> Option<Vec<u8>> {
        for bytes in [b"one", b"two", b"end"] {
            let literal = syn::LitByteStr::new(bytes, Span::call_site());
            let expected = quote::quote!(&#literal[..]);
            if value.to_token_stream().to_string() == expected.to_string() {
                return Some(bytes.to_vec());
            }
        }
        None
    }

    struct Fixture {
        result: BodyType,
        expressions: Vec<String>,
    }

    impl Fixture {
        fn new() -> Self {
            Self {
                result: crate::canonical_ast::parse_body_type_annotation("ByteVec").unwrap(),
                expressions: Vec::new(),
            }
        }
    }

    impl Context for Fixture {
        type Error = &'static str;

        fn binding_name(&self, path: &ExprPath) -> Result<String, Self::Error> {
            path.path
                .get_ident()
                .map(ToString::to_string)
                .ok_or("expected plain binding")
        }

        fn is_immutable_byte(&self, name: &str) -> bool {
            name == "opcode"
        }

        fn expression(
            &mut self,
            value: &Expr,
        ) -> Result<(AuthoredExpression, BodyType), Self::Error> {
            let spelling = value.to_token_stream().to_string();
            self.expressions.push(spelling.clone());
            match spelling.as_str() {
                "guard" => Ok((
                    AuthoredExpression::Name(spelling),
                    BodyType::Scalar(ScalarType::Bool),
                )),
                "stdlib :: to_vec (b\"\")" => Ok((
                    AuthoredExpression::Name("typed_empty_call".into()),
                    self.result.clone(),
                )),
                _ => Err("unsupported test expression"),
            }
        }

        fn result_type(&self) -> &BodyType {
            &self.result
        }
    }

    fn read(
        source: &str,
        fixture: &mut Fixture,
    ) -> Result<Option<AuthoredExpression>, ProjectionError<&'static str>> {
        let syntax = syn::parse_str(source).unwrap();
        project(&syntax, |value| value, byte_view, fixture).map(|found| found.map(|(body, _)| body))
    }

    /// Interpret only the conditions of this fixture. Observe byte tests and
    /// guard evaluation in execution order independently of the projector.
    fn choose<'a>(
        expression: &'a AuthoredExpression,
        opcode: u8,
        guard: bool,
        trace: &mut Vec<u8>,
    ) -> &'a [u8] {
        fn condition(
            expression: &AuthoredExpression,
            opcode: u8,
            guard: bool,
            trace: &mut Vec<u8>,
        ) -> bool {
            match expression {
                AuthoredExpression::Compare {
                    operator: Comparison::Equal,
                    left,
                    right,
                } if **left == AuthoredExpression::Name("opcode".into()) => {
                    let AuthoredExpression::Integer {
                        ty: ScalarType::U8,
                        value,
                    } = right.as_ref()
                    else {
                        panic!("expected byte literal");
                    };
                    let byte: u8 = value.parse().unwrap();
                    trace.push(byte);
                    opcode == byte
                }
                AuthoredExpression::LogicalOr { left, right } => {
                    condition(left, opcode, guard, trace) || condition(right, opcode, guard, trace)
                }
                AuthoredExpression::LogicalAnd { left, right } => {
                    condition(left, opcode, guard, trace) && condition(right, opcode, guard, trace)
                }
                AuthoredExpression::Name(name) if name == "guard" => {
                    trace.push(0);
                    guard
                }
                _ => panic!("unexpected condition {expression:?}"),
            }
        }

        match expression {
            AuthoredExpression::ByteString(bytes) => bytes,
            AuthoredExpression::ValueIf {
                condition: test,
                then_statements,
                then_value,
                else_statements,
                else_value,
                ..
            } => {
                assert!(then_statements.is_empty() && else_statements.is_empty());
                let next = if condition(test, opcode, guard, trace) {
                    then_value
                } else {
                    else_value
                };
                choose(next, opcode, guard, trace)
            }
            _ => panic!("expected static choice"),
        }
    }

    #[test]
    fn preserves_ordered_alternatives_and_guard_fallthrough() {
        let mut fixture = Fixture::new();
        let body = read(
            r#"match opcode {
            b'a' | b'b' if guard => &b"one"[..],
            b'b' => &b"two"[..],
            _ => &b"end"[..],
        }"#,
            &mut fixture,
        )
        .unwrap()
        .unwrap();
        assert_eq!(fixture.expressions, ["guard"]);
        for (byte, guard, expected, expected_trace) in [
            (b'a', true, b"one", b"a\0".as_slice()),
            (b'b', true, b"one", b"ab\0".as_slice()),
            (b'b', false, b"two", b"ab\0b".as_slice()),
            (b'c', false, b"end", b"abb".as_slice()),
        ] {
            let mut trace = Vec::new();
            assert_eq!(choose(&body, byte, guard, &mut trace), expected);
            assert_eq!(trace, expected_trace);
        }
    }

    #[test]
    fn preserves_the_miss_return_before_the_last_view() {
        let mut fixture = Fixture::new();
        let body = read(
            r#"match opcode {
            b'a' => &b"one"[..],
            b'b' => &b"two"[..],
            _ => return stdlib::to_vec(b""),
        }"#,
            &mut fixture,
        )
        .unwrap()
        .unwrap();
        assert_eq!(fixture.expressions, ["stdlib :: to_vec (b\"\")"]);
        let AuthoredExpression::ValueIf {
            then_statements,
            else_statements,
            else_value,
            ..
        } = body
        else {
            panic!("expected shared choice");
        };
        assert!(then_statements.is_empty());
        assert_eq!(*else_value, AuthoredExpression::ByteString(b"two".to_vec()));
        let [AuthoredStatement::If {
            condition,
            then_branch,
            else_branch,
        }] = else_statements.as_slice()
        else {
            panic!("expected final miss guard");
        };
        assert!(
            matches!(condition, AuthoredExpression::LogicalNot { operand }
            if matches!(operand.as_ref(), AuthoredExpression::Compare { operator: Comparison::Equal, left, right }
                if **left == AuthoredExpression::Name("opcode".into())
                    && **right == AuthoredExpression::Integer { ty: ScalarType::U8, value: b'b'.to_string() }))
        );
        assert_eq!(
            then_branch,
            &[AuthoredStatement::Return(AuthoredExpression::Name(
                "typed_empty_call".into()
            ))]
        );
        assert!(else_branch.is_empty());
    }

    #[test]
    fn keeps_recognition_and_diagnostics_distinct() {
        let mut fixture = Fixture::new();
        assert!(read("match opcode { _ => false }", &mut fixture)
            .unwrap()
            .is_none());
        assert!(matches!(
            read(
                r#"match opcode { 1 => &b"one"[..], _ => &b"end"[..] }"#,
                &mut fixture
            ),
            Err(ProjectionError::LiteralPattern(_))
        ));
        assert!(matches!(
            read(
                r#"match path::opcode { b'a' => &b"one"[..], _ => &b"end"[..] }"#,
                &mut fixture
            ),
            Err(ProjectionError::Context("expected plain binding"))
        ));
        assert!(matches!(
            read(
                r#"match opcode { b'a' if unknown => &b"one"[..], _ => &b"end"[..] }"#,
                &mut fixture
            ),
            Err(ProjectionError::Context("unsupported test expression"))
        ));
        for source in [
            r#"match other { b'a' => &b"one"[..], _ => &b"end"[..] }"#,
            r#"match opcode { b'a' => &b"one"[..], _ => return stdlib::to_vec(b"") }"#,
            r#"match opcode { b'a' if guard => &b"one"[..], b'b' => &b"two"[..], _ => return stdlib::to_vec(b"") }"#,
            r#"match opcode { b'a' => &b"one"[..], b'b' => &b"two"[..], _ => return stdlib::to_vec(b"end") }"#,
        ] {
            assert!(matches!(
                read(source, &mut fixture),
                Err(ProjectionError::Shape)
            ));
        }
    }
}
