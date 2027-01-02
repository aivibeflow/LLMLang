//! ADR-070 over the same closed scalar closure that compile_context replays.
//! Only the retained public premise crosses a package call. An exact direct
//! edge may use the selected checked body when no summary was requested.
use super::*;
use llmlang_spg::{scheduling::SchedulingClause as Bound, SchedulingExclusionCheck as Check};

pub(super) fn bound(owner: &Program, contract: &str) -> Result<Option<Bound>> {
    let mut rules = owner.tables["contract_rules"]
        .values()
        .filter(|row| row["contract_hash"] == contract && row["kind"] == "scheduling_effects");
    let Some(rule) = rules.next() else {
        return Ok(None);
    };
    if rules.next().is_some() {
        return Err(validation("duplicate scheduling_effects rule"));
    }
    let mask = rule["predicate"]["scheduling_effects"]["allowed_mask"]
        .as_u64()
        .and_then(|v| u32::try_from(v).ok())
        .ok_or_else(|| validation("invalid scheduling mask"))?;
    Ok(Some(Bound::from_mask(mask).map_err(validation)?))
}

pub(super) fn subset(required: Bound, provided: Option<Bound>, site: &str) -> Result<()> {
    match required.check_provider(provided) {
        Check::Satisfied => Ok(()),
        Check::Disallowed(mask) | Check::Unresolved(mask) => {
            let names = llmlang_spg::scheduling::EFFECTS
                .iter()
                .filter(|(_, bit)| mask & bit != 0)
                .map(|(name, _)| *name)
                .collect::<Vec<_>>();
            Err(validation(format!(
                "scheduling_effects at {site}: {} bound conflicts with {required}: {names:?}",
                if provided.is_some() {
                    "wider"
                } else {
                    "missing"
                }
            )))
        }
    }
}

pub(in crate::dependency_upgrade) fn check_public(
    owner: &Program,
    call: &PackageCall,
    provider: &Program,
    public: &str,
) -> Result<()> {
    if let Some(required) = bound(owner, &call.required_contract_hash)? {
        subset(
            required,
            bound(provider, public)?,
            &call.qualified_interface,
        )?;
    }
    Ok(())
}

// No scheduling exclusion for implicit helpers is inferred from the
// absence of a call in the IR. Restrict this route to scalar control,
// comparisons, value transfer and explicitly linked scalar calls.
fn closed(value: &Value) -> Result<()> {
    if let Some(items) = value.as_array() {
        if let Some(tag) = items.first().and_then(Value::as_str) {
            match tag {
                "return" | "let" | "assign" | "if" | "var" | "bool" | "i8" | "u8" | "i16"
                | "u16" | "i32" | "u32" | "i64" | "u64" => (),
                // scalar_source::compile emits a direct Err variant, without
                // a helper, unwinding, or a cancellation checkpoint.
                "fail" if items.len() == 2 && matches!(items[1].as_str(),
                    Some("InvalidInput" | "DivisionByZero" | "ArithmeticOverflow")) => (),
                "bin"
                    if matches!(
                        items.get(1).and_then(Value::as_str),
                        Some("==" | "!=" | "<" | "<=" | ">" | ">=" | "&&" | "||")
                    ) =>
                {
                    ()
                }
                _ => return Err(validation(format!("unproved scheduling helper for {tag}"))),
            }
        }
        for item in items {
            closed(item)?;
        }
    } else if value.is_object() {
        if value.get("callee_impl_hash").is_none() && value.get("package_call").is_none() {
            return Err(validation("unknown scheduling operation"));
        }
        closed(&value["arguments"])?;
    }
    Ok(())
}

