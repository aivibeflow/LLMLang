//! Read the current historical syscall package through its own verification path.
//! These witnesses carry ADR-059 assumptions. They are not unified ASTs, new
//! catalog registrations or evidence that the kernel satisfies the contracts.

use super::{native, primitive_contracts, resolve_with_registry, Entry, Outcome, Registry};
use crate::{changes, snapshot_id, validation, Package, Program, Result, Server};
use llmlang_spg::semantic_identity::SemanticFunction;
use serde_json::{json, Value};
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

// These are test vectors for the two exact sets of facts in U124.
// Only the source belongs to the verifier's trusted registry.
const SOURCE_DIGEST: &str = "83cc4698bcb6d70cb5e9d2392e4235a07fbb275f1e264e82de9470f0ff0fcb04";
const CANDIDATE_DIGEST: &str = "ee7aabb6ed13e278a3ac778a406e1f63f396d1e318c575b7ffa4c6e04241ff3d";

fn source_catalog(
    package: &Package,
    functions: &BTreeMap<String, SemanticFunction>,
    selected: &BTreeMap<String, String>,
) -> Result<Registry> {
    let rules = package
        .tables
        .get("contract_rules")
        .ok_or_else(|| validation("missing syscall rules"))?;
    let source = Registry::from_rules(rules)?
        .ok_or_else(|| validation("missing trusted source syscall catalog"))?;
    program("syscalls", package)?;
    if source.wrappers.len() != rules.len()
        || !source
            .wrappers
            .keys()
            .eq(package.tables["functions"].keys())
        || !source.wrappers.keys().eq(functions.keys())
    {
        return Err(validation("incomplete syscall catalog mapping"));
    }
    for name in ["builtin.syscall", "builtin.trap"] {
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
    }
    if selected["builtin.syscall"] == selected["builtin.trap"] || selected.len() != 2 {
        return Err(validation("ambiguous selected builtin pins"));
    }
    Ok(source)
}

// The provided contract is separate from the boundary fact. Its identity
// and the wrapper signature must survive the change of body representation.
fn check_wrapper(
    package: &Package,
    id: &str,
    entry: &Entry,
    function: &SemanticFunction,
) -> Result<()> {
    let Entry::Recorded {
        syscall,
        number,
        provided_contract_hash,
        outcome,
        ..
    } = entry
    else {
        return Err(validation("expected a registered wrapper"));
    };
    let wrapper = &package.tables["functions"][id];
    function.validate().map_err(validation)?;
    if llmlang_spg::target_scope(wrapper).map_err(validation)? != native::LINUX_X86_64
        || (function.arch.as_str(), function.os.as_str()) != native::LINUX_X86_64
        || wrapper["function_signature_hash"] != function.function_signature_hash
        || wrapper["provided_contract_hash"] != *provided_contract_hash
        || function.provided_contract_hash != *provided_contract_hash
        || package.tables["functions"].contains_key(&function.impl_hash)
    {
        return Err(validation(
            "candidate syscall implementation identity mismatch",
        ));
    }
    let body = &function.canonical_body["body"];
    let result = if let Outcome::DedicatedContinuation { mode, .. } = outcome {
        let (name, expected, result, _) = mode.profile();
        if name != syscall || expected != *number || body["transfer"]["kind"] != json!(mode)["kind"]
        {
            return Err(validation("wrong dedicated syscall transfer"));
        }
        result
    } else {
        if body["transfer"]["kind"] != "return"
            || !outcome.matches_operation(syscall, *number)
            || !outcome.matches_signature(package, wrapper)?
        {
            return Err(validation("wrong ordinary syscall transfer or outcome"));
        }
        "AbiResult"
    };
    if body["kind"] != "syscall_adapter"
        || body["number_operand"] != *number
        || package
            .function_signature(wrapper)
            .map_err(validation)?
            .typed["result"]
            != result
    {
        return Err(validation("syscall adapter does not match boundary fact"));
    }
    Ok(())
}

