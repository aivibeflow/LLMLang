//! Closed comparison form for the archived Linux and Darwin read_exact loops.

use super::AST_ENCODING_VERSION;
use crate::{invalid, Result};
use quote::{format_ident, ToTokens};
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub(crate) const KIND: &str = "file_read_exact_comparison";
const LINUX_FILE: &str = "b696c03cf5606543546a390abcc5e9ae1c8aff95d2b5482c293ae75ba6c437ae";
const DARWIN_FILE: &str = "41142a7528b9ef231d508978e271a0bfb8eb2f63e6e3c4ca2d84bae0099cabfb";
const LINUX_READ: &str = "b128be45aa0496db2f3997e016f6f233849db009edcfa47c3a380fe94b7bcfcc";
const DARWIN_READ: &str = "c17397ab528dd38776db63e32695db5c4b4f41dc87c84cad5a4bc4426b419ebe";
const READ_CONTRACT: &str = "e32822e53a58d3fae394ba8e70159de7ad5dd5e7cc205fb912f73776a0a5c907";
const OUTCOME: &str = "6b3eb99b6c42b13151ac028368e4bf6b4f2629f4e2a5572c55ae49c169a2ff47";
const ERROR: &str = "1388b92c579697fab97647513904002f7b4e2e13f70940381f8bf22e67f228c7";
const TRANSFER_ERROR: &str = "8d4877a2a761915f823c768bbc0aec04b211a6fb56f1257baec5ca1f6b39eb8f";

/// Project the complete archived source after resolving its exact named read requirement.
pub fn project(source: &str, reader: &super::DirectCall) -> Result<Value> {
    let file = file_for_reader(reader)?;
    let actual: Block = syn::parse_str(source).map_err(|_| invalid("invalid read_exact source"))?;
    let expected = source_block(TRANSFER_ERROR, &format_ident!("Usize"));
    if actual.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(invalid("archived named read_exact loop differs"));
    }
    Ok(body(file, reader))
}

pub(super) fn source_block(record: &str, size: &syn::Ident) -> Block {
    let transfer = format_ident!("Record_{record}");
    let error = format_ident!("Constant_{ERROR}");
    let outcome = format_ident!("Constant_{OUTCOME}");
    let expected: Block = parse_quote! {
        {
            let mut transferred = 0u64;
            let length = slice::len(dst) as U64;
            while transferred < length {
                match stdlib::io::read(file, &mut dst[transferred as #size..]) {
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
    expected
}

/// Check the provider and recover the matching nominal File identity.
fn file_for_reader(reader: &super::DirectCall) -> Result<&'static str> {
    match (reader.impl_hash.as_str(), reader.required_contract_hash.as_str()) {
        (LINUX_READ, READ_CONTRACT) => Ok(LINUX_FILE),
        (DARWIN_READ, READ_CONTRACT) => Ok(DARWIN_FILE),
        _ => Err(invalid("archived read_exact requires its exact File read")),
    }
}

fn body(file: &str, reader: &super::DirectCall) -> Value {
    json!({
        "encoding_version": AST_ENCODING_VERSION,
        "body": {
            "kind": KIND,
            "file": {"struct_impl_hash": file},
            "transfer_error": {"struct_impl_hash": TRANSFER_ERROR},
            "read_outcome": {"constant_hash": OUTCOME},
            "io_error": {"constant_hash": ERROR},
            "reader": {
                "kind": "direct_call",
                "reference": reader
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
    let reader: super::DirectCall =
        serde_json::from_value(ast["body"]["reader"]["reference"].clone())?;
    let expected = body(file_for_reader(&reader)?, &reader);
    if *ast != expected {
        return Err(invalid("noncanonical archived read_exact body"));
    }
    Ok(expected)
}