pub(super) fn enforce(
    facts: &SourceEffects,
    server: &Server,
    program: &Program,
    root: &str,
    target: native::Target<'_>,
    owner: &Program,
    pin: &str,
    replacement: Option<&Program>,
) -> Result<()> {
    let Some(required) = bound(owner, pin)? else {
        return Ok(());
    };
    if facts.startup.is_some()
        || facts.features.contains("lang.recursion")
        || !matches!(facts.scheduling_scope, "typed_scalar_source" | "typed_stackful_tail")
    {
        return Err(validation(
            "unproved scheduling effects for startup, recursion or cleanup",
        ));
    }
    let deps = facts.selected_dependencies(server, program, replacement)?;
    // Validate each provider under its own declaration first. A wider
    // public bound is never substituted for a narrower implementation
    // obligation, or vice versa. Resolve every independent body even
    // when the required mask permits all effects.
    let provided = &program.tables["functions"][root]["provided_contract_hash"];
    let own = bound(
        program,
        provided
            .as_str()
            .ok_or_else(|| validation("missing provided contract"))?,
    )?;
    // Even an unrestricted declaration cannot license a blocking call in
    // a coroutine. Compare public declarations at their original strength.
    let mut limit = own.unwrap_or(required);
    if facts.scheduling_scope == "typed_stackful_tail" {
        limit = limit.in_coroutine();
    }
    let mut pending = vec![(program, root.to_owned(), limit)];
    let mut comparisons = vec![(required, own, root.to_owned(), None)];
    let mut selections = Vec::new();
    let mut checked = BTreeSet::new();
    while let Some((current, id, limit)) = pending.pop() {
        if !checked.insert((current.name.as_str(), id.clone(), limit.allowed_mask())) {
            continue;
        }
        let row = &current.tables["functions"][&id];
        // The closed application projection checks the exact forwarding
        // consumer and target contract. Never inline a tighter private
        // target as a substitute for a missing callback premise.
        let application =
            llmlang_spg::checked_callback::Application::from_body(&row["canonical_body"])
                .map_err(validation)?;
        let body = unified_source::proof_ir(&current.package(), row)?;
        closed(&body).map_err(|e| validation(format!("{}@{id}: {e}", current.name)))?;
        let mut local = BTreeSet::new();
        obligations::collect_pins(&body, &mut local);
        for edge in local {
            let child = &current.tables["functions"][&edge.callee_impl_hash];
            let contract = child["provided_contract_hash"]
                .as_str()
                .ok_or_else(|| validation("missing exact contract"))?;
            let declared = bound(current, contract)?;
            if let Some(retained) = bound(current, &edge.required_contract_hash)? {
                comparisons.push((limit, Some(retained), id.clone(), None));
                comparisons.push((retained, declared, edge.callee_impl_hash.clone(), None));
                if declared.is_none() {
                    pending.push((current, edge.callee_impl_hash.clone(), retained));
                }
            } else {
                if application.is_some() {
                    subset(limit, None, &id)?;
                }
                // An exact unbounded edge needs the body under the
                // caller's limit in addition to its own declaration.
                pending.push((current, edge.callee_impl_hash.clone(), limit));
            }
            if let Some(b) = declared {
                pending.push((current, edge.callee_impl_hash, b));
            }
        }
        let mut calls = BTreeSet::new();
        obligations::collect_package_calls(&body, &mut calls)?;
        for call in calls {
            let provider = deps
                .values()
                .copied()
                .find(|p| p.name == call.package_slot)
                .ok_or_else(|| validation("missing scheduling provider"))?;
            let selected = publication::select_package_binding(
                provider,
                &call,
                &call.qualified_interface,
                target,
            )?;
            let public = provider.tables["interfaces"][&selected.interface_hash]
                ["public_contract_hash"]
                .as_str()
                .ok_or_else(|| validation("missing public scheduling contract"))?;
            let declared = provider.tables["functions"][selected.implementation_hash]
                ["provided_contract_hash"]
                .as_str()
                .ok_or_else(|| validation("missing provided scheduling contract"))?;
            let retained = bound(current, &call.required_contract_hash)?;
            let published = bound(provider, public)?;
            let implementation = bound(provider, declared)?;
            // Check the three boundaries independently and keep the selected
            // caller and provider for the precise failing comparison.
            let edge = Some(selections.len());
            comparisons.push((limit, retained, call.qualified_interface.clone(), edge));
            if let Some(b) = retained {
                comparisons.push((b, published, call.qualified_interface.clone(), edge));
            }
            if let Some(b) = published {
                comparisons.push((b, implementation, call.qualified_interface.clone(), edge));
            }
            pending.push((
                provider,
                selected.implementation_hash.to_owned(),
                implementation.unwrap_or(Bound::from_mask(31).map_err(validation)?),
            ));
            selections.push((current, id.clone(), call, provider, selected));
        }
    }
    for (limit, declared, site, edge) in comparisons.into_iter().rev() {
        if let Err(error) = subset(limit, declared, &site) {
            let Some(index) = edge else { return Err(error) };
            let (owner, caller, reference, provider, selected) = &selections[index];
            return Err(rejected_effect(server, owner, caller, target, reference, provider, selected, error));
        }
    }
    Ok(())
}

