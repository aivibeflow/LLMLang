//! Check bindings and resource cleanup in assembled native Rust.
use crate::{native, validation, Result};
use quote::ToTokens;
use syn::{parse_quote, Item, ItemFn};

fn item<'a>(items: &'a [Item], name: &syn::Ident) -> Result<&'a ItemFn> {
    let mut found = items.iter().filter_map(|item| match item {
        Item::Fn(function) if function.sig.ident == *name => Some(function),
        _ => None,
    });
    let function = found
        .next()
        .ok_or_else(|| validation(format!("missing Rust binding {name}")))?;
    if found.next().is_some() || !function.attrs.is_empty() {
        return Err(validation(format!(
            "ambiguous or attributed Rust binding {name}"
        )));
    }
    Ok(function)
}

/// The ordinary record emitter moves an owner's functions into a module
/// when the same build reaches one of that owner's records. Follow only the
/// emitted unaliased root re-export, not arbitrary nested definitions.
pub(crate) fn linked_scope<'a>(file: &'a syn::File, name: &syn::Ident) -> Result<&'a [Item]> {
    let mut references = file.items.iter().filter_map(|item| match item {
        Item::Use(import) => match &import.tree {
            syn::UseTree::Path(path) if matches!(path.tree.as_ref(),
                syn::UseTree::Name(leaf) if leaf.ident == *name) => Some((import, &path.ident)),
            _ => None,
        },
        _ => None,
    });
    let Some((import, owner)) = references.next() else { return Ok(&file.items); };
    if references.next().is_some() || !import.attrs.is_empty() || import.leading_colon.is_some()
        || owner.to_string().strip_prefix("llmlang_record_owner_")
            .is_none_or(|index| index.parse::<usize>().is_err())
        || file.items.iter().any(|item| matches!(item, Item::Fn(function) if function.sig.ident == *name))
    {
        return Err(validation("ambiguous ordinary Rust record-owner reference"));
    }
    let mut modules = file.items.iter().filter_map(|item| match item {
        Item::Mod(module) if module.ident == *owner => Some(module),
        _ => None,
    });
    let module = modules.next().filter(|module| modules.next().is_none() && module.attrs.is_empty())
        .ok_or_else(|| validation("missing linked Rust record owner"))?;
    let (_, items) = module.content.as_ref().ok_or_else(|| validation("missing inline Rust record owner"))?;
    Ok(items)
}

pub(crate) fn linked_item<'a>(file: &'a syn::File, name: &syn::Ident) -> Result<&'a ItemFn> {
    let scope = linked_scope(file, name)?;
    let function = item(scope, name)?;
    if !std::ptr::eq(scope, file.items.as_slice()) {
        let reexport = file.items.iter().find_map(|item| match item {
            Item::Use(import) if matches!(&import.tree, syn::UseTree::Path(path) if matches!(
                path.tree.as_ref(), syn::UseTree::Name(leaf) if leaf.ident == *name
            )) => Some(import),
            _ => None,
        }).expect("checked owner reference");
        if reexport.vis.to_token_stream().to_string() != function.vis.to_token_stream().to_string() {
            return Err(validation("ordinary Rust record-owner re-export changed visibility"));
        }
    }
    Ok(function)
}

pub(crate) fn check_drop(file: &syn::File, cleanup: &str, pin: &str) -> Result<()> {
    let record = crate::native_record::symbol(pin);
    let release = native::source_symbol(cleanup);
    let module = quote::format_ident!("llmlang_resource_{}", pin);
    let [module] = linked_scope(file, &record)?
        .iter()
        .filter_map(|item| match item {
            Item::Mod(item) if item.ident == module && item.attrs.is_empty() => Some(item),
            _ => None,
        })
        .collect::<Vec<_>>()[..]
    else {
        return Err(validation("assembled Rust lost its emitted File module"));
    };
    let (_, items) = module
        .content
        .as_ref()
        .ok_or_else(|| validation("missing scoped File definitions"))?;
    let expected: Item = parse_quote! {
        impl core::ops::Drop for #record {
            fn drop(&mut self) { #release(self); }
        }
    };
    let drops = items.iter().filter(|item| matches!(item, Item::Impl(implementation)
        if implementation.trait_.as_ref().is_some_and(|(_, path, _)| path.segments.last().is_some_and(|name| name.ident == "Drop"))
        && matches!(implementation.self_ty.as_ref(), syn::Type::Path(path) if path.path.is_ident(&record))))
        .collect::<Vec<_>>();
    if !matches!(drops.as_slice(), [actual] if actual.to_token_stream().to_string() == expected.to_token_stream().to_string())
    {
        return Err(validation(
            "scoped File Drop differs from the exact selected cleanup",
        ));
    }
    Ok(())
}
