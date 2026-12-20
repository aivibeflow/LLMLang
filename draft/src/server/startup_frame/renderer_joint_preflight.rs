//! Detached checked renderer lowering. The storage and publication refusal stays in force.

use super::{renderer_safety_comparison, RendererIdentity};
use crate::{
    changes, hash, native, obligations, primitive_contracts, publication,
    unified_resolution::RequiredPins, unified_source, validation, Program, Result, Server,
};
use llmlang_spg::{
    canonical_ast::{AstEnvelope, BOOTSTRAP_LENGTH_CONTRACT},
    semantic_identity::SemanticFunction,
    unified_imports::{self, ImportType},
};
use quote::ToTokens;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use syn::{parse_quote, visit_mut::VisitMut, Expr, Item, ItemFn};

const BODY_HASH: &str = "18400befa664def4887f32158bb9fa020392c85ce1a53b5d4faf75ee945cc291";
const TARGET: native::Target<'static> = native::LINUX_X86_64;
const REFUSAL: &str = "functions: counted renderer is available only for comparison";

struct Plan {
    function: SemanticFunction,
    providers: [super::VerifiedVectorLink; 2],
    item: ItemFn,
    safety: Value,
    lengths: Value,
}

fn select_stdlib<'a>(server: &'a Server, owner: &Program) -> Result<&'a Program> {
    let imports =
        unified_imports::from_rows(&owner.tables["imports"], false).map_err(validation)?;
    let slot = unified_imports::resolve_import(&imports, "stdlib", ImportType::NativePackage)
        .map_err(validation)?;
    let mut pins = RequiredPins::default();
    pins.path.push(owner.name.clone());
    let (_, provider) = pins.select(server, owner, slot)?.ok_or_else(|| {
        pins.missing
            .unwrap_or_else(|| validation("missing guarded renderer stdlib pin"))
    })?;
    if !provider.unified || provider.name != "stdlib" {
        return Err(validation(
            "guarded renderer requires the exact active unified stdlib",
        ));
    }
    Ok(provider)
}

impl Plan {
    fn resolve(
        server: &Server,
        owner: &Program,
        candidate: &SemanticFunction,
        retained: &RendererIdentity,
        safety: &Value,
        lengths: &Value,
        append_site: &syn::Stmt,
        append: &Value,
    ) -> Result<Self> {
        let row = candidate.to_row().map_err(validation)?;
        let function =
            SemanticFunction::from_row(&candidate.impl_hash, &row).map_err(validation)?;
        if owner.name != "bootstrap_rust_compiller"
            || !owner.unified
            || owner.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
            || function.body_hash != BODY_HASH
            || function.function_signature_hash != super::SIGNATURE_HASH
            || function.provided_contract_hash != BOOTSTRAP_LENGTH_CONTRACT
            || llmlang_spg::target_scope(&row).map_err(validation)? != TARGET
        {
            return Err(validation(
                "joint renderer requires the exact named Linux candidate",
            ));
        }
        let named = function
            .named_text
            .as_ref()
            .ok_or_else(|| validation("missing guarded renderer named body"))?;
        if named.scalar_signature.as_deref() != Some(super::SIGNATURE)
            || named.package_references.as_slice() != retained.references
        {
            return Err(validation(
                "guarded renderer named prototype or vector requirements differ",
            ));
        }
        let owner_package = owner.package();
        changes::check_exact_function_contract(&owner_package, &function.provided_contract_hash)?;
        let refusal = llmlang_spg::unified_record_proto_json(
            &owner.manifest,
            "functions",
            &function.impl_hash,
            &row,
        )
        .expect_err("joint comparison cannot make the guarded renderer storable");
        if refusal.to_string() != REFUSAL {
            return Err(validation("wrong guarded renderer comparison gate"));
        }

        let envelope: AstEnvelope = serde_json::from_value(function.canonical_body.clone())?;
        let requirements = [&retained.references[0], &retained.references[1]];
        let providers = super::verified_vector_links(server, owner, retained)?;
        let receipts = [&providers[0].call, &providers[1].call];
        let actual_safety =
            renderer_safety_comparison::check(&envelope.body, requirements, receipts)?;
        if actual_safety != *safety {
            return Err(validation("joint renderer selected safety context differs"));
        }
        let actual_lengths = super::renderer_successful_length::check(
            &envelope.body,
            requirements,
            &providers,
            &actual_safety,
            append_site,
            append,
        )?;
        if actual_lengths != *lengths {
            return Err(validation(
                "joint renderer selected logical length context differs",
            ));
        }

        let typed = super::super::renderer_counted_comparison::emit_active_guarded_candidate(
            &envelope.body,
            requirements,
            receipts,
        )?;
        let body = typed.block;
        let symbol = native::source_symbol(&function.impl_hash);
        let item = parse_quote! {
            fn #symbol(input: &[u8], helper: bool, callee_arity: u8)
                -> core::result::Result<Vec<u8>, LlmlangError>
            {
                let (b0, b1, b2) = (input, helper, callee_arity);
                #body
            }
        };
        Ok(Self {
            function,
            providers,
            item,
            safety: actual_safety,
            lengths: actual_lengths,
        })
    }

