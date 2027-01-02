//! Refusal-only layout and lexical address diagnostic for stat and fstat proposals.
use crate::native::fixed_output_address::{self as address_plan, MetadataInput};

use crate::{native, validation, Package, Result};
use llmlang_spg::{
    canonical_ast::{binding_ident, dependent_call::scoped_abi_prototype, BodyType, ScalarType},
    structure_layout::{admit_unified_structure_rows, ExactLayout, TargetAbiProfile},
    FunctionSignature,
};
use quote::ToTokens;
use serde_json::json;
use syn::{Block, Expr, ExprLit, Ident, Lit, Pat, Stmt};

fn staged_layout(package: &Package, schema: &str, operation: &str) -> Result<ExactLayout> {
    let missing = || validation(format!(
        "{operation} preflight requires the exact staged unbound stat layout"
    ));
    let layouts = admit_unified_structure_rows(&package.tables).map_err(validation)?;
    let schema: serde_json::Value = serde_json::from_str(schema)?;
    let profile: TargetAbiProfile = serde_json::from_value(schema["profile"].clone())?;
    let mut expected = schema["declaration"].clone();
    let mut selected = None;
    for (pin, row) in &package.tables["structure_types"] {
        let layout = layouts.get(row["layout_hash"].as_str().ok_or_else(missing)?)
            .ok_or_else(missing)?;
        if layout.target_abi_profile() != &profile {
            continue;
        }
        let key = layout.declaration_hash();
        let declaration = &package.tables["structures"][key]["canonical_declaration"];
        expected["name"] = declaration["name"].clone();
        if *declaration != expected {
            continue;
        }
        // Admission has already rederived every declaration, layout and
        // TypeHash. Require default field options too, including byte order.
        let typed = serde_json::from_value(declaration.clone())?;
        let native = ExactLayout::derive_record(
            key, &typed, profile.clone(), Default::default(), |_| None,
        ).map_err(validation)?;
        if *layout != native {
            continue;
        }
        if selected.is_some() || package.tables["structure_bindings"].values()
            .any(|binding| binding["type_hash"].as_str() == Some(pin.as_str()))
        {
            return Err(missing());
        }
        selected = Some(native);
    }
    selected.ok_or_else(missing)
}

// Parentheses preserve the place and evaluation order. Attributes, casts,
// indexing and arbitrary expressions have no such rule in this diagnostic.
fn operand(mut expr: &Expr) -> &Expr {
    while let Expr::Paren(paren) = expr {
        if !paren.attrs.is_empty() {
            break;
        }
        expr = &paren.expr;
    }
    expr
}

fn refers_to(expr: &Expr, binding: &Ident) -> bool {
    matches!(operand(expr), Expr::Path(path)
        if path.attrs.is_empty() && path.qself.is_none() && path.path.is_ident(binding))
}

fn unsigned_literal(expr: &Expr, suffix: &str, value: u64) -> bool {
    matches!(operand(expr), Expr::Lit(ExprLit { attrs, lit: Lit::Int(n) })
        if attrs.is_empty() && n.suffix() == suffix && n.base10_parse::<u64>().ok() == Some(value))
}

/// A fresh array with no intervening statements has no aliases. The raw
/// operation must receive its entire exclusive loan in the output slot.
fn array_loan<'a>(body: &'a Block, input: &Ident, number: u16) -> Option<&'a Ident> {
    let [Stmt::Local(storage), Stmt::Expr(Expr::Call(call), None)] = body.stmts.as_slice() else {
        return None;
    };
    let Pat::Ident(place) = &storage.pat else { return None };
    let local = &place.ident;
    if !storage.attrs.is_empty() || !place.attrs.is_empty() || place.mutability.is_none()
        || place.by_ref.is_some() || place.subpat.is_some() || local == input
        || binding_ident(&local.to_string()).is_none() || !call.attrs.is_empty()
    {
        return None;
    }
    let init = storage.init.as_ref()?;
    let Expr::Repeat(repeat) = operand(&init.expr) else { return None };
    if init.diverge.is_some() || !repeat.attrs.is_empty()
        || !unsigned_literal(&repeat.expr, "u64", 0)
        || !unsigned_literal(&repeat.len, "", address_plan::StatWords::current().ok()?.elements)
    {
        return None;
    }
    let mut args = call.args.iter();
    if !unsigned_literal(args.next()?, "", number.into()) || !refers_to(args.next()?, input) {
        return None;
    }
    let Expr::Reference(loan) = operand(args.next()?) else { return None };
    (args.next().is_none() && loan.attrs.is_empty() && loan.mutability.is_some()
        && refers_to(&loan.expr, local)).then_some(local)
}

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
    let Expr::Path(raw) = call.func.as_ref() else { return Ok(()) };
    let path = raw.to_token_stream().to_string().replace(' ', "");
    if raw.qself.is_some() || !raw.attrs.is_empty() || llmlang_spg::primitive::operation_path(&path) != Some("syscall") {
        return Ok(());
    }
    let Some(Expr::Lit(ExprLit {
        lit: Lit::Int(number),
        ..
    })) = call.args.first()
    else {
        return Ok(());
    };
    let Some(contract) = number
        .base10_parse::<u16>()
        .ok()
        .and_then(address_plan::MetadataOperation::resolve)
    else {
        return Ok(());
    };
    if target != native::LINUX_X86_64 {
        return Err(validation(
            "fixed output diagnostic requires Linux x86-64 scope",
        ));
    }
    let operation = contract.name;
    let (type_name, input_type) = match contract.input {
        MetadataInput::Descriptor => ("U32", BodyType::Scalar(ScalarType::U32)),
        MetadataInput::Pathname => ("CString", BodyType::ScopedCString),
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
    // Validate the closed signature schema before projecting the operand roles.
    llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?;
    let prototype = scoped_abi_prototype(signature).map_err(validation)?;
    if input["type"] != type_name || signature.typed["result"] != "I64"
        || !prototype.is_some_and(|prototype| {
            prototype.parameters == [input_type] && prototype.result == ScalarType::I64
        })
    {
        return Err(bad_signature());
    }
    let input = binding_ident(name).ok_or_else(bad_signature)?;

    let bad_source = || {
        validation(format!("{operation} preflight requires a fresh whole mutable U64 array reborrow and no count word"))
    };
    let local = array_loan(&body, &input, contract.number).ok_or_else(bad_source)?;

    let layout = staged_layout(package, address_plan::STAT_ABI, operation)?;
    let plan =
        address_plan::FixedOutputAddressPlan::from_metadata_array(&contract, &input, local, &layout)?;
    let report = plan.refusal_report();
    Err(
        validation("ordinary fixed output requires reviewed provider and caller evidence")
            .with_verification(json!({"fixed_output_operand": report})),
    )
}
