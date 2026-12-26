//! Assemble the exact ordinary validator through native lowering in a Linux-only test.

use super::super::{
    check_calls_with_propagation, one_item, provider_native_correspondence, resolve_providers,
};
use super::ordinary_named_replay;
use crate::{
    callable_source::validator_native_comparison::ordinary_candidate,
    frame_validator::ordinary_rust, hash, native, obligations::ResolvedCall, validation, Package,
    Result,
};
use llmlang_spg::{
    canonical_ast::{
        frame_validator::{ORDINARY_BODY_HASH, SIGNATURE},
        ordinary_validator_source, AstEnvelope, DirectCall, BOOTSTRAP_LENGTH_CONTRACT,
    },
    semantic_identity::SemanticFunction,
    FunctionSignature,
};
use quote::ToTokens;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    fs,
    process::Command,
    sync::Arc,
};
use syn::{Block, ItemFn, Stmt};

pub(crate) struct Input {
    text: String,
    sites: [DirectCall; 5],
}

/// The hook is available only to explicit in-memory comparison inputs.
/// Recheck the complete subject and its provider closure before emitting.
pub(crate) fn lower(
    package: &Package,
    row: &Value,
    input: &Input,
    target: native::Target<'_>,
) -> Result<(Block, BTreeSet<ResolvedCall>)> {
    if target != native::LINUX_X86_64 {
        return Err(validation(
            "ordinary validator comparison requires Linux x86-64",
        ));
    }
    let key = row["impl_hash"]
        .as_str()
        .ok_or_else(|| validation("missing validator implementation"))?;
    let function = SemanticFunction::from_row(key, row).map_err(validation)?;
    let signature = package.function_signature(row).map_err(validation)?;
    if (function.arch.as_str(), function.os.as_str()) != target
        || function.body_hash != ORDINARY_BODY_HASH
        || function.named_text.is_some()
        || function.provided_contract_hash != BOOTSTRAP_LENGTH_CONTRACT
        || llmlang_spg::function_signature_text(&signature.typed).map_err(validation)? != SIGNATURE
    {
        return Err(validation(
            "ordinary validator assembly changed its exact comparison subject",
        ));
    }
    let providers = resolve_providers(package, &function.provided_contract_hash, &input.sites)?;
    let syntax = syn::parse_str(&input.text).map_err(validation)?;
    let replay = ordinary_validator_source::project(&signature, &syntax, |reference| {
        ordinary_named_replay::resolve(package, &providers, reference)
    })
    .map_err(validation)?;
    if serde_json::to_value(&replay)? != function.canonical_body {
        return Err(validation(
            "ordinary validator named replay disagrees with assembly input",
        ));
    }
    let symbols = providers
        .each_ref()
        .map(|provider| native::source_symbol(&provider.callee_impl_hash));
    let symbol = native::source_symbol(key);
    let item = ordinary_candidate(&replay.body, &symbol, &symbols)?;
    ordinary_rust::check(&replay.body, &symbol, &item)?;
    check_calls_with_propagation(&item, &symbols, [true; 5])?;
    Ok((*item.block, providers.into_iter().collect()))
}