fn insert_boundary(candidate: &mut Package, mut rule: Value, mut contract: Value) -> Result<()> {
    super::validate_rule(&rule["predicate"])?;
    let fields = rule
        .as_object_mut()
        .ok_or_else(|| validation("invalid boundary rule"))?;
    fields.remove("contract_hash");
    fields.remove("rule_hash");
    let rule_id = changes::rule_identity(&rule)?;
    let contract_id = changes::contract_identity(
        &candidate.manifest,
        "function",
        &Value::Null,
        std::iter::once(&rule_id),
    )?;
    contract["contract_hash"] = json!(contract_id);
    rule["contract_hash"] = json!(contract_id);
    rule["rule_hash"] = json!(rule_id);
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
    Ok(())
}

/// Re-key one reviewed Linux I/O fact under the active manifest.
pub(crate) fn stage_io_review_rule(
    candidate: &mut Package, historical: &Package, row: &Value,
    function: &SemanticFunction, builtin: &str,
) -> Result<()> {
    let old = &row["predicate"]["syscall_boundary"];
    let operation = (old["entry"]["syscall"].as_str(), old["entry"]["outcome"]["kind"].as_str());
    if !matches!(operation,
        (Some("read" | "write"), Some("byte_count"))
            | (Some("open" | "openat" | "close"), Some("value_range"))
            | (Some("fcntl"), Some("profiled_commands")))
        || function.provided_contract_hash != old["entry"]["provided_contract_hash"]
        || function.canonical_body["body"]["number_operand"] != old["entry"]["number"]
    {
        return Err(validation("I/O review requires the corresponding historical boundary fact"));
    }
    let mut rule = row.clone();
    let fact = &mut rule["predicate"]["syscall_boundary"];
    fact["implementation_hash"] = json!(function.impl_hash);
    fact["legacy_builtin_implementations"] = json!({});
    fact["entry"]["primitive_implementation_hash"] = json!(builtin);
    let contract = row["contract_hash"].as_str()
        .and_then(|hash| historical.tables["contracts"].get(hash))
        .ok_or_else(|| validation("missing historical transfer fact contract"))?;
    insert_boundary(candidate, rule, contract.clone())
}

/// Reproduce the exact approved transfer facts and their rule membership.
pub(crate) fn transfer_review_catalog(candidate: &Package) -> Result<Value> {
    checked_io_catalog(candidate, &["read", "write"], super::UNIFIED_TRANSFER_CATALOG)
}

