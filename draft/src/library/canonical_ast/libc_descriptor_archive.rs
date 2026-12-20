//! Comparison-only forms for the archived libc scalar descriptor veneers.

pub mod pathname;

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
pub const FCHMOD: &str = "167d35970410e5a31c25b0c6aedc89026fe6b22d430ba5414bf2a72ffbfad530";
pub const FSYNC: &str = "e8acf0ba55c4dc25a79d905fa1003f4a56d78f09300c34556b032fab9caf53ad";
pub const FTRUNCATE: &str = "5c974c5b0a8e9e5671e378cbed911ba3772af28abf7a02f5cbb46abeaf173557";
pub const LSEEK: &str = "186b14cf60daa2bb4d72d902ee7c5b95cef7efe35fc1ab91049a0f733cb751aa";
pub const FCHMOD_SIGNATURE: &str =
    "0a20f85f534dd3a3a210f1d41727709c4b0838629164b4a552e21c5ec3b28e91";
pub const FTRUNCATE_SIGNATURE: &str =
    "1707c0b0cc78aa4152eebe3be604d67425c57370fd7efd264c8f47c6f39bb2a0";
pub const LSEEK_SIGNATURE: &str =
    "771e60412e507f7f06ab51d488aac98e0ca84041622e4cb38a625f86ff29d3d9";
pub const FCHMOD_SYSCALL: &str = "c79cb5e5d853bae7840390e8feb475abefd34af0dc27b1bbb90c2f4c470fb955";
pub const FSYNC_SYSCALL: &str = "8a62873f02b13eded1ae9169c4b36517c0ffbac9d12e5e590125458fdae15023";
pub const FTRUNCATE_SYSCALL: &str =
    "35e3f4468573d7b62be01490a005228241898132d303d5644a0217b3e91d8b03";
pub const LSEEK_SYSCALL: &str = "56adfcfbc610b734123b587eb3fb78282a89952f48e0f524e094be86da5e8263";
pub const PIPE2: &str = "ea06f093e5d8df501ee056ae6fa954fa63f4239f87791ca0b05bf61fdc1a7396";
pub const PIPE2_SIGNATURE: &str =
    "9f61ed7bc9fd71c8f2aa93a7e4fe1f2169b39142767c95ed917add453f1b76a0";
pub const PIPE2_SYSCALL: &str = "796d4563d4c314bd25e1a6cb9cc61f16bf836836bcd9cc22d69c82ab90b72583";

const EMPTY: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";
const LIBC_VERSION: &str = "7b4bc2ff5e5156f04d685c683fc05856ca7c5f20b052b1c2d8ea6a8a42db20e4";
const SYS_VERSION: &str = "12e672b313d44ffbf5cb3b6525a5a09a19e7089f281ce5372303e90792ee13df";
const SYS_SNAPSHOT: &str = "01727a36a17aa09cb464d3bcbc3f294534c9966636f925fd4c6d581420c01661";