    fn check_assembled(&self, source: &str) -> Result<()> {
        let file = syn::parse_file(source).map_err(validation)?;
        let renderer = one_function(&file, &self.item.sig.ident)?;
        if renderer.to_token_stream().to_string() != self.item.to_token_stream().to_string() {
            return Err(validation(
                "assembled guarded renderer differs from its exact checked ABI and typed output",
            ));
        }
        let names = self
            .providers
            .each_ref()
            .map(|provider| native::source_symbol(&provider.call.callee_impl_hash));
        for symbol in &names {
            one_function(&file, symbol)?;
        }
        let mut counts = Calls {
            names: &names,
            counts: [0; 2],
        };
        counts.visit_block_mut(&mut renderer.block.clone());
        if counts.counts != [7, 96] {
            return Err(validation(
                "assembled guarded renderer vector output sites changed",
            ));
        }
        Ok(())
    }
}

struct Calls<'a> {
    names: &'a [syn::Ident; 2],
    counts: [usize; 2],
}

impl VisitMut for Calls<'_> {
    fn visit_expr_call_mut(&mut self, call: &mut syn::ExprCall) {
        if let Expr::Path(path) = call.func.as_ref() {
            if let Some(site) = self.names.iter().position(|name| path.path.is_ident(name)) {
                self.counts[site] += 1;
            }
        }
        syn::visit_mut::visit_expr_call_mut(self, call);
    }
}

fn one_function<'a>(file: &'a syn::File, symbol: &syn::Ident) -> Result<&'a ItemFn> {
    let mut stack = file.items.iter().collect::<Vec<_>>();
    let mut found = None;
    while let Some(item) = stack.pop() {
        match item {
            Item::Mod(module) => {
                if let Some((_, inner)) = &module.content {
                    stack.extend(inner);
                }
            }
            Item::Fn(function) if function.sig.ident == *symbol => {
                if found.replace(function).is_some() {
                    return Err(validation("duplicate guarded renderer output item"));
                }
            }
            _ => {}
        }
    }
    found.ok_or_else(|| validation(format!("missing guarded renderer output item {symbol}")))
}

