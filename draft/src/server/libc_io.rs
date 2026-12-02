//! Exact Linux x86-64 kernel I/O and errno boundary declarations.

use super::{changes, native, validation, Package, Result, Value};
use serde_json::json;
use syn::{parse_quote, punctuated::Punctuated, Expr, Token};

pub(super) const PREFIX: &str = "builtin__libc_";

#[derive(Clone, Copy, Debug)]
pub(super) struct Primitive {
    pub name: &'static str,
    pub syscall: Option<usize>,
    operands: &'static str,
    signature: &'static str,
}

impl Primitive {
    fn named(name: &str) -> Option<Self> {
        let (name, syscall, operands, signature) = match name {
            "libc_linux_read" => (
                "libc_linux_read",
                Some(0),
                "fd, buffer, count",
                "(fd: I32, buffer: CMutPtr<U8>, count: U64) -> I64",
            ),
            "libc_linux_write" => (
                "libc_linux_write",
                Some(1),
                "fd, buffer, count",
                "(fd: I32, buffer: CConstPtr<U8>, count: U64) -> I64",
            ),
            "libc_linux_close" => ("libc_linux_close", Some(3), "fd", "(fd: I32) -> I64"),
            "libc_linux_lseek" => (
                "libc_linux_lseek",
                Some(8),
                "fd, offset, whence",
                "(fd: I32, offset: I64, whence: I32) -> I64",
            ),
            "libc_linux_dup" => ("libc_linux_dup", Some(32), "fd", "(fd: I32) -> I64"),
            "libc_linux_truncate" => (
                "libc_linux_truncate",
                Some(76),
                "path, length",
                "(path: CConstPtr<U8>, length: I64) -> I64",
            ),
            "libc_linux_ftruncate" => (
                "libc_linux_ftruncate",
                Some(77),
                "fd, length",
                "(fd: I32, length: I64) -> I64",
            ),
            "libc_linux_openat" => (
                "libc_linux_openat",
                Some(257),
                "dirfd, path, flags, mode",
                "(dirfd: I32, path: CConstPtr<U8>, flags: I32, mode: U16) -> I64",
            ),
            "libc_linux_dup3" => (
                "libc_linux_dup3",
                Some(292),
                "oldfd, newfd, flags",
                "(oldfd: I32, newfd: I32, flags: I32) -> I64",
            ),
            "libc_errno_location" => ("libc_errno_location", None, "", "() -> CMutPtr<I32>"),
            "libc_errno_get" => ("libc_errno_get", None, "", "() -> I32"),
            "libc_errno_set" => ("libc_errno_set", None, "value", "(value: I32) -> Unit"),
            _ => return None,
        };
        Some(Self {
            name,
            syscall,
            operands,
            signature,
        })
    }

    pub fn arity(self) -> usize {
        match self.name {
            "libc_linux_openat" => 4,
            "libc_linux_read" | "libc_linux_write" | "libc_linux_lseek" | "libc_linux_dup3" => 3,
            "libc_linux_truncate" | "libc_linux_ftruncate" => 2,
            "libc_linux_close" | "libc_linux_dup" | "libc_errno_set" => 1,
            _ => 0,
        }
    }

