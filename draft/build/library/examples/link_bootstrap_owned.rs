//! Assemble a bootstrap Rust unit from the complete compiler-owned output and
//! the sealed dependency/runtime unit. The seed's owned definitions are
//! discarded before any new definition is installed.

use quote::{format_ident, ToTokens};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::io::{self, Write};
use syn::{parse_quote, Block, Expr, Item, ItemFn, Stmt, UseTree};

const VECTOR_RUNTIME: &str = include_str!("../../../src/server/bootstrap_vector_runtime.rs");

#[derive(Deserialize)]
struct Entry {
    rust_sha256: String,
    members: BTreeMap<String, Member>,
}
#[derive(Deserialize)]
struct Member {
    implementation: String,
    signature_text: String,
}

fn owned_tree(tree: &UseTree, owned: &BTreeSet<String>) -> Result<bool, &'static str> {
    Ok(match tree {
        UseTree::Path(path) => owned_tree(&path.tree, owned)?,
        UseTree::Name(name) => owned.contains(&name.ident.to_string()),
        UseTree::Rename(rename) => {
            if owned.contains(&rename.rename.to_string()) {
                return Err("aliased compiler-owned bootstrap symbol");
            }
            owned.contains(&rename.ident.to_string())
        }
        UseTree::Glob(_) => false,
        UseTree::Group(group) => {
            let items = group.items.iter().map(|item| owned_tree(item, owned))
                .collect::<Result<Vec<_>, _>>()?;
            if items.contains(&true) && items.contains(&false) {
                return Err("mixed bootstrap re-export cannot be removed as a unit");
            }
            items.contains(&true)
        }
    })
}

fn discard_seed(
    items: &mut Vec<Item>, owned: &BTreeSet<String>, removed: &mut BTreeSet<String>,
) -> Result<(), &'static str> {
    let mut retained = Vec::with_capacity(items.len());
    for mut item in items.drain(..) {
        match &mut item {
            Item::Fn(function) if owned.contains(&function.sig.ident.to_string()) => {
                if !removed.insert(function.sig.ident.to_string()) {
                    return Err("duplicate compiler-owned function in seed");
                }
                continue;
            }
            Item::Use(import) if owned_tree(&import.tree, owned)? => continue,
            Item::Mod(module) => {
                if let Some((_, nested)) = &mut module.content {
                    discard_seed(nested, owned, removed)?;
                }
            }
            _ => {}
        }
        retained.push(item);
    }
    *items = retained;
    Ok(())
}

fn generated_items(source: &str, owned: &BTreeSet<String>) -> Result<Vec<ItemFn>, Box<dyn Error>> {
    let emitted = syn::parse_file(source)?;
    if emitted.shebang.is_some() || !emitted.attrs.is_empty() {
        return Err("unexpected bootstrap emission header".into());
    }
    let mut found = BTreeSet::new();
    let mut functions = Vec::new();
    for item in emitted.items {
        let Item::Fn(function) = item else {
            return Err("bootstrap emission contains an item outside the selected functions".into());
        };
        let name = function.sig.ident.to_string();
        if !owned.contains(&name) || !found.insert(name) || !function.attrs.is_empty()
            || function.sig.unsafety.is_some() || function.sig.abi.is_some()
            || function.sig.generics.params.len() != 0
        {
            return Err("unexpected or duplicate bootstrap emitted function".into());
        }
        functions.push(function);
    }
    if found != *owned {
        return Err("missing compiler-owned bootstrap emission".into());
    }
    Ok(functions)
}

fn lookup_function<'a>(items: &'a [Item], name: &str) -> Result<&'a ItemFn, Box<dyn Error>> {
    fn collect<'a>(items: &'a [Item], name: &str, found: &mut Vec<&'a ItemFn>) {
        for item in items {
            match item {
                Item::Fn(function) if function.sig.ident == name => found.push(function),
                Item::Mod(module) => {
                    if let Some((_, nested)) = &module.content {
                        collect(nested, name, found);
                    }
                }
                _ => {}
            }
        }
    }
    let mut found = Vec::new();
    collect(items, name, &mut found);
    let [function] = found.as_slice() else { return Err("expected one checked hosted function".into()); };
    Ok(function)
}

