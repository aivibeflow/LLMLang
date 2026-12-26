//! Compose the two already checked DecimalDigits operations through their bindings.
use super::{
    changes, native,
    obligations::{ResolvedBinding, ResolvedCall},
    structural_result, validation, Package, Result,
};
use llmlang_spg::{
    canonical_ast::{
        AstEnvelope, BodyType, BorrowRole, DirectCall, RecordCallSignature, ScalarType,
    },
    named_function_text::{NamedFunctionText, ScalarReference},
    FunctionSignature,
};
use serde_json::Value;

const WRITER: &str = "stdlib.write_decimal_digits";
const CONSTRUCTOR: &str = "stdlib.decimal_digits";
const WRITER_CONTRACT: &str = "40c9a35a794d8f2f0ced272f2fb4c5f4653fee5c9e72d85bc9dd7273a8aaa3e7";
const CONSTRUCTOR_CONTRACT: &str =
    "7acae13825412d0d98d8332c2dd50b2339bfc4d554834df08611aeb393b0a2f7";

pub(super) fn applies(row: &Value) -> bool {
    // Byte programs and startup dispatch also use typed direct calls.
    // Their own projections check the complete ordered reference lists.
    row["canonical_body"]["body"]["kind"] != llmlang_spg::canonical_ast::byte_program::KIND
        && !super::stream_dispatch::covers(row)
        && !super::startup_frame::ordinary_output::covers(row)
        && !super::startup_frame::ordinary_launcher::covers(row)
        && !super::decimal_text::applies(row)
        && super::owned_text::form(row).is_none()
        && row["named_text"]["scalar_references"]
        .as_array()
        .is_some_and(|references| {
            references
                .iter()
                .any(|reference| reference["kind"] == "record_direct")
        })
}

pub(super) fn provider<'a>(package: &'a Package, name: &str, contract: &str) -> Result<&'a Value> {
    let table = &package.tables;
    let mut matches = table["bindings"].values().filter_map(|binding| {
        let interface = table["interfaces"].get(binding["interface_hash"].as_str()?)?;
        (interface["name"] == name
            && interface["public_contract_hash"] == contract
            && binding["arch"] == "x86_64"
            && binding["os"] == "linux")
            .then_some((binding, interface))
    });
    let (binding, interface) = matches
        .next()
        .ok_or_else(|| validation(format!("missing exact {name} binding")))?;
    if matches.next().is_some() {
        return Err(validation(format!("ambiguous exact {name} binding")));
    }
    let pin = binding["impl_hash"]
        .as_str()
        .ok_or_else(|| validation("missing decimal provider pin"))?;
    let row = table["functions"]
        .get(pin)
        .ok_or_else(|| validation("missing bound decimal provider row"))?;
    if row["impl_hash"] != pin
        || row["provided_contract_hash"] != contract
        || row["function_signature_hash"] != interface["function_signature_hash"]
        || llmlang_spg::target_scope(row).map_err(validation)? != native::LINUX_X86_64
    {
        return Err(validation(format!(
            "changed exact {name} provider contract or scope"
        )));
    }
    changes::check_exact_function_contract(package, contract)?;
    Ok(row)
}

