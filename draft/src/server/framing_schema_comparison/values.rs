//! Partial U018 projection of scalar and packed-integer rendering decisions.
use super::{first_loop, validation, Package, Result};
use crate::{
    bootstrap_lengths::VARINT, bootstrap_path::CONTRACT,
    callable_source, framing_decimal_comparison::EMITTER as DECIMAL,
    framing_json_comparison::EMITTER, framing_map_comparison::ENTRY,
};
use llmlang_spg::canonical_ast::{ScalarBody, ScalarType};
use quote::{quote, ToTokens};
use syn::{Expr, Lit, Pat, Stmt};

/// Check the exact archived branches and provider calls around value rendering.
fn check_dispatch(block: &syn::Block) -> Result<()> {
    let scan = first_loop(&first_loop(block)?.body)?;
    let Some(Stmt::Expr(Expr::If(matching), None)) = scan.body.stmts.get(8) else {
        return Err(validation("missing schema matching field"));
    };
    let [_, _, view, Stmt::Expr(Expr::Match(dispatch), None), count] =
        matching.then_branch.stmts.as_slice()
    else {
        return Err(validation("changed renderer value dispatch statements"));
    };
    if view.to_token_stream().to_string() != quote!(let bytes = &input[start..end];).to_string()
        || count.to_token_stream().to_string() != quote!(count += 1;).to_string()
        || !dispatch.attrs.is_empty()
        || dispatch.expr.to_token_stream().to_string() != "kind"
    {
        return Err(validation("changed renderer value dispatch inputs"));
    }
    let contract = CONTRACT;
    let expected: syn::ExprMatch = syn::parse_quote! {
        match kind {
            0 => {
                output = call(#EMITTER, #contract, bytes, &output[..]);
                if slice::len(output) == 0 { return output; }
            }
            1 | 2 | 3 => {
                let numeric = call(#VARINT, #contract, &input[cursor + 1..end]);
                if (kind == 1 && numeric > 4294967295) || (kind == 3 && numeric > 1) {
                    return stdlib::to_vec(&b""[..]);
                }
                if kind == 3 {
                    stdlib::extend_from_slice(output, if numeric == 0 { &b"false"[..] } else { &b"true"[..] });
                } else {
                    output = call(#DECIMAL, #contract, numeric, kind == 2, &output[..]);
                }
            }
            4 => {
                stdlib::push_value(output, b'[');
                let mut index: Usize = 0;
                while index < slice::len(bytes) {
                    if index != 0 { stdlib::push_value(output, b','); }
                    let mut value: U64 = 0;
                    let mut shift: Usize = 0;
                    loop {
                        if index == slice::len(bytes) || shift >= 35 { return stdlib::to_vec(&b""[..]); }
                        let byte = bytes[index];
                        index += 1;
                        value |= ((byte & 127) as U64) << shift;
                        if byte < 128 {
                            if (shift != 0 && byte == 0) || value > 4294967295 { return stdlib::to_vec(&b""[..]); }
                            break;
                        }
                        shift += 7;
                    }
                    output = call(#DECIMAL, #contract, value, false, &output[..]);
                }
                if index == 0 { return stdlib::to_vec(&b""[..]); }
                stdlib::push_value(output, b']');
            }
            5 | 6 => {
                output = call(#ENTRY, #contract, bytes, kind == 5, &output[..]);
                if slice::len(output) == 0 { return output; }
            }
        }
    };
    let Some((fallback, arms)) = dispatch.arms.split_last() else {
        return Err(validation("missing renderer value fallback"));
    };
    let Some(core) = arms.get(..expected.arms.len()) else {
        return Err(validation("missing renderer scalar or packed arms"));
    };
    if core.iter().zip(&expected.arms).any(|(actual, expected)| {
        actual.to_token_stream().to_string() != expected.to_token_stream().to_string()
    }) || fallback.to_token_stream().to_string() != quote!(_ => return stdlib::to_vec(&b""[..]),).to_string()
    {
        return Err(validation("changed renderer scalar, packed or fallback value arm"));
    }
    for arm in &arms[core.len()..] {
        let Pat::Lit(pattern) = &arm.pat else {
            return Err(validation("missing nested renderer kind"));
        };
        let Lit::Int(kind) = &pattern.lit else {
            return Err(validation("nested renderer kind must be a byte integer"));
        };
        if kind.base10_parse::<u8>().map_err(validation)? < 10 {
            return Err(validation("nested renderer kind overlaps a common value arm"));
        }
        let Expr::Block(body) = arm.body.as_ref() else {
            return Err(validation("missing nested renderer block"));
        };
        let Some(Stmt::Expr(Expr::Assign(assign), Some(_))) = body.block.stmts.first() else {
            return Err(validation("missing nested renderer output"));
        };
        let Expr::Call(call) = assign.right.as_ref() else {
            return Err(validation("missing nested renderer call"));
        };
        let Some(Expr::Lit(literal)) = call.args.first() else {
            return Err(validation("missing nested renderer implementation pin"));
        };
        let Lit::Str(pin) = &literal.lit else {
            return Err(validation("invalid nested renderer implementation pin"));
        };
        let expected = quote! {
            #kind => {
                output = call(#pin, #contract, bytes, &output[..]);
                if slice::len(output) == 0 { return output; }
            },
        };
        if arm.to_token_stream().to_string() != expected.to_string() {
            return Err(validation("changed nested renderer dispatch"));
        }
    }
    Ok(())
}

/// Project scalar decisions and one packed byte transition after checking the source.
fn project(package: &Package, block: &syn::Block) -> Result<[ScalarBody; 3]> {
    check_dispatch(block)?;
    let project = |signature, source: proc_macro2::TokenStream| {
        let signature = llmlang_spg::parse_function_signature(&package.manifest, signature)
            .map_err(validation)?;
        callable_source::project_with_imports(
            package, signature, &source.to_string(), &Default::default(),
        )
    };
    let step = quote! {
        if index == length || shift >= 35 { return None; }
        let next = value | (((byte & 127u8) as U64) << (shift as U64));
        let done = byte < 128;
        if done && ((shift != 0 && byte == 0) || next > 4294967295) { return None; }
    };
    Ok([
        project("(kind: U8, numeric: U64) -> Option<U8>", quote!({
            if (kind == 1 && numeric > 4294967295) || (kind == 3 && numeric > 1) { return None; }
            if kind == 1 { return Some(0u8); }
            if kind == 2 { return Some(1u8); }
            if kind == 3 {
                if numeric == 0 { return Some(2u8); }
                return Some(3u8);
            }
            None
        }))?,
        project("(index: Usize, length: Usize, shift: Usize, value: U64, byte: U8) -> Option<U64>",
            quote!({ #step Some(next) }))?,
        project("(index: Usize, length: Usize, shift: Usize, value: U64, byte: U8) -> Option<Bool>",
            quote!({ #step Some(done) }))?,
    ])
}

/// Observe scalar selection and packed transitions against independent boundary cases.
pub(super) fn check(package: &Package, archive: &syn::Block, stored: &syn::Block) -> Result<()> {
    use crate::float_oracle::{run, Outcome, Value};
    use ScalarType::{Usize, U64, U8};
    let historical = project(package, archive)?;
    let candidate = project(package, stored)?;
    for (old, new) in historical.iter().zip(&candidate) {
        if old.body_hash().map_err(validation)? != new.body_hash().map_err(validation)? {
            return Err(validation("changed renderer value projection"));
        }
    }
    let observe = |body: &ScalarBody, args: &[Value], expected: Option<Value>| -> Result<()> {
        let actual = run(body, args, &Default::default())
            .map_err(|error| validation(format!("renderer value oracle refused: {error:?}")))?;
        if actual != Outcome::Returned(Value::OptionValue(expected.map(Box::new))) {
            return Err(validation(format!("renderer value oracle differs at {args:?}: {actual:?}")));
        }
        Ok(())
    };
    let size = |value| Value::Integer(Usize, value);
    let word = |value: u64| Value::Integer(U64, i128::from(value));
    let byte = |value: u8| Value::Integer(U8, i128::from(value));
    for (kind, value, expected) in [
        (1, 0, Some(0)), (1, u64::from(u32::MAX), Some(0)), (1, 1 << 32, None),
        (2, 0, Some(1)), (2, 1, Some(1)), (2, u64::MAX, Some(1)),
        (3, 0, Some(2)), (3, 1, Some(3)), (3, 2, None),
        (0, 0, None), (4, 0, None),
    ] {
        observe(&historical[0], &[byte(kind), word(value)], expected.map(byte))?;
    }
    for (index, length, shift, prefix, input, expected) in [
        (0, 1, 0, 0, 0, Some((0, true))),
        (0, 1, 0, 0, 127, Some((127, true))),
        (0, 2, 0, 0, 128, Some((0, false))),
        (1, 2, 7, 1, 1, Some((129, true))),
        (1, 2, 7, 1, 0, None),
        (4, 5, 28, (1 << 28) - 1, 15, Some((u64::from(u32::MAX), true))),
        (4, 5, 28, 0, 16, None),
        (4, 6, 28, 0, 144, Some((1 << 32, false))),
        (5, 6, 35, 0, 1, None),
        (1, 1, 7, 0, 1, None),
        (0, 0, 0, 0, 1, None),
    ] {
        let args = [size(index), size(length), size(shift), word(prefix), byte(input)];
        observe(&historical[1], &args, expected.map(|(next, _)| word(next)))?;
        observe(&historical[2], &args, expected.map(|(_, done)| Value::Bool(done)))?;
    }
    Ok(())
}
