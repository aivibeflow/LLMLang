//! Replay the renderer with an affine output allocated by its caller.
use super::{qualified_call, read, SizeSpelling};
use crate::canonical_ast::{
    utf8_transfer::owner_type, AstEnvelope, AuthoredExpression as E, AuthoredStatement as S,
    BodyType, CheckedArithmetic, Comparison, PackageCall, PackageCallSignature, ScalarBody,
    ScalarType, AST_ENCODING_VERSION,
};
use crate::{invalid, Result};
use quote::ToTokens;
use syn::{
    parse_quote,
    visit_mut::{self, VisitMut},
    Block, Expr, Local, Pat, Stmt,
};

pub const SIGNATURE: &str = r#"(input: ByteSlice, helper: Bool, callee_arity: U8, output: Allocation<U8>) -> {"result":["Allocation<U8>","U8"]}"#;
pub const REFERENCE_BODY_HASH: &str = "18400befa664def4887f32158bb9fa020392c85ce1a53b5d4faf75ee945cc291";
pub const MAX_ADDITIONAL: u64 = 164_931;
pub const INVALID_FRAME: u8 = 1;
pub const INSUFFICIENT_CAPACITY: u8 = 2;

fn tokens(value: &impl ToTokens) -> String {
    value.to_token_stream().to_string()
}

