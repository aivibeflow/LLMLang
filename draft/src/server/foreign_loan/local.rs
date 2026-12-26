//! Source-only comparison for a single scoped foreign call. No SPG body,
//! pointer conversion, provider authorization or native entry is created.
use super::*;
use quote::quote;
use serde_json::Value;
use syn::{Block, Expr, Lit, LitInt, Stmt};

fn number(expr: &Expr, suffix: &str) -> Result<usize> {
    if let Expr::Lit(lit) = expr {
        if let Lit::Int(n) = &lit.lit {
            if lit.attrs.is_empty() && n.suffix() == suffix {
                return n.base10_parse().map_err(validation);
            }
        }
    }
    Err(validation("expected a typed constant loan bound"))
}

fn index(n: usize) -> LitInt {
    LitInt::new(&format!("{n}usize"), proc_macro2::Span::call_site())
}

fn initializer(stmt: &Stmt) -> Option<&Expr> {
    let Stmt::Local(local) = stmt else {
        return None;
    };
    Some(&local.init.as_ref()?.expr)
}

fn source(block: &Block, path: bool) -> Result<(Role, Value)> {
    let fail = || validation("expected one initialized owner, one reborrow and one terminal call");
    let [owner, borrow, _] = block.stmts.as_slice() else {
        return Err(fail());
    };
    let Some(Expr::Reference(view)) = initializer(borrow) else {
        return Err(fail());
    };
    let Expr::Index(slice) = &*view.expr else {
        return Err(fail());
    };
    let Expr::Range(range) = &*slice.index else {
        return Err(fail());
    };
    let start = number(range.start.as_deref().ok_or_else(fail)?, "usize")?;
    let end = number(range.end.as_deref().ok_or_else(fail)?, "usize")?;
    let length = end.checked_sub(start).ok_or_else(fail)?;
    let (lo, hi, count) = (index(start), index(end), index(length));
    let (role, size, expected, origin) = match initializer(owner).ok_or_else(fail)? {
        Expr::Repeat(init) if !path => {
            let byte = number(&init.expr, "u8")?;
            let size = number(&init.len, "usize")?;
            if byte > 255 || size > REVIEW_MAX_COUNT || end > size {
                return Err(validation("invalid initialized byte or read extent"));
            }
            let value = LitInt::new(&format!("{byte}u8"), proc_macro2::Span::call_site());
            let total = index(size);
            (
                Role::Read,
                size,
                quote!({
                    let mut buffer = [#value; #total];
                    let part = &mut buffer[#lo..#hi];
                    unsafe { syscalls::read(fd, part, #count) }
                }),
                json!({"repeat_u8":byte}),
            )
        }
        Expr::Lit(literal) => {
            let Lit::ByteStr(bytes) = &literal.lit else {
                return Err(fail());
            };
            let data = bytes.value();
            if !bytes.suffix().is_empty() || data.len() > REVIEW_MAX_COUNT || end > data.len() {
                return Err(validation("invalid byte literal or shared extent"));
            }
            if path {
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
                // Keep flags and mode coupled. The token comparison below
                // also excludes conversions or truncation of a wider mode.
                let create = quote!({
                    let buffer = #bytes;
                    let part = &buffer[#lo..#hi];
                    unsafe { syscalls::openat(-100i32, loan::padded_c_string(part), 0o2000301i32, 0o600u16) }
                });
                let exclusive = create.to_string() == block.to_token_stream().to_string();
                (
                    Role::Openat,
                    data.len(),
                    if exclusive {
                        create
                    } else {
                        quote!({
                            let buffer = #bytes;
                            let part = &buffer[#lo..#hi];
                            unsafe { syscalls::openat(-100i32, loan::padded_c_string(part), 0o2000000i32, 0u16) }
                        })
                    },
                    json!({"utf8_component_bytes":nul,"nul_index":start+nul,"padding":7,
                        "dirfd":-100,"flags":if exclusive {0o2000301} else {0o2000000},
                        "mode":if exclusive {0o600} else {0}}),
                )
            } else {
                (
                    Role::Write,
                    data.len(),
                    quote!({
                        let buffer = #bytes;
                        let part = &buffer[#lo..#hi];
                        unsafe { syscalls::write(fd, part, #count) }
                    }),
                    json!({"byte_literal":true}),
                )
            }
        }
        _ => return Err(fail()),
    };
    // Comparing every token also checks the count, owner name, half-open
    // bounds, borrow kind, absence of aliases, and absence of any intervening
    // use, suspension, escape or premature end of the owner's lexical scope.
    if expected.to_string() != block.to_token_stream().to_string() {
        return Err(fail());
    }
    Ok((
        role,
        json!({
            "owner":"buffer", "initialized_bytes":size, "origin":origin,
            "range":[start,end], "extent":length, "exclusive":matches!(role,Role::Read),
            "argument":1, "other_arguments":"scalars", "uses":1,
            "lifetime":"owner in scope through terminal call",
        }),
    ))
}

pub(super) fn check(
    package: &Package,
    signature: &FunctionSignature,
    text: &str,
    provided: &str,
    target: native::Target<'_>,
) -> Result<()> {
    if !text.contains("syscalls") || !text.contains("buffer") {
        return Ok(());
    }
    let path = match llmlang_spg::function_signature_text(&signature.typed)
        .map_err(validation)?
        .as_str()
    {
        "safe (fd: U32) -> I64" => false,
        "safe () -> I64" => true,
        _ => return Ok(()),
    };
    if target != native::LINUX_X86_64 || provided != llmlang_spg::canonical_ast::memory_read::PLAIN
    {
        return Err(validation(
            "local loan needs scoped Linux target and exact plain contract",
        ));
    }
    check_exact_function_contract(package, provided)?;
    let block: Block = syn::parse_str(text).map_err(validation)?;
    let (role, storage) = source(&block, path)?;
    let name = format!("syscalls.{}", role.pins().0);
    let reference = pinned_package_requirement(package, "syscalls", &name)?;
    let review = pending(package, role, &reference)?;
    let mut site = json!({
        "status":"CHECKED_LOCAL_STORAGE_ONLY","owner_package":"libc",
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