fn ordinary_output(
    server: &Server,
    owner: &Program,
    plan: &Plan,
) -> Result<(native::Output, Value)> {
    let provider = select_stdlib(server, owner)?;
    let [clone, append] = plan
        .providers
        .each_ref()
        .map(|link| link.call.callee_impl_hash.as_str());
    let roots = BTreeSet::from([clone, append]);
    let members = publication::verification_members(server, provider, TARGET, &roots)?;
    let closure = members.receipt();
    let dependencies = server.selected_providers(&members)?;
    let clone_row = provider.tables["functions"]
        .get(clone)
        .ok_or_else(|| validation("missing active clone row"))?;
    let trap_reference = unified_source::vector_clone_trap(clone_row)?;
    let trap = unified_source::vector_clone_call(clone_row, &dependencies)?;
    if members
        .links
        .get(&(clone.to_owned(), trap_reference.clone()))
        != Some(&trap.callee_impl_hash)
    {
        return Err(validation(
            "ordinary selected clone trap differs from its exact reference",
        ));
    }
    let linked = server.combine_selected(provider, &dependencies)?;
    let mut bindings = server.selected_catalogs(provider, &dependencies)?;
    bindings.package_links = members.links;
    bindings.dependent_bindings = members.dependent_bindings;
    bindings.foreign = Some(members.foreign);
    let exports = BTreeMap::from([
        ("stdlib.to_vec".into(), clone.to_owned()),
        ("stdlib.extend_from_slice".into(), append.to_owned()),
    ]);
    let owners = Server::selected_owners(provider, &linked, &dependencies)?;
    let output = native::lower(
        "stdlib",
        &linked,
        &exports,
        &bindings,
        &owners,
        TARGET,
        None,
        Some(&server.root),
        None,
    )?;
    if output.executable
        || output.calls.len() != 3
        || output.calls.get(clone) != Some(&BTreeSet::from([trap.clone()]))
        || !output.calls.get(append).is_some_and(BTreeSet::is_empty)
        || !output
            .calls
            .get(&trap.callee_impl_hash)
            .is_some_and(BTreeSet::is_empty)
    {
        return Err(validation(
            "ordinary vector lowering changed its exact clone, append or trap edges",
        ));
    }

    // Feed the ordinary output's actual edges to the existing primitive checker.
    let mut exact_graph_view = linked;
    let rows = obligations::rows(&exact_graph_view, &output.calls)?;
    obligations::replace(&mut exact_graph_view, rows);
    let trap_id = trap.callee_impl_hash.as_str();
    let reachable = BTreeSet::from([clone, append, trap_id]);
    let edges = BTreeMap::from([(clone, vec![trap_id])]);
    let boundaries = primitive_contracts::resolve(&exact_graph_view, &reachable, &edges, TARGET)?;
    let mut traps = boundaries.rows.iter().filter(|row| {
        row["status"] == "ASSUMED"
            && row["primitive"] == "builtin__trap"
            && row["implementation_hash"] == trap_id
            && row["primitive_contract"]["outcomes"] == json!([{"kind":"aborts_process"}])
    });
    let boundary = traps
        .next()
        .ok_or_else(|| validation("missing exact admitted ordinary clone trap boundary"))?;
    if traps.next().is_some()
        || !boundaries.missing.is_empty()
        || plan.providers[0].proof["assumptions"] != json!([&boundary["primitive_contract_hash"]])
    {
        return Err(validation(
            "ordinary clone trap differs from its active verification premise",
        ));
    }

    let file = syn::parse_file(&output.source).map_err(validation)?;
    let clone_item = one_function(&file, &native::source_symbol(clone))?;
    let append_item = one_function(&file, &native::source_symbol(append))?;
    let trap_item = one_function(&file, &native::source_symbol(trap_id))?;
    let clone_calls = spelled_calls(clone_item);
    let append_calls = spelled_calls(append_item);
    let trap_symbol = native::source_symbol(trap_id).to_string();
    if !clone_calls.contains("llmlang_allocate_values_or_abort")
        || !clone_calls.contains(&trap_symbol)
        || !append_calls.contains("Vec::reserve")
        || !append_calls.contains("Vec::push")
    {
        return Err(validation(
            "ordinary active vector output changed its allocation or trap operations",
        ));
    }

    let provider_context = json!({
        "selected_stdlib": provider.publication_inputs()?,
        "transitive_receipt": closure,
        "ordinary_provider_edges": output.calls,
        "ordinary_provider_items_hash": hash(&[
            clone_item.to_token_stream().to_string(),
            append_item.to_token_stream().to_string(),
            trap_item.to_token_stream().to_string(),
        ])?,
        "registered_clone_trap": boundary,
        "active_vector_proofs": [&plan.providers[0].proof, &plan.providers[1].proof],
    });
    Ok((output, provider_context))
}

