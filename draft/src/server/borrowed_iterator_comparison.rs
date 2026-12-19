//! U018 comparison for archived sequence and iterator operations.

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

const LEAVES: [Leaf; 8] = [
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
    Leaf {
        name: "stdlib.position",
        implementation: "baa3e89b70a86ac98f228b93b8e82fb6749bd227cb96d8673abf85db02b445be",
        signature:
            "<T>(value: Sequence<T>, predicate: CallableMut<Shared<T>,Bool>) -> Option<Usize>",
        contract: "8c957cf72501319d03fc2f7e709890a97477ef8021e1675dfead896e8cb7dd3a",
        operation: Operation::SlicePosition,
    },
    Leaf {
        name: "stdlib.position_iter",
        implementation: "ea58da5001fcb6274022318c6f38d7c613ea41a47c58de1d0917f2bfdfd44011",
        signature: "<T>(value: MutIterator<T>, predicate: CallableMut<T,Bool>) -> Option<Usize>",
        contract: "8c957cf72501319d03fc2f7e709890a97477ef8021e1675dfead896e8cb7dd3a",
        operation: Operation::IteratorPosition,
    },
    Leaf {
        name: "stdlib.filter",
        implementation: "1df613ef8e4b093ef64f82da3186cf021b27f7bc5a93f6f278edb41b45b604de",
        signature: "<T>(value: Iterator<T>, predicate: CallableMut<Shared<T>,Bool>) -> Iterator<T>",
        contract: "2629c3a9065764439057ade995a0d805ed38edf50e3a9c6c058134b5b360b819",
        operation: Operation::Filter,
    },
    Leaf {
        name: "stdlib.split",
        implementation: "ca5e3364efc5310a787e901672e3c530960f787d75d6c38e84c7b281feba8265",
        signature: "<T>(value: Sequence<T>, predicate: CallableMut<Shared<T>,Bool>) -> Iterator<Sequence<T>>",
        contract: "c9334c0aba3f160263ea4087d1c1c0b6d4a4de6c39a38b3bc6363223d248d76f",
        operation: Operation::Split,
    },
    Leaf {
        name: "stdlib.zip",
        implementation: "59cf0eff4d86cc9cd2f17e852b09ff70aa7dffbfc4b7192397ff3ab6ed92407e",
        signature: "<T, U>(left: Iterator<T>, right: IntoIterator<U>) -> Iterator<Pair<T,U>>",
        contract: "18fa62431b449f6237b5b73563c78a7e0d32da16c4a0238d23b5af8ed11486ac",
        operation: Operation::Zip,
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
                Operation::SharedCursor | Operation::Split => {
                    &["slice::len", native::ITERATOR_FROM_FN]
                }
                Operation::ExclusiveCursor => &[
                    native::ITERATOR_FROM_FN,
                    native::OPTION_TAKE,
                    native::SLICE_SPLIT_FIRST_MUT,
                ],
                Operation::SlicePosition => &["slice::len"],
                Operation::Filter => &[native::ITERATOR_FROM_FN],
                Operation::Zip => &[native::ITERATOR_FROM_FN, native::ITERATOR_INTO_ITER],
                Operation::Advance | Operation::IteratorPosition => &[],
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
    let (expected, parameter, callback, operation, result, semantics) = match leaf.operation {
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
            None,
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
            None,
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
            None,
            "advance",
            "Option<T>",
            json!({"pull_count": 1, "state": "borrowed_iterator", "result": "pull_result"}),
        ),
        Operation::SlicePosition => (
            parse_quote! {
                pub fn #name<T>(value: &[T], mut predicate: impl FnMut(&T) -> bool) -> Option<Usize> {
                    let mut index: Usize = 0;
                    let length = <[_]>::len(&(value)[..]);
                    while index < length {
                        if predicate(&value[index]) { return Some(index); }
                        index = index + 1;
                    }
                    None
                }
            },
            "Sequence<T>",
            Some("CallableMut<Shared<T>, Bool>"),
            "slice_position",
            "Option<Usize>",
            json!({
                "initial_index": 0, "length": "capture_once", "exhaustion": "index_reaches_length",
                "input": "shared_element_at_index", "predicate_calls_per_element": 1,
                "on_true": "return_index", "on_false": "increment_index", "index_increment": 1
            }),
        ),
        Operation::IteratorPosition => (
            parse_quote! {
                pub fn #name<T>(value: &mut impl core::iter::Iterator<Item = T>, mut predicate: impl FnMut(T) -> bool) -> Option<Usize> {
                    let mut index: Usize = 0;
                    for item in value {
                        if predicate(item) { return Some(index); }
                        index = index + 1;
                    }
                    None
                }
            },
            "MutIterator<T>",
            Some("CallableMut<T, Bool>"),
            "iterator_position",
            "Option<Usize>",
            json!({
                "initial_index": 0, "exhaustion": "first_absent_item",
                "input": "move_item_from_borrowed_iterator", "predicate_calls_per_element": 1,
                "on_true": "return_index", "on_false": "increment_index", "index_increment": 1
            }),
        ),
        Operation::Filter => (
            parse_quote! {
                pub fn #name<T>(value: impl core::iter::Iterator<Item = T>, mut predicate: impl FnMut(&T) -> bool) -> impl core::iter::Iterator<Item = T> {
                    let mut value = value;
                    let mut predicate = predicate;
                    core::iter::from_fn(move || {
                        for item in &mut value {
                            if predicate(&item) { return Some(item); }
                        }
                        None
                    })
                }
            },
            "Iterator<T>",
            Some("CallableMut<Shared<T>, Bool>"),
            "filter",
            "Iterator<T>",
            json!({
                "captures": ["owned_iterator", "mutable_predicate"], "evaluation": "on_poll",
                "input": "borrow_pulled_item_to_predicate", "predicate_calls_per_item": 1,
                "on_true": "move_item_to_result", "on_false": "drop_item_and_continue",
                "on_absent_item": "return_none_without_marking_exhaustion"
            }),
        ),
        Operation::Split => (
            parse_quote! {
                pub fn #name<'slice, T>(value: &'slice [T], mut predicate: impl FnMut(&T) -> bool + 'slice) -> impl core::iter::Iterator<Item = &'slice [T]> + 'slice {
                    let length = <[_]>::len(&(value)[..]);
                    let mut start: Usize = 0;
                    let mut done = false;
                    core::iter::from_fn(move || {
                        if done { return None; }
                        let mut end: Usize = start;
                        while end < length {
                            if predicate(&value[end]) {
                                let segment = &value[start..end];
                                start = end + 1;
                                return Some(segment);
                            }
                            end = end + 1;
                        }
                        done = true;
                        Some(&value[start..length])
                    })
                }
            },
            "Sequence<T>",
            Some("CallableMut<Shared<T>, Bool>"),
            "split",
            "Iterator<Sequence<T>>",
            json!({
                "captures": ["shared_input", "mutable_predicate", "length", "start", "done"],
                "evaluation": "on_poll", "initial_start": 0, "initial_done": false,
                "scan": "from_start_to_length", "input": "shared_element_at_end",
                "predicate_calls_per_element": 1, "on_true": "yield_start_to_end_and_skip_separator",
                "on_false": "increment_end", "index_increment": 1,
                "on_scan_end": "mark_done_and_yield_final_segment",
                "on_done": "return_none_without_predicate"
            }),
        ),
        Operation::Zip => (
            parse_quote! {
                pub fn #name<T, U>(left: impl core::iter::Iterator<Item = T>, right: impl core::iter::IntoIterator<Item = U>) -> impl core::iter::Iterator<Item = (T, U)> {
                    let mut left = left;
                    let mut right = core::iter::IntoIterator::into_iter(right);
                    core::iter::from_fn(move || {
                        for a in &mut left {
                            for b in &mut right { return Some((a, b)); }
                            return None;
                        }
                        None
                    })
                }
            },
            "Iterator<T>",
            None,
            "zip",
            "Iterator<Pair<T, U>>",
            json!({
                "captures": ["owned_left_iterator", "owned_right_iterator"],
                "right_conversion": "once_before_first_poll",
                "pull_order": ["left", "right_if_left_yields"],
                "on_pair": "move_left_then_right_to_result",
                "on_left_absent": "return_none_without_right_pull",
                "on_right_absent": "drop_left_and_return_none",
                "absence_marks_exhausted": false
            }),
        ),
    };
    let expected: ItemFn = expected;
    if matches!(
        leaf.operation,
        Operation::SharedCursor
            | Operation::SlicePosition
            | Operation::IteratorPosition
            | Operation::Split
    ) {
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
    let mut body = json!({
        "encoding_version": 1,
        "body": {
            "kind": "borrowed_iterator_comparison",
            "type_parameters": ["T"],
            "parameter": parameter,
            "operation": operation,
            "semantics": semantics,
            "result": result
        }
    });
    if let Some(callback) = callback {
        body["body"]["callback"] = json!(callback);
    }
    if matches!(leaf.operation, Operation::Zip) {
        body["body"]["type_parameters"] = json!(["T", "U"]);
        body["body"]["right_input"] = json!("IntoIterator<U>");
    }
    Ok(body)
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
            Operation::SlicePosition => &[
                ("index < length", "index <= length"),
                ("predicate(&value[index])", "predicate(&value[0])"),
                ("return Some(index)", "return Some(index + 1)"),
            ],
            Operation::IteratorPosition => &[
                ("for item in value", "for item in other"),
                ("predicate(item)", "!predicate(item)"),
                ("index + 1", "index + 2"),
            ],
            Operation::Filter => &[
                ("predicate(&item)", "!predicate(&item)"),
                ("return Some(item)", "return None"),
                ("&mut value", "&mut other"),
            ],
            Operation::Split => &[
                ("start = end + 1", "start = end"),
                ("done = true", "done = false"),
                ("value[start..length]", "value[0..length]"),
            ],
            Operation::Zip => &[
                ("iterator::into_iter(right)", "iterator::into_iter(left)"),
                ("for b in &mut right", "for b in &mut left"),
                ("Some((a, b))", "Some((b, a))"),
                ("return None;", "continue;"),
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
    let [shared, exclusive, advance, position, position_iter, filter, split, zip] =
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

            for length in 0..=8 {
                let values = (0..length).collect::<Vec<_>>();
                for predicate_word in 0u16..(1 << length) {
                    let expected = (predicate_word != 0).then(|| predicate_word.trailing_zeros() as usize);
                    let inspected = expected.map_or(length, |index| index + 1);
                    let mut visits = Vec::new();
                    let observed = archived::#position(&values, |item| {
                        assert!(std::ptr::eq(item, &values[visits.len()]));
                        visits.push(*item);
                        predicate_word & (1 << item) != 0
                    });
                    assert_eq!(observed, expected);
                    assert_eq!(visits, values[..inspected]);

                    visits.clear();
                    let mut iterator = values.iter().copied().map(Box::new);
                    let observed = archived::#position_iter(&mut iterator, |item| {
                        visits.push(*item);
                        predicate_word & (1 << *item) != 0
                    });
                    assert_eq!(observed, expected);
                    assert_eq!(visits, values[..inspected]);
                    assert_eq!(iterator.next().map(|item| *item), values.get(inspected).copied());

                    let seen = std::cell::Cell::new(0);
                    let is_separator = |item: &usize| predicate_word & (1 << item) != 0;
                    let mut filtered = archived::#filter(values.iter().copied(), |item| {
                        assert_eq!(*item, seen.get());
                        seen.set(seen.get() + 1);
                        is_separator(item)
                    });
                    assert_eq!(seen.get(), 0);
                    for expected in values.iter().filter(|item| is_separator(item)) {
                        assert_eq!(filtered.next(), Some(*expected));
                        assert_eq!(seen.get(), *expected + 1);
                    }
                    assert_eq!(filtered.next(), None);
                    assert_eq!(seen.get(), length);

                    seen.set(0);
                    let mut segments = archived::#split(&values, |item| {
                        assert!(std::ptr::eq(item, &values[seen.get()]));
                        seen.set(seen.get() + 1);
                        is_separator(item)
                    });
                    assert_eq!(seen.get(), 0);
                    let ends = values.iter().copied().filter(|index| is_separator(index));
                    let mut start = 0;
                    for end in ends.chain(std::iter::once(length)) {
                        let observed = segments.next().unwrap();
                        assert_eq!(observed, &values[start..end]);
                        assert_eq!(observed.as_ptr(), values[start..end].as_ptr());
                        assert_eq!(seen.get(), (end + 1).min(length));
                        start = end + 1;
                    }
                    assert_eq!(segments.next(), None);
                    assert_eq!(segments.next(), None);
                    assert_eq!(seen.get(), length);
                }
            }

            let mut gap = [Some(Box::new(7)), None, Some(Box::new(9))].into_iter();
            let mut iterator = std::iter::from_fn(|| gap.next().flatten());
            let mut visits = Vec::new();
            assert_eq!(archived::#position_iter(&mut iterator, |item| {
                visits.push(*item);
                false
            }), None);
            assert_eq!(visits, [7]);
            assert_eq!(*iterator.next().unwrap(), 9);

            let original = Box::new(11);
            let address = std::ptr::from_ref(&*original);
            let mut input = [Some(Box::new(5)), None, Some(original)].into_iter();
            let visited = std::cell::Cell::new(0);
            let mut filtered = archived::#filter(std::iter::from_fn(|| input.next().flatten()), |item| {
                visited.set(visited.get() + 1);
                **item > 8
            });
            assert!(filtered.next().is_none());
            assert_eq!(visited.get(), 1);
            assert!(std::ptr::eq(&*filtered.next().unwrap(), address));
            assert_eq!(visited.get(), 2);

            struct Right<'a, I>(I, &'a std::cell::RefCell<Vec<char>>);
            impl<I: Iterator> IntoIterator for Right<'_, I> {
                type Item = I::Item;
                type IntoIter = I;
                fn into_iter(self) -> I {
                    self.1.borrow_mut().push('c');
                    self.0
                }
            }
            for left_pattern in 0u8..16 {
                for right_pattern in 0u8..16 {
                    let events = std::cell::RefCell::new(Vec::new());
                    let mut left = (0u8..).map(|index| {
                        events.borrow_mut().push('l');
                        (index < 4 && left_pattern & (1 << index) != 0).then_some(index)
                    });
                    let mut right = (0u16..).map(|index| {
                        events.borrow_mut().push('r');
                        (index < 4 && right_pattern & (1 << index) != 0).then_some(100 + index)
                    });
                    let mut zipped = archived::#zip(
                        std::iter::from_fn(|| left.next().flatten()),
                        Right(std::iter::from_fn(|| right.next().flatten()), &events),
                    );
                    let mut expected_events = vec!['c'];
                    assert_eq!(*events.borrow(), expected_events);
                    let mut expected_right = 0u16;
                    for expected_left in 0u8..=4 {
                        expected_events.push('l');
                        let mut expected_pair = None;
                        if left_pattern & (1 << expected_left) != 0 {
                            expected_events.push('r');
                            if right_pattern & (1 << expected_right) != 0 {
                                expected_pair = Some((expected_left, 100 + expected_right));
                            }
                            expected_right += 1;
                        }
                        assert_eq!(zipped.next(), expected_pair);
                        assert_eq!(*events.borrow(), expected_events);
                    }
                }
            }

            struct Dropped<'a>(&'a std::cell::Cell<bool>);
            impl Drop for Dropped<'_> {
                fn drop(&mut self) { self.0.set(true); }
            }
            let dropped = std::cell::Cell::new(false);
            let mut zipped = archived::#zip(std::iter::once(Dropped(&dropped)), [0u8; 0]);
            assert!(!dropped.get());
            assert!(zipped.next().is_none());
            assert!(dropped.get());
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
