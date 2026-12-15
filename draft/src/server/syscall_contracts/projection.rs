//! Read the current historical syscall package through its own verification path.
//! These witnesses carry ADR-059 assumptions. They are not unified ASTs, new
//! catalog registrations or evidence that the kernel satisfies the contracts.

use super::{native, primitive_contracts, resolve_with_registry, Entry, Outcome, Registry};
use crate::{changes, snapshot_id, validation, Package, Program, Result, Server};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Witness {
    pub number: u16,
    pub syscall: String,
    pub mode: &'static str,
    pub parameters: Vec<(String, String)>,
    pub primitive: String,
    pub trap: Option<String>,
    pub outcome: Value,
}

fn program(owner: &str, package: &Package) -> Result<Program> {
    if package.is_unified_profile()
        || !llmlang_spg::valid_table_layout(&package.tables)
        || package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
        || package.manifest.language_component_registry_digest
            != llmlang_spg::language_component_registry_digest()
        || package.tables["versions"].len() != 1
    {
        return Err(validation(format!(
            "expected one historical {owner} publication"
        )));
    }
    let version = package.tables["versions"]
        .values()
        .next()
        .and_then(|row| row["version"].as_str())
        .ok_or_else(|| validation("missing binding version"))?;
    let selection = changes::Selection {
        binding_version: Some(version.into()),
        ..Default::default()
    };
    changes::check_identities(owner, package, &selection)?;
    for (id, row) in &package.tables["functions"] {
        let signature = row["function_signature_hash"]
            .as_str()
            .ok_or_else(|| validation("missing function signature pin"))?;
        if row["impl_hash"] != *id
            || !row["canonical_body"].is_string()
            || !package.tables["function_signatures"]
                .get(signature)
                .is_some_and(|s| s["function_signature_hash"] == signature)
        {
            return Err(validation(format!("invalid historical function {id}")));
        }
    }
    Ok(Program {
        name: owner.into(),
        selection,
        manifest: package.manifest.clone(),
        tables: package.tables.clone(),
        unified: false,
    })
}

// Re-derive native implementation identities and the binding-specific call
// context. Reading the stored callee hashes alone would trust stale edges.
fn check_calls(server: &Server, program: &Program) -> Result<()> {
    let graph = server.combined_package(program)?;
    let derived = server.derive_call_rows(program, &graph)?;
    let stored = &program.tables["verification_obligations"];
    if derived.len()
        != stored
            .values()
            .filter(|row| row["kind"] == "call_compatibility")
            .count()
        || derived
            .iter()
            .any(|(key, row)| stored.get(key) != Some(row))
    {
        return Err(validation("stale historical syscall call obligations"));
    }
    Ok(())
}