fn preflight() -> Stmt {
    let bound = syn::LitInt::new(&MAX_ADDITIONAL.to_string(), proc_macro2::Span::call_site());
    parse_quote!(if allocation::capacity(&output) - allocation::len(&output) < #bound { return Err(2_u8); })
}

fn checked_append(source: &Expr) -> Stmt {
    parse_quote!(if !stdlib::append_bytes(&mut output, #source) { return Err(2_u8); })
}

fn appended(statement: &Stmt) -> Option<&Expr> {
    let Stmt::Expr(Expr::If(branch), None) = statement else {
        return None;
    };
    let Expr::Unary(condition) = branch.cond.as_ref() else {
        return None;
    };
    let Expr::Call(call) = condition.expr.as_ref() else {
        return None;
    };
    let source = call.args.iter().nth(1)?;
    (tokens(statement) == tokens(&checked_append(source))).then_some(source)
}

/// Recover the old control and byte expressions from the actual named body.
/// Only the initial capacity check, output writes and exits are translated.
pub fn reference_source(syntax: &Block) -> Result<Block> {
    let mut original = syntax.clone();
    let reject = || {
        invalid(
            "expected the reserved renderer capacity check, bounded writes and consuming result",
        )
    };
    if original
        .stmts
        .first()
        .is_none_or(|first| tokens(first) != tokens(&preflight()))
    {
        return Err(reject());
    }
    original.stmts.remove(0);
    let result = Stmt::Expr(parse_quote!(Ok(output)), None);
    let last = original.stmts.last_mut().ok_or_else(reject)?;
    if tokens(last) != tokens(&result) {
        return Err(reject());
    }
    *last = Stmt::Expr(parse_quote!(output), None);
    let first = original
        .stmts
        .iter_mut()
        .find(|stmt| appended(stmt).is_some())
        .ok_or_else(reject)?;
    let header = appended(first).expect("matched bounded header write");
    *first = parse_quote!(let mut output: Vec<u8> = stdlib::to_vec(#header););
    struct Restore;
    impl VisitMut for Restore {
        fn visit_stmt_mut(&mut self, statement: &mut Stmt) {
            if let Some(source) = appended(statement) {
                *statement = parse_quote!(stdlib::extend_from_slice(output, #source););
            } else {
                visit_mut::visit_stmt_mut(self, statement);
            }
        }
        fn visit_expr_mut(&mut self, expression: &mut Expr) {
            let invalid: Expr = parse_quote!(return Err(1_u8));
            if tokens(expression) == tokens(&invalid) {
                *expression = parse_quote!(return stdlib::to_vec(b""));
            } else {
                visit_mut::visit_expr_mut(self, expression);
            }
        }
    }
    Restore.visit_block_mut(&mut original);
    // Rebuild the closed source form. This excludes any old allocating
    // call or surplus preflight or failure form in the submitted source.
    if tokens(&candidate_source(&original)?) != tokens(syntax) {
        return Err(reject());
    }
    Ok(original)
}

/// Restate the exact legacy writes in the reserved source form.
pub fn candidate_source(reference: &Block) -> Result<Block> {
    let mut syntax = reference.clone();
    let reject = || invalid("expected one output clone and one consuming renderer tail");
    let tail = syntax.stmts.last_mut().ok_or_else(reject)?;
    let expected = Stmt::Expr(parse_quote!(output), None);
    if tokens(tail) != tokens(&expected) {
        return Err(reject());
    }
    *tail = Stmt::Expr(parse_quote!(Ok(output)), None);
    let mut headers = syntax.stmts.iter().enumerate().filter_map(|(index, stmt)| {
        let Stmt::Local(Local {
            pat: Pat::Type(ty),
            init: Some(init),
            ..
        }) = stmt
        else {
            return None;
        };
        let Pat::Ident(owner) = ty.pat.as_ref() else {
            return None;
        };
        (owner.ident == "output").then_some((index, init.expr.as_ref()))
    });
    let (index, value) = headers.next().ok_or_else(reject)?;
    let Expr::Call(call) = value else {
        return Err(reject());
    };
    let source = call.args.first().ok_or_else(reject)?;
    let expected: Stmt = parse_quote!(let mut output: Vec<u8> = stdlib::to_vec(#source););
    if tokens(&syntax.stmts[index]) != tokens(&expected) || headers.next().is_some() {
        return Err(reject());
    }
    syntax.stmts[index] = checked_append(source);
    struct Rewrite;
    impl VisitMut for Rewrite {
        fn visit_stmt_mut(&mut self, statement: &mut Stmt) {
            if let Stmt::Expr(Expr::Call(call), Some(_)) = &*statement {
                if qualified_call(call).is_ok_and(|name| name == "stdlib.extend_from_slice") {
                    if let Some(source) = call.args.iter().nth(1) {
                        let expected: Stmt =
                            parse_quote!(stdlib::extend_from_slice(output, #source););
                        if tokens(statement) == tokens(&expected) {
                            *statement = checked_append(source);
                            return;
                        }
                    }
                }
            }
            visit_mut::visit_stmt_mut(self, statement);
        }
        fn visit_expr_mut(&mut self, expression: &mut Expr) {
            let invalid: Expr = parse_quote!(return stdlib::to_vec(b""));
            if tokens(expression) == tokens(&invalid) {
                *expression = parse_quote!(return Err(1_u8));
            } else {
                visit_mut::visit_expr_mut(self, expression);
            }
        }
    }
    Rewrite.visit_block_mut(&mut syntax);
    syntax.stmts.insert(0, preflight());
    Ok(syntax)
}

fn output() -> Box<E> {
    Box::new(E::Name("output".into()))
}

fn integer(ty: ScalarType, value: u64) -> Box<E> {
    Box::new(E::Integer {
        ty,
        value: value.to_string(),
    })
}

fn error(code: u8) -> S {
    S::Return(E::Err {
        operand: integer(ScalarType::U8, code.into()),
    })
}

fn on_failure(condition: E) -> S {
    S::If {
        condition,
        then_branch: vec![error(INSUFFICIENT_CAPACITY)],
        else_branch: vec![],
    }
}

fn check_and_write(source: E, requirement: &PackageCall, signature: &PackageCallSignature) -> S {
    on_failure(E::LogicalNot {
        operand: Box::new(E::PackageCall {
            reference: requirement.clone(),
            signature: signature.clone(),
            arguments: vec![*output(), source],
        }),
    })
}

fn rewrite_value(
    value: &mut E,
    requirement: &PackageCall,
    signature: &PackageCallSignature,
) -> Result<()> {
    match value {
        E::ValueMatch { arms, .. } => {
            for arm in arms {
                arm.statements =
                    reserved_body(std::mem::take(&mut arm.statements), requirement, signature)?;
                rewrite_value(&mut arm.value, requirement, signature)?;
            }
        }
        E::ValueIf {
            then_statements,
            then_value,
            else_statements,
            else_value,
            ..
        } => {
            *then_statements =
                reserved_body(std::mem::take(then_statements), requirement, signature)?;
            *else_statements =
                reserved_body(std::mem::take(else_statements), requirement, signature)?;
            rewrite_value(then_value, requirement, signature)?;
            rewrite_value(else_value, requirement, signature)?;
        }
        _ => {}
    }
    Ok(())
}

fn reserved_body(
    statements: Vec<S>,
    requirement: &PackageCall,
    signature: &PackageCallSignature,
) -> Result<Vec<S>> {
    statements
        .into_iter()
        .map(|statement| {
            Ok(match statement {
                S::Let {
                    name,
                    initializer:
                        E::PackageCall {
                            reference,
                            arguments,
                            ..
                        },
                    ..
                } if name == "output" && reference.qualified_interface == "stdlib.to_vec" => {
                    let [source] = arguments
                        .try_into()
                        .map_err(|_| invalid("wrong renderer header operands"))?;
                    check_and_write(source, requirement, signature)
                }
                S::Let {
                    name,
                    ty,
                    mut initializer,
                } => {
                    rewrite_value(&mut initializer, requirement, signature)?;
                    S::Let {
                        name,
                        ty,
                        initializer,
                    }
                }
                S::Discard(E::PackageCall {
                    reference,
                    arguments,
                    ..
                }) if reference.qualified_interface == "stdlib.extend_from_slice" => {
                    let [E::Name(name), source] = <[E; 2]>::try_from(arguments)
                        .map_err(|_| invalid("wrong reserved renderer append operands"))?
                    else {
                        return Err(invalid("wrong reserved renderer output owner"));
                    };
                    if name != "output" {
                        return Err(invalid("wrong reserved renderer output owner"));
                    }
                    check_and_write(source, requirement, signature)
                }
                S::Return(E::Name(name)) if name == "output" => {
                    S::Return(E::Ok { operand: output() })
                }
                S::Return(E::PackageCall {
                    reference,
                    arguments,
                    ..
                }) if reference.qualified_interface == "stdlib.to_vec"
                    && matches!(arguments.as_slice(), [E::ByteString(bytes)] if bytes.is_empty()) =>
                {
                    error(INVALID_FRAME)
                }
                S::Return(_) | S::Discard(_) => {
                    return Err(invalid("unrecognized reserved renderer exit or write"))
                }
                S::If {
                    condition,
                    then_branch,
                    else_branch,
                } => S::If {
                    condition,
                    then_branch: reserved_body(then_branch, requirement, signature)?,
                    else_branch: reserved_body(else_branch, requirement, signature)?,
                },
                S::Match {
                    scrutinee,
                    mut arms,
                } => {
                    for arm in &mut arms {
                        arm.statements = reserved_body(
                            std::mem::take(&mut arm.statements),
                            requirement,
                            signature,
                        )?;
                    }
                    S::Match { scrutinee, arms }
                }
                S::While { condition, body } => S::While {
                    condition,
                    body: reserved_body(body, requirement, signature)?,
                },
                S::Block(body) => S::Block(reserved_body(body, requirement, signature)?),
                other => other,
            })
        })
        .collect()
}

pub fn project(
    syntax: &Block,
    [clone, append, bounded]: &[PackageCall; 3],
) -> Result<(AstEnvelope, AstEnvelope)> {
    PackageCallSignature::byte_vector(clone)?;
    PackageCallSignature::byte_vector(append)?;
    let signature = PackageCallSignature::bounded_byte_append(bounded)?;
    let source = reference_source(syntax)?;
    let (params, old_result, statements) = read(&source, clone, append, SizeSpelling::Active)?;
    let reference = ScalarBody::normalize(&params, old_result, &statements)?;
    let mut params = params.to_vec();
    params.push(("output".into(), owner_type()));
    let mut body = reserved_body(statements, bounded, &signature)?;
    body.insert(
        0,
        on_failure(E::Compare {
            operator: Comparison::Less,
            left: Box::new(E::CheckedArithmetic {
                operator: CheckedArithmetic::Subtract,
                left: Box::new(E::Capacity { owner: output() }),
                right: Box::new(E::Len { owner: output() }),
            }),
            right: integer(ScalarType::Usize, MAX_ADDITIONAL),
        }),
    );
    let result = BodyType::Result(
        Box::new(owner_type()),
        Box::new(BodyType::Scalar(ScalarType::U8)),
    );
    let reserved = ScalarBody::normalize(&params, result, &body)?;
    let envelope = |body| AstEnvelope {
        encoding_version: AST_ENCODING_VERSION,
        body,
    };
    Ok((envelope(reserved), envelope(reference)))
}
