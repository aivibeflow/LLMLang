//! Verify the Rust output of an exact scoped compiler projector.
use super::{
    bootstrap_byte_emitter::{self, Emitter},
    bootstrap_command_lowering, bootstrap_row_projector, guarded_byte_read, native,
    obligations::ResolvedCall,
    publication, unified_source, validation, Package, Program, Result, Server,
};
use llmlang_spg::{
    canonical_ast::{
        command_dispatch::SIGNATURE, scoped_command_projector::ScopedProjector, DirectCall,
    },
    named_function_text::{NamedFunctionText, ROW_PROJECTOR_SIGNATURE},
    semantic_identity::SemanticFunction,
};
use quote::{quote, ToTokens};
use serde_json::Value;
use std::collections::BTreeSet;

pub(super) fn is_dispatch(row: &Value) -> Result<bool> {
    if row["named_text"].is_null() {
        return Ok(false);
    }
    let text: NamedFunctionText =
        serde_json::from_value(row["named_text"].clone()).map_err(validation)?;
    if !text.has_bootstrap_emitter_shape() {
        return Ok(false);
    }
    text.scoped_command_projector()
        .map(|data| data.is_some())
        .map_err(validation)
}

pub(super) fn resolve(
    package: &Package,
    provided: &str,
    source: &ScopedProjector,
) -> Result<[ResolvedCall; 2]> {
    let lookup = |site: &DirectCall| {
        package.tables["functions"]
            .get(&site.impl_hash)
            .filter(|row| {
                row["provided_contract_hash"] == provided && site.required_contract_hash == provided
            })
            .ok_or_else(|| validation("missing scoped command provider or contract"))
    };
    let fallback = lookup(&source.fallback)?;
    let signature = package.function_signature(fallback).map_err(validation)?;
    let function =
        SemanticFunction::from_row(&source.fallback.impl_hash, fallback).map_err(validation)?;
    let combined = function.named_text.as_ref().is_some_and(|named| {
        named
            .command_dispatch_calls()
            .is_ok_and(|calls| calls.is_some_and(|calls| calls.len() == 3))
    });
    if !combined
        || llmlang_spg::function_signature_text(&signature.typed).map_err(validation)? != SIGNATURE
        || llmlang_spg::target_scope(fallback).map_err(validation)? != native::LINUX_X86_64
    {
        return Err(validation(
            "scoped command fallback requires the exact legacy combined dispatcher",
        ));
    }
    let field = lookup(&source.field)?;
    native::check_direct_target(field)?;
    let signature = package.function_signature(field).map_err(validation)?;
    if !guarded_byte_read::is_field_end(&signature.typed) {
        return Err(validation(
            "scoped command requires the checked field reader",
        ));
    }
    guarded_byte_read::checked_lowering(
        package,
        provided,
        &signature.typed,
        &unified_source::decode_row(package, field)?.body,
    )?;
    Ok([&source.fallback, &source.field].map(|site| ResolvedCall {
        callee_impl_hash: site.impl_hash.clone(),
        required_contract_hash: site.required_contract_hash.clone(),
        binding: None,
    }))
}

