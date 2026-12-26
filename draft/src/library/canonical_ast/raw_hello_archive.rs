//! Closed canonical comparison of the archived raw stdout example.

use super::{bootstrap_stdio::Provider, AST_ENCODING_VERSION, BOOTSTRAP_LENGTH_CONTRACT};
use crate::{invalid, Result};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub(crate) const KIND: &str = "raw_hello_archive_comparison";
pub const MESSAGE: &[u8] = b"Hello, world!\n";
pub const WRITE: &str = "964206d68d5b014cbed8f8e84a1e256e89f3202e777b22cabbf7836c662edc88";
pub const RAW: &str = "19658493cb4c10f2de01323bd32426b74f36e3e869b080e9de3f50b26b3fded7";

fn expected_writer() -> Provider {
    Provider {
        version_hash: "12e672b313d44ffbf5cb3b6525a5a09a19e7089f281ce5372303e90792ee13df".into(),
        snapshot_id: "01727a36a17aa09cb464d3bcbc3f294534c9966636f925fd4c6d581420c01661".into(),
        qualified_interface: "syscalls.write".into(),
        interface_hash: "93eb0d9b033af50dea2da855154a8a42099a1dd476b2c475a1df62a4d8693731".into(),
        required_contract_hash: BOOTSTRAP_LENGTH_CONTRACT.into(),
        function_signature_hash: "1858ad92e63e7d588c52742695a41cc721d32c0273772ccd5600221f59f074ce"
            .into(),
        implementation_hash: WRITE.into(),
    }
}

/// Record the exact provider, shared suffix borrow, signed retry and exit paths.
pub fn comparison_body(writer: &Provider) -> Result<Value> {
    if *writer != expected_writer() {
        return Err(invalid("changed archived raw hello writer"));
    }
    Ok(json!({"encoding_version": AST_ENCODING_VERSION, "body": {
        "kind": KIND,
        "target": {"arch":"x86_64","os":"linux"},
        "signature": "() -> ExitStatus",
        "descriptor": 1,
        "message": MESSAGE,
        "sent_initial": 0,
        "while": "sent_lt_message_length",
        "write": {
            "provider": writer,
            "arguments": ["descriptor", "message_suffix_from_sent", "remaining_suffix_length"],
            "raw_syscall_implementation": RAW,
            "raw_syscall_number": 1,
            "result": "signed_raw_abi_result"
        },
        "outcomes": [
            {"result": -4,"action":"retry_unchanged"},
            {"result":"nonpositive","action":"return","status":1},
            {"result":"positive","action":"advance_sent_by_count"}
        ],
        "completed_status": 0
    }}))
}

/// Check every source operation before projecting the comparison body.
pub fn project(source: &str, writer: &Provider) -> Result<Value> {
    let message = syn::LitByteStr::new(MESSAGE, proc_macro2::Span::call_site());
    let expected: Block = parse_quote!({
        let stdout = 1;
        let message = #message;
        let mut sent = 0;
        while sent < slice::len(message) {
            let remaining = &message[sent..];
            let written = unsafe { write(stdout, remaining, slice::len(remaining)) };
            if written == -EINTR { continue; }
            if written <= 0 { return 1; }
            sent += written as Usize;
        }
        return 0;
    });
    let actual: Block =
        syn::parse_str(source).map_err(|_| invalid("invalid archived raw hello source"))?;
    if actual.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(invalid("changed archived raw hello source"));
    }
    comparison_body(writer)
}

/// Rebuild the only accepted archive comparison body.
pub(super) fn canonical_body(ast: &Value) -> Result<Value> {
    let expected = comparison_body(&expected_writer())?;
    if *ast != expected {
        return Err(invalid("noncanonical archived raw hello body"));
    }
    Ok(expected)
}
