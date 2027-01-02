//! Check the linked ordinary validator in the exact Rust translation unit.

use super::{ordinary_rust, ordinary_vir, provider_native_correspondence};
use crate::{
    callable_source::validator_native_comparison::ordinary_candidate,
    hash, native,
    obligations::{CallsByCaller, ResolvedCall},
    validation, Package, Result,
};
use quote::{quote, ToTokens};
use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use syn::{Block, Item, Visibility};

#[derive(Default, Serialize)]
pub(crate) struct CheckedOutput {
    pub source_sha256: Option<String>,
    pub subjects: BTreeMap<String, Value>,
}

impl CheckedOutput {
    pub(crate) fn check_input(&self, source: &[u8], target: native::Target<'_>) -> Result<()> {
        if let Some(expected) = &self.source_sha256 {
            if target != native::LINUX_X86_64
                || *expected != format!("{:x}", Sha256::digest(source))
            {
                return Err(validation(
                    "Rust compiler input changed after ordinary validator linkage check",
                ));
            }
        }
        Ok(())
    }
}

pub(crate) fn lower(
    package: &Package,
    row: &Value,
    target: native::Target<'_>,
) -> Result<(Block, BTreeSet<ResolvedCall>)> {
    if target != native::LINUX_X86_64 {
        return Err(validation("ordinary frame validator requires Linux x86-64"));
    }
    let selected = ordinary_vir::reopen(package, row)?;
    let symbol = native::source_symbol(&selected.function.impl_hash);
    let item = ordinary_candidate(&selected.entry, &symbol)?;
    ordinary_rust::check(&selected.entry, &symbol, &item, &selected.providers)?;
    Ok((*item.block, selected.providers.into_iter().collect()))
}

pub(crate) fn check_error_context(file: &syn::File) -> Result<()> {
    let mut error_enums = file.items.iter().filter_map(|item| match item {
        Item::Enum(error) if error.ident == "LlmlangError" => Some(error),
        _ => None,
    });
    let expected_error = quote! {
        #[derive(Debug, PartialEq, Eq)]
        pub enum LlmlangError { ArithmeticOverflow, DivisionByZero, InvalidInput }
    };
    if !error_enums
        .next()
        .is_some_and(|item| item.to_token_stream().to_string() == expected_error.to_string())
        || error_enums.next().is_some()
        || file
            .attrs
            .iter()
            .any(|attr| attr.path().is_ident("no_implicit_prelude"))
    {
        return Err(validation(
            "ordinary checked Rust changed its result context",
        ));
    }
    Ok(())
}

pub(crate) fn check(
    package: &Package,
    source: &str,
    calls: &CallsByCaller,
    selected: &BTreeMap<String, String>,
    exports: &BTreeMap<&String, String>,
    target: native::Target<'_>,
) -> Result<CheckedOutput> {
    let mut output = CheckedOutput::default();
    let mut subjects = calls
        .keys()
        .filter_map(|implementation| {
            let row = package.tables["functions"].get(implementation)?;
            ordinary_vir::covers(row).then_some((implementation, row))
        })
        .peekable();
    if subjects.peek().is_none() {
        return Ok(output);
    }
    if target != native::LINUX_X86_64 {
        return Err(validation(
            "ordinary frame validator output requires Linux x86-64",
        ));
    }
    let file = syn::parse_file(source).map_err(validation)?;
    check_error_context(&file)?;
    let source_sha256 = format!("{:x}", Sha256::digest(source.as_bytes()));
    for (implementation, row) in subjects {
        let checked = ordinary_vir::check(package, row)?;
        let [capacity, layout, stride, reader] = &checked.providers;
        let graph = [
            (implementation, checked.providers.iter().cloned().collect()),
            (&capacity.callee_impl_hash, BTreeSet::new()),
            (
                &layout.callee_impl_hash,
                BTreeSet::from([stride.clone(), reader.clone()]),
            ),
            (&stride.callee_impl_hash, BTreeSet::new()),
            (&reader.callee_impl_hash, BTreeSet::new()),
        ];
        if graph
            .iter()
            .any(|(id, expected)| calls.get(*id) != Some(expected))
        {
            return Err(validation(
                "ordinary validator lost its exact linked provider closure",
            ));
        }
        let symbol = native::source_symbol(implementation);
        let symbols = checked
            .providers
            .each_ref()
            .map(|provider| native::source_symbol(&provider.callee_impl_hash));
        let item = provider_native_correspondence::one_item(&file, &symbol)?;
        for name in std::iter::once(&symbol).chain(&symbols) {
            if !file
                .items
                .iter()
                .any(|item| matches!(item, Item::Fn(function) if function.sig.ident == *name))
            {
                return Err(validation(
                    "ordinary validator requires the exact root-module bindings",
                ));
            }
        }
        let spelling = symbol.to_string();
        let selected_exports = selected
            .iter()
            .filter(|(_, id)| *id == implementation)
            .map(|(label, _)| label)
            .collect::<Vec<_>>();
        if selected_exports
            .iter()
            .any(|label| exports.get(*label) != Some(&spelling))
            || (!selected_exports.is_empty() && !matches!(item.vis, Visibility::Public(_)))
        {
            return Err(validation(
                "ordinary validator export lost its checked wrapper",
            ));
        }
        let rust = ordinary_rust::check(&checked.entry, &symbol, item, &checked.providers)?;
        if checked.item_digest != rust.item_digest {
            return Err(validation(
                "ordinary validator emitted item disagrees with the source subject",
            ));
        }
        let provider_rust = provider_native_correspondence::check(
            &file,
            source,
            &symbols,
            package,
            &checked.providers,
        )?;
        let subject = json!({
            "implementation_hash": implementation,
            "body_hash": row["body_hash"],
            "function_signature_hash": row["function_signature_hash"],
            "provided_contract_hash": row["provided_contract_hash"],
            "named_record_digest": checked.canonical_record_digest,
            "source_correspondence": checked.rust_digest,
            "validator_item": rust.item_digest,
            "provider_rust": provider_rust,
            "rust_sha256": source_sha256,
            "target": {"arch": target.0, "os": target.1},
            "resolved_calls": graph,
            "selected_exports": selected_exports,
        });
        output.subjects.insert(
            implementation.clone(),
            json!({
                "status": "CHECKED_LINKED_RUST",
                "digest": hash(&("llmlang-ordinary-validator-linked-output/v1", &subject))?,
                "subject": subject,
            }),
        );
    }
    output.source_sha256 = Some(source_sha256);
    Ok(output)
}

