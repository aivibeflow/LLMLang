//! Bind startup to the same owner graph used for package-call selection.
//! Private natural layouts are derived from declaration pins, never from
//! caller-supplied layout claims or a similarly named public binding.
use super::{hash, validation, ClosureMembers, Result, TargetAbiProfile};
use crate::{native, native_static::Plan};
use llmlang_spg::semantic_identity::static_revision;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

impl ClosureMembers {
    pub(crate) fn static_plan_for(&self, target: native::Target<'_>) -> Result<Plan> {
        let mut plan = self.static_plan()?;
        if plan.0.is_empty() {
            return Ok(plan);
        }
        // Each owner's static_layouts derives the target ABI independently
        // and compares the entire image with its constructor's pinned type.
        let mut owners = BTreeSet::new();
        let mut selected = BTreeSet::new();
        for (owner, key) in &self.initialization {
            let (package, revision) = static_revision(key).map_err(validation)?;
            if self.semantic.static_roots.get(owner).map(|(name, _)| name) != Some(&package)
                || !selected.insert((package, revision.name))
            {
                return Err(validation("ambiguous or foreign selected static owner"));
            }
            if owners.insert(owner) {
                let graph = self
                    .semantic
                    .graphs
                    .get(owner)
                    .ok_or_else(|| validation("missing static owner"))?;
                for layout in graph
                    .static_layouts(target)
                    .map_err(validation)?
                    .into_values()
                {
                    if plan
                        .1
                        .insert(layout.declaration_hash().to_owned(), layout.clone())
                        .is_some_and(|previous| previous != layout)
                    {
                        return Err(validation("conflicting private static layouts"));
                    }
                }
            }
        }
        if plan.1.is_empty() {
            return Err(validation("missing private static layout"));
        }
        Ok(plan)
    }

    pub(super) fn static_evidence(
        &self,
        target: native::Target<'_>,
        plan: &Plan,
        owners: &Value,
    ) -> Result<Value> {
        let profile = TargetAbiProfile::for_native_target(target).map_err(validation)?;
        if plan.1.values().any(|layout| layout.target_abi_profile() != &profile) {
            return Err(validation("static image belongs to a different target ABI"));
        }
        // An intermediate package without storage can change its provider
        // selection while preserving its own VersionHash. Bind every reached
        // owner, and replay each resolved edge against both ends of the pin.
        let mut checked = BTreeMap::new();
        let mut names = BTreeMap::new();
        for (owner, (name, _)) in &self.semantic.static_roots {
            if names.insert(name, owner).is_some() {
                return Err(validation("ambiguous startup package"));
            }
            let inputs = owners[owner]
                .get("inputs")
                .ok_or_else(|| validation("missing startup publication inputs"))?;
            checked.insert(owner, inputs);
        }
        let mut edges = BTreeMap::<String, BTreeSet<String>>::new();
        for ((importer, library), resolved) in &self.receipts {
            let from = *names
                .get(importer)
                .ok_or_else(|| validation("missing startup importer"))?;
            let to = *names
                .get(library)
                .ok_or_else(|| validation("missing startup provider"))?;
            let pin = &checked[from]["imports"][format!("{library}:native_package")];
            if !pin.is_string() || pin != &resolved["version_hash"] || checked[to] != resolved {
                return Err(validation(format!(
                    "stale startup selection {importer} -> {library}"
                )));
            }
            edges.entry(from.clone()).or_default().insert(to.clone());
        }
        if edges != self.semantic.dependencies {
            return Err(validation(
                "startup dependencies differ from resolved selections",
            ));
        }
        let mut visited = BTreeSet::new();
        let mut slots = Vec::new();
        let mut premises = BTreeMap::<String, Vec<Value>>::new();
        for (owner, key) in &self.initialization {
            let graph = self
                .semantic
                .graphs
                .get(owner)
                .ok_or_else(|| validation("missing static owner graph"))?;
            if visited.insert(owner) {
                // Re-evaluate concrete construction in each selected graph,
                // including providers for which this caller has no local job.
                for check in graph.static_constructions().map_err(validation)? {
                    premises.entry(check.key).or_default().push(json!({
                        "component_path":check.path,"component_ordinal":check.ordinal,
                        "struct_impl_hash":check.structure,"contract_hash":check.contract,
                        "state":check.fields
                    }));
                }
            }
            let (structure, literal) = graph.static_declaration(key).map_err(validation)?;
            let (package, revision) = static_revision(key).map_err(validation)?;
            let layout = plan
                .1
                .get(structure)
                .ok_or_else(|| validation("missing static root layout"))?;
            slots.push(json!({"package":package, "name":revision.name, "content_hash":revision.content_hash,
                "owner":owner,"struct_impl_hash":structure,"layout_hash":layout.layout_hash(),
                "canonical_initializer":literal,
                "invariants":premises.remove(key).unwrap_or_default()}));
        }
        if !premises.is_empty() || slots.len() != plan.0.len() {
            return Err(validation("incomplete static selection"));
        }
        let image = json!({"target":target,"owners":checked,"dependencies":self.semantic.dependencies,
            "layouts":plan.1,"slots":slots});
        Ok(json!({"digest":hash(&("adr-062/private-image/v1",&image))?,"image":image}))
    }
}
