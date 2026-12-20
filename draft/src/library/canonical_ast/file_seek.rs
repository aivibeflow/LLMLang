//! Closed comparison form for the archived Linux File seek wrapper.

use super::{DirectCall, AST_ENCODING_VERSION};
use crate::{invalid, Result};
use quote::{format_ident, ToTokens};
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub(crate) const KIND: &str = "file_seek_comparison";
const FILE: &str = "b696c03cf5606543546a390abcc5e9ae1c8aff95d2b5482c293ae75ba6c437ae";
const FROM: &str = "588c24721a1c1577df8dd71a2d227cbb0db45b07af1ed09f2e10cbd8f5f7c64a";
const ERROR: &str = "1388b92c579697fab97647513904002f7b4e2e13f70940381f8bf22e67f228c7";
const LSEEK: &str = "56adfcfbc610b734123b587eb3fb78282a89952f48e0f524e094be86da5e8263";
const CONTRACT: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";

/// Project the archived named source with the exact historical lseek edge.
pub fn project(source: &str, provider: &DirectCall) -> Result<Value> {
    if provider.impl_hash != LSEEK || provider.required_contract_hash != CONTRACT {
        return Err(invalid("archived File seek requires its exact lseek provider"));
    }
    let actual: Block = syn::parse_str(source).map_err(|_| invalid("invalid File seek source"))?;
    let from = format_ident!("Constant_{FROM}");
    let error = format_ident!("Constant_{ERROR}");
    let expected: Block = parse_quote! {
        {
            let (offset, origin) = match from {
                #from::Start(offset) => {
                    if offset > 9223372036854775807u64 {
                        return Err(#error::InvalidInput);
                    }
                    (offset as I64, 0u32)
                },
                #from::Current(offset) => (offset, 1u32),
                #from::End(offset) => (offset, 2u32),
            };
            let position = unsafe { syscalls::lseek(resource::get(file) as U32, offset, origin) } as I64;
            if position < 0i64 {
                return Err(match position {
                    -22i64 | -75i64 => #error::InvalidInput,
                    -29i64 => #error::Unsupported,
                    -1i64 | -13i64 | -30i64 => #error::PermissionDenied,
                    -4i64 => #error::Interrupted,
                    -28i64 | -122i64 => #error::StorageFull,
                    -38i64 | -95i64 => #error::Unsupported,
                    _ => #error::Other,
                });
            }
            Ok(position as U64)
        }
    };
    if actual.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(invalid("archived named File seek body differs"));
    }
    Ok(body())
}

fn body() -> Value {
    json!({
        "encoding_version": AST_ENCODING_VERSION,
        "body": {
            "kind": KIND,
            "file": {"struct_impl_hash": FILE},
            "from": {"constant_hash": FROM},
            "error": {"constant_hash": ERROR},
            "seek": {
                "kind": "direct_call",
                "reference": {"impl_hash": LSEEK, "required_contract_hash": CONTRACT}
            },
            "origins": [
                {"from": "Start", "word": 0, "offset": "u64_to_i64", "maximum": i64::MAX,
                 "above_maximum": "InvalidInput"},
                {"from": "Current", "word": 1, "offset": "signed_identity"},
                {"from": "End", "word": 2, "offset": "signed_identity"}
            ],
            "operands": [
                {"descriptor_parameter": 0, "receiver": "exclusive", "type": "u32"},
                {"offset": "i64"},
                {"origin": "u32"}
            ],
            "result": {"negative": "map_errno", "nonnegative": "convert_i64_to_u64"},
            "errno": [
                {"values": [-22, -75], "variant": "InvalidInput"},
                {"values": [-29], "variant": "Unsupported"},
                {"values": [-1, -13, -30], "variant": "PermissionDenied"},
                {"values": [-4], "variant": "Interrupted"},
                {"values": [-28, -122], "variant": "StorageFull"},
                {"values": [-38, -95], "variant": "Unsupported"}
            ],
            "otherwise": "Other"
        }
    })
}

/// Reject changed offsets, result handling, exact provider or other malformed comparison fields.
pub(super) fn canonical_body(ast: &Value) -> Result<Value> {
    let expected = body();
    if *ast != expected {
        return Err(invalid("noncanonical archived File seek body"));
    }
    Ok(expected)
}