pub(super) fn project(
    package: &Package,
    signature: &FunctionSignature,
    provided: &str,
    source: &str,
    target: native::Target<'_>,
) -> Result<(NamedFunctionText, AstEnvelope)> {
    if target != native::LINUX_X86_64 || !NamedFunctionText::decimal_write_signature(signature) {
        return Err(validation(
            "decimal write composition requires its exact Linux signature",
        ));
    }
    changes::check_exact_function_contract(package, provided)?;
    if package.tables["contract_rules"]
        .values()
        .any(|rule| rule["contract_hash"] == provided)
    {
        return Err(validation(
            "decimal write composition requires its original empty contract",
        ));
    }
    let writer = provider(package, WRITER, WRITER_CONTRACT)?;
    let constructor = provider(package, CONSTRUCTOR, CONSTRUCTOR_CONTRACT)?;
    let signature_writer = package
        .function_signature(writer)
        .map_err(validation)?
        .typed;
    let signature_constructor = package
        .function_signature(constructor)
        .map_err(validation)?
        .typed;
    let record = signature_constructor["result"]["struct_impl_hash"]
        .as_str()
        .ok_or_else(|| validation("decimal constructor must return its exact record"))?;
    let writer_record =
        llmlang_spg::named_function_text::record_suffix_parameters(&signature_writer)
            .map(|(_, _, pin)| pin)
            .ok_or_else(|| validation("decimal writer needs its exact suffix signature"))?;
    if writer_record != record
        || signature_constructor["parameters"]
            .as_array()
            .is_none_or(|params| !matches!(params.as_slice(), [value] if value["type"] == "U64"))
    {
        return Err(validation(
            "decimal writer and constructor must agree on the owned record",
        ));
    }
    let constructor_checked = structural_result::checked_row(package, constructor)?
        .ok_or_else(|| validation("decimal constructor must carry its checked named body"))?;
    let writer_checked = structural_result::checked_row(package, writer)?
        .ok_or_else(|| validation("decimal writer must carry its checked named suffix body"))?;
    let layout = constructor_checked
        .layouts
        .get(record)
        .filter(|layout| writer_checked.layouts.get(record) == Some(*layout))
        .ok_or_else(|| validation("decimal composition requires one exact record layout"))?;
    let record_type = BodyType::Record(layout.type_hash().map_err(validation)?);
    let references = [
        (
            writer,
            WRITER_CONTRACT,
            RecordCallSignature {
                parameters: vec![
                    BodyType::Sequence {
                        role: BorrowRole::Exclusive,
                        element: Box::new(BodyType::Scalar(ScalarType::U8)),
                    },
                    record_type.clone(),
                ],
                result: BodyType::Scalar(ScalarType::Usize),
            },
        ),
        (
            constructor,
            CONSTRUCTOR_CONTRACT,
            RecordCallSignature {
                parameters: vec![BodyType::Scalar(ScalarType::U64)],
                result: record_type,
            },
        ),
    ]
    .into_iter()
    .map(|(row, contract, signature)| ScalarReference::RecordDirect {
        reference: DirectCall {
            impl_hash: row["impl_hash"]
                .as_str()
                .expect("checked provider pin")
                .into(),
            required_contract_hash: contract.into(),
        },
        signature,
    })
    .collect();
    NamedFunctionText::from_decimal_write(source, signature, references).map_err(validation)
}

pub(super) fn checked_calls(package: &Package, row: &Value) -> Result<Option<[ResolvedCall; 2]>> {
    if !applies(row) {
        return Ok(None);
    }
    let signature = package.function_signature(row).map_err(validation)?;
    let text: NamedFunctionText = serde_json::from_value(row["named_text"].clone())?;
    let (expected, body) = project(
        package,
        &signature,
        row["provided_contract_hash"]
            .as_str()
            .ok_or_else(|| validation("missing decimal caller contract"))?,
        &text.text,
        llmlang_spg::target_scope(row).map_err(validation)?,
    )?;
    if text != expected || row["canonical_body"] != serde_json::to_value(body)? {
        return Err(validation(
            "stored decimal call does not match the exact selected bindings",
        ));
    }
    let [ScalarReference::RecordDirect {
        reference: writer, ..
    }, ScalarReference::RecordDirect {
        reference: constructor,
        ..
    }] = text.scalar_references.as_slice()
    else {
        return Err(validation("missing two exact decimal calls"));
    };
    Ok(Some([writer, constructor].map(|reference| ResolvedCall {
        callee_impl_hash: reference.impl_hash.clone(),
        required_contract_hash: reference.required_contract_hash.clone(),
        binding: None,
    })))
}

pub(super) fn select_bindings(
    package: &Package,
    catalog: &native::Catalog,
    calls: [ResolvedCall; 2],
) -> Result<Vec<ResolvedCall>> {
    select_named_bindings(package, catalog, calls, [WRITER, CONSTRUCTOR])
}

pub(super) fn select_named_bindings<const N: usize>(
    package: &Package, catalog: &native::Catalog, calls: [ResolvedCall; N], names: [&str; N],
) -> Result<Vec<ResolvedCall>> {
    calls.into_iter().zip(names)
        .map(|(mut call, name)| {
            let binding = catalog
                .get(name)
                .ok_or_else(|| validation(format!("missing selected {name} binding")))?;
            let (scope, implementation) =
                binding.select(native::LINUX_X86_64, &package.tables["functions"])?;
            if implementation != call.callee_impl_hash
                || binding.pin.required_contract_hash != call.required_contract_hash
                || scope != native::LINUX_X86_64
            {
                return Err(validation(format!("changed selected {name} binding")));
            }
            call.binding = Some(ResolvedBinding {
                target_arch: "x86_64".into(),
                target_os: "linux".into(),
                binding_arch: "x86_64".into(),
                binding_os: "linux".into(),
                provider_inputs_hash: None,
                interface: binding.pin.clone(),
            });
            Ok(call)
        })
        .collect()
}
