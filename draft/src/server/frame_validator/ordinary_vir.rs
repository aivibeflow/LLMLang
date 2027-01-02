//! Bind the whole-body validator VIR to the exact ordinary verification subject.

use super::{ordinary_call_inventory, ordinary_rust, ordinary_vir_preflight, resolve_providers};
use crate::{
    callable_source::validator_native_comparison::ordinary_candidate, hash, native,
    obligations::ResolvedCall, unified_source, validation, Package, Result,
};
use llmlang_spg::{
    canonical_ast::{
        frame_validator::{dispatch, ordinary_frame_body_hash},
        verification_ir,
    },
    named_function_text::ordinary_validator::{replay_declared, TARGET},
    semantic_identity::SemanticFunction,
};
use serde_json::Value;

pub(super) struct CheckedSource {
    pub entry: ResolvedEntry,
    pub providers: [ResolvedCall; 4],
    pub canonical_record_digest: String,
    pub rust_digest: String,
    pub item_digest: String,
}

pub(super) fn covers(row: &Value) -> bool {
    row["body_hash"] == ordinary_frame_body_hash()
}

/// The emitter and independent checker use the same immutable source
/// selection. Only this module can bind a decoded body to its interface.
pub(crate) struct ResolvedEntry {
    ast: llmlang_spg::canonical_ast::AstEnvelope,
    inputs: Vec<syn::Ident>,
}

impl ResolvedEntry {
    pub(crate) fn body(&self) -> &llmlang_spg::canonical_ast::ScalarBody {
        &self.ast.body
    }

    pub(crate) fn inputs(&self) -> &[syn::Ident] {
        &self.inputs
    }
}

pub(super) struct NamedSubject {
    pub entry: ResolvedEntry,
    pub function: SemanticFunction,
    pub providers: [ResolvedCall; 4],
}

struct Loaded {
    entry: ResolvedEntry,
    function: SemanticFunction,
    signature: llmlang_spg::FunctionSignature,
}

impl Loaded {
    /// Derive origins from the typed subject and require an independent
    /// match in the stored wire before resolving any provider premises.
    fn project(&self, package: &Package) -> Result<(
        verification_ir::frame_validator::FrameVir<'_>, [ResolvedCall; 4],
    )> {
        let vir = verification_ir::frame_validator::project(&self.entry.ast, &self.signature, TARGET)
            .map_err(validation)?;
        vir.check_call_order().map_err(validation)?;
        let sites = ordinary_call_inventory::checked_occurrences(
            &self.function.canonical_body, vir.calls(),
        )?.try_into().map_err(|_| validation("ordinary validator requires five call occurrences"))?;
        let providers = resolve_providers(package, &self.function.provided_contract_hash, &sites)?;
        Ok((vir, providers))
    }
}

fn load(package: &Package, row: &Value) -> Result<Loaded> {
    if !covers(row) {
        return Err(validation(
            "ordinary validator check requires the exact body",
        ));
    }
    let implementation = row["impl_hash"]
        .as_str()
        .ok_or_else(|| validation("missing ordinary validator implementation identity"))?;
    let function = SemanticFunction::from_row(implementation, row).map_err(validation)?;
    if function.named_text.is_none() || (function.arch.as_str(), function.os.as_str()) != TARGET {
        return Err(validation(
            "ordinary validator requires the exact named Linux body",
        ));
    }
    let signature = package.function_signature(row).map_err(validation)?;
    let ast = unified_source::decode_row(package, row)?;
    if ast.body.body_hash().map_err(validation)? != function.body_hash
        || function.body_hash != row["body_hash"]
    {
        return Err(validation("decoded validator differs from the selected evidence subject"));
    }
    let inputs = signature.typed["parameters"].as_array()
        .ok_or_else(|| validation("missing validator parameter list"))?
        .iter().map(|arg| syn::parse_str::<syn::Ident>(arg["name"].as_str()
            .ok_or_else(|| validation("missing validator parameter name"))?)
            .map_err(validation))
        .collect::<Result<Vec<_>>>()?;
    if inputs.len() != ast.body.parameters.len() {
        return Err(validation("validator arity differs from the selected prototype"));
    }
    let entry = ResolvedEntry { ast, inputs };
    Ok(Loaded { entry, function, signature })
}