/// Resolve the approved facts from the linked comparison rows and their
/// re-derived primitive obligations, then compare the conditional models.
pub(crate) fn check_approved_transfer_models(
    linked: &Package, roots: &BTreeSet<&str>, reachable: &BTreeSet<&str>,
    primitives: &primitive_contracts::Boundaries<'_>,
    calls: &crate::obligations::CallsByCaller,
) -> Result<BTreeMap<String, super::ByteTransferPremise>> {
    let mut catalogs = super::Catalogs::default();
    catalogs.insert(&linked.tables["functions"], &linked.tables["contract_rules"])?;
    let matches_body = |row: &Value, name: &str, number, dedicated: Option<&str>| {
        if dedicated.is_some() || !matches!((name, number), ("read", 0) | ("write", 1)) {
            return false;
        }
        let Some(id) = row["impl_hash"].as_str() else { return false };
        SemanticFunction::from_row(id, row).is_ok_and(|function| {
            function.named_text.is_some_and(|text| {
                text.syscall_adapter_body().is_ok_and(|body| body == function.canonical_body)
            }) && function.canonical_body["body"]["number_operand"] == number
        })
    };
    let resolved = super::resolve_bodies(linked, reachable, roots, primitives,
        |wrapper| catalogs.get(wrapper), matches_body)?;
    if !resolved.missing.is_empty() || resolved.rows.len() != roots.len() {
        return Err(validation("approved comparison transfer has no resolved assumption"));
    }
    let mut premises = BTreeMap::new();
    for &wrapper in roots {
        let read = linked.tables["functions"][wrapper]["canonical_body"]["body"]["number_operand"] == 0;
        let premise = resolved.byte_transfer_premise(linked, wrapper, calls.get(wrapper))?
            .ok_or_else(|| validation("missing approved transfer result and buffer model"))?;
        for change_version in [true, false] {
            let mut primitive = calls[wrapper].first().cloned().ok_or_else(|| validation("missing approved primitive edge"))?;
            let binding = primitive.binding.as_mut().ok_or_else(|| validation("missing approved primitive binding"))?;
            if change_version {
                binding.interface.version_hash = "ff".repeat(32);
            }
            binding.provider_inputs_hash = Some(crate::obligations::dependent_provider_inputs(
                &binding.interface.version_hash,
                &if change_version { json!({}) } else { json!({"other:native_package": "ff".repeat(32)}) },
            )?);
            let repinned = BTreeSet::from([primitive]);
            if resolved.byte_transfer_premise(linked, wrapper, Some(&repinned)).is_ok() {
                return Err(validation("transfer evidence accepted a different primitive binding"));
            }
            let mut regenerated = linked.clone();
            let rows = crate::obligations::rows(linked, &BTreeMap::from([(wrapper.into(), repinned.clone())]))?;
            let obligations = regenerated.tables.get_mut("verification_obligations").expect("obligation table");
            obligations.retain(|_, row| row["kind"] != "call_compatibility" || row["caller_impl_hash"] != wrapper);
            obligations.extend(rows);
            let refused = resolved.byte_transfer_premise(&regenerated, wrapper, Some(&repinned))
                .err().ok_or_else(|| validation("regenerated obligation accepted unreviewed builtin inputs"))?;
            if !refused.message.contains("differs from the reviewed provider and builtin selection") {
                return Err(refused);
            }
        }
        if premise.requires_writable_buffer != read || premise.successful_read_prefix != read
            || (premise.buffer_parameter, premise.count_parameter) != (1, 2)
        {
            return Err(validation("approved transfer model changed its buffer role or extent"));
        }
        // The independent bounded oracle uses the ADR-059 ABI words and
        // byte indices. A short result changes only bytes preceding it.
        for requested in [0, 8, 2_147_479_553] {
            for result in [-4096, -4095, -1, 0, 6, 8, 9, 2_147_479_552, 2_147_479_553] {
                let success = result >= 0 && result <= 2_147_479_552 && (result as u64) <= requested;
                let accepted = success || (-4095..=-1).contains(&result);
                let modeled = premise.result.ranges(Some(requested)).iter()
                    .any(|&(first, last)| (first..=last).contains(&result));
                let prefix = resolved.models[wrapper].domain.read_prefix(requested, result);
                if modeled != accepted || prefix.is_some() != (read && success)
                    || (0..8).any(|index| prefix.as_ref().is_some_and(|range| range.contains(&index))
                        != (read && success && index < result as u64))
                {
                    return Err(validation("approved transfer model disagrees with the bounded ABI oracle"));
                }
            }
        }
        premises.insert(wrapper.to_owned(), premise);
    }
    let mut missing = linked.clone();
    missing.tables.get_mut("verification_obligations").expect("obligations table").clear();
    let refused = super::resolve_bodies(&missing, reachable, roots, primitives,
        |wrapper| catalogs.get(wrapper), matches_body)?;
    if refused.missing.len() != roots.len() || !refused.models.is_empty() {
        return Err(validation("approved catalog supplied a result without a primitive call obligation"));
    }
    Ok(premises)
}

/// Load the separately approved descriptor catalog through the same registry.
pub(crate) fn descriptor_review_catalog(candidate: &Package) -> Result<Value> {
    checked_io_catalog(candidate, &["close", "fcntl", "open", "openat"], super::UNIFIED_DESCRIPTOR_CATALOG)
}

/// Replay the approved union when transfers and descriptor operations share a package.
pub(crate) fn combined_io_review_catalog(transfer: &Package, descriptor: &Package) -> Result<Value> {
    let mut combined = transfer.clone();
    for table in ["functions", "contract_rules", "contracts"] {
        combined.tables.get_mut(table).expect("Linux I/O review table")
            .extend(descriptor.tables[table].clone());
    }
    checked_io_catalog(&combined, &["read", "write", "close", "fcntl", "open", "openat"], super::UNIFIED_IO_CATALOG)
}

