//! Source-only comparison for a single scoped foreign call. No SPG body,
//! pointer conversion, provider authorization or native entry is created.
use super::*;
use serde_json::Value;
use syn::{Block, Expr, Lit, Stmt};

pub(super) fn number(expr: &Expr, suffix: &str) -> Result<usize> {
    if let Expr::Lit(lit) = expr {
        if let Lit::Int(n) = &lit.lit {
            if lit.attrs.is_empty() && n.suffix() == suffix {
                return n.base10_parse().map_err(validation);
            }
        }
    }
    Err(validation("expected a typed constant loan bound"))
}

pub(super) fn binding(stmt: &Stmt) -> Option<(&syn::Ident, bool, &Expr)> {
    let Stmt::Local(local) = stmt else {
        return None;
    };
    let syn::Pat::Ident(pattern) = &local.pat else {
        return None;
    };
    let init = local.init.as_ref()?;
    if !local.attrs.is_empty()
        || !pattern.attrs.is_empty()
        || pattern.by_ref.is_some()
        || pattern.subpat.is_some()
        || init.diverge.is_some()
        || llmlang_spg::canonical_ast::binding_ident(&pattern.ident.to_string()).is_none()
    {
        return None;
    }
    Some((&pattern.ident, pattern.mutability.is_some(), &init.expr))
}

pub(super) fn named(expr: &Expr, name: &str) -> bool {
    matches!(expr, Expr::Path(p) if p.attrs.is_empty() && p.qself.is_none() && p.path.is_ident(name))
}

pub(super) fn qualified(expr: &Expr, name: &str) -> bool {
    let Expr::Path(p) = expr else { return false };
    p.attrs.is_empty()
        && p.qself.is_none()
        && p.path.leading_colon.is_none()
        && p.path.segments.iter().all(|s| s.arguments.is_none())
        && p.path
            .segments
            .iter()
            .map(|s| s.ident.to_string())
            .eq(name.split('.'))
}

fn source<'a>(block: &Block, descriptor: Option<&str>, calls: &'a std::collections::BTreeSet<String>) -> Result<(Role, &'a str, Value)> {
    let fail = || validation("expected one initialized owner, one reborrow and one terminal call");
    let [owner, borrow, Stmt::Expr(Expr::Unsafe(scope), None)] = block.stmts.as_slice() else {
        return Err(fail());
    };
    let (owner, mutable, init) = binding(owner).ok_or_else(fail)?;
    let (part, false, Expr::Reference(view)) = binding(borrow).ok_or_else(fail)? else {
        return Err(fail());
    };
    let [Stmt::Expr(Expr::Call(call), None)] = scope.block.stmts.as_slice() else {
        return Err(fail());
    };
    let Expr::Index(slice) = &*view.expr else {
        return Err(fail());
    };
    let Expr::Range(range) = &*slice.index else {
        return Err(fail());
    };
    if !scope.attrs.is_empty()
        || !call.attrs.is_empty()
        || !view.attrs.is_empty()
        || !slice.attrs.is_empty()
        || !range.attrs.is_empty()
        || !matches!(range.limits, syn::RangeLimits::HalfOpen(_))
        || mutable != view.mutability.is_some()
        || !named(&slice.expr, &owner.to_string())
        || owner == part
        || descriptor.is_some_and(|fd| owner == fd || part == fd)
    {
        return Err(fail());
    }
    let start = number(range.start.as_deref().ok_or_else(fail)?, "usize")?;
    let end = number(range.end.as_deref().ok_or_else(fail)?, "usize")?;
    let length = end.checked_sub(start).ok_or_else(fail)?;
    let (role, size, origin) = match init {
        Expr::Repeat(init) if mutable && descriptor.is_some() && init.attrs.is_empty() => {
            let byte = number(&init.expr, "u8")?;
            let size = number(&init.len, "usize")?;
            if byte > 255 || size > REVIEW_MAX_COUNT || end > size {
                return Err(validation("invalid initialized byte or read extent"));
            }
            (Role::Read, size, json!({"repeat_u8":byte}))
        }
        Expr::Lit(literal) if !mutable && literal.attrs.is_empty() => {
            let Lit::ByteStr(bytes) = &literal.lit else {
                return Err(fail());
            };
            let data = bytes.value();
            if !bytes.suffix().is_empty() || data.len() > REVIEW_MAX_COUNT || end > data.len() {
                return Err(validation("invalid byte literal or shared extent"));
            }
            if descriptor.is_none() {
                // This narrower case proves UTF-8 from the bytes. A general
                // Linux byte path or a CString value need not have this shape.
                let selected = &data[start..end];
                let nul = selected.iter().position(|&b| b == 0).ok_or_else(fail)?;
                let component = std::str::from_utf8(&selected[..nul]).map_err(validation)?;
                if nul > 255
                    || matches!(component, "" | "." | "..")
                    || component.contains('/')
                    || selected.len() != nul + 8
                {
                    return Err(validation(
                        "expected one component, its NUL and seven initialized bytes",
                    ));
                }
                let [dir, argument, flags, mode] = call.args.iter().collect::<Vec<_>>()[..] else {
                    return Err(fail());
                };
                let Expr::Call(wrap) = argument else {
                    return Err(fail());
                };
                let Expr::Unary(base) = dir else {
                    return Err(fail());
                };
                if !base.attrs.is_empty()
                    || !matches!(base.op, syn::UnOp::Neg(_))
                    || number(&base.expr, "i32")? != 100
                    || !wrap.attrs.is_empty()
                    || !qualified(&wrap.func, "loan.padded_c_string")
                    || wrap.args.len() != 1
                    || !named(&wrap.args[0], &part.to_string())
                {
                    return Err(fail());
                }
                let flags = number(flags, "i32")?;
                let mode = number(mode, "u16")?;
                if !matches!((flags, mode), (0o2000301, 0o600) | (0o2000000, 0)) {
                    return Err(fail());
                }
                (
                    Role::Openat,
                    data.len(),
                    json!({"utf8_component_bytes":nul,"nul_index":start+nul,"padding":7,
                    "dirfd":-100,"flags":flags,"mode":mode}),
                )
            } else {
                (Role::Write, data.len(), json!({"byte_literal":true}))
            }
        }
        _ => return Err(fail()),
    };
    if let Some(fd) = descriptor {
        let [handle, region, count] = call.args.iter().collect::<Vec<_>>()[..] else {
            return Err(fail());
        };
        if !named(handle, fd)
            || !named(region, &part.to_string())
            || number(count, "usize")? != length
        {
            return Err(fail());
        }
    }
    let path = crate::changes::descriptor_path(calls, role.required())?.ok_or_else(fail)?;
    if !qualified(&call.func, path) {
        return Err(fail());
    }
    Ok((
        role,
        path,
        json!({
            "owner":owner.to_string(), "initialized_bytes":size, "origin":origin,
            "range":[start,end], "extent":length, "exclusive":matches!(role,Role::Read),
            "argument":1, "other_arguments":"scalars", "uses":1,
            "lifetime":"owner in scope through terminal call",
        }),
    ))
}

