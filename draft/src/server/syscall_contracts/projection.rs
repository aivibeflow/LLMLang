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
