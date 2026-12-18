//! Check the source profile that lifts the native read prefix into stdlib.

use super::{native, native_constant, validation, Package, Result};
use llmlang_spg::constant::Declaration as Constant;
use llmlang_spg::structure::{
    receiver_type, Declaration, MemberType, ReceiverMode, ResourceProfile,
};
use quote::ToTokens;
use serde_json::Value;
use syn::{parse_quote, Block, Expr, Ident, Lit, Pat, Stmt};

pub(super) enum Proof {
    Proved,
    WritesSuffix { value: u8 },
}

/// The short-read observation used for the suffix-store counterexample.
pub(super) const SUFFIX_WITNESS: (u64, i64, u64) = (2, 1, 1);

pub(super) struct DarwinRead<'a> {
    pub symbol: &'a str,
    pub errno: Option<&'a str>,
}

pub(super) fn darwin_errno_accessor(package: &Package, row: &Value) -> Result<bool> {
    let Some(import) = package.c_import(row).map_err(validation)? else { return Ok(false) };
    let signature = package.function_signature(row).map_err(validation)?.typed;
    Ok(import.library == "System" && import.symbol == "__error"
        && import.call_abi.is_none() && signature["safety"] == "unsafe"
        && signature["result"] == "CMutPtr<I32>"
        && signature["parameters"].as_array().is_some_and(Vec::is_empty))
}

/// The caller checks the intrinsic slice length operation and the exact target boundary.
pub(super) fn check(
    package: &Package, row: &Value, profile: ResourceProfile, foreign_read: Option<DarwinRead<'_>>,
) -> Result<Option<Proof>> {
    let signature = package.function_signature(row).map_err(validation)?.typed;
    if signature.get("callable_kind").is_some()
        || signature.get("type_parameters").is_some()
        || native::requires_unsafe_call(&package.manifest.language_version, &signature, row)
    {
        return Ok(None);
    }
    Ok(prove(package, &signature, row, profile, foreign_read))
}

/// Reuse the source-shape check during unified authoring. The caller still
/// has to admit the exact syscall provider and prove the transfer bound.
pub(super) fn check_linux_source(package: &Package, signature: &Value, source: &str) -> Option<Proof> {
    prove(package, signature, &serde_json::json!({"canonical_body": source}),
        ResourceProfile::LinuxFileDescriptor, None)
}

