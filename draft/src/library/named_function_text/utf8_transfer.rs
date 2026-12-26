//! Project an allocation's complete UTF-8 result from the named source.
use super::{compound, NamedFunctionText};
use crate::{
    canonical_ast::{
        utf8_transfer, AstEnvelope, Expression, MatchArm, Pattern, ScalarBody, Statement,
        AST_ENCODING_VERSION,
    },
    invalid, FunctionSignature, Result,
};
use std::collections::BTreeMap;
use syn::__private::ToTokens;
use syn::{Block, Expr, Ident, Pat, Stmt, Type};

impl NamedFunctionText {
    pub fn from_utf8_transfer(
        source: &str,
        signature: &FunctionSignature,
    ) -> Result<(Self, AstEnvelope)> {
        if !utf8_transfer::signature(signature) {
            return Err(invalid(
                "expected owned allocation and complete UTF-8 result signature",
            ));
        }
        let prototype = crate::function_signature_text(&signature.typed)?;
        let input =
            parameter(&prototype)?.ok_or_else(|| invalid("missing owned allocation input"))?;
        let body = AstEnvelope {
            encoding_version: AST_ENCODING_VERSION,
            body: project(&compound::parse(source)?, &input)?,
        };
        let text = Self::from_typed_compound(source, signature, &body)?
            .ok_or_else(|| invalid("UTF-8 transfer requires replayable named text"))?;
        Ok((text, body))
    }
}

pub(super) fn parameter(prototype: &str) -> Result<Option<Ident>> {
    let Some(input) = prototype
        .strip_prefix('(')
        .and_then(|prototype| prototype.strip_suffix(utf8_transfer::SOURCE_RESULT))
        .and_then(|prototype| prototype.strip_suffix(": Allocation<U8>) -> "))
    else {
        return Ok(None);
    };
    syn::parse_str(input)
        .map(Some)
        .map_err(|error| invalid(error.to_string()))
}

/// The formatter prints only these two allocation-transfer annotations.
/// Comparing parsed tokens permits layout changes without erasing names.
pub(super) fn result_annotation(ty: &Type) -> bool {
    let expected: Type = syn::parse_quote!(Result<Text, Allocation<U8>>);
    ty.to_token_stream().to_string() == expected.to_token_stream().to_string()
}

