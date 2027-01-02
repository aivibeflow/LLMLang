//! Replay the renderer with an affine output allocated by its caller.
use super::read;
use crate::canonical_ast::{
    utf8_transfer::owner_type, AstEnvelope, AuthoredExpression as E, AuthoredStatement as S,
    BodyType, ByteVectorOperation, CheckedArithmetic, Comparison, PackageCall, PackageCallSignature, ScalarBody,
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
pub const MAX_ADDITIONAL: u64 = 164_931;
pub const INVALID_FRAME: u8 = 1;
pub const INSUFFICIENT_CAPACITY: u8 = 2;

/// Keep the historical guarded program exact while permitting a different
/// publication to supply the same two operations. This digest is only a
/// comparison predicate. Records and proof receipts retain the real BodyHash.
pub fn check_reference(body: &ScalarBody) -> Result<()> {
    use sha2::{Digest, Sha256};
    use serde_json::Value;

    fn normalize(value: &mut Value, roles: &mut [Option<PackageCall>; 2]) -> Result<()> {
        if value.get("kind").and_then(Value::as_str) == Some("package_call") {
            let call: PackageCall = serde_json::from_value(value["reference"].take())?;
            let index = match ByteVectorOperation::resolve(&call)? {
                ByteVectorOperation::Clone => 0,
                ByteVectorOperation::Extend => 1,
                ByteVectorOperation::Push => return Err(invalid("unexpected renderer push")),
            };
            if roles[index].as_ref().is_some_and(|previous| previous != &call) {
                return Err(invalid("renderer changed provider within one operation"));
            }
            value["reference"] = serde_json::json!({
                "required_contract_hash": call.required_contract_hash,
                "function_signature_hash": call.function_signature_hash,
            });
            roles[index] = Some(call);
        }
        match value {
            Value::Object(fields) => for child in fields.values_mut() { normalize(child, roles)?; },
            Value::Array(items) => for item in items { normalize(item, roles)?; },
            _ => {}
        }
        Ok(())
    }

    // The historical body and its original pin are confined to the regression test.
    const SHAPE: &str = "";
    body.validate()?;
    let mut tree = serde_json::to_value(body)?;
    let mut roles = [None, None];
    normalize(&mut tree, &mut roles)?;
    let [Some(copy), Some(extend)] = roles else {
        return Err(invalid("renderer requires clone and extend"));
    };
    let mut digest = Sha256::new();
    digest.update(b"llmlang-renderer-shape/v1\0");
    digest.update(serde_json::to_vec(&tree)?);
    if copy.package_slot != extend.package_slot || format!("{:x}", digest.finalize()) != SHAPE {
        return Err(invalid("wrong guarded renderer control flow, operands or contracts"));
    }
    Ok(())
}

fn tokens(value: &impl ToTokens) -> String {
    value.to_token_stream().to_string()
}

fn preflight() -> Stmt {
    let bound = syn::LitInt::new(&MAX_ADDITIONAL.to_string(), proc_macro2::Span::call_site());
    parse_quote!(if allocation::capacity(&output) - allocation::len(&output) < #bound { return Err(2_u8); })
}

struct Paths {
    copy: syn::Path,
    extend: syn::Path,
    bounded: syn::Path,
}

impl Paths {
    fn checked([copy, extend, bounded]: &[PackageCall; 3]) -> Result<Self> {
        if !ByteVectorOperation::pair(copy, extend) {
            return Err(invalid("reserved renderer requires clone followed by extend"));
        }
        PackageCallSignature::bounded_byte_append(bounded)?;
        let path = |call: &PackageCall| {
            syn::parse_str(&call.qualified_interface.replace('.', "::"))
                .map_err(|_| invalid("invalid renderer path"))
        };
        Ok(Self { copy: path(copy)?, extend: path(extend)?, bounded: path(bounded)? })
    }
}

fn checked_append(source: &Expr, bounded: &syn::Path) -> Stmt {
    parse_quote!(if !#bounded(&mut output, #source) { return Err(2_u8); })
}

fn appended<'a>(statement: &'a Stmt, bounded: &syn::Path) -> Option<&'a Expr> {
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
    (tokens(statement) == tokens(&checked_append(source, bounded))).then_some(source)
}

/// Recover the old control and byte expressions from the actual named body.
/// Only the initial capacity check, output writes and exits are translated.
fn reference_source(syntax: &Block, paths: &Paths) -> Result<Block> {
    let copy = &paths.copy;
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
        .find(|stmt| appended(stmt, &paths.bounded).is_some())
        .ok_or_else(reject)?;
    let header = appended(first, &paths.bounded).expect("matched bounded header write");
    *first = parse_quote!(let mut output: Vec<u8> = #copy(#header););
    struct Restore<'a>(&'a Paths);
    impl VisitMut for Restore<'_> {
        fn visit_stmt_mut(&mut self, statement: &mut Stmt) {
            if let Some(source) = appended(statement, &self.0.bounded) {
                let extend = &self.0.extend;
                *statement = parse_quote!(#extend(output, #source););
            } else {
                visit_mut::visit_stmt_mut(self, statement);
            }
        }
        fn visit_expr_mut(&mut self, expression: &mut Expr) {
            let invalid: Expr = parse_quote!(return Err(1_u8));
            if tokens(expression) == tokens(&invalid) {
                let copy = &self.0.copy;
                *expression = parse_quote!(return #copy(b""));
            } else {
                visit_mut::visit_expr_mut(self, expression);
            }
        }
    }
    Restore(paths).visit_block_mut(&mut original);
    // Rebuild the closed source form. This excludes any old allocating
    // call or surplus preflight or failure form in the submitted source.
    if tokens(&rewrite(&original, paths)?) != tokens(syntax) {
        return Err(reject());
    }
    Ok(original)
}

/// Restate the exact legacy writes in the reserved source form.
pub fn candidate_source(reference: &Block, requirements: &[PackageCall; 3]) -> Result<Block> {
    rewrite(reference, &Paths::checked(requirements)?)
}

fn rewrite(reference: &Block, paths: &Paths) -> Result<Block> {
    let copy = &paths.copy;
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
    let expected: Stmt = parse_quote!(let mut output: Vec<u8> = #copy(#source););
    if tokens(&syntax.stmts[index]) != tokens(&expected) || headers.next().is_some() {
        return Err(reject());
    }
    syntax.stmts[index] = checked_append(source, &paths.bounded);
    struct Rewrite<'a>(&'a Paths);
    impl VisitMut for Rewrite<'_> {
        fn visit_stmt_mut(&mut self, statement: &mut Stmt) {
            if let Stmt::Expr(Expr::Call(call), Some(_)) = &*statement {
                let extend = &self.0.extend;
                if tokens(&call.func) == tokens(extend) {
                    if let Some(source) = call.args.iter().nth(1) {
                        let expected: Stmt =
                            parse_quote!(#extend(output, #source););
                        if tokens(statement) == tokens(&expected) {
                            *statement = checked_append(source, &self.0.bounded);
                            return;
                        }
                    }
                }
            }
            visit_mut::visit_stmt_mut(self, statement);
        }
        fn visit_expr_mut(&mut self, expression: &mut Expr) {
            let copy = &self.0.copy;
            let invalid: Expr = parse_quote!(return #copy(b""));
            if tokens(expression) == tokens(&invalid) {
                *expression = parse_quote!(return Err(1_u8));
            } else {
                visit_mut::visit_expr_mut(self, expression);
            }
        }
    }
    Rewrite(paths).visit_block_mut(&mut syntax);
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
                } if name == "output" && ByteVectorOperation::resolve(&reference).ok() == Some(ByteVectorOperation::Clone) => {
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
                }) if ByteVectorOperation::resolve(&reference).ok() == Some(ByteVectorOperation::Extend) => {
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
                }) if ByteVectorOperation::resolve(&reference).ok() == Some(ByteVectorOperation::Clone)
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
    requirements: &[PackageCall; 3],
) -> Result<(AstEnvelope, AstEnvelope)> {
    let [clone, append, bounded] = requirements;
    let signature = PackageCallSignature::bounded_byte_append(bounded)?;
    let source = reference_source(syntax, &Paths::checked(requirements)?)?;
    let (params, old_result, statements) = read(&source, clone, append)?;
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

#[cfg(test)]
#[test]
fn guarded_renderer_shape_keeps_contracts_and_allows_new_provider_paths() -> Result<()> {
    const REFERENCE_BODY_HASH: &str = "18400befa664def4887f32158bb9fa020392c85ce1a53b5d4faf75ee945cc291";
    use crate::named_function_text::NamedFunctionText;
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/bootstrap_rust_compiller");
    let versions = [crate::CALLABLE_EFFECTS_LANGUAGE_VERSION];
    let (manifest, profile) = crate::read_manifest(&path, &versions)?;
    let index = crate::read_index(&path, profile, "functions")?;
    let signature = crate::parse_function_signature(&manifest, SIGNATURE)?;
    for pin in index.keys() {
        let Some((_, row)) = crate::load_record(&path, &versions, "functions", pin, None)? else {
            continue;
        };
        if row["named_text"]["scalar_signature"] != SIGNATURE {
            continue;
        }
        let named: NamedFunctionText = serde_json::from_value(row["named_text"].clone())?;
        let mut references: [PackageCall; 3] = named.package_references.try_into().unwrap();
        let replay = |refs| NamedFunctionText::from_reserved_renderer(&named.text, &signature, refs)
            .map(|(_, _, reference)| reference.body);
        let original = replay(references.clone())?;
        assert_eq!(original.body_hash()?, REFERENCE_BODY_HASH);
        check_reference(&original)?;
        let rebind = |call: &mut PackageCall| -> Result<()> {
            call.required_interface_hash = crate::semantic_identity::interface_hash(
                &call.qualified_interface, &call.required_contract_hash, &call.function_signature_hash,
            )?;
            Ok(())
        };
        for (call, name) in references.iter_mut().zip(["copy_bytes", "grow"]) {
            call.package_slot = "buffers".into();
            call.qualified_interface = format!("buffers.{name}");
            rebind(call)?;
        }
        let changed = replay(references.clone())?;
        assert_ne!(changed.body_hash()?, REFERENCE_BODY_HASH);
        check_reference(&changed)?;
        references[1].required_contract_hash = "ef".repeat(32);
        rebind(&mut references[1])?;
        assert!(check_reference(&replay(references)?).is_err());
        return Ok(());
    }
    Err(invalid("missing maintained reserved renderer"))
}