/// Compare rule membership and replay the production digest gate.
fn checked_io_catalog(candidate: &Package, operations: &[&str], approved: &str) -> Result<Value> {
    changes::check_definition_identities(candidate)?;
    let rules = &candidate.tables["contract_rules"];
    let names: BTreeSet<_> = rules.values().filter_map(|row| {
        row["predicate"]["syscall_boundary"]["entry"]["syscall"].as_str()
    }).collect();
    if rules.len() != operations.len() || names != operations.iter().copied().collect() {
        return Err(validation("unexpected approved Linux I/O catalog membership"));
    }
    let catalog = Registry::catalog(rules)?.ok_or_else(|| validation("empty transfer review catalog"))?;
    let digest = crate::hash(&catalog)?;
    if digest != approved {
        return Err(validation("active Linux I/O facts differ from their approved catalog"));
    }
    super::Catalogs::default().insert(&candidate.tables["functions"], rules)?;
    Ok(json!({
        "digest": digest,
        "status": "approved",
        "contracts": candidate.tables["contracts"],
        "contract_rules": rules,
    }))
}

/// Reject incomplete or changed transfer facts at the production catalog gate.
pub(crate) fn check_transfer_catalog_mutations(candidate: &Package) -> Result<()> {
    let exact = &candidate.tables["contract_rules"];
    let read_key = exact.iter().find_map(|(key, row)| {
        (row["predicate"]["syscall_boundary"]["entry"]["syscall"] == "read").then_some(key)
    }).ok_or_else(|| validation("missing read assumption control"))?;
    let mut incomplete = exact.clone();
    incomplete.remove(read_key);

    let mut different_provider = exact.clone();
    different_provider.get_mut(read_key).expect("read rule")["predicate"]["syscall_boundary"]
        ["entry"]["primitive_implementation_hash"] = json!("ff".repeat(32));

    let mut different_bound = exact.clone();
    different_bound.get_mut(read_key).expect("read rule")["predicate"]["syscall_boundary"]
        ["entry"]["outcome"]["max_success"] = json!(8);

    for rules in [incomplete, different_provider, different_bound] {
        match super::Catalogs::default().insert(&candidate.tables["functions"], &rules) {
            Err(error) if error.message == "untrusted package syscall contracts" => {}
            _ => return Err(validation("changed read/write assumptions passed the catalog gate")),
        }
    }
    Ok(())
}

/// Keep the recorded fcntl command scope tied to the approved digest.
pub(crate) fn check_descriptor_catalog_mutation(candidate: &Package) -> Result<()> {
    let mut changed = candidate.tables["contract_rules"].clone();
    let commands = changed.values_mut()
        .find(|row| row["predicate"]["syscall_boundary"]["entry"]["syscall"] == "fcntl")
        .and_then(|row| row.pointer_mut("/predicate/syscall_boundary/entry/outcome/groups"))
        .and_then(Value::as_array_mut)
        .and_then(|groups| groups.iter_mut().find_map(|group| {
            group["commands"].as_object_mut().filter(|commands| commands.contains_key("F_DUPFD_CLOEXEC"))
        }))
        .ok_or_else(|| validation("missing fcntl command for catalog control"))?;
    commands.remove("F_DUPFD_CLOEXEC");
    match super::Catalogs::default().insert(&candidate.tables["functions"], &changed) {
        Err(error) if error.message == "untrusted package syscall contracts" => Ok(()),
        _ => Err(validation("changed descriptor assumptions passed the catalog gate")),
    }
}

/// Rehearse rekeying only the ADR-059 facts in memory. The caller has
/// compared the two ASTs and verified both selected builtin implementations.
pub(crate) fn candidate_catalog(
    package: &Package,
    functions: &BTreeMap<String, SemanticFunction>,
    selected: &BTreeMap<String, String>,
) -> Result<Package> {
    let source = source_catalog(package, functions, selected)?;
    let mut candidate = Package::empty(package.manifest.clone());
    for row in package.tables["contract_rules"].values() {
        let id = row["predicate"]["syscall_boundary"]["implementation_hash"]
            .as_str()
            .ok_or_else(|| validation("missing wrapper pin"))?;
        let function = &functions[id];
        check_wrapper(package, id, &source.wrappers[id], function)?;
        let mut rule = row.clone();
        let fact = &mut rule["predicate"]["syscall_boundary"];
        fact["implementation_hash"] = json!(function.impl_hash);
        fact["legacy_builtin_implementations"] = json!({});
        fact["entry"]["primitive_implementation_hash"] = json!(selected["builtin.syscall"]);
        if let Some(trap) = fact.pointer_mut("/entry/outcome/mode/trap_implementation_hash") {
            *trap = json!(selected["builtin.trap"]);
        }
        let contract = package.tables["contracts"]
            .get(
                row["contract_hash"]
                    .as_str()
                    .ok_or_else(|| validation("missing boundary contract"))?,
            )
            .cloned()
            .ok_or_else(|| validation("unknown boundary contract"))?;
        insert_boundary(&mut candidate, rule, contract)?;
    }
    Ok(candidate)
}

