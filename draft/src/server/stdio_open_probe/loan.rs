//! Extract the two archive-local metadata loans for the RT-09 comparison model.

use super::{OPEN, RAW, STAT_ALIGNMENT, STAT_BYTES, SYSCALL_EDGES};
use crate::{obligations::ResolvedCall, validation, Result};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::mem::{align_of, size_of};
use syn::{
    visit_mut::{self, VisitMut},
    Block, Expr, ExprCall, Lit, Pat, Stmt,
};

#[derive(Debug, PartialEq, Eq, Serialize)]
struct SourceLoan {
    allocation: String,
    element: &'static str,
    length: usize,
    capacity_bytes: usize,
    alignment_bytes: usize,
    operand: usize,
    byte_offset: usize,
    access: &'static str,
}

#[derive(Serialize)]
pub(super) struct Candidate {
    status: &'static str,
    caller: &'static str,
    caller_source_sha256: String,
    caller_contract: String,
    call_site: usize,
    syscall: &'static str,
    provider: String,
    provider_contract: String,
    raw_provider: &'static str,
    arch: String,
    os: String,
    loan: SourceLoan,
}

fn local_initializer(statement: &Stmt) -> Option<(&syn::PatIdent, &Expr)> {
    let Stmt::Local(local) = statement else {
        return None;
    };
    let Pat::Ident(binding) = &local.pat else {
        return None;
    };
    let initializer = local.init.as_ref().filter(|init| init.diverge.is_none())?;
    Some((binding, &initializer.expr))
}

/// Read the loan from a fresh local definition followed by its sole operand expression.
fn source_loan(site: &[Stmt], syscall: &str) -> Result<SourceLoan> {
    let bad = || validation("expected a fresh initialized metadata array and a full exclusive reborrow");
    let [array, call] = site else { return Err(bad()); };
    let (array, init) = local_initializer(array).ok_or_else(bad)?;
    let Expr::Repeat(init) = init else { return Err(bad()); };
    let (Expr::Lit(value), Expr::Lit(length)) = (&*init.expr, &*init.len) else {
        return Err(bad());
    };
    let (Lit::Int(value), Lit::Int(length)) = (&value.lit, &length.lit) else {
        return Err(bad());
    };
    if array.mutability.is_none() || array.by_ref.is_some() || array.subpat.is_some()
        || value.suffix() != "u64" || value.base10_parse::<u64>().map_err(validation)? != 0
    {
        return Err(bad());
    }
    let length = length.base10_parse::<usize>().map_err(validation)?;
    let capacity_bytes = length.checked_mul(size_of::<u64>()).ok_or_else(bad)?;
    let alignment_bytes = align_of::<u64>();
    if capacity_bytes != STAT_BYTES || alignment_bytes != STAT_ALIGNMENT {
        return Err(bad());
    }

    let (_, call) = local_initializer(call).ok_or_else(bad)?;
    let call = match call {
        Expr::Cast(cast) => &*cast.expr,
        other => other,
    };
    let Expr::Unsafe(body) = call else { return Err(bad()); };
    let [Stmt::Expr(Expr::Call(call), None)] = body.block.stmts.as_slice() else {
        return Err(bad());
    };
    let mut arguments = call.args.iter();
    let (Some(key), Some(Expr::Reference(output)), None) =
        (arguments.next(), arguments.next(), arguments.next()) else { return Err(bad()); };
    let Expr::Path(operand) = &*output.expr else { return Err(bad()); };
    let expected = format!("syscalls::{syscall}");
    if call_name(call).as_deref() != Some(expected.as_str())
        || output.mutability.is_none() || operand.qself.is_some() || !operand.path.is_ident(&array.ident)
    {
        return Err(bad());
    }
    // The other exact argument is path or fd input. It must not mention the
    // fresh array, even through a cast or a nested expression.
    struct ArrayUse<'a>(&'a syn::Ident, bool);
    impl VisitMut for ArrayUse<'_> {
        fn visit_expr_path_mut(&mut self, path: &mut syn::ExprPath) {
            self.1 |= path.path.is_ident(self.0);
            visit_mut::visit_expr_path_mut(self, path);
        }
    }
    let mut use_ = ArrayUse(&array.ident, false);
    use_.visit_expr_mut(&mut key.clone());
    if use_.1 {
        return Err(bad());
    }
    Ok(SourceLoan {
        allocation: array.ident.to_string(),
        element: "U64",
        length,
        capacity_bytes,
        alignment_bytes,
        operand: 1,
        byte_offset: 0,
        access: "exclusive",
    })
}

