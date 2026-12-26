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
pub const PREAD: &str = "05e43fa64112a988f6ad5c026be01c8fe776e676874b9a94875eef1637f66da6";
pub const PWRITE: &str = "e7002b3273044495471456707bd2b0692da6361bf6284343a45002ec838dca02";
pub const PREAD_SIGNATURE: &str =
    "f4e933fdfbc3d18f80e5e8726d96060ac157c8736ec330987a5d11b35b06c617";
pub const PWRITE_SIGNATURE: &str =
    "73f5438a92d4947f119b456c817c42796ac595336510ebeb0cb713ff686b49e4";
pub const PREAD_SYSCALL: &str = "69eb6e3b6a8d7a19bd681436e1825fdb70b58fb4fb3ca65f6b3690552b29cd98";
pub const PWRITE_SYSCALL: &str = "a014baa85d69f823037ea0a421441fc56034405151f59a964f8b76b31c8acab1";
const EMPTY: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";
const LIBC_VERSION: &str = "7b4bc2ff5e5156f04d685c683fc05856ca7c5f20b052b1c2d8ea6a8a42db20e4";
const SYS_VERSION: &str = "12e672b313d44ffbf5cb3b6525a5a09a19e7089f281ce5372303e90792ee13df";
const SYS_SNAPSHOT: &str = "01727a36a17aa09cb464d3bcbc3f294534c9966636f925fd4c6d581420c01661";

#[derive(Clone, Copy)]
pub enum Direction {
    Read,
    Write,
    Pread,
    Pwrite,
}

impl Direction {
    /// Whether the archived veneer takes an additional signed byte offset.
    pub fn positioned(self) -> bool {
        matches!(self, Self::Pread | Self::Pwrite)
    }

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
            Self::Pread => (
                "syscalls.pread64",
                PREAD_SYSCALL,
                "d0a0407e951ec323d7901c0a1d549907d91c99616dee630ca59f2ebe919139e1",
                "f4629b374c7e87143e50a4f98f4e3eb9a2ab8b731c9e9ed44e6c113c30a63f74",
            ),
            Self::Pwrite => (
                "syscalls.pwrite64",
                PWRITE_SYSCALL,
                "6ef99503d24c91023b42e4c305ec3df8f3631f7106022b62f82777a693691cd5",
                "9e954fa3aeb46b17ca44addbcc75f93fd6de5e12b0c1a7c46fa34e62810532d1",
            ),
        };
        let (errno_name, errno_interface, errno_contract, errno_signature, errno_impl) =
            if self.positioned() {
                (
                    "libc.errno_set",
                    "494fd306bb706a5a02eb47d8e38c3143ee30a0dbb58a5685b28e0105576a25b4",
                    errno::SET_CONTRACT,
                    errno::SET_SIGNATURE,
                    errno::SET,
                )
            } else {
                (
                    "libc.errno_location",
                    "543b83f8bb9daf67d7c46c25a0ed05af1abf9fd45163faa151ed08432d997572",
                    errno::LOCATION_CONTRACT,
                    errno::LOCATION_SIGNATURE,
                    errno::LOCATION,
                )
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
                qualified_interface: errno_name.into(),
                interface_hash: errno_interface.into(),
                required_contract_hash: errno_contract.into(),
                function_signature_hash: errno_signature.into(),
                implementation_hash: errno_impl.into(),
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
            Self::Pread => ("pread", "llmlang_c_pread", "void_ptr", 17),
            Self::Pwrite => ("pwrite", "llmlang_c_pwrite", "const_void_ptr", 18),
        };
        let mut c_arguments = vec!["int", pointer, "size_t"];
        let mut arguments = vec!["fd_as_u32", "original_buffer", "count_as_native_usize"];
        let on_negative = if self.positioned() {
            c_arguments.push("off_t");
            arguments.push("offset_as_signed_i64_word");
            json!({"setter": providers[1], "argument": "negated_raw_as_i32", "result": -1})
        } else {
            json!({"location": providers[1], "store": "negated_raw_as_i32", "result": -1})
        };
        Ok(json!({
            "encoding_version": AST_ENCODING_VERSION,
            "body": {
                "kind": KIND,
                "direction": kind,
                "target": {"arch":"x86_64","os":"linux"},
                "c_export": {"symbol": symbol, "abi":"linux-x86_64-sysv",
                             "arguments": c_arguments, "result": "ssize_t"},
                "arguments": arguments,
                "kernel": {"provider": providers[0], "number": number, "raw_result_as": "i64"},
                "on_negative": on_negative,
                "otherwise": "return_raw_without_errno_store"
            }
        }))
    }

    /// Recognize the entire archived statement and return order before encoding it.
    pub fn project(self, source: &str, providers: &[Provider; 2]) -> Result<Value> {
        let syscall = match self {
            Self::Read => format_ident!("read"),
            Self::Write => format_ident!("write"),
            Self::Pread => format_ident!("pread64"),
            Self::Pwrite => format_ident!("pwrite64"),
        };
        let offset = self.positioned().then(|| quote::quote!(, offset));
        let errno_store = if self.positioned() {
            quote::quote!(libc::errno_set((-raw) as I32))
        } else {
            quote::quote!(*libc::errno_location() = (-raw) as I32)
        };
        let expected: Block = parse_quote!({
            unsafe {
                let raw = syscalls::#syscall(fd as U32, buffer, count as Usize #offset) as I64;
                if raw < 0i64 {
                    #errno_store;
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
        Some("pread") => Direction::Pread,
        Some("pwrite") => Direction::Pwrite,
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
