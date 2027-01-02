//! Close selected layout, storage and cleanup edges using the emitter's walk.
//! No synthetic call in a static initializer, and no substitution of a
//! caller proof for the selected provider's separate conformance checks.
use super::*;

fn has_roots(owner: &Program) -> bool {
    !owner.tables["structure_bindings"].is_empty()
        || !owner.tables["static_variables"].is_empty()
        || owner.tables["structures"]
            .values()
            .any(|row| row["canonical_declaration"]["cleanup"].is_string())
}

// A layout restricted to one ABI does not advertise the package for
// every other ABI. A portable callable still requires all its targets.
pub(crate) fn selected_target(owner: &Program, target: native::Target<'_>) -> bool {
    let matches = |row: &Value| {
        llmlang_spg::target_scope(row).is_ok_and(|scope| llmlang_spg::target_matches(scope, target))
    };
    if publication::storage_publication(owner) && owner.tables["structure_bindings"].is_empty() {
        // Each exact initializer advertises its own target. The walk
        // checks every slot there, so disjoint initializer scopes fail.
        return owner.tables["static_variables"].values().any(|slot| {
            slot["canonical_initializer"].as_str()
                .and_then(|text| llmlang_spg::structure_layout::static_call(text).ok())
                .and_then(|(id, _)| owner.tables["functions"].get(id))
                .is_some_and(matches)
        });
    }
    owner.tables["bindings"].values().any(matches)
        || owner
            .selection
            .entry_point
            .as_ref()
            .is_some_and(|entry| owner.tables["functions"].get(entry).is_some_and(matches))
        || owner.tables["structure_bindings"].values().any(|row| {
            row["target_abi_profile"]["abi"]
                .as_str()
                .is_some_and(|abi| {
                    llmlang_spg::abi_contract::target_profile(abi)
                        .is_ok_and(|p| (p.arch, p.os) == target)
                })
        })
}

pub(crate) fn check(
    server: &Server,
    owner: &Program,
    dependencies: &BTreeMap<String, &Program>,
    replacement: Option<&Program>,
) -> Result<BTreeMap<String, String>> {
    check_in(server, owner, dependencies, replacement, None)
}

pub(super) fn check_in(
    server: &Server,
    owner: &Program,
    dependencies: &BTreeMap<String, &Program>,
    replacement: Option<&Program>,
    views: Option<&publication::Views>,
) -> Result<BTreeMap<String, String>> {
    let mut contexts = BTreeMap::new();
    if let Some(candidate) = replacement {
        callbacks::retained::incoming(server, owner, candidate)?;
    }
    let incoming_limits = replacement.is_some()
        && owner.tables["contract_rules"]
            .values()
            .any(|r| matches!(r["kind"].as_str(), Some("only_features" | "scheduling_effects")));
    // Even without startup or cleanup, a selected operation can require a
    // layout that is bound only for a different target. Walk each advertised
    // target independently so unrelated bindings impose no requirements.
    if !(incoming_limits || has_roots(owner) || dependencies.values().any(|p| has_roots(p))) {
        return Ok(contexts);
    }

    let storage = owner.unified && publication::declares_statics(&owner.manifest, &owner.tables);
    if storage && !llmlang_spg::BUILD_TARGETS.iter().any(|&target| selected_target(owner, target)) {
        return Err(validation("static publication has no supported initializer target"));
    }
    for &target in llmlang_spg::BUILD_TARGETS {
        if !selected_target(owner, target) {
            continue;
        }
        let members = publication::lifecycle_members_in(server, owner, target, replacement, views)?;
        if incoming_limits {
            // Discard tentative contexts. A rejected repin cannot authorize
            // a later build, even when the relay's VersionHash is unchanged.
            effects::check_limits_in(server, owner, Some((target, &members)), replacement, None)?;
        }
        if !members.has_lifecycle() {
            continue;
        }
        if replacement.is_some() {
            // The catalog still contains the previous provider. Validate
            // storage against the tentative graph without issuing a receipt.
            members.static_plan_for(target)?;
        } else {
            let graph = members.capability_graph(server, owner, target, false)?;
            let digest = graph["digest"]
                .as_str()
                .ok_or_else(|| validation("missing lifecycle digest"))?;
            contexts.insert(format!("{}-{}", target.0, target.1), digest.to_owned());
        }
    }
    Ok(contexts)
}
