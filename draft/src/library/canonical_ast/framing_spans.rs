//! Closed archive comparison for ordered record fields and borrowed span output.

use super::{DirectCall, AST_ENCODING_VERSION, BOOTSTRAP_LENGTH_CONTRACT as EMPTY};
use crate::{invalid, Result};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub(crate) const KIND: &str = "framing_spans_comparison";
pub const UTF8: &str = "a80b34f9f6c5025beaeda5747b1e8a1006c609118f090df8f1067a322a09b10b";

/// Describe the exact archived grammar, including guards and ordered partial writes.
fn grammar() -> Block {
    parse_quote! {
        {
            let function_keys = [18_u8, 34_u8, 42_u8, 50_u8, 58_u8, 66_u8];
            let signature_keys = [10_u8, 18_u8];
            let named_keys = [18_u8, 26_u8, 34_u8];
            let binding_keys = [18_u8, 26_u8, 34_u8, 50_u8, 58_u8];
            let contract_keys = [18_u8, 26_u8];
            let obligation_keys = [18_u8, 26_u8, 34_u8, 42_u8, 66_u8, 74_u8];
            let body_keys = [18_u8, 26_u8, 34_u8, 74_u8];
            let rule_keys = [18_u8, 26_u8, 34_u8, 50_u8];
            let constant_keys = [18_u8, 26_u8, 42_u8];
            let structure_binding_keys = [18_u8, 26_u8, 34_u8, 42_u8, 50_u8];
            let public_keys = [18_u8, 26_u8, 34_u8, 58_u8, 74_u8];
            let body = (mode == 14 || mode == 17) && slice::len(record) >= 84 && &record[68..84] == b"body_conformance";
            let public = mode == 17 && slice::len(record) >= 85 && &record[68..85] == b"public_refinement";
            let run_keys = [18_u8, 26_u8, 34_u8, 42_u8, 58_u8];
            let certificate_run_keys = [18_u8, 26_u8, 34_u8, 42_u8, 58_u8, 66_u8];
            let keys = match mode {
                1 => &function_keys[..],
                2 => &signature_keys[..],
                3 | 4 => &named_keys[..],
                5 => &binding_keys[..],
                6 => &contract_keys[..],
                7 | 16 => &rule_keys[..],
                8 => &structure_binding_keys[..],
                10 => &constant_keys[..],
                17 if public => &public_keys[..],
                14 | 17 if body => &body_keys[..],
                14 | 17 => &obligation_keys[..],
                15 => &run_keys[..],
                18 => &certificate_run_keys[..],
                _ => return false,
            };
            let limit = slice::len(record);
            let count = slice::len(keys);
            if limit > 1048576 || slice::len(fields) < count * 8 {
                return false;
            }

            let mut cursor: Usize = 0;
            let mut field: Usize = 0;
            if mode == 18 {
                let mut byte: Usize = 40;
                while byte < 48 {
                    fields[byte] = 0;
                    byte += 1;
                }
            }
            if mode == 8 {
                let mut byte: Usize = 24;
                while byte < 40 {
                    fields[byte] = 0;
                    byte += 1;
                }
            }
            while field < count {
                if ((mode == 8 && field == 3) || (mode == 18 && field == 5)) && cursor == limit {
                    return true;
                }
                // Every supported field is required and comes in canonical field order.
                if cursor == limit || record[cursor] != keys[field] {
                    return false;
                }
                cursor += 1;
                let mut length: Usize = 0;
                let mut shift: Usize = 0;
                loop {
                    if cursor == limit || shift > 14 {
                        return false;
                    }
                    let byte = record[cursor];
                    cursor += 1;
                    length |= ((byte & 127) as Usize) << shift;
                    if byte < 128 {
                        if shift != 0 && byte == 0 {
                            return false;
                        }
                        break;
                    }
                    shift += 7;
                }
                if length > limit - cursor {
                    return false;
                }
                let end = cursor + length;
                let mut start = cursor;
                if mode == 7 && field == 3 {
                    // The supported requires rule carries one short expression string.
                    if length < 3 || length > 129 || record[cursor] != 18
                        || (record[cursor + 1] as Usize) != length - 2 {
                        return false;
                    }
                    start += 2;
                    length -= 2;
                }
                let hash = field == 0 || (mode == 1 && (field == 2 || field == 3))
                    || ((mode == 3 || mode == 4) && field == 2) || (mode == 5 && field < 3) || (mode == 8 && field == 2)
                    || ((mode == 7 || mode == 16) && field == 1) || ((mode == 14 || mode == 17) && field != 1) || ((mode == 15 || mode == 18) && (field == 1 || field == 3));
                if hash {
                    if length != 64 {
                        return false;
                    }
                    let mut index = cursor;
                    while index < end {
                        let byte = record[index];
                        if !(byte >= b'0' && byte <= b'9') && !(byte >= b'a' && byte <= b'f') {
                            return false;
                        }
                        index += 1;
                    }
                } else if !((mode == 10 && field == 2) || (mode == 16 && field == 3) || (mode == 18 && field == 5)) {
                    // Empty, present target strings are distinct from missing fields.
                    if (mode != 5 && field == 1 && length == 0)
                        || !call(#UTF8, #EMPTY, &record[start..end]) {
                        return false;
                    }
                }

                if mode == 8 {
                    if field == 1 {
                        if length <= 7 || length > 64 || &record[start..start + 7] != b"stdlib." { return false; }
                        let mut at: Usize = start + 7;
                        while at < end {
                            let ch = record[at];
                            if !(ch >= b'A' && ch <= b'Z') && !(ch >= b'a' && ch <= b'z')
                                && ch != b'_' && !(at > start + 7 && ch >= b'0' && ch <= b'9') {
                                return false;
                            }
                            at += 1;
                        }
                    }
                    if (field == 3 && &record[start..end] != b"x86_64")
                        || (field == 4 && &record[start..end] != b"linux") { return false; }
                }
                if mode == 16 && field == 2 && &record[cursor..end] != b"syscall_boundary" { return false; }
                if mode == 7 && field == 2 && &record[cursor..end] != b"requires" {
                    return false;
                }
                if (mode == 14 || mode == 17) && field == 1
                    && !((body && &record[cursor..end] == b"body_conformance")
                        || (public && &record[cursor..end] == b"public_refinement")
                        || (!body && !public && &record[cursor..end] == b"call_compatibility")) {
                    return false;
                }
                if mode == 15 || mode == 18 {
                    if field == 2 && &record[cursor..end] != b"VERIFIED"
                        && &record[cursor..end] != b"PROVED_UNDER_ASSUMPTION"
                        && &record[cursor..end] != b"ASSUMED" {
                        return false;
                    }
                    if field == 5 && length == 0 { return false; }
                    if field == 4 {
                        if length == 0 || length > 39 || (length > 1 && record[cursor] == b'0') {
                            return false;
                        }
                        let mut index = cursor;
                        let mut timestamp: U128 = 0;
                        while index < end {
                            let byte = record[index];
                            if byte < b'0' || byte > b'9' { return false; }
                            let digit = (byte - b'0') as U128;
                            if timestamp > (340282366920938463463374607431768211455_u128 - digit) / 10 {
                                return false;
                            }
                            timestamp = timestamp * 10 + digit;
                            index += 1;
                        }
                    }
                }

                // Preserve bytes as (offset, length) spans in the decoded record.
                let base = field * 8;
                let mut part: Usize = 0;
                while part < 4 {
                    fields[base + part] = ((start >> (part * 8)) & 255) as U8;
                    fields[base + 4 + part] = ((length >> (part * 8)) & 255) as U8;
                    part += 1;
                }
                cursor = end;
                field += 1;
            }
            cursor == limit
        }
    }
}