/// Reopen exact identities for call selection. Whole-body evidence is checked
/// against the linked native output.
pub(super) fn reopen(package: &Package, row: &Value) -> Result<NamedSubject> {
    let loaded = load(package, row)?;
    let (_, providers) = loaded.project(package)?;
    Ok(NamedSubject { entry: loaded.entry, function: loaded.function, providers })
}

pub(super) fn check(package: &Package, row: &Value) -> Result<CheckedSource> {
    let loaded = load(package, row)?;
    let (vir, providers) = loaded.project(package)?;
    let function = &loaded.function;
    let entry = &loaded.entry;
    let implementation = &function.impl_hash;
    let named = function
        .named_text
        .as_ref()
        .expect("reopened named validator");
    let target = TARGET;
    let body = &entry.ast;
    let (replayed, wire) = replay_declared(
        &package.manifest,
        &function.function_signature_hash,
        &llmlang_spg::function_signature_text(&loaded.signature.typed).map_err(validation)?,
        &named.text,
        |reference| ordinary_vir_preflight::resolve(package, &providers, reference),
    ).map_err(validation)?;
    if replayed.impl_hash != function.impl_hash
        || replayed.canonical_body != function.canonical_body
        || replayed.named_text.as_ref() != Some(named)
    {
        return Err(validation("validator named replay differs from its exact verification subject"));
    }
    let provider_rows = ordinary_vir_preflight::provider_diagnostics(package, &providers);
    let provider_bodies = providers.iter().map(|provider| {
        let row = &package.tables["functions"][&provider.callee_impl_hash];
        Ok(unified_source::decode_row(package, row)?.body)
    }).collect::<Result<Vec<_>>>()?;
    let [capacity, layout, stride, reader] = provider_bodies.as_slice() else {
        return Err(validation("ordinary validator proof requires the four checked providers"));
    };
    let correspondence = vir.check_correspondence(&body.body).map_err(validation)?;
    let source = vir.check_source([capacity, layout, stride, reader]).map_err(validation)?;
    let identity = hash(&(
        "llmlang-ordinary-frame-verification-ir/v1",
        target,
        &package.manifest.language_version,
        &package.manifest.language_component_registry_digest,
        &row["impl_hash"],
        &row["body_hash"],
        &row["function_signature_hash"],
        &row["provided_contract_hash"],
        provider_rows,
        &vir,
    ))?;
    let source_identity = hash(&("llmlang-validator-source-vcs/v2", &identity, &source))?;
    let correspondence_identity = hash(&(
        "llmlang-validator-ordered-correspondence/v1", &identity, &named.text,
        &source_identity, &correspondence,
    ))?;
    let transitions = dispatch::transition::check(&body.body).map_err(validation)?;
    let transition_laws = hash(&dispatch::transition::LAW_SOURCE)?;
    let transition_identity = hash(&(
        "llmlang-validator-dispatch-transition/v1", &correspondence_identity, &transition_laws, &transitions,
    ))?;
    let entry_composition = vir.check_entry_composition(&body.body, &source, &transitions)
        .map_err(validation)?;
    let entry_laws = hash(&verification_ir::frame_validator::entry_composition::LAW_SOURCE)?;
    let entry_identity = hash(&(
        "llmlang-validator-entry-composition/v1", &transition_identity, &entry_laws, &entry_composition,
    ))?;
    let symbol = native::source_symbol(implementation);
    let candidate = ordinary_candidate(entry, &symbol)?;
    let rust = ordinary_rust::check(entry, &symbol, &candidate, &providers)?;
    let rust_identity = hash(&(
        "llmlang-validator-rust-candidate-correspondence/v1",
        &entry_identity,
        &rust,
    ))?;
    Ok(CheckedSource {
        entry: loaded.entry,
        providers,
        canonical_record_digest: ordinary_vir_preflight::record_digest(&wire)?,
        rust_digest: rust_identity,
        item_digest: rust.item_digest,
    })
}