pub(super) fn project(block: &Block, input: &Ident) -> Result<ScalarBody> {
    let reject = || invalid("expected an affine UTF-8 transfer with both outcomes retained");
    let Some((output, locals)) = block.stmts.split_last() else {
        return Err(reject());
    };
    let mut bindings = BTreeMap::from([(input.to_string(), (0, false))]);
    let mut statements = Vec::with_capacity(block.stmts.len());
    for (id, stmt) in (1u32..).zip(locals) {
        let Stmt::Local(local) = stmt else {
            return Err(reject());
        };
        let init = local
            .init
            .as_ref()
            .filter(|init| init.diverge.is_none())
            .ok_or_else(reject)?;
        let (initializer, result) = expression(&init.expr, &bindings)?;
        let (pat, annotation) = match &local.pat {
            Pat::Type(typed) => (typed.pat.as_ref(), Some(typed.ty.as_ref())),
            pat => (pat, None),
        };
        let Pat::Ident(local) = pat else {
            return Err(reject());
        };
        if local.by_ref.is_some() || local.subpat.is_some() {
            return Err(reject());
        }
        let ty = if result {
            utf8_transfer::result_type()
        } else {
            utf8_transfer::owner_type()
        };
        if let Some(annotation) = annotation {
            let expected: Type = syn::parse_quote!(Allocation<U8>);
            if (result && !result_annotation(annotation))
                || (!result
                    && annotation.to_token_stream().to_string()
                        != expected.to_token_stream().to_string())
            {
                return Err(invalid(
                    "UTF-8 transfer binding annotation has the wrong type",
                ));
            }
        }
        if bindings
            .insert(local.ident.to_string(), (id, result))
            .is_some()
        {
            return Err(reject());
        }
        statements.push(Statement::Let {
            id,
            ty,
            initializer,
        });
    }
    let output = match output {
        Stmt::Expr(Expr::Return(output), _) => output.expr.as_deref().ok_or_else(reject)?,
        Stmt::Expr(output, None) => output,
        _ => return Err(reject()),
    };
    if let Expr::Match(branch) = output {
        let (scrutinee, _) = expression(&branch.expr, &bindings)?;
        let first_slot = u32::try_from(locals.len())
            .map_err(|_| reject())?
            .checked_add(1)
            .ok_or_else(reject)?;
        let arms = (first_slot..)
            .zip(&branch.arms)
            .map(|(id, arm)| {
                if arm.guard.is_some() {
                    return Err(reject());
                }
                let Pat::TupleStruct(pattern) = &arm.pat else {
                    return Err(reject());
                };
                let Some(Pat::Ident(name)) =
                    pattern.elems.first().filter(|_| pattern.elems.len() == 1)
                else {
                    return Err(reject());
                };
                let Expr::Call(result) = arm.body.as_ref() else {
                    return Err(reject());
                };
                let Some(Expr::Path(payload)) =
                    result.args.first().filter(|_| result.args.len() == 1)
                else {
                    return Err(reject());
                };
                let Expr::Path(constructor) = result.func.as_ref() else {
                    return Err(reject());
                };
                if name.by_ref.is_some()
                    || name.subpat.is_some()
                    || !payload.path.is_ident(&name.ident)
                {
                    return Err(reject());
                }
                let binding = Box::new(Pattern::Binding { id });
                let operand = Box::new(Expression::Binding { id });
                let (pattern, value) =
                    if pattern.path.is_ident("Ok") && constructor.path.is_ident("Ok") {
                        (Pattern::Ok { payload: binding }, Expression::Ok { operand })
                    } else if pattern.path.is_ident("Err") && constructor.path.is_ident("Err") {
                        (
                            Pattern::Err { payload: binding },
                            Expression::Err { operand },
                        )
                    } else {
                        return Err(reject());
                    };
                Ok(MatchArm {
                    pattern,
                    statements: vec![Statement::Return { value }],
                })
            })
            .collect::<Result<Vec<_>>>()?;
        statements.push(Statement::Match {
            scrutinee,
            arms,
            temporary: None,
        });
    } else {
        let (value, _) = expression(output, &bindings)?;
        statements.push(Statement::Return { value });
    }
    let body = ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: vec![utf8_transfer::owner_type()],
        result: utf8_transfer::result_type(),
        statements,
    };
    body.validate()?;
    Ok(body)
}

fn expression(expr: &Expr, bindings: &BTreeMap<String, (u32, bool)>) -> Result<(Expression, bool)> {
    let reject =
        || invalid("UTF-8 transfer requires an owned binding or one allocation::into_utf8 call");
    match expr {
        Expr::Path(path) if path.qself.is_none() => {
            let ident = path.path.get_ident().ok_or_else(reject)?;
            let (id, result) = bindings
                .get(&ident.to_string())
                .copied()
                .ok_or_else(reject)?;
            Ok((Expression::Binding { id }, result))
        }
        Expr::Call(call) => {
            let Expr::Path(path) = call.func.as_ref() else {
                return Err(reject());
            };
            let Some(owner) = call.args.first().filter(|_| call.args.len() == 1) else {
                return Err(reject());
            };
            if path.qself.is_some()
                || path.path.to_token_stream().to_string() != "allocation :: into_utf8"
                || !matches!(owner, Expr::Path(_))
            {
                return Err(reject());
            }
            let (owner, result) = expression(owner, bindings)?;
            if result {
                return Err(reject());
            }
            Ok((
                Expression::IntoUtf8 {
                    owner: Box::new(owner),
                },
                true,
            ))
        }
        _ => Err(reject()),
    }
}
