//! Closed comparison form for the archived Linux read_exact loop.

use super::AST_ENCODING_VERSION;
use crate::{invalid, Result};
use quote::{format_ident, ToTokens};
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub(crate) const KIND: &str = "file_read_exact_comparison";
const FILE: &str = "b696c03cf5606543546a390abcc5e9ae1c8aff95d2b5482c293ae75ba6c437ae";
const READ: &str = "b128be45aa0496db2f3997e016f6f233849db009edcfa47c3a380fe94b7bcfcc";
const READ_CONTRACT: &str = "e32822e53a58d3fae394ba8e70159de7ad5dd5e7cc205fb912f73776a0a5c907";
const OUTCOME: &str = "6b3eb99b6c42b13151ac028368e4bf6b4f2629f4e2a5572c55ae49c169a2ff47";
const ERROR: &str = "1388b92c579697fab97647513904002f7b4e2e13f70940381f8bf22e67f228c7";
const TRANSFER_ERROR: &str = "8d4877a2a761915f823c768bbc0aec04b211a6fb56f1257baec5ca1f6b39eb8f";

/// Project the complete archived source after resolving its exact named read requirement.
pub fn project(source: &str, reader: &super::DirectCall) -> Result<Value> {
    if reader.impl_hash != READ || reader.required_contract_hash != READ_CONTRACT {
        return Err(invalid("archived read_exact requires its exact File read"));
    }
    let actual: Block = syn::parse_str(source).map_err(|_| invalid("invalid read_exact source"))?;
    let transfer = format_ident!("Record_{TRANSFER_ERROR}");
    let error = format_ident!("Constant_{ERROR}");
    let outcome = format_ident!("Constant_{OUTCOME}");
    let expected: Block = parse_quote! {
        {
            let mut transferred = 0u64;
            let length = slice::len(dst) as U64;
            while transferred < length {
                match stdlib::io::read(file, &mut dst[transferred as Usize..]) {
                    Ok(#outcome::Bytes(count)) => transferred += count,
                    Ok(#outcome::Eof | #outcome::EmptyRequest) =>
                        return Err(#transfer { cause: #error::UnexpectedEof, transferred, }),
                    Err(#error::Interrupted) => continue,
                    Err(cause) => return Err(#transfer { cause, transferred }),
                }
            }
            Ok(())
        }
    };
    if actual.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(invalid("archived named read_exact loop differs"));
    }
    Ok(body())
}

fn body() -> Value {
    json!({
        "encoding_version": AST_ENCODING_VERSION,
        "body": {
            "kind": KIND,
            "file": {"struct_impl_hash": FILE},
            "transfer_error": {"struct_impl_hash": TRANSFER_ERROR},
            "read_outcome": {"constant_hash": OUTCOME},
            "io_error": {"constant_hash": ERROR},
            "reader": {
                "kind": "direct_call",
                "reference": {"impl_hash": READ, "required_contract_hash": READ_CONTRACT}
            },
            "initial_transferred": {"type": "u64", "value": 0},
            "length": {"intrinsic": "slice::len", "parameter": 1, "type": "u64"},
            "guard": "transferred_lt_length",
            "operands": [
                {"exclusive_file_parameter": 0},
                {"exclusive_suffix_parameter": 1, "start": "transferred", "index_type": "usize"}
            ],
            "branches": [
                {"bytes": "advance_by_count"},
                {"eof_or_empty_request": {"cause": "UnexpectedEof", "transferred": "preserve"}},
                {"interrupted": "retry_without_advance"},
                {"other_error": {"cause": "propagate", "transferred": "preserve"}}
            ],
            "normal_completion": "ok_unit"
        }
    })
}

/// Reject malformed control flow, provenance or bounds before computing a BodyHash.
pub(super) fn canonical_body(ast: &Value) -> Result<Value> {
    let expected = body();
    if *ast != expected {
        return Err(invalid("noncanonical archived read_exact body"));
    }
    Ok(expected)
}
