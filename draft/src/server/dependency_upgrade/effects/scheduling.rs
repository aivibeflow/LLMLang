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

fn subset(required: Bound, provided: Option<Bound>, site: &str) -> Result<()> {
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
        || facts.features.contains("lang.indirect_call")
        || facts.scheduling_scope != "typed_scalar_source"
    {
        return Err(validation(
            "unproved scheduling effects for startup, recursion, callback or cleanup",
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
    let mut pending = vec![(program, root.to_owned(), own.unwrap_or(required))];
    let mut comparisons = vec![(required, own, root.to_owned())];
    let mut checked = BTreeSet::new();
    while let Some((current, id, limit)) = pending.pop() {
        if !checked.insert((current.name.as_str(), id.clone(), limit.allowed_mask())) {
            continue;
        }
        let row = &current.tables["functions"][&id];
        let body = unified_source::scalar_ir(&current.package(), row)?;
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
                comparisons.push((limit, Some(retained), id.clone()));
                comparisons.push((retained, declared, edge.callee_impl_hash.clone()));
                if declared.is_none() {
                    pending.push((current, edge.callee_impl_hash.clone(), retained));
                }
            } else {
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
            comparisons.push((limit, retained, call.qualified_interface.clone()));
            if let Some(b) = retained {
                comparisons.push((b, published, call.qualified_interface.clone()));
            }
            if let Some(b) = published {
                comparisons.push((b, implementation, call.qualified_interface.clone()));
            }
            pending.push((
                provider,
                selected.implementation_hash.to_owned(),
                implementation.unwrap_or(Bound::from_mask(31).map_err(validation)?),
            ));
        }
    }
    for (limit, declared, site) in comparisons.into_iter().rev() {
        subset(limit, declared, &site)?;
    }
    Ok(())
}
