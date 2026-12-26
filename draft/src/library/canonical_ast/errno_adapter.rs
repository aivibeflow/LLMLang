//! Scoped Linux errno operations. The active pointer is selected inside
//! each accessor. No address is cached across a task switch.
use super::{PackageCall, AST_ENCODING_VERSION, BOOTSTRAP_LENGTH_CONTRACT};
use crate::{
    invalid,
    named_function_text::{NamedFunctionText, TEXT_VERSION},
    Result,
};
use quote::ToTokens;
use serde_json::{json, Value};

pub const KIND: &str = "linux_errno_adapter";
pub const TASK: &str = "builtin.libc_task_errno_slot";
pub const THREAD: &str = "builtin.libc_thread_errno_slot";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Location,
    Get,
    Set,
    Close,
    Seek,
    Fchmod,
    Ftruncate,
    Fsync,
    Dup3,
    Dup,
}
impl Op {
    pub fn name(self) -> &'static str {
        match self {
            Self::Location => "libc.errno_location",
            Self::Get => "libc.errno_get",
            Self::Set => "libc.errno_set",
            Self::Close => "libc.close",
            Self::Seek => "libc.lseek",
            Self::Fchmod => "libc.fchmod",
            Self::Ftruncate => "libc.ftruncate",
            Self::Fsync => "libc.fsync",
            Self::Dup3 => "libc.dup3",
            Self::Dup => "libc.dup",
        }
    }
    pub fn signature(self) -> &'static str {
        match self {
            Self::Location => "() -> CMutPtr<I32>",
            Self::Get => "safe () -> I32",
            Self::Set => "safe (value: I32) -> Unit",
            Self::Close => "(fd: I32) -> I32",
            Self::Seek => "(fd: I32, offset: I64, whence: I32) -> I64",
            Self::Fchmod => "(fd: I32, mode: U32) -> I32",
            Self::Ftruncate => "(fd: I32, length: I64) -> I32",
            Self::Fsync => "(fd: I32) -> I32",
            Self::Dup3 => "(oldfd: I32, newfd: I32, flags: I32) -> I32",
            Self::Dup => "(fd: I32) -> I32",
        }
    }
    pub fn predicate(self) -> &'static str {
        match self {
            Self::Location => "current_errno_origin()",
            Self::Get => "reads_current_errno()",
            Self::Set => "writes_current_errno(value)",
            Self::Close => "close_with_errno(fd)",
            Self::Seek => "seek_with_errno(fd, offset, whence)",
            Self::Fchmod => "fchmod_with_errno(fd, mode)",
            Self::Ftruncate => "ftruncate_with_errno(fd, length)",
            Self::Fsync => "fsync_with_errno(fd)",
            Self::Dup3 => "dup3_with_errno(oldfd, newfd, flags)",
            Self::Dup => "dup_with_errno(fd)",
        }
    }
    fn operations() -> [Self; 10] {
        [
            Self::Location,
            Self::Get,
            Self::Set,
            Self::Close,
            Self::Seek,
            Self::Fchmod,
            Self::Ftruncate,
            Self::Fsync,
            Self::Dup3,
            Self::Dup,
        ]
    }
    /// Several descriptors share a prototype. Resolve the complete named body.
    pub fn recognize(signature: &str, source: &str) -> Option<Self> {
        let text = syn::parse_str::<syn::Block>(source)
            .ok()?
            .to_token_stream()
            .to_string();
        Self::operations().into_iter().find(|op| {
            op.signature() == signature
                && syn::parse_str::<syn::Block>(&op.source())
                    .is_ok_and(|b| b.to_token_stream().to_string() == text)
        })
    }
    pub fn syscall(self) -> Option<&'static str> {
        match self {
            Self::Close => Some("syscalls.close"),
            Self::Seek => Some("syscalls.lseek"),
            Self::Fchmod => Some("syscalls.fchmod"),
            Self::Ftruncate => Some("syscalls.ftruncate"),
            Self::Fsync => Some("syscalls.fsync"),
            Self::Dup3 => Some("syscalls.dup3"),
            Self::Dup => Some("syscalls.dup"),
            _ => None,
        }
    }
    pub fn roles(self) -> Vec<&'static str> {
        self.syscall().into_iter().chain([TASK, THREAD]).collect()
    }
    fn source(self) -> String {
        let slot="{ let task = builtin::libc_task_errno_slot(); let thread_slot = builtin::libc_thread_errno_slot(); if c_is_null(task) { thread_slot } else { task } }";
        let body = match self {
            Self::Location => slot.to_owned(),
            Self::Get => format!("{{ let slot = {slot}; *slot }}"),
            Self::Set => format!("{{ let slot = {slot}; *slot = value; }}"),
            _ => {
                let (call, failed, success) = match self {
                    Self::Close => ("syscalls::close(fd as U32)", "-1i32", "0i32"),
                    Self::Seek => (
                        "syscalls::lseek(fd as U32, offset, whence as U32)",
                        "-1i64",
                        "raw",
                    ),
                    Self::Dup => ("syscalls::dup(fd as U32)", "-1i32", "raw as I32"),
                    Self::Dup3 => (
                        "syscalls::dup3(oldfd as U32, newfd as U32, flags)",
                        "-1i32",
                        "raw as I32",
                    ),
                    Self::Fsync => ("syscalls::fsync(fd as U32)", "-1i32", "raw as I32"),
                    Self::Ftruncate => (
                        "syscalls::ftruncate(fd as U32, length)",
                        "-1i32",
                        "raw as I32",
                    ),
                    Self::Fchmod => (
                        "syscalls::fchmod(fd as U32, mode as U16)",
                        "-1i32",
                        "raw as I32",
                    ),
                    _ => unreachable!(),
                };
                format!("{{ let raw = {call}; if raw >= -4095i64 && raw < 0i64 {{ let slot = {slot}; *slot = (-raw) as I32; {failed} }} else {{ {success} }} }}")
            }
        };
        format!("{{ unsafe {body} }}")
    }
    pub fn project(
        self,
        source: &str,
        refs: Vec<PackageCall>,
    ) -> Result<(NamedFunctionText, Value)> {
        let normalize = |s: &str| {
            syn::parse_str::<syn::Block>(s)
                .map(|b| b.to_token_stream().to_string())
                .map_err(|_| invalid("invalid errno operation"))
        };
        let text = normalize(source)?;
        if normalize(&self.source())? != text {
            return Err(invalid("changed errno branches, operands or slot access"));
        }
        let body = self.body(&refs)?;
        Ok((
            NamedFunctionText {
                version: TEXT_VERSION,
                text,
                primitive_reference: None,
                adapter_reference: None,
                vector_clone_trap: None,
                package_references: refs,
                scalar_signature: Some(self.signature().into()),
                scalar_references: vec![],
                record_field_type: None,
                record_constructor_type_hash: None,
            },
            body,
        ))
    }
    pub fn body(self, refs: &[PackageCall]) -> Result<Value> {
        let roles = self.roles();
        if roles.len() != refs.len() {
            return Err(invalid("wrong errno call count"));
        }
        let mut calls = vec![];
        for (reference, role) in refs.iter().zip(roles) {
            reference.validate()?;
            if reference.qualified_interface != role
                || role.split('.').next() != Some(reference.package_slot.as_str())
                || reference.required_contract_hash != BOOTSTRAP_LENGTH_CONTRACT
                || reference.required_interface_hash
                    != crate::semantic_identity::interface_hash(
                        role,
                        BOOTSTRAP_LENGTH_CONTRACT,
                        &reference.function_signature_hash,
                    )?
            {
                return Err(invalid("wrong errno call role or requirement"));
            }
            calls.push(json!({"kind":"package_call","reference":reference}));
        }
        let scalar = |operands: Value| json!({"operands": operands,"errno_interval":[-4095,-1],"error":["select_current","store_negated_errno_i32","return_minus_one"],"otherwise":["preserve_errno","return_raw_as_i32"]});
        let effect = match self {
            Self::Location => json!("return_current_pointer"),
            Self::Get => json!("load_current_i32"),
            Self::Set => json!("store_current_i32"),
            Self::Dup => scalar(json!(["fd_as_u32"])),
            Self::Dup3 => scalar(json!(["oldfd_as_u32", "newfd_as_u32", "flags_i32"])),
            Self::Fsync => scalar(json!(["fd_as_u32"])),
            Self::Ftruncate => scalar(json!(["fd_as_u32", "length_i64"])),
            Self::Fchmod => scalar(json!(["fd_as_u32", "mode_as_u16"])),
            Self::Close | Self::Seek => {
                json!({"operands":if self==Self::Close {vec!["fd_as_u32"]}else{vec!["fd_as_u32","offset_i64","whence_as_u32"]},"errno_interval":[-4095,-1],"error":["select_current","store_negated_errno_i32","return_minus_one"],"otherwise":["preserve_errno",if self==Self::Close{"return_zero"}else{"return_raw"}]})
            }
        };
        Ok(
            json!({"encoding_version":AST_ENCODING_VERSION,"body":{"kind":KIND,"signature":self.signature(),"calls":calls,"selector":"task_unless_null_else_thread","effect":effect,"ensures":self.predicate()}}),
        )
    }
    pub fn decode(ast: &Value) -> Result<(Self, Vec<PackageCall>)> {
        let op = Self::operations()
            .into_iter()
            .find(|op| {
                ast["body"]["signature"] == op.signature()
                    && ast["body"]["ensures"] == op.predicate()
            })
            .ok_or_else(|| invalid("unknown errno adapter"))?;
        let calls = ast["body"]["calls"]
            .as_array()
            .ok_or_else(|| invalid("missing errno calls"))?
            .iter()
            .map(|v| serde_json::from_value(v["reference"].clone()))
            .collect::<std::result::Result<Vec<PackageCall>, _>>()?;
        if op.body(&calls)? != *ast {
            return Err(invalid("noncanonical errno adapter"));
        }
        Ok((op, calls))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn errno_source_and_ir_reject_changed_access_and_boundary() {
        for op in [
            Op::Location,
            Op::Get,
            Op::Set,
            Op::Dup,
            Op::Dup3,
            Op::Fsync,
            Op::Ftruncate,
            Op::Fchmod,
            Op::Seek,
            Op::Close,
        ] {
            let refs = op
                .roles()
                .into_iter()
                .map(|role| {
                    let signature = "1".repeat(64);
                    PackageCall {
                        package_slot: role.split_once('.').unwrap().0.into(),
                        qualified_interface: role.into(),
                        required_contract_hash: BOOTSTRAP_LENGTH_CONTRACT.into(),
                        required_interface_hash: crate::semantic_identity::interface_hash(
                            role,
                            BOOTSTRAP_LENGTH_CONTRACT,
                            &signature,
                        )
                        .unwrap(),
                        function_signature_hash: signature,
                    }
                })
                .collect::<Vec<_>>();
            assert_eq!(Op::recognize(op.signature(), &op.source()), Some(op));
            let (named, body) = op.project(&op.source(), refs.clone()).unwrap();
            assert_eq!(named.project("unused").unwrap(), body);
            assert_eq!(Op::decode(&body).unwrap(), (op, refs.clone()));
            let mut swapped = body.clone();
            swapped["body"]["calls"].as_array_mut().unwrap().reverse();
            assert!(Op::decode(&swapped).is_err());
            let mut changed = body;
            changed["body"]["effect"] = json!("preserve_errno");
            assert!(Op::decode(&changed).is_err());
            let (old, new) = match op {
                Op::Set => ("*slot = value", "*slot = 0"),
                Op::Get => ("*slot", "0"),
                Op::Seek => ("else { raw }", "else { 0i64 }"),
                Op::Close => ("-4095", "-4096"),
                Op::Location => ("else { task }", "else { thread_slot }"),
                _ => ("raw as I32", "0i32"),
            };
            assert!(op.project(&op.source().replace(old, new), refs).is_err());
        }
    }
}
