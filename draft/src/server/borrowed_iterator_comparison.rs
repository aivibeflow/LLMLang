//! U018 comparison for the archived shared, exclusive, and borrowed-pull iterator leaves.

use super::{
    framing_projection::emitted,
    native,
    native_projection::{lower_leaves, PACKAGES},
    stdlib_projection::require_item,
    validation, Package, Result, Server,
};
use llmlang_spg::{
    canonical_ast::borrowed_iterators::Operation,
    semantic_identity::{body_hash, SemanticFunction},
};
use quote::{quote, ToTokens};
use serde_json::{json, Value};
use std::{collections::BTreeMap, fs, path::Path, process::Command};
use syn::{parse_quote, File, ItemFn};

struct Leaf {
    name: &'static str,
    implementation: &'static str,
    signature: &'static str,
    contract: &'static str,
    operation: Operation,
}

const LEAVES: [Leaf; 3] = [
    Leaf {
        name: "stdlib.iter",
        implementation: "99536059900a45d704e2563ac2643f6d47157f740ef90f6a39d170547d652846",
        signature: "<T>(value: Sequence<T>) -> Iterator<Shared<T>>",
        contract: "cdeea1c91c9aa35d29da111587958fb7d543fc4fca168eb81bc4557cb4735a52",
        operation: Operation::SharedCursor,
    },
    Leaf {
        name: "stdlib.iter_mut",
        implementation: "13d2cafabf0d197bde35a4148da2caf57fb1d035ecde71a9eaf308c91565ef00",
        signature: "<T>(value: MutSequence<T>) -> Iterator<Exclusive<T>>",
        contract: "8f6d9460e07f7c2ec4566ef6c9741a238ec484efdd2ee1d5881a1b1f464e8a3c",
        operation: Operation::ExclusiveCursor,
    },
    Leaf {
        name: "stdlib.next",
        implementation: "64af36a1ebdac06dde640e795d66d4c77a9a6dfbefd0e891a76a1eaa5c331745",
        signature: "<T>(value: MutIterator<T>) -> Option<T>",
        contract: "a50b874877e3fe5f0d7090112980498dced352cdd48f15d94584b21677a2064f",
        operation: Operation::Advance,
    },
];

/// Resolve the exact archived bindings and exclude unexpected calls or overrides.
fn lower(package: &Package) -> Result<native::Output> {
    let version = &package.manifest.language_version;
    let (bindings, output) = lower_leaves(
        "stdlib",
        package,
        ("", ""),
        LEAVES.iter().map(|leaf| leaf.name),
        |name, signature, catalog| {
            let leaf = LEAVES
                .iter()
                .find(|leaf| leaf.name == name)
                .ok_or_else(|| validation("unknown borrowed iterator leaf"))?;
            let intrinsics: &[&str] = match leaf.operation {
                Operation::SharedCursor => &["slice::len", native::ITERATOR_FROM_FN],
                Operation::ExclusiveCursor => &[
                    native::ITERATOR_FROM_FN,
                    native::OPTION_TAKE,
                    native::SLICE_SPLIT_FIRST_MUT,
                ],
                Operation::Advance => &[],
            };
            if llmlang_spg::function_signature_text(signature).map_err(validation)?
                != leaf.signature
                || intrinsics
                    .iter()
                    .any(|name| !native::collection_operation_is_intrinsic(name, version, catalog))
            {
                return Err(validation(format!(
                    "changed prototype or iterator intrinsic for {name}"
                )));
            }
            Ok(())
        },
    )?;
    for leaf in LEAVES {
        if bindings[leaf.name] != leaf.implementation
            || package.tables["functions"][leaf.implementation]["provided_contract_hash"]
                != leaf.contract
        {
            return Err(validation(format!(
                "changed archived binding for {}",
                leaf.name
            )));
        }
    }
    Ok(output)
}

