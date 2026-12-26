//! Closed comparison of the archived Linux pipe and poll entry.

use super::{bootstrap_stdio::Provider, AST_ENCODING_VERSION, BOOTSTRAP_LENGTH_CONTRACT as EMPTY};
use crate::{invalid, Result};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub(crate) const KIND: &str = "pipe_poll_archive_comparison";
const VERSION: &str = "12e672b313d44ffbf5cb3b6525a5a09a19e7089f281ce5372303e90792ee13df";
const SNAPSHOT: &str = "01727a36a17aa09cb464d3bcbc3f294534c9966636f925fd4c6d581420c01661";

/// Archived operation, implementation, interface, signature, Linux number and arity.
pub const PROVIDERS: [(&str, &str, &str, &str, u16, usize); 5] = [
    (
        "pipe2",
        "796d4563d4c314bd25e1a6cb9cc61f16bf836836bcd9cc22d69c82ab90b72583",
        "8aed4d6c48b91dbbe8a87bafc018c084c6fec3e3e4f1216796790ac0e946d1f3",
        "ce3c9b50bd578e34fadd8e01a430ce520387680e3852f9daab7bf849c838ad85",
        293,
        2,
    ),
    (
        "poll",
        "766da7c90fda0713c2f8f1e30069f32ade063ca689368d65664c44e074f16467",
        "82005670e8c6b116466fd504be11cbc9e27b7711d365d11b9a94007b30c09a9d",
        "bac2c348a2b091ab02abec353d825f8b43c6d8c949004eee7837c872c0be4e29",
        7,
        3,
    ),
    (
        "write",
        "964206d68d5b014cbed8f8e84a1e256e89f3202e777b22cabbf7836c662edc88",
        "93eb0d9b033af50dea2da855154a8a42099a1dd476b2c475a1df62a4d8693731",
        "1858ad92e63e7d588c52742695a41cc721d32c0273772ccd5600221f59f074ce",
        1,
        3,
    ),
    (
        "read",
        "3c031b9d4aeaeabca997a31c3b7210f6c4631d06176e3a1ed3ca1d73007ee04e",
        "8cf33cac0ee2dad9a642eca6ca6605652e16a80ce4448cbfe4f5260efe946dc3",
        "5d7d3787f28fd24aae4c86a129ce1ec5291fdb59132bff45dd2b70131a66b96b",
        0,
        3,
    ),
    (
        "close",
        "f110cded299a0c02ce07b3155baa9b8967a466786208f8aa0d16841fbf6b1fdd",
        "26dffaf28d2476bee8eee5fa3f2979d4dba68c69351d9d457b466085dcbeb201",
        "07a0a26887555c9a1f9fb3b9e323289603d9967ca8eee4b4720d42cda371b64f",
        3,
        1,
    ),
];

fn expected_providers() -> [Provider; 5] {
    PROVIDERS.map(
        |(operation, implementation, interface, signature, _, _)| Provider {
            version_hash: VERSION.into(),
            snapshot_id: SNAPSHOT.into(),
            qualified_interface: format!("syscalls.{operation}"),
            interface_hash: interface.into(),
            required_contract_hash: EMPTY.into(),
            function_signature_hash: signature.into(),
            implementation_hash: implementation.into(),
        },
    )
}

/// Preserve the allocation, transfer, short-circuit order, and both closes.
pub fn comparison_body(providers: &[Provider; 5]) -> Result<Value> {
    if *providers != expected_providers() {
        return Err(invalid("changed archived pipe and poll providers"));
    }
    let [pipe, poll, write, read, close] = providers;
    Ok(json!({"encoding_version": AST_ENCODING_VERSION, "body": {
        "kind": KIND,
        "signature":"() -> ExitStatus",
        "target":{"arch":"x86_64","os":"linux"},
        "acquisition":{"storage":{"element":"i32","initial":[-1,-1]},"call":pipe,
                       "address":{"exclusive_element":0,"writable_elements":2},
                       "flags":524288,"negative_returns":1},
        "poll_descriptor":{"layout":"c","size":8,"alignment":4,
            "fields":[["fd","i32",0],["events","i16",4],["revents","i16",6]],
            "initial":{"fd":"pipe[0]","events":1,"revents":0}},
        "read_byte":{"element":"u8","initial":[0]},
        "short_circuit_all":[
            {"call":poll,"exclusive_pollfd":true,"count":1,"timeout_ms":10,"equals":0},
            {"call":write,"descriptor_index":1,"shared_bytes":[b'x'],"count":1,"equals":1},
            {"call":poll,"exclusive_pollfd":true,"count":1,"timeout_ms":1000,"equals":1},
            {"returned_events_and_mask":1,"not_equals":0},
            {"call":read,"descriptor_index":0,"exclusive_read_byte":true,"count":1,"equals":1},
            {"read_byte_index":0,"equals":b'x'}
        ],
        "descriptor_word":"i32_to_u32_to_usize",
        "cleanup":{"call":close,"ordered_descriptor_indices":[1,0],
                   "after_acquisition_regardless_of_short_circuit":true},
        "result":{"requires":["passed","output_close_zero","input_close_zero"],"success":0,"failure":1}
    }}))
}

/// Project the entire pinned archived source body.
pub fn project(source: &str, providers: &[Provider; 5]) -> Result<Value> {
    let descriptor: syn::Expr = syn::parse_str("pollfd { fd: fds[0], events: POLLIN, revents: 0 }")
        .expect("valid archived pollfd initializer");
    let expected: Block = parse_quote!({
        let mut fds = [-1_i32; 2];
        if unsafe { pipe2(&mut fds[0], O_CLOEXEC) } < 0 {
            return 1;
        }
        let mut entry = #descriptor;
        let mut byte = [0_u8; 1];
        let passed = unsafe { poll(&mut entry, 1, 10) } == 0
            && unsafe { write(fds[1] as U32, b"x", 1) } == 1
            && unsafe { poll(&mut entry, 1, 1000) } == 1
            && entry.revents & POLLIN != 0
            && unsafe { read(fds[0] as U32, &mut byte, 1) } == 1
            && byte[0] == b'x';
        let output_closed = unsafe { close(fds[1] as U32) };
        let input_closed = unsafe { close(fds[0] as U32) };
        if passed && output_closed == 0 && input_closed == 0 {
            return 0;
        }
        return 1;
    });
    let actual: Block =
        syn::parse_str(source).map_err(|_| invalid("invalid archived pipe and poll source"))?;
    if actual.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(invalid("changed archived pipe and poll source"));
    }
    comparison_body(providers)
}

/// Decode only the complete original archive comparison representation.
pub(super) fn canonical_body(ast: &Value) -> Result<Value> {
    let expected = comparison_body(&expected_providers())?;
    if *ast != expected {
        return Err(invalid("noncanonical archived pipe and poll comparison"));
    }
    Ok(expected)
}
