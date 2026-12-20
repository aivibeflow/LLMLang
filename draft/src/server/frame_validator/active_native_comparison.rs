//! Test-only comparison in the native context of the active validator's exact providers.

#[path = "ordinary_body_comparison.rs"]
pub(crate) mod ordinary_body_comparison;
#[path = "provider_native_correspondence.rs"]
mod provider_native_correspondence;

use super::{resolve_providers, Result};
use crate::{
    callable_source::project_named_byte_body, hash, native, obligations::ResolvedCall, validation,
    Package,
};
use llmlang_spg::{
    canonical_ast::{frame_validator::checked_calls, DirectCall, BOOTSTRAP_LENGTH_CONTRACT},
    FunctionSignature,
};
use quote::ToTokens;
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    process::Command,
    sync::Arc,
};
use syn::{
    parse_quote, visit_mut::VisitMut, Block, Expr, ExprCall, ExprTry, Ident, Item, ItemFn, Stmt,
    Type,
};

const PLACEHOLDERS: [&str; 4] = ["capacity", "layout", "stride", "signed_read"];

fn one_item<'a>(file: &'a syn::File, name: &Ident) -> Result<&'a ItemFn> {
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

/// Lower the selected same-owner provider rows through the ordinary backend.
fn lower_providers(package: &Package, providers: &[ResolvedCall; 4]) -> Result<native::Output> {
    let roots = PLACEHOLDERS
        .iter()
        .zip(providers)
        .map(|(name, call)| {
            (
                format!("validator_helpers.{name}"),
                call.callee_impl_hash.clone(),
            )
        })
        .collect::<BTreeMap<_, _>>();
    let catalog = Arc::new(native::Catalog::new());
    let bindings = native::CallBindings {
        interfaces: providers
            .iter()
            .map(|call| (call.callee_impl_hash.clone(), catalog.clone()))
            .collect(),
        ..Default::default()
    };
    let output = native::lower(
        "validator_helpers",
        package,
        &roots,
        &bindings,
        &BTreeMap::new(),
        native::LINUX_X86_64,
        None,
        None,
        None,
    )?;
    for (label, implementation) in &roots {
        if output.exports[label].as_str()
            != Some(native::source_symbol(implementation).to_string().as_str())
        {
            return Err(validation(
                "ordinary helper lowering selected a different export",
            ));
        }
    }
    let expected = BTreeMap::from([
        (providers[0].callee_impl_hash.clone(), BTreeSet::new()),
        (
            providers[1].callee_impl_hash.clone(),
            BTreeSet::from([providers[2].clone(), providers[3].clone()]),
        ),
        (providers[2].callee_impl_hash.clone(), BTreeSet::new()),
        (providers[3].callee_impl_hash.clone(), BTreeSet::new()),
    ]);
    if output.calls != expected || output.executable || !output.native_resolutions.is_empty()
        || !output.imports.is_empty() || output.local_tasks || output.stackful || output.requires_state_verification
    {
        return Err(validation(
            "selected validator helper obligations or native context changed",
        ));
    }
    Ok(output)
}

/// Assert the production wrappers really expose a checked Result at each retained prototype.
fn check_provider_abi(file: &syn::File, symbols: &[Ident; 4]) -> Result<()> {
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
    let primitive_i32: Type = parse_quote!(i32);
    if alias.ty.to_token_stream().to_string() != primitive_i32.to_token_stream().to_string() {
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
                syn::FnArg::Typed(parameter) => Ok(parameter.ty.to_token_stream().to_string()),
                _ => Err(validation("unexpected validator helper receiver")),
            })
            .collect::<Result<Vec<_>>>()?;
        if item.sig.unsafety.is_some()
            || item.sig.abi.is_some()
            || item.sig.asyncness.is_some()
            || !item.sig.generics.params.is_empty()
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

struct Relink<'a>(&'a [Ident; 4]);
impl VisitMut for Relink<'_> {
    fn visit_expr_call_mut(&mut self, call: &mut ExprCall) {
        if let Expr::Path(path) = call.func.as_ref() {
            if let Some(index) = PLACEHOLDERS
                .iter()
                .position(|name| path.path.is_ident(name))
            {
                let symbol = &self.0[index];
                call.func = Box::new(parse_quote!(#symbol));
            }
        }
        syn::visit_mut::visit_expr_call_mut(self, call);
    }
}

/// Reconnect only helper names in the separate typed native comparison emitter.
fn candidate_item(generated: &str, name: &Ident, symbols: &[Ident; 4]) -> Result<ItemFn> {
    let mut item: ItemFn = syn::parse_str(generated).map_err(validation)?;
    let expected: syn::Signature =
        parse_quote!(fn validate_candidate(b0: &[u8], b1: u8) -> Result<bool, LlmlangError>);
    if item.sig.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(
            "typed validator comparison has an unexpected ABI",
        ));
    }
    item.sig.ident = name.clone();
    item.sig.output = parse_quote!(-> core::result::Result<bool, LlmlangError>);
    Relink(symbols).visit_item_fn_mut(&mut item);
    Ok(item)
}

