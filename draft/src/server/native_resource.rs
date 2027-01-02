//! Affine resource contracts at exact native acquisition and release boundaries.

use super::{native, native_record, validation, Package, Result};
use llmlang_spg::{
    canonical_ast::PackageCall,
    constant::Declaration as Constant,
    structure::{
        receiver_type, CopyPolicy, Declaration, MemberType, ReceiverMode, ResourceProfile,
    },
    unified_imports::same_qualified_path, CImportEffect,
};
use serde_json::Value;
use syn::{visit_mut::VisitMut, Expr, ExprCall, ExprStruct, Lit, Pat, Stmt};

pub(super) mod affine;
pub(super) mod stdio_shape;
#[cfg(test)]
mod direct_acquisition_tests;

pub(super) const F_DUPFD_CLOEXEC: u32 = 1030;

/// Resolve the owning declaration before a layout or function is selected.
/// The descriptor slot is part of the resource metadata, independent of its name.
pub(crate) fn descriptor(
    package: &Package,
    pin: &str,
    profile: ResourceProfile,
) -> Result<Declaration> {
    let declaration = native_record::declaration(package, pin)?;
    let slot = declaration
        .resource
        .as_ref()
        .filter(|r| r.profile == profile)
        .ok_or_else(|| validation("descriptor profile differs from the resource declaration"))?;
    if declaration.copy_policy != CopyPolicy::Forbidden || declaration.cleanup.is_none()
        || !declaration.parents.is_empty() || declaration.variants.is_some()
        || !declaration.fields.iter().any(|f| f.name == slot.field
            && matches!(&f.kind, MemberType::Scalar(ty) if ty == "I32"))
    {
        return Err(validation(
            "descriptor requires a noncopyable owner, cleanup and signed I32 slot",
        ));
    }
    Ok(declaration)
}

pub(crate) fn linux_descriptor(package: &Package, pin: &str, owner: &str) -> Result<Declaration> {
    let declaration = descriptor(package, pin, ResourceProfile::LinuxFileDescriptor)?;
    if declaration.name.rsplit_once('.').map(|(module, _)| module) != Some(owner) {
        return Err(validation(
            "descriptor declaration belongs to another package",
        ));
    }
    Ok(declaration)
}

/// The qualified cleanup interface belongs to the record's declaring module.
pub(crate) fn cleanup_name(package: &Package, pin: &str) -> Result<String> {
    let declaration = native_record::declaration(package, pin)?;
    native_record::cleanup_interface(&declaration)
}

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
        && record.copy_policy == CopyPolicy::Forbidden
        && record.parents.is_empty()
        && record.cleanup.is_some()
        && record.resource.is_some_and(|resource| resource.profile == ResourceProfile::LinuxFileDescriptor)
        && record.fields.iter().all(|field| match &field.kind {
            MemberType::Scalar(kind) => kind == "Bool" || llmlang_spg::scalar_integer_kind(kind).is_some(),
            MemberType::Constant { constant_hash } => is_enum(constant_hash),
            MemberType::Structure { .. } | MemberType::FixedArray { .. } => false,
        })
        && is_enum(error))
}

#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum Operation {
    Acquire,
    Get,
    Release,
}

impl Operation {
    /// Check a direct resource operation before replaying its ownership actions.
    fn validate_direct(self, call: &ExprCall) -> Result<()> {
        if !matches!(call.func.as_ref(), Expr::Path(path) if path.qself.is_none()
            && path.path.leading_colon.is_none()
            && path.path.segments.iter().all(|part| part.arguments.is_empty())
            && crate::builtin::resource_intrinsic(&native::call_spelling(&path.path)) == Some(self))
        {
            return Err(validation("expected a direct resource operation"));
        }
        self.validate(call)
    }

    pub fn validate(self, call: &ExprCall) -> Result<()> {
        let expected = if self == Self::Get { 1 } else { 2 };
        if call.args.len() != expected {
            return Err(validation(format!("resource operation requires {expected} arguments")));
        }
        let valid_arguments = match self {
            Self::Acquire => matches!(&call.args[0], Expr::Struct(_))
                && Self::acquisition_source(&call.args[1]).is_some(),
            Self::Get => true,
            Self::Release => Self::release_source(&call.args[1]).is_some(),
        };
        if !valid_arguments {
            return Err(validation(
                "resource acquisition requires a record and a direct unsafe descriptor acquisition for a path or standard stream. Resource release requires a closure that directly closes its only parameter",
            ));
        }
        Ok(())
    }

    pub(super) fn acquisition_source(expression: &Expr) -> Option<String> {
        let (call, spelling) = Self::unsafe_call(expression)?;
        if spelling.rsplit("::").next() == Some("fcntl") {
            let mut args = call.args.iter();
            match (args.next(), args.next(), args.next(), args.next()) {
                (Some(fd), Some(command), Some(minimum), None)
                    if matches!(Self::integer_literal(fd), Some(0..=2))
                        && Self::integer_literal(command) == Some(u64::from(F_DUPFD_CLOEXEC))
                        && Self::integer_literal(minimum) == Some(3) => {}
                _ => return None,
            }
        }
        Some(spelling)
    }

