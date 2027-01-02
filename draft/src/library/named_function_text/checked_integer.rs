//! Named, portable checked arithmetic with exact shared receiver and overflow guard.
use super::{contract_hash, NamedFunctionText, TEXT_VERSION};
use crate::{
    canonical_ast::{
        fixed_integer_comparison, AstEnvelope, CheckedArithmetic, AST_ENCODING_VERSION,
    },
    invalid, Result,
};
use quote::ToTokens;
use serde_json::{json, Value};

use syn::{BinOp, Block, Expr, Stmt};

/// The same receiver and result relationship applies to stored and authored calls.
pub fn generic_arithmetic_parameter(signature: &Value) -> Option<&str> {
    if !signature["callable_kind"].is_null() || !signature["safety"].is_null() {
        return None;
    }
    let [parameter] = signature["type_parameters"].as_array()?.as_slice() else {
        return None;
    };
    let [receiver, other] = signature["parameters"].as_array()?.as_slice() else {
        return None;
    };
    let parameter = parameter.as_str()?;
    (receiver["type"] == format!("FixedInteger<{parameter}>")
        && other["type"] == parameter
        && signature["result"] == format!("Option<{parameter}>"))
    .then_some(parameter)
}

pub(super) fn signature(header: &str) -> Option<crate::FunctionSignature> {
    if !header.starts_with('<') {
        return None;
    }
    let typed = crate::signature::decode_signature(header).ok()?;
    generic_arithmetic_parameter(&typed)?;
    (crate::function_signature_text(&typed).ok()? == header)
        .then_some(crate::FunctionSignature { typed })
}

/// Extract the sole returned checked expression before the caller validates
/// the operand against its scalar or generic type environment.
pub fn try_arithmetic_operand(block: &Block) -> Option<&Expr> {
    returned_call(block)?.args.first()
}

fn returned_call(block: &Block) -> Option<&syn::ExprCall> {
    let [Stmt::Expr(Expr::Return(returned), Some(_))] = block.stmts.as_slice() else {
        return None;
    };
    let Expr::Call(call) = returned.expr.as_deref()? else {
        return None;
    };
    let Expr::Path(path) = call.func.as_ref() else {
        return None;
    };
    if returned.attrs.is_empty()
        && call.attrs.is_empty()
        && path.attrs.is_empty()
        && path.qself.is_none()
        && path.path.is_ident("try_arithmetic")
        && call.args.len() == 1
    {
        Some(call)
    } else {
        None
    }
}

fn arithmetic_rules(symbol: char, left: &str, right: &str) -> [Value; 3] {
    let expression = format!("{left} {symbol} {right}");
    [
        json!({"kind":"ensures","predicate":format!("result == {expression}")}),
        json!({"kind":"error_declaration","error_label":"ArithmeticOverflow"}),
        json!({"kind":"error_guard","error_label":"ArithmeticOverflow",
               "predicate":format!("{expression} < integer_min or {expression} > integer_max")}),
    ]
}

fn project(block: &Block, typed: &Value, contract: &str) -> Result<Value> {
    let reject =
        || invalid("checked integer requires its exact ordered arithmetic and overflow contract");
    generic_arithmetic_parameter(typed).ok_or_else(reject)?;
    let call = returned_call(block).ok_or_else(reject)?;
    if call.args.trailing_punct() {
        return Err(reject());
    }
    let Some(Expr::Binary(binary)) = call.args.first() else {
        return Err(reject());
    };
    if !binary.attrs.is_empty() {
        return Err(reject());
    }
    let (operator, symbol) = match binary.op {
        BinOp::Add(_) => (CheckedArithmetic::Add, '+'),
        BinOp::Sub(_) => (CheckedArithmetic::Subtract, '-'),
        BinOp::Mul(_) => (CheckedArithmetic::Multiply, '*'),
        _ => return Err(reject()),
    };
    let binding = |expr: &Expr, slot: usize| {
        let Expr::Path(path) = expr else { return None };
        let name = typed["parameters"][slot]["name"].as_str()?;
        let ident = crate::canonical_ast::binding_ident(name)?;
        (path.attrs.is_empty()
            && path.qself.is_none()
            && path.path.is_ident(&ident)
            && !matches!(name, "integer_min" | "integer_max" | "result"))
        .then_some(name)
    };
    let left = binding(&binary.left, 0).ok_or_else(reject)?;
    let right = binding(&binary.right, 1).ok_or_else(reject)?;
    if left == right || contract_hash(&arithmetic_rules(symbol, left, right))? != contract {
        return Err(reject());
    }
    Ok(serde_json::to_value(AstEnvelope {
        encoding_version: AST_ENCODING_VERSION,
        body: fixed_integer_comparison::body(operator, 0, 1)?,
    })?)
}

