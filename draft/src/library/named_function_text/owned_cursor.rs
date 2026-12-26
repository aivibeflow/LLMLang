//! Closed, monomorphic byte-owner exits. The only pull body moves an
//! allocation into the closure and removes exactly one initialized byte.
use super::{compound, NamedFunctionText};
use crate::{
    canonical_ast::{
        AstEnvelope, AuthoredCapture, AuthoredExpression as E, AuthoredStatement as S, BodyType,
        CaptureMode, OwnerBorrow, OwnerKind, ScalarBody, ScalarType, AST_ENCODING_VERSION,
    },
    invalid, FunctionSignature, Result,
};
use quote::ToTokens;
use syn::{parse_quote, Block, Ident, Pat, Stmt};

mod exits;

pub enum Operation {
    Choose,
    Transfer,
    Pop,
    ForwardAllocation,
    ForwardVector,
    ForwardArray(Vec<u8>),
    Reverse,
}

pub(super) enum Context {
    Choose([Ident; 3]),
    Transfer([Ident; 4]),
    Array,
    Owner(Ident, Owner),
}

pub(super) enum Owner {
    Pop,
    Allocation,
    Vector,
}

pub(super) fn context(signature: &str) -> Option<Context> {
    if signature == "() -> Iterator<U8>" {
        return Some(Context::Array);
    }
    if let Some(kind) = exits::context(signature) {
        return Some(kind);
    }
    let (name, tail) = signature.strip_prefix('(')?.split_once(": ")?;
    let kind = match tail {
        "\"&mut Allocation<U8>\") -> Option<U8>" => Owner::Pop,
        "Allocation<U8>) -> Iterator<U8>" => Owner::Allocation,
        "ByteVec) -> Iterator<U8>" => Owner::Vector,
        _ => return None,
    };
    Some(Context::Owner(syn::parse_str(name).ok()?, kind))
}

pub fn signature(declaration: &FunctionSignature) -> bool {
    (declaration.typed["result"].get("result").is_some()
        || matches!(
            declaration.typed["result"].as_str(),
            Some("Iterator<U8>" | "Option<U8>")
        ))
        && ["type_parameters", "callable_kind", "safety"]
            .iter()
            .all(|key| declaration.typed.get(*key).is_none())
        && crate::function_signature_text(&declaration.typed).is_ok_and(|s| context(&s).is_some())
}

