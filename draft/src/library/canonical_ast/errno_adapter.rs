//! Scoped Linux errno operations. The active pointer is selected inside
//! each accessor. No address is cached across a task switch.
use super::{PackageCall, AST_ENCODING_VERSION, empty_length_contract};
use crate::{
    invalid,
    named_function_text::{NamedFunctionText, TEXT_VERSION},
    Result,
};
use serde_json::{json, Value};
use syn::Block;

pub const KIND: &str = "linux_errno_adapter";
pub const TASK: &str = "libc_task_errno_slot";
pub const THREAD: &str = "libc_thread_errno_slot";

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
    /// Stable evidence label for the decoded operation, independent of any export.
    pub fn role(self) -> &'static str {
        match self {
            Self::Location => "errno_location",
            Self::Get => "errno_get",
            Self::Set => "errno_set",
            Self::Close => "close",
            Self::Seek => "lseek",
            Self::Fchmod => "fchmod",
            Self::Ftruncate => "ftruncate",
            Self::Fsync => "fsync",
            Self::Dup3 => "dup3",
            Self::Dup => "dup",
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
    pub fn operations() -> [Self; 10] {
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
    /// Recover the actual provider paths in evaluation order. The complete
    /// block, argument positions and guards are compared during projection.
    pub fn paths(source: &str) -> Result<Vec<String>> {
        use syn::visit_mut::{self, VisitMut};
        struct Paths(Vec<String>);
        impl VisitMut for Paths {
            fn visit_expr_call_mut(&mut self, call: &mut syn::ExprCall) {
                if let syn::Expr::Path(path) = call.func.as_ref() {
                    if let Some(name) = super::package_call::qualified_path(path) {
                        self.0.push(name);
                    }
                }
                visit_mut::visit_expr_call_mut(self, call);
            }
        }
        let mut paths = Paths(Vec::new());
        let mut body: Block =
            syn::parse_str(source).map_err(|_| invalid("invalid errno operation"))?;
        paths.visit_block_mut(&mut body);
        Ok(paths.0)
    }

    /// Dup and fsync can have identical signatures and source templates.
    /// A retained body hash distinguishes them even under renamed interfaces.
    pub(crate) fn replay(
        named: &NamedFunctionText,
        body_hash: Option<&str>,
    ) -> Result<Option<Value>> {
        if !named
            .package_references
            .iter()
            .any(|r| r.qualified_interface == format!("{}.{}", r.package_slot, TASK))
        {
            return Ok(None);
        }
        let mut selected = None;
        for op in Self::operations() {
            if named.scalar_signature.as_deref() != Some(op.signature()) {
                continue;
            }
            let Ok((text, body)) = op.project(&named.text, named.package_references.clone()) else {
                continue;
            };
            if text != *named {
                continue;
            }
            if let Some(expected) = body_hash {
                if crate::semantic_identity::body_hash(&body)? != expected {
                    continue;
                }
            }
            if selected.replace(body).is_some() {
                return Err(invalid("ambiguous errno operation"));
            }
        }
        selected
            .map(Some)
            .ok_or_else(|| invalid("invalid errno metadata"))
    }
    pub fn syscall(self) -> Option<&'static str> {
        match self {
            Self::Close => Some("close"),
            Self::Seek => Some("lseek"),
            Self::Fchmod => Some("fchmod"),
            Self::Ftruncate => Some("ftruncate"),
            Self::Fsync => Some("fsync"),
            Self::Dup3 => Some("dup3"),
            Self::Dup => Some("dup"),
            _ => None,
        }
    }
    pub fn roles(self) -> Vec<&'static str> {
        self.syscall().into_iter().chain([TASK, THREAD]).collect()
    }
    fn source(self, refs: &[PackageCall]) -> String {
        let path = |index: usize| refs[index].qualified_interface.replace('.', "::");
        let task = path(refs.len() - 2);
        let thread = path(refs.len() - 1);
        let slot=format!("{{ let task = {task}(); let thread_slot = {thread}(); if c_is_null(task) {{ thread_slot }} else {{ task }} }}");
        let body = match self {
            Self::Location => slot,
            Self::Get => format!("{{ let slot = {slot}; *slot }}"),
            Self::Set => format!("{{ let slot = {slot}; *slot = value; }}"),
            _ => {
                let (args, failed, success) = match self {
                    Self::Close => ("fd as U32", "-1i32", "0i32"),
                    Self::Seek => ("fd as U32, offset, whence as U32", "-1i64", "raw"),
                    Self::Dup | Self::Fsync => ("fd as U32", "-1i32", "raw as I32"),
                    Self::Dup3 => ("oldfd as U32, newfd as U32, flags", "-1i32", "raw as I32"),
                    Self::Ftruncate => ("fd as U32, length", "-1i32", "raw as I32"),
                    Self::Fchmod => ("fd as U32, mode as U16", "-1i32", "raw as I32"),
                    _ => unreachable!(),
                };
                let call = path(0);
                format!("{{ let raw = {call}({args}); if raw >= -4095i64 && raw < 0i64 {{ let slot = {slot}; *slot = (-raw) as I32; {failed} }} else {{ {success} }} }}")
            }
        };
        format!("{{ unsafe {body} }}")
    }
    pub fn project(
        self,
        source: &str,
        refs: Vec<PackageCall>,
    ) -> Result<(NamedFunctionText, Value)> {
        let block = syn::parse_str(source).map_err(|_| invalid("invalid errno operation"))?;
        let body = self.body(&refs)?;
        let expected: Block =
            syn::parse_str(&self.source(&refs)).map_err(|_| invalid("invalid errno paths"))?;
        let text = super::lexical::matched_text(&block, &expected)
            .ok_or_else(|| invalid("changed errno branches, operands or slot access"))?;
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
        let authority = &refs[refs.len() - 1].package_slot;
        let mut calls = vec![];
        for (reference, role) in refs.iter().zip(roles) {
            reference.validate()?;
            let slot = matches!(role, TASK | THREAD);
            if slot != (&reference.package_slot == authority)
                || (slot && reference.qualified_interface != format!("{authority}.{role}"))
                || reference.required_contract_hash != empty_length_contract()
                || reference.required_interface_hash
                    != crate::semantic_identity::interface_hash(
                        &reference.qualified_interface,
                        empty_length_contract(),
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
                    let (slot, export) = if matches!(role, TASK | THREAD) {
                        ("system.runtime", role)
                    } else {
                        ("services", "perform")
                    };
                    let name = format!("{slot}.{export}");
                    PackageCall {
                        package_slot: slot.into(),
                        qualified_interface: name.clone(),
                        required_contract_hash: empty_length_contract().into(),
                        required_interface_hash: crate::semantic_identity::interface_hash(
                            &name,
                            empty_length_contract(),
                            &signature,
                        )
                        .unwrap(),
                        function_signature_hash: signature,
                    }
                })
                .collect::<Vec<_>>();
            let original = op.source(&refs);
            assert_eq!(
                Op::paths(&original).unwrap(),
                refs.iter()
                    .map(|r| r.qualified_interface.clone())
                    .collect::<Vec<_>>()
            );
            let (named, body) = op.project(&original, refs.clone()).unwrap();
            let hash = crate::semantic_identity::body_hash(&body).unwrap();
            assert_eq!(named.project_bound("unused", &hash).unwrap(), body);
            assert!(named.project_bound("unused", &"0".repeat(64)).is_err());
            let source = original
                .replace("thread_slot", "fallback")
                .replace("raw", "outcome")
                .replace("let slot =", "let cell =")
                .replace("*slot", "*cell");
            let (renamed, projected) = op.project(&source, refs.clone()).unwrap();
            assert_ne!(named.text, renamed.text);
            assert_eq!(projected, body);
            assert_eq!(renamed.project_bound("unused", &hash).unwrap(), body);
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
            assert!(op
                .project(&original.replace(old, new), refs.clone())
                .is_err());
            if op == Op::Set {
                let capture = original
                    .replace("let slot =", "let value =")
                    .replace("*slot", "*value");
                assert!(op.project(&capture, refs).is_err());
            } else if op == Op::Close {
                assert!(op.project(&original.replace("raw", "slot"), refs).is_err());
            }
        }
    }
}
