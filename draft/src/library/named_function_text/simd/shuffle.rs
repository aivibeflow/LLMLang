//! ADR-049 one- and two-input shuffles. Each lane consumes two bits of
//! the control byte. Keep source names for printing and resolve array
//! operands in declaration order for the normalized body.
use super::{shuffle_lane, BodyType, FunctionSignature, ScalarBody, E, I32, S, U8};
use std::collections::BTreeSet;
use syn::{BinOp, Expr, Lit, Pat, Stmt, Type};

fn ungroup(mut expr: &Expr) -> &Expr {
    while let Expr::Paren(group) = expr {
        if !group.attrs.is_empty() {
            break;
        }
        expr = &group.expr;
    }
    expr
}

fn identifier(expr: &Expr) -> Option<&syn::Ident> {
    let Expr::Path(path) = ungroup(expr) else { return None };
    (path.attrs.is_empty() && path.qself.is_none()).then_some(path.path.get_ident()?)
}

fn argument<'a>(expr: &'a Expr, operation: &str) -> Option<&'a Expr> {
    let Expr::Call(call) = ungroup(expr) else { return None };
    if !call.attrs.is_empty() || identifier(&call.func)? != operation || call.args.len() != 1 {
        return None;
    }
    Some(ungroup(call.args.first()?))
}

fn byte(expr: &Expr) -> Option<u8> {
    let Expr::Lit(lit) = ungroup(expr) else { return None };
    let Lit::Int(value) = &lit.lit else { return None };
    (lit.attrs.is_empty() && value.suffix() == "u8").then(|| value.base10_parse().ok())?
}

// Check the closed selector grammar before emitting either representation.
// The top two bits need no mask. The low two bits need no shift.
fn selector(expr: &Expr, control: &str, shift: u32) -> Option<String> {
    let Expr::Cast(cast) = ungroup(expr) else { return None };
    let Type::Path(ty) = cast.ty.as_ref() else { return None };
    if !cast.attrs.is_empty() || ty.qself.is_some() || !ty.path.is_ident("USize") {
        return None;
    }
    let mut input = ungroup(&cast.expr);
    if shift != 6 {
        let Expr::Binary(mask) = input else { return None };
        if !mask.attrs.is_empty() || !matches!(mask.op, BinOp::BitAnd(_)) || byte(&mask.right)? != 3 {
            return None;
        }
        input = ungroup(&mask.left);
    }
    let mut text = control.to_owned();
    if shift != 0 {
        let Expr::Binary(bits) = input else { return None };
        if !bits.attrs.is_empty() || !matches!(bits.op, BinOp::Shr(_))
            || u32::from(byte(&bits.right)?) != shift
        {
            return None;
        }
        input = &bits.left;
        text = format!("({control} >> {shift}u8)");
    }
    if identifier(input)? != control {
        return None;
    }
    if shift != 6 {
        text = format!("({text} & 3u8)");
    }
    Some(format!("{text} as USize"))
}

pub(super) fn project(
    sig: &FunctionSignature,
    names: &[&str],
    syntax: &syn::Block,
) -> Option<(String, ScalarBody)> {
    let (control, inputs) = names.split_last()?;
    let (tail, locals) = syntax.stmts.split_last()?;
    if !matches!(inputs.len(), 1 | 2) || locals.len() != inputs.len() {
        return None;
    }
    let vector = crate::canonical_ast::parse_body_type_annotation(sig.typed["result"].as_str()?).ok()?;
    if vector.simd_vector()? != (I32, 4) {
        return None;
    }
    let mut reserved = BTreeSet::from(["vector_to_array".into(), "vector_from_array".into(), "USize".into()]);
    let mut parameters = Vec::new();
    for (index, name) in names.iter().enumerate() {
        let ty = crate::canonical_ast::parse_body_type_annotation(
            sig.typed["parameters"][index]["type"].as_str()?,
        ).ok()?;
        let expected = if index == inputs.len() { BodyType::Scalar(U8) } else { vector.clone() };
        if ty != expected || !reserved.insert(name.to_string()) {
            return None;
        }
        parameters.push(ty);
    }

    let mut text = String::from("{\n");
    let mut statements = Vec::new();
    let mut arrays = Vec::new();
    for (index, (stmt, input)) in locals.iter().zip(inputs).enumerate() {
        let Stmt::Local(local) = stmt else { return None };
        let Pat::Ident(binding) = &local.pat else { return None };
        let init = local.init.as_ref()?;
        let name = binding.ident.to_string();
        if !local.attrs.is_empty() || !binding.attrs.is_empty() || binding.by_ref.is_some()
            || binding.mutability.is_some() || binding.subpat.is_some() || init.diverge.is_some()
            || name.starts_with("r#") || !reserved.insert(name.clone())
            || identifier(argument(&init.expr, "vector_to_array")?)? != *input
        {
            return None;
        }
        let id = (parameters.len() + index) as u32;
        statements.push(S::Let {
            id,
            ty: BodyType::Array { element: Box::new(BodyType::Scalar(I32)), length: 4 },
            initializer: E::VectorToArray { operand: Box::new(E::Binding { id: index as u32 }) },
        });
        text.push_str(&format!("    let {name} = vector_to_array({input});\n"));
        arrays.push((name, id));
    }

    let Stmt::Expr(expr, None) = tail else { return None };
    let Expr::Array(lanes) = argument(expr, "vector_from_array")? else { return None };
    if !lanes.attrs.is_empty() || lanes.elems.len() != 4 {
        return None;
    }
    text.push_str("    vector_from_array([\n");
    let mut elements = Vec::new();
    for (lane, expr) in lanes.elems.iter().enumerate() {
        let Expr::Index(index) = ungroup(expr) else { return None };
        let (name, id) = &arrays[lane * inputs.len() / 4];
        if !index.attrs.is_empty() || identifier(&index.expr)? != name.as_str() {
            return None;
        }
        let shift = 2 * lane as u32;
        let selection = selector(&index.index, control, shift)?;
        elements.push(shuffle_lane(*id, inputs.len() as u32, shift));
        text.push_str(&format!("        {name}[{selection}],\n"));
    }
    text.push_str("    ])\n}");
    statements.push(S::Return {
        value: E::VectorFromArray {
            operand: Box::new(E::ArrayLiteral { length: 4, elements }),
        },
    });
    Some((text, ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters,
        result: vector,
        statements,
    }))
}