pub(super) fn check(
    owner: &str,
    package: &Package,
    signature: &FunctionSignature,
    text: &str,
    provided: &str,
    target: native::Target<'_>,
    calls: &std::collections::BTreeSet<String>,
) -> Result<()> {
    let typed = &signature.typed;
    if typed["safety"] != "safe"
        || typed["result"] != "I64"
        || typed.as_object().map(|v| v.len()) != Some(3)
    {
        return Ok(());
    }
    let descriptor = match typed["parameters"].as_array().map(Vec::as_slice) {
        Some([]) => None,
        Some([p]) if p["type"] == "U32" && p.as_object().map(|v| v.len()) == Some(2) => Some(
            p["name"]
                .as_str()
                .ok_or_else(|| validation("missing local descriptor"))?,
        ),
        _ => return Ok(()),
    };
    if ![Role::Read, Role::Write, Role::Openat].into_iter()
        .any(|role| calls.iter().any(|path| role.required().reviewed_role(path).is_some()))
    {
        return Ok(());
    }
    let block: Block = syn::parse_str(text).map_err(validation)?;
    if !block
        .stmts
        .iter()
        .any(|stmt| matches!(binding(stmt), Some((_, _, Expr::Reference(_)))))
    {
        return Ok(());
    }
    if target != native::LINUX_X86_64 || provided != llmlang_spg::canonical_ast::memory_read::plain_contract()
    {
        return Err(validation(
            "local loan needs scoped Linux target and exact plain contract",
        ));
    }
    check_exact_function_contract(package, provided)?;
    let (role, path, storage) = source(&block, descriptor, calls)?;
    let reference = crate::changes::imported_call_reference(package, owner, path)?
        .ok_or_else(|| validation("raw loan requires exact Linux syscall selection"))?;
    let review = pending(package, role, &reference)?;
    let mut site = json!({
        "status":"CHECKED_LOCAL_STORAGE_ONLY","owner_package":owner,
        "language":package.manifest.language_version,
        "registry":package.manifest.language_component_registry_digest,
        "signature":signature.typed,"source":text,"contract_hash":provided,
        "storage":storage,"review_query":review["query_hash"],
        "pending":["ABI provenance","descriptor or namespace applicability","external interference",
                   "all-return provider frame and release","reviewed kernel build"]
    });
    site["query_hash"] = json!(hash(&("linux-local-storage/v1", &site))?);
    Err(
        validation("local storage cannot discharge foreign loan evidence")
            .with_verification(json!({"loan_review":review,"local_storage":site})),
    )
}
