//! Invert only the admitted Rust veneers, then compare the complete named body.

use crate::{native, obligations::ResolvedCall, validation, Result};
use quote::{quote, ToTokens};
use syn::{
    parse_quote,
    visit_mut::{self, VisitMut},
    Block, Expr, Ident, Path, Stmt, TypePath,
};

fn status_value(expression: &Expr) -> Option<Expr> {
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

struct Inverse {
    bindings: [(Ident, Path); 6],
    calls: [usize; 6],
    intrinsics: [usize; 3],
    invalid_return: bool,
}

impl VisitMut for Inverse {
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
                let name = call.func.to_token_stream().to_string();
                let (index, replacement) = if name == "llmlang_allocate_values" {
                    (0, parse_quote!(allocation::try_values))
                } else if name == "llmlang_allocation_into_values" {
                    (1, parse_quote!(allocation::into_values))
                } else if name == quote!(<[_]>::len).to_string() {
                    (2, parse_quote!(slice::len))
                } else {
                    return;
                };
                self.intrinsics[index] += 1;
                call.func = Box::new(replacement);
            }
            _ => {}
        }
    }
}

pub(super) fn check(source: &str, calls: &[ResolvedCall; 6], actual: &Block) -> Result<()> {
    let invalid =
        || validation("ordinary frame emitted Rust changed a scope, call, branch or return");
    let mut inverse = Inverse {
        bindings: calls
            .each_ref()
            .map(|call| native::source_symbol(&call.callee_impl_hash))
            .into_iter()
            .zip([
                parse_quote!(stdlib::io::stdin),
                parse_quote!(stdlib::io::read),
                parse_quote!(stdlib::io::stdout),
                parse_quote!(stdlib::io::write_all),
                parse_quote!(bootstrap_rust_compiller::validator),
                parse_quote!(bootstrap_rust_compiller::render_reserved),
            ])
            .collect::<Vec<_>>()
            .try_into()
            .map_err(|_| invalid())?,
        calls: [0; 6],
        intrinsics: [0; 3],
        invalid_return: false,
    };
    let mut restored = actual.clone();
    inverse.visit_block_mut(&mut restored);
    let Some(Stmt::Expr(Expr::Match(exit), None)) = restored.stmts.last_mut() else {
        return Err(invalid());
    };
    for arm in &mut exit.arms {
        arm.body = Box::new(status_value(&arm.body).ok_or_else(invalid)?);
    }
    let original: Block = syn::parse_str(source).map_err(validation)?;
    if inverse.invalid_return
        || inverse.calls != [1, 1, 1, 1, 3, 3]
        || inverse.intrinsics != [2, 2, 1]
        || restored.to_token_stream().to_string() != original.to_token_stream().to_string()
    {
        return Err(invalid());
    }
    Ok(())
}
