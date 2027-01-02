//! Replay the four selected provider bodies in the generated Rust item set.

use super::checked_provider_facts;
use crate::{hash, native, validation, Package, Result};
use quote::ToTokens;
use serde_json::json;
use syn::{parse_quote, Block, File, FnArg, Ident, Item, ItemFn, Pat, Type};

pub(super) fn one_item<'a>(file: &'a syn::File, name: &Ident) -> Result<&'a ItemFn> {
    fn collect<'a>(items: &'a [Item], name: &Ident, found: &mut Vec<&'a ItemFn>) {
        for item in items {
            match item {
                Item::Fn(function) if function.sig.ident == *name => found.push(function),
                Item::Mod(module) => {
                    if let Some((_, members)) = &module.content {
                        collect(members, name, found);
                    }
                }
                _ => {}
            }
        }
    }
    let mut found = Vec::new();
    collect(&file.items, name, &mut found);
    let [item] = found.as_slice() else {
        return Err(validation(
            "expected exactly one selected native validator comparison item",
        ));
    };
    Ok(item)
}

/// Assert the production wrappers really expose a checked Result at each retained prototype.
pub(super) fn check_provider_abi(file: &syn::File, symbols: &[Ident; 4]) -> Result<()> {
    let aliases: Vec<_> = file
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Type(alias) if alias.ident == "I32" => Some(alias),
            _ => None,
        })
        .collect();
    let [alias] = aliases.as_slice() else {
        return Err(validation("selected helpers require one native I32 alias"));
    };
    let primitive_i32: Item = parse_quote!(
        type I32 = i32;
    );
    if alias.to_token_stream().to_string() != primitive_i32.to_token_stream().to_string() {
        return Err(validation(
            "selected helpers require I32 to be exactly Rust i32",
        ));
    }
    let i32_type: Type = parse_quote!(I32);
    let shared: Type = parse_quote!(&[u8]);
    let parameters = [
        vec![i32_type.clone(); 2],
        vec![shared.clone(), i32_type.clone()],
        vec![i32_type.clone()],
        vec![shared, i32_type],
    ];
    let output: syn::ReturnType = parse_quote!(-> core::result::Result<I32, LlmlangError>);
    for (symbol, expected) in symbols.iter().zip(parameters) {
        let item = one_item(file, symbol)?;
        let actual = item
            .sig
            .inputs
            .iter()
            .map(|parameter| match parameter {
                syn::FnArg::Typed(parameter) if parameter.attrs.is_empty() => {
                    Ok(parameter.ty.to_token_stream().to_string())
                }
                _ => Err(validation("unexpected validator helper receiver")),
            })
            .collect::<Result<Vec<_>>>()?;
        if !item.attrs.is_empty()
            || item.sig.constness.is_some()
            || item.sig.unsafety.is_some()
            || item.sig.abi.is_some()
            || item.sig.asyncness.is_some()
            || !item.sig.generics.params.is_empty()
            || item.sig.generics.where_clause.is_some()
            || item.sig.variadic.is_some()
            || !actual
                .into_iter()
                .eq(expected.iter().map(|ty| ty.to_token_stream().to_string()))
            || item.sig.output.to_token_stream().to_string() != output.to_token_stream().to_string()
        {
            return Err(validation(format!("selected validator helper checked ABI differs: got `{}`, expected ordered types `({}) {}`",
                item.sig.to_token_stream(), expected.iter().map(|ty| ty.to_token_stream().to_string()).collect::<Vec<_>>().join(", "), output.to_token_stream())));
        }
    }
    Ok(())
}

fn parameter(item: &ItemFn, index: usize) -> Result<Ident> {
    let Some(FnArg::Typed(argument)) = item.sig.inputs.iter().nth(index) else {
        return Err(validation("missing validator provider parameter"));
    };
    let Pat::Ident(name) = argument.pat.as_ref() else {
        return Err(validation("validator provider parameter is not a binding"));
    };
    if !name.attrs.is_empty()
        || name.by_ref.is_some()
        || name.mutability.is_some()
        || name.subpat.is_some()
    {
        return Err(validation(
            "validator provider parameter changed its binding role",
        ));
    }
    Ok(name.ident.clone())
}