pub(crate) fn historical(
    package: &Package,
    builtin: &Package,
) -> Result<BTreeMap<String, Witness>> {
    let consumer = program("syscalls", package)?;
    let provider = program("builtin", builtin)?;
    if !provider.manifest.dependencies.is_empty()
        || consumer.manifest.dependencies.len() != 1
        || consumer.manifest.dependencies.get("builtin")
            != provider.selection.binding_version.as_ref()
    {
        return Err(validation(
            "syscalls must select the supplied builtin version",
        ));
    }
    let registry = Registry::from_rules(&package.tables["contract_rules"])?
        .ok_or_else(|| validation("no approved syscall catalog"))?;
    let functions = &package.tables["functions"];
    if !registry.wrappers.keys().eq(functions.keys())
        || package.tables["contract_rules"].len() != functions.len()
    {
        return Err(validation(
            "syscall catalog and wrapper identities disagree",
        ));
    }

    // Only the two supplied snapshots participate in resolution. Never use a
    // running daemon's catalog, cached proofs or an archived builtin alias.
    let directory = crate::tests::private_state_directory();
    let mut server = Server::open(directory.path())?;
    check_calls(&server, &provider)?;
    server
        .state
        .snapshots
        .insert(snapshot_id(&provider)?, provider);
    check_calls(&server, &consumer)?;

    let primitive_ids = builtin.tables["functions"]
        .keys()
        .map(String::as_str)
        .collect();
    let primitives = primitive_contracts::resolve(
        builtin,
        &primitive_ids,
        &BTreeMap::new(),
        native::LINUX_X86_64,
    )?;
    let ids: BTreeSet<_> = functions.keys().map(String::as_str).collect();
    // The production resolver checks primitive and caller contract pins,
    // target scope, native source operand order, continuation profiles,
    // trap fallback, and the outcome's operation and signature constraints.
    let resolved = resolve_with_registry(package, &ids, &ids, &primitives, |_| Some(&registry))?;
    if !resolved.missing.is_empty()
        || resolved.rows.len() != ids.len()
        || resolved.rows.iter().any(|row| row["status"] != "ASSUMED")
    {
        return Err(validation("unresolved historical syscall boundary"));
    }

    let mut bindings = Server::native_catalog(&consumer)?;
    if bindings.len() != package.tables["bindings"].len()
        || bindings.len() != package.tables["interfaces"].len()
    {
        return Err(validation(
            "unexpected historical syscall binding or interface",
        ));
    }
    let mut witnesses = BTreeMap::new();
    for (id, entry) in registry.wrappers {
        let Entry::Recorded {
            syscall,
            number,
            outcome,
            primitive_implementation_hash,
            provided_contract_hash,
            ..
        } = entry
        else {
            return Err(validation("revoked syscall boundary"));
        };
        let (mode, trap) = if let Outcome::DedicatedContinuation { mode, .. } = &outcome {
            (mode.profile().0, mode.trap().map(str::to_owned))
        } else {
            let binding = bindings
                .remove(&format!("syscalls.{syscall}"))
                .ok_or_else(|| validation(format!("missing syscall interface for {syscall}")))?;
            let (scope, selected) = binding.select(native::LINUX_X86_64, functions)?;
            if scope != native::LINUX_X86_64
                || selected != id
                || binding.pin.required_contract_hash != provided_contract_hash
            {
                return Err(validation(format!(
                    "syscall binding mismatch for {syscall}"
                )));
            }
            ("ordinary", None)
        };
        // The resolver can also accept a registered archive. This exercise
        // requires the current primitive implementations named by the facts.
        if !primitive_ids.contains(primitive_implementation_hash.as_str())
            || trap
                .as_deref()
                .is_some_and(|pin| !primitive_ids.contains(pin))
        {
            return Err(validation(
                "historical syscall uses an archived primitive alias",
            ));
        }
        let signature = package
            .function_signature(&functions[&id])
            .map_err(validation)?;
        let parameters = signature.typed["parameters"]
            .as_array()
            .ok_or_else(|| validation("missing syscall parameters"))?
            .iter()
            .map(|p| {
                let name = p["name"]
                    .as_str()
                    .ok_or_else(|| validation("missing parameter name"))?;
                let kind = p["type"]
                    .as_str()
                    .ok_or_else(|| validation("missing parameter type"))?;
                Ok((name.into(), kind.into()))
            })
            .collect::<Result<Vec<_>>>()?;
        witnesses.insert(
            id,
            Witness {
                syscall,
                number,
                mode,
                parameters,
                primitive: primitive_implementation_hash,
                trap,
                outcome: serde_json::to_value(outcome)?,
            },
        );
    }
    if !bindings.is_empty() {
        return Err(validation("unexpected syscall bindings"));
    }
    Ok(witnesses)
}

