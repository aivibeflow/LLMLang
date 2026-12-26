//! Close selected storage and cleanup edges using the emitter's walk.
//! No synthetic call in a static initializer, and no substitution of a
//! caller proof for the selected provider's separate conformance checks.
use super::*;

fn has_roots(owner: &Program) -> bool {
    !owner.tables["static_variables"].is_empty()
        || owner.tables["structures"]
            .values()
            .any(|row| row["canonical_declaration"]["cleanup"].is_string())
}

// A layout restricted to one ABI does not advertise the package for
// every other ABI. A portable callable still requires all its targets.
pub(crate) fn selected_target(owner: &Program, target: native::Target<'_>) -> bool {
    let storage_only = !owner.tables["static_variables"].is_empty()
        && owner.selection.entry_point.is_none()
        && owner.tables["bindings"].is_empty()
        && owner.tables["structure_bindings"].is_empty();
    let matches = |row: &Value| {
        llmlang_spg::target_scope(row).is_ok_and(|scope| llmlang_spg::target_matches(scope, target))
    };
    storage_only
        || owner.tables["bindings"].values().any(matches)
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
    if dependencies.is_empty()
        || !(incoming_limits || has_roots(owner) || dependencies.values().any(|p| has_roots(p)))
    {
        return Ok(contexts);
    }

    for &target in llmlang_spg::BUILD_TARGETS {
        if !selected_target(owner, target) {
            continue;
        }
        let members = publication::lifecycle_members_in(server, owner, target, replacement, views)?;
        if incoming_limits {
            // Discard tentative contexts. A rejected repin cannot authorize
            // a later build, even when the relay's VersionHash is unchanged.
            effects::check_limits_in(server, owner, Some((target, &members)), replacement)?;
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