/// Match the independently emitted Rust and recover the borrow and state rules.
fn historical(file: &File, leaf: &Leaf) -> Result<Value> {
    let name = native::source_symbol(leaf.implementation);
    let (expected, parameter, operation, result, semantics): (ItemFn, _, _, _, _) = match leaf
        .operation
    {
        Operation::SharedCursor => (
            parse_quote! {
                pub fn #name<T>(value: &[T]) -> impl core::iter::Iterator<Item = &T> + '_ {
                    let mut index: Usize = 0;
                    let length = <[_]>::len(&(value)[..]);
                    core::iter::from_fn(move || {
                        if index == length { return None; }
                        let item = &value[index];
                        index = index + 1;
                        Some(item)
                    })
                }
            },
            "Sequence<T>",
            "shared_cursor",
            "Iterator<Shared<T>>",
            json!({
                "captures": ["shared_input", "length", "index"], "initial_index": 0,
                "exhaustion": "index_equals_length", "yield": "shared_element_at_index", "index_increment": 1
            }),
        ),
        Operation::ExclusiveCursor => (
            parse_quote! {
                pub fn #name<T>(value: &mut [T]) -> impl core::iter::Iterator<Item = &mut T> + '_ {
                    let mut remaining = Some(value);
                    core::iter::from_fn(move || {
                        let Some(rest) = core::option::Option::take(&mut remaining) else { return None; };
                        let Some((item, tail)) = <[_]>::split_first_mut(rest) else { return None; };
                        remaining = Some(tail);
                        Some(item)
                    })
                }
            },
            "MutSequence<T>",
            "exclusive_cursor",
            "Iterator<Exclusive<T>>",
            json!({
                "capture": "optional_exclusive_tail", "initial_tail": "whole_input",
                "take_tail": "leave_none", "split": "first_and_disjoint_tail",
                "restore": "tail_before_yield", "yield": "exclusive_first", "exhaustion": "absent_or_empty_tail"
            }),
        ),
        Operation::Advance => (
            parse_quote! {
                pub fn #name<T>(value: &mut impl core::iter::Iterator<Item = T>) -> Option<T> {
                    for item in value {
                        return Some(item);
                    }
                    None
                }
            },
            "MutIterator<T>",
            "advance",
            "Option<T>",
            json!({"pull_count": 1, "state": "borrowed_iterator", "result": "pull_result"}),
        ),
    };
    if matches!(leaf.operation, Operation::SharedCursor) {
        require_item(
            &file.items,
            quote!(
                type Usize = usize;
            ),
        )?;
    }
    let actual = emitted(file, name)?.to_token_stream().to_string();
    if actual != expected.to_token_stream().to_string() {
        return Err(validation(format!(
            "changed native iterator {}: {actual}",
            leaf.name
        )));
    }
    Ok(json!({
        "encoding_version": 1,
        "body": {
            "kind": "borrowed_iterator_comparison",
            "type_parameters": ["T"],
            "parameter": parameter,
            "operation": operation,
            "semantics": semantics,
            "result": result
        }
    }))
}

/// Compare the canonical named source with the separately recovered native iterator bodies.
pub(super) fn compare(package: &Package) -> Result<BTreeMap<String, (String, String)>> {
    let output = lower(package)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    LEAVES
        .iter()
        .map(|leaf| {
            let source = package.tables["functions"][leaf.implementation]["canonical_body"]
                .as_str()
                .ok_or_else(|| validation("missing archived iterator body"))?;
            let canonical = leaf.operation.project(source).map_err(validation)?;
            Ok((
                leaf.implementation.into(),
                (
                    body_hash(&historical(&file, leaf)?).map_err(validation)?,
                    body_hash(&canonical).map_err(validation)?,
                ),
            ))
        })
        .collect()
}