/// Reverse the substitution by following actual candidate rule edges. Check
/// every field against the original rows, including source links, effects and
/// provenance. A matching digest grants no permission to use this catalog.
pub(crate) fn audit_catalog(
    package: &Package,
    candidate: &Package,
    functions: &BTreeMap<String, SemanticFunction>,
    selected: &BTreeMap<String, String>,
) -> Result<String> {
    let source = source_catalog(package, functions, selected)?;
    let originals = &package.tables["contract_rules"];
    let catalog =
        Registry::catalog(originals)?.ok_or_else(|| validation("empty source catalog"))?;
    if crate::hash(&catalog)? != SOURCE_DIGEST {
        return Err(validation("unexpected source syscall catalog"));
    }
    if candidate.manifest != package.manifest
        || !llmlang_spg::valid_table_layout(&candidate.tables)
        || candidate.tables["contracts"].len() != functions.len()
        || candidate.tables["contract_rules"].len() != functions.len()
    {
        return Err(validation("incorrect candidate boundary inventory"));
    }
    changes::check_definition_identities(candidate)?;

    let mut reverse = BTreeMap::new();
    for row in originals.values() {
        let id = row["predicate"]["syscall_boundary"]["implementation_hash"]
            .as_str()
            .unwrap();
        let function = &functions[id];
        check_wrapper(package, id, &source.wrappers[id], function)?;
        if reverse.insert(function.impl_hash.as_str(), row).is_some() {
            return Err(validation("duplicate candidate wrapper"));
        }
    }
    let rebuilt = &candidate.tables["contract_rules"];
    let mut contracts = BTreeSet::new();
    let mut traps = 0;
    for rule in rebuilt.values() {
        let new_id = rule["predicate"]["syscall_boundary"]["implementation_hash"]
            .as_str()
            .ok_or_else(|| validation("missing candidate implementation"))?;
        let original = reverse
            .remove(new_id)
            .ok_or_else(|| validation("unmatched candidate implementation"))?;
        let old = &original["predicate"]["syscall_boundary"];
        let contract = rule["contract_hash"].as_str().unwrap();
        let original_contract = original["contract_hash"].as_str().unwrap();
        let mut restored_contract = candidate.tables["contracts"]
            .get(contract)
            .cloned()
            .ok_or_else(|| validation("orphan candidate rule"))?;
        restored_contract["contract_hash"] = json!(original_contract);
        if !contracts.insert(contract)
            || package.tables["contracts"].get(original_contract) != Some(&restored_contract)
        {
            return Err(validation("candidate boundary contract mismatch"));
        }
        let mut restored = rule.clone();
        restored["contract_hash"] = original["contract_hash"].clone();
        restored["rule_hash"] = original["rule_hash"].clone();
        let fact = &mut restored["predicate"]["syscall_boundary"];
        if fact["legacy_builtin_implementations"] != json!({})
            || fact["entry"]["primitive_implementation_hash"] != selected["builtin.syscall"]
        {
            return Err(validation("candidate syscall pin or alias mismatch"));
        }
        fact["implementation_hash"] = old["implementation_hash"].clone();
        fact["legacy_builtin_implementations"] = old["legacy_builtin_implementations"].clone();
        fact["entry"]["primitive_implementation_hash"] =
            old["entry"]["primitive_implementation_hash"].clone();
        let trap = &old["entry"]["outcome"]["mode"]["trap_implementation_hash"];
        if !trap.is_null() {
            let pin = fact
                .pointer_mut("/entry/outcome/mode/trap_implementation_hash")
                .ok_or_else(|| validation("missing candidate trap pin"))?;
            if *pin != selected["builtin.trap"] {
                return Err(validation("candidate trap pin mismatch"));
            }
            *pin = trap.clone();
            traps += 1;
        }
        if restored != *original {
            return Err(validation("candidate changed the recorded syscall fact"));
        }
    }
    if !reverse.is_empty() || traps != 1 {
        return Err(validation("incomplete syscall boundary correspondence"));
    }
    let catalog =
        Registry::catalog(rebuilt)?.ok_or_else(|| validation("empty candidate catalog"))?;
    let digest = crate::hash(&catalog)?;
    if digest != CANDIDATE_DIGEST {
        return Err(validation(format!("unexpected candidate syscall catalog {digest}")));
    }
    match Registry::from_rules(rebuilt) {
        Err(error) if error.message == "untrusted package syscall contracts" => Ok(digest),
        Err(error) => Err(error),
        Ok(_) => Err(validation("candidate syscall catalog unexpectedly trusted")),
    }
}

