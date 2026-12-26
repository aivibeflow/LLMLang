//! Move complete input owners into independent physical components.
//! The symbolic expansion is proof-only. Native code keeps the original moves.
use super::*;
use llmlang_spg::structure::CopyPolicy;
use std::collections::BTreeSet;

#[derive(Default)]
struct Leaves {
    parameters: BTreeMap<String, String>,
    ordered: Vec<String>,
    types: Vec<String>,
}
impl Leaves {
    fn expand(&mut self, package: &Package, pin: &str, origin: &str) -> Result<Initializer> {
        let d = native_record::declaration(package, pin)?;
        if d.resource.is_some() || d.variants.is_some() {
            return Err(validation(
                "cannot move a resource or variant into this constructor",
            ));
        }
        let mut members = Vec::new();
        for parent in &d.parents {
            members.push((
                parent.name.clone(),
                self.expand(
                    package,
                    &parent.struct_impl_hash,
                    &format!("{origin}.{}", parent.name),
                )?,
            ));
        }
        for f in &d.fields {
            let key = format!("{origin}.{}", f.name);
            let v = match &f.kind {
                MemberType::Structure { struct_impl_hash } => {
                    self.expand(package, struct_impl_hash, &key)?
                }
                MemberType::Scalar(k)
                    if k == "Bool" || llmlang_spg::scalar_integer_kind(k).is_some() =>
                {
                    if self.parameters.insert(key.clone(), k.clone()).is_some() {
                        return Err(validation("duplicate owner leaf"));
                    }
                    let i = self.ordered.len();
                    self.ordered.push(key);
                    self.types.push(k.clone());
                    Initializer::Input(i)
                }
                _ => return Err(validation("unsupported owned component leaf")),
            };
            members.push((f.name.clone(), v));
        }
        Ok(Initializer::Record {
            struct_impl_hash: pin.to_owned(),
            members,
        })
    }
}

impl Plan<'_> {
    pub(super) fn assemble(
        &mut self,
        root: &str,
        layout: &str,
        owners: &[String],
        value: &Initializer,
        failure: Option<(usize, i32)>,
    ) -> Result<()> {
        let d = native_record::declaration(self.package, root)?;
        if d.contract_hash.is_none() || d.copy_policy != CopyPolicy::Forbidden {
            return Err(validation(
                "owned assembly requires a contracted forbidden-copy result",
            ));
        }
        let mut expanded: Initializer = serde_json::from_value(serde_json::to_value(value)?)?;
        let Initializer::Record { members, .. } = &mut expanded else {
            return Err(validation("missing complete owner"));
        };
        let mut origins = BTreeMap::new();
        let mut moves = Vec::new();
        let mut leaves = Leaves::default();
        for (n, (alias, v)) in members.iter_mut().enumerate() {
            let Initializer::Input(i) = v else { continue };
            let pin = owners
                .get(*i)
                .ok_or_else(|| validation("unknown owned parameter"))?;
            let part = native_record::declaration(self.package, pin)?;
            if part.copy_policy != CopyPolicy::Forbidden
                || !d
                    .parents
                    .get(n)
                    .is_some_and(|p| p.name == *alias && p.struct_impl_hash == *pin)
            {
                return Err(validation(
                    "move requires the exact forbidden-copy parent at its declared position",
                ));
            }
            let selected = self.selected(&part.name)?;
            let exact = self
                .available
                .get(&selected)
                .ok_or_else(|| validation("missing owned layout"))?;
            let origin = format!("p{i}");
            origins.insert(alias.clone(), origin.clone());
            moves.push(
                json!({"parameter_index":*i,"component_path":[alias],"struct_impl_hash":pin,
                "layout_hash":selected,"type_hash":exact.type_hash().map_err(validation)?}),
            );
            *v = leaves.expand(self.package, pin, &format!("owned.{origin}"))?;
        }
        // Recheck the destination layout recursively, including the exact
        // nested pin of every moved component and its cleanup operation.
        self.move_types = Some(leaves.types);
        self.construct(&expanded, root, layout, &mut Vec::new(), None)?;
        let mut entry = Vec::new();
        for job in &self.jobs {
            let mut path: Vec<String> =
                serde_json::from_value(job["construction"]["component_path"].clone())?;
            let Some(origin) = path.first().and_then(|name| origins.get(name)) else {
                continue;
            };
            // Only contracts inside a complete input are available on entry.
            // The enclosing contract and new literal parts must be proved.
            path[0] = origin.clone();
            for r in job["rules"].as_array().unwrap() {
                if r["kind"] != "invariant" {
                    return Err(validation("owner entry needs static invariants"));
                }
                entry.push(json!({"predicate":r["predicate"],"rule_hash":r["rule_hash"],"component_path":path,
                    "struct_impl_hash":job["struct_impl_hash"],"contract_hash":job["contract_hash"],
                    "layout_hash":job["layout_hash"],"type_hash":job["type_hash"]}));
            }
        }
        let pending = match failure {
            Some((count, _)) => {
                guard_inventory(&moves, owners.len(), value, count, &self.cleanups)?
            }
            None => None,
        };
        for job in &mut self.jobs {
            job["construction"]["parameters"] = json!(leaves.parameters);
            job["construction"]["component_inputs"] = json!(leaves.ordered);
            job["owned_moves"] = json!(moves);
            job["projected_input"] = json!({"name":"owned","struct_impl_hash":root,"rules":entry,"owned_moves":moves,
                "cleanup_sequence":self.cleanups});
            if let Some(inventory) = &pending {
                job["projected_input"]["guard_ownership"] = inventory.clone();
            }
        }
        Ok(())
    }
}