fn check_item_controls(
    item: &ItemFn,
    body: &llmlang_spg::canonical_ast::ScalarBody,
    symbols: &[syn::Ident; 4],
) -> Result<()> {
    let source = item.to_token_stream().to_string();
    let capacity = symbols[0].to_string();
    let mut removed_propagation = item.clone();
    struct RemovePropagation<'a>(&'a syn::Ident, bool);
    impl syn::visit_mut::VisitMut for RemovePropagation<'_> {
        fn visit_expr_mut(&mut self, expression: &mut syn::Expr) {
            if !self.1 {
                if let syn::Expr::Try(propagate) = expression {
                    if let syn::Expr::Call(call) = propagate.expr.as_ref() {
                        if matches!(call.func.as_ref(), syn::Expr::Path(path) if path.path.is_ident(self.0))
                        {
                            *expression = *propagate.expr.clone();
                            self.1 = true;
                            return;
                        }
                    }
                }
                syn::visit_mut::visit_expr_mut(self, expression);
            }
        }
    }
    let mut remove = RemovePropagation(&symbols[0], false);
    syn::visit_mut::VisitMut::visit_item_fn_mut(&mut remove, &mut removed_propagation);
    assert!(remove.1);
    assert!(ordinary_rust::check(body, &item.sig.ident, &removed_propagation).is_err());

    for (from, to) in [
        ("& [u8]", "& mut [u8]"),
        ("(input , callee_arity)", "(& [] , callee_arity)"),
        (&capacity, &symbols[2].to_string()),
        ("&&", "||"),
        ("while", "if"),
        ("return Ok (false)", "return Ok (true)"),
    ] {
        let changed = source.replacen(from, to, 1);
        assert_ne!(source, changed, "missing Rust control subject {from}");
        let changed: ItemFn = syn::parse_str(&changed).map_err(validation)?;
        assert!(
            ordinary_rust::check(body, &item.sig.ident, &changed).is_err(),
            "accepted altered {from}"
        );
    }

    let mut reordered = item.clone();
    #[derive(Default)]
    struct SwapStore(bool);
    impl syn::visit_mut::VisitMut for SwapStore {
        fn visit_block_mut(&mut self, block: &mut Block) {
            if let [Stmt::Local(first), Stmt::Local(second), _] = block.stmts.as_slice() {
                if matches!(&first.pat, syn::Pat::Ident(pat) if pat.ident == "value")
                    && matches!(&second.pat, syn::Pat::Ident(pat) if pat.ident == "index")
                {
                    block.stmts.swap(0, 1);
                    self.0 = true;
                    return;
                }
            }
            syn::visit_mut::visit_block_mut(self, block);
        }
    }
    let mut swap = SwapStore::default();
    syn::visit_mut::VisitMut::visit_item_fn_mut(&mut swap, &mut reordered);
    assert!(swap.0);
    assert!(ordinary_rust::check(body, &item.sig.ident, &reordered).is_err());
    Ok(())
}

pub(super) struct CheckedAssembly {
    pub implementation: String,
    pub signature: String,
    pub body: String,
    pub named_source: String,
    pub query: String,
    pub provider_rust: String,
    pub rust_input: String,
    pub rust_item: String,
}

