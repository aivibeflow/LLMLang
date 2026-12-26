//! Closed comparison and current typed forms for archived sequence and iterator operations.

use super::AST_ENCODING_VERSION;
use crate::{invalid, Result};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block};

/// Identify which ownership and progress rule the complete body must follow.
#[derive(Clone, Copy)]
pub enum Operation {
    SharedCursor,
    ExclusiveCursor,
    Advance,
    SlicePosition,
    IteratorPosition,
    Filter,
    Split,
    Zip,
}

impl Operation {
    /// Project the complete archived source of one iterator operation.
    pub fn project(self, source: &str) -> Result<Value> {
        let expected: Block = match self {
            Self::SharedCursor => parse_quote!({
                let mut index: Usize = 0;
                let length = slice::len(value);
                iterator::from_fn(move || {
                    if index == length {
                        return None;
                    }
                    let item = &value[index];
                    index = index + 1;
                    Some(item)
                })
            }),
            Self::ExclusiveCursor => parse_quote!({
                let mut remaining = Some(value);
                iterator::from_fn(move || {
                    let Some(rest) = option::take(&mut remaining) else {
                        return None;
                    };
                    let Some((item, tail)) = slice::split_first_mut(rest) else {
                        return None;
                    };
                    remaining = Some(tail);
                    Some(item)
                })
            }),
            Self::Advance => parse_quote!({
                for item in value {
                    return Some(item);
                }
                None
            }),
            Self::SlicePosition => parse_quote!({
                let mut index: Usize = 0;
                let length = slice::len(value);
                while index < length {
                    if predicate(&value[index]) {
                        return Some(index);
                    }
                    index = index + 1;
                }
                None
            }),
            Self::IteratorPosition => parse_quote!({
                let mut index: Usize = 0;
                for item in value {
                    if predicate(item) {
                        return Some(index);
                    }
                    index = index + 1;
                }
                None
            }),
            Self::Filter => parse_quote!({
                let mut value = value;
                let mut predicate = predicate;
                iterator::from_fn(move || {
                    for item in &mut value {
                        if predicate(&item) {
                            return Some(item);
                        }
                    }
                    None
                })
            }),
            Self::Split => parse_quote!({
                let length = slice::len(value);
                let mut start: Usize = 0;
                let mut done = false;
                iterator::from_fn(move || {
                    if done {
                        return None;
                    }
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
            }),
            Self::Zip => parse_quote!({
                let mut left = left;
                let mut right = iterator::into_iter(right);
                iterator::from_fn(move || {
                    for a in &mut left {
                        for b in &mut right {
                            return Some((a, b));
                        }
                        return None;
                    }
                    None
                })
            }),
        };
        let actual: Block =
            syn::parse_str(source).map_err(|_| invalid("invalid borrowed iterator source"))?;
        if actual.to_token_stream().to_string() != expected.to_token_stream().to_string() {
            return Err(invalid("changed borrowed iterator source or progress rule"));
        }
        Ok(self.body())
    }

    /// Encode the type binder, access roles, exhaustion behavior and progress.
    fn body(self) -> Value {
        let (parameter, callback, operation, result, semantics) = match self {
            Self::SharedCursor => (
                "Sequence<T>",
                None,
                "shared_cursor",
                "Iterator<Shared<T>>",
                json!({
                    "captures": ["shared_input", "length", "index"],
                    "initial_index": 0,
                    "exhaustion": "index_equals_length",
                    "yield": "shared_element_at_index",
                    "index_increment": 1
                }),
            ),
            Self::ExclusiveCursor => (
                "MutSequence<T>",
                None,
                "exclusive_cursor",
                "Iterator<Exclusive<T>>",
                json!({
                    "capture": "optional_exclusive_tail",
                    "initial_tail": "whole_input",
                    "take_tail": "leave_none",
                    "split": "first_and_disjoint_tail",
                    "restore": "tail_before_yield",
                    "yield": "exclusive_first",
                    "exhaustion": "absent_or_empty_tail"
                }),
            ),
            Self::Advance => (
                "MutIterator<T>",
                None,
                "advance",
                "Option<T>",
                json!({
                    "pull_count": 1,
                    "state": "borrowed_iterator",
                    "result": "pull_result"
                }),
            ),
            Self::SlicePosition => (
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
            Self::IteratorPosition => (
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
            Self::Filter => (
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
            Self::Split => (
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
            Self::Zip => (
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
        let mut body = json!({
            "encoding_version": AST_ENCODING_VERSION,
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
        if matches!(self, Self::Zip) {
            body["body"]["type_parameters"] = json!(["T", "U"]);
            body["body"]["right_input"] = json!("IntoIterator<U>");
        }
        body
    }
}

/// Reconstruct the operation and reject any change in its typed behavior.
pub(super) fn canonical_body(ast: &Value) -> Result<Value> {
    let operation = match ast["body"]["operation"].as_str() {
        Some("shared_cursor") => Operation::SharedCursor,
        Some("exclusive_cursor") => Operation::ExclusiveCursor,
        Some("advance") => Operation::Advance,
        Some("slice_position") => Operation::SlicePosition,
        Some("iterator_position") => Operation::IteratorPosition,
        Some("filter") => Operation::Filter,
        Some("split") => Operation::Split,
        Some("zip") => Operation::Zip,
        _ => return Err(invalid("unknown borrowed iterator comparison")),
    };
    let canonical = operation.body();
    if canonical != *ast {
        return Err(invalid("noncanonical borrowed iterator comparison"));
    }
    Ok(canonical)
}

// Current publications use a separate canonical kind, exact type spelling
// and an explicit postcondition. Archive-only records stay inadmissible.
use crate::named_function_text::{NamedFunctionText, TEXT_VERSION};
pub const KIND: &str = "sequence_provider";
#[derive(Clone, Copy)]
pub struct Profile {
    pub name: &'static str,
    pub signature: &'static str,
    pub predicate: &'static str,
    operation: Option<Operation>,
}
const PROFILES:[Profile;9]=[
    Profile { name: "stdlib.iter", signature: "<T>(value: Sequence<T>) -> Iterator<Shared<T>>", predicate: "enumerates_slice(value)", operation: Some(Operation::SharedCursor) },
    Profile { name: "stdlib.iter_mut", signature: "<T>(value: MutSequence<T>) -> Iterator<Exclusive<T>>", predicate: "enumerates_mut_slice(value)", operation: Some(Operation::ExclusiveCursor) },
    Profile { name: "stdlib.next", signature: "<T>(value: MutIterator<T>) -> Option<T>", predicate: "first_iterator_event(value)", operation: Some(Operation::Advance) },
    Profile { name: "stdlib.position", signature: "<T>(value: Sequence<T>, predicate: CallableMut<Shared<T>,Bool>) -> Option<USize>", predicate: "first_observation(value, predicate)", operation: Some(Operation::SlicePosition) },
    Profile { name: "stdlib.position_iter", signature: "<T>(value: MutIterator<T>, predicate: CallableMut<T,Bool>) -> Option<USize>", predicate: "first_observation(value, predicate)", operation: Some(Operation::IteratorPosition) },
    Profile { name: "stdlib.filter", signature: "<T>(value: Iterator<T>, predicate: CallableMut<Shared<T>,Bool>) -> Iterator<T>", predicate: "filters_in_order(value, predicate)", operation: Some(Operation::Filter) },
    Profile { name: "stdlib.split", signature: "<T>(value: Sequence<T>, predicate: CallableMut<Shared<T>,Bool>) -> Iterator<Sequence<T>>", predicate: "splits_slice(value, predicate)", operation: Some(Operation::Split) },
    Profile { name: "stdlib.zip", signature: "<T, U>(left: Iterator<T>, right: IntoIterator<U>) -> Iterator<Pair<T,U>>", predicate: "pairs_in_order(left, right)", operation: Some(Operation::Zip) },
    Profile { name: "stdlib.and_then", signature: "<T, U>(value: Option<T>, other: Callable<T,Option<U>>) -> Option<U>", predicate: "chains_option_once(value, other)", operation: None },
];

impl Profile {
    pub fn recognize(sig: &str) -> Option<Self> {
        PROFILES.into_iter().find(|p| p.signature == sig)
    }
    pub fn decode(ast: &Value) -> Option<Self> {
        let body = &ast["body"];
        (body["kind"] == KIND)
            .then(|| Self::recognize(body["signature"].as_str()?))
            .flatten()
    }
    pub fn body(self) -> Value {
        let mut ast = match self.operation {
            Some(op) => op.body(),
            None => json!({"encoding_version":AST_ENCODING_VERSION,"body":{
        "type_parameters":["T","U"],"parameter":"Option<T>","callback":"Callable<T,Option<U>>",
        "operation":"and_then","semantics":{"some":"move_payload_into_callback_once","none":"return_none_without_call"},"result":"Option<U>"}}),
        };
        let body = &mut ast["body"];
        body["kind"] = json!(KIND);
        body["signature"] = json!(self.signature);
        body["ensures"] = json!(self.predicate);
        if matches!(self.operation, Some(Operation::SlicePosition | Operation::IteratorPosition)) {
            body["result"] = json!("Option<USize>");
        }
        if matches!(self.operation, Some(Operation::IteratorPosition)) {
            body["semantics"]["increment_overflow"] = json!("trap");
        }
        ast
    }
    pub fn named(self, source: &str) -> Result<NamedFunctionText> {
        let parsed: Block =
            syn::parse_str(source).map_err(|_| invalid("invalid sequence provider"))?;
        let text = parsed.to_token_stream().to_string();
        if text.contains("Usize") {
            return Err(invalid("expected USize in current sequence provider"));
        }
        if let Some(operation) = self.operation {
            // Compare against the complete token tree, after mapping the checked
            // current spelling to the internal historical size type.
            operation.project(&text.replace("USize", "Usize"))?;
        } else {
            let expected: Block =
                syn::parse_str("{ match value { Some(item) => other(item), None => None } }")
                    .map_err(|_| invalid("invalid option pattern"))?;
            if text != expected.to_token_stream().to_string() {
                return Err(invalid("changed option dispatch"));
            }
        }
        Ok(NamedFunctionText {
            version: TEXT_VERSION,
            text,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: Vec::new(),
            scalar_signature: Some(self.signature.into()),
            scalar_references: Vec::new(),
            record_field_type: None,
            record_constructor_type_hash: None,
        })
    }
}

#[test]
fn current_position_iter_separates_historical_and_checked_forms() {
    let profile = Profile::recognize("<T>(value: MutIterator<T>, predicate: CallableMut<T,Bool>) -> Option<USize>").unwrap();
    let source = "{ let mut index: USize = 0; for item in value { if predicate(item) { return Some(index); } index = index + 1; } None }";
    let old = source.replace("USize", "Usize");
    let legacy = Operation::IteratorPosition.project(&old).unwrap();
    assert_eq!(legacy["body"]["result"], "Option<Usize>");
    assert!(Profile::decode(&legacy).is_none());
    assert!(profile.named(&old).is_err());
    assert!(profile.named(source).is_ok());
    assert_eq!(profile.body()["body"]["semantics"]["increment_overflow"], "trap");
    assert_eq!(profile.body()["body"]["result"], "Option<USize>");
    for (from, to) in [("index + 1", "index + 2"), ("predicate(item)", "predicate(&item)"), ("Some(index)", "None")] {
        assert!(profile.named(&source.replace(from, to)).is_err());
    }
}