/// Rehearse rekeying only the ADR-059 facts in memory. The caller has
/// compared the two ASTs and verified both selected builtin implementations.
/// Neither a returned digest nor this temporary table authorizes publication.
pub(crate) fn candidate_catalog(
    package: &Package,
    identities: &BTreeMap<String, Value>,
    selected: &BTreeMap<String, String>,
) -> Result<String> {
    let rules = package
        .tables
        .get("contract_rules")
        .ok_or_else(|| validation("missing syscall rules"))?;
    let source = Registry::from_rules(rules)?
        .ok_or_else(|| validation("missing trusted source syscall catalog"))?;
    program("syscalls", package)?;
    let functions = &package.tables["functions"];
    if source.wrappers.len() != rules.len()
        || !source.wrappers.keys().eq(functions.keys())
        || !source.wrappers.keys().eq(identities.keys())
    {
        return Err(validation("incomplete syscall catalog mapping"));
    }

    let selected_pin = |name| -> Result<&String> {
        let pin = selected
            .get(name)
            .ok_or_else(|| validation("missing selected builtin pin"))?;
        llmlang_spg::check_hash(pin).map_err(validation)?;
        if source.legacy_builtin_implementations.contains_key(pin)
            || source
                .legacy_builtin_implementations
                .values()
                .any(|old| old == pin)
        {
            return Err(validation("historical builtin pin in candidate catalog"));
        }
        Ok(pin)
    };
    let syscall = selected_pin("builtin.syscall")?;
    let trap = selected_pin("builtin.trap")?;
    if syscall == trap || selected.len() != 2 {
        return Err(validation("ambiguous selected builtin pins"));
    }

    // Boundary contracts contain exactly one rule. Their identities must
    // follow the substituted fact. A wrapper's *provided* contract stays
    // unchanged and remains a separate input to its implementation hash.
    let mut candidate = Package::empty(package.manifest.clone());
    let mut traps = 0;
    for row in rules.values() {
        let mut rule = row.clone();
        let old = &row["predicate"]["syscall_boundary"];
        let id = old["implementation_hash"]
            .as_str()
            .ok_or_else(|| validation("missing wrapper pin"))?;
        let wrapper = &functions[id];
        let identity = &identities[id];
        let body = identity["body_hash"]
            .as_str()
            .ok_or_else(|| validation("missing wrapper BodyHash"))?;
        let signature = wrapper["function_signature_hash"]
            .as_str()
            .ok_or_else(|| validation("missing signature"))?;
        let Some(Entry::Recorded {
            provided_contract_hash,
            outcome,
            ..
        }) = source.wrappers.get(id)
        else {
            return Err(validation("expected a registered wrapper"));
        };
        let (arch, os) = llmlang_spg::target_scope(wrapper).map_err(validation)?;
        let new_id = llmlang_spg::semantic_identity::implementation_hash(
            signature,
            body,
            provided_contract_hash,
            arch,
            os,
        )
        .map_err(validation)?;
        if (arch, os) != native::LINUX_X86_64
            || wrapper["provided_contract_hash"] != *provided_contract_hash
            || identity["impl_hash"] != new_id
            || functions.contains_key(&new_id)
        {
            return Err(validation(
                "candidate syscall implementation identity mismatch",
            ));
        }
        let fact = &mut rule["predicate"]["syscall_boundary"];
        fact["implementation_hash"] = Value::String(new_id);
        fact["legacy_builtin_implementations"] = serde_json::json!({});
        fact["entry"]["primitive_implementation_hash"] = Value::String(syscall.clone());
        if let Outcome::DedicatedContinuation { mode, .. } = outcome {
            if mode.trap().is_some() {
                fact["entry"]["outcome"]["mode"]["trap_implementation_hash"] =
                    Value::String(trap.clone());
                traps += 1;
            }
        }
        super::validate_rule(&rule["predicate"])?;
        let mut contract = package.tables["contracts"]
            .get(
                row["contract_hash"]
                    .as_str()
                    .ok_or_else(|| validation("missing boundary contract"))?,
            )
            .cloned()
            .ok_or_else(|| validation("unknown boundary contract"))?;
        let fields = rule
            .as_object_mut()
            .ok_or_else(|| validation("invalid boundary rule"))?;
        fields.remove("contract_hash");
        fields.remove("rule_hash");
        let rule_id = changes::rule_identity(&rule)?;
        let contract_id = changes::contract_identity(
            &package.manifest,
            "function",
            &Value::Null,
            std::iter::once(&rule_id),
        )?;
        contract["contract_hash"] = Value::String(contract_id.clone());
        rule["contract_hash"] = Value::String(contract_id.clone());
        rule["rule_hash"] = Value::String(rule_id.clone());
        let key = format!("{contract_id}:{rule_id}");
        if candidate
            .tables
            .get_mut("contracts")
            .unwrap()
            .insert(contract_id, contract)
            .is_some()
            || candidate
                .tables
                .get_mut("contract_rules")
                .unwrap()
                .insert(key, rule)
                .is_some()
        {
            return Err(validation("colliding candidate boundary identities"));
        }
    }
    if traps != 1 {
        return Err(validation("expected one signal restorer trap"));
    }
    changes::check_definition_identities(&candidate)?;
    let rebuilt = &candidate.tables["contract_rules"];
    let catalog =
        Registry::catalog(rebuilt)?.ok_or_else(|| validation("empty candidate catalog"))?;
    match Registry::from_rules(rebuilt) {
        Err(error) if error.message == "untrusted package syscall contracts" => {
            crate::hash(&catalog)
        }
        Err(error) => Err(error),
        Ok(_) => Err(validation("candidate syscall catalog unexpectedly trusted")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn package(name: &str) -> Package {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../packages")
            .join(name);
        Server::load_snapshot(&path).unwrap().0.package()
    }

    #[test]
    fn rekey_requires_complete_fresh_identities_and_a_trusted_source() {
        let mut source = package("syscalls");
        let mut ids = BTreeMap::new();
        let mut selected = BTreeMap::new();
        let reject = |source: &Package, ids: &_, selected: &_| {
            candidate_catalog(source, ids, selected)
                .unwrap_err()
                .message
        };
        assert_eq!(
            reject(&source, &ids, &selected),
            "incomplete syscall catalog mapping"
        );
        // A full list of exact historical IDs still cannot provide the
        // required new identities. No new catalog need be trusted to test this.
        for id in source.tables["functions"].keys() {
            ids.insert(
                id.clone(),
                serde_json::json!({"body_hash": id, "impl_hash": id}),
            );
        }
        let registry = Registry::from_rules(&source.tables["contract_rules"])
            .unwrap()
            .unwrap();
        for (role, old) in ["builtin.syscall", "builtin.trap"]
            .into_iter()
            .zip(registry.legacy_builtin_implementations.keys())
        {
            selected.insert(role.to_owned(), old.clone());
        }
        assert_eq!(
            reject(&source, &ids, &selected),
            "historical builtin pin in candidate catalog"
        );
        selected.insert("builtin.syscall".into(), "11".repeat(32));
        selected.insert("builtin.trap".into(), "22".repeat(32));
        assert_eq!(
            reject(&source, &ids, &selected),
            "candidate syscall implementation identity mismatch"
        );
        let row = source
            .tables
            .get_mut("contract_rules")
            .unwrap()
            .values_mut()
            .next()
            .unwrap();
        row["predicate"]["syscall_boundary"]["entry"]["number"] = serde_json::json!(u16::MAX);
        assert_eq!(
            reject(&source, &ids, &selected),
            "untrusted package syscall contracts"
        );
    }

    #[test]
    fn historical_syscalls_cover_every_registered_mode() {
        let rows = historical(&package("syscalls"), &package("builtin")).unwrap();
        assert_eq!(rows.len(), 358);
        assert_eq!(rows.values().filter(|w| w.mode == "ordinary").count(), 355);
        for (number, name) in [(15, "rt_sigreturn"), (58, "vfork"), (335, "uretprobe")] {
            let w = rows.values().find(|w| w.number == number).unwrap();
            assert_eq!(w.mode, name);
            assert_eq!(w.syscall, name);
            assert_eq!(w.outcome["kind"], "dedicated_continuation");
            assert_eq!(w.trap.is_some(), number == 15);
        }
        let read = rows.values().find(|w| w.number == 0).unwrap();
        assert_eq!(read.syscall, "read");
        assert_eq!(read.parameters[1].1, "WriteBuffer<count>");
        assert_eq!(read.outcome["kind"], "byte_count");
    }

    #[test]
    fn historical_syscalls_reject_missing_extra_and_forged_wrappers() {
        let mut consumer = package("syscalls");
        let builtin = package("builtin");
        let (id, row) = consumer
            .tables
            .get_mut("functions")
            .unwrap()
            .pop_first()
            .unwrap();
        assert!(historical(&consumer, &builtin).is_err());
        consumer
            .tables
            .get_mut("functions")
            .unwrap()
            .insert(id.clone(), row.clone());
        let extra = "ff".repeat(32);
        let mut forged = row;
        forged["impl_hash"] = Value::String(extra.clone());
        consumer
            .tables
            .get_mut("functions")
            .unwrap()
            .insert(extra.clone(), forged);
        assert!(historical(&consumer, &builtin).is_err());
        let functions = consumer.tables.get_mut("functions").unwrap();
        functions.remove(&extra);
        // Keep the approved registry, signature, contracts and pins, but change the source.
        let vfork = functions
            .values_mut()
            .find(|row| {
                row["canonical_body"]
                    .as_str()
                    .is_some_and(|body| body.contains("builtin::syscall(58)"))
            })
            .unwrap();
        vfork["canonical_body"] = Value::String("{ builtin::syscall(57) }".into());
        assert!(historical(&consumer, &builtin).is_err());
    }

    #[test]
    fn historical_syscalls_require_fresh_provider_and_caller_evidence() {
        let mut consumer = package("syscalls");
        let mut builtin = package("builtin");
        let call = consumer
            .tables
            .get_mut("verification_obligations")
            .unwrap()
            .values_mut()
            .find(|row| row["kind"] == "call_compatibility")
            .unwrap();
        call["verification_context_hash"] = Value::String("00".repeat(32));
        let error = historical(&consumer, &builtin).unwrap_err();
        assert!(
            error
                .message
                .contains("stale historical syscall call obligations"),
            "{error}"
        );

        let syscall = builtin
            .tables
            .get_mut("functions")
            .unwrap()
            .values_mut()
            .find(|row| {
                row["canonical_body"]
                    .as_str()
                    .is_some_and(|body| body.contains("builtin__syscall("))
            })
            .unwrap();
        // Keep the exact ImplHash and contract pin while swapping two arguments.
        syscall["canonical_body"] = Value::String(
            "{ builtin__syscall(number, arg1, arg0, arg2, arg3, arg4, arg5) }".into(),
        );
        assert!(historical(&package("syscalls"), &builtin).is_err());
    }
}
