//! Reconstruct guarded framing scans and their ordered rejection predicates.
use crate::canonical_ast::{
    AstEnvelope, BodyType, BorrowRole, CheckedArithmetic, Comparison::*, Expression as E,
    LoopDirection, LoopMeasure, Place, ScalarBody, ScalarType, ScalarType::{Bool, I64, Usize, U8},
    Statement as S,
};
use crate::{invalid, Result};
use std::collections::{BTreeMap, BTreeSet};
use syn::__private::ToTokens;
use syn::{BinOp, Block, Expr, Ident, Lit, Stmt, UnOp};

pub(super) const HEX: &str = r#"{
    if slice::len(__input) != 64 { return false; }
    let mut __index: USize = 0;
    while __index < 64 {
        let __byte = __input[__index];
        if !(__byte >= b'0' && __byte <= b'9') && !(__byte >= b'a' && __byte <= b'f') { return false; }
        __index += 1;
    }
    true
}"#;

pub(super) const IDENTIFIER: &str = r#"{
    let __length = slice::len(__input);
    if __length == 0 || __length > 64 { return false; }
    let mut __index: USize = 0;
    while __index < __length {
        let __byte = __input[__index];
        if !(__byte >= b'A' && __byte <= b'Z') && !(__mixed && __byte >= b'a' && __byte <= b'z')
            && __byte != b'_' && !(__index > 0 && __byte >= b'0' && __byte <= b'9') {
            return false;
        }
        __index += 1;
    }
    true
}"#;

/// Preserve the source order and grouping of short-circuit predicates.
/// The identifier has a second parameter and a cached length before the counter.
pub fn body(identifier: bool) -> ScalarBody {
    let counter = if identifier { 3 } else { 1 };
    let var = |id| E::Binding { id };
    let word = |n: u8| E::Integer { ty: Usize, value: n.to_string() };
    let cmp = |operator, left, right| E::Compare { operator, left: Box::new(left), right: Box::new(right) };
    let byte = |operator, n: u8| cmp(operator, var(counter + 1), E::Integer { ty: U8, value: n.to_string() });
    let and = |left, right| E::LogicalAnd { left: Box::new(left), right: Box::new(right) };
    let not = |operand| E::LogicalNot { operand: Box::new(operand) };
    let range = |a, b| and(byte(GreaterOrEqual, a), byte(LessOrEqual, b));
    let reject = |condition| S::If {
        condition,
        then_branch: vec![S::Return { value: E::Bool { value: false } }],
        else_branch: vec![],
    };
    let length = E::SliceLen { operand: Box::new(var(0)) };
    let mut parameters =
        vec![BodyType::Sequence { element: Box::new(BodyType::Scalar(U8)), role: BorrowRole::Shared }];
    let mut statements = vec![];
    let (bound, invalid) = if identifier {
        parameters.push(BodyType::Scalar(Bool));
        statements.push(S::Let { id: 2, ty: BodyType::Scalar(Usize), initializer: length });
        statements.push(reject(E::LogicalOr {
            left: Box::new(cmp(Equal, var(2), word(0))),
            right: Box::new(cmp(Greater, var(2), word(64))),
        }));
        let upper = range(65, 90);
        let lower = and(and(var(1), byte(GreaterOrEqual, 97)), byte(LessOrEqual, 122));
        let digit = and(and(cmp(Greater, var(counter), word(0)), byte(GreaterOrEqual, 48)), byte(LessOrEqual, 57));
        (var(2), and(and(and(not(upper), not(lower)), byte(NotEqual, 95)), not(digit)))
    } else {
        statements.push(reject(cmp(NotEqual, length, word(64))));
        (word(64), and(not(range(48, 57)), not(range(97, 102))))
    };
    statements.push(S::Let { id: counter, ty: BodyType::Scalar(Usize), initializer: word(0) });
    statements.push(S::While {
        condition: cmp(Less, var(counter), bound.clone()),
        measure: LoopMeasure { counter, bound, direction: LoopDirection::IncrementToBound },
        body: vec![
            S::Let {
                id: counter + 1,
                ty: BodyType::Scalar(U8),
                initializer: E::Index { base: Box::new(var(0)), index: Box::new(var(counter)) },
            },
            reject(invalid),
            S::Assign {
                place: Place::Local { id: counter },
                value: E::CheckedArithmetic {
                    operator: CheckedArithmetic::Add,
                    left: Box::new(var(counter)),
                    right: Box::new(word(1)),
                },
            },
        ],
    });
    statements.push(S::Return { value: E::Bool { value: true } });
    ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters,
        result: BodyType::Scalar(Bool),
        statements,
    }
}

/// Identify a scan candidate within the single-slice Bool signature.
pub(super) fn has_loop(block: &Block) -> bool {
    block.stmts.iter().any(|stmt| matches!(stmt, Stmt::Expr(Expr::While(_), _)))
}

