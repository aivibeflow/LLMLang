//! Closed comparison forms for archived Linux libc pathname veneers.

use super::{
    Operation as Descriptor, AST_ENCODING_VERSION, EMPTY, KIND, SYS_SNAPSHOT, SYS_VERSION,
};
use crate::{canonical_ast::bootstrap_stdio::Provider, invalid, Result};
use quote::{format_ident, quote, ToTokens};
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub const OPENAT: &str = "0cc268545bce0dc803df40a16da39fff38032c2060b8d743b4b3a9cdd99196f2";
pub const OPENAT_SIGNATURE: &str =
    "7089694bf55d1fdf5fadc0a4eee6bec23fb35022579f7c09f239bc621a6dc380";
pub const OPENAT_SYSCALL: &str = "e72cff0645c9ff149adeb33ddc72038e3613632c52596644c76bbfc0096f4d41";
pub const TRUNCATE: &str = "e6028513f3f6c6342061fcefadfe18d81f75beb94973098af0d1592eac5ca897";
pub const TRUNCATE_SIGNATURE: &str =
    "74b35a1bed4ea864dbb5590d6bbf1cfeda75cbc8d116fa71dbfb5cf04177f730";
pub const TRUNCATE_SYSCALL: &str =
    "ef596becd62a818e3d355a91a6eb4c3602dde7210861471fbee82fbc521ce5ee";

#[derive(Clone, Copy)]
pub enum Operation {
    OpenAt,
    Truncate,
}

impl Operation {
    fn requirements(self) -> [Provider; 2] {
        let (name, implementation, interface, signature) = match self {
            Self::OpenAt => (
                "syscalls.openat",
                OPENAT_SYSCALL,
                "3564f56600dc71d6f35e116ae51480b137bd39c0491cad900d31c22a6283f168",
                "9533ed413e28343e62f0b8a0aacfc247b9e4b04cd00a911a3e199142bb89f28e",
            ),
            Self::Truncate => (
                "syscalls.truncate",
                TRUNCATE_SYSCALL,
                "480f6216e0864c072a32c13f2441684d1713ad6e35d0b2eb7722b3b9b4ac6664",
                "a741c1fa63d3e40509b05237314df6eba5ae765e2feeee4ac196fe335ee04b89",
            ),
        };
        let [_, errno] = Descriptor::Close.requirements();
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
            errno,
        ]
    }

    /// Bind the C declaration and raw pathname forwarding to the exact archived call edges.
    pub fn comparison_body(self, providers: &[Provider; 2]) -> Result<Value> {
        if self.requirements() != *providers {
            return Err(invalid("changed archived libc pathname providers"));
        }
        let (op, number, inputs, operands, path_index, success): (_, _, &[(_, _)], &[_], _, _) =
            match self {
                Self::OpenAt => (
                    "openat",
                    257,
                    &[
                        ("dirfd", "int"),
                        ("path", "const_char_ptr"),
                        ("flags", "int"),
                        ("mode", "mode_t"),
                    ],
                    &[
                        "dirfd_as_signed_i32_word",
                        "original_const_u8_pointer",
                        "flags_as_signed_i32_word",
                        "mode_as_u16",
                    ],
                    1,
                    "raw_as_i32",
                ),
                Self::Truncate => (
                    "truncate",
                    76,
                    &[("path", "const_char_ptr"), ("length", "off_t")],
                    &["original_const_u8_pointer", "length_as_signed_i64_word"],
                    0,
                    "zero",
                ),
            };
        Ok(json!({
            "encoding_version": AST_ENCODING_VERSION,
            "body": {
                "kind": KIND, "operation": op,
                "target": {"arch": "x86_64", "os": "linux"},
                "c_export": {
                    "symbol": format!("llmlang_c_{op}"), "abi": "linux-x86_64-sysv",
                    "arguments": inputs.iter().map(|(name, ty)| json!({"name": name, "type": ty})).collect::<Vec<_>>(),
                    "result": "int",
                },
                "path": {"parameter": path_index, "access": "delegated_to_archived_provider"},
                "kernel": {"provider": providers[0], "number": number, "operands": operands, "raw_result_as": "i64"},
                "on_negative": {"location": providers[1], "store": "negated_raw_as_i32", "result": -1},
                "otherwise": {"result": success, "errno_store": false},
            }
        }))
    }

    /// Match the exact source, including the explicit raw C pointer cast at the call.
    pub fn project(self, source: &str, providers: &[Provider; 2]) -> Result<Value> {
        let (name, arguments, success) = match self {
            Self::OpenAt => (
                format_ident!("openat"),
                quote!(dirfd, path as CConstPtr<U8>, flags, mode as U16),
                quote!(raw as I32),
            ),
            Self::Truncate => (
                format_ident!("truncate"),
                quote!(path as CConstPtr<U8>, length),
                quote!(0i32),
            ),
        };
        let expected: Block = parse_quote!({
            unsafe {
                let raw = syscalls::#name(#arguments) as I64;
                if raw < 0i64 {
                    *libc::errno_location() = (-raw) as I32;
                    -1i32
                } else {
                    #success
                }
            }
        });
        let actual: Block =
            syn::parse_str(source).map_err(|_| invalid("invalid archived libc pathname source"))?;
        if actual.to_token_stream().to_string() != expected.to_token_stream().to_string() {
            return Err(invalid("changed archived libc pathname body"));
        }
        self.comparison_body(providers)
    }
}

pub(super) fn canonical_body(ast: &Value) -> Result<Value> {
    let operation = match ast["body"]["operation"].as_str() {
        Some("openat") => Operation::OpenAt,
        Some("truncate") => Operation::Truncate,
        _ => return Err(invalid("unknown archived libc pathname operation")),
    };
    let expected = operation.comparison_body(&operation.requirements())?;
    if *ast != expected {
        return Err(invalid("noncanonical archived libc pathname comparison"));
    }
    Ok(expected)
}
