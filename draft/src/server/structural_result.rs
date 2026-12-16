//! Resolve a named structural Result and lower its checked record moves.
use super::{changes, native, native_constant, native_record, validation, Package, Result};
use llmlang_spg::{
    canonical_ast::BodyType,
    constant::Declaration as Constant,
    named_function_text::NamedFunctionText,
    structure_layout::{unit_enum_geometry, ExactLayout},
    FunctionSignature,
};
use serde_json::Value;
use std::collections::BTreeMap;

pub(super) fn check_payloads(package: &Package, typed: &Value) -> Result<()> {
    let payloads = typed["result"]["result"]
        .as_array()
        .ok_or_else(|| validation("missing structural Result payloads"))?;
    for (position, payload) in payloads.iter().enumerate() {
        if let Some(pin) = payload["struct_impl_hash"].as_str() {
            native_record::declaration(package, pin)?;
        } else if let Some(pin) = payload["constant_hash"].as_str() {
            if !matches!(
                native_constant::declaration(package, pin)?,
                Constant::Enum { .. }
            ) {
                return Err(validation(
                    "structural Result constant payload must be an exact enum",
                ));
            }
        } else if payload != "Unit" || position != 0 {
            return Err(validation("unsupported structural Result payload"));
        }
    }
    Ok(())
}

pub(super) fn check_moves(
    package: &Package,
    signature: &FunctionSignature,
    provided: &str,
    text: &NamedFunctionText,
    target: native::Target<'_>,
) -> Result<BTreeMap<String, ExactLayout>> {
    check_payloads(package, &signature.typed)?;
    text.record_outcome_signature(signature)
        .map_err(validation)?;
    changes::check_exact_function_contract(package, provided)?;
    if package.tables["contract_rules"]
        .values()
        .any(|rule| rule["contract_hash"] == provided)
    {
        return Err(validation(
            "structural Result moves require an empty provided contract",
        ));
    }
    let envelope = text
        .record_outcome_body()
        .map_err(validation)?
        .ok_or_else(|| validation("missing structural Result move body"))?;
    let BodyType::Result(ok, err) = &envelope.body.result else {
        return Err(validation("missing structural Result types"));
    };
    let layouts = changes::exact_layouts(package, &[])?;
    let mut selected = BTreeMap::new();
    for (payload, ty) in signature.typed["result"]["result"]
        .as_array()
        .expect("checked Result")
        .iter()
        .zip([ok, err])
    {
        let pin = payload["struct_impl_hash"]
            .as_str()
            .expect("named record outcome");
        let declaration = native_record::declaration(package, pin)?;
        if declaration.resource.is_some()
            || declaration.cleanup.is_some()
            || declaration.contract_hash.is_some()
        {
            return Err(validation(
                "owned Result requires its verified unified resource cleanup path",
            ));
        }
        if target != native::LINUX_X86_64 {
            return Err(validation(
                "structural Result record moves require explicit Linux x86-64 scope",
            ));
        }
        let BodyType::Record(type_hash) = ty.as_ref() else {
            return Err(validation("expected exact structural Result record type"));
        };
        let row = package.tables["structure_types"]
            .get(type_hash)
            .ok_or_else(|| validation("missing exact structural Result type"))?;
        let layout = row["layout_hash"]
            .as_str()
            .and_then(|id| layouts.get(id))
            .ok_or_else(|| validation("missing exact structural Result layout"))?;
        let abi = layout.target_abi_profile();
        if abi.abi != llmlang_spg::LINUX_X86_64_C_ABI || abi.version != 1 {
            return Err(validation(
                "structural Result requires the Linux x86-64 SysV layout",
            ));
        }
        let host = ExactLayout::derive_record_with_enums(
            pin,
            &declaration,
            layout.target_abi_profile().clone(),
            Default::default(),
            |_| None,
            |pin| {
                package.tables["constants"]
                    .get(pin)
                    .map(|row| unit_enum_geometry(pin, row))
                    .transpose()
            },
        )
        .map_err(validation)?;
        if layout != &host || layout.type_hash().map_err(validation)? != *type_hash {
            return Err(validation(
                "structural Result type does not match the declared host layout",
            ));
        }
        selected.insert(pin.to_owned(), host);
    }
    Ok(selected)
}

pub(super) struct CheckedRow {
    pub body: syn::Block,
    pub layouts: BTreeMap<String, ExactLayout>,
}

pub(super) fn checked_row(package: &Package, row: &Value) -> Result<Option<CheckedRow>> {
    let signature = package.function_signature(row).map_err(validation)?;
    if !signature.typed["result"]["result"].is_array() || row["named_text"].is_null() {
        return Ok(None);
    }
    let text: NamedFunctionText =
        serde_json::from_value(row["named_text"].clone()).map_err(validation)?;
    if text.record_outcome_body().map_err(validation)?.is_none() {
        return Ok(None);
    }
    let provided = row["provided_contract_hash"]
        .as_str()
        .ok_or_else(|| validation("missing structural Result contract"))?;
    let target = llmlang_spg::target_scope(row).map_err(validation)?;
    let layouts = check_moves(package, &signature, provided, &text, target)?;
    let mut block: syn::Block = syn::parse_str(&text.text).map_err(validation)?;
    // The named locals carry the checked TypeHash. Rust's record symbol
    // uses the corresponding declaration pin, after the layout check.
    let payloads = signature.typed["result"]["result"]
        .as_array()
        .expect("checked Result");
    for (statement, payload) in block.stmts.iter_mut().zip(payloads) {
        let syn::Stmt::Local(local) = statement else {
            unreachable!("checked record move")
        };
        let syn::Pat::Type(typed) = &mut local.pat else {
            unreachable!("checked record type")
        };
        let symbol = native_record::symbol(
            payload["struct_impl_hash"]
                .as_str()
                .expect("checked payload"),
        );
        typed.ty = Box::new(syn::parse_quote!(#symbol));
    }
    Ok(Some(CheckedRow {
        body: block,
        layouts,
    }))
}
