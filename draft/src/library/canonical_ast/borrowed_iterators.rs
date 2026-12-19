//! Closed comparison forms for archived slice cursors, borrowed pulls and position searches.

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
        _ => return Err(invalid("unknown borrowed iterator comparison")),
    };
    let canonical = operation.body();
    if canonical != *ast {
        return Err(invalid("noncanonical borrowed iterator comparison"));
    }
    Ok(canonical)
}
