//! Verify and lower one fallible reservation before the caller can write output.
use super::{changes, native, unified_source, validation, Package, Result};
use llmlang_spg::{named_function_text::NamedFunctionText, FunctionSignature};
use serde_json::Value;
use syn::{parse_quote, Block, Ident};

pub(super) fn check_contract(
    package: &Package,
    contract: &str,
    target: native::Target<'_>,
) -> Result<()> {
    changes::check_exact_function_contract(package, contract)?;
    let empty = changes::contract_identity(
        &package.manifest,
        "function",
        &Value::Null,
        std::iter::empty(),
    )?;
    if target != native::LINUX_X86_64 || contract != empty {
        return Err(validation(
            "fallible byte reservation requires Linux x86-64 and the empty provided contract",
        ));
    }
    Ok(())
}

pub(super) fn check_intrinsic(package: &Package, catalog: &native::Catalog) -> Result<()> {
    if !native::collection_operation_is_intrinsic(
        "allocation::try_values",
        &package.manifest.language_version,
        catalog,
    ) {
        return Err(validation(
            "fallible byte reservation requires unshadowed allocation::try_values",
        ));
    }
    Ok(())
}

pub(super) fn check_row(
    package: &Package,
    row: &Value,
    declaration: &FunctionSignature,
) -> Result<()> {
    let contract = row["provided_contract_hash"]
        .as_str()
        .ok_or_else(|| validation("missing fallible byte reservation contract"))?;
    check_contract(
        package,
        contract,
        llmlang_spg::target_scope(row).map_err(validation)?,
    )?;
    let text: NamedFunctionText = serde_json::from_value(row["named_text"].clone())?;
    let (printed, body) =
        NamedFunctionText::from_byte_reservation(&text.text, declaration).map_err(validation)?;
    if printed != text || body != unified_source::decode_row(package, row)? {
        return Err(validation(
            "named fallible byte reservation differs from the checked body",
        ));
    }
    Ok(())
}

pub(super) fn lower(
    package: &Package,
    row: &Value,
    declaration: &FunctionSignature,
    catalog: &native::Catalog,
) -> Result<Block> {
    check_row(package, row, declaration)?;
    check_intrinsic(package, catalog)?;
    let parameter = |index: usize| -> Result<Ident> {
        let name = declaration.typed["parameters"][index]["name"]
            .as_str()
            .ok_or_else(|| validation("missing fallible byte reservation parameter"))?;
        syn::parse_str(name).map_err(validation)
    };
    let capacity = parameter(0)?;
    let failure = parameter(1)?;
    // USize is u64 on this exact Linux target, where usize is also 64 bits.
    // The intrinsic returns an empty owner with the requested capacity on
    // success. Refusal carries only the caller's error and exposes no owner.
    Ok(parse_quote!({
        Ok(match crate::llmlang_allocate_values::<u8>(#capacity as usize) {
            Some(owner) => Ok(owner),
            None => Err(#failure),
        })
    }))
}
