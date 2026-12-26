//! A complete immutable branch constructs exactly one value at each
//! declared component path. A shared guard joins corresponding fields.
//! Compare the entire per-path premise before merging two proof jobs.
use super::*;
use llmlang_spg::named_function_text::parent_record::Test;

type Fields = BTreeMap<String, Value>;

fn join(test: &Test, yes: Fields, mut no: Fields) -> Result<Fields> {
    if yes.len() != no.len() {
        return Err(validation("conditional component arity differs"));
    }
    yes.into_iter()
        .map(|(name, first)| {
            let other = no
                .remove(&name)
                .ok_or_else(|| validation("missing conditional component field"))?;
            Ok((name, json!([test, first, other])))
        })
        .collect()
}

impl Plan<'_> {
    pub(super) fn choice(
        &mut self,
        test: &Test,
        yes: &Initializer,
        no: &Initializer,
        pin: &str,
        layout: &str,
        path: &mut Vec<String>,
        parameters: &[String],
    ) -> Result<Fields> {
        let start = self.jobs.len();
        let a = self.construct(yes, pin, layout, path, Some(parameters))?;
        let first = self.jobs.split_off(start);
        let b = self.construct(no, pin, layout, path, Some(parameters))?;
        let second = self.jobs.split_off(start);
        if first.len() != second.len() {
            return Err(validation("different component invariant counts"));
        }
        for (mut left, mut right) in first.into_iter().zip(second) {
            let x = serde_json::from_value(left["construction"]["fields"].take())?;
            let y = serde_json::from_value(right["construction"]["fields"].take())?;
            if left != right {
                return Err(validation(
                    "conditional component layout, path or contract changed",
                ));
            }
            left["construction"]["fields"] = json!(join(test, x, y)?);
            self.jobs.push(left);
        }
        join(test, a, b)
    }
}

// The only record argument occupies slot zero. Keep that slot reserved
// while lowering individual scalar reads to distinct bounded symbols.
// Resolve both arms before forming a join, including dead source arms.
fn lower_reads(node: &mut Initializer, slots: &BTreeMap<String, usize>) -> Result<()> {
    match node {
        Initializer::Physical(path) => {
            let slot = slots
                .get(&path.join("."))
                .ok_or_else(|| validation("missing qualified scalar parent path"))?;
            *node = Initializer::Input(*slot);
        }
        Initializer::Record { members, .. } => {
            for (_, value) in members {
                lower_reads(value, slots)?;
            }
        }
        Initializer::Choice { yes, no, .. } => {
            lower_reads(yes, slots)?;
            lower_reads(no, slots)?;
        }
        _ => {}
    }
    Ok(())
}

impl Plan<'_> {
    pub(super) fn projected(
        &mut self,
        sig: &FunctionSignature,
        root: &str,
        layout: &str,
        pin: &str,
        guard: bool,
        value: &Initializer,
    ) -> Result<()> {
        use llmlang_spg::named_function_text::record_mutation::Body;
        let source = &sig.typed["parameters"][0];
        let shape = Body::whole(&source["type"]).map_err(validation)?;
        let (checked, input) = mutation(self.package, &shape, syn::parse_quote!({}), &[], false)?;
        let decl = native_record::declaration(self.package, pin)?;
        let mut seen = std::collections::BTreeSet::new();
        let mut pending = decl.parents.clone();
        while let Some(parent) = pending.pop() {
            if seen.insert(parent.struct_impl_hash.clone()) {
                pending.extend(
                    native_record::declaration(self.package, &parent.struct_impl_hash)?.parents,
                );
            }
        }
        if !seen.contains(root) {
            return Err(validation("expected an exact ancestor constructor result"));
        }
        self.used.extend(checked.layouts);
        let name = source["name"]
            .as_str()
            .ok_or_else(|| validation("missing child name"))?;
        let mut names = vec![name.to_owned()];
        let mut types = vec![pin.to_owned()];
        let mut parameters = json!({});
        if guard {
            let flag = sig.typed["parameters"][1]["name"]
                .as_str()
                .ok_or_else(|| validation("missing projection guard"))?;
            names.push(flag.to_owned());
            types.push("Bool".into());
            parameters[flag] = json!("Bool");
        }
        let mut slots = BTreeMap::new();
        for field in input["mutation"]["record_fields"]
            .as_array()
            .ok_or_else(|| validation("missing child fields"))?
        {
            let path = field["name"]
                .as_str()
                .and_then(|s| s.strip_prefix("p0_"))
                .ok_or_else(|| validation("missing physical input"))?;
            if decl
                .parents
                .iter()
                .any(|p| path.split('.').next() == Some(&p.name))
            {
                slots.insert(path.to_owned(), names.len());
            }
            let key = format!("{name}.{path}");
            parameters[&key] = field["type"].clone();
            names.push(key);
            types.push(
                field["type"]
                    .as_str()
                    .ok_or_else(|| validation("missing leaf type"))?
                    .into(),
            );
        }
        let mut lowered: Initializer = serde_json::from_value(serde_json::to_value(value)?)?;
        lower_reads(&mut lowered, &slots)?;
        self.construct(&lowered, root, layout, &mut Vec::new(), Some(&types))?;
        for job in &mut self.jobs {
            job["construction"]["parameters"] = parameters.clone();
            job["construction"]["component_inputs"] = json!(names);
            job["projected_input"] =
                json!({"name":name,"struct_impl_hash":pin,"rules":input["rules"]});
        }
        Ok(())
    }
}