fn call_name(call: &ExprCall) -> Option<String> {
    let Expr::Path(path) = &*call.func else { return None; };
    let mut names = path.path.segments.iter();
    let (Some(package), Some(name), None) = (names.next(), names.next(), names.next()) else {
        return None;
    };
    Some(format!("{}::{}", package.ident, name.ident))
}

/// Count only package calls, preserving static occurrence order through the branches.
fn package_occurrences(body: &Block) -> Vec<String> {
    struct Calls(Vec<String>);
    impl VisitMut for Calls {
        fn visit_expr_call_mut(&mut self, call: &mut ExprCall) {
            visit_mut::visit_expr_call_mut(self, call);
            if let Some(name) = call_name(call) {
                if name.starts_with("syscalls::") || name == "stdlib::cstring_from_bytes" {
                    self.0.push(name);
                }
            }
        }
    }
    let mut calls = Calls(Vec::new());
    calls.visit_block_mut(&mut body.clone());
    calls.0
}

/// Bind source loan candidates to the selected archive caller and provider identities.
pub(super) fn project(
    source: &str,
    caller_contract: &str,
    body: &Block,
    sites: [&[Stmt]; 2],
    edges: &BTreeSet<ResolvedCall>,
) -> Result<[Candidate; 2]> {
    let calls = package_occurrences(body);
    if calls != ["stdlib::cstring_from_bytes", "syscalls::openat", "syscalls::stat", "syscalls::fstat"] {
        return Err(validation("changed metadata package call occurrence order"));
    }
    let body_digest = format!("{:x}", Sha256::digest(source.as_bytes()));
    let fill = |ordinal: usize, site| -> Result<Candidate> {
        let (syscall, implementation, _, _) = SYSCALL_EDGES[ordinal - 1];
        let edge = edges.iter().find(|&edge| edge.callee_impl_hash == implementation)
            .ok_or_else(|| validation("missing exact archived metadata edge"))?;
        let Some(binding) = &edge.binding else {
            return Err(validation("metadata evidence requires an exact target binding"));
        };
        let loan = source_loan(site, syscall)?;
        Ok(Candidate {
            status: "ARCHIVED_LEXICAL_CANDIDATE",
            caller: OPEN,
            caller_source_sha256: body_digest.clone(),
            caller_contract: caller_contract.into(),
            call_site: ordinal,
            syscall,
            provider: edge.callee_impl_hash.clone(),
            provider_contract: edge.required_contract_hash.clone(),
            raw_provider: RAW,
            arch: binding.target_arch.clone(),
            os: binding.target_os.clone(),
            loan,
        })
    };
    Ok([fill(2, sites[0])?, fill(3, sites[1])?])
}

/// Exercise the source extractor directly and emit the derived candidates for replay.
pub(super) fn assert_controls(queries: &[Candidate; 2], sites: [&[Stmt]; 2]) -> Result<()> {
    use quote::ToTokens;
    for (query, site) in queries.iter().zip(sites) {
        assert_eq!((query.arch.as_str(), query.os.as_str()), ("x86_64", "linux"));
        let original = site.iter().map(|stmt| stmt.to_token_stream().to_string()).collect::<Vec<_>>().join(" ");
        for (from, to) in [
            ("[0u64 ; 18]", "[0u64 ; 17]"),
            ("& mut metadata", "& metadata"),
            ("& mut metadata", "& mut different_array"),
            ("& mut metadata", "& mut metadata [1 ..]"),
            ("let status", "let alias = & metadata ; let status"),
        ] {
            assert!(original.contains(from));
            let mutated = format!("{{{}}}", original.replacen(from, to, 1));
            let block: Block = syn::parse_str(&mutated).map_err(validation)?;
            assert!(source_loan(&block.stmts, query.syscall).is_err(), "{mutated}");
        }
    }
    println!("RT-09 archived metadata loan candidates {}", serde_json::to_string(queries)?);
    Ok(())
}