fn spelled_calls(item: &ItemFn) -> BTreeSet<String> {
    #[derive(Default)]
    struct Spelling(BTreeSet<String>);
    impl VisitMut for Spelling {
        fn visit_expr_call_mut(&mut self, call: &mut syn::ExprCall) {
            if let Expr::Path(path) = call.func.as_ref() {
                self.0.insert(native::call_spelling(&path.path));
            }
            syn::visit_mut::visit_expr_call_mut(self, call);
        }
    }
    let mut result = Spelling::default();
    result.visit_block_mut(&mut item.block.clone());
    result.0
}

pub(super) fn check(
    server: &Server,
    owner: &Program,
    candidate: &SemanticFunction,
    retained: &RendererIdentity,
    safety: &Value,
    lengths: &Value,
    append_site: &syn::Stmt,
    append_replay: &Value,
) -> Result<Value> {
    let plan = Plan::resolve(
        server,
        owner,
        candidate,
        retained,
        safety,
        lengths,
        append_site,
        append_replay,
    )?;
    let (mut output, provider_context) = ordinary_output(server, owner, &plan)?;
    let emitted = plan.item.to_token_stream().to_string();
    output.source.push('\n');
    output.source.push_str(&emitted);
    plan.check_assembled(&output.source)?;

    // Mutation is confined to this detached translation unit. The guarded
    // function still has no active graph row or executable publication.
    let clone_symbol = native::source_symbol(&plan.providers[0].call.callee_impl_hash);
    let append_symbol = native::source_symbol(&plan.providers[1].call.callee_impl_hash);
    for altered in [
        emitted.replacen("LlmlangError", "()", 1),
        emitted.replacen(&clone_symbol.to_string(), &append_symbol.to_string(), 1),
    ] {
        assert_ne!(emitted, altered);
        let prefix = &output.source[..output.source.len() - emitted.len()];
        assert!(plan.check_assembled(&format!("{prefix}{altered}")).is_err());
    }

    let artifacts = crate::tests::private_state_directory();
    for optimize in [false, true] {
        let path = artifacts.path().join(if optimize {
            "guarded-o3.rlib"
        } else {
            "guarded-o0.rlib"
        });
        native::compile(&output, &path, TARGET, false, optimize, Some(&server.root))?;
        assert!(
            path.is_file(),
            "ordinary detached compiler omitted the renderer artifact"
        );
    }

    let closure_edges = plan.providers.each_ref().map(|link| &link.call);
    let obligations: Vec<_> = closure_edges
        .iter()
        .map(|call| {
            obligations::compatibility_row(
                &owner.manifest,
                &plan.function.impl_hash,
                &plan.function.provided_contract_hash,
                &call.required_contract_hash,
                call,
            )
            .map(|(_, row)| row)
        })
        .collect::<Result<_>>()?;
    let mut report = json!({
        "status": "CHECKED_DETACHED_LOWERING_PUBLICATION_REFUSED",
        "body_hash": BODY_HASH,
        "implementation_hash": plan.function.impl_hash,
        "owner_inputs": owner.publication_inputs()?,
        "target": TARGET,
        "abi": "Result<Vec<u8>, LlmlangError>",
        "local_safety_query_hash": plan.safety["query_hash"],
        "logical_length_query_hash": plan.lengths["single"]["query_hash"],
        "exact_guarded_call_edges": closure_edges,
        "exact_guarded_call_obligations": obligations,
        "ordinary_provider_context": provider_context,
        "assembled_rust_hash": hash(&output.source)?,
        "compiled_optimizations": ["O0", "O3"],
        "open_effect": {
            "operation": "Vec::reserve",
            "scope": "selected active stdlib.extend_from_slice",
            "premise": "append sequence verification assumes successful reservation",
            "blocker": "no checked reservation failure effect bound to this exact renderer and selected runtime",
        },
        "storage_refusal": REFUSAL,
    });
    report["query_hash"] = json!(hash(&(
        "llmlang-guarded-renderer-detached-joint-lowering/v1",
        &report
    ))?);
    Ok(report)
}