#[cfg(test)]
pub(crate) fn check_controls(owner: &str, package: &Package, row: &Value) -> Result<()> {
    use std::sync::Arc;

    super::ordinary_call_inventory::check_controls(&row["canonical_body"]);
    let implementation = row["impl_hash"].as_str().expect("ordinary validator pin");
    let target = native::LINUX_X86_64;
    let checked = ordinary_vir::check(package, row)?;
    let catalog = Arc::new(native::Catalog::new());
    let bindings = native::CallBindings {
        interfaces: checked
            .providers
            .iter()
            .map(|call| call.callee_impl_hash.clone())
            .chain([implementation.to_owned()])
            .map(|id| (id, catalog.clone()))
            .collect(),
        ..Default::default()
    };
    let label = format!("{owner}.validator");
    let selected = BTreeMap::from([(label.clone(), implementation.to_owned())]);
    let emit = |input: &Package| {
        native::lower(
            owner,
            input,
            &selected,
            &bindings,
            &BTreeMap::new(),
            target,
            None,
            None,
            None,
        )
    };
    let mut output = emit(package)?;
    let exports = BTreeMap::from([(&label, native::source_symbol(implementation).to_string())]);
    assert_eq!(
        output.ordinary_validator.subjects[implementation]["status"],
        "CHECKED_LINKED_RUST"
    );
    output
        .ordinary_validator
        .check_input(output.source.as_bytes(), target)?;

    let pin = &checked.providers[0].callee_impl_hash;
    let mut changed = package.clone();
    let mut provider = changed.tables.get_mut("functions").unwrap().remove(pin).unwrap();
    assert!(emit(&changed).is_err());
    provider["body_hash"] = json!("ff".repeat(32));
    changed.tables.get_mut("functions").unwrap().insert(pin.clone(), provider);
    assert!(emit(&changed).is_err());
    changed.tables.get_mut("functions").unwrap().insert(pin.clone(), package.tables["functions"][pin].clone());

    changed.tables.get_mut("functions").unwrap().get_mut(implementation)
        .unwrap()["named_text"]["text"] = json!("{}");
    assert!(emit(&changed).is_err());
    changed.tables.get_mut("functions").unwrap().get_mut(implementation)
        .unwrap()["named_text"] = Value::Null;
    assert!(check(&changed, &output.source, &output.calls, &selected, &exports, target).is_err());

    let mut file = syn::parse_file(&output.source).map_err(validation)?;
    let symbols = checked.providers.each_ref()
        .map(|provider| native::source_symbol(&provider.callee_impl_hash));
    let reader = &package.tables["functions"][&checked.providers[3].callee_impl_hash];
    let body = crate::unified_source::decode_row(package, reader)?.body;
    provider_native_correspondence::reject_mutations(&file, &symbols, &body)?;
    let validator = native::source_symbol(implementation);
    let original = provider_native_correspondence::one_item(&file, &validator)?;
    let mut altered = checked.providers.clone();
    altered[1].required_contract_hash = "f".repeat(64);
    assert!(ordinary_rust::check(&checked.entry, &validator, original, &altered).is_err());
    altered[1] = altered[2].clone();
    assert!(ordinary_rust::check(&checked.entry, &validator, original, &altered).is_err());
    let capacity = native::source_symbol(pin);
    for (symbol, from, to) in [
        (&validator, "return Ok (false)", "return Ok (true)"),
        (&capacity, "Ok (0i32)", "Ok (2i32)"),
    ] {
        let item = file
            .items
            .iter_mut()
            .find_map(|item| match item {
                Item::Fn(function) if function.sig.ident == *symbol => Some(function),
                _ => None,
            })
            .expect("checked root-module item");
        let baseline = item.to_token_stream().to_string();
        let mutant = baseline.replacen(from, to, 1);
        assert_ne!(baseline, mutant);
        *item = syn::parse_str(&mutant).map_err(validation)?;
        let mutated = file.to_token_stream().to_string();
        assert!(check(
            package,
            &mutated,
            &output.calls,
            &selected,
            &exports,
            target
        )
        .is_err());
        let item = file
            .items
            .iter_mut()
            .find_map(|item| match item {
                Item::Fn(function) if function.sig.ident == *symbol => Some(function),
                _ => None,
            })
            .unwrap();
        *item = syn::parse_str(&baseline).map_err(validation)?;
    }
    let wrong_binding = BTreeMap::from([(&label, capacity.to_string())]);
    assert!(check(
        package,
        &output.source,
        &output.calls,
        &selected,
        &wrong_binding,
        target
    )
    .is_err());
    output.source.push('\n');
    let directory = tempfile::tempdir()?;
    let artifact = directory.path().join("unverified");
    assert!(native::compile(&output, &artifact, target, false, false, None).is_err());
    assert!(!artifact.exists());
    Ok(())
}
