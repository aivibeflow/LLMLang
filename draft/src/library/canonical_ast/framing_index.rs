//! Closed comparison body for the archived framing index parser.

use super::{AST_ENCODING_VERSION, BOOTSTRAP_BYTE_ORDER, BOOTSTRAP_LENGTH_CONTRACT};
use crate::{invalid, Result};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block};

/// Match the complete archived parser before deriving its typed comparison body.
pub fn project(source: &str) -> Result<Value> {
    let (compare, require) = (BOOTSTRAP_BYTE_ORDER, BOOTSTRAP_LENGTH_CONTRACT);
    let expected: Block = parse_quote!({
        let length = slice::len(input);
        if length < 3 || input[0] != b'{' || input[length - 2] != b'}'
            || input[length - 1] != b'\n' {
            return 0;
        }
        let end = length - 2;
        let mut cursor: Usize = 1;
        let mut count: Usize = 0;
        while cursor < end {
            if end - cursor < 68 || count == slice::len(entries) / 41
                || input[cursor] != b'"' || input[cursor + 65] != b'"'
                || input[cursor + 66] != b':' {
                return 0;
            }
            let base = count * 41;
            let mut digit: Usize = 0;
            while digit < 64 {
                let byte = input[cursor + 1 + digit];
                let nibble = if byte >= b'0' && byte <= b'9' {
                    byte - b'0'
                } else if byte >= b'a' && byte <= b'f' {
                    byte - b'a' + 10
                } else {
                    return 0;
                };
                if digit % 2 == 0 {
                    entries[base + digit / 2] = nibble << 4;
                } else {
                    entries[base + digit / 2] |= nibble;
                }
                digit += 1;
            }
            if count != 0 && call(#compare, #require, &entries[base - 41..base - 9], &entries[base..base + 32]) >= 0 {
                return 0;
            }
            cursor += 67;
            if input[cursor] < b'1' || input[cursor] > b'9' {
                return 0;
            }
            let mut offset: U64 = 0;
            while cursor < end && input[cursor] >= b'0' && input[cursor] <= b'9' {
                let value = (input[cursor] - b'0') as U64;
                if offset > (18446744073709551615_u64 - value) / 10 {
                    return 0;
                }
                offset = offset * 10 + value;
                cursor += 1;
            }
            if offset < 8 {
                return 0;
            }
            let mut byte: Usize = 0;
            while byte < 8 {
                entries[base + 32 + byte] = (offset >> (byte * 8)) as U8;
                byte += 1;
            }
            entries[base + 40] = 0;
            count += 1;
            if cursor < end {
                if input[cursor] != b',' || cursor + 1 == end {
                    return 0;
                }
                cursor += 1;
            }
        }
        count + 1
    });
    let actual: Block =
        syn::parse_str(source).map_err(|_| invalid("invalid framing index source"))?;
    if actual.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(invalid("changed archived framing index source"));
    }
    Ok(body())
}

/// Describe the typed parser, ordered writes and exact short-lived comparator loans.
fn body() -> Value {
    json!({
        "encoding_version": AST_ENCODING_VERSION,
        "body": {
            "kind": "framing_index_comparison",
            "parameters": ["Sequence<U8>", "MutSequence<U8>"],
            "result": "Usize",
            "envelope": { "minimum_length": 3, "opening_byte": 123, "closing_bytes": [125, 10] },
            "traversal": {
                "initial_cursor": 1, "end_from_length": 2, "minimum_entry_input": 68,
                "entry_header": [[0, 34], [65, 34], [66, 58]],
                "advance_to_offset": 67, "separator": 44, "advance_past_separator": 1,
                "trailing_separator": "reject", "entry_stride": 41,
                "capacity": "floor_output_length_over_entry_stride"
            },
            "key": {
                "input_start": 1, "digits": 64, "accepted_byte_ranges": [[48, 57], [97, 102]],
                "range_value_offsets": [0, 10], "digits_per_byte": 2, "high_nibble_shift": 4,
                "writes": ["set_high_nibble_and_clear_low", "or_low_nibble"],
                "order": {
                    "after_first_entry": true,
                    "impl_hash": BOOTSTRAP_BYTE_ORDER, "required_contract_hash": BOOTSTRAP_LENGTH_CONTRACT,
                    "borrow_role": "shared", "base_role": "exclusive", "lifetime": "call",
                    "half_open_windows_relative_to_entry": [[-41, -9], [0, 32]],
                    "accepts_comparator_result": "negative"
                }
            },
            "offset": {
                "initial_value": 0, "type": "U64", "radix": 10, "first_byte_range": [49, 57],
                "continuation_byte_range": [48, 57], "maximum": "18446744073709551615",
                "overflow": "reject_before_multiply_and_add", "minimum": 8,
                "output_start": 32, "output_width": 8, "byte_order": "little_endian"
            },
            "status": { "output_index": 40, "value": 0 },
            "order": ["envelope", "entry_header_and_capacity", "key_writes", "key_order",
                "offset_scan", "offset_writes", "status_write", "count_entry", "separator"],
            "result_convention": { "initial_count": 0, "invalid": 0, "success_count_bias": 1,
                "invalid_preserves_prior_writes": true }
        }
    })
}

/// Reject mutations to the typed parser, including the order and extents of writes.
pub(super) fn canonical_body(ast: &Value) -> Result<Value> {
    let canonical = body();
    if canonical != *ast {
        return Err(invalid("noncanonical archived framing index"));
    }
    Ok(canonical)
}