    pub fn darwin_stdio_duplicate(expression: &Expr) -> bool {
        let Some((call, _)) = Self::unsafe_call(expression) else { return false };
        let mut args = call.args.iter();
        matches!((args.next(), args.next(), args.next(), args.next()),
            (Some(fd), Some(command), Some(minimum), None)
                if matches!(Self::integer_literal(fd), Some(0..=2))
                    && Self::integer_literal(command) == Some(67) // F_DUPFD_CLOEXEC
                    && Self::integer_literal(minimum) == Some(3))
    }

    fn integer_literal(expression: &Expr) -> Option<u64> {
        if let Expr::Lit(literal) = expression {
            if let Lit::Int(integer) = &literal.lit {
                return integer.base10_parse().ok();
            }
        }
        None
    }

    pub(super) fn release_source(expression: &Expr) -> Option<String> {
        let Expr::Closure(closure) = expression else { return None };
        let mut inputs = closure.inputs.iter();
        let (Some(Pat::Ident(parameter)), None) = (inputs.next(), inputs.next()) else { return None };
        let (call, spelling) = Self::unsafe_call(&closure.body)?;
        let forwarded = call.args.len() == 1
            && matches!(&call.args[0], Expr::Path(path)
                if path.qself.is_none() && path.path.is_ident(&parameter.ident));
        (parameter.attrs.is_empty() && parameter.by_ref.is_none() &&
            parameter.mutability.is_none() && parameter.subpat.is_none() && forwarded).then_some(spelling)
    }

    fn unsafe_call(expression: &Expr) -> Option<(&ExprCall, String)> {
        let Expr::Unsafe(unsafe_block) = expression else { return None };
        let [Stmt::Expr(Expr::Call(call), None)] = unsafe_block.block.stmts.as_slice() else {
            return None;
        };
        let Expr::Path(path) = call.func.as_ref() else { return None };
        if path.qself.is_some() || path.path.leading_colon.is_some() || path.path.is_ident("call")
            || path.path.segments.iter().any(|part| !part.arguments.is_empty())
        {
            return None;
        }
        Some((call, native::call_spelling(&path.path)))
    }
}

/// Identify one retained foreign call by its source path and declared effect.
/// This does not establish external conformance to that declaration.
fn direct_reference<'a>(
    package: &Package, calls: &'a [PackageCall], name: &str, effect: Option<CImportEffect>,
) -> Result<&'a PackageCall> {
    let invalid = || validation("expected one resource boundary with the declared effect");
    let mut matched = None;
    for call in calls {
        if same_qualified_path(name, &call.qualified_interface).map_err(validation)?
            && matched.replace(call).is_some()
        {
            return Err(invalid());
        }
    }
    let call = matched.ok_or_else(invalid)?;
    if package.foreign_effect(&call.required_contract_hash).map_err(validation)? != effect {
        return Err(invalid());
    }
    Ok(call)
}

/// Count syntactic mentions, including shadowing, in a closed source projection.
fn owner_uses(statement: &mut Stmt, names: &[&str]) -> Result<usize> {
    struct Uses<'a> {
        names: &'a [&'a str],
        count: usize,
        opaque: bool,
    }
    impl VisitMut for Uses<'_> {
        fn visit_expr_path_mut(&mut self, value: &mut syn::ExprPath) {
            self.count += usize::from(value.qself.is_none()
                && self.names.iter().any(|name| value.path.is_ident(*name)));
        }
        fn visit_pat_ident_mut(&mut self, value: &mut syn::PatIdent) {
            self.count += usize::from(self.names.iter().any(|name| value.ident == *name));
            syn::visit_mut::visit_pat_ident_mut(self, value);
        }
        fn visit_macro_mut(&mut self, _: &mut syn::Macro) {
            self.opaque = true;
        }
    }
    let mut uses = Uses { names, count: 0, opaque: false };
    uses.visit_stmt_mut(statement);
    if uses.opaque {
        return Err(validation("opaque resource owner use"));
    }
    Ok(uses.count)
}

/// Syntactic inputs for selecting the cleanup of one freshly acquired owner.
/// The target, record authority, and acquisition and disposal pins are
/// checked by the subsequent binding step.
#[allow(dead_code)] // The verifier consumer is deliberately deferred.
pub(super) struct DirectAcquisitionExit<'a> {
    pub record_impl_hash: String,
    pub acquisition: &'a ExprCall,
    pub owner: &'a syn::Ident,
    pub success_exit: &'a syn::ExprReturn,
    pub failure_exit: &'a syn::ExprReturn,
}

