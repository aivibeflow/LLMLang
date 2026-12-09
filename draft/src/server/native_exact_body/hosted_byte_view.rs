//! Validate one non-escaping raw token borrow inside the private hosted entry.

use super::{hosted_argument_is, hosted_slice_operand, hosted_usize, literal_kind, native,
            native_record, validation, Block, Expr, Ident, Package, Result, Stmt};
use serde_json::json;
use syn::{parse_quote, BinOp, ExprCall, ExprIndex, LitInt, RangeLimits};

/// Lower the right-hand operand of an already checked short-circuit argument count.
pub(super) fn lower_call(
    package: &Package, call: &ExprCall, args: &Ident, count: usize, expected: &Expr,
) -> Result<Expr> {
    let helper = resolve(package, call, args, count, &json!("U8"))?;
    let expected = byte_literal(expected)?;
    let symbol = helper.symbol;
    let parameter = helper.parameter;
    let index = helper.index;
    let body = lower_helper_body(helper.source, &parameter)?;
    // A nested free function cannot capture the view. Only the scalar result leaves this operand.
    Ok(parse_quote!({
        fn #symbol(#parameter: &[u8]) -> u8 #body
        #symbol(&(#args[#index])[..]) == #expected
    }))
}

pub(super) struct Helper<'a> {
    pub symbol: Ident,
    pub parameter: Ident,
    pub index: usize,
    pub source: &'a str,
}

pub(super) fn resolve<'a>(
    package: &'a Package, call: &ExprCall, args: &Ident, count: usize, result: &serde_json::Value,
) -> Result<Helper<'a>> {
    let Expr::Path(function) = call.func.as_ref() else {
        return Err(validation("private byte view requires a pinned direct call"));
    };
    if !call.attrs.is_empty() || function.qself.is_some() || !function.attrs.is_empty()
        || !function.path.is_ident("call") || call.args.len() != 3
    {
        return Err(validation("private byte view requires a pinned direct call"));
    }
    let index = token_index(&call.args[2], args, count)?;
    let pin = native::direct_pin(call)?;
    let row = package.tables["functions"].get(&pin.callee_impl_hash)
        .ok_or_else(|| validation("unknown private byte helper pin"))?;
    if row["provided_contract_hash"] != pin.required_contract_hash
        || !package.tables["contracts"].get(&pin.required_contract_hash)
            .is_some_and(|row| row["contract_kind"] == "function")
        || package.tables["contract_rules"].values().any(|rule| rule["contract_hash"] == pin.required_contract_hash)
        || package.tables["bindings"].values().any(|binding| binding["impl_hash"] == pin.callee_impl_hash)
        || llmlang_spg::target_scope(row).map_err(validation)? != native::LINUX_X86_64
        || llmlang_spg::is_c_import(row)
    {
        return Err(validation("byte helper requires a local private Linux provider and its exact empty contract"));
    }
    let signature = package.function_signature(row).map_err(validation)?;
    let Some([parameter]) = signature.typed["parameters"].as_array().map(Vec::as_slice) else {
        return Err(validation("byte helper requires a shared U8 slice and an exact result type"));
    };
    if parameter["type"] != json!({"borrow": "shared", "type": {"slice": "U8"}})
        || &signature.typed["result"] != result
        || signature.callable_kind() != llmlang_spg::CallableKind::Synchronous
        || signature.typed["safety"] == "unsafe" || signature.typed.get("type_parameters").is_some()
    {
        return Err(validation("byte helper requires a shared U8 slice and an exact result type"));
    }
    if crate::changes::function_identity(&signature.typed, &row["canonical_body"],
        &pin.required_contract_hash, native::LINUX_X86_64)? != pin.callee_impl_hash
    {
        return Err(validation("byte helper implementation identity mismatch"));
    }
    let source = row["canonical_body"].as_str().ok_or_else(|| validation("missing byte helper source"))?;
    let parameter = native_record::field_ident(parameter["name"].as_str().expect("canonical parameter"))?;
    Ok(Helper { symbol: native::source_symbol(&pin.callee_impl_hash), parameter, index, source })
}

fn token_index(source: &Expr, args: &Ident, count: usize) -> Result<usize> {
    let unsupported = || validation("private byte view requires a shared whole token within the guarded argument count");
    let Expr::Reference(reference) = source else { return Err(unsupported()) };
    let Expr::Index(view) = &*reference.expr else { return Err(unsupported()) };
    let (Expr::Index(token), Expr::Range(range)) = (&*view.expr, &*view.index)
    else { return Err(unsupported()) };
    if !reference.attrs.is_empty() || reference.mutability.is_some() || !view.attrs.is_empty()
        || !range.attrs.is_empty() || range.start.is_some() || range.end.is_some()
        || !matches!(range.limits, RangeLimits::HalfOpen(_))
    {
        return Err(unsupported());
    }
    bounded_index(token, args, count).ok_or_else(unsupported)
}

fn bounded_index(indexed: &ExprIndex, local: &Ident, length: usize) -> Option<usize> {
    let index = hosted_usize(&indexed.index)?;
    (indexed.attrs.is_empty() && hosted_argument_is(&indexed.expr, local) && index < length).then_some(index)
}

fn byte_literal(source: &Expr) -> Result<&LitInt> {
    if let Expr::Lit(literal) = source {
        if let syn::Lit::Int(value) = &literal.lit {
            if literal.attrs.is_empty() && literal_kind(&literal.lit)? == "U8" {
                return Ok(value);
            }
        }
    }
    Err(validation("private byte view requires a U8 literal"))
}

fn lower_helper_body(source: &str, token: &Ident) -> Result<Block> {
    let refused = || validation("byte helper requires one guarded byte read with a literal fallback");
    let body: Block = syn::parse_str(source).map_err(validation)?;
    let [Stmt::Expr(Expr::If(choice), None)] = body.stmts.as_slice() else { return Err(refused()) };
    let Expr::Binary(check) = choice.cond.as_ref() else { return Err(refused()) };
    if !choice.attrs.is_empty() || !check.attrs.is_empty() || !matches!(check.op, BinOp::Eq(_))
        || !hosted_slice_operand(&check.left).is_some_and(|sequence| hosted_argument_is(sequence, token))
    {
        return Err(refused());
    }
    let Some(length) = hosted_usize(&check.right) else { return Err(refused()) };
    let [Stmt::Expr(Expr::Index(indexed), None)] = choice.then_branch.stmts.as_slice() else { return Err(refused()) };
    let Some(index) = bounded_index(indexed, token, length) else { return Err(refused()) };
    let Some((_, otherwise)) = &choice.else_branch else { return Err(refused()) };
    let Expr::Block(otherwise) = otherwise.as_ref() else { return Err(refused()) };
    let [Stmt::Expr(fallback, None)] = otherwise.block.stmts.as_slice() else { return Err(refused()) };
    if !otherwise.attrs.is_empty() || otherwise.label.is_some() {
        return Err(refused());
    }
    let fallback = byte_literal(fallback)?;
    Ok(parse_quote!({ if <[_]>::len(#token) == #length { #token[#index] } else { #fallback } }))
}