#[derive(Clone, Copy)]
pub enum Operation {
    Close,
    Dup,
    Dup3,
    Fchmod,
    Fsync,
    Ftruncate,
    Lseek,
    Pipe2,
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
            Self::Fchmod => (
                "syscalls.fchmod",
                FCHMOD_SYSCALL,
                "ca0742fad7c57fe1b3f27bc2a075f55b8f9dba9ce3a1f19548a140f1e923116b",
                "7fae536772cc25d8d9cff02d8c5da7058ebe56ffc731a861f94b1a920876dc8f",
            ),
            Self::Fsync => (
                "syscalls.fsync",
                FSYNC_SYSCALL,
                "6975f73d645c98ebdc6e80671c14188d27ac5cd553b1808375eb43b8c4716743",
                "07a0a26887555c9a1f9fb3b9e323289603d9967ca8eee4b4720d42cda371b64f",
            ),
            Self::Ftruncate => (
                "syscalls.ftruncate",
                FTRUNCATE_SYSCALL,
                "481a1e9e9ec8968cba063a1d36220521b8130821a0ccc535eb58d7ea39388a55",
                "1a8ef5bdcfe4690a37d7f38ceba80178db3259f82524ed15b6bbd5533dbd690d",
            ),
            Self::Lseek => (
                "syscalls.lseek",
                LSEEK_SYSCALL,
                "30ae07189b4a17591e95d85cc25bbbb953a5dbb7745ba9117295e072162e995a",
                "8e4970d1718fadac3b1a3e37e899e56a226816c1d3aa5d655853e6601ebb275a",
            ),
            Self::Pipe2 => (
                "syscalls.pipe2",
                PIPE2_SYSCALL,
                "8aed4d6c48b91dbbe8a87bafc018c084c6fec3e3e4f1216796790ac0e946d1f3",
                "ce3c9b50bd578e34fadd8e01a430ce520387680e3852f9daab7bf849c838ad85",
            ),
        };
        let errno = if matches!(self, Self::Fchmod | Self::Fsync | Self::Pipe2) {
            Provider {
                version_hash: LIBC_VERSION.into(),
                snapshot_id: errno::LIBC_SNAPSHOT.into(),
                qualified_interface: "libc.errno_set".into(),
                interface_hash: "494fd306bb706a5a02eb47d8e38c3143ee30a0dbb58a5685b28e0105576a25b4"
                    .into(),
                required_contract_hash: errno::SET_CONTRACT.into(),
                function_signature_hash: errno::SET_SIGNATURE.into(),
                implementation_hash: errno::SET.into(),
            }
        } else {
            Provider {
                version_hash: LIBC_VERSION.into(),
                snapshot_id: errno::LIBC_SNAPSHOT.into(),
                qualified_interface: "libc.errno_location".into(),
                interface_hash: "543b83f8bb9daf67d7c46c25a0ed05af1abf9fd45163faa151ed08432d997572"
                    .into(),
                required_contract_hash: errno::LOCATION_CONTRACT.into(),
                function_signature_hash: errno::LOCATION_SIGNATURE.into(),
                implementation_hash: errno::LOCATION.into(),
            }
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
            errno,
        ]
    }

    /// Encode the exact archived scalar ABI, raw status check and conditional errno store.
    pub fn comparison_body(self, providers: &[Provider; 2]) -> Result<Value> {
        if *providers != self.requirements() {
            return Err(invalid("changed archived libc descriptor providers"));
        }
        let (op, number, arguments, c_inputs, c_result, success): (
            &str,
            u16,
            &[&str],
            &[(&str, &str)],
            &str,
            &str,
        ) = match self {
            Self::Close => ("close", 3, &["fd_as_u32"], &[("fd", "int")], "int", "zero"),
            Self::Dup => (
                "dup",
                32,
                &["fd_as_u32"],
                &[("oldfd", "int")],
                "int",
                "raw_as_i32",
            ),
            Self::Dup3 => (
                "dup3",
                292,
                &["oldfd_as_u32", "newfd_as_u32", "flags"],
                &[("oldfd", "int"), ("newfd", "int"), ("flags", "int")],
                "int",
                "raw_as_i32",
            ),
            Self::Fchmod => (
                "fchmod",
                91,
                &["fd_as_u32", "mode_as_u16"],
                &[("fd", "int"), ("mode", "mode_t")],
                "int",
                "zero",
            ),
            Self::Fsync => (
                "fsync",
                74,
                &["fd_as_u32"],
                &[("fd", "int")],
                "int",
                "raw_as_i32",
            ),
            Self::Ftruncate => (
                "ftruncate",
                77,
                &["fd_as_u32", "length_as_signed_i64_word"],
                &[("fd", "int"), ("length", "off_t")],
                "int",
                "zero",
            ),
            Self::Lseek => (
                "lseek",
                8,
                &["fd_as_u32", "offset_as_signed_i64_word", "whence_as_u32"],
                &[("fd", "int"), ("offset", "off_t"), ("whence", "int")],
                "off_t",
                "raw_i64",
            ),
            Self::Pipe2 => (
                "pipe2",
                293,
                &["original_mutable_i32_pointer", "flags_as_native_word"],
                &[("pipefd", "int_ptr"), ("flags", "int")],
                "int",
                "raw_as_i32",
            ),
        };
        let mut error = if matches!(self, Self::Fchmod | Self::Fsync | Self::Pipe2) {
            json!({"setter": providers[1], "argument": "negated_raw_as_i32", "result": -1})
        } else {
            json!({"location": providers[1], "store": "negated_raw_as_i32", "result": -1})
        };
        if matches!(self, Self::Lseek) {
            error["signed_range"] = json!([-4095, -1]);
        }
        let mut body = json!({
            "encoding_version": AST_ENCODING_VERSION,
            "body": {
                "kind": KIND,
                "operation": op,
                "target": {"arch":"x86_64", "os":"linux"},
                "c_export": {"symbol": format!("llmlang_c_{op}"), "abi":"linux-x86_64-sysv",
                    "arguments": c_inputs.iter().map(|(name, ty)| json!({"name": name, "type": ty})).collect::<Vec<_>>(),
                    "result": c_result},
                "kernel": {"provider":providers[0], "number":number, "operands":arguments, "raw_result_as":"i64"},
                "on_negative": error,
                "otherwise": {"result":success, "errno_store":false},
            }
        });
        if matches!(self, Self::Pipe2) {
            body["body"]["output_region"] = json!({
                "parameter": 0, "element": "I32", "count": 2,
                "writes": "delegated_to_archived_provider",
            });
        }
        Ok(body)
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
            Self::Fchmod => (
                format_ident!("fchmod"),
                quote::quote!(fd as U32, mode as U16),
            ),
            Self::Fsync => (format_ident!("fsync"), quote::quote!(fd as U32)),
            Self::Ftruncate => (format_ident!("ftruncate"), quote::quote!(fd as U32, length)),
            Self::Lseek => (
                format_ident!("lseek"),
                quote::quote!(fd as U32, offset, whence as U32),
            ),
            Self::Pipe2 => (format_ident!("pipe2"), quote::quote!(pipefd, flags)),
        };
        let success: Expr = match self {
            Self::Close | Self::Fchmod | Self::Ftruncate => parse_quote!(0i32),
            Self::Dup | Self::Dup3 | Self::Fsync | Self::Pipe2 => parse_quote!(raw as I32),
            Self::Lseek => parse_quote!(raw),
        };
        let (guard, failure): (Expr, Expr) = if matches!(self, Self::Lseek) {
            (
                parse_quote!(raw >= -4095i64 && raw < 0i64),
                parse_quote!(-1i64),
            )
        } else {
            (parse_quote!(raw < 0i64), parse_quote!(-1i32))
        };
        let errno_store: Expr = if matches!(self, Self::Fchmod | Self::Fsync | Self::Pipe2) {
            parse_quote!(libc::errno_set((-raw) as I32))
        } else {
            parse_quote!(*libc::errno_location() = (-raw) as I32)
        };
        let expected: Block = parse_quote!({
            unsafe {
                let raw = syscalls::#name(#arguments) as I64;
                if #guard {
                    #errno_store;
                    #failure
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
        Some("fchmod") => Operation::Fchmod,
        Some("fsync") => Operation::Fsync,
        Some("ftruncate") => Operation::Ftruncate,
        Some("lseek") => Operation::Lseek,
        Some("pipe2") => Operation::Pipe2,
        Some("openat" | "truncate") => return pathname::canonical_body(ast),
        _ => return Err(invalid("unknown archived libc descriptor operation")),
    };
    let expected = operation.comparison_body(&operation.requirements())?;
    if *ast != expected {
        return Err(invalid("noncanonical archived libc descriptor comparison"));
    }
    Ok(expected)
}
