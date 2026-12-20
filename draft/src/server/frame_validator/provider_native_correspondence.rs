//! Replay the four selected provider bodies in the generated Rust item set.

use super::{check_provider_abi, one_item, Result};
use crate::{frame_validator::checked_provider_facts, hash, native, validation, Package};
use quote::ToTokens;
use serde_json::json;
use syn::{parse_quote, Block, File, FnArg, Ident, ItemFn, Pat};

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
        3 => {
            let second = parameter(item, 1)?;
            parse_quote!({
                if #second < 0i32 { return Ok(-1i32); }
                if (#second as u64) >= #first.len() as u64 { return Ok(-1i32); }
                Ok(i32::from(#first[#second as usize]))
            })
        }
        _ => unreachable!("four exact validator providers"),
    };
    Ok(body)
}

fn compare(file: &File, symbols: &[Ident; 4]) -> Result<[String; 4]> {
    check_provider_abi(file, symbols)?;
    let mut checked = Vec::new();
    for (position, symbol) in symbols.iter().enumerate() {
        let item = one_item(file, symbol)?;
        let actual = item.block.to_token_stream().to_string();
        let expected = expected_body(position, item, symbols)?
            .to_token_stream()
            .to_string();
        if actual != expected {
            return Err(validation(format!(
                "selected validator provider {position} changes its checked native body"
            )));
        }
        checked.push(item.to_token_stream().to_string());
    }
    Ok(checked.try_into().expect("four selected provider items"))
}

fn reject_mutations(file: &File, symbols: &[Ident; 4]) -> Result<()> {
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
            compare(&changed, symbols).expect_err("changed provider must fail body correspondence");
        assert!(error
            .message
            .contains(&format!("provider {position} changes")));
    }
    let layout = one_item(file, &symbols[1])?.to_token_stream().to_string();
    let changed_layout = layout.replacen(&symbols[3].to_string(), &symbols[2].to_string(), 1);
    assert_ne!(layout, changed_layout);
    let changed =
        syn::parse_file(&baseline.replacen(&layout, &changed_layout, 1)).map_err(validation)?;
    assert!(compare(&changed, symbols).is_err());
    Ok(())
}

/// Bind the independent body checks to the exact package rows and the Rust
/// compilation input. Validation of a compiled artifact remains separate.
pub(super) fn check(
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
    let file = syn::parse_file(source).map_err(validation)?;
    let items = compare(&file, symbols)?;
    reject_mutations(&file, symbols)?;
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