// The suffix is only a success destination. At the guard those inputs
// still belong to their parameter slots, even for repeated parent types.
fn guard_inventory(
    moves: &[Value],
    arity: usize,
    value: &Initializer,
    count: usize,
    cleanups: &[Value],
) -> Result<Option<Value>> {
    let Initializer::Record { members, .. } = value else {
        return Err(validation("missing guarded owner"));
    };
    let mut seen = BTreeSet::new();
    let mut staged = Vec::new();
    let mut parameters = BTreeMap::new();
    let mut calls = Vec::new();
    let mut destinations = moves.iter();
    for (position, (alias, member)) in members.iter().enumerate() {
        let Initializer::Input(slot) = member else {
            continue;
        };
        let binding = destinations
            .next()
            .ok_or_else(|| validation("missing input transfer"))?;
        if *slot >= arity
            || !seen.insert(*slot)
            || binding["parameter_index"] != *slot
            || binding["component_path"] != json!([alias])
        {
            return Err(validation("invalid guarded owner transfer"));
        }
        if position < count {
            staged.push(binding.clone());
            continue;
        }
        let mut parameter = binding.clone();
        parameter.as_object_mut().unwrap().remove("component_path");
        parameters.insert(*slot, parameter);
        // Only one outstanding complete owner may have observable cleanup.
        // Its nested calls retain their normal order relative to one another.
        let mut local = Vec::new();
        for step in cleanups
            .iter()
            .filter(|op| op["component_path"][0] == *alias)
        {
            let mut op = step.clone();
            op["component_path"].as_array_mut().unwrap().remove(0);
            op["parameter_index"] = json!(slot);
            local.push(op);
        }
        if !calls.is_empty() && !local.is_empty() {
            return Err(validation(
                "unspecified relative cleanup order for outstanding parameters",
            ));
        }
        calls.extend(local);
    }
    if destinations.next().is_some() || seen.len() != arity {
        return Err(validation("incomplete guarded owner transfer"));
    }
    if parameters.is_empty() {
        return Ok(None);
    }
    Ok(Some(
        json!({"staged_moves":staged,"remaining_parameters":parameters.into_values().collect::<Vec<_>>(),
        "parameter_cleanups":calls,"root_initialized":false}),
    ))
}
