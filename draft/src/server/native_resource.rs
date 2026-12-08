//! Affine resource contracts at exact native acquisition and release boundaries.

use super::{native, native_record, validation, Package, Result};
use llmlang_spg::{
    constant::Declaration as Constant,
    structure::{receiver_type, CopyPolicy, MemberType, ReceiverMode, ResourceProfile},
};
use serde_json::Value;
use syn::{Expr, ExprCall, ExprStruct, Lit, Pat, Stmt};

pub(super) const F_DUPFD_CLOEXEC: u32 = 1030;

pub(super) fn movable_stdio_result(package: &Package, signature: &Value) -> Result<bool> {
    let Some([owner, error]) = signature["result"]["result"].as_array().map(Vec::as_slice) else {
        return Ok(false);
    };
    let Some((hash, ReceiverMode::Owned)) = receiver_type(owner) else {
        return Ok(false);
    };
    let Some(error) = error["constant_hash"].as_str() else { return Ok(false) };
    let is_enum = |hash| {
        super::native_constant::declaration(package, hash).is_ok_and(|kind| matches!(kind, Constant::Enum { .. }))
    };
    let record = native_record::declaration(package, hash)?;
    Ok(signature["safety"] == "safe"
        && signature.get("callable_kind").is_none()
        && signature.get("type_parameters").is_none()
        && signature["parameters"].as_array().is_some_and(Vec::is_empty)
        && record.name == "stdlib.File"
        && record.copy_policy == CopyPolicy::Forbidden
        && record.parents.is_empty()
        && record.cleanup.is_some()
        && record.resource.is_some_and(|resource| resource.profile == ResourceProfile::LinuxFileDescriptor)
        && record.fields.iter().all(|field| match &field.kind {
            MemberType::Scalar(kind) => kind == "Bool" || llmlang_spg::scalar_integer_kind(kind).is_some(),
            MemberType::Constant { constant_hash } => is_enum(constant_hash),
            MemberType::Structure { .. } => false,
        })
        && is_enum(error))
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Operation {
    Acquire,
    Get,
    Release,
}

impl Operation {
    pub fn validate(self, call: &ExprCall) -> Result<()> {
        let expected = if self == Self::Get { 1 } else { 2 };
        if call.args.len() != expected {
            return Err(validation(format!("resource operation requires {expected} arguments")));
        }
        let valid_arguments = match self {
            Self::Acquire => matches!(&call.args[0], Expr::Struct(_))
                && Self::acquisition_source(&call.args[1]).is_some(),
            Self::Get => true,
            Self::Release => match &call.args[1] {
                Expr::Closure(closure) if closure.inputs.len() == 1 => {
                    let parameter = &closure.inputs[0];
                    let syscall = Self::syscall_expression(&closure.body, &["linux::syscalls::close", "syscalls::close", "darwin_io::close"]);
                    matches!((parameter, syscall),
                        (Pat::Ident(parameter), Some(syscall))
                            if parameter.attrs.is_empty() && parameter.by_ref.is_none()
                                && parameter.mutability.is_none() && parameter.subpat.is_none()
                                && syscall.args.len() == 1
                                && matches!(&syscall.args[0], Expr::Path(path)
                                    if path.qself.is_none() && path.path.is_ident(&parameter.ident)))
                }
                _ => false,
            },
        };
        if !valid_arguments {
            return Err(validation(
                "resource acquisition requires a record and a direct unsafe descriptor acquisition for a path or standard stream. Resource release requires a closure that directly closes its only parameter",
            ));
        }
        Ok(())
    }

    pub(super) fn acquisition_source(expression: &Expr) -> Option<String> {
        let names = ["linux::syscalls::openat", "syscalls::openat", "syscalls::fcntl",
            "darwin_io::open", "darwin_io::stream"];
        let call = Self::syscall_expression(expression, &names)?;
        let Expr::Path(path) = call.func.as_ref() else { return None };
        let spelling = native::call_spelling(&path.path);
        if spelling == "syscalls::fcntl" {
            let mut args = call.args.iter();
            match (args.next(), args.next(), args.next(), args.next()) {
                (Some(fd), Some(command), Some(minimum), None)
                    if matches!(Self::integer_literal(fd), Some(0..=2))
                        && Self::integer_literal(command) == Some(u64::from(F_DUPFD_CLOEXEC))
                        && Self::integer_literal(minimum) == Some(3) => {}
                _ => return None,
            }
        }
        if spelling == "darwin_io::stream"
            && !matches!(call.args.iter().collect::<Vec<_>>().as_slice(),
                [fd] if matches!(Self::integer_literal(fd), Some(0..=2)))
        {
            return None;
        }
        Some(spelling)
    }

    fn integer_literal(expression: &Expr) -> Option<u64> {
        if let Expr::Lit(literal) = expression {
            if let Lit::Int(integer) = &literal.lit {
                return integer.base10_parse().ok();
            }
        }
        None
    }

    fn syscall_expression<'a>(expression: &'a Expr, expected: &[&str]) -> Option<&'a ExprCall> {
        let Expr::Unsafe(unsafe_block) = expression else {
            return None;
        };
        let [Stmt::Expr(Expr::Call(call), None)] = unsafe_block.block.stmts.as_slice() else {
            return None;
        };
        let Expr::Path(path) = call.func.as_ref() else { return None };
        let spelling = native::call_spelling(&path.path);
        (path.qself.is_none() && path.path.leading_colon.is_none()
            && expected.contains(&spelling.as_str())).then_some(call)
    }
}

pub(super) fn acquire_record(package: &Package, record: &mut ExprStruct) -> Result<()> {
    let hash = native_record::exact_path(&record.path)
        .ok_or_else(|| validation("resource acquisition requires an exact record"))?;
    native_record::order_resource_literal(package, &hash, record)
}

pub(super) fn require_consuming_cleanup(row: &serde_json::Value) -> Result<()> {
    let source = row["canonical_body"]
        .as_str()
        .ok_or_else(|| validation("resource cleanup requires a source function"))?;
    let block: syn::Block = syn::parse_str(source).map_err(validation)?;
    let call = match block.stmts.as_slice() {
        [Stmt::Expr(Expr::Call(call), Some(_))] => Some(call),
        [Stmt::Local(local)] if matches!(&local.pat, Pat::Wild(_)) => {
            local.init.as_ref().and_then(|initialization| {
                if initialization.diverge.is_none() {
                    if let Expr::Call(call) = initialization.expr.as_ref() {
                        return Some(call);
                    }
                }
                None
            })
        }
        _ => None,
    };
    let Some(call) = call else {
        return Err(validation("resource cleanup must release its receiver unconditionally"));
    };
    if !matches!(call.func.as_ref(), Expr::Path(path) if path.qself.is_none()
        && native::call_spelling(&path.path) == "resource::release")
        || !matches!(call.args.first(), Some(Expr::Path(path)) if path.qself.is_none() && path.path.is_ident("self"))
    {
        return Err(validation("resource cleanup must release its receiver unconditionally"));
    }
    Operation::Release.validate(call)
}