/// Exercise the existing domain resolver against the audited test vector.
/// The real registry must still report every new identity as unsupported.
/// No registry or assumption object escapes the comparison.
pub(crate) fn replay_boundaries(
    linked: &Package,
    roots: &BTreeSet<&str>,
    reachable: &BTreeSet<&str>,
    primitives: &primitive_contracts::Boundaries<'_>,
) -> Result<()> {
    let rules = &linked.tables["contract_rules"];
    let catalog = Registry::catalog(rules)?.ok_or_else(|| validation("missing candidate facts"))?;
    if crate::hash(&catalog)? != CANDIDATE_DIGEST {
        return Err(validation("changed syscall catalog in the linked view"));
    }
    let registry: Registry = serde_json::from_value(catalog)?;
    if !registry
        .wrappers
        .keys()
        .map(String::as_str)
        .eq(roots.iter().copied())
    {
        return Err(validation(
            "syscall roots do not cover the candidate catalog",
        ));
    }
    let mut trusted = super::Catalogs::default();
    if trusted.insert(&linked.tables["functions"], rules).is_ok() {
        return Err(validation(
            "unapproved syscall facts reached the production registry",
        ));
    }
    let denied = super::resolve(linked, reachable, roots, primitives, &trusted)?;
    if denied.missing.len() != roots.len() || !denied.models.is_empty() {
        return Err(validation("unapproved boundary produced a usable model"));
    }
    let resolved = super::resolve_bodies(
        linked,
        reachable,
        roots,
        primitives,
        |_| Some(&registry),
        |row, _, number, dedicated| {
            let body = &row["canonical_body"]["body"];
            body["kind"] == "syscall_adapter"
                && body["number_operand"] == number
                && (body["transfer"]["kind"] != "return") == dedicated.is_some()
                && llmlang_spg::canonical_ast::syscall_adapter::call_sites(body).is_ok()
        },
    )?;
    if !resolved.missing.is_empty()
        || resolved.rows.len() != roots.len()
        || resolved.rows.iter().any(|row| row["status"] != "ASSUMED")
    {
        return Err(validation(
            "incomplete candidate syscall boundary resolution",
        ));
    }
    let trap = primitives
        .rows
        .iter()
        .find(|r| r["primitive"] == "builtin__trap")
        .and_then(|r| r["primitive_contract_hash"].as_str())
        .ok_or_else(|| validation("missing primitive trap contract"))?;
    for row in &resolved.rows {
        let fact = &row["syscall_contract"];
        let expected = (fact["entry"]["number"] == 15).then_some(trap);
        let digest = crate::hash(&(
            super::SCHEMA,
            &row["target"],
            &row["implementation_hash"],
            &row["primitive_contract_hash"],
            fact,
        ))?;
        if fact.get("trap_primitive_contract_hash") != expected.map(Value::from).as_ref()
            || row["syscall_contract_hash"] != format!("sha256:{digest}")
        {
            return Err(validation(
                "wrong syscall assumption or trap contract identity",
            ));
        }
    }
    Ok(())
}