/// Authenticate the portrayed row and derive the exact normal Rust source item.
pub(super) fn check(
    server: &Server,
    program: &Program,
    package: &Package,
    caller: &Value,
    source: &ScopedProjector,
) -> Result<()> {
    if llmlang_spg::target_scope(caller).map_err(validation)? != native::LINUX_X86_64 {
        return Err(validation(
            "scoped command projector requires Linux x86-64 scope",
        ));
    }
    let dependencies = server.dependency_packages(program)?;
    bootstrap_command_lowering::check_links(&dependencies, &source.links)?;
    let implementation = std::str::from_utf8(&source.implementation).map_err(validation)?;
    let row = program.tables["functions"]
        .get(implementation)
        .ok_or_else(|| {
            validation("scoped command projector requires the exact local source row")
        })?;
    let function = SemanticFunction::from_row(implementation, row).map_err(validation)?;
    let text = function
        .named_text
        .as_ref()
        .ok_or_else(|| validation("scoped command projector requires canonical named source"))?;
    let signature = package.function_signature(row).map_err(validation)?;
    if llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?
        != ROW_PROJECTOR_SIGNATURE
        || llmlang_spg::target_scope(row).map_err(validation)? != native::LINUX_X86_64
        || function.provided_contract_hash.as_bytes() != source.contract
        || row["function_signature_hash"].as_str().map(str::as_bytes)
            != Some(source.signature.as_slice())
        || text.text.as_bytes() != source.canonical_body
    {
        return Err(validation(
            "scoped command projector row metadata or canonical source differs",
        ));
    }
    let calls = bootstrap_byte_emitter::row_calls(package, row, &signature)?
        .ok_or_else(|| validation("scoped command requires the exact typed row projector"))?;
    let Emitter::RowProjector {
        direct,
        renderer_links,
    } = calls.emitter
    else {
        return Err(validation(
            "scoped command requires the exact typed row projector",
        ));
    };
    if renderer_links != source.links {
        return Err(validation(
            "scoped command projector renderer links differ from the selected publications",
        ));
    }
    let local = Server::native_catalog(program)?;
    let mut exports = local.values().filter(|binding| {
        binding
            .select(native::LINUX_X86_64, &program.tables["functions"])
            .is_ok_and(|(target, pin)| target == native::LINUX_X86_64 && pin == implementation)
    });
    if exports.next().is_none() || exports.next().is_some() {
        return Err(validation(
            "scoped command projector requires one exact local native export",
        ));
    }
    let mut catalogs = server.selected_catalogs(program, &dependencies)?;
    let catalog = catalogs
        .interfaces
        .get(implementation)
        .ok_or_else(|| validation("missing scoped projector catalog"))?;
    let direct = bootstrap_row_projector::select_bindings(package, catalog, direct)?;
    if direct
        .first()
        .is_none_or(|field| field.callee_impl_hash != source.field.impl_hash)
    {
        return Err(validation(
            "scoped command and projector require the same exact field reader",
        ));
    }
    let members = publication::verification_members(
        server,
        program,
        native::LINUX_X86_64,
        &BTreeSet::from([implementation]),
    )?;
    catalogs.package_links = members.links;
    let mut pending = BTreeSet::new();
    let vectors: [ResolvedCall; 2] = native::bootstrap_vector_providers(
        package,
        row,
        calls.vectors,
        &catalogs,
        native::LINUX_X86_64,
        &mut pending,
    )?
    .try_into()
    .map_err(|_| validation("scoped projector requires two exact vector providers"))?;
    let body = bootstrap_row_projector::lower(&signature, &direct, &vectors, &renderer_links)?;
    let item = projector_item(implementation, body);
    if item.to_token_stream().to_string().as_bytes() != source.rust {
        return Err(validation(
            "scoped command projector Rust differs from the exact native lowering",
        ));
    }
    check_bounded(source, &item, &direct)?;
    Ok(())
}

fn projector_item(implementation: &str, body: syn::Block) -> syn::ItemFn {
    let symbol = native::source_symbol(implementation);
    let parameters: [syn::FnArg; 6] = [
        syn::parse_quote!(input: &[u8]),
        syn::parse_quote!(implementation: &[u8]),
        syn::parse_quote!(contract: &[u8]),
        syn::parse_quote!(signature: &[u8]),
        syn::parse_quote!(source_mode: u8),
        syn::parse_quote!(links: &[u8]),
    ];
    syn::parse_quote!(pub fn #symbol(#(#parameters),*) -> core::result::Result<Vec<u8>, LlmlangError> #body)
}

/// Derive compact output from the selected ordinary Rust item, without byte-offset cuts.
pub(super) fn bounded_item(
    item: &syn::ItemFn,
    launcher: &syn::Ident,
    renderer: &syn::Ident,
) -> Result<syn::ItemFn> {
    use syn::{BinOp, Expr, ExprIf, FnArg, Pat, Stmt};
    let reject = || {
        validation(
            "scoped bounded projector requires adjacent exact launcher and renderer branches",
        )
    };
    let Some(FnArg::Typed(mode)) = item.sig.inputs.iter().nth(4) else {
        return Err(reject());
    };
    if !matches!(mode.pat.as_ref(), Pat::Ident(pat) if pat.ident == "source_mode" && pat.by_ref.is_none()
            && pat.mutability.is_none() && pat.subpat.is_none())
        || !matches!(mode.ty.as_ref(), syn::Type::Path(path) if path.qself.is_none() && path.path.is_ident("u8"))
        || launcher == renderer
    {
        return Err(reject());
    }
    let exact_mode = |branch: &ExprIf, value| {
        matches!(branch.cond.as_ref(), Expr::Binary(binary)
            if matches!(binary.op, BinOp::Eq(_))
                && matches!(binary.left.as_ref(), Expr::Path(path) if path.qself.is_none() && path.path.is_ident("source_mode"))
                && matches!(binary.right.as_ref(), Expr::Lit(syn::ExprLit {lit: syn::Lit::Int(literal), ..})
                    if literal.suffix().is_empty() && literal.base10_parse::<u8>().ok() == Some(value)))
    };
    let branch_provider = |branch: &ExprIf, symbol: &syn::Ident| {
        let expected: syn::Stmt = syn::parse_quote!(return #symbol(body););
        branch.else_branch.is_none()
            && branch.then_branch.stmts.last().is_some_and(|statement| {
                statement.to_token_stream().to_string() == expected.to_token_stream().to_string()
            })
    };
    let mut four = None;
    let mut three = None;
    for (position, statement) in item.block.stmts.iter().enumerate() {
        let Stmt::Expr(Expr::If(branch), None) = statement else {
            continue;
        };
        if exact_mode(branch, 4) {
            if four.replace(position).is_some() || !branch_provider(branch, launcher) {
                return Err(reject());
            }
        } else if exact_mode(branch, 3)
            && (three.replace(position).is_some() || !branch_provider(branch, renderer))
        {
            return Err(reject());
        }
    }
    let (Some(four), Some(three)) = (four, three) else {
        return Err(reject());
    };
    if four + 1 != three {
        return Err(reject());
    }
    let mut compact = item.clone();
    compact.block.stmts.remove(four);
    compact.block.stmts.insert(
        0,
        syn::parse_quote! {
            if source_mode > 3 { return Ok(Vec::new()); }
        },
    );

    struct LauncherReference<'a> {
        symbol: &'a syn::Ident,
        found: bool,
    }
    impl syn::visit_mut::VisitMut for LauncherReference<'_> {
        fn visit_expr_path_mut(&mut self, expression: &mut syn::ExprPath) {
            if expression
                .path
                .segments
                .last()
                .is_some_and(|path| path.ident == *self.symbol)
            {
                self.found = true;
            }
            syn::visit_mut::visit_expr_path_mut(self, expression);
        }
    }
    let mut reference = LauncherReference {
        symbol: launcher,
        found: false,
    };
    syn::visit_mut::VisitMut::visit_block_mut(&mut reference, &mut compact.block);
    if reference.found {
        return Err(reject());
    }
    Ok(compact)
}