/// Translate the stored source independently, retaining its original names and control flow.
fn source_reference(
    source: &str,
    name: &Ident,
    sites: &[DirectCall; 5],
    symbols: &[Ident; 4],
) -> Result<ItemFn> {
    struct Reference<'a> {
        sites: &'a [DirectCall; 5],
        symbols: &'a [Ident; 4],
        seen: usize,
        bad: bool,
    }
    impl VisitMut for Reference<'_> {
        fn visit_expr_mut(&mut self, expression: &mut Expr) {
            syn::visit_mut::visit_expr_mut(self, expression);
            match expression {
                Expr::Call(call) if matches!(call.func.as_ref(), Expr::Path(path) if path.path.is_ident("call")) =>
                {
                    let literal = |index| match call.args.iter().nth(index) {
                        Some(Expr::Lit(syn::ExprLit {
                            lit: syn::Lit::Str(value),
                            ..
                        })) => Some(value.value()),
                        _ => None,
                    };
                    let position = self.seen;
                    self.seen += 1;
                    let Some(site) = self.sites.get(position) else {
                        self.bad = true;
                        return;
                    };
                    if literal(0).as_deref() != Some(site.impl_hash.as_str())
                        || literal(1).as_deref() != Some(site.required_contract_hash.as_str())
                    {
                        self.bad = true;
                        return;
                    }
                    let symbol = &self.symbols[[0, 0, 1, 2, 3][position]];
                    let arguments = call.args.iter().skip(2);
                    *expression = if matches!(position, 2 | 4) {
                        parse_quote!((#symbol(#(#arguments),*)?))
                    } else {
                        parse_quote!(#symbol(#(#arguments),*))
                    };
                }
                Expr::Call(call) if matches!(call.func.as_ref(), Expr::Path(path) if native::call_spelling(&path.path) == "slice::len") =>
                {
                    let args = &call.args;
                    *expression = parse_quote!((#args).len());
                }
                Expr::Return(returned) => {
                    if let Some(value) = &mut returned.expr {
                        let original = value.as_ref();
                        **value = parse_quote!(Ok(#original));
                    } else {
                        self.bad = true;
                    }
                }
                _ => {}
            }
        }
    }
    let mut body: Block = syn::parse_str(source).map_err(validation)?;
    let mut visitor = Reference {
        sites,
        symbols,
        seen: 0,
        bad: false,
    };
    visitor.visit_block_mut(&mut body);
    if visitor.bad || visitor.seen != sites.len() {
        return Err(validation("reference validator lost an exact source call"));
    }
    let Some(Stmt::Expr(value, None)) = body.stmts.last_mut() else {
        return Err(validation("missing final validator predicate"));
    };
    let original = &*value;
    *value = parse_quote!(Ok(#original));
    Ok(
        parse_quote!(fn #name(input: &[u8], callee_arity: u8) -> core::result::Result<bool, LlmlangError> #body),
    )
}

/// Recover call order, arity, and propagation without relying on the relinker.
fn check_calls(item: &ItemFn, symbols: &[Ident; 4]) -> Result<()> {
    check_calls_with_propagation(item, symbols, [false, false, true, false, true])
}

fn check_calls_with_propagation(
    item: &ItemFn,
    symbols: &[Ident; 4],
    propagation: [bool; 5],
) -> Result<()> {
    struct Calls<'a> {
        symbols: &'a [Ident; 4],
        calls: Vec<(usize, usize, bool)>,
        unresolved: bool,
    }
    impl Calls<'_> {
        fn observe(&mut self, call: &ExprCall, propagated: bool) {
            let Expr::Path(path) = call.func.as_ref() else {
                return;
            };
            if let Some(position) = self
                .symbols
                .iter()
                .position(|name| path.path.is_ident(name))
            {
                self.calls.push((position, call.args.len(), propagated));
            } else if path.path.is_ident("call")
                || path.path.get_ident().is_some_and(|name| {
                    let name = name.to_string();
                    name.starts_with("llmlang_source_") || PLACEHOLDERS.contains(&name.as_str())
                })
            {
                self.unresolved = true;
            }
        }
    }
    impl VisitMut for Calls<'_> {
        fn visit_expr_try_mut(&mut self, expression: &mut ExprTry) {
            if let Expr::Call(call) = expression.expr.as_mut() {
                self.observe(call, true);
                syn::visit_mut::visit_expr_call_mut(self, call);
            } else {
                syn::visit_mut::visit_expr_try_mut(self, expression);
            }
        }

        fn visit_expr_call_mut(&mut self, call: &mut ExprCall) {
            self.observe(call, false);
            syn::visit_mut::visit_expr_call_mut(self, call);
        }
    }
    let mut calls = Calls {
        symbols,
        calls: Vec::new(),
        unresolved: false,
    };
    calls.visit_item_fn_mut(&mut item.clone());
    let expected = [(0, 2), (0, 2), (1, 2), (2, 1), (3, 2)]
        .into_iter()
        .zip(propagation)
        .map(|((position, arity), propagated)| (position, arity, propagated));
    if calls.unresolved || !calls.calls.into_iter().eq(expected) {
        return Err(validation(
            "native validator comparison changed ordered helper calls or checked outcomes",
        ));
    }
    Ok(())
}

fn check_item(file: &syn::File, expected: &ItemFn) -> Result<()> {
    if one_item(file, &expected.sig.ident)?
        .to_token_stream()
        .to_string()
        != expected.to_token_stream().to_string()
    {
        return Err(validation(
            "complete validator native candidate item differs",
        ));
    }
    Ok(())
}

/// Compare both native items through the actual checked providers in the same translation unit.
pub(crate) fn check_controls(
    source: &str,
    signature: &FunctionSignature,
    package: &Package,
    generated: &str,
    cases: &[(Vec<u8>, u8, bool)],
) -> Result<()> {
    let syntax: Block = syn::parse_str(source).map_err(validation)?;
    let body = project_named_byte_body(package, signature.clone(), &syntax)?;
    let sites = checked_calls(&body).map_err(validation)?;
    let providers = resolve_providers(package, BOOTSTRAP_LENGTH_CONTRACT, &sites)?;
    let mut output = lower_providers(package, &providers)?;
    let symbols = providers
        .each_ref()
        .map(|call| native::source_symbol(&call.callee_impl_hash));
    let selected_source_hash =
        hash(&("llmlang-validator-native-helper-source/v1", &output.source))?;
    let candidate_name = parse_quote!(check_active_validator_candidate);
    let reference_name = parse_quote!(check_active_validator_reference);
    let candidate = candidate_item(generated, &candidate_name, &symbols)?;
    let reference = source_reference(source, &reference_name, &sites, &symbols)?;
    output
        .source
        .push_str("\ntype U8 = u8;\ntype USize = usize;\n");
    writeln!(
        output.source,
        "{}\n{}",
        candidate.to_token_stream(),
        reference.to_token_stream()
    )
    .unwrap();
    let translation = syn::parse_file(&output.source).map_err(validation)?;
    check_provider_abi(&translation, &symbols)?;
    for item in [&candidate, &reference] {
        check_item(&translation, item)?;
        check_calls(one_item(&translation, &item.sig.ident)?, &symbols)?;
    }

    let mut swapped = symbols.clone();
    swapped.swap(1, 3);
    let changed_calls = candidate_item(generated, &candidate_name, &swapped)?;
    assert!(check_calls(&changed_calls, &symbols).is_err());
    let mut changed_body = candidate.clone();
    changed_body
        .block
        .stmts
        .push(parse_quote!(return Ok(false);));
    assert!(check_item(&translation, &changed_body).is_err());
    let mut stale_provider = package.clone();
    stale_provider
        .tables
        .get_mut("functions")
        .unwrap()
        .get_mut(&providers[0].callee_impl_hash)
        .unwrap()["body_hash"] = serde_json::json!("ff".repeat(32));
    assert!(resolve_providers(&stale_provider, BOOTSTRAP_LENGTH_CONTRACT, &sites).is_err());
    let native_sites: Vec<_> = providers
        .iter()
        .map(|provider| {
            let row = &package.tables["functions"][&provider.callee_impl_hash];
            (
                &provider.callee_impl_hash,
                &provider.required_contract_hash,
                &row["body_hash"],
                &row["function_signature_hash"],
            )
        })
        .collect();
    let query = hash(&(
        "llmlang-active-validator-native-comparison/v1",
        native::LINUX_X86_64,
        body.body_hash().map_err(validation)?,
        source,
        &sites,
        native_sites,
        &output.calls,
        selected_source_hash,
        candidate.to_token_stream().to_string(),
        reference.to_token_stream().to_string(),
    ))?;

    // Keep cross-host checks structural. The executable fixture uses the exact Linux target flags.
    if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        output.source.push_str("\nfn main() {\n");
        for (bytes, arity, accepted) in cases {
            writeln!(output.source, "assert_eq!({candidate_name}(&{bytes:?}, {arity}), Ok({accepted}));\nassert_eq!({reference_name}(&{bytes:?}, {arity}), Ok({accepted}));").unwrap();
        }
        output.source.push_str("}\n");
        output.executable = true;
        let directory = tempfile::tempdir()?;
        for optimized in [false, true] {
            let executable = directory
                .path()
                .join(format!("checked-validator-{optimized}"));
            native::compile(
                &output,
                &executable,
                native::LINUX_X86_64,
                false,
                optimized,
                None,
            )?;
            let run = Command::new(executable).output()?;
            if !run.status.success() {
                return Err(validation(format!(
                    "active validator comparison failed: {}",
                    String::from_utf8_lossy(&run.stderr)
                )));
            }
        }
    }
    println!("Exact active validator native context comparison {query}");
    Ok(())
}