pub(crate) fn test_catalog_mutations(
    package: &Package,
    candidate: &Package,
    functions: &BTreeMap<String, SemanticFunction>,
    selected: &BTreeMap<String, String>,
) -> Result<()> {
    let reject = |changed: &Package| {
        audit_catalog(package, changed, functions, selected)
            .unwrap_err()
            .message
    };
    let mut changed = candidate.clone();
    let key = changed.tables["contract_rules"]
        .iter()
        .find(|(_, r)| r["predicate"]["syscall_boundary"]["entry"]["number"] == 15)
        .unwrap()
        .0
        .clone();
    let rule = changed
        .tables
        .get_mut("contract_rules")
        .unwrap()
        .remove(&key)
        .unwrap();
    assert_eq!(reject(&changed), "incorrect candidate boundary inventory");
    let rules = changed.tables.get_mut("contract_rules").unwrap();
    rules.insert("stale".into(), rule.clone());
    assert!(reject(&changed).contains("invalid rule identity"));
    changed
        .tables
        .get_mut("contract_rules")
        .unwrap()
        .remove("stale");
    let contract = changed
        .tables
        .get_mut("contracts")
        .unwrap()
        .remove(rule["contract_hash"].as_str().unwrap())
        .unwrap();
    // Valid new rule and contract keys must not hide a changed fact.
    for (path, value, reason) in [
        (
            "/implementation_hash",
            json!("00".repeat(32)),
            "unmatched candidate implementation",
        ),
        (
            "/legacy_builtin_implementations",
            package.tables["contract_rules"].values().next().unwrap()["predicate"]
                ["syscall_boundary"]["legacy_builtin_implementations"]
                .clone(),
            "candidate syscall pin or alias mismatch",
        ),
        (
            "/entry/outcome/mode/trap_implementation_hash",
            json!(selected["builtin.syscall"]),
            "candidate trap pin mismatch",
        ),
        (
            "/entry/primitive_implementation_hash",
            json!(selected["builtin.trap"]),
            "candidate syscall pin or alias mismatch",
        ),
        (
            "/entry/sources",
            json!(["different declaration"]),
            "candidate changed the recorded syscall fact",
        ),
    ] {
        let mut altered = changed.clone();
        let mut row = rule.clone();
        *row["predicate"]["syscall_boundary"]
            .pointer_mut(path)
            .unwrap() = value;
        insert_boundary(&mut altered, row, contract.clone())?;
        assert_eq!(reject(&altered), reason);
    }
    let mut wrong = functions.clone();
    let f = wrong.values_mut().next().unwrap();
    f.body_hash = "00".repeat(32);
    assert!(audit_catalog(package, candidate, &wrong, selected).is_err());
    let mut swapped = functions.clone();
    let id = |n: u16| {
        functions
            .iter()
            .find(|(_, f)| f.canonical_body["body"]["number_operand"] == n)
            .unwrap()
            .0
    };
    let (a, b) = (id(39), id(110)); // getpid and getppid have the same prototype.
    swapped.insert(a.clone(), functions[b].clone());
    swapped.insert(b.clone(), functions[a].clone());
    assert_eq!(
        audit_catalog(package, candidate, &swapped, selected)
            .unwrap_err()
            .message,
        "syscall adapter does not match boundary fact"
    );
    Ok(())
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
                SemanticFunction {
                    impl_hash: id.clone(),
                    body_hash: id.clone(),
                    function_signature_hash: id.clone(),
                    provided_contract_hash: id.clone(),
                    canonical_body: Value::Null,
                    named_text: None,
                    arch: "x86_64".into(),
                    os: "linux".into(),
                },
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
        assert!(candidate_catalog(&source, &ids, &selected).is_err());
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
        let write = rows.values().find(|w| w.number == 1).unwrap();
        assert_eq!(write.parameters[1].1, "ReadBuffer<count>");
        for witness in [read, write] {
            let fact: Outcome = serde_json::from_value(witness.outcome.clone()).unwrap();
            let domain = fact.return_domain(&witness.syscall, witness.number);
            let ranges = domain.ranges(Some(8));
            assert_eq!(ranges, [(-4095, -1), (0, 8)]);
            let admits = |result| ranges.iter().any(|(lower, upper)| (*lower..=*upper).contains(&result));
            assert!(admits(-9) && admits(0) && admits(6) && admits(8));
            assert!(!admits(9), "request 8 cannot succeed with 9 bytes");
            assert_eq!(domain.ranges(Some(0)), [(-4095, -1), (0, 0)]);
        }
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
