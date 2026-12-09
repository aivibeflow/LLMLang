//! Lower one bounded explicit drop in a native body and witness the emitted form.

use crate::native_resource::DirectAcquisitionExit;
use quote::{quote, ToTokens};
use syn::{parse_quote, Block, Expr, ExprReturn, Ident, Pat, Path, Stmt};
#[cfg(test)]
use syn::{File, Item, Type};

pub(super) struct Witness {
    pub body: Block,
    #[cfg(test)]
    pub success_owner: String,
    #[cfg(test)]
    pub was_emitted: bool,
}

#[cfg(test)]
pub(super) fn witness(
    emitted: &File,
    caller: &Ident,
    record: &Ident,
    disposal: &Ident,
    exit: &DirectAcquisitionExit<'_>,
) -> Option<Witness> {
    let mut caller_body = None;
    let mut drop_impl = None;
    let mut items = emitted.items.iter().collect::<Vec<_>>();
    while let Some(item) = items.pop() {
        match item {
            Item::Mod(module) => {
                if let Some((_, contents)) = &module.content {
                    items.extend(contents);
                }
            }
            Item::Fn(function) if function.sig.ident == *caller => {
                if caller_body.replace(function.block.as_ref()).is_some() {
                    return None;
                }
            }
            Item::Impl(implementation) if matches!(implementation.self_ty.as_ref(),
                Type::Path(ty) if ty.qself.is_none() && ty.path.is_ident(record))
                && implementation.trait_.as_ref().is_some_and(|(_, path, _)|
                    path.segments.last().is_some_and(|segment| segment.ident == "Drop")) =>
            {
                if drop_impl.replace(implementation).is_some() {
                    return None;
                }
            }
            _ => {}
        }
    }

    // The record emitter independently selected the function that Rust Drop invokes.
    if tokens(drop_impl?) != quote! {
        impl core::ops::Drop for #record {
            fn drop(&mut self) { #disposal(self); }
        }
    }.to_string() {
        return None;
    }

    rewrite_body(caller_body?, record, exit)
}

