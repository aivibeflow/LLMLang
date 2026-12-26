//! Natural private storage for the closed literal profile. The ABI selects
//! geometry. The declaration alone determines member order and nested pins.
use super::{ExactLayout, FieldLayouts, StaticPart, TargetAbiProfile};
use crate::{invalid, state_contract::declaration, Graph, Result};
use serde_json::json;
use std::collections::BTreeMap;

impl Graph {
    /// Recover the type and canonical value of precisely this physical revision.
    pub fn static_declaration(&self, key: &str) -> Result<(&str, &str)> {
        let node = self
            .get("static_variables", &[key])
            .ok_or_else(|| invalid("missing selected static revision"))?;
        let crate::Row::StaticVariable(row) = &node.object().row else {
            return Err(invalid("invalid static row"));
        };
        let (owner, revision) = crate::semantic_identity::static_revision(key)?;
        if node.object().content_hash != revision.content_hash
            || crate::semantic_identity::static_revision_key(
                &owner,
                &row.name,
                &row.struct_impl_hash,
                &row.canonical_initializer,
            )? != key
        {
            return Err(invalid("static selection differs from declaration"));
        }
        Ok((&row.struct_impl_hash, &row.canonical_initializer))
    }

    pub fn static_layouts(&self, target: (&str, &str)) -> Result<BTreeMap<String, ExactLayout>> {
        let profile = TargetAbiProfile::for_native_target(target)?;
        let mut layouts = BTreeMap::<String, ExactLayout>::new();
        let mut by_declaration = BTreeMap::new();
        for (key, parts) in &self.static_literals()? {
            for part in parts {
                let StaticPart::Record {
                    declaration: pin, ..
                } = part
                else {
                    continue;
                };
                if by_declaration.contains_key(pin) {
                    continue;
                }
                let record = declaration(self, pin)?;
                let mut options = json!({});
                for (name, nested) in record
                    .parents
                    .iter()
                    .map(|p| (&p.name, &p.struct_impl_hash))
                    .chain(record.fields.iter().filter_map(|f| match &f.kind {
                        crate::structure::MemberType::Structure { struct_impl_hash } => {
                            Some((&f.name, struct_impl_hash))
                        }
                        _ => None,
                    }))
                {
                    let layout = by_declaration
                        .get(nested)
                        .ok_or_else(|| invalid("missing nested static layout"))?;
                    options[name] = json!({"layout_hash": layout});
                }
                let fields: FieldLayouts = serde_json::from_value(options)?;
                let layout =
                    ExactLayout::derive_record(pin, &record, profile.clone(), fields, |key| {
                        layouts.get(key)
                    })?;
                let key = layout.layout_hash().to_owned();
                by_declaration.insert(pin.clone(), key.clone());
                layouts.insert(key, layout);
            }
            // Compare the independently derived image to the selected
            // function return, including every embedded layout pin.
            let (root, call) = self.static_declaration(key)?;
            let (implementation, _) = super::static_call(call)?;
            let mismatch = || invalid("static image and selected initializer layout differ");
            let function = self.get("functions", &[implementation]).ok_or_else(mismatch)?;
            let crate::Row::UnifiedFunction(f) = &function.object().row else { return Err(mismatch()) };
            let ty = f.named_text.as_ref().and_then(|t| t.record_constructor_type_hash.as_deref())
                .ok_or_else(mismatch)?;
            let selected = self.get("structure_types", &[ty]).ok_or_else(mismatch)?;
            let crate::Row::ExactStructureType(t) = &selected.object().row else { return Err(mismatch()) };
            if by_declaration.get(root) != Some(&t.layout_hash) {
                return Err(mismatch());
            }
        }
        Ok(layouts)
    }
}