fn check_bounded(
    source: &ScopedProjector,
    item: &syn::ItemFn,
    direct: &[ResolvedCall],
) -> Result<()> {
    let Some(expected) = &source.bounded_rust else {
        return Ok(());
    };
    let [_, launcher, renderer, ..] = direct else {
        return Err(validation(
            "missing exact scoped bounded projector providers",
        ));
    };
    let [launcher, renderer] =
        [launcher, renderer].map(|call| native::source_symbol(&call.callee_impl_hash));
    if bounded_item(item, &launcher, &renderer)?
        .to_token_stream()
        .to_string()
        .as_bytes()
        != expected.as_slice()
    {
        return Err(validation(
            "scoped bounded projector Rust differs from the exact native projection",
        ));
    }
    Ok(())
}

/// Require the actual selected native output to carry each authenticated projector item.
pub(super) fn check_output(package: &Package, output: &native::Output) -> Result<()> {
    let mut scoped = Vec::new();
    for caller in output.calls.keys() {
        let row = &package.tables["functions"][caller];
        if row["named_text"].is_null() {
            continue;
        }
        let signature = package.function_signature(row).map_err(validation)?;
        if llmlang_spg::function_signature_text(&signature.typed).map_err(validation)? != SIGNATURE
        {
            continue;
        }
        let function = SemanticFunction::from_row(caller, row).map_err(validation)?;
        let Some(text) = function.named_text else {
            continue;
        };
        if let Some(source) = text.scoped_command_projector().map_err(validation)? {
            scoped.push(source);
        }
    }
    if scoped.is_empty() {
        return Ok(());
    }
    let compiled = syn::parse_file(&output.source).map_err(validation)?;
    for source in scoped {
        let implementation = std::str::from_utf8(&source.implementation).map_err(validation)?;
        let symbol = native::source_symbol(implementation);
        let mut matches = Vec::new();
        collect_items(&compiled.items, &symbol, &mut matches);
        let [item] = matches.as_slice() else {
            return Err(validation(
                "scoped command requires one projector item in the selected Rust output",
            ));
        };
        if item.to_token_stream().to_string().as_bytes() != source.rust {
            return Err(validation(
                "scoped command projector Rust differs from the selected target output",
            ));
        }
        if source.bounded_rust.is_some() {
            let row = package.tables["functions"]
                .get(implementation)
                .ok_or_else(|| validation("missing selected scoped bounded projector row"))?;
            let signature = package.function_signature(row).map_err(validation)?;
            let Some(bootstrap_byte_emitter::Calls {
                emitter: Emitter::RowProjector { direct, .. },
                ..
            }) = bootstrap_byte_emitter::row_calls(package, row, &signature)?
            else {
                return Err(validation(
                    "scoped bounded output requires the exact selected projector row",
                ));
            };
            let selected = output.calls.get(implementation).ok_or_else(|| {
                validation("missing selected scoped bounded projector obligations")
            })?;
            let [_, launcher, renderer, ..] = direct.as_slice() else {
                return Err(validation(
                    "missing exact scoped bounded projector providers",
                ));
            };
            if [launcher, renderer].into_iter().any(|expected| {
                !selected.iter().any(|actual| {
                    actual.callee_impl_hash == expected.callee_impl_hash
                        && actual.required_contract_hash == expected.required_contract_hash
                })
            }) {
                return Err(validation(
                    "scoped bounded projector providers differ from the selected obligations",
                ));
            }
            check_bounded(&source, item, &direct)?;
        }
    }
    Ok(())
}