// A scalar computation can only capture Copy scalars and other closed
// computations. The graph validates consumption on each branch. No owned
// resources, cancellation handlers or external wakers are admitted here.
pub(super) fn computation(
    server: &Server,
    owner: &Program,
    root: &str,
    target: native::Target<'_>,
    pin: &str,
    graph: &llmlang_spg::Graph,
    replacement: Option<&Program>,
) -> Result<String> {
    use llmlang_spg::scheduling::{check_scheduling_bound, EFFECTS};
    if limit(owner, pin).is_some() {
        return Err(validation("unclassified only_features computation"));
    }
    let required = bound(owner, pin)?.ok_or_else(|| validation("missing computation bound"))?;
    let package = owner.package();
    let projection = graph.computation_scheduling().map_err(validation)?;
    let nodes = projection
        .iter()
        .map(|(&id, (local, edges))| {
            (
                id,
                SchedulingNode {
                    local_evidence: *local,
                    boundaries: edges,
                },
            )
        })
        .collect();
    let mut pending = vec![root];
    let mut inline_calls = BTreeMap::new();
    let mut contexts = BTreeMap::new();
    let mut features = BTreeSet::new();
    let mut observed = 0;
    while let Some(id) = pending.pop() {
        let key = identity(owner, id);
        if contexts.contains_key(&key) {
            continue;
        }
        let (local, edges) = projection
            .get(id)
            .ok_or_else(|| validation("unknown computation effect"))?;
        let (known, unknown) = local.masks();
        if unknown != 0 {
            return Err(validation("unknown computation helper"));
        }
        observed |= known;
        let row = &package.tables["functions"][id];
        let sig = scalar_source::proof_signature(&package, row)
            .map_err(validation)?
            .typed;
        let provided = row["provided_contract_hash"]
            .as_str()
            .ok_or_else(|| validation("missing computation contract"))?;
        scalar_types(&sig, &mut features)?;
        scalar_contract(&owner.tables, provided, &sig)?;
        if let Some(own) = bound(owner, provided)? {
            if let Some(reason) =
                check_scheduling_bound(id, &nodes, own.in_coroutine()).map_err(validation)?
            {
                let mask = match reason.check {
                    Check::Disallowed(mask) | Check::Unresolved(mask) => mask,
                    Check::Satisfied => {
                        return Err(validation("inconsistent computation evidence"))
                    }
                };
                let effects: Vec<_> = EFFECTS
                    .iter()
                    .filter_map(|(name, bit)| (mask & bit != 0).then_some(*name))
                    .collect();
                return Err(validation(format!(
                    "scheduling_effects {effects:?} via {:?}: {:?}",
                    reason.path, reason.check
                )));
            }
        }
        if id == root {
            subset(required, bound(owner, provided)?, id)?;
        }
        // Compare the activation-aware graph with the actual lowering
        // projection. Both construction and polling require the symbol.
        let lowered = unified_source::lower_scalar_ir(&package, row, true)?;
        closed(&lowered)?;
        closed(&unified_source::scalar_ir(&package, row)?)?;
        intermediates(&lowered, &mut features)?;
        let mut pins = BTreeSet::new();
        obligations::collect_pins(&lowered, &mut pins);
        let mut targets = BTreeSet::new();
        let mut activations = Vec::new();
        for edge in edges {
            let (mode, child) = match edge {
                SchedulingBoundary::Inline(SchedulingCall::Exact(child)) => ("inline", *child),
                SchedulingBoundary::DeferredCold(SchedulingCall::Exact(child)) => ("cold", *child),
                _ => return Err(validation("unclassified computation invocation")),
            };
            activations.push((mode, child));
            targets.insert(identity(owner, child));
            pending.push(child);
        }
        if targets
            != pins
                .iter()
                .map(|p| identity(owner, &p.callee_impl_hash))
                .collect()
        {
            return Err(validation("computation lowering changed selected calls"));
        }
        inline_calls.insert(key.clone(), targets);
        contexts.insert(
            key,
            hash(&(analysis_context(owner, id, row)?, known, activations))?,
        );
    }
    let facts = SourceEffects {
        features,
        registry_digest: hash(&("adr-076/v1", llmlang_spg::capabilities::NAMES))?,
        startup: None,
        startup_graph: None,
        analysis_contexts: contexts,
        instances: BTreeMap::new(),
        links: BTreeMap::new(),
        feature_paths: BTreeMap::new(),
        inline_calls,
        publication_inputs: BTreeMap::from([(owner.name.clone(), owner.publication_inputs()?)]),
        scheduling_scope: "typed_scalar_computation",
        excluded_source_effects: EFFECTS
            .iter()
            .filter_map(|(name, bit)| (observed & bit == 0).then_some(*name))
            .collect(),
    };
    facts.compile_context(server, owner, root, target, owner, pin, replacement, None)
}