/// Match every operation around the predicate against the existing guarded
/// scaffold, then reconstruct the predicate with the scaffold's exact bindings.
pub(super) fn project(block: &Block, input: &Ident, mixed: Option<&Ident>) -> Result<ScalarBody> {
    let mut template: Block = syn::parse_str(if mixed.is_some() { IDENTIFIER } else { HEX })
        .expect("fixed framing scan template");
    *predicate(&mut template).expect("fixed framing scan predicate") = syn::parse_quote!(false);

    let mut scaffold = block.clone();
    let condition = std::mem::replace(predicate(&mut scaffold)?, syn::parse_quote!(false));
    let mut names = BTreeMap::from([("__input".into(), input.to_string())]);
    if let Some(mixed) = mixed {
        names.insert("__mixed".into(), mixed.to_string());
    }
    if !super::match_tokens(template.into_token_stream(), scaffold.into_token_stream(), &mut names) {
        return Err(invalid("named scan requires the exact length guard, read and unit step"));
    }
    if names.values().collect::<BTreeSet<_>>().len() != names.len() {
        return Err(invalid("named scan requires distinct bindings"));
    }
    let counter = if mixed.is_some() { 3 } else { 1 };
    let mut bindings = BTreeMap::from([
        (names["__index"].as_str(), (counter, Usize)),
        (names["__byte"].as_str(), (counter + 1, U8)),
    ]);
    if let Some(mixed) = names.get("__mixed") {
        bindings.insert(mixed.as_str(), (1, Bool));
    }
    let (condition, ty) = expression(&condition, &bindings)?;
    if ty != Bool {
        return Err(unsupported_predicate());
    }
    let mut body = body(mixed.is_some());
    let [.., S::While { body: steps, .. }, _] = body.statements.as_mut_slice() else {
        unreachable!("fixed framing scan loop")
    };
    let S::If { condition: rejection, .. } = &mut steps[1] else {
        unreachable!("fixed framing scan rejection")
    };
    *rejection = condition;
    let envelope = AstEnvelope { encoding_version: crate::canonical_ast::AST_ENCODING_VERSION, body };
    envelope.validate()?;
    Ok(envelope.body)
}

/// Borrow the predicate position without accepting any surrounding syntax.
fn predicate(block: &mut Block) -> Result<&mut Expr> {
    let [.., Stmt::Expr(Expr::While(scan), _), _] = block.stmts.as_mut_slice() else {
        return Err(invalid("missing named framing scan loop"));
    };
    let [_, Stmt::Expr(Expr::If(branch), _), _] = scan.body.stmts.as_mut_slice() else {
        return Err(invalid("missing named framing scan rejection"));
    };
    Ok(&mut branch.cond)
}

fn unsupported_predicate() -> crate::Error {
    invalid("named scan predicate is outside pure boolean and scalar comparisons")
}

/// Type the existing pure predicate subset, keeping grouping and operand order.
fn expression(expr: &Expr, bindings: &BTreeMap<&str, (u32, ScalarType)>) -> Result<(E, ScalarType)> {
    let integer = |ty, value| (E::Integer { ty, value }, ty);
    let parse = |expr| expression(expr, bindings);
    Ok(match expr {
        Expr::Paren(paren) if paren.attrs.is_empty() => return parse(&paren.expr),
        Expr::Path(path) if path.attrs.is_empty() && path.qself.is_none() => {
            let name = path.path.get_ident().ok_or_else(unsupported_predicate)?.to_string();
            let &(id, ty) = bindings.get(name.as_str()).ok_or_else(unsupported_predicate)?;
            (E::Binding { id }, ty)
        }
        Expr::Lit(literal) if literal.attrs.is_empty() => match &literal.lit {
            Lit::Byte(byte) if byte.suffix().is_empty() => integer(U8, byte.value().to_string()),
            Lit::Int(number) => match number.suffix() {
                "u8" => integer(U8, number.base10_parse::<u8>().map_err(|_| unsupported_predicate())?.to_string()),
                "usize" => integer(Usize, number.base10_parse::<u64>().map_err(|_| unsupported_predicate())?.to_string()),
                "" | "i64" => (E::I64 {
                    value: number.base10_parse().map_err(|_| unsupported_predicate())?,
                }, I64),
                _ => return Err(unsupported_predicate()),
            },
            _ => return Err(unsupported_predicate()),
        },
        Expr::Unary(unary) if unary.attrs.is_empty() && matches!(unary.op, UnOp::Not(_)) => {
            let (operand, Bool) = parse(&unary.expr)? else { return Err(unsupported_predicate()); };
            (E::LogicalNot { operand: Box::new(operand) }, Bool)
        }
        Expr::Binary(binary) if binary.attrs.is_empty() => {
            let (left, left_ty) = parse(&binary.left)?;
            let (right, right_ty) = parse(&binary.right)?;
            match binary.op {
                BinOp::And(_) if left_ty == Bool && right_ty == Bool =>
                    (E::LogicalAnd { left: Box::new(left), right: Box::new(right) }, Bool),
                BinOp::Or(_) if left_ty == Bool && right_ty == Bool =>
                    (E::LogicalOr { left: Box::new(left), right: Box::new(right) }, Bool),
                op => {
                    let operator = match op {
                        BinOp::Eq(_) => Equal,
                        BinOp::Ne(_) => NotEqual,
                        BinOp::Lt(_) => Less,
                        BinOp::Le(_) => LessOrEqual,
                        BinOp::Gt(_) => Greater,
                        BinOp::Ge(_) => GreaterOrEqual,
                        _ => return Err(unsupported_predicate()),
                    };
                    let left = comparison_operand(left, left_ty, right_ty)?;
                    let right = comparison_operand(right, right_ty, left_ty)?;
                    (E::Compare { operator, left: Box::new(left), right: Box::new(right) }, Bool)
                }
            }
        }
        _ => return Err(unsupported_predicate()),
    })
}

/// Apply contextual integer typing only when the other operand supplies a
/// supported word type. The AST validator also checks comparison operand types.
fn comparison_operand(value: E, ty: ScalarType, peer: ScalarType) -> Result<E> {
    match (value, ty, peer) {
        (E::I64 { value }, I64, U8) if u8::try_from(value).is_ok() =>
            Ok(E::Integer { ty: U8, value: value.to_string() }),
        (E::I64 { value }, I64, Usize) if value >= 0 =>
            Ok(E::Integer { ty: Usize, value: value.to_string() }),
        (value, ty, peer) if ty == peer && ty != I64 => Ok(value),
        (value, U8 | Usize, I64) => Ok(value),
        _ => Err(unsupported_predicate()),
    }
}
