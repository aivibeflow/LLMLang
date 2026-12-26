//! Derive unchecked call compatibility obligations from resolved calls.

use super::{hash, scalar_source, validation, Package, Result};
use llmlang_spg::Manifest;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub(super) struct ResolvedCall {
    pub callee_impl_hash: String,
    pub required_contract_hash: String,
    pub binding: Option<ResolvedBinding>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub(super) struct ResolvedBinding {
    pub target_arch: String,
    pub target_os: String,
    pub binding_arch: String,
    pub binding_os: String,
    pub interface: super::native::InterfacePin,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider_inputs_hash: Option<String>,
}

/// Pin the exact publication inputs of a provider used by dependent call evidence.
pub(super) fn dependent_provider_inputs(version: &str, imports: &Value) -> Result<String> {
    llmlang_spg::check_hash(version).map_err(validation)?;
    if !imports.is_object() {
        return Err(validation("missing dependent provider import pins"));
    }
    hash(&("llmlang-dependent-provider-inputs/v1", version, imports))
}

pub(super) type CallsByCaller = BTreeMap<String, BTreeSet<ResolvedCall>>;

/// Exact retained package requirements per caller, projected from lowered
/// scalar bodies. The ADR-073 dependency upgrade gate checks the selected
/// providers separately, retaining the original interface pins.
pub(super) type PackageCallsByCaller = BTreeMap<String, BTreeSet<llmlang_spg::canonical_ast::PackageCall>>;

/// Derive direct pins and retained package references from one candidate.
/// Use its own view so provider rows never contribute caller requirements.
/// Unified references are in the stored AST. Historical qualified source
/// calls continue through native resolution in the owning snapshot.
pub(super) fn from_ir(package: &Package) -> Result<(CallsByCaller, PackageCallsByCaller)> {
    let mut result = BTreeMap::new();
    let mut packages: PackageCallsByCaller = BTreeMap::new();
    for (caller, row) in &package.tables["functions"] {
        let mut calls = BTreeSet::new();
        // An adapter has package references but no scalar IR. Inspect the
        // validated transfer without making it executable by the scalar path.
        let node = &row["canonical_body"]["body"];
        if super::unified_source::is_unified_row(package, row) && node["kind"] == "syscall_adapter" {
            packages.insert(caller.clone(), super::unified_source::adapter_calls(node)?
                .into_iter().map(|(_, call)| call).collect());
            continue;
        }
        // Unified-profile rows carry the canonical AST envelope: their pins
        // derive from the same AST→scalar-IR converter the compiler
        // consumes, never from source text (plan item 037).
        let body = if super::unified_source::is_unified_row(package, row) {
            std::borrow::Cow::Owned(super::unified_source::reference_ir(package, row)?)
        } else {
            scalar_source::obligation_body(package, row)?
        };
        collect_pins(&body, &mut calls);
        collect_package_calls(&body, packages.entry(caller.clone()).or_default())?;
        if !calls.is_empty() {
            result.insert(caller.clone(), calls);
        }
    }
    packages.retain(|_, references| !references.is_empty());
    Ok((result, packages))
}

pub(super) fn collect_package_calls(
    value: &Value,
    calls: &mut BTreeSet<llmlang_spg::canonical_ast::PackageCall>,
) -> Result<()> {
    match value {
        Value::Object(fields) => {
            if let Some(reference) = fields.get("package_call") {
                let parsed: llmlang_spg::canonical_ast::PackageCall =
                    serde_json::from_value(reference.clone()).map_err(|error| {
                        validation(format!("invalid package call reference: {error}"))
                    })?;
                parsed.validate().map_err(|error| validation(error.to_string()))?;
                calls.insert(parsed);
            }
            for child in fields.values() {
                collect_package_calls(child, calls)?;
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_package_calls(item, calls)?;
            }
        }
        _ => {}
    }
    Ok(())
}

pub(super) fn collect_pins(value: &Value, calls: &mut BTreeSet<ResolvedCall>) {
    match value {
        Value::Object(fields) => {
            if let (Some(callee), Some(required)) = (
                fields.get("callee_impl_hash").and_then(Value::as_str),
                fields.get("required_contract_hash").and_then(Value::as_str),
            ) {
                calls.insert(ResolvedCall {
                    callee_impl_hash: callee.into(),
                    required_contract_hash: required.into(),
                    binding: None,
                });
            }
            for child in fields.values() {
                collect_pins(child, calls);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_pins(item, calls);
            }
        }
        _ => {}
    }
}

pub(super) fn rows(package: &Package, calls: &CallsByCaller) -> Result<BTreeMap<String, Value>> {
    let mut rows = BTreeMap::new();
    for (caller, calls) in calls {
        let caller_provided = package.tables["functions"]
            .get(caller)
            .and_then(|row| row["provided_contract_hash"].as_str())
            .ok_or_else(|| validation("missing caller contract"))?;
        if !package.tables["contracts"].contains_key(caller_provided) {
            return Err(validation("missing caller contract"));
        }
        let row = &package.tables["functions"][caller];
        if super::memory_read::kind(row) == Some(true) {
            let (key, edge) = super::memory_read::obligation(package, caller, row)?;
            if calls.len() != 1 || !calls.iter().any(|call| call.binding.is_none()
                && edge["callee_impl_hash"] == call.callee_impl_hash
                && edge["caller_required_contract_hash"] == call.required_contract_hash) {
                return Err(validation("emitted read_exact call differs from the selected obligation"));
            }
            rows.insert(key, edge);
            continue;
        }
        let factory = super::parent_record::factory(row)?;
        for call in calls {
            let callee = &call.callee_impl_hash;
            let required = &call.required_contract_hash;
            let provided = package.tables["functions"]
                .get(callee)
                .and_then(|row| row["provided_contract_hash"].as_str())
                .ok_or_else(|| validation("missing callee contract"))?;
            if !package.tables["contracts"].contains_key(required)
                || !package.tables["contracts"].contains_key(provided)
            {
                return Err(validation("unresolved call contract"));
            }
            let argument = factory.as_ref()
                .filter(|factory| factory.call.callee_impl_hash == *callee
                        && factory.call.required_contract_hash == *required)
                .and_then(|factory| factory.type_argument.as_deref());
            if let Some(pin) = argument {
                llmlang_spg::check_hash(pin).map_err(validation)?;
            }
            let (id, row) = if super::observation_call::covers(row) {
                let args = super::observation_call::argument(row, call)?;
                compatibility_instance(&package.manifest, caller, caller_provided, provided, call, Some(args))?
            } else if super::vector_call::covers(row) {
                let args = super::vector_call::argument(row, call)?;
                compatibility_instance(&package.manifest, caller, caller_provided, provided, call, Some(args))?
            } else if super::zip_consumer::covers(row) {
                let args = super::zip_consumer::argument(row, call)?;
                compatibility_instance(&package.manifest, caller, caller_provided, provided, call, Some(args))?
            } else if super::owned_event::covers(row) {
                let args = super::owned_event::argument(row, call)?;
                compatibility_instance(&package.manifest, caller, caller_provided, provided, call, Some(args))?
            } else if super::iterator_chain::covers(row) {
                let args = super::iterator_chain::argument(row, call)?;
                compatibility_instance(&package.manifest, caller, caller_provided, provided, call, Some(args))?
            } else if super::sum_call::covers(row) {
                sum_instance(&package.manifest, row, caller, caller_provided, provided, call)?
            } else {
                compatibility_instance(&package.manifest, caller, caller_provided, provided, call, argument.map(|arg| json!([arg])))?
            };
            rows.insert(id, row);
        }
    }
    Ok(rows)
}

/// Derive an obligation identity from an already checked caller and call edge.
pub(super) fn compatibility_row(
    manifest: &Manifest,
    caller: &str,
    caller_provided: &str,
    callee_provided: &str,
    call: &ResolvedCall,
) -> Result<(String, Value)> {
    compatibility_instance(manifest, caller, caller_provided, callee_provided, call, None)
}

pub(super) fn sum_instance(
    manifest: &Manifest, row: &Value, caller: &str, caller_provided: &str, callee_provided: &str,
    call: &ResolvedCall,
) -> Result<(String, Value)> {
    let args = llmlang_spg::named_function_text::sum_call::checked_arguments(&row["canonical_body"])
        .map_err(validation)?;
    compatibility_instance(manifest, caller, caller_provided, callee_provided, call, Some(json!(args)))
}

fn compatibility_instance(
    manifest: &Manifest,
    caller: &str,
    caller_provided: &str,
    callee_provided: &str,
    call: &ResolvedCall,
    type_arguments: Option<Value>,
) -> Result<(String, Value)> {
    let mut context = json!({
        "language_version": manifest.language_version,
        "language_component_registry_digest": manifest.language_component_registry_digest,
        "caller_provided_contract_hash": caller_provided,
        "callee_provided_contract_hash": callee_provided,
    });
    if let Some(binding) = &call.binding {
        context["binding"] = json!(binding);
    } else {
        context["dependencies"] = json!(manifest.dependencies);
    }
    if let Some(args) = type_arguments {
        context["type_arguments"] = args;
    }
    let context_hash = hash(&("llmlang-verification-context/v1", context))?;
    let mut row = json!({
        "kind": "call_compatibility",
        "caller_impl_hash": caller,
        "callee_impl_hash": call.callee_impl_hash,
        "caller_required_contract_hash": call.required_contract_hash,
        "verification_context_hash": context_hash,
    });
    let id = hash(&("llmlang-verification-obligation/v1", &row))?;
    row["obligation_hash"] = json!(id);
    Ok((id, row))
}

pub(super) fn replace(package: &mut Package, expected: BTreeMap<String, Value>) {
    let obligations = package.tables.get_mut("verification_obligations").unwrap();
    obligations.retain(|_, row| row["kind"] != "call_compatibility");
    obligations.extend(expected);
    let active: BTreeSet<_> = obligations.keys().cloned().collect();
    package
        .tables
        .get_mut("verification_runs")
        .unwrap()
        .retain(|_, run| {
            run["obligation_hash"]
                .as_str()
                .is_some_and(|hash| active.contains(hash))
        });
}