/// Check source mutations and native reference identity, exhaustion and one-pull semantics.
#[test]
fn archived_iterators_preserve_borrows_and_exact_pull_progress() -> Result<()> {
    let package = Server::load_snapshot(&Path::new(PACKAGES).join("stdlib"))?
        .0
        .package();
    let output = lower(&package)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    for leaf in LEAVES {
        let row = &package.tables["functions"][leaf.implementation];
        let source = row["canonical_body"]
            .as_str()
            .expect("archived iterator source");
        let canonical = leaf.operation.project(source).map_err(validation)?;
        assert_eq!(historical(&file, &leaf)?, canonical);
        let changes: &[(&str, &str)] = match leaf.operation {
            Operation::SharedCursor => &[
                ("index == length", "index > length"),
                ("index + 1", "index + 2"),
            ],
            Operation::ExclusiveCursor => &[
                ("option::take", "option::get"),
                ("remaining = Some(tail)", "remaining = None"),
            ],
            Operation::Advance => &[
                ("return Some(item)", "return None"),
                ("for item in value", "for item in other"),
            ],
        };
        for (before, after) in changes {
            let changed = source.replace(before, after);
            assert_ne!(source, changed, "{before}");
            assert!(leaf.operation.project(&changed).is_err(), "{before}");
        }
        let serialized = llmlang_spg::canonical_ast::encode_body(&canonical).map_err(validation)?;
        assert_eq!(
            llmlang_spg::canonical_ast::decode_body(&serialized).map_err(validation)?,
            canonical
        );
        let comparison = SemanticFunction::new(
            row["function_signature_hash"].as_str().unwrap(),
            canonical,
            leaf.contract,
            "",
            "",
        )
        .map_err(validation)?;
        let refusal = llmlang_spg::unified_record_proto_json(
            &package.manifest,
            "functions",
            &comparison.impl_hash,
            &comparison.to_row().map_err(validation)?,
        )
        .expect_err("comparison-only iterator forms cannot be published");
        assert!(
            refusal
                .to_string()
                .contains("borrowed iterators are available only for comparison"),
            "{refusal}"
        );
    }
    let [shared, exclusive, advance] =
        LEAVES.map(|leaf| native::source_symbol(leaf.implementation));
    let driver = quote! {
        fn main() {
            for length in 0..=64 {
                let mut values = (0..length).map(Box::new).collect::<Vec<_>>();
                let mut shared = archived::#shared(&values);
                for expected in &values {
                    assert!(std::ptr::eq(shared.next().unwrap(), expected));
                }
                assert!(shared.next().is_none());
                assert!(shared.next().is_none());
                drop(shared);
                let addresses = values.iter().map(|value| value as *const Box<i32>).collect::<Vec<_>>();
                let mut exclusive = archived::#exclusive(&mut values);
                let mut held = Vec::new();
                for address in addresses {
                    let reference = exclusive.next().unwrap();
                    assert!(std::ptr::eq(reference, address));
                    held.push(reference);
                }
                assert!(exclusive.next().is_none());
                assert!(exclusive.next().is_none());
                drop(exclusive);
                for (index, value) in held.into_iter().enumerate() {
                    **value = 100 + index as i32;
                }
                assert!(values.iter().map(|value| **value).eq(100..100 + length));
            }

            let polls = std::cell::Cell::new(0);
            let first = Box::new(7);
            let address = std::ptr::from_ref(&*first);
            let mut first = Some(first);
            let mut nonfused = std::iter::from_fn(|| {
                let count = polls.get();
                polls.set(count + 1);
                match count {
                    0 => first.take(),
                    2 => Some(Box::new(19)),
                    _ => None,
                }
            });
            let returned = archived::#advance(&mut nonfused).unwrap();
            assert!(std::ptr::eq(&*returned, address));
            assert_eq!(polls.get(), 1);
            assert!(archived::#advance(&mut nonfused).is_none());
            assert_eq!(polls.get(), 2);
            assert_eq!(*archived::#advance(&mut nonfused).unwrap(), 19);
            assert_eq!(polls.get(), 3);
        }
    };
    let root = super::tests::private_state_directory();
    let source = root.path().join("iterator-comparison.rs");
    fs::write(
        &source,
        format!("mod archived {{\n{}\n}}\n{driver}", output.source),
    )?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for optimization in ["opt-level=0", "opt-level=3"] {
        let executable = root.path().join("iterator-comparison");
        let compiled = Command::new(&rustc)
            .args(["--edition=2021", "-C", optimization])
            .arg(&source)
            .arg("-o")
            .arg(&executable)
            .output()?;
        assert!(
            compiled.status.success(),
            "{optimization}: {}",
            String::from_utf8_lossy(&compiled.stderr)
        );
        let observed = Command::new(&executable).output()?;
        assert!(
            observed.status.success(),
            "{optimization}: {}",
            String::from_utf8_lossy(&observed.stderr)
        );
    }
    Ok(())
}