fn prove(
    package: &Package, signature: &Value, row: &Value, profile: ResourceProfile, foreign_read: Option<DarwinRead<'_>>,
) -> Option<Proof> {
    let [file, dst] = signature["parameters"].as_array()?.as_slice() else {
        return None;
    };
    if file["name"] != "file" || dst["name"] != "dst" || dst["type"] != "&mut [U8]" {
        return None;
    }
    let (record, ReceiverMode::Exclusive) = receiver_type(&file["type"])? else {
        return None;
    };
    let declaration: Declaration = serde_json::from_value(
        package.tables["structures"].get(record)?["canonical_declaration"].clone(),
    )
    .ok()?;
    if declaration.resource?.profile != profile {
        return None;
    }
    let MemberType::Constant {
        constant_hash: access,
    } = &declaration
        .fields
        .iter()
        .find(|field| field.name == "access")?
        .kind
    else {
        return None;
    };
    let access = enum_symbol(package, access, &[("WriteOnly", &[])])?;
    let [outcome, error] = signature["result"]["result"].as_array()?.as_slice() else {
        return None;
    };
    let outcome = enum_symbol(
        package,
        outcome["constant_hash"].as_str()?,
        &[("EmptyRequest", &[]), ("Eof", &[]), ("Bytes", &["U64"])],
    )?;
    let error = enum_symbol(
        package,
        error["constant_hash"].as_str()?,
        &[("InvalidAccess", &[])],
    )?;
    let mut body: Block = syn::parse_str(row["canonical_body"].as_str()?).ok()?;

    // Permit only a side-effect-free errno mapping. Replace that expression so
    // the comparison below can check all of the surrounding control flow.
    let Stmt::Expr(Expr::If(negative), _) = body.stmts.get_mut(4)? else {
        return None;
    };
    let [Stmt::Expr(Expr::Return(ret), _)] = negative.then_branch.stmts.as_mut_slice() else {
        return None;
    };
    let Expr::Call(err) = ret.expr.as_deref_mut()? else {
        return None;
    };
    let mapping = err.args.first_mut()?;
    let Expr::Match(errors) = mapping else {
        return None;
    };
    let errno = foreign_read.as_ref().and_then(|read| read.errno)
        .map(syn::parse_str::<syn::Path>).transpose().ok()?;
    let selector: Expr = if let Some(errno) = &errno {
        parse_quote!(unsafe { *#errno() } as I64)
    } else {
        parse_quote!(result)
    };
    if errors.expr.to_token_stream().to_string() != selector.to_token_stream().to_string()
        || !errors.attrs.is_empty()
        || !errors
            .arms
            .last()
            .is_some_and(|arm| matches!(arm.pat, Pat::Wild(_)))
        || !errors.arms.iter().all(|arm| {
            arm.attrs.is_empty()
                && arm.guard.is_none()
                && is_errno_pattern(&arm.pat)
                && matches!(arm.body.as_ref(), Expr::Path(path)
                    if path.attrs.is_empty() && path.qself.is_none()
                        && path.path.segments.first().is_some_and(|name| name.ident == error)
                        && native_constant::variant_arity(package, &path.path) == Some(0))
        })
    {
        return None;
    }
    *mapping = parse_quote!(errno_mapping);

    let read: Expr = match profile {
        ResourceProfile::LinuxFileDescriptor =>
            parse_quote!(unsafe { syscalls::read(resource::get(file) as U32, dst, count) } as I64),
        ResourceProfile::DarwinFileDescriptor => {
            let read = syn::parse_str::<syn::Path>(foreign_read?.symbol).ok()?;
            if errno.is_some() {
                parse_quote!(unsafe {
                    #read(resource::get(file), &mut dst[..if count > 2147483647 { 2147483647 } else { count }])
                } as I64)
            } else {
                parse_quote!(unsafe { #read(resource::get(file), dst) } as I64)
            }
        }
    };
    let expected: Block = parse_quote!({
        let count = slice::len(dst);
        if count == 0 { return Ok(#outcome::EmptyRequest); }
        if file.access == #access::WriteOnly { return Err(#error::InvalidAccess); }
        let result = #read;
        if result < 0i64 { return Err(errno_mapping); }
        if result == 0i64 { return Ok(#outcome::Eof); }
        Ok(#outcome::Bytes(result as U64))
    });
    let expected = expected.to_token_stream().to_string();
    if body.to_token_stream().to_string() == expected {
        return Some(Proof::Proved);
    }

    // A one-byte read for a two-byte request reaches a store in the suffix.
    let value = suffix_store(body.stmts.get(6)?, package.is_unified_profile())?;
    body.stmts.remove(6);
    (body.to_token_stream().to_string() == expected).then_some(Proof::WritesSuffix { value })
}

fn suffix_store(statement: &Stmt, unified: bool) -> Option<u8> {
    let Stmt::Expr(Expr::If(guard), _) = statement else {
        return None;
    };
    let [Stmt::Expr(Expr::Assign(write), Some(_))] = guard.then_branch.stmts.as_slice() else {
        return None;
    };
    let Expr::Lit(literal) = write.right.as_ref() else {
        return None;
    };
    let Lit::Int(value) = &literal.lit else {
        return None;
    };
    if !literal.attrs.is_empty() || !matches!(value.suffix(), "" | "u8") {
        return None;
    }
    let index: syn::Ident = if unified { parse_quote!(USize) } else { parse_quote!(Usize) };
    let expected: Stmt = parse_quote! {
        if result < count as I64 { dst[result as #index] = #value; }
    };
    if statement.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return None;
    }
    value.base10_parse().ok()
}

fn enum_symbol(package: &Package, hash: &str, required: &[(&str, &[&str])]) -> Option<Ident> {
    let Constant::Enum { variants, .. } = serde_json::from_value(
        package.tables["constants"].get(hash)?["canonical_declaration"].clone(),
    )
    .ok()?
    else {
        return None;
    };
    required
        .iter()
        .all(|(name, payload)| {
            variants
                .iter()
                .any(|variant| variant.name == *name && variant.payload == *payload)
        })
        .then(|| native_constant::symbol(hash))
}

fn is_errno_pattern(pattern: &Pat) -> bool {
    match pattern {
        Pat::Lit(literal) => matches!(literal.lit, syn::Lit::Int(_)),
        Pat::Or(patterns) => patterns.cases.iter().all(is_errno_pattern),
        Pat::Wild(_) => true,
        _ => false,
    }
}
