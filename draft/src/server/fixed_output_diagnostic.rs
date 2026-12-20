//! Refusal-only layout and lexical address diagnostic for an fstat proposal.
use crate::{native, validation, Package, Result};
use llmlang_spg::{structure_layout::admit_unified_structure_rows, FunctionSignature};
use quote::ToTokens;
use serde_json::json;
use syn::{ext::IdentExt, parse_quote, Block, Expr, ExprLit, Ident, Lit, Pat, Stmt};

const STAT_TYPE: &str = "c8b0e534d0afe8766c7d85b3cdc089ed2bee2b91bfd6657302cb14e12655107d";
const RAW_ARGUMENT: usize = 1;
const LINUX_X86_64_ARGUMENTS: [&str; 6] = ["rdi", "rsi", "rdx", "r10", "r8", "r9"];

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
            if number.base10_parse::<u16>().ok() == Some(5))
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
    let expected: Block = parse_quote!({
        let mut #local = [0u64; 18];
        builtin::syscall(5, #descriptor, &mut #local)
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
    let (_, stride, alignment) = llmlang_spg::c_scalar_type("U64")
        .ok_or_else(|| validation("fstat diagnostic requires native U64 array geometry"))?;
    let capacity = stride
        .checked_mul(18)
        .ok_or_else(|| validation("fstat diagnostic array extent overflow"))?;
    let geometry = layout.geometry();
    if capacity != geometry.size || alignment != geometry.alignment {
        return Err(validation(
            "fstat preflight array and target layout have different geometry",
        ));
    }
    let report = json!({
        "status": "REFUSED_MISSING_ACTIVE_PROVIDER_PREMISE",
        "scope": "AUTHORED_LEXICAL_LAYOUT_DIAGNOSTIC",
        "target": {"arch": target.0, "os": target.1},
        "syscall_number": 5,
        "layout_candidate": {
            "type_hash": STAT_TYPE,
            "layout_hash": layout_hash,
            "size_bytes": geometry.size,
            "alignment_bytes": geometry.alignment,
        },
        "output": {
            "raw_argument": RAW_ARGUMENT,
            "register": LINUX_X86_64_ARGUMENTS[RAW_ARGUMENT],
            "operand": "WHOLE_EXCLUSIVE_LOCAL_ARRAY",
            "element_type": "U64",
            "element_count": 18,
            "capacity_bytes": capacity,
            "natural_alignment_bytes": alignment,
            "offset_bytes": 0,
        },
    });
    Err(
        validation("ordinary fixed output requires reviewed provider and caller evidence")
            .with_verification(json!({"fixed_output_operand": report})),
    )
}
