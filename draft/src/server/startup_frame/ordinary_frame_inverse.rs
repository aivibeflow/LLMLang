//! Invert only the admitted Rust veneers, then compare the complete checked body.

use crate::{native, obligations::ResolvedCall, validation, Result};
use quote::{quote, ToTokens};
use syn::{
    parse_quote,
    visit_mut::{self, VisitMut},
    Block, Expr, Ident, Path, Stmt, TypePath,
};

pub(in crate::startup_frame) fn status_value(expression: &Expr) -> Option<Expr> {
    let Expr::Call(call) = expression else {
        return None;
    };
    let Expr::Path(path) = call.func.as_ref() else {
        return None;
    };
    (path.qself.is_none()
        && path.path.is_ident("Ok")
        && call.attrs.is_empty()
        && call.args.len() == 1)
        .then(|| call.args[0].clone())
}

struct Inverse<const CALLS: usize, const INTRINSICS: usize> {
    bindings: [(Ident, Path); CALLS],
    calls: [usize; CALLS],
    total_call: Option<usize>,
    intrinsics: [(String, Path); INTRINSICS],
    intrinsic_counts: [usize; INTRINSICS],
    invalid_return: bool,
}

impl<const CALLS: usize, const INTRINSICS: usize> VisitMut for Inverse<CALLS, INTRINSICS> {
    fn visit_type_path_mut(&mut self, ty: &mut TypePath) {
        if ty.qself.is_none() && ty.path.is_ident("usize") {
            ty.path = parse_quote!(USize);
        } else if ty.qself.is_none() && ty.path.is_ident("u8") {
            ty.path = parse_quote!(U8);
        } else {
            visit_mut::visit_type_path_mut(self, ty);
        }
    }

    fn visit_expr_mut(&mut self, expression: &mut Expr) {
        visit_mut::visit_expr_mut(self, expression);
        match expression {
            Expr::Try(result) if result.attrs.is_empty() => {
                let Expr::Call(call) = result.expr.as_ref() else {
                    return;
                };
                let Expr::Path(path) = call.func.as_ref() else {
                    return;
                };
                if path.qself.is_some() || !path.attrs.is_empty() {
                    return;
                }
                if let Some((index, (_, replacement))) = self
                    .bindings
                    .iter()
                    .enumerate()
                    .find(|(_, (symbol, _))| path.path.is_ident(symbol))
                {
                    self.calls[index] += 1;
                    let mut call = call.clone();
                    call.func = Box::new(parse_quote!(#replacement));
                    *expression = Expr::Call(call);
                }
            }
            Expr::Return(returned) => {
                if let Some(value) = returned.expr.as_deref().and_then(status_value) {
                    returned.expr = Some(Box::new(value));
                } else {
                    self.invalid_return = true;
                }
            }
            Expr::Call(call) => {
                if let Some(index) = self.total_call {
                    let (symbol, replacement) = &self.bindings[index];
                    if matches!(call.func.as_ref(), Expr::Path(path)
                        if path.qself.is_none() && path.attrs.is_empty() && path.path.is_ident(symbol))
                    {
                        self.calls[index] += 1;
                        call.func = Box::new(parse_quote!(#replacement));
                        return;
                    }
                }
                let name = call.func.to_token_stream().to_string();
                if let Some((index, (_, replacement))) = self
                    .intrinsics
                    .iter()
                    .enumerate()
                    .find(|(_, (expected, _))| *expected == name)
                {
                    self.intrinsic_counts[index] += 1;
                    call.func = Box::new(parse_quote!(#replacement));
                }
            }
            _ => {}
        }
    }
}

pub(in crate::startup_frame) fn restore<const CALLS: usize, const INTRINSICS: usize>(
    actual: &Block,
    calls: &[(ResolvedCall, Path); CALLS],
    expected_calls: [usize; CALLS],
    total_call: Option<usize>,
    intrinsics: [(String, Path); INTRINSICS],
    expected_intrinsics: [usize; INTRINSICS],
) -> Result<Block> {
    let mut inverse = Inverse {
        bindings: calls
            .each_ref()
            .map(|(call, path)| (native::source_symbol(&call.callee_impl_hash), path.clone())),
        calls: [0; CALLS],
        total_call,
        intrinsics,
        intrinsic_counts: [0; INTRINSICS],
        invalid_return: false,
    };
    let mut restored = actual.clone();
    inverse.visit_block_mut(&mut restored);
    if inverse.invalid_return
        || inverse.calls != expected_calls
        || inverse.intrinsic_counts != expected_intrinsics
    {
        return Err(validation(
            "ordinary startup Rust changed checked call or return veneers",
        ));
    }
    Ok(restored)
}

/// Recover the exact path checked during provider and local selection.
/// An implementation symbol alone cannot distinguish aliases of a callee.
pub(in crate::startup_frame) fn bound_path(call: &ResolvedCall) -> Result<Path> {
    let bad = || validation("missing or inconsistent frame call binding");
    let binding = call.binding.as_ref().ok_or_else(bad)?;
    if binding.interface.required_contract_hash != call.required_contract_hash
        || (binding.target_arch.as_str(), binding.target_os.as_str()) != native::LINUX_X86_64
    {
        return Err(bad());
    }
    let path = llmlang_spg::canonical_ast::ordinary_run_frame::slot_path(&binding.interface.name)
        .map_err(validation)?;
    if path.segments.len() < 2 {
        return Err(bad());
    }
    Ok(path)
}

pub(in crate::startup_frame) fn bound_calls<const N: usize>(
    calls: &[ResolvedCall; N],
) -> Result<[(ResolvedCall, Path); N]> {
    calls.iter()
        .map(|call| Ok((call.clone(), bound_path(call)?)))
        .collect::<Result<Vec<_>>>()?
        .try_into()
        .map_err(|_| validation("incorrect frame binding count"))
}

pub(super) fn check(source: &str, calls: &[ResolvedCall; 6], actual: &Block) -> Result<()> {
    let invalid =
        || validation("ordinary frame emitted Rust changed a scope, call, branch or return");
    let original: Block = syn::parse_str(source).map_err(validation)?;
    use llmlang_spg::canonical_ast::ordinary_run_frame as frame;
    let bindings = bound_calls(calls)?;
    let mut restored = restore(
        actual,
        &bindings,
        [1, 1, 1, 1, 3, 3],
        None,
        [
            (
                "llmlang_allocate_values".into(),
                parse_quote!(allocation::try_values),
            ),
            (
                "llmlang_allocation_into_values".into(),
                parse_quote!(allocation::into_values),
            ),
            (quote!(<[_]>::len).to_string(), parse_quote!(slice::len)),
        ],
        [2, 2, 1],
    )
    .map_err(|_| invalid())?;
    let Some(Stmt::Expr(Expr::Match(exit), None)) = restored.stmts.last_mut() else {
        return Err(invalid());
    };
    for arm in &mut exit.arms {
        arm.body = Box::new(status_value(&arm.body).ok_or_else(invalid)?);
    }
    let (_, original) = frame::checked_source(&original).ok_or_else(invalid)?;
    if restored.to_token_stream().to_string() != original.to_token_stream().to_string() {
        return Err(invalid());
    }
    Ok(())
}
