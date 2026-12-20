//! Closed archive comparison of lowercase hexadecimal key decoding.

use super::{DirectCall, AST_ENCODING_VERSION, BOOTSTRAP_LENGTH_CONTRACT as EMPTY};
use crate::{invalid, Result};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub(crate) const KIND: &str = "framing_hex_key_archive_comparison";
pub const MATCH: &str = "1d23ce4385dd38b417f0e9eafba160795775a5b08b5d83d806a765d562a63ba7";

fn comparison_body() -> Value {
    let reference = DirectCall {
        impl_hash: MATCH.into(),
        required_contract_hash: EMPTY.into(),
    };
    json!({"encoding_version":AST_ENCODING_VERSION,"body":{
        "kind":KIND,
        "signature":"(key: ByteSlice, material: ByteSlice) -> Bool",
        "caller_premise":{"key_length":64,"alphabet":"0123456789abcdef","validated_before_call":true},
        "local_output":{"element":"u8","length":32,"initial_value":0},
        "decode":{
            "ordered_input_indices":{"start":0,"exclusive_end":64,"step":1},
            "input":"shared_key_prefix",
            "numeric":{"condition":{"at_most":b'9'},"subtract":b'0'},
            "alphabetic":{"subtract":b'a',"add":10},
            "byte_index":"digit_div_2",
            "even_digit":{"set":"nibble_left_shift_4"},
            "odd_digit":{"or":"nibble"},
        },
        "result":{"call":reference,"arguments":["entire_shared_material","entire_shared_local_output"]}
    }})
}

/// Require the complete original decoder and exact delegated comparison.
pub fn project(source: &Block) -> Result<Value> {
    let expected: Block = parse_quote! {
        {
            let mut binary = [0_u8; 32];
            let mut digit: Usize = 0;
            while digit < 64 {
                let byte = key[digit];
                let nibble = if byte <= b'9' { byte - b'0' } else { byte - b'a' + 10 };
                if digit % 2 == 0 {
                    binary[digit / 2] = nibble << 4;
                } else {
                    binary[digit / 2] |= nibble;
                }
                digit += 1;
            }
            call(#MATCH, #EMPTY, material, &binary[..])
        }
    };
    if source.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(invalid("changed archived hexadecimal key decoder"));
    }
    Ok(comparison_body())
}

/// Decode only this sealed comparison representation.
pub(super) fn canonical_body(ast: &Value) -> Result<Value> {
    let expected = comparison_body();
    if *ast != expected {
        return Err(invalid("noncanonical archived hexadecimal key comparison"));
    }
    Ok(expected)
}