pub(super) fn project(block: &Block, context: &Context) -> Result<(ScalarBody, Operation)> {
    let reject = || invalid("expected exact exclusive allocation pop or consuming byte iterator");
    let (input, kind) = match context {
        Context::Owner(input, kind) => (input, kind),
        Context::Array => return project_array(block),
        Context::Choose(args) => return exits::choose(block, args),
        Context::Transfer(args) => return exits::transfer(block, args),
    };
    if input.to_string().starts_with("r#") {
        return Err(reject());
    }
    let byte = || Box::new(BodyType::Scalar(ScalarType::U8));
    let option = BodyType::Option(byte());
    let iterator = BodyType::Iterator {
        element: byte(),
        role: None,
    };
    let owner = BodyType::Owner {
        element: byte(),
        kind: if matches!(kind, Owner::Vector) {
            OwnerKind::Vector
        } else {
            OwnerKind::Allocation
        },
        borrow: if matches!(kind, Owner::Pop) {
            OwnerBorrow::Exclusive
        } else {
            OwnerBorrow::Owned
        },
    };
    let name = |id: &Ident| Box::new(E::Name(id.to_string()));
    let (expected, result, statements, op): (Block, _, _, _) = match (kind, block.stmts.as_slice())
    {
        (Owner::Pop, _) => (
            parse_quote!({ allocation::pop(#input) }),
            option,
            vec![S::Return(E::Pop { owner: name(input) })],
            Operation::Pop,
        ),
        (Owner::Allocation, [Stmt::Local(local), _]) => {
            let Pat::Type(typed) = &local.pat else {
                return Err(reject());
            };
            let Pat::Ident(binding) = typed.pat.as_ref() else {
                return Err(reject());
            };
            let state = &binding.ident;
            if state == input || state.to_string().starts_with("r#") {
                return Err(reject());
            }
            (
                parse_quote!({
                    let mut #state: Allocation<U8> = #input;
                    iterator::from_fn(move || -> Option<U8> { allocation::pop(&mut #state) })
                }),
                iterator,
                vec![
                    S::Let {
                        name: state.to_string(),
                        ty: owner.clone(),
                        initializer: *name(input),
                    },
                    S::Return(reverse(state, option)),
                ],
                Operation::Reverse,
            )
        }
        _ => (
            parse_quote!({ iterator::into_iter(#input) }),
            iterator,
            vec![S::Return(E::IntoIter {
                operand: name(input),
            })],
            if matches!(kind, Owner::Vector) {
                Operation::ForwardVector
            } else {
                Operation::ForwardAllocation
            },
        ),
    };
    if block.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(reject());
    }
    Ok((
        ScalarBody::normalize(&[(input.to_string(), owner)], result, &statements)?,
        op,
    ))
}

fn reverse(state: &Ident, option: BodyType) -> E {
    let name = |id: &Ident| Box::new(E::Name(id.to_string()));
    let pull = E::Closure {
        captures: vec![AuthoredCapture {
            name: state.to_string(),
            mode: CaptureMode::Owned,
        }],
        parameters: vec![],
        result: option,
        statements: vec![S::Return(E::Pop { owner: name(state) })],
    };
    E::FromFn {
        pull: Box::new(pull),
    }
}

fn project_array(block: &Block) -> Result<(ScalarBody, Operation)> {
    let reject =
        || invalid("expected an explicitly sized owned byte array and one consuming return");
    let [Stmt::Local(local), _] = block.stmts.as_slice() else {
        return Err(reject());
    };
    let Pat::Type(typed) = &local.pat else {
        return Err(reject());
    };
    let Pat::Ident(binding) = typed.pat.as_ref() else {
        return Err(reject());
    };
    let id = &binding.ident;
    let syn::Expr::Array(array) = local.init.as_ref().ok_or_else(reject)?.expr.as_ref() else {
        return Err(reject());
    };
    let bytes = array
        .elems
        .iter()
        .map(|element| {
            let syn::Expr::Lit(syn::ExprLit {
                lit: syn::Lit::Int(value),
                ..
            }) = element
            else {
                return Err(reject());
            };
            value.base10_parse::<u8>().map_err(|_| reject())
        })
        .collect::<Result<Vec<_>>>()?;
    if bytes.is_empty() || id.to_string().starts_with("r#") {
        return Err(reject());
    }
    let length = proc_macro2::Literal::usize_unsuffixed(bytes.len());
    let expected: Block = parse_quote!({
        let #id: [U8; #length] = [#(#bytes),*];
        iterator::into_iter(#id)
    });
    if block.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(reject());
    }
    let byte = || Box::new(BodyType::Scalar(ScalarType::U8));
    let statements = [
        S::Let {
            name: id.to_string(),
            ty: BodyType::Array {
                element: byte(),
                length: bytes.len() as u64,
            },
            initializer: E::ArrayLiteral {
                elements: bytes
                    .iter()
                    .map(|v| E::Integer {
                        ty: ScalarType::U8,
                        value: v.to_string(),
                    })
                    .collect(),
            },
        },
        S::Return(E::IntoIter {
            operand: Box::new(E::Name(id.to_string())),
        }),
    ];
    let body = ScalarBody::normalize(
        &[],
        BodyType::Iterator {
            element: byte(),
            role: None,
        },
        &statements,
    )?;
    Ok((body, Operation::ForwardArray(bytes)))
}

pub fn author(
    source: &str,
    declaration: &FunctionSignature,
) -> Result<(NamedFunctionText, AstEnvelope, Operation)> {
    if source.len() > 4096 || !signature(declaration) {
        return Err(invalid("invalid byte cursor signature or source length"));
    }
    let kind = context(&crate::function_signature_text(&declaration.typed)?)
        .ok_or_else(|| invalid("invalid byte cursor parameter"))?;
    let (body, op) = project(&compound::parse(source)?, &kind)?;
    let ast = AstEnvelope {
        encoding_version: AST_ENCODING_VERSION,
        body,
    };
    let text = NamedFunctionText::from_typed_compound(source, declaration, &ast)?
        .ok_or_else(|| invalid("byte cursor requires replayable named text"))?;
    Ok((text, ast, op))
}