/// Independently specify the emitted control and checked operations from
/// the source relations. Equality is scoped to these four generated bodies.
fn expected_body(position: usize, item: &ItemFn, symbols: &[Ident; 4]) -> Result<Block> {
    let first = parameter(item, 0)?;
    let stride = &symbols[2];
    let read = &symbols[3];
    let body = match position {
        0 => {
            let second = parameter(item, 1)?;
            parse_quote!({
                if (#second) < (#first) { return Ok(0i32); } else {}
                return Ok(1i32);
            })
        }
        1 => {
            let second = parameter(item, 1)?;
            parse_quote!({
                let (__input, __count) = (#first, #second);
                if __count < 1_i32 || __count > 256_i32 { return Ok(0_i32); }
                let mut __index = 0_i32;
                let mut __end = 4_i32;
                while __index < __count {
                    let __offset = match #stride(__index) {
                        Ok(__value) => __value,
                        Err(_) => return Ok(0_i32),
                    };
                    if __offset < 0_i32 || __offset > 1279_i32 { return Ok(0_i32); }
                    let __last = __offset.checked_add(4_i32).ok_or(LlmlangError::ArithmeticOverflow)?;
                    if #read(__input, __last)? < 0_i32 { return Ok(0_i32); }
                    __end = __last.checked_add(1_i32).ok_or(LlmlangError::ArithmeticOverflow)?;
                    __index = __index.checked_add(1_i32).ok_or(LlmlangError::ArithmeticOverflow)?;
                }
                if #read(__input, __end)? >= 0_i32 { return Ok(0_i32); }
                Ok(1_i32)
            })
        }
        2 => parse_quote!({
            if (#first) < (0i32) { return Ok(-1i32); } else {}
            if (255i32) < (#first) { return Ok(-1i32); } else {}
            return Ok((4i32).checked_add((#first).checked_mul(5i32).ok_or(LlmlangError::ArithmeticOverflow)?)
                .ok_or(LlmlangError::ArithmeticOverflow)?);
        }),
        _ => unreachable!("four exact validator providers"),
    };
    Ok(body)
}

fn compare(file: &File, symbols: &[Ident; 4], reader: &llmlang_spg::canonical_ast::ScalarBody) -> Result<[String; 4]> {
    check_provider_abi(file, symbols)?;
    let mut checked = Vec::new();
    for (position, symbol) in symbols.iter().enumerate() {
        let item = one_item(file, symbol)?;
        let matches = if position == 3 {
            let inputs = [parameter(item, 0)?, parameter(item, 1)?];
            super::ordinary_rust::scalar_block(reader, &inputs, &item.block).is_ok()
        } else {
            item.block.to_token_stream().to_string()
                == expected_body(position, item, symbols)?.to_token_stream().to_string()
        };
        if !matches {
            return Err(validation(format!(
                "selected validator provider {position} changes its checked native body"
            )));
        }
        checked.push(item.to_token_stream().to_string());
    }
    Ok(checked.try_into().expect("four selected provider items"))
}

#[cfg(test)]
pub(super) fn reject_mutations(file: &File, symbols: &[Ident; 4], reader: &llmlang_spg::canonical_ast::ScalarBody) -> Result<()> {
    let baseline = file.to_token_stream().to_string();
    for (position, (from, to)) in [
        ("0i32", "2i32"),
        ("1279_i32", "1280_i32"),
        ("checked_mul (5i32)", "checked_mul (6i32)"),
        (">=", ">"),
    ]
    .into_iter()
    .enumerate()
    {
        let item = one_item(file, &symbols[position])?
            .to_token_stream()
            .to_string();
        let changed = item.replacen(from, to, 1);
        assert_ne!(item, changed);
        let wire = baseline.replacen(&item, &changed, 1);
        assert_ne!(baseline, wire);
        let changed = syn::parse_file(&wire).map_err(validation)?;
        let error =
            compare(&changed, symbols, reader).expect_err("changed provider must fail body correspondence");
        assert!(error
            .message
            .contains(&format!("provider {position} changes")));
    }
    let layout = one_item(file, &symbols[1])?.to_token_stream().to_string();
    let changed_layout = layout.replacen(&symbols[3].to_string(), &symbols[2].to_string(), 1);
    assert_ne!(layout, changed_layout);
    let changed =
        syn::parse_file(&baseline.replacen(&layout, &changed_layout, 1)).map_err(validation)?;
    assert!(compare(&changed, symbols, reader).is_err());
    Ok(())
}

/// Bind the independent body checks to the exact package rows and the Rust
/// compilation input. Validation of a compiled artifact remains separate.
pub(super) fn check(
    file: &File,
    source: &str,
    symbols: &[Ident; 4],
    package: &Package,
    providers: &[crate::obligations::ResolvedCall; 4],
) -> Result<String> {
    if !symbols
        .iter()
        .zip(providers)
        .all(|(symbol, provider)| *symbol == native::source_symbol(&provider.callee_impl_hash))
    {
        return Err(validation(
            "validator provider symbol does not match its resolved implementation",
        ));
    }
    let row = &package.tables["functions"][&providers[3].callee_impl_hash];
    let reader = crate::unified_source::decode_row(package, row)?.body;
    let items = compare(file, symbols, &reader)?;
    let facts = checked_provider_facts(package, providers)?;
    let rows = providers
        .iter()
        .map(|provider| {
            let row = &package.tables["functions"][&provider.callee_impl_hash];
            json!({
                "implementation_hash": provider.callee_impl_hash,
                "body_hash": row["body_hash"],
                "function_signature_hash": row["function_signature_hash"],
                "required_contract_hash": provider.required_contract_hash,
            })
        })
        .collect::<Vec<_>>();
    hash(&(
        "llmlang-ordinary-validator-linked-provider-rust/v1",
        native::LINUX_X86_64,
        &package.manifest.language_version,
        &package.manifest.language_component_registry_digest,
        rows,
        facts,
        hash(&source)?,
        items,
    ))
}
