//! Derive unchecked call compatibility and scalar evidence obligations.

use super::{hash, scalar_source, validation, Package, Result};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// The verifier semantics tag inside every scalar evidence context. A change
/// of the scalar lowering itself invalidates all prior scalar evidence.
pub(super) const SCALAR_VERIFIER_SEMANTICS: &str = "llmlang-scalar-verifier/v1";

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
}

pub(super) type CallsByCaller = BTreeMap<String, BTreeSet<ResolvedCall>>;

pub(super) fn from_ir(package: &Package) -> Result<CallsByCaller> {
    let mut result = BTreeMap::new();
    for (caller, row) in &package.tables["functions"] {
        let mut calls = BTreeSet::new();
        let body = scalar_source::body(package, row)?;
        collect_pins(&body, &mut calls);
        if !calls.is_empty() {
            result.insert(caller.clone(), calls);
        }
    }
    Ok(result)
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
            let mut context = json!({
                "language_version": package.manifest.language_version,
                "language_component_registry_digest": package.manifest.language_component_registry_digest,
                "caller_provided_contract_hash": caller_provided,
                "callee_provided_contract_hash": provided,
            });
            if let Some(binding) = &call.binding {
                context["binding"] = json!(binding);
            } else {
                context["dependencies"] = json!(package.manifest.dependencies);
            }
            let context_hash = format!(
                "sha256:{}",
                hash(&("llmlang-verification-context/v1", context))?
            );
            let mut row = json!({
                "kind": "call_compatibility",
                "caller_impl_hash": caller,
                "callee_impl_hash": callee,
                "caller_required_contract_hash": required,
                "verification_context_hash": context_hash,
            });
            let id = format!(
                "sha256:{}",
                hash(&("llmlang-verification-obligation/v1", &row))?
            );
            row["obligation_hash"] = json!(id);
            rows.insert(id, row);
        }
    }
    Ok(rows)
}

/// Scalar evidence obligations: one `body_conformance` row per callable
/// whose provided contract carries rules, and one `public_refinement` row
/// per (bound implementation, public contract) refinement duty. These rows
/// pin the per-callable Boogie evidence the call-compatibility rows build
/// on, so the run cache can key the scalar contour per obligation.
///
/// `local` supplies the callable and binding rows whose evidence the local
/// package owes; `package` is the combined closure that resolves contracts,
/// rules, and interfaces. The derivation mirrors
/// [`super::verification_report::behavioral_checks`] exactly: a row exists
/// for every check that derivation can produce for a local implementation,
/// keyed by the same identities.
pub(super) fn evidence_rows(
    local: &Package,
    package: &Package,
) -> Result<BTreeMap<String, Value>> {
    let mut ruled = BTreeSet::new();
    for rule in package.tables["contract_rules"].values() {
        if rule["kind"] == super::process_contract::KIND {
            continue;
        }
        if let Some(contract) = rule["contract_hash"].as_str() {
            ruled.insert(contract.to_owned());
        }
    }
    let mut rows = BTreeMap::new();
    let mut push = |kind: &str, impl_hash: &str, public: Option<&str>| -> Result<()> {
        let context = json!({
            "semantics": SCALAR_VERIFIER_SEMANTICS,
            "language_version": package.manifest.language_version,
            "language_component_registry_digest": package.manifest.language_component_registry_digest,
            "caller_impl_hash": impl_hash,
            "provided_contract_hash": package.tables["functions"][impl_hash]["provided_contract_hash"],
            "public_contract_hash": public,
        });
        let context_hash = format!(
            "sha256:{}",
            hash(&("llmlang-verification-context/v1", &context))?
        );
        let mut row = json!({
            "kind": kind,
            "caller_impl_hash": impl_hash,
            "verification_context_hash": context_hash,
        });
        if let Some(public) = public {
            row["public_contract_hash"] = json!(public);
        }
        let id = format!(
            "sha256:{}",
            hash(&("llmlang-verification-obligation/v1", &row))?
        );
        row["obligation_hash"] = json!(id);
        rows.insert(id, row);
        Ok(())
    };
    for (impl_hash, row) in &local.tables["functions"] {
        let provided = row["provided_contract_hash"].as_str().unwrap_or_default();
        if ruled.contains(provided) {
            push("body_conformance", impl_hash, None)?;
        }
    }
    for binding in local.tables["bindings"].values() {
        let (Some(impl_hash), Some(interface)) = (
            binding["impl_hash"].as_str(),
            binding["interface_hash"].as_str(),
        ) else {
            continue;
        };
        let Some(public) = package.tables["interfaces"]
            .get(interface)
            .and_then(|interface| interface["public_contract_hash"].as_str())
        else {
            continue;
        };
        let provided = local.tables["functions"][impl_hash]["provided_contract_hash"]
            .as_str()
            .unwrap_or_default();
        if ruled.contains(public) || ruled.contains(provided) {
            push("public_refinement", impl_hash, Some(public))?;
        }
    }
    // C09: one refinement duty per (slot provider, slot public contract).
    // The provider's implementation identity determines the row set, so a
    // new provider changes the matching evidence.
    for row in local
        .tables
        .get("protocol_implementations")
        .map(|rows| rows.values())
        .into_iter()
        .flatten()
    {
        let Some(protocol_hash) = row["protocol_hash"].as_str() else {
            continue;
        };
        let slots = package
            .tables
            .get("protocols")
            .and_then(|rows| rows.get(protocol_hash))
            .and_then(|protocol| protocol["slots"].as_array());
        let Some(providers) = row["providers"].as_array() else {
            continue;
        };
        for (slot, provider) in slots.into_iter().flatten().zip(providers) {
            let (Some(_slot_name), Some(impl_hash), Some(public)) = (
                slot["name"].as_str(),
                provider["impl_hash"].as_str(),
                slot["public_contract_hash"].as_str(),
            ) else {
                continue;
            };
            // Only implementations staged by the local package owe
            // evidence; dependency packages carry their own rows.
            let Some(function) = local.tables["functions"].get(impl_hash) else {
                continue;
            };
            let provided = function["provided_contract_hash"].as_str().unwrap_or_default();
            if ruled.contains(public) || ruled.contains(provided) {
                push("public_refinement", impl_hash, Some(public))?;
            }
        }
    }
    Ok(rows)
}

pub(super) fn replace(package: &mut Package, expected: BTreeMap<String, Value>) {
    let obligations = package.tables.get_mut("verification_obligations").unwrap();
    obligations.retain(|_, row| {
        matches!(
            row["kind"].as_str(),
            Some("call_compatibility")
                | Some("body_conformance")
                | Some("public_refinement")
                | Some(super::state_obligations::OBLIGATION_KIND)
        )
    });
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
