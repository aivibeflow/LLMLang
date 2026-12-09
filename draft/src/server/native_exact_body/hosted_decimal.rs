//! Lower the private hosted three-token decimal admission boundary.

use super::{hosted_argument_is, hosted_byte_view, hosted_exit_literal, hosted_slice_operand,
            hosted_usize, validation, Block, Expr, HostedTransfer, Ident, Package, Result};
use quote::ToTokens;
use serde_json::json;
use syn::{parse_quote, BinOp, ExprMatch};

pub(super) fn lower_inputs(
    package: &Package, args: &Ident, count: &Expr, parse: &ExprMatch, otherwise: &Block,
    transfer: Option<&HostedTransfer>,
) -> Result<Block> {
    let refused = || validation("private decimal admission requires three guarded startup tokens and a positive amount");
    let Expr::Binary(count) = count else { return Err(refused()) };
    if !count.attrs.is_empty() || !matches!(count.op, BinOp::Eq(_))
        || hosted_usize(&count.right) != Some(3)
        || !hosted_slice_operand(&count.left).is_some_and(|value| hosted_argument_is(value, args))
    {
        return Err(refused());
    }
    let Expr::Tuple(tokens) = parse.expr.as_ref() else { return Err(refused()) };
    if tokens.elems.len() != 3 {
        return Err(refused());
    }
    let (source, destination, amount) = (&tokens.elems[0], &tokens.elems[1], &tokens.elems[2]);
    let status = hosted_exit_literal(otherwise)?;
    if status.base10_parse::<i32>().map_err(validation)? != 2 {
        return Err(refused());
    }
    let (source_balance, destination_balance, transfer_amount): (Ident, Ident, Ident) =
        (parse_quote!(_source), parse_quote!(_destination), parse_quote!(amount));
    let (authored, lowered): (Expr, Expr) = match transfer {
        Some(transfer) => (
            transfer.authored_call(&source_balance, &destination_balance, &transfer_amount),
            transfer.lower_call(&source_balance, &destination_balance, &transfer_amount),
        ),
        None => (parse_quote!(0i32), parse_quote!(0i32)),
    };
    let expected: ExprMatch = parse_quote! {
        match (#source, #destination, #amount) {
            (Some(#source_balance), Some(#destination_balance), Some(#transfer_amount)) if #transfer_amount > 0u64 => #authored,
            _ => 2i32,
        }
    };
    if parse.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(refused());
    }
    let result = json!({"option": "U64"});
    let mut selected: Option<(Ident, Ident, Block)> = None;
    for (index, operand) in [source, destination, amount].into_iter().enumerate() {
        let Expr::Call(call) = operand else { return Err(refused()) };
        let helper = hosted_byte_view::resolve(package, call, args, 3, &result)?;
        if helper.index != index
            || selected.as_ref().is_some_and(|(symbol, _, _)| symbol != &helper.symbol)
        {
            return Err(refused());
        }
        if selected.is_none() {
            let body = lower_parser(helper.source, &helper.parameter)?;
            selected = Some((helper.symbol, helper.parameter, body));
        }
    }
    let (symbol, token, body) = selected.expect("three checked tokens");
    Ok(parse_quote!({
        if <[_]>::len(&(#args)[..]) == 3 {
            fn #symbol(#token: &[u8]) -> Option<u64> #body
            match (#symbol(&(#args[0])[..]), #symbol(&(#args[1])[..]), #symbol(&(#args[2])[..])) {
                (Some(#source_balance), Some(#destination_balance), Some(#transfer_amount)) if #transfer_amount > 0u64 => #lowered,
                _ => 2i32,
            }
        } else {
            2i32
        }
    }))
}

pub(super) fn lower_parser(source: &str, token: &Ident) -> Result<Block> {
    if ["value", "None", "Some"].iter().any(|reserved| token == *reserved) {
        return Err(validation("private decimal helper token shadows a name used by the checked loop"));
    }
    // This private path admits only the checked loop below. Its output has no borrow.
    let expected: Block = parse_quote!({
        if slice::len(#token) == 0 { return None; }
        let mut value = 0u64;
        for &byte in #token {
            if byte < b'0' || byte > b'9' { return None; }
            let digit = (byte - b'0') as U64;
            if value > (18446744073709551615u64 - digit) / 10u64 { return None; }
            value = value * 10u64 + digit;
        }
        Some(value)
    });
    let found: Block = syn::parse_str(source).map_err(validation)?;
    if found.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation("private decimal helper requires the checked ASCII U64 accumulation loop"));
    }
    Ok(parse_quote!({
        if <[_]>::len(#token) == 0 { return None; }
        let mut value = 0u64;
        for &byte in #token {
            if byte < b'0' || byte > b'9' { return None; }
            let digit = (byte - b'0') as u64;
            if value > (u64::MAX - digit) / 10u64 { return None; }
            value = value * 10u64 + digit;
        }
        Some(value)
    }))
}
