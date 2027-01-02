//! Compose the two already checked DecimalDigits operations through their bindings.
use super::{
    changes::{self, required_contract}, native,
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

/// Use the same declaration order as the suffix proof, most significant first.
/// One byte for each possible decimal position in the unsigned input.
pub(super) fn digit_contract(package: &Package, record: &str, input: &str) -> Result<String> {
    let fields = super::suffix_proof::byte_fields(package, record)?
        .filter(|fields| fields.len() == (u64::MAX.ilog10() + 1) as usize)
        .ok_or_else(|| validation("decimal U64 requires one byte field per digit"))?;
    let quotient = |power| {
        if power == 0 {
            input.to_owned()
        } else {
            format!("({input} / {})", 10u64.pow(power))
        }
    };
    let rules = fields
        .iter()
        .zip((0..=u64::MAX.ilog10()).rev())
        .map(|(field, power)| {
            if power == u64::MAX.ilog10() {
                format!("{field} = {} + 48", quotient(power))
            } else {
                format!(
                    "{field} = {} - {} * 10 + 48",
                    quotient(power),
                    quotient(power + 1)
                )
            }
        })
        .collect::<Vec<_>>();
    Ok(format!("record_result({})", rules.join(", ")))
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
        || llmlang_spg::target_scope(row).map_err(validation)? != native::LINUX_X86_64
    {
        return Err(validation(format!(
            "changed exact {name} provider contract or scope"
        )));
    }
    if row["function_signature_hash"] != interface["function_signature_hash"] {
        llmlang_spg::signature_bindings::check_binding(
            package, interface, row, binding["version_hash"].as_str(), native::LINUX_X86_64,
        ).map_err(validation)?;
    }
    changes::check_exact_function_contract(package, contract)?;
    Ok(row)
}

pub(super) fn provider_paths(
    source: &str,
    paths: fn(&syn::Block) -> Option<[&syn::Path; 2]>,
) -> Result<[String; 2]> {
    let block = syn::parse_str(source).map_err(validation)?;
    Ok(paths(&block)
        .ok_or_else(|| validation("missing qualified decimal providers"))?
        .map(native::call_spelling))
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
    let [outer, inner] = provider_paths(source, llmlang_spg::canonical_ast::decimal_text::writer_paths)?;
    let writer = required_contract::local(package, &outer, |typed| {
        let [dst, digits] = required_contract::parameters(typed)?;
        Ok(format!("writes_trimmed_record_suffix({dst}, {digits}, 48)"))
    })?;
    let constructor = required_contract::local(package, &inner, |typed| {
        let [input] = required_contract::parameters(typed)?;
        let record = typed["result"]["struct_impl_hash"]
            .as_str()
            .ok_or_else(|| validation("decimal constructor must return its exact record"))?;
        digit_contract(package, record, input)
    })?;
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
            RecordCallSignature {
                parameters: vec![BodyType::Scalar(ScalarType::U64)],
                result: record_type,
            },
        ),
    ]
    .into_iter()
    .map(|(row, signature)| ScalarReference::RecordDirect {
        reference: DirectCall {
            impl_hash: row["impl_hash"]
                .as_str()
                .expect("checked provider pin")
                .into(),
            required_contract_hash: row["provided_contract_hash"]
                .as_str()
                .expect("checked provider contract")
                .into(),
        },
        signature,
    })
    .collect();
    NamedFunctionText::from_decimal_write(source, signature, references).map_err(validation)
}

pub(super) fn checked_calls(package: &Package, row: &Value) -> Result<Option<[ResolvedCall; 2]>> {
    // Other operations also carry typed direct calls. Only a matching
    // prototype can be a decimal composition. Recheck both calls below.
    if !row["named_text"]["scalar_references"].as_array().is_some_and(|references| {
        references.iter().any(|reference| reference["kind"] == "record_direct")
    }) {
        return Ok(None);
    }
    let signature = package.function_signature(row).map_err(validation)?;
    if !NamedFunctionText::decimal_write_signature(&signature) {
        return Ok(None);
    }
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
    row: &Value,
    catalog: &native::Catalog,
    calls: [ResolvedCall; 2],
) -> Result<Vec<ResolvedCall>> {
    select_decimal_bindings(package, row, catalog, calls, llmlang_spg::canonical_ast::decimal_text::writer_paths)
}

pub(super) fn select_decimal_bindings(
    package: &Package,
    row: &Value,
    catalog: &native::Catalog,
    calls: [ResolvedCall; 2],
    paths: fn(&syn::Block) -> Option<[&syn::Path; 2]>,
) -> Result<Vec<ResolvedCall>> {
    let source = row["named_text"]["text"].as_str()
        .ok_or_else(|| validation("missing decimal source"))?;
    let [first, second] = provider_paths(source, paths)?;
    select_named_bindings(package, catalog, calls, [
        changes::selected_local_name(catalog, &first)?,
        changes::selected_local_name(catalog, &second)?,
    ])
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

#[test]
fn decimal_contract_uses_the_suffix_field_order_and_requires_a_full_byte_record() {
    use serde_json::json;
    let mut package = Package::empty(llmlang_spg::Manifest {
        language_version: llmlang_spg::LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    });
    let mut fields: Vec<_> = (0..20).map(|i| json!({"name":format!("place{i}"),"type":"U8"})).collect();
    let mut build = |fields: &[Value]| {
        package.tables.get_mut("structures").unwrap().insert("digits".into(), json!({
            "canonical_declaration":{
                "name":"Column","fields":fields,"parents":[],"copy_policy":"copyable"
            }
        }));
        digit_contract(&package, "digits", "count")
    };
    let predicate = build(&fields).unwrap();
    assert!(predicate.starts_with("record_result(place0 = (count / 10000000000000000000) + 48, "));
    assert!(predicate.ends_with("place19 = count - (count / 10) * 10 + 48)"));
    fields.swap(0, 1);
    assert_ne!(predicate, build(&fields).unwrap());
    assert!(build(&fields[1..]).is_err());
    fields[19]["type"] = json!("I8");
    assert!(build(&fields).is_err());
}
