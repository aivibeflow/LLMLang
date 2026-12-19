//! Comparison shape for the archived conversion from a byte slice to an owned C string.

use super::{PackageCall, AST_ENCODING_VERSION};
use crate::{invalid, Result};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub(crate) const SIGNATURE: &str = "(input: ByteSlice) -> CStringResult";

/// Build the checked comparison body with the exact three retained interface requirements.
pub(crate) fn body(calls: &[PackageCall; 3]) -> Result<Value> {
    for (call, (package, name, signature)) in calls.iter().zip([
        (
            "stdlib",
            "stdlib.first_byte",
            "(bytes: ByteSlice, needle: U8) -> Option<Usize>",
        ),
        (
            "stdlib",
            "stdlib.append_bytes",
            "(output: \"&mut Allocation<U8>\", input: Sequence<U8>) -> Bool",
        ),
        ("builtin", "builtin.trap", "() -> Never"),
    ]) {
        call.validate()?;
        crate::resolve_function_signature(
            &super::file_acquisition::manifest(),
            &call.function_signature_hash,
            signature,
        )?;
        if call.package_slot != package
            || call.qualified_interface != name
            || call.required_interface_hash
                != crate::semantic_identity::interface_hash(
                    name,
                    &call.required_contract_hash,
                    &call.function_signature_hash,
                )?
        {
            return Err(invalid(
                "C-string comparison requires the exact scan, append and trap interfaces",
            ));
        }
    }
    let [scan, append, trap] = calls;
    Ok(json!({
        "encoding_version": AST_ENCODING_VERSION,
        "body": {
            "kind": "owned_c_string",
            "capacity": {"input_length": 0, "extra_bytes": 1},
            "scan": {"call": scan, "needle": 0, "position": "first"},
            "copy": {"call": append, "input": 0},
            "on_append_failure": trap,
            "outcomes": [
                {"kind": "nul_error", "input": "original_bytes", "position": "first_match"},
                {"kind": "terminated", "append": [0], "move": "allocation"}
            ],
        },
    }))
}

/// Reject noncanonical comparison data even when every contained pin is valid.
pub(crate) fn canonical_body(ast: &Value) -> Result<Value> {
    let node = &ast["body"];
    let calls = [
        serde_json::from_value(node["scan"]["call"].clone())?,
        serde_json::from_value(node["copy"]["call"].clone())?,
        serde_json::from_value(node["on_append_failure"].clone())?,
    ];
    let canonical = body(&calls)?;
    if canonical != *ast {
        return Err(invalid("noncanonical owned C-string comparison body"));
    }
    Ok(canonical)
}

/// Check the whole named conversion, including ownership transfer and both trap branches.
pub(crate) fn project(source: &str, calls: &[PackageCall; 3]) -> Result<(String, Value)> {
    let expected: Block = parse_quote!({
        let mut buffer: Allocation<U8> = allocation::values(slice::len(input) + 1);
        let nul_position = stdlib::first_byte(input, 0u8);
        if !stdlib::append_bytes(&mut buffer, input) {
            builtin::trap();
        }
        match nul_position {
            Some(position) => c_string::nul_error(buffer, position),
            None => {
                if !stdlib::append_bytes(&mut buffer, &[0u8]) {
                    builtin::trap();
                }
                c_string::from_terminated(buffer)
            }
        }
    });
    let canonical = expected.to_token_stream().to_string();
    let parsed: Block =
        syn::parse_str(source).map_err(|_| invalid("invalid named C-string conversion"))?;
    if parsed.to_token_stream().to_string() != canonical {
        return Err(invalid(
            "named C-string conversion changed its allocation, calls or outcomes",
        ));
    }
    Ok((canonical, body(calls)?))
}
