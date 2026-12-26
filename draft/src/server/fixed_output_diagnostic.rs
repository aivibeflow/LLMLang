//! Refusal-only layout and lexical address diagnostic for stat and fstat proposals.
use crate::native::fixed_output_address::{self as address_plan, MetadataInput};

use crate::{native, validation, Package, Result};
use llmlang_spg::{
    canonical_ast::{dependent_call::scoped_abi_prototype, BodyType, ScalarType},
    structure_layout::admit_unified_structure_rows,
    FunctionSignature,
};
use quote::ToTokens;
use serde_json::json;
use syn::{ext::IdentExt, parse_quote, Block, Expr, ExprLit, Ident, Lit, LitInt, Pat, Stmt};

const STAT_TYPE: &str = "c8b0e534d0afe8766c7d85b3cdc089ed2bee2b91bfd6657302cb14e12655107d";

/// Recognize only the private, count-less metadata proposals. A checked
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
    if call.func.to_token_stream().to_string() != raw.to_token_stream().to_string() {
        return Ok(());
    }
    let Some(Expr::Lit(ExprLit {
        lit: Lit::Int(number),
        ..
    })) = call.args.first()
    else {
        return Ok(());
    };
    let Some(kind) = number
        .base10_parse::<u16>()
        .ok()
        .and_then(MetadataInput::from_number)
    else {
        return Ok(());
    };
    if target != native::LINUX_X86_64 {
        return Err(validation(
            "fixed output diagnostic requires Linux x86-64 scope",
        ));
    }
    let (operation, type_name, input_type) = match kind {
        MetadataInput::Descriptor => ("fstat", "U32", BodyType::Scalar(ScalarType::U32)),
        MetadataInput::Pathname => ("stat", "CString", BodyType::ScopedCString),
    };
    let bad_signature = || {
        validation(format!(
            "{operation} preflight requires a single {type_name} input and an I64 status"
        ))
    };
    let parameters = signature.typed["parameters"]
        .as_array()
        .ok_or_else(bad_signature)?;
    let [input] = parameters.as_slice() else {
        return Err(bad_signature());
    };
    let name = input["name"].as_str().ok_or_else(|| {
        validation(format!(
            "{operation} preflight requires a named {type_name} parameter"
        ))
    })?;
    let expected_signature = format!("({name}: {type_name}) -> I64");
    let prototype = scoped_abi_prototype(signature).map_err(validation)?;
    if llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?
        != expected_signature
        || !prototype.is_some_and(|prototype| {
            prototype.parameters == [input_type] && prototype.result == ScalarType::I64
        })
    {
        return Err(bad_signature());
    }
    let input: Ident = syn::parse_str(name).map_err(validation)?;

    let bad_source = || {
        validation(format!("{operation} preflight requires a fresh whole mutable U64 array reborrow and no count word"))
    };
    let [Stmt::Local(storage), _] = body.stmts.as_slice() else {
        return Err(bad_source());
    };
    let Pat::Ident(place) = &storage.pat else {
        return Err(bad_source());
    };
    let local = &place.ident;
    if local.unraw() == input.unraw() {
        return Err(bad_source());
    }
    // Compare every token including the typed initialization and the order
    // of evaluation. The sole earlier binding is the typed input parameter.
    // The fresh adjacent array cannot share its origin or escape before use.
    let elements = LitInt::new(&address_plan::ARRAY_ELEMENTS.to_string(), local.span());
    let number = LitInt::new(&kind.syscall_number().to_string(), local.span());
    let expected: Block = parse_quote!({
        let mut #local = [0u64; #elements];
        builtin::syscall(#number, #input, &mut #local)
    });
    if body.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(bad_source());
    }

    let layouts = admit_unified_structure_rows(&package.tables).map_err(validation)?;
    let row = package.tables["structure_types"]
        .get(STAT_TYPE)
        .ok_or_else(|| {
            validation(format!(
                "{operation} preflight requires the exact staged unbound stat layout"
            ))
        })?;
    let layout_hash = row["layout_hash"].as_str().ok_or_else(|| {
        validation(format!(
            "{operation} preflight requires the exact staged unbound stat layout"
        ))
    })?;
    let layout = layouts.get(layout_hash).ok_or_else(|| {
        validation(format!(
            "{operation} preflight requires the exact staged unbound stat layout"
        ))
    })?;
    if package.tables["structure_bindings"]
        .values()
        .any(|row| row["type_hash"] == STAT_TYPE)
    {
        return Err(validation(
            "fstat preflight requires the exact staged unbound stat layout",
        ));
    }
    let plan =
        address_plan::FixedOutputAddressPlan::from_metadata_array(kind, &input, local, layout)?;
    let report = plan.refusal_report();
    Err(
        validation("ordinary fixed output requires reviewed provider and caller evidence")
            .with_verification(json!({"fixed_output_operand": report})),
    )
}
