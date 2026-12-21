//! Named fallible reservation of one exclusively owned byte allocation.
use super::{compound, NamedFunctionText};
use crate::{
    canonical_ast::{
        utf8_transfer::owner_type, AstEnvelope, AuthoredExpression as E, AuthoredMatchArm,
        AuthoredPattern as P, AuthoredStatement as S, BodyType, ScalarBody, ScalarType,
        AST_ENCODING_VERSION,
    },
    invalid, FunctionSignature, Result,
};
use quote::ToTokens;
use serde_json::json;
use syn::{parse_quote, Block, Expr, Ident, Pat, Stmt, Type};

pub fn signature(declaration: &FunctionSignature) -> bool {
    let typed = &declaration.typed;
    typed["result"] == json!({"result": ["Allocation<U8>", "U8"]})
        && typed["parameters"].as_array().is_some_and(|parameters| {
            matches!(parameters.as_slice(), [capacity, failure]
                if capacity["type"] == "USize" && failure["type"] == "U8")
        })
        && ["type_parameters", "callable_kind", "safety"]
            .into_iter()
            .all(|key| typed.get(key).is_none())
}

pub(super) fn parameters(prototype: &str) -> Option<(&str, &str)> {
    prototype
        .strip_prefix('(')?
        .strip_suffix(r#": U8) -> {"result":["Allocation<U8>","U8"]}"#)?
        .split_once(": USize, ")
}

pub(super) fn option_annotation(ty: &Type) -> bool {
    let expected: Type = parse_quote!(Option<Allocation<U8>>);
    ty.to_token_stream().to_string() == expected.to_token_stream().to_string()
}

pub(super) fn project(block: &Block, capacity: &Ident, failure: &Ident) -> Result<ScalarBody> {
    let reject =
        || invalid("expected fallible byte reservation with an owned success and explicit error");
    let [Stmt::Local(local), Stmt::Expr(Expr::Match(branch), None)] = block.stmts.as_slice() else {
        return Err(reject());
    };
    let (Pat::Type(binding), [success, _]) = (&local.pat, branch.arms.as_slice()) else {
        return Err(reject());
    };
    let (Pat::Ident(reservation), Pat::TupleStruct(success)) = (binding.pat.as_ref(), &success.pat)
    else {
        return Err(reject());
    };
    let Some(Pat::Ident(owner)) = success.elems.first() else {
        return Err(reject());
    };
    let (reservation, owner) = (&reservation.ident, &owner.ident);
    let expected: Block = parse_quote!({
        let #reservation: Option<Allocation<U8>> = allocation::try_values(#capacity);
        match #reservation { Some(#owner) => Ok(#owner), None => Err(#failure) }
    });
    let names = [capacity, failure, reservation, owner];
    if names.iter().enumerate().any(|(index, name)| {
        names[..index].contains(name)
            || name.to_string().starts_with("r#")
            || matches!(name.to_string().as_str(), "Some" | "None" | "Ok" | "Err")
    }) || compound::render(block)? != compound::render(&expected)?
    {
        return Err(reject());
    }

    let byte = BodyType::Scalar(ScalarType::U8);
    let size = BodyType::Scalar(ScalarType::Usize);
    let name = |identifier: &Ident| Box::new(E::Name(identifier.to_string()));
    let arm = |pattern, result| AuthoredMatchArm {
        pattern,
        guard: None,
        statements: vec![S::Return(result)],
    };
    ScalarBody::normalize(
        &[
            (capacity.to_string(), size),
            (failure.to_string(), byte.clone()),
        ],
        BodyType::Result(Box::new(owner_type()), Box::new(byte)),
        &[
            S::Let {
                name: reservation.to_string(),
                ty: BodyType::Option(Box::new(owner_type())),
                initializer: E::TryValues {
                    capacity: name(capacity),
                },
            },
            S::Match {
                scrutinee: *name(reservation),
                arms: vec![
                    arm(
                        P::Some(Box::new(P::Binding(owner.to_string()))),
                        E::Ok {
                            operand: name(owner),
                        },
                    ),
                    arm(
                        P::None,
                        E::Err {
                            operand: name(failure),
                        },
                    ),
                ],
            },
        ],
    )
}

impl NamedFunctionText {
    pub fn from_byte_reservation(
        source: &str,
        declaration: &FunctionSignature,
    ) -> Result<(Self, AstEnvelope)> {
        if source.len() > 4096 || !signature(declaration) {
            return Err(invalid(
                "expected exact fallible byte reservation signature and bounded source",
            ));
        }
        let prototype = crate::function_signature_text(&declaration.typed)?;
        let (capacity, failure) =
            parameters(&prototype).ok_or_else(|| invalid("invalid byte reservation signature"))?;
        let capacity = syn::parse_str(capacity).map_err(|error| invalid(error.to_string()))?;
        let failure = syn::parse_str(failure).map_err(|error| invalid(error.to_string()))?;
        let ast = AstEnvelope {
            encoding_version: AST_ENCODING_VERSION,
            body: project(&compound::parse(source)?, &capacity, &failure)?,
        };
        let text = Self::from_typed_compound(source, declaration, &ast)?
            .ok_or_else(|| invalid("fallible byte reservation requires replayable named text"))?;
        Ok((text, ast))
    }
}
