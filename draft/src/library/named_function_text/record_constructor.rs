//! Replay an exact record literal, its scalar bindings and the final record move.
mod values;
use super::ordinary_scalar;
use crate::canonical_ast::{
    AstEnvelope, AuthoredExpression as Expr, AuthoredRecordField, AuthoredStatement as Stmt,
    BodyType, CheckedArithmetic, ConversionMode, ScalarBody, ScalarType, AST_ENCODING_VERSION,
};
use crate::{invalid, Result};
use std::collections::BTreeMap;

/// An authored field shorthand is the same read as `field: field`.
/// Keep the stored spelling explicit so replay has a single representation.
pub(super) fn syntax(source: &str) -> Result<syn::Block> {
    use syn::visit_mut::VisitMut;
    struct Expand;
    impl VisitMut for Expand {
        fn visit_field_value_mut(&mut self, field: &mut syn::FieldValue) {
            field.colon_token.get_or_insert_with(Default::default);
        }
    }
    let mut body = super::compound::parse(source)?;
    Expand.visit_block_mut(&mut body);
    Ok(body)
}

fn unsigned(name: &str) -> Option<ScalarType> {
    match name {
        "U8" | "u8" => Some(ScalarType::U8),
        "U16" | "u16" => Some(ScalarType::U16),
        "U32" | "u32" => Some(ScalarType::U32),
        "U64" | "u64" => Some(ScalarType::U64),
        _ => None,
    }
}

fn integer(value: &syn::LitInt, negative: bool) -> Result<(Expr, ScalarType)> {
    let ty = match value.suffix() {
        "i8" => ScalarType::I8,
        "i16" => ScalarType::I16,
        "i32" => ScalarType::I32,
        "i64" => ScalarType::I64,
        suffix if !negative => {
            unsigned(suffix).ok_or_else(|| invalid("expected a fixed-width record literal"))?
        }
        _ => return Err(invalid("negation requires a signed record literal")),
    };
    let magnitude = value
        .base10_parse::<u64>()
        .map_err(|e| invalid(e.to_string()))?;
    let number = if negative {
        -i128::from(magnitude)
    } else {
        i128::from(magnitude)
    };
    if !ty.integer_contains(number) {
        return Err(invalid("record literal out of range"));
    }
    Ok((
        if ty == ScalarType::I64 {
            Expr::I64(number as i64)
        } else {
            Expr::Integer {
                ty,
                value: number.to_string(),
            }
        },
        ty,
    ))
}

/// Replay the named operand with the same constructor parser and types.
pub fn closed_argument(value: &syn::Expr) -> Option<crate::canonical_ast::Expression> {
    let (expr, ty) = initializer(value, &BTreeMap::new()).ok()?;
    if ty != ScalarType::U8 { return None; }
    let body = ScalarBody::normalize(&[], BodyType::Scalar(ty), &[Stmt::Return(expr)]).ok()?;
    let [crate::canonical_ast::Statement::Return { value }] = body.statements.as_slice() else {
        return None;
    };
    Some(value.clone())
}