impl NamedFunctionText {
    /// Rebuild a portable checked integer body, retaining the exact prototype.
    pub fn from_checked_integer(
        sig: &crate::FunctionSignature,
        source: &str,
        contract: &str,
    ) -> Result<(Self, Value)> {
        let syntax: syn::Block =
            syn::parse_str(source).map_err(|_| invalid("invalid checked integer source"))?;
        let text = syntax.to_token_stream().to_string();
        let ast = project(&syntax, &sig.typed, contract)?;
        Ok((
            Self {
                version: TEXT_VERSION,
                text,
                primitive_reference: None,
                adapter_reference: None,
                vector_clone_trap: None,
                package_references: Vec::new(),
                scalar_signature: Some(crate::function_signature_text(&sig.typed)?),
                scalar_references: Vec::new(),
                record_field_type: None,
                record_constructor_type_hash: None,
            },
            ast,
        ))
    }
    pub(super) fn checked_integer(&self, contract: &str) -> Result<Value> {
        let sig = signature(self.ordinary_scalar_signature()?)
            .ok_or_else(|| invalid("invalid checked integer declaration"))?;
        let (expected, body) = Self::from_checked_integer(&sig, &self.text, contract)?;
        if &expected != self {
            return Err(invalid("noncanonical checked integer text or references"));
        }
        Ok(body)
    }
}

#[test]
fn checked_integer_binds_the_operator_result_and_both_overflow_bounds() -> Result<()> {
    let sig = signature("<T>(value: FixedInteger<T>, other: T) -> Option<T>").unwrap();
    for symbol in ['+', '-', '*'] {
        let source = format!("{{ return try_arithmetic(value {symbol} other); }}");
        let declarations = arithmetic_rules(symbol, "value", "other");
        let pin = contract_hash(&declarations)?;
        let (named, body) = NamedFunctionText::from_checked_integer(&sig, &source, &pin)?;
        let mut reordered = declarations.clone();
        reordered.reverse();
        assert_eq!(named.checked_integer(&contract_hash(&reordered)?)?, body);
        for other in ['+', '-', '*'].into_iter().filter(|other| *other != symbol) {
            let wrong = contract_hash(&arithmetic_rules(other, "value", "other"))?;
            assert!(NamedFunctionText::from_checked_integer(&sig, &source, &wrong).is_err());
            assert!(named.checked_integer(&wrong).is_err());
        }
        for (index, key, value) in [
            (0, "predicate", "result == value".to_owned()),
            (1, "error_label", "InvalidInput".to_owned()),
            (
                2,
                "predicate",
                format!("value {symbol} other > integer_max"),
            ),
            (
                2,
                "predicate",
                format!("value {symbol} other < integer_min"),
            ),
        ] {
            let mut changed = declarations.clone();
            changed[index][key] = json!(value);
            let wrong = contract_hash(&changed)?;
            assert!(named.checked_integer(&wrong).is_err());
            assert!(NamedFunctionText::from_checked_integer(&sig, &source, &wrong).is_err());
        }
        assert!(named
            .checked_integer(&contract_hash(&declarations[..2])?)
            .is_err());
    }
    Ok(())
}

#[test]
fn renamed_receiver_and_type_bind_the_exact_ordered_operands() -> Result<()> {
    let sig = signature("<Item>(base: FixedInteger<Item>, delta: Item) -> Option<Item>").unwrap();
    let pin = contract_hash(&arithmetic_rules('-', "base", "delta"))?;
    let author = |source| NamedFunctionText::from_checked_integer(&sig, source, &pin);
    let (mut named, ast) = author("{ return try_arithmetic(base - delta); }")?;
    assert_eq!(named.checked_integer(&pin)?, ast);
    named.text.push(' ');
    assert!(named.checked_integer(&pin).is_err());
    for source in [
        "{ return try_arithmetic(delta - base); }",
        "{ return try_arithmetic(base - base); }",
        "{ return try_arithmetic(base + delta); }",
        "{ return try_arithmetic(base / delta); }",
        "{ return try_arithmetic(base - delta, delta); }",
        "{ return try_arithmetic(base - delta,); }",
        "{ return other::try_arithmetic(base - delta); }",
        "{ return try_arithmetic(base - delta); return None; }",
        "{ return try_arithmetic(base - unknown); }",
    ] {
        assert!(author(source).is_err(), "{source}");
    }
    assert!(signature("<Item>(base: FixedInteger<Item>, delta: U8) -> Option<Item>").is_none());
    Ok(())
}
