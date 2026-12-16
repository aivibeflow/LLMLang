//! Check the shipped File boundary up to exact provider admission.
use super::{native, native_record, validation, Operation, Package, Result};
use llmlang_spg::structure::{receiver_type, ReceiverMode, ResourceProfile};
use quote::ToTokens;
use serde_json::Value;
use syn::{parse_quote, Block, Expr, ExprCall, Pat, Stmt};

fn call_name(call: &ExprCall) -> Option<String> {
    let Expr::Path(path) = call.func.as_ref() else {
        return None;
    };
    (path.qself.is_none() && path.path.leading_colon.is_none())
        .then(|| native::call_spelling(&path.path))
}

fn local(statement: &Stmt) -> Option<(&syn::Ident, &Expr)> {
    let Stmt::Local(local) = statement else {
        return None;
    };
    let Pat::Ident(pattern) = &local.pat else {
        return None;
    };
    let init = local.init.as_ref()?;
    (pattern.subpat.is_none() && pattern.by_ref.is_none() && init.diverge.is_none())
        .then_some((&pattern.ident, init.expr.as_ref()))
}

/// Keep the exact acquire and flag-query shapes separate. The flag query
/// borrows the duplicate; a negative flag result still owns that duplicate.
pub(crate) fn check_acquisition(signature: &Value, source: &str) -> Result<()> {
    let Some((file, ReceiverMode::Owned)) = receiver_type(&signature["result"]["result"][0]) else {
        return Err(validation(
            "File stdio requires the exact owned result declaration",
        ));
    };
    let block: Block = syn::parse_str(source).map_err(validation)?;
    let [acquire, flags, negative, mode, reject, success] = block.stmts.as_slice() else {
        return Err(validation(
            "File stdio must acquire once and inspect the resulting descriptor",
        ));
    };
    let Some((stream, Expr::Match(selected))) = local(acquire) else {
        return Err(validation("File stdio must match its owned acquisition"));
    };
    let [success_arm, failure_arm] = selected.arms.as_slice() else {
        return Err(validation(
            "File stdio requires success and failure acquisition outcomes",
        ));
    };
    let (Pat::TupleStruct(success_pattern), Pat::TupleStruct(failure_pattern)) =
        (&success_arm.pat, &failure_arm.pat)
    else {
        return Err(validation(
            "File stdio acquisition must select the matching owner or error",
        ));
    };
    let (Some(Pat::Ident(acquired)), Some(Pat::Ident(error))) =
        (success_pattern.elems.first(), failure_pattern.elems.first())
    else {
        return Err(validation(
            "File stdio acquisition requires named outcome bindings",
        ));
    };
    let (acquired, error) = (&acquired.ident, &error.ident);
    let expected_success: syn::Arm = parse_quote!(Ok(#acquired) => #acquired,);
    let expected_failure: Pat = syn::parse_quote!(Err(#error));
    if success_arm.to_token_stream().to_string() != expected_success.to_token_stream().to_string()
        || failure_arm.pat.to_token_stream().to_string()
            != expected_failure.to_token_stream().to_string()
        || failure_arm.guard.is_some()
        || !failure_arm.attrs.is_empty()
        || !matches!(returned_error(&failure_arm.body), Some(Expr::Match(errors))
            if matches!(errors.expr.as_ref(), Expr::Path(path) if path.path.is_ident(error)))
    {
        return Err(validation(
            "File stdio acquisition must move the owner and return the acquisition error",
        ));
    }
    let Expr::Call(call) = selected.expr.as_ref() else {
        return Err(validation(
            "File stdio must acquire its descriptor through the resource boundary",
        ));
    };
    if call_name(call).as_deref() != Some("resource::acquire") {
        return Err(validation(
            "File stdio must acquire its descriptor through the resource boundary",
        ));
    }
    Operation::Acquire.validate(call)?;
    let (duplicate, _) = Operation::unsafe_call(&call.args[1])
        .ok_or_else(|| validation("missing exact File duplicate"))?;
    if call_name(duplicate).as_deref() != Some("syscalls::fcntl") {
        return Err(validation(
            "File stdio requires exact syscalls.fcntl duplication",
        ));
    }
    let fd = Operation::integer_literal(&duplicate.args[0])
        .filter(|fd| *fd <= 2)
        .ok_or_else(|| validation("File stdio requires the selected standard descriptor"))?;
    let access_mode = if fd == 0 { 0_i64 } else { 1_i64 };
    let access = if fd == 0 { "ReadOnly" } else { "WriteOnly" };
    let Expr::Struct(record) = &call.args[0] else {
        unreachable!("validated acquire record")
    };
    if native_record::exact_path(&record.path).as_deref() != Some(file) {
        return Err(validation(
            "File acquisition uses a different record pin from its return type",
        ));
    }
    let field = record
        .fields
        .first()
        .filter(|_| record.fields.len() == 1)
        .ok_or_else(|| validation("File acquisition requires its exact access initializer"))?;
    if !matches!(&field.member, syn::Member::Named(name) if name == "access")
        || !matches!(&field.expr, Expr::Path(path) if path.path.segments.last().is_some_and(|item| item.ident == access))
    {
        return Err(validation(
            "File acquisition access does not match the selected descriptor",
        ));
    }
    let Some((flag_name, expression)) = local(flags) else {
        return Err(validation("File stdio requires a flag result binding"));
    };
    let expected: Expr = parse_quote!(unsafe {
        syscalls::fcntl(resource::get(&#stream) as U32, 3u32, 0u64)
    } as I64);
    if expression.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(
            "File stdio requires F_GETFL on a shared loan of the duplicate",
        ));
    }
    let Stmt::Expr(Expr::If(negative), _) = negative else {
        return Err(validation(
            "File stdio must keep the error path after flag lookup",
        ));
    };
    let negative_test: Expr = parse_quote!(#flag_name < 0i64);
    if negative.cond.to_token_stream().to_string() != negative_test.to_token_stream().to_string()
        || negative.else_branch.is_some()
        || !returns_error(&negative.then_branch)
    {
        return Err(validation(
            "File stdio must return its flag error with cleanup pending",
        ));
    }
    let Some((mode_name, mode_value)) = local(mode) else {
        return Err(validation("File stdio requires a named access mode"));
    };
    let expected_mode: Expr = parse_quote!(#flag_name & 3i64);
    let Stmt::Expr(Expr::If(reject), _) = reject else {
        return Err(validation(
            "File stdio requires the owned access rejection branch",
        ));
    };
    let wanted = syn::LitInt::new(&format!("{access_mode}i64"), stream.span());
    let condition: Expr = parse_quote!(#flag_name & 0x200000i64 != 0i64
        || (#mode_name != #wanted && #mode_name != 2i64));
    let result: Expr = parse_quote!(Ok(#stream));
    if mode_value.to_token_stream().to_string() != expected_mode.to_token_stream().to_string()
        || reject.cond.to_token_stream().to_string() != condition.to_token_stream().to_string()
        || reject.else_branch.is_some()
        || !returns_error(&reject.then_branch)
        || !matches!(success, Stmt::Expr(expression, None)
            if expression.to_token_stream().to_string() == result.to_token_stream().to_string())
    {
        return Err(validation(
            "File stdio must reject incompatible access and move the successful owner",
        ));
    }
    Ok(())
}

fn returned_error(expression: &Expr) -> Option<&Expr> {
    let Expr::Return(exiting) = expression else {
        return None;
    };
    let Expr::Call(call) = exiting.expr.as_deref()? else {
        return None;
    };
    if call_name(call).as_deref() != Some("Err") || call.args.len() != 1 {
        return None;
    }
    call.args.first()
}

fn returns_error(block: &Block) -> bool {
    matches!(block.stmts.as_slice(), [Stmt::Expr(expression, _)] if returned_error(expression).is_some())
}

pub(crate) fn has_file_cleanup_receiver(package: &Package, signature: &Value) -> Result<bool> {
    let Some([receiver]) = signature["parameters"].as_array().map(Vec::as_slice) else {
        return Ok(false);
    };
    let Some((pin, ReceiverMode::Exclusive)) = receiver_type(&receiver["type"]) else {
        return Ok(false);
    };
    if receiver["name"] != "self" || signature["result"] != "Unit" {
        return Ok(false);
    }
    let record = native_record::declaration(package, pin)?;
    Ok(record.name == "stdlib.File"
        && record.cleanup.as_deref() == Some("dispose")
        && record
            .resource
            .is_some_and(|resource| resource.profile == ResourceProfile::LinuxFileDescriptor))
}

pub(crate) fn check_cleanup(source: &str) -> Result<()> {
    super::require_consuming_cleanup(&serde_json::json!({"canonical_body": source}))?;
    let block: Block = syn::parse_str(source).map_err(validation)?;
    let release = match block.stmts.first() {
        Some(Stmt::Expr(Expr::Call(call), _)) => Some(call),
        Some(Stmt::Local(local)) => local
            .init
            .as_ref()
            .and_then(|init| match init.expr.as_ref() {
                Expr::Call(call) => Some(call),
                _ => None,
            }),
        _ => None,
    }
    .ok_or_else(|| validation("missing exact File release"))?;
    if Operation::release_source(&release.args[1]).as_deref() != Some("syscalls::close") {
        return Err(validation(
            "File cleanup requires a single exact syscalls.close call",
        ));
    }
    Ok(())
}
