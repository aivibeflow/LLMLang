//! Refusal-only layout and lexical address diagnostic for an fstat proposal.
#[path = "fixed_output_diagnostic/address_plan.rs"]
mod address_plan;

use crate::{native, validation, Package, Result};
use llmlang_spg::{structure_layout::admit_unified_structure_rows, FunctionSignature};
use quote::ToTokens;
use serde_json::json;
use syn::{ext::IdentExt, parse_quote, Block, Expr, ExprLit, Ident, Lit, LitInt, Pat, Stmt};

const STAT_TYPE: &str = "c8b0e534d0afe8766c7d85b3cdc089ed2bee2b91bfd6657302cb14e12655107d";

/// Recognize only the private, count-less fstat-shaped proposal. A checked
/// candidate still returns an error and leaves all function and binding rows
/// untouched. Unrelated bodies stay on their existing authoring paths.
pub(super) fn check(
    package: &Package,
    signature: &FunctionSignature,
    source: &str,
    target: native::Target<'_>,
) -> Result<()> {
    let Ok(body) = syn::parse_str::<Block>(source) else {
        return Ok(());
    };
    let Some(Stmt::Expr(Expr::Call(call), None)) = body.stmts.last() else {
        return Ok(());
    };
    let raw: Expr = parse_quote!(builtin::syscall);
    if call.func.to_token_stream().to_string() != raw.to_token_stream().to_string()
        || !matches!(call.args.first(), Some(Expr::Lit(ExprLit { lit: Lit::Int(number), .. }))
            if number.base10_parse::<u16>().ok() == Some(address_plan::FSTAT_NUMBER))
    {
        return Ok(());
    }
    if target != native::LINUX_X86_64 {
        return Err(validation(
            "fixed output diagnostic requires Linux x86-64 scope",
        ));
    }
    let parameters = signature.typed["parameters"].as_array().ok_or_else(|| {
        validation("fstat preflight requires a single U32 input and an I64 status")
    })?;
    let [descriptor] = parameters.as_slice() else {
        return Err(validation(
            "fstat preflight requires a single U32 input and an I64 status",
        ));
    };
    let name = descriptor["name"]
        .as_str()
        .ok_or_else(|| validation("fstat preflight requires a named descriptor parameter"))?;
    let expected_signature = format!("({name}: U32) -> I64");
    if llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?
        != expected_signature
    {
        return Err(validation(
            "fstat preflight requires a single U32 input and an I64 status",
        ));
    }
    let descriptor: Ident = syn::parse_str(name).map_err(validation)?;

    let bad_source = || {
        validation(
            "fstat preflight requires a fresh whole mutable U64 array reborrow and no count word",
        )
    };
    let [Stmt::Local(storage), _] = body.stmts.as_slice() else {
        return Err(bad_source());
    };
    let Pat::Ident(place) = &storage.pat else {
        return Err(bad_source());
    };
    let local = &place.ident;
    if local.unraw() == descriptor.unraw() {
        return Err(bad_source());
    }
    // Compare every token including the typed initialization and the order
    // of evaluation. The sole older input is a U32 scalar. The fresh,
    // adjacent array cannot have another reachable source-level loan.
    let elements = LitInt::new(&address_plan::ARRAY_ELEMENTS.to_string(), local.span());
    let number = LitInt::new(&address_plan::FSTAT_NUMBER.to_string(), local.span());
    let expected: Block = parse_quote!({
        let mut #local = [0u64; #elements];
        builtin::syscall(#number, #descriptor, &mut #local)
    });
    if body.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(bad_source());
    }

    let layouts = admit_unified_structure_rows(&package.tables).map_err(validation)?;
    let row = package.tables["structure_types"]
        .get(STAT_TYPE)
        .ok_or_else(|| {
            validation("fstat preflight requires the exact staged unbound stat layout")
        })?;
    let layout_hash = row["layout_hash"].as_str().ok_or_else(|| {
        validation("fstat preflight requires the exact staged unbound stat layout")
    })?;
    let layout = layouts.get(layout_hash).ok_or_else(|| {
        validation("fstat preflight requires the exact staged unbound stat layout")
    })?;
    if package.tables["structure_bindings"]
        .values()
        .any(|row| row["type_hash"] == STAT_TYPE)
    {
        return Err(validation(
            "fstat preflight requires the exact staged unbound stat layout",
        ));
    }
    let plan = address_plan::FixedOutputAddressPlan::from_fstat_array(&descriptor, local, layout)?;
    let report = plan.refusal_report();
    Err(
        validation("ordinary fixed output requires reviewed provider and caller evidence")
            .with_verification(json!({"fixed_output_operand": report})),
    )
}
