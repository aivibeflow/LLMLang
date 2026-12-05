//! Affine resource contracts at exact native acquisition and release boundaries.

use super::{native, native_record, validation, Package, Result};
use syn::{Expr, ExprCall, ExprStruct, Pat, Stmt};

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Operation {
    Acquire,
    Get,
    Release,
}

impl Operation {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "resource::acquire" => Some(Self::Acquire),
            "resource::get" => Some(Self::Get),
            "resource::release" => Some(Self::Release),
            _ => None,
        }
    }

    pub fn validate(self, call: &ExprCall) -> Result<()> {
        let expected = if self == Self::Get { 1 } else { 2 };
        if call.args.len() != expected {
            return Err(validation(format!("resource operation requires {expected} arguments")));
        }
        let valid_arguments = match self {
            // Both syscall spellings stay valid: "linux::syscalls::*" for
            // historical bodies and libc test fixtures, "syscalls::*" for the
            // merged syscall package.
            Self::Acquire => matches!(&call.args[0], Expr::Struct(_))
                && Self::syscall_expression(&call.args[1], &["linux::syscalls::openat", "syscalls::openat"]).is_some(),
            Self::Get => true,
            Self::Release => match &call.args[1] {
                Expr::Closure(closure) if closure.inputs.len() == 1 => {
                    let parameter = &closure.inputs[0];
                    let syscall = Self::syscall_expression(&closure.body, &["linux::syscalls::close", "syscalls::close"]);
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
                "resource acquisition requires a record and direct unsafe openat. Resource release requires a closure that directly closes its only parameter",
            ));
        }
        Ok(())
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