fn launcher_body(function: &ItemFn) -> Option<&Block> {
    let [Stmt::Expr(Expr::MethodCall(method), None)] = function.block.stmts.as_slice() else { return None; };
    let Expr::Call(call) = method.receiver.as_ref() else { return None; };
    let Expr::Paren(paren) = call.func.as_ref() else { return None; };
    let Expr::Closure(closure) = paren.expr.as_ref() else { return None; };
    let Expr::Block(body) = closure.body.as_ref() else { return None; };
    Some(&body.block)
}

// Compare parsed Rust tokens while allowing the parser to join adjacent
// punctuation in a type such as Vec<Vec<u8>>. Literal bytes remain exact.
fn same_tokens(left: proc_macro2::TokenStream, right: proc_macro2::TokenStream) -> bool {
    use proc_macro2::TokenTree;
    let mut left = left.into_iter();
    let mut right = right.into_iter();
    loop {
        match (left.next(), right.next()) {
            (None, None) => return true,
            (Some(TokenTree::Group(a)), Some(TokenTree::Group(b)))
                if a.delimiter() == b.delimiter() && same_tokens(a.stream(), b.stream()) => {}
            (Some(TokenTree::Ident(a)), Some(TokenTree::Ident(b))) if a == b => {}
            (Some(TokenTree::Punct(a)), Some(TokenTree::Punct(b))) if a.as_char() == b.as_char() => {}
            (Some(TokenTree::Literal(a)), Some(TokenTree::Literal(b))) if a.to_string() == b.to_string() => {}
            _ => return false,
        }
    }
}

