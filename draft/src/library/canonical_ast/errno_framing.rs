//! Closed comparison body for the archived signed decimal diagnostic.

use super::{PackageCall, AST_ENCODING_VERSION};
use crate::{invalid, Result};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block};

/// Interface requirements in evaluation order, including the shared append and trap.
pub const INTERFACES: [&str; 5] = [
    "stdlib.unsigned_abs",
    "stdlib.decimal_digits",
    "stdlib.write_decimal_digits",
    "stdlib.append_bytes",
    "builtin.trap",
];

/// Project the complete source, including scratch space, append order and failure branches.
pub fn project(source: &str, calls: &[PackageCall; 5]) -> Result<Value> {
    let expected: Block = parse_quote!({
        let prefix = &b"Error: Kernel(Errno("[..];
        let suffix = &b"))\n"[..];
        let sign = if errno < 0 { &b"-"[..] } else { &b""[..] };
        let magnitude = stdlib::unsigned_abs(errno as I64);
        let mut buffer = [0u8; 20];
        let start = stdlib::write_decimal_digits(&mut buffer, stdlib::decimal_digits(magnitude));
        let digits = &buffer[start..];
        let length =
            slice::len(prefix) + slice::len(sign) + slice::len(digits) + slice::len(suffix);
        let mut output: Allocation<U8> = allocation::values(length);
        if !stdlib::append_bytes(&mut output, prefix) {
            builtin::trap();
        }
        if !stdlib::append_bytes(&mut output, sign) {
            builtin::trap();
        }
        if !stdlib::append_bytes(&mut output, digits) {
            builtin::trap();
        }
        if !stdlib::append_bytes(&mut output, suffix) {
            builtin::trap();
        }
        allocation::into_values(output)
    });
    let actual: Block =
        syn::parse_str(source).map_err(|_| invalid("invalid signed diagnostic source"))?;
    if actual.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(invalid("changed signed diagnostic framing or ownership"));
    }
    body(calls)
}

/// Encode the signed magnitude conversion and the ordered byte transfer.
fn body(calls: &[PackageCall; 5]) -> Result<Value> {
    for (call, name) in calls.iter().zip(INTERFACES) {
        call.validate()?;
        let (slot, _) = name.split_once('.').expect("qualified interface constant");
        if call.package_slot != slot
            || call.qualified_interface != name
            || call.required_interface_hash
                != crate::semantic_identity::interface_hash(
                    name,
                    &call.required_contract_hash,
                    &call.function_signature_hash,
                )?
        {
            return Err(invalid("invalid signed diagnostic interface requirement"));
        }
    }
    let [magnitude, digits, write, append, trap] = calls;
    Ok(json!({
        "encoding_version": AST_ENCODING_VERSION,
        "body": {
            "kind": "errno_framing",
            "parameter": "AbiResult",
            "magnitude": { "input": 0, "as": "i64", "call": magnitude },
            "decimal_suffix": { "record": digits, "write": write, "scratch_bytes": 20 },
            "segments": [
                { "literal": b"Error: Kernel(Errno(" },
                { "negative": b"-", "otherwise": [] },
                { "scratch_suffix": "decimal_suffix" },
                { "literal": b"))\n" }
            ],
            "capacity": "sum_of_segment_lengths",
            "append": append,
            "on_append_failure": trap,
            "result": "move_allocation_values"
        }
    }))
}

/// Reject any changed node while retaining each reference in the BodyHash.
pub(super) fn canonical_body(ast: &Value) -> Result<Value> {
    let root = &ast["body"];
    let calls = [
        &root["magnitude"]["call"],
        &root["decimal_suffix"]["record"],
        &root["decimal_suffix"]["write"],
        &root["append"],
        &root["on_append_failure"],
    ];
    let [magnitude, digits, write, append, trap] = calls;
    let canonical = body(&[
        serde_json::from_value(magnitude.clone())?,
        serde_json::from_value(digits.clone())?,
        serde_json::from_value(write.clone())?,
        serde_json::from_value(append.clone())?,
        serde_json::from_value(trap.clone())?,
    ])?;
    if canonical != *ast {
        return Err(invalid("noncanonical signed diagnostic body"));
    }
    Ok(canonical)
}