pub(super) fn check(
    package: &Package,
    signature: &FunctionSignature,
    envelope: &AstEnvelope,
    text: &str,
    sites: &[DirectCall; 5],
    providers: &[ResolvedCall; 4],
    cases: &[(Vec<u8>, u8, bool)],
) -> Result<CheckedAssembly> {
    let mut fixture = package.clone();
    let signature_hash = fixture
        .stage_function_signature(&signature.typed)
        .map_err(validation)?;
    let function = SemanticFunction::new(
        &signature_hash,
        serde_json::to_value(envelope)?,
        BOOTSTRAP_LENGTH_CONTRACT,
        native::LINUX_X86_64.0,
        native::LINUX_X86_64.1,
    )
    .map_err(validation)?;
    let row = function.to_row().map_err(validation)?;
    let implementation = function.impl_hash;
    if fixture
        .tables
        .get_mut("functions")
        .expect("function table")
        .insert(implementation.clone(), row.clone())
        .is_some()
    {
        return Err(validation(
            "comparison would shadow an existing validator implementation",
        ));
    }
    let corrupt = Input {
        text: text.replacen("2_147_483_647", "2_147_483_648", 1),
        sites: sites.clone(),
    };
    assert_ne!(corrupt.text, text);
    assert!(lower(&fixture, &row, &corrupt, native::LINUX_X86_64).is_err());

    let input = Input {
        text: text.into(),
        sites: sites.clone(),
    };
    assert!(lower(&fixture, &row, &input, native::MACOS_AARCH64).is_err());
    let label = "validator_probe.check".to_string();
    let roots = BTreeMap::from([(label.clone(), implementation.clone())]);
    let catalog = Arc::new(native::Catalog::new());
    let mut bindings = native::CallBindings {
        interfaces: providers
            .iter()
            .map(|provider| (provider.callee_impl_hash.clone(), catalog.clone()))
            .chain([(implementation.clone(), catalog.clone())])
            .collect(),
        ..Default::default()
    };
    assert!(native::lower(
        "validator_probe",
        &fixture,
        &roots,
        &bindings,
        &BTreeMap::new(),
        native::LINUX_X86_64,
        None,
        None,
        None,
    )
    .is_err());
    bindings
        .ordinary_validator_comparisons
        .insert(implementation.clone(), input);
    let mut output = native::lower(
        "validator_probe",
        &fixture,
        &roots,
        &bindings,
        &BTreeMap::new(),
        native::LINUX_X86_64,
        None,
        None,
        None,
    )?;
    let symbol = native::source_symbol(&implementation);
    let symbols = providers
        .each_ref()
        .map(|provider| native::source_symbol(&provider.callee_impl_hash));
    let expected_calls = BTreeMap::from([
        (implementation.clone(), providers.iter().cloned().collect()),
        (providers[0].callee_impl_hash.clone(), BTreeSet::new()),
        (
            providers[1].callee_impl_hash.clone(),
            BTreeSet::from([providers[2].clone(), providers[3].clone()]),
        ),
        (providers[2].callee_impl_hash.clone(), BTreeSet::new()),
        (providers[3].callee_impl_hash.clone(), BTreeSet::new()),
    ]);
    if output.calls != expected_calls
        || output.exports != json!(BTreeMap::from([(label, symbol.to_string())]))
        || output.executable
        || !output.imports.is_empty()
        || !output.native_resolutions.is_empty()
        || output.local_tasks
        || output.stackful
        || output.requires_state_verification
    {
        return Err(validation(
            "ordinary validator assembly changed its export or provider closure",
        ));
    }
    let linked = syn::parse_file(&output.source).map_err(validation)?;
    let item = one_item(&linked, &symbol)?;
    let checked_item = ordinary_rust::check(&envelope.body, &symbol, item)?;
    check_item_controls(item, &envelope.body, &symbols)?;
    check_calls_with_propagation(item, &symbols, [true; 5])?;
    let provider_query =
        provider_native_correspondence::check(&linked, &output.source, &symbols, package, providers)?;
    provider_native_correspondence::reject_mutations(&linked, &symbols)?;
    let rust_input = hash(&output.source)?;
    let assembly = hash(&(
        "llmlang-ordinary-validator-scoped-assembly/v2",
        native::LINUX_X86_64,
        &package.manifest.language_version,
        &package.manifest.language_component_registry_digest,
        &implementation,
        &signature_hash,
        ORDINARY_BODY_HASH,
        BOOTSTRAP_LENGTH_CONTRACT,
        text,
        sites,
        &output.calls,
        &output.exports,
        &provider_query,
        &checked_item,
        &rust_input,
    ))?;
    println!("Exact Linux ordinary validator assembly {assembly}");

    if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        // Preserve the normal native::lower result. Only this test main is
        // appended to observe the linked artifact at the actual export symbol.
        output.source.push_str("\nfn main() {\n");
        for (frame, arity, accepted) in cases {
            writeln!(
                output.source,
                "assert_eq!( {symbol}(&{frame:?}, {arity}), Ok({accepted}));"
            )
            .unwrap();
        }
        output.source.push_str("}\n");
        output.executable = true;
        let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
        let tool = Command::new(rustc).arg("-vV").output()?;
        if !tool.status.success() {
            return Err(validation(
                "unable to identify the validator comparison compiler",
            ));
        }
        let source_hash = hash(&output.source)?;
        let directory = tempfile::tempdir()?;
        for optimize in [false, true] {
            let executable = directory
                .path()
                .join(format!("validator-scoped-{optimize}"));
            let extra = native::compile(
                &output,
                &executable,
                native::LINUX_X86_64,
                false,
                optimize,
                None,
            )?;
            if extra.is_some() {
                return Err(validation(
                    "validator comparison emitted an unbound auxiliary artifact",
                ));
            }
            let artifact = fs::read(&executable)?;
            if !artifact.starts_with(b"\x7fELF\x02\x01") || artifact.get(18..20) != Some(&[0x3e, 0])
            {
                return Err(validation(
                    "expected a little-endian x86-64 ELF validator artifact",
                ));
            }
            let artifact_hash = format!("{:x}", Sha256::digest(&artifact));
            let run = Command::new(&executable).output()?;
            if !run.status.success() {
                return Err(validation(format!(
                    "linked validator comparison failed: {}",
                    String::from_utf8_lossy(&run.stderr)
                )));
            }
            if fs::read(&executable)? != artifact {
                return Err(validation("validator artifact changed during execution"));
            }
            let receipt = hash(&(
                "llmlang-ordinary-validator-scoped-artifact-observation/v1",
                &assembly,
                native::LINUX_X86_64,
                &source_hash,
                &tool.stdout,
                optimize,
                artifact_hash,
                cases,
            ))?;
            println!("Linked Linux validator observation {receipt} with optimization {optimize}");
        }
    }
    Ok(CheckedAssembly {
        implementation,
        signature: signature_hash,
        body: function.body_hash,
        named_source: hash(&text)?,
        query: assembly,
        provider_rust: provider_query,
        rust_input,
        rust_item: checked_item.item_digest,
    })
}
