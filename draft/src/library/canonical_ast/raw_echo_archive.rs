//! Closed canonical comparison of the archived read/write echo.

use super::{
    bootstrap_stdio::Provider,
    raw_hello_archive::{RAW, WRITE},
    AST_ENCODING_VERSION, BOOTSTRAP_LENGTH_CONTRACT,
};
use crate::{invalid, Result};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub(crate) const KIND: &str = "raw_echo_archive_comparison";
pub const READ: &str = "3c031b9d4aeaeabca997a31c3b7210f6c4631d06176e3a1ed3ca1d73007ee04e";
pub const DIAGNOSTIC: &str = "03e62404d54ea7b0815325c20941753665c0e69a2441ba521c67a6856c4f1d27";
const SYSCALLS_VERSION: &str = "12e672b313d44ffbf5cb3b6525a5a09a19e7089f281ce5372303e90792ee13df";
const SYSCALLS_SNAPSHOT: &str = "01727a36a17aa09cb464d3bcbc3f294534c9966636f925fd4c6d581420c01661";

fn expected_providers() -> [Provider; 3] {
    [
        (
            SYSCALLS_VERSION,
            SYSCALLS_SNAPSHOT,
            "syscalls.read",
            "8cf33cac0ee2dad9a642eca6ca6605652e16a80ce4448cbfe4f5260efe946dc3",
            BOOTSTRAP_LENGTH_CONTRACT,
            "5d7d3787f28fd24aae4c86a129ce1ec5291fdb59132bff45dd2b70131a66b96b",
            READ,
        ),
        (
            SYSCALLS_VERSION,
            SYSCALLS_SNAPSHOT,
            "syscalls.write",
            "93eb0d9b033af50dea2da855154a8a42099a1dd476b2c475a1df62a4d8693731",
            BOOTSTRAP_LENGTH_CONTRACT,
            "1858ad92e63e7d588c52742695a41cc721d32c0273772ccd5600221f59f074ce",
            WRITE,
        ),
        (
            "7b4bc2ff5e5156f04d685c683fc05856ca7c5f20b052b1c2d8ea6a8a42db20e4",
            "4c0d06fdcc0202f36fe117f26aef2ebdf42a855deb9e7809123eccb73203acab",
            "libc.errno_message",
            "217234669afd2d5b24a7b8d576c1022d9c2d641d1ae986841f39f749b74d1e6e",
            "26dd5509c35bd711c9a34574b7f6037ea07612b32dd3c02d9441e9207fb9d0a4",
            "92b696984278223664d796554e8236a6d3104f06e11fd7fc80ac753e547a6c6c",
            DIAGNOSTIC,
        ),
    ]
    .map(
        |(version, snapshot, name, interface, contract, signature, implementation)| Provider {
            version_hash: version.into(),
            snapshot_id: snapshot.into(),
            qualified_interface: name.into(),
            interface_hash: interface.into(),
            required_contract_hash: contract.into(),
            function_signature_hash: signature.into(),
            implementation_hash: implementation.into(),
        },
    )
}

/// Preserve the exact descriptors, prefix bounds, labelled exits and signed results.
pub fn comparison_body(providers: &[Provider; 3]) -> Result<Value> {
    if *providers != expected_providers() {
        return Err(invalid("changed archived raw echo providers"));
    }
    let [read, write, diagnostic] = providers;
    Ok(json!({"encoding_version": AST_ENCODING_VERSION, "body": {
        "kind": KIND,
        "target": {"arch":"x86_64","os":"linux"},
        "signature": "() -> ExitStatus",
        "buffer": {"initialized_byte":0,"extent":8192,"lifetime":"whole_entry"},
        "raw_syscall_implementation": RAW,
        "read_loop": {
            "provider":read,
            "number":0,
            "descriptor":0,
            "arguments":["descriptor","whole_exclusive_buffer","buffer_extent"],
            "outcomes":[
                {"result":-4,"action":"retry_read"},
                {"result":"other_negative","action":"exit_read_loop_with_error"},
                {"result":0,"action":"return","status":0},
                {"result":"positive","action":"widen_count_and_enter_write_loop"}
            ],
            "write_loop":{
                "provider":write,
                "number":1,
                "descriptor":1,
                "sent_initial":0,
                "guard":"sent_lt_count",
                "arguments":["descriptor","shared_buffer_sent_to_count","count_minus_sent"],
                "outcomes":[
                    {"result":-4,"action":"retry_same_suffix"},
                    {"result":"other_negative","action":"exit_read_loop_with_error"},
                    {"result":0,"action":"return","status":1},
                    {"result":"positive","action":"advance_sent_by_count"}
                ],
                "completed":"read_next_chunk"
            }
        },
        "error_path":{
            "formatter":diagnostic,
            "formatter_argument":"negated_signed_error",
            "write_provider":"same_syscalls_write",
            "descriptor":2,
            "arguments":["descriptor","shared_complete_formatted_bytes","formatted_bytes_length"],
            "write_result":"discard_once","return_status":1
        }
    }}))
}

/// Check every authored operation of the archived entry.
pub fn project(source: &str, providers: &[Provider; 3]) -> Result<Value> {
    let expected: Block = parse_quote!({
        let mut buffer = [0_u8; 8192];
        let capacity = slice::len(buffer);
        let error = 'echo: loop {
            let count = unsafe { syscalls::read(0, &mut buffer, capacity) };
            if count == -EINTR {
                continue;
            }
            if count < 0 {
                break count;
            }
            if count == 0 {
                return 0;
            }
            let count = count as Usize;
            let mut sent = 0;
            while sent < count {
                let written = unsafe { syscalls::write(1, &buffer[sent..count], count - sent) };
                if written == -EINTR {
                    continue;
                }
                if written < 0 {
                    break 'echo written;
                }
                if written == 0 {
                    return 1;
                }
                sent += written as Usize;
            }
        };
        let diagnostic = libc::errno_message(-error);
        unsafe { syscalls::write(2, &diagnostic[..], slice::len(diagnostic)) };
        return 1;
    });
    let actual: Block =
        syn::parse_str(source).map_err(|_| invalid("invalid archived raw echo source"))?;
    if actual.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(invalid("changed archived raw echo source"));
    }
    comparison_body(providers)
}

/// Decode only the pinned archival comparison representation.
pub(super) fn canonical_body(ast: &Value) -> Result<Value> {
    let expected = comparison_body(&expected_providers())?;
    if *ast != expected {
        return Err(invalid("noncanonical archived raw echo body"));
    }
    Ok(expected)
}
