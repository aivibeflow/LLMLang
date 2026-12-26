//! Move complete input owners into independent physical components.
//! The symbolic expansion is proof-only. Native code keeps the original moves.
use super::*;
use llmlang_spg::structure::CopyPolicy;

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
        for job in &mut self.jobs {
            job["construction"]["parameters"] = json!(leaves.parameters);
            job["construction"]["component_inputs"] = json!(leaves.ordered);
            job["owned_moves"] = json!(moves);
            job["projected_input"] = json!({"name":"owned","struct_impl_hash":root,"rules":entry,"owned_moves":moves,
                "cleanup_sequence":self.cleanups});
        }
        Ok(())
    }
}
