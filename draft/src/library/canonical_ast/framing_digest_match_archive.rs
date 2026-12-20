//! Closed comparison of the archived Boolean digest-verification caller.

use super::{DirectCall, AST_ENCODING_VERSION, BOOTSTRAP_LENGTH_CONTRACT as EMPTY};
use crate::{invalid, Result};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub(crate) const KIND: &str = "framing_digest_match_archive_comparison";
pub const PROVIDER: &str = "b137446b62f21a9bb3cc3685db4ca68ac279238d0839abf611e5cf5e8ec929e9";

fn comparison_body() -> Value {
    let reference = DirectCall {
        impl_hash: PROVIDER.into(),
        required_contract_hash: EMPTY.into(),
    };
    json!({"encoding_version":AST_ENCODING_VERSION,"body":{
        "kind":KIND,
        "signature":"(input: ByteSlice, expected: ByteSlice) -> Bool",
        "result_buffer":{"element":"u8","extent":32,"fill":0},
        "call":{"reference":reference,"arguments":["shared_input","exclusive_entire_result_buffer"]},
        "return":{"short_circuit_and":["provider_success",
            {"equal_shared_byte_sequences":["entire_result_buffer","entire_expected"],"compare_length":true}
        ]}
    }})
}

/// Require the exact zeroed buffer, exclusive full borrow, and short-circuit equality.
pub fn project(source: &Block) -> Result<Value> {
    let expected: Block = parse_quote!({
        let mut actual = [0_u8; 32];
        call(#PROVIDER, #EMPTY, input, &mut actual[..]) && &actual[..] == expected
    });
    if source.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(invalid("changed archived digest verification caller"));
    }
    Ok(comparison_body())
}

/// Decode only this sealed comparison representation.
pub(super) fn canonical_body(ast: &Value) -> Result<Value> {
    let expected = comparison_body();
    if *ast != expected {
        return Err(invalid(
            "noncanonical archived digest verification comparison",
        ));
    }
    Ok(expected)
}