fn initializer(
    value: &syn::Expr,
    inputs: &BTreeMap<String, ScalarType>,
) -> Result<(Expr, ScalarType)> {
    let unsupported = || invalid("unsupported record initializer");
    match value {
        syn::Expr::Paren(value) if value.attrs.is_empty() => initializer(&value.expr, inputs),
        syn::Expr::Path(value) if value.attrs.is_empty() && value.qself.is_none() => {
            let name = value.path.get_ident().ok_or_else(unsupported)?.to_string();
            let ty = *inputs.get(name.as_str()).ok_or_else(unsupported)?;
            Ok((Expr::Name(name), ty))
        }
        syn::Expr::Lit(syn::ExprLit {
            attrs,
            lit: syn::Lit::Bool(value),
        }) if attrs.is_empty() => Ok((Expr::Bool(value.value), ScalarType::Bool)),
        syn::Expr::Lit(syn::ExprLit {
            attrs,
            lit: syn::Lit::Int(value),
        }) if attrs.is_empty() => integer(value, false),
        syn::Expr::Unary(node) if node.attrs.is_empty() && matches!(node.op, syn::UnOp::Neg(_)) => {
            let syn::Expr::Lit(syn::ExprLit {
                attrs,
                lit: syn::Lit::Int(value),
            }) = crate::canonical_ast::byte_expression_source::unparenthesized(&node.expr)
            else {
                return Err(unsupported());
            };
            if !attrs.is_empty() {
                return Err(unsupported());
            }
            integer(value, true)
        }
        syn::Expr::Call(call) if inputs.is_empty() && call.attrs.is_empty() && call.args.len() == 3 => {
            use crate::canonical_ast::{DirectCall, ScalarCallSignature};
            let syn::Expr::Path(path) = call.func.as_ref() else { return Err(unsupported()) };
            if !path.attrs.is_empty() || path.qself.is_some() || !path.path.is_ident("call") {
                return Err(unsupported());
            }
            let pin = |v: &syn::Expr| match v {
                syn::Expr::Lit(syn::ExprLit { attrs, lit: syn::Lit::Str(text) })
                    if attrs.is_empty() && text.suffix().is_empty() => Ok(text.value()),
                _ => Err(unsupported()),
            };
            let reference = DirectCall { impl_hash: pin(&call.args[0])?, required_contract_hash: pin(&call.args[1])? };
            reference.validate()?;
            let (arg, ty) = initializer(&call.args[2], inputs)?;
            if ty != ScalarType::U8 { return Err(unsupported()); }
            // The closed constructor subset requires exactly (U8) -> U8.
            // Both graph and authoring resolve and check the actual signature.
            let signature = ScalarCallSignature { parameters: vec![ty], result: ty };
            Ok((Expr::DirectCall { reference, signature: signature.into(), arguments: vec![arg] }, ty))
        }
        syn::Expr::Binary(value) if value.attrs.is_empty() => {
            let operator = match value.op {
                syn::BinOp::Add(_) => CheckedArithmetic::Add,
                syn::BinOp::Sub(_) => CheckedArithmetic::Subtract,
                syn::BinOp::Mul(_) => CheckedArithmetic::Multiply,
                syn::BinOp::Div(_) => CheckedArithmetic::Divide,
                _ => return Err(unsupported()),
            };
            let (left, ty) = initializer(&value.left, inputs)?;
            let (right, other) = initializer(&value.right, inputs)?;
            let signed = inputs.is_empty() && !matches!(operator, CheckedArithmetic::Divide)
                && matches!(ty, ScalarType::I8 | ScalarType::I16 | ScalarType::I32 | ScalarType::I64);
            if ty != other || !(signed || matches!(
                    ty,
                    ScalarType::U8 | ScalarType::U16 | ScalarType::U32 | ScalarType::U64
                ))
            {
                return Err(invalid("record arithmetic operand widths differ"));
            }
            Ok((
                Expr::CheckedArithmetic {
                    operator,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                ty,
            ))
        }
        syn::Expr::Cast(value) if value.attrs.is_empty() => {
            let syn::Type::Path(path) = value.ty.as_ref() else {
                return Err(unsupported());
            };
            let target = path
                .path
                .get_ident()
                .filter(|_| path.qself.is_none())
                .and_then(|kind| unsigned(&kind.to_string()))
                .ok_or_else(unsupported)?;
            let (operand, source) = initializer(&value.expr, inputs)?;
            if !matches!(
                source,
                ScalarType::U8 | ScalarType::U16 | ScalarType::U32 | ScalarType::U64
            ) {
                return Err(unsupported());
            }
            Ok((
                Expr::IntegerConversion {
                    source,
                    target,
                    mode: ConversionMode::Proof,
                    operand: Box::new(operand),
                },
                target,
            ))
        }
        _ => Err(unsupported()),
    }
}

/// The existing proof adapter consumes the same ordered literal as replay.
pub fn returned_literal(block: &syn::Block) -> Option<&syn::ExprStruct> {
    returned_record(&block.stmts).map(|(literal, _)| literal)
}

fn binding(local: &syn::Local) -> Option<&syn::Ident> {
    let syn::Pat::Ident(binding) = &local.pat else { return None };
    if !local.attrs.is_empty() || !binding.attrs.is_empty() || binding.mutability.is_some()
        || binding.by_ref.is_some() || binding.subpat.is_some()
    {
        return None;
    }
    crate::canonical_ast::lexical::binding_ident(&binding.ident.to_string())?;
    Some(&binding.ident)
}

fn returned_record(statements: &[syn::Stmt]) -> Option<(&syn::ExprStruct, Option<&syn::Ident>)> {
    fn result(stmt: &syn::Stmt) -> Option<&syn::Expr> {
        match stmt {
            syn::Stmt::Expr(syn::Expr::Return(ret), Some(_)) if ret.attrs.is_empty() => {
                ret.expr.as_deref()
            }
            syn::Stmt::Expr(value, None) => Some(value),
            _ => None,
        }
    }
    if let [stmt] = statements {
        let syn::Expr::Struct(literal) = result(stmt)? else {
            return None;
        };
        return Some((literal, None));
    }
    let [syn::Stmt::Local(local), tail] = statements else {
        return None;
    };
    let binding = binding(local)?;
    let init = local.init.as_ref().filter(|init| init.diverge.is_none())?;
    let syn::Expr::Struct(literal) = init.expr.as_ref() else {
        return None;
    };
    let syn::Expr::Path(path) = result(tail)? else {
        return None;
    };
    (path.attrs.is_empty() && path.qself.is_none() && path.path.is_ident(binding))
        .then_some((literal, Some(binding)))
}

pub(super) fn body(block: &syn::Block, signature: &str, type_hash: &str) -> Result<AstEnvelope> {
    crate::check_hash(type_hash)?;
    let (parameters, result) = signature
        .split_once(") -> ")
        .ok_or_else(|| invalid("missing named record constructor signature"))?;
    let result: serde_json::Value = serde_json::from_str(result)?;
    let pin = result["struct_impl_hash"]
        .as_str()
        .filter(|_| result.as_object().is_some_and(|object| object.len() == 1))
        .ok_or_else(|| invalid("expected an exact record constructor result"))?;
    crate::check_hash(pin)?;
    // Only the parameter projection is used here. The literal supplies the
    // independent record result, with the type resolved by the package.
    let (parameters, _) = ordinary_scalar::parse_signature(&format!("{parameters}) -> U8"))?;
    // Preserve previously admitted literal and final-move identities.
    original(block, &parameters, pin, type_hash).or_else(|original| {
        values::body(block, &parameters, pin, type_hash).map_err(|_| original)
    })
}

fn original(block: &syn::Block, parameters: &[(String, ScalarType)], pin: &str, type_hash: &str) -> Result<AstEnvelope> {
    let mut inputs = parameters.iter().cloned().collect::<BTreeMap<_, _>>();
    if inputs.values().any(|ty| {
        matches!(
            ty,
            ScalarType::Usize | ScalarType::IWord | ScalarType::UWord
        )
    }) {
        return Err(invalid("expected fixed-width record parameters"));
    }
    let mut statements = Vec::new();
    let mut rest = block.stmts.as_slice();
    let (literal, binding) = loop {
        if let Some(record) = returned_record(rest) {
            break record;
        }
        let [syn::Stmt::Local(local), tail @ ..] = rest else {
            return Err(invalid("expected a returned record literal"));
        };
        let name = binding(local).ok_or_else(|| invalid("expected a scalar local"))?.to_string();
        if inputs.contains_key(&name) {
            return Err(invalid("expected a fresh immutable scalar local"));
        }
        let init = local
            .init
            .as_ref()
            .filter(|init| init.diverge.is_none())
            .ok_or_else(|| invalid("missing scalar initializer"))?;
        // A record binding is legal only as the final move recognized
        // above. Never treat a second use as a scalar alias.
        if matches!(init.expr.as_ref(), syn::Expr::Struct(_)) {
            return Err(invalid("expected a returned record literal"));
        }
        let (initializer, ty) = initializer(&init.expr, &inputs)?;
        if !matches!(
            initializer,
            Expr::Name(_) | Expr::I64(_) | Expr::Integer { .. } | Expr::Bool(_)
        ) {
            return Err(invalid("expected a scalar copy or literal"));
        }
        inputs.insert(name.clone(), ty);
        statements.push(Stmt::Let {
            name,
            ty: BodyType::Scalar(ty),
            initializer,
        });
        rest = tail;
    };
    if literal.qself.is_some()
        || literal.rest.is_some()
        || !literal.attrs.is_empty()
        || !literal.path.is_ident(&format!("Record_{pin}"))
    {
        return Err(invalid(
            "record literal requires the exact result pin and explicit fields",
        ));
    }
    let fields = literal
        .fields
        .iter()
        .map(|field| {
            let syn::Member::Named(name) = &field.member else {
                return Err(invalid("expected a named record field"));
            };
            if field.colon_token.is_none() || !field.attrs.is_empty() {
                return Err(invalid("expected an explicit record initializer"));
            }
            let (value, ty) = initializer(&field.expr, &inputs)?;
            Ok(AuthoredRecordField {
                name: name.to_string(),
                ty: BodyType::Scalar(ty),
                value,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let record_type = BodyType::Record(type_hash.to_owned());
    let value = Expr::RecordLiteral {
        type_hash: type_hash.to_owned(),
        fields,
    };
    statements.extend(if let Some(binding) = binding {
        let name = binding.to_string();
        vec![
            Stmt::Let {
                name: name.clone(),
                ty: record_type.clone(),
                initializer: value,
            },
            Stmt::Return(Expr::Name(name)),
        ]
    } else {
        vec![Stmt::Return(value)]
    });
    let body = ScalarBody::normalize(
        &parameters
            .iter().cloned()
            .map(|(name, ty)| (name, BodyType::Scalar(ty)))
            .collect::<Vec<_>>(),
        record_type,
        &statements,
    )?;
    Ok(AstEnvelope {
        encoding_version: AST_ENCODING_VERSION,
        body,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canonical_ast::{decode_body, encode_body};
    use crate::semantic_identity::body_hash;
    use serde_json::{json, Value};

    fn replay(source: &str) -> Result<Value> {
        let pin = "a".repeat(64);
        let signature = crate::FunctionSignature {
            typed: json!({
                "parameters":[{"name":"arg","type":"I64"}],"result":{"struct_impl_hash":pin}
            }),
        };
        let (named, ast) = super::super::NamedFunctionText::from_record_constructor(
            &source.replace("PIN", &pin),
            &signature,
            "b".repeat(64),
        )?;
        let value = serde_json::to_value(ast)?;
        assert_eq!(named.project(&"d".repeat(64))?, value);
        Ok(value)
    }

    #[test]
    fn invariant_constructor_preserves_order_and_binding_identity() -> Result<()> {
        let source = "{ let k = arg; let r = Record_PIN { a: k, b: -128i8, c: true }; return r; }";
        let ast = replay(source)?;
        assert_eq!(replay(&source.replace("-128i8", "-((128i8))"))?, ast);
        let bytes = encode_body(&ast)?;
        assert_eq!(decode_body(&bytes)?, ast);
        let renamed = replay(
            "{ /* comment */ let temp=arg; let out=Record_PIN{a:temp,b:-0x80i8,c:true}; out }",
        )?;
        assert_eq!(encode_body(&renamed)?, bytes);
        for distinct in [
            source.replace("a: k, b: -128i8", "b: -128i8, a: k"),
            source.replace("a: k", "a: arg"),
            source.replace("true", "false"),
            source.replace("-128i8", "-127i8"),
        ] {
            assert_ne!(body_hash(&ast)?, body_hash(&replay(&distinct)?)?);
        }
        assert_eq!(
            replay("{ let a = arg; Record_PIN { a } }")?,
            replay("{ let a = arg; Record_PIN { a: a } }")?
        );
        let mut forged = ast.clone();
        forged["body"]["statements"][1]["initializer"]["fields"][0]["value"]["id"] = json!(2);
        assert!(encode_body(&forged).is_err());
        let mut forged = ast;
        forged["body"]["statements"][1]["initializer"]["fields"][0]["extra"] = json!(true);
        assert!(encode_body(&forged).is_err());
        Ok(())
    }

    #[test]
    fn invariant_constructor_rejects_bad_literals_and_moves() -> Result<()> {
        for integer in [
            "-128i8",
            "-32768i16",
            "-2147483648i32",
            "-9223372036854775808i64",
            "18446744073709551615u64",
        ] {
            let value = replay(&format!("{{ Record_PIN {{ a: {integer} }} }}"))?;
            assert_eq!(decode_body(&encode_body(&value)?)?, value);
        }
        for integer in [
            "128i8",
            "-32769i16",
            "-2147483649i32",
            "-9223372036854775809i64",
            "-1u8",
            "-((0u8))",
            "-((129i8))",
            "1usize",
            "1",
        ] {
            assert!(
                replay(&format!("{{ Record_PIN {{ a: {integer} }} }}")).is_err(),
                "{integer}"
            );
        }
        // Projection preserves the copy. The package checks the exact
        // declaration's copy policy before admitting it.
        let copy = replay("{ let r = Record_PIN { a: arg }; let s = r; r }")?;
        assert_eq!(decode_body(&encode_body(&copy)?)?, copy);
        for source in [
            "{ let k = k; Record_PIN { a: k } }",
            "{ let None = arg; Record_PIN { a: None } }",
            "{ let Ok = Record_PIN { a: arg }; Ok }",
            "{ let mut k = arg; Record_PIN { a: k } }",
            "{ let r = Record_PIN { a: arg }; let s = &r; r }",
            "{ let r = Record_PIN { a: arg }; arg }",
            "{ Record_PIN { a: arg, a: arg } }",
        ] {
            assert!(replay(source).is_err(), "{source}");
        }
        Ok(())
    }
}