    pub fn lower(self, args: &Punctuated<Expr, Token![,]>) -> Expr {
        let Some(number) = self.syscall else {
            return match self.name {
                "libc_errno_get" => parse_quote!(unsafe { *__llmlang_errno_location() }),
                "libc_errno_set" => {
                    let value = &args[0];
                    // Evaluate the source operand before accessing its current context.
                    parse_quote!({ let value: i32 = #value; unsafe { *__llmlang_errno_location() = value; } })
                }
                _ => parse_quote!(__llmlang_errno_location()),
            };
        };
        let number = syn::LitInt::new(&format!("{number}usize"), proc_macro2::Span::call_site());
        let padding = (args.len()..6).map(|_| 0usize);
        let args = args.iter();
        parse_quote!(unsafe { raw_syscall(#number, [#((#args) as usize,)* #(#padding),*]) as i64 })
    }

    pub fn evidence(self) -> Value {
        if self.name == "libc_linux_close" {
            return json!({
                "operation": self.name, "syscall_number": 3,
                "result": "raw Linux returns, including negative errno",
                "posix_cancellation_point": false,
                "descriptor_effect": "Linux releases the descriptor even on errors other than EBADF",
            });
        }
        if self.name == "libc_linux_lseek" {
            return json!({
                "operation": self.name, "syscall_number": 8,
                "result": "raw Linux returns, including negative errno",
                "posix_cancellation_point": false,
                "descriptor_effect": "adjusts the open file description offset on success",
            });
        }
        if self.name == "libc_linux_dup" {
            return json!({
                "operation": self.name, "syscall_number": 32,
                "result": "raw Linux returns, including negative errno",
                "posix_cancellation_point": false,
                "descriptor_effect": "allocates the lowest free descriptor for the same open file description with close-on-exec cleared",
            });
        }
        if self.name == "libc_linux_truncate" {
            return json!({
                "operation": self.name, "syscall_number": 76,
                "result": "raw Linux returns, including negative errno",
                "posix_cancellation_point": false,
                "filesystem_effect": "resizes the file selected by pathname without changing open file offsets",
                "premises": "path refers to a readable NUL-terminated byte string for the call",
            });
        }
        if self.name == "libc_linux_ftruncate" {
            return json!({
                "operation": self.name, "syscall_number": 77,
                "result": "raw Linux returns, including negative errno",
                "posix_cancellation_point": false,
                "descriptor_effect": "resizes the file without changing the open file description offset",
            });
        }
        if self.name == "libc_linux_openat" {
            return json!({
                "operation": self.name, "syscall_number": 257,
                "result": "raw Linux returns, including negative errno",
                "posix_cancellation_point": false,
                "descriptor_effect": "returns a new descriptor on success",
                "premises": "path refers to a readable NUL-terminated byte string for the call",
            });
        }
        if self.name == "libc_linux_dup3" {
            return json!({
                "operation": self.name, "syscall_number": 292,
                "result": "raw Linux returns, including negative errno",
                "posix_cancellation_point": false,
                "descriptor_effect": "atomically replaces the requested descriptor, setting close-on-exec if requested",
            });
        }
        if let Some(number) = self.syscall {
            json!({
                "operation": self.name, "syscall_number": number,
                "result": "raw Linux returns, including negative errno",
                "posix_cancellation_point": false,
                "buffer_access": if number == 0 { "write" } else { "read" },
                "premises": "a valid buffer range and permissions for its actual access",
            })
        } else {
            json!({
                "operation": self.name, "slot_type": "C int",
                "storage": "zero-initialized, address-stable current task slot or OS thread fallback",
            })
        }
    }
}

pub(super) fn primitive(
    package: &Package,
    row: &Value,
    target: native::Target<'_>,
) -> Result<Option<Primitive>> {
    let source = row["canonical_body"].as_str().unwrap_or_default();
    if !source.contains(PREFIX) {
        return Ok(None);
    }
    let references = native::primitive_references(source)?;
    let Some(name) = references.iter().find(|name| name.starts_with(PREFIX)) else {
        return Ok(None);
    };
    let operation = Primitive::named(
        name.strip_prefix("builtin__")
            .expect("libc primitive prefix"),
    )
    .ok_or_else(|| validation(format!("unsupported libc primitive {name}")))?;
    let expected_body = format!("{{ {name}({}) }}", operation.operands);
    let expected_signature =
        llmlang_spg::parse_function_signature(&package.manifest, operation.signature)
            .map_err(validation)?
            .typed;
    let provided = changes::contract_identity(
        &package.manifest,
        "function",
        &Value::Null,
        std::iter::empty(),
    )?;
    let identity = changes::function_identity(
        &expected_signature,
        &json!(expected_body),
        &provided,
        native::LINUX_X86_64,
    )?;
    if package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
        || llmlang_spg::target_scope(row).map_err(validation)? != native::LINUX_X86_64
        || package.function_signature(row).map_err(validation)?.typed != expected_signature
        || source != expected_body
        || row["provided_contract_hash"] != provided
        || row["impl_hash"] != identity
    {
        return Err(validation(format!(
            "libc primitive {} requires its exact registered Linux x86-64 declaration",
            operation.name
        )));
    }
    if target != native::LINUX_X86_64 {
        return Err(validation("libc primitives require Linux x86-64"));
    }
    Ok(Some(operation))
}