fn comparison_body() -> Value {
    let utf8 = DirectCall {
        impl_hash: UTF8.into(),
        required_contract_hash: EMPTY.into(),
    };
    json!({"encoding_version":AST_ENCODING_VERSION,"body":{
        "kind":KIND,
        "argument_roles":["shared_record_bytes","u8_mode","exclusive_span_bytes"],
        "result":"bool",
        "ordered_schemas":[
            {"modes":[1],"keys":[18,34,42,50,58,66],"extra_hex_fields":[2,3]},
            {"modes":[2],"keys":[10,18]},
            {"modes":[3,4],"keys":[18,26,34],"extra_hex_fields":[2]},
            {"modes":[5],"keys":[18,26,34,50,58],"extra_hex_fields":[1,2]},
            {"modes":[6],"keys":[18,26]},
            {"modes":[7,16],"keys":[18,26,34,50],"extra_hex_fields":[1]},
            {"modes":[8],"keys":[18,26,34,42,50],"extra_hex_fields":[2],"optional_tail_at":3},
            {"modes":[10],"keys":[18,26,42]},
            {"modes":[17],"when":"public_refinement","keys":[18,26,34,58,74],"hex_except_field":1},
            {"modes":[14,17],"when":"body_conformance","keys":[18,26,34,74],"hex_except_field":1},
            {"modes":[14,17],"when":"otherwise","keys":[18,26,34,42,66,74],"hex_except_field":1},
            {"modes":[15],"keys":[18,26,34,42,58],"extra_hex_fields":[1,3]},
            {"modes":[18],"keys":[18,26,34,42,58,66],"extra_hex_fields":[1,3],"optional_tail_at":5}
        ],
        "subtype_selection":[
            {"modes":[14,17],"offset":68,"literal":"body_conformance"},
            {"modes":[17],"offset":68,"literal":"public_refinement"}
        ],
        "limits":{"record_bytes":1048576,"output_bytes_per_schema_field":8,
                  "other_mode":"reject","check_before_output":true},
        "field_read":{
            "key":"one_literal_byte_in_schema_order",
            "length":{"base":128,"low_bits":7,"max_shift":14,"require_minimal":true},
            "payload":"length_bytes_within_remaining_input",
            "final":"exact_consumption_unless_at_optional_tail_with_no_remaining_input"
        },
        "requires_payload":{"mode":7,"field":3,"inclusive_length":[3,129],
                            "nested_key":18,"nested_one_byte_length":true,"skip_prefix":2},
        "payload_validation":{
            "hex":{"includes_first_field":true,"length":64,"alphabet":"0123456789abcdef"},
            "text":{"call":utf8,"nonempty_field_1_unless_mode":5,"span":"after_nested_prefix_if_present"},
            "raw_fields":[[10,2],[16,3],[18,5]],
            "structure_name":{"mode":8,"field":1,"prefix":"stdlib.","length":[8,64],
                              "ident_first":"ascii_letters_or_underscore","ident_rest":"ascii_alnum_or_underscore"},
            "structure_targets":{"mode":8,"required_if_present":[[3,"x86_64"],[4,"linux"]]},
            "rule_kinds":{"field":2,"values":[[7,"requires"],[16,"syscall_boundary"]]},
            "obligation_kinds":{"modes":[14,17],"field":1,"requires_selected_subtype":true,
                                "values":["body_conformance","public_refinement","call_compatibility"]},
            "run":{"modes":[15,18],"status_field":2,
                   "statuses":["VERIFIED","PROVED_UNDER_ASSUMPTION","ASSUMED"],
                   "decimal_field":4,"base":10,"type":"u128","bounds_digits":[1,39],
                   "leading_zero_only_for_zero":true,"checked_accumulation":true,
                   "certificate_field":5,"present_certificate_nonempty":true}
        },
        "output":{
            "clear_before_fields":[{"mode":8,"range":[24,40]},{"mode":18,"range":[40,48]}],
            "each_accepted_field":{"position": "field_index_times_eight",
                                   "values":["payload_offset","payload_length"],"encoding":"two_little_endian_u32"},
            "on_late_rejection":"retain_clear_and_prior_fields",
            "outside_written_ranges":"preserve"
        }
    }})
}

/// Require every original statement and the only retained provider.
pub fn project(source: &Block) -> Result<Value> {
    if source.to_token_stream().to_string() != grammar().to_token_stream().to_string() {
        return Err(invalid("changed archived record span body"));
    }
    Ok(comparison_body())
}

/// Decode only the exact closed comparison representation.
pub(super) fn canonical_body(ast: &Value) -> Result<Value> {
    let expected = comparison_body();
    if *ast != expected {
        return Err(invalid("noncanonical archived record span comparison"));
    }
    Ok(expected)
}