fn collect_items<'a>(
    items: &'a [syn::Item],
    symbol: &syn::Ident,
    matches: &mut Vec<&'a syn::ItemFn>,
) {
    for item in items {
        match item {
            syn::Item::Fn(function) if function.sig.ident == *symbol => matches.push(function),
            syn::Item::Mod(module) => {
                if let Some((_, items)) = &module.content {
                    collect_items(items, symbol, matches);
                }
            }
            _ => {}
        }
    }
}

/// Lower the checked command branch and preserve the legacy fallback.
pub(super) fn lower(
    source: &ScopedProjector,
    [fallback, field]: &[ResolvedCall; 2],
    clone: &ResolvedCall,
) -> syn::Block {
    let [fallback, field, clone] =
        [fallback, field, clone].map(|call| native::source_symbol(&call.callee_impl_hash));
    let scan = bootstrap_row_projector::scan_fields(&field, &clone);
    let exact = |bytes: &[u8]| syn::LitByteStr::new(bytes, proc_macro2::Span::call_site());
    let implementation_key = exact(&source.implementation);
    let provided = exact(&source.contract);
    let signature_hash = exact(&source.signature);
    let link_pair = exact(&source.links);
    let source_prototype = exact(ROW_PROJECTOR_SIGNATURE.as_bytes());
    let source_body = exact(&source.canonical_body);
    let rust = exact(&source.rust);
    let compact_refusal = source.bounded_rust.is_none().then(|| {
        quote! {
            if !full { return Ok(#clone::<u8>(b"")); }
        }
    });
    let emit = if let Some(bounded) = &source.bounded_rust {
        let bounded = exact(bounded);
        quote! {
            if full { return Ok(#clone::<u8>(#rust)); }
            Ok(#clone::<u8>(#bounded))
        }
    } else {
        quote!(Ok(#clone::<u8>(#rust)))
    };
    syn::parse_quote!({
        if implementation != #implementation_key {
            return #fallback(input, implementation, contract, signature, links, full);
        }
        #compact_refusal
        let source_mode = 4_u8;
        #scan
        if contract != #provided || signature != #signature_hash || links != #link_pair
            || source_signature != #source_prototype || body != #source_body
        {
            return Ok(#clone::<u8>(b""));
        }
        #emit
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use syn::parse_quote;

    #[test]
    fn bounded_item_requires_adjacent_exact_mode_branches_and_providers() -> Result<()> {
        let launcher = parse_quote!(launch);
        let renderer = parse_quote!(render);
        let mut item = projector_item(
            &"a".repeat(64),
            parse_quote!({
                let body = input;
                let platform_ok = if source_mode == 4 {
                    !body.is_empty()
                } else {
                    true
                };
                if source_mode == 4 {
                    if !platform_ok {
                        return Ok(Vec::new());
                    }
                    return launch(body);
                }
                if source_mode == 3 {
                    return render(body);
                }
                Ok(Vec::new())
            }),
        );
        let original = item.clone();
        let bounded = bounded_item(&item, &launcher, &renderer)?;
        let expected = projector_item(
            &"a".repeat(64),
            parse_quote!({
                if source_mode > 3 {
                    return Ok(Vec::new());
                }
                let body = input;
                let platform_ok = if source_mode == 4 {
                    !body.is_empty()
                } else {
                    true
                };
                if source_mode == 3 {
                    return render(body);
                }
                Ok(Vec::new())
            }),
        );
        assert_eq!(
            bounded.to_token_stream().to_string(),
            expected.to_token_stream().to_string()
        );

        item.block.stmts.swap(2, 3);
        assert!(bounded_item(&item, &launcher, &renderer).is_err());
        item = original.clone();
        item.block.stmts.insert(2, item.block.stmts[2].clone());
        assert!(bounded_item(&item, &launcher, &renderer).is_err());
        item = original.clone();
        item.block.stmts[2] = parse_quote!(if source_mode == 2 {
            return launch(body);
        });
        assert!(bounded_item(&item, &launcher, &renderer).is_err());
        item = original.clone();
        item.block.stmts[2] = parse_quote!(if source_mode == 4 {
            return other(body);
        });
        assert!(bounded_item(&item, &launcher, &renderer).is_err());
        item = original;
        item.block
            .stmts
            .insert(2, parse_quote!(let unremoved = launch;));
        assert!(bounded_item(&item, &launcher, &renderer).is_err());
        Ok(())
    }
}
