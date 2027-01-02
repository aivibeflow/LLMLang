//! Read offset conversions and signed return cases from an authored seek body.

use super::{
    file_seek_active::{Offset, SeekCases, SeekOrigin},
    file_transfer::errno_mapping,
    lexical, PackageCall,
};
use crate::{invalid, Result};
use quote::{format_ident, quote};
use serde_json::Value;
use syn::{parse_quote, Arm, Block, Expr, ExprCall, Ident, Lit, Pat, Stmt};

pub(super) fn project(
    source: &str, signature: &Value, call: &PackageCall, origin: &str, error: &str,
) -> Result<(String, SeekCases)> {
    let bad = || invalid("invalid named seek body");
    let actual: Block = syn::parse_str(source).map_err(|_| bad())?;
    let provider: syn::Path = syn::parse_str(&call.qualified_interface.replace('.', "::"))
        .map_err(|_| invalid("invalid resolved seek interface"))?;
    let origin = format_ident!("Constant_{origin}");
    let error = format_ident!("Constant_{error}");
    let [Stmt::Local(offset), Stmt::Local(result), Stmt::Expr(Expr::If(failure), _), _] =
        actual.stmts.as_slice() else { return Err(bad()); };
    let (Some(offset), Some(result)) = (&offset.init, bound_name(&result.pat)) else {
        return Err(bad());
    };
    let Expr::Match(offsets) = offset.expr.as_ref() else { return Err(bad()); };
    let origins = offsets.arms.iter()
        .map(|arm| seek_origin(arm).ok_or_else(bad))
        .collect::<Result<Vec<_>>>()?;
    let [Stmt::Expr(Expr::Return(ret), _)] = failure.then_branch.stmts.as_slice() else {
        return Err(bad());
    };
    let Expr::Match(mapping) = unary_argument(ret.expr.as_deref().ok_or_else(bad)?)
        .ok_or_else(bad)? else { return Err(bad()); };
    let (errno, otherwise) = errno_mapping(mapping, result, &error).ok_or_else(bad)?;

    // Confirm bindings, constructor types and the solitary call against the
    // parsed cases. Case names, words, limits and error values come from source.
    let handlers = origins.iter().map(|arm| {
        let from = format_ident!("{}", arm.from);
        let word = arm.word;
        match (arm.maximum, &arm.above_maximum) {
            (Some(limit), Some(variant)) => {
                let variant = format_ident!("{variant}");
                quote!(#origin::#from(offset) => {
                    if offset > #limit { return Err(#error::#variant); }
                    (offset as I64, #word)
                },)
            }
            _ => quote!(#origin::#from(offset) => (offset, #word),),
        }
    });
    let errors = errno.iter().map(|arm| {
        let values = &arm.values;
        let variant = format_ident!("{}", arm.variant);
        quote!(#(#values)|* => #error::#variant,)
    });
    let fallback = format_ident!("{otherwise}");
    let expected = parse_quote!({
        let (offset, origin) = match from { #(#handlers)* };
        let position = unsafe { #provider(resource::get(file) as U32, offset, origin) } as I64;
        if position < 0i64 {
            return Err(match position { #(#errors)* _ => #error::#fallback, });
        }
        Ok(position as U64)
    });
    let text = lexical::matched_parameters(&actual, expected, signature, &["file", "from"])
        .ok_or_else(bad)?;
    Ok((text, SeekCases { origins, errno, otherwise }))
}

fn bound_name(pattern: &Pat) -> Option<&Ident> {
    let Pat::Ident(pattern) = pattern else { return None; };
    Some(&pattern.ident)
}

fn unary_argument(expr: &Expr) -> Option<&Expr> {
    let Expr::Call(ExprCall { args, .. }) = expr else { return None; };
    (args.len() == 1).then(|| &args[0])
}

fn number<T: std::str::FromStr>(expr: &Expr) -> Option<T>
where T::Err: std::fmt::Display {
    let Expr::Lit(value) = expr else { return None; };
    let Lit::Int(value) = &value.lit else { return None; };
    value.base10_parse().ok()
}

fn seek_origin(arm: &Arm) -> Option<SeekOrigin> {
    let Pat::TupleStruct(pattern) = &arm.pat else { return None; };
    let from = pattern.path.segments.last()?.ident.to_string();
    let (result, maximum, above_maximum, offset) = match arm.body.as_ref() {
        Expr::Block(block) => {
            let [Stmt::Expr(Expr::If(guard), _), Stmt::Expr(result, None)] =
                block.block.stmts.as_slice() else { return None; };
            let Expr::Binary(test) = guard.cond.as_ref() else { return None; };
            let [Stmt::Expr(Expr::Return(ret), _)] =
                guard.then_branch.stmts.as_slice() else { return None; };
            let Expr::Path(error) = unary_argument(ret.expr.as_deref()?)? else {
                return None;
            };
            (result, Some(number(&test.right)?),
                Some(error.path.segments.last()?.ident.to_string()), Offset::U64ToI64)
        }
        result => (result, None, None, Offset::SignedIdentity),
    };
    let Expr::Tuple(tuple) = result else { return None; };
    if tuple.elems.len() != 2 { return None; }
    let word = number(&tuple.elems[1])?;
    Some(SeekOrigin { from, word, offset, maximum, above_maximum })
}
