//! Closed comparison form for the archived libc byte-transfer veneers.

use super::{bootstrap_stdio::Provider, errno_access_archive as errno, AST_ENCODING_VERSION};
use crate::{invalid, Result};
use quote::{format_ident, ToTokens};
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub(crate) const KIND: &str = "libc_io_archive_comparison";
pub const READ: &str = "c7f3e0d09d516ebce4c0a6b11fa3f4f90d39fe96829ea340c2fbf1e3bd4514e8";
pub const WRITE: &str = "e6ebb1e81925926cf7e964cfe6648ed62b68e8531601a785cd1d0a2152e5ba78";
pub const READ_SIGNATURE: &str = "0982f8d7e57d97d1bf3b5654f072c0a8ea49151bd404e73504d40c245f9f5e0a";
pub const WRITE_SIGNATURE: &str =
    "58ec2a038c121c064c540e3e7189af67a154891ef3a76423b2400dfb3686cff2";
pub const READ_SYSCALL: &str = "3c031b9d4aeaeabca997a31c3b7210f6c4631d06176e3a1ed3ca1d73007ee04e";
pub const WRITE_SYSCALL: &str = "964206d68d5b014cbed8f8e84a1e256e89f3202e777b22cabbf7836c662edc88";
const EMPTY: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";
const LIBC_VERSION: &str = "7b4bc2ff5e5156f04d685c683fc05856ca7c5f20b052b1c2d8ea6a8a42db20e4";
const SYS_VERSION: &str = "12e672b313d44ffbf5cb3b6525a5a09a19e7089f281ce5372303e90792ee13df";
const SYS_SNAPSHOT: &str = "01727a36a17aa09cb464d3bcbc3f294534c9966636f925fd4c6d581420c01661";

#[derive(Clone, Copy)]
pub enum Direction {
    Read,
    Write,
}

impl Direction {
    fn requirements(self) -> [Provider; 2] {
        let (name, implementation, interface, signature) = match self {
            Self::Read => (
                "syscalls.read",
                READ_SYSCALL,
                "8cf33cac0ee2dad9a642eca6ca6605652e16a80ce4448cbfe4f5260efe946dc3",
                "5d7d3787f28fd24aae4c86a129ce1ec5291fdb59132bff45dd2b70131a66b96b",
            ),
            Self::Write => (
                "syscalls.write",
                WRITE_SYSCALL,
                "93eb0d9b033af50dea2da855154a8a42099a1dd476b2c475a1df62a4d8693731",
                "1858ad92e63e7d588c52742695a41cc721d32c0273772ccd5600221f59f074ce",
            ),
        };
        [
            Provider {
                version_hash: SYS_VERSION.into(),
                snapshot_id: SYS_SNAPSHOT.into(),
                qualified_interface: name.into(),
                interface_hash: interface.into(),
                required_contract_hash: EMPTY.into(),
                function_signature_hash: signature.into(),
                implementation_hash: implementation.into(),
            },
            Provider {
                version_hash: LIBC_VERSION.into(),
                snapshot_id: errno::LIBC_SNAPSHOT.into(),
                qualified_interface: "libc.errno_location".into(),
                interface_hash: "543b83f8bb9daf67d7c46c25a0ed05af1abf9fd45163faa151ed08432d997572"
                    .into(),
                required_contract_hash: errno::LOCATION_CONTRACT.into(),
                function_signature_hash: errno::LOCATION_SIGNATURE.into(),
                implementation_hash: errno::LOCATION.into(),
            },
        ]
    }

    /// Encode the fixed C prototype, exact raw call and conditional errno store.
    pub fn comparison_body(self, providers: &[Provider; 2]) -> Result<Value> {
        if *providers != self.requirements() {
            return Err(invalid("changed archived libc byte transfer providers"));
        }
        let (kind, symbol, pointer, number) = match self {
            Self::Read => ("read", "llmlang_c_read", "void_ptr", 0),
            Self::Write => ("write", "llmlang_c_write", "const_void_ptr", 1),
        };
        Ok(json!({
            "encoding_version": AST_ENCODING_VERSION,
            "body": {
                "kind": KIND,
                "direction": kind,
                "target": {"arch":"x86_64","os":"linux"},
                "c_export": {"symbol": symbol, "abi":"linux-x86_64-sysv",
                             "arguments": ["int", pointer, "size_t"], "result": "ssize_t"},
                "arguments": ["fd_as_u32", "original_buffer", "count_as_native_usize"],
                "kernel": {"provider": providers[0], "number": number, "raw_result_as": "i64"},
                "on_negative": {"location": providers[1], "store": "negated_raw_as_i32", "result": -1},
                "otherwise": "return_raw_without_errno_store"
            }
        }))
    }

    /// Recognize the entire archived statement and return order before encoding it.
    pub fn project(self, source: &str, providers: &[Provider; 2]) -> Result<Value> {
        let syscall = match self {
            Self::Read => format_ident!("read"),
            Self::Write => format_ident!("write"),
        };
        let expected: Block = parse_quote!({
            unsafe {
                let raw = syscalls::#syscall(fd as U32, buffer, count as Usize) as I64;
                if raw < 0i64 {
                    *libc::errno_location() = (-raw) as I32;
                    -1i64
                } else {
                    raw
                }
            }
        });
        let actual: Block = syn::parse_str(source)
            .map_err(|_| invalid("invalid archived libc byte transfer source"))?;
        if actual.to_token_stream().to_string() != expected.to_token_stream().to_string() {
            return Err(invalid("changed archived libc byte transfer body"));
        }
        self.comparison_body(providers)
    }
}

pub(super) fn canonical_body(ast: &Value) -> Result<Value> {
    let direction = match ast["body"]["direction"].as_str() {
        Some("read") => Direction::Read,
        Some("write") => Direction::Write,
        _ => return Err(invalid("unknown archived libc byte transfer direction")),
    };
    let expected = direction.comparison_body(&direction.requirements())?;
    if *ast != expected {
        return Err(invalid(
            "noncanonical archived libc byte transfer comparison",
        ));
    }
    Ok(expected)
}