/// The first shape is a parameter-free body containing just a match on the
/// direct stdin duplicate. Each arm immediately returns a scalar or unit.
#[allow(dead_code)] // Extract the candidate before binding or verifying it.
pub(super) fn direct_acquisition_exit<'a>(
    body: &'a syn::Block,
    parameter_count: usize,
    expected_record: &str,
) -> Option<DirectAcquisitionExit<'a>> {
    if parameter_count != 0 {
        return None;
    }
    let [Stmt::Expr(Expr::Match(matched), _)] = body.stmts.as_slice() else { return None };
    let [success, failure] = matched.arms.as_slice() else { return None };
    let Expr::Call(acquisition) = matched.expr.as_ref() else { return None };
    let Expr::Path(path) = acquisition.func.as_ref() else { return None };
    if !matched.attrs.is_empty() || !acquisition.attrs.is_empty() || !path.attrs.is_empty()
        || path.qself.is_some() || path.path.leading_colon.is_some()
        || path.path.segments.iter().any(|part| !part.arguments.is_empty())
        || native::call_spelling(&path.path) != "resource::acquire"
        || acquisition.args.len() != 2
    {
        return None;
    }
    let Expr::Struct(record) = acquisition.args.first()? else { return None };
    let record_impl_hash = native_record::exact_path(&record.path)?;
    if record_impl_hash != expected_record || !read_only_file_literal(record) {
        return None;
    }
    let raw = acquisition.args.last()?;
    let Expr::Unsafe(boundary) = raw else { return None };
    let (call, _) = Operation::unsafe_call(raw)?;
    if !boundary.attrs.is_empty() || !call.attrs.is_empty()
        || !call.args.iter().all(|arg| matches!(arg,
            Expr::Lit(value) if value.attrs.is_empty() && matches!(value.lit, Lit::Int(_))))
        || Operation::integer_literal(call.args.first()?) != Some(0)
        || !Operation::acquisition_source(raw)?.ends_with("::fcntl")
    {
        return None;
    }
    let Pat::Ident(owner) = result_arm(success, "Ok")? else { return None };
    if !owner.attrs.is_empty() || owner.by_ref.is_some() || owner.mutability.is_some() || owner.subpat.is_some()
        || !matches!(result_arm(failure, "Err")?, Pat::Wild(discard) if discard.attrs.is_empty())
    {
        return None;
    }
    Some(DirectAcquisitionExit {
        record_impl_hash,
        acquisition,
        owner: &owner.ident,
        success_exit: immediate_return(&success.body)?,
        failure_exit: immediate_return(&failure.body)?,
    })
}

fn read_only_file_literal(record: &ExprStruct) -> bool {
    if !record.attrs.is_empty() || record.qself.is_some() || record.rest.is_some() || record.fields.len() != 1 {
        return false;
    }
    let access = record.fields.first().expect("single access initializer");
    if !access.attrs.is_empty() || access.colon_token.is_none()
        || !matches!(&access.member, syn::Member::Named(name) if name == "access")
    {
        return false;
    }
    let Expr::Path(tag) = &access.expr else { return false };
    tag.attrs.is_empty() && tag.qself.is_none() && tag.path.leading_colon.is_none()
        && tag.path.segments.len() == 2
        && tag.path.segments.iter().all(|segment| segment.arguments.is_empty())
        && tag.path.segments.first().is_some_and(|segment| {
            llmlang_spg::constant::source_constant_pin(&segment.ident.to_string()).is_some()
        })
        && tag.path.segments.last().is_some_and(|variant| variant.ident == "ReadOnly")
}

fn result_arm<'a>(arm: &'a syn::Arm, constructor: &str) -> Option<&'a Pat> {
    let Pat::TupleStruct(pattern) = &arm.pat else { return None };
    (arm.attrs.is_empty() && arm.guard.is_none() && pattern.attrs.is_empty()
        && pattern.qself.is_none() && pattern.path.is_ident(constructor) && pattern.elems.len() == 1)
        .then(|| pattern.elems.first()).flatten()
}

fn immediate_return(body: &Expr) -> Option<&syn::ExprReturn> {
    let expression = match body {
        Expr::Block(block) if block.attrs.is_empty() && block.label.is_none() => {
            let [Stmt::Expr(expression, _)] = block.block.stmts.as_slice() else { return None };
            expression
        }
        expression => expression,
    };
    let Expr::Return(exiting) = expression else { return None };
    let scalar = match exiting.expr.as_deref() {
        None => true,
        Some(Expr::Lit(value)) => value.attrs.is_empty() && matches!(value.lit, Lit::Int(_) | Lit::Bool(_)),
        Some(Expr::Unary(negated)) => negated.attrs.is_empty() && matches!(negated.op, syn::UnOp::Neg(_))
            && matches!(&*negated.expr, Expr::Lit(value) if value.attrs.is_empty() && matches!(value.lit, Lit::Int(_))),
        _ => false,
    };
    (exiting.attrs.is_empty() && scalar).then_some(exiting)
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