fn check_hosted(
    unit: &[Item], emitted: &[ItemFn], members: &BTreeMap<String, Member>, launcher: &str,
) -> Result<(), Box<dyn Error>> {
    for (name, member) in members {
        let entry = name == launcher;
        if !entry && member.signature_text != "() -> U8" { continue; }
        let symbol = format!("llmlang_source_{}", member.implementation);
        let actual = emitted.iter().find(|function| function.sig.ident == symbol)
            .ok_or("missing hosted bootstrap function")?;
        let reference = lookup_function(unit, if entry { "llmlang_main" } else { &symbol })?;
        let expected = if entry {
            let mut signature = reference.sig.clone();
            if signature.inputs.len() != 1 || signature.output.to_token_stream().to_string() != "-> ExitStatus" {
                return Err("unexpected seed launcher signature".into());
            }
            let Some(syn::FnArg::Typed(argument)) = signature.inputs.first_mut() else {
                return Err("missing seed launcher argument".into());
            };
            if argument.ty.to_token_stream().to_string() != "LaunchArgs" {
                return Err("unexpected seed launcher argument ABI".into());
            }
            for (name, expected) in [("LaunchArgs", quote::quote!(Vec<Vec<u8>>)), ("ExitStatus", quote::quote!(i32))] {
                let mut declarations = unit.iter().filter_map(|item| match item {
                    Item::Type(alias) if alias.ident == name => Some(alias),
                    _ => None,
                });
                if !declarations.next().is_some_and(|alias| same_tokens(alias.ty.to_token_stream(), expected))
                    || declarations.next().is_some()
                {
                    return Err("unexpected seed launcher ABI alias".into());
                }
            }
            argument.ty = Box::new(parse_quote!(Vec<Vec<u8>>));
            signature.ident = actual.sig.ident.clone();
            signature.output = parse_quote!(-> core::result::Result<i32, LlmlangError>);
            if !same_tokens(signature.to_token_stream(), actual.sig.to_token_stream()) {
                return Err("generated launcher changed the checked argument or status ABI".into());
            }
            launcher_body(reference).ok_or("missing checked launcher status closure")?
        } else {
            if !same_tokens(reference.sig.to_token_stream(), actual.sig.to_token_stream()) {
                return Err("generated File transaction changed the checked ABI".into());
            }
            &reference.block
        };
        let mut generated = actual.block.as_ref().clone();
        let Some(Stmt::Expr(Expr::Call(tail), None)) = generated.stmts.last_mut() else {
            return Err("hosted bootstrap has no checked terminal result".into());
        };
        let [Expr::Match(dispatch)] = tail.args.iter().collect::<Vec<_>>().as_slice() else {
            return Err("hosted bootstrap terminal result is not its status match".into());
        };
        let Expr::Path(constructor) = tail.func.as_ref() else {
            return Err("hosted bootstrap terminal result has an unknown constructor".into());
        };
        if !constructor.path.is_ident("Ok") {
            return Err("hosted bootstrap terminal result has an unknown constructor".into());
        }
        let mut dispatch = (*dispatch).clone();
        for arm in &mut dispatch.arms {
            let value = arm.body.as_ref();
            arm.body = Box::new(parse_quote!(Ok(#value)));
        }
        *generated.stmts.last_mut().expect("terminal match") = Stmt::Expr(Expr::Match(dispatch), None);
        if !same_tokens(generated.to_token_stream(), expected.to_token_stream()) {
            return Err(format!("generated hosted source differs from checked Rust for {name}").into());
        }
    }
    Ok(())
}

fn link(seed: &str, generated: &str, entry: Entry, launcher: &str) -> Result<String, Box<dyn Error>> {
    if format!("{:x}", Sha256::digest(seed.as_bytes())) != entry.rust_sha256 {
        return Err("bootstrap dependency/runtime input does not match the build receipt".into());
    }
    let mut selected = BTreeSet::new();
    for member in entry.members.values() {
        let pin = &member.implementation;
        if pin.len() != 64
            || !pin.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
            || !selected.insert(format!("llmlang_source_{pin}"))
        {
            return Err("invalid or duplicate compiler-owned selection".into());
        }
    }
    let implementation = &entry.members.get(launcher).ok_or("unknown bootstrap launcher selection")?.implementation;
    let replacement = format_ident!("llmlang_source_{implementation}");
    let emitted = generated_items(generated, &selected)?;

    let mut unit = syn::parse_file(seed)?;
    check_hosted(&unit.items, &emitted, &entry.members, launcher)?;
    let mut discard = selected;
    // Hosted Stage 1 spells the selected entry as llmlang_main instead.
    discard.insert("llmlang_main".into());
    let mut removed = BTreeSet::new();
    discard_seed(&mut unit.items, &discard, &mut removed)?;
    discard.remove(&replacement.to_string());
    if removed != discard {
        return Err("seed compiler-owned roster differs from the build receipt".into());
    }
    let mut errors = unit.items.iter_mut().filter_map(|item| match item {
        Item::Enum(item) if item.ident == "LlmlangError" => Some(item),
        _ => None,
    });
    let error = errors.next().ok_or("bootstrap runtime has no checked error ABI")?;
    if errors.next().is_some() {
        return Err("duplicate bootstrap checked error ABI".into());
    }
    let variants: Vec<_> = error.variants.iter().map(|variant| variant.ident.to_string()).collect();
    if variants != ["ArithmeticOverflow", "DivisionByZero", "InvalidInput"] {
        return Err("unrecognized bootstrap checked error ABI".into());
    }
    error.variants.push(parse_quote!(AllocationDenied));
    let runtime = syn::parse_file(VECTOR_RUNTIME)?;
    unit.items.extend(runtime.items);
    unit.items.extend(emitted.into_iter().map(Item::Fn));
    unit.items.push(parse_quote! {
        fn llmlang_main(args: Vec<Vec<u8>>) -> i32 { #replacement(args).unwrap_or(2) }
    });
    Ok(unit.into_token_stream().to_string())
}

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<_> = std::env::args_os().skip(1).collect();
    let [receipt, launcher, seed, generated] = arguments.as_slice() else {
        return Err("expected build receipt, selected launcher, sealed Rust unit and generated Rust".into());
    };
    let receipt = serde_json::from_reader(std::fs::File::open(receipt)?)?;
    let launcher = launcher.to_str().ok_or("invalid launcher selector")?;
    let seed = std::fs::read_to_string(seed)?;
    let generated = std::fs::read_to_string(generated)?;
    let unit = link(&seed, &generated, receipt, launcher)?;
    io::stdout().lock().write_all(unit.as_bytes())?;
    Ok(())
}