pub(super) fn rewrite_body(
    body: &Block,
    record: &Ident,
    exit: &DirectAcquisitionExit<'_>,
) -> Option<Witness> {
    let mut body = body.clone();
    let [Stmt::Expr(Expr::Match(matched), _)] = body.stmts.as_mut_slice() else { return None };
    if !matched.attrs.is_empty() {
        return None;
    }
    let Expr::Call(acquire) = matched.expr.as_ref() else { return None };
    let expected: Path = parse_quote!(#record::__llmlang_resource_acquire);
    if !acquire.attrs.is_empty() || acquire.args.len() != 2
        || tokens(&acquire.func) != tokens(&expected)
    {
        return None;
    }

    let [success, failure] = matched.arms.as_mut_slice() else { return None };
    let Pat::TupleStruct(pattern) = &success.pat else { return None };
    let Some(Pat::Ident(binding)) = pattern.elems.first() else { return None };
    let owner = &binding.ident;
    if !success.attrs.is_empty() || !failure.attrs.is_empty()
        || success.guard.is_some() || failure.guard.is_some()
        || tokens(&success.pat) != quote!(Ok(#owner)).to_string()
        || owner != exit.owner
        || tokens(&failure.pat) != quote!(Err(_)).to_string()
        || tokens(terminal_return(&failure.body)?) != tokens(exit.failure_exit)
    {
        return None;
    }

    // Only the bound owner can be in scope here. Keep the result temporary
    // distinct from that name, including a raw spelling of the same identifier.
    let mut result: Ident = parse_quote!(__llmlang_exit_result);
    if owner.to_string().trim_start_matches("r#") == "__llmlang_exit_result" {
        result = parse_quote!(__llmlang_exit_value);
    }
    let value = exit.success_exit.expr.as_deref().cloned().unwrap_or_else(|| parse_quote!(()));
    let replacement: Expr = parse_quote!({
        let #result = #value;
        ::core::mem::drop(#owner);
        return #result;
    });
    let was_emitted = tokens(&success.body) == tokens(&replacement);
    if !was_emitted && tokens(terminal_return(&success.body)?) != tokens(exit.success_exit) {
        return None;
    }
    #[cfg(test)]
    let success_owner = owner.to_string();
    success.body = Box::new(replacement);
    Some(Witness {
        body,
        #[cfg(test)]
        success_owner,
        #[cfg(test)]
        was_emitted,
    })
}

fn terminal_return(expr: &Expr) -> Option<&ExprReturn> {
    match expr {
        Expr::Return(exiting) => Some(exiting),
        Expr::Block(block) if block.attrs.is_empty() && block.label.is_none() => {
            let [Stmt::Expr(Expr::Return(exiting), _)] = block.block.stmts.as_slice()
                else { return None };
            Some(exiting)
        }
        _ => None,
    }
}

fn tokens(node: &impl ToTokens) -> String {
    node.to_token_stream().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_resource::direct_acquisition_exit;
    use quote::format_ident;

    const RECORD: &str = "1111111111111111111111111111111111111111111111111111111111111111";

    fn witness_example(owner: &Ident, emitted_body: Block, drop_body: Block) -> Option<Witness> {
        let record = format_ident!("Record_{RECORD}");
        let access = format_ident!("Constant_{}", "2".repeat(64));
        let source = parse_quote!({
            match resource::acquire(#record { access: #access::ReadOnly },
                unsafe { syscalls::fcntl(0u32, 1030u32, 3u64) }) {
                Ok(#owner) => return -37i32,
                Err(_) => return -9i32,
            }
        });
        let exit = direct_acquisition_exit(&source, 0, RECORD).unwrap();
        let emitted = parse_quote! {
            mod owner_group {
                mod resource_impl {
                    impl core::ops::Drop for #record {
                        fn drop(&mut self) #drop_body
                    }
                }
                fn candidate() -> i32 #emitted_body
            }
        };
        witness(&emitted, &parse_quote!(candidate), &record, &parse_quote!(dispose), &exit)
    }

    #[test]
    fn lowers_result_drop_and_return_in_order_and_keeps_failure_arm() {
        let record = format_ident!("Record_{RECORD}");
        let owner = parse_quote!(r#__llmlang_exit_result);
        let body = parse_quote!({
            match #record::__llmlang_resource_acquire(0u8, raw()) {
                Ok(#owner) => { return -37i32; },
                Err(_) => return -9i32,
            }
        });
        let lowered = witness_example(&owner, body, parse_quote!({ dispose(self); })).unwrap();
        assert_eq!(lowered.success_owner, owner.to_string());
        assert!(!lowered.was_emitted);
        let witnessed = witness_example(&owner, lowered.body.clone(),
            parse_quote!({ dispose(self); })).unwrap();
        assert!(witnessed.was_emitted);
        assert_eq!(tokens(&witnessed.body), tokens(&lowered.body));
        assert_eq!(tokens(&lowered.body), quote!({
            match #record::__llmlang_resource_acquire(0u8, raw()) {
                Ok(#owner) => {
                    let __llmlang_exit_value = -37i32;
                    ::core::mem::drop(#owner);
                    return __llmlang_exit_value;
                },
                Err(_) => return -9i32,
            }
        }).to_string());
    }

    #[test]
    fn refuses_wrong_record_or_dispatch_and_unrecognized_cleanup_edges() {
        let record = format_ident!("Record_{RECORD}");
        let owner = parse_quote!(file);
        for body in [
            parse_quote!({
                match Other::__llmlang_resource_acquire(0u8, raw()) {
                    Ok(file) => return -37i32, Err(_) => return -9i32,
                }
            }),
            parse_quote!({
                match #record::__llmlang_resource_acquire(0u8, raw()) {
                    Ok(file) => { let moved = file; return -37i32; },
                    Err(_) => return -9i32,
                }
            }),
            parse_quote!({
                match #record::__llmlang_resource_acquire(0u8, raw()) {
                    Ok(file) => { ::core::mem::drop(file); return -37i32; },
                    Err(_) => return -9i32,
                }
            }),
            parse_quote!({
                match #record::__llmlang_resource_acquire(0u8, raw()) {
                    Ok(file) => return -37i32,
                    Err(_) => { cleanup(); return -9i32; },
                }
            }),
        ] {
            assert!(witness_example(&owner, body, parse_quote!({ dispose(self); })).is_none());
        }
        let correct: Block = parse_quote!({
            match #record::__llmlang_resource_acquire(0u8, raw()) {
                Ok(file) => return -37i32, Err(_) => return -9i32,
            }
        });
        for dispatch in [
            parse_quote!({ other_dispose(self); }),
            parse_quote!({ dispose(self); dispose(self); }),
        ] {
            assert!(witness_example(&owner, correct.clone(), dispatch).is_none());
        }
    }
}
