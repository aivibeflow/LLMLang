//! Comparison-only forms for the archived libc close and duplication veneers.

use super::{bootstrap_stdio::Provider, errno_access_archive as errno, AST_ENCODING_VERSION};
use crate::{invalid, Result};
use quote::{format_ident, ToTokens};
use serde_json::{json, Value};
use syn::{parse_quote, Block, Expr};

pub(crate) const KIND: &str = "libc_descriptor_archive_comparison";
pub const CLOSE: &str = "945b5b31ae6bf6f5d72320d7b22dc2bf9a8f40ebc35eecbfd076848bb8df6880";
pub const DUP: &str = "5808d5b60df6cd2a365034ac5fe10a91484da87db877817c95ac29ad8e8f81bf";
pub const DUP3: &str = "eddecb2c0cc5078cf008c1719737fb9c5a9270297d172f26cf5c83d5e122123c";
pub const SINGLE_SIGNATURE: &str =
    "6fad25354f5d1bd4d14bca54d094dfa0679b554328a5a06e0d241407970051b3";
pub const DUP3_SIGNATURE: &str = "8b9d517fd3467f8b43652f8ad55f84c18af23c38d76b713d5a5978fcbbdf81be";
pub const CLOSE_SYSCALL: &str = "f110cded299a0c02ce07b3155baa9b8967a466786208f8aa0d16841fbf6b1fdd";
pub const DUP_SYSCALL: &str = "aeff512073626fb3a8316766aa94848e23030f0df96c908f2dfc33c893364256";
pub const DUP3_SYSCALL: &str = "655670bc98d440ab4b5ff7d999788aa95fa47e20186f2917f1acb66cde40fe94";

const EMPTY: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";
const LIBC_VERSION: &str = "7b4bc2ff5e5156f04d685c683fc05856ca7c5f20b052b1c2d8ea6a8a42db20e4";
const SYS_VERSION: &str = "12e672b313d44ffbf5cb3b6525a5a09a19e7089f281ce5372303e90792ee13df";
const SYS_SNAPSHOT: &str = "01727a36a17aa09cb464d3bcbc3f294534c9966636f925fd4c6d581420c01661";

#[derive(Clone, Copy)]
pub enum Operation {
    Close,
    Dup,
    Dup3,
}

impl Operation {
    fn requirements(self) -> [Provider; 2] {
        let (name, implementation, interface, signature) = match self {
            Self::Close => (
                "syscalls.close",
                CLOSE_SYSCALL,
                "26dffaf28d2476bee8eee5fa3f2979d4dba68c69351d9d457b466085dcbeb201",
                "07a0a26887555c9a1f9fb3b9e323289603d9967ca8eee4b4720d42cda371b64f",
            ),
            Self::Dup => (
                "syscalls.dup",
                DUP_SYSCALL,
                "1da4e84b10f92550ce33417f70e4f0709645e42be6c34e702e3324f771fa0118",
                "ad420bb804e0d30bf66288634237016280fd11593fb7b328949020e3d2407ff4",
            ),
            Self::Dup3 => (
                "syscalls.dup3",
                DUP3_SYSCALL,
                "367a3d31c688558da0fcba3704643a65f90283034853fd0640e9b31bdc9d1916",
                "798d505d5847223e0d4094a6cd507f9d6f8eece2914e1abb8cd8fa42ab358e74",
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

    /// Encode the exact archived scalar ABI, raw status check and conditional errno store.
    pub fn comparison_body(self, providers: &[Provider; 2]) -> Result<Value> {
        if *providers != self.requirements() {
            return Err(invalid("changed archived libc descriptor providers"));
        }
        let (op, number, arguments, c_names, success): (&str, u16, &[&str], &[&str], &str) =
            match self {
                Self::Close => ("close", 3, &["fd_as_u32"], &["fd"], "zero"),
                Self::Dup => ("dup", 32, &["fd_as_u32"], &["oldfd"], "raw_as_i32"),
                Self::Dup3 => (
                    "dup3",
                    292,
                    &["oldfd_as_u32", "newfd_as_u32", "flags"],
                    &["oldfd", "newfd", "flags"],
                    "raw_as_i32",
                ),
            };
        Ok(json!({
            "encoding_version": AST_ENCODING_VERSION,
            "body": {
                "kind": KIND,
                "operation": op,
                "target": {"arch":"x86_64", "os":"linux"},
                "c_export": {"symbol": format!("llmlang_c_{op}"), "abi":"linux-x86_64-sysv",
                    "arguments": c_names.iter().map(|name| json!({"name": name, "type":"int"})).collect::<Vec<_>>(),
                    "result":"int"},
                "kernel": {"provider":providers[0], "number":number, "operands":arguments, "raw_result_as":"i64"},
                "on_negative": {"location":providers[1], "store":"negated_raw_as_i32", "result":-1},
                "otherwise": {"result":success, "errno_store":false},
            }
        }))
    }

    /// Compare the complete archived body against the fixed descriptor grammar.
    pub fn project(self, source: &str, providers: &[Provider; 2]) -> Result<Value> {
        let (name, arguments) = match self {
            Self::Close => (format_ident!("close"), quote::quote!(fd as U32)),
            Self::Dup => (format_ident!("dup"), quote::quote!(fd as U32)),
            Self::Dup3 => (
                format_ident!("dup3"),
                quote::quote!(oldfd as U32, newfd as U32, flags),
            ),
        };
        let success: Expr = match self {
            Self::Close => parse_quote!(0i32),
            Self::Dup | Self::Dup3 => parse_quote!(raw as I32),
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
        let actual: Block = syn::parse_str(source)
            .map_err(|_| invalid("invalid archived libc descriptor source"))?;
        if actual.to_token_stream().to_string() != expected.to_token_stream().to_string() {
            return Err(invalid("changed archived libc descriptor body"));
        }
        self.comparison_body(providers)
    }
}

pub(super) fn canonical_body(ast: &Value) -> Result<Value> {
    let operation = match ast["body"]["operation"].as_str() {
        Some("close") => Operation::Close,
        Some("dup") => Operation::Dup,
        Some("dup3") => Operation::Dup3,
        _ => return Err(invalid("unknown archived libc descriptor operation")),
    };
    let expected = operation.comparison_body(&operation.requirements())?;
    if *ast != expected {
        return Err(invalid("noncanonical archived libc descriptor comparison"));
    }
    Ok(expected)
}
