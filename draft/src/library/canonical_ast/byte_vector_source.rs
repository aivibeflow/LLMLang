//! Reconstruct the typed U8 calls for exact stdlib vector requirements.

use super::{
    role_compatible, ArgumentRole, AuthoredExpression, AuthoredStatement, BodyType, OwnerBorrow,
    PackageCall, PackageCallSignature, ScalarType,
};
use proc_macro2::Span;
use syn::{spanned::Spanned, Expr, ExprArray, ExprCall, ExprPath};

pub trait Context {
    type Error;

    fn binding_name(&self, path: &ExprPath) -> Result<String, Self::Error>;
    fn binding(&self, name: &str) -> Option<(&BodyType, bool)>;
    fn expression(&mut self, value: &Expr) -> Result<(AuthoredExpression, BodyType), Self::Error>;
    fn byte_array(&mut self, value: &ExprArray) -> Result<AuthoredExpression, Self::Error>;
}

#[derive(Debug)]
pub enum ProjectionError<E> {
    Model(crate::Error),
    Source { span: Span, message: String },
    Context(E),
}

fn source_error<E>(value: &impl Spanned, message: impl Into<String>) -> ProjectionError<E> {
    ProjectionError::Source {
        span: value.span(),
        message: message.into(),
    }
}

/// Replay a qualified call after its requirements have been resolved by the
/// owning profile. This step checks roles and views without selecting a provider.
pub fn project<C: Context>(
    call: &ExprCall,
    reference: &PackageCall,
    comparison_arguments: bool,
    unparenthesized: fn(&Expr) -> &Expr,
    shared_byte_string: fn(&Expr) -> Option<Vec<u8>>,
    context: &mut C,
) -> Result<(AuthoredExpression, BodyType), ProjectionError<C::Error>> {
    let signature = PackageCallSignature::byte_vector(reference).map_err(ProjectionError::Model)?;
    let PackageCallSignature::Specialized {
        parameters,
        argument_roles,
        result,
        ..
    } = &signature
    else {
        return Err(ProjectionError::Model(crate::invalid(
            "missing byte vector specialization",
        )));
    };
    if call.args.len() != parameters.len() {
        return Err(source_error(call, "byte vector argument count mismatch"));
    }
    let mut arguments = Vec::new();
    for ((argument, parameter), role) in call.args.iter().zip(parameters).zip(argument_roles) {
        let argument = unparenthesized(argument);
        if comparison_arguments
            && *role == ArgumentRole::Value
            && reference.qualified_interface == "stdlib.push_value"
            && matches!(argument, Expr::Lit(literal) if literal.attrs.is_empty())
        {
            let (value, ty) = context
                .expression(argument)
                .map_err(ProjectionError::Context)?;
            if ty != *parameter {
                return Err(source_error(argument, "expected a U8 value for push_value"));
            }
            arguments.push(value);
            continue;
        }
        if *role == ArgumentRole::Shared {
            if let Some(bytes) = shared_byte_string(argument) {
                arguments.push(AuthoredExpression::ByteString(bytes));
                continue;
            }
            if comparison_arguments && reference.qualified_interface == "stdlib.extend_from_slice" {
                if let Expr::Reference(view) = argument {
                    if view.attrs.is_empty() && view.mutability.is_none() {
                        match unparenthesized(&view.expr) {
                            Expr::Array(array) => {
                                if !matches!(array.elems.len(), 3 | 5) {
                                    return Err(source_error(
                                        argument,
                                        "expected a complete three- or five-byte frame fragment",
                                    ));
                                }
                                let fragment = context
                                    .byte_array(array)
                                    .map_err(ProjectionError::Context)?;
                                arguments.push(fragment);
                                continue;
                            }
                            Expr::Path(path) => {
                                let name = context
                                    .binding_name(path)
                                    .map_err(ProjectionError::Context)?;
                                if let Some((BodyType::Array { element, length }, _)) =
                                    context.binding(&name)
                                {
                                    if **element != BodyType::Scalar(ScalarType::U8) {
                                        return Err(source_error(
                                            argument,
                                            "expected a fixed byte array",
                                        ));
                                    }
                                    arguments.push(full_local_byte_array_view(name, *length));
                                    continue;
                                }
                            }
                            Expr::Index(index)
                                if matches!(unparenthesized(&index.expr), Expr::Path(_))
                                    && matches!(unparenthesized(&index.index), Expr::Range(range)
                                    if range.end.is_some() || range.start.as_ref().is_some_and(|start|
                                        matches!(unparenthesized(start), Expr::Path(_)))) =>
                            {
                                let (view, ty) = context
                                    .expression(argument)
                                    .map_err(ProjectionError::Context)?;
                                if ty != *parameter {
                                    return Err(source_error(
                                        argument,
                                        "expected a shared byte range",
                                    ));
                                }
                                arguments.push(view);
                                continue;
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
        let Expr::Path(path) = argument else {
            return Err(source_error(
                argument,
                format!(
                    "{} requires a binding or complete shared byte string",
                    reference.qualified_interface
                ),
            ));
        };
        let name = context
            .binding_name(path)
            .map_err(ProjectionError::Context)?;
        let (ty, mutable) = context
            .binding(&name)
            .ok_or_else(|| source_error(argument, "unbound byte vector input"))?;
        if !role_compatible(parameter, ty, *role)
            || (*role == ArgumentRole::Shared && ty != parameter)
            || (*role == ArgumentRole::Exclusive
                && (!mutable
                    || !matches!(
                        ty,
                        BodyType::Owner {
                            borrow: OwnerBorrow::Owned,
                            ..
                        }
                    )))
        {
            return Err(source_error(
                argument,
                "expected a shared byte slice or mutable owned vector",
            ));
        }
        arguments.push(AuthoredExpression::Name(name));
    }
    let result = result.clone();
    Ok((
        AuthoredExpression::PackageCall {
            reference: reference.clone(),
            signature,
            arguments,
        },
        result,
    ))
}

fn full_local_byte_array_view(name: String, length: u64) -> AuthoredExpression {
    let bound = |value| {
        Box::new(AuthoredExpression::Integer {
            ty: ScalarType::Usize,
            value,
        })
    };
    AuthoredExpression::RangeSlice {
        base: Box::new(AuthoredExpression::Name(name)),
        start: bound("0".into()),
        end: Some(bound(length.to_string())),
    }
}

/// Evaluate the inline three-byte fragment once before lending its complete
/// extent to a discarded append. Other expression positions stay unchanged.
pub fn materialize_discarded_fragment(
    value: &mut AuthoredExpression,
    position: usize,
) -> Option<AuthoredStatement> {
    let AuthoredExpression::PackageCall {
        reference,
        arguments,
        ..
    } = value
    else {
        return None;
    };
    let [AuthoredExpression::Name(_), fragment] = arguments.as_mut_slice() else {
        return None;
    };
    if reference.qualified_interface != "stdlib.extend_from_slice"
        || !matches!(fragment, AuthoredExpression::ArrayLiteral { elements } if elements.len() == 3)
    {
        return None;
    }
    let name = format!("$frame_fragment_{position}");
    let view = full_local_byte_array_view(name.clone(), 3);
    Some(AuthoredStatement::Let {
        name,
        ty: BodyType::Array {
            element: Box::new(BodyType::Scalar(ScalarType::U8)),
            length: 3,
        },
        initializer: std::mem::replace(fragment, view),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canonical_ast::{parse_body_type_annotation, ScalarBody};
    use std::collections::BTreeMap;
    use syn::Lit;

    struct Fixture(BTreeMap<&'static str, (BodyType, bool)>);

    impl Fixture {
        fn new() -> Self {
            Self(BTreeMap::from([
                (
                    "output",
                    (parse_body_type_annotation("ByteVec").unwrap(), true),
                ),
                (
                    "frozen",
                    (parse_body_type_annotation("ByteVec").unwrap(), false),
                ),
                (
                    "source",
                    (parse_body_type_annotation("ByteSlice").unwrap(), false),
                ),
                (
                    "fragment",
                    (
                        BodyType::Array {
                            element: Box::new(BodyType::Scalar(ScalarType::U8)),
                            length: 3,
                        },
                        false,
                    ),
                ),
            ]))
        }
    }

    impl Context for Fixture {
        type Error = &'static str;

        fn binding_name(&self, path: &ExprPath) -> Result<String, Self::Error> {
            path.path
                .get_ident()
                .map(ToString::to_string)
                .ok_or("expected a binding")
        }

        fn binding(&self, name: &str) -> Option<(&BodyType, bool)> {
            self.0.get(name).map(|(ty, mutable)| (ty, *mutable))
        }

        fn expression(
            &mut self,
            value: &Expr,
        ) -> Result<(AuthoredExpression, BodyType), Self::Error> {
            let Expr::Lit(literal) = value else {
                return Err("expected a test literal");
            };
            let Lit::Byte(byte) = &literal.lit else {
                return Err("expected a test byte");
            };
            Ok((
                AuthoredExpression::Integer {
                    ty: ScalarType::U8,
                    value: byte.value().to_string(),
                },
                BodyType::Scalar(ScalarType::U8),
            ))
        }

        fn byte_array(&mut self, value: &ExprArray) -> Result<AuthoredExpression, Self::Error> {
            let elements = value
                .elems
                .iter()
                .map(|item| self.expression(item).map(|(value, _)| value))
                .collect::<Result<_, _>>()?;
            Ok(AuthoredExpression::ArrayLiteral { elements })
        }
    }

    fn requirement(name: &str, signature: &str, contract: &str) -> PackageCall {
        PackageCall {
            package_slot: "stdlib".into(),
            qualified_interface: name.into(),
            required_interface_hash: crate::semantic_identity::interface_hash(
                name, contract, signature,
            )
            .unwrap(),
            required_contract_hash: contract.into(),
            function_signature_hash: signature.into(),
        }
    }

    fn clone_requirement() -> PackageCall {
        requirement(
            "stdlib.to_vec",
            "e4cba34dc9aac60b92da6b8798ad5d8a28b66dd19335857acf4d2ed1a7d1147f",
            "77536620875eca013366ee649bb4c55271bd8163ed4702e774a018146adb940f",
        )
    }

    fn append_requirement() -> PackageCall {
        requirement(
            "stdlib.extend_from_slice",
            "1c868a1b9c782b1736a53640039707febbb1019c304390a71cac47c544fe0fb0",
            "c1a92bcb814947fea9a792e3da58c59f46d457ea22f7cb3419f28fca68a4a08c",
        )
    }

    fn lower(
        source: &str,
        reference: &PackageCall,
        comparison: bool,
    ) -> Result<(AuthoredExpression, BodyType), ProjectionError<&'static str>> {
        let call = syn::parse_str(source).unwrap();
        project(
            &call,
            reference,
            comparison,
            |value| value,
            |value| {
                let Expr::Lit(literal) = value else {
                    return None;
                };
                let Lit::ByteStr(bytes) = &literal.lit else {
                    return None;
                };
                Some(bytes.value())
            },
            &mut Fixture::new(),
        )
    }

    #[test]
    fn clone_uses_the_exact_shared_requirements_and_owned_result() {
        let reference = clone_requirement();
        let (body, result) = lower("stdlib::to_vec(source)", &reference, false).unwrap();
        let source_type = parse_body_type_annotation("ByteSlice").unwrap();
        let output_type = parse_body_type_annotation("ByteVec").unwrap();
        let expected = AuthoredExpression::PackageCall {
            reference: reference.clone(),
            signature: PackageCallSignature::Specialized {
                type_arguments: [ScalarType::U8],
                parameters: vec![source_type.clone()],
                argument_roles: vec![ArgumentRole::Shared],
                result: output_type.clone(),
            },
            arguments: vec![AuthoredExpression::Name("source".into())],
        };
        let arguments = [("source".into(), source_type)];
        let normalized =
            ScalarBody::normalize(&arguments, result, &[AuthoredStatement::Return(body)]).unwrap();
        let expected = ScalarBody::normalize(
            &arguments,
            output_type,
            &[AuthoredStatement::Return(expected)],
        )
        .unwrap();
        assert_eq!(
            normalized.body_hash().unwrap(),
            expected.body_hash().unwrap()
        );
    }

    #[test]
    fn fixed_array_arguments_preserve_the_complete_view_and_source_order() {
        let reference = append_requirement();
        let (body, ty) = lower(
            "stdlib::extend_from_slice(output, &fragment)",
            &reference,
            true,
        )
        .unwrap();
        assert_eq!(ty, BodyType::Unit);
        let AuthoredExpression::PackageCall { arguments, .. } = body else {
            panic!("append");
        };
        let bound = |value: &str| {
            Box::new(AuthoredExpression::Integer {
                ty: ScalarType::Usize,
                value: value.into(),
            })
        };
        assert_eq!(
            arguments,
            [
                AuthoredExpression::Name("output".into()),
                AuthoredExpression::RangeSlice {
                    base: Box::new(AuthoredExpression::Name("fragment".into())),
                    start: bound("0"),
                    end: Some(bound("3")),
                }
            ]
        );

        let (mut inline, _) = lower(
            "stdlib::extend_from_slice(output, &[b'a', b'b', b'c'])",
            &reference,
            true,
        )
        .unwrap();
        let local = materialize_discarded_fragment(&mut inline, 8).unwrap();
        let AuthoredStatement::Let {
            name, initializer, ..
        } = local
        else {
            panic!("fragment binding");
        };
        assert_eq!(name, "$frame_fragment_8");
        assert_eq!(
            initializer,
            AuthoredExpression::ArrayLiteral {
                elements: b"abc"
                    .iter()
                    .map(|byte| AuthoredExpression::Integer {
                        ty: ScalarType::U8,
                        value: byte.to_string()
                    })
                    .collect(),
            }
        );
        let AuthoredExpression::PackageCall { arguments, .. } = inline else {
            panic!("append");
        };
        assert_eq!(
            arguments[1],
            AuthoredExpression::RangeSlice {
                base: Box::new(AuthoredExpression::Name(name)),
                start: bound("0"),
                end: Some(bound("3")),
            }
        );
        let (mut old_inline, _) = lower(
            "stdlib::extend_from_slice(output, &[b'a', b'b', b'c', b'd', b'e'])",
            &reference,
            true,
        )
        .unwrap();
        assert!(materialize_discarded_fragment(&mut old_inline, 8).is_none());
    }

    #[test]
    fn rejects_changed_pin_mutability_or_argument_shape() {
        let append = append_requirement();
        let mut changed_pin = append.clone();
        changed_pin.function_signature_hash = "ff".repeat(32);
        assert!(matches!(
            lower(
                "stdlib::extend_from_slice(output, source)",
                &changed_pin,
                true
            ),
            Err(ProjectionError::Model(_))
        ));
        for source in [
            "stdlib::extend_from_slice(frozen, source)",
            "stdlib::extend_from_slice(output, &mut fragment)",
            "stdlib::extend_from_slice(output, &[b'a', b'b'])",
            "stdlib::extend_from_slice(output)",
        ] {
            assert!(matches!(
                lower(source, &append, true),
                Err(ProjectionError::Source { .. })
            ));
        }
        assert!(matches!(
            lower(
                "stdlib::extend_from_slice(output, &fragment)",
                &append,
                false
            ),
            Err(ProjectionError::Source { .. })
        ));
        assert!(lower("stdlib::to_vec(b\"\")", &clone_requirement(), false).is_ok());
    }
}
