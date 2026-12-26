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

// Lower each qualified scalar read to its own bounded symbol.
// Resolve both arms before forming a join, including dead source arms.
struct Reads<'a> {
    package: &'a Package,
    slots: BTreeMap<String, usize>,
    names: Vec<String>,
    types: Vec<String>,
    parameters: Value,
    calls: Vec<Value>,
    guards: Vec<Value>,
    relation: bool,
}
impl Reads<'_> {
    fn lower(&mut self, node: &mut Initializer) -> Result<()> {
        match node {
            Initializer::Arithmetic { left, right, .. } if self.relation => {
                self.lower(left)?;
                self.lower(right)?;
            }
            Initializer::Arithmetic { .. } => return Err(validation("projected arithmetic requires typed record_result")),
            Initializer::Apply { .. } | Initializer::Guarded { .. } if self.relation =>
                return Err(validation("typed record_result requires direct scalar expressions")),
            Initializer::DirectField(name) if self.relation => {
                *node = Initializer::Input(*self.slots.get(name)
                    .ok_or_else(|| validation("expected a direct integer field"))?);
            }
            Initializer::SourceField {slot,path} if self.relation => {
                let key = format!("{slot}:{}",path.join("."));
                *node = Initializer::Input(*self.slots.get(&key)
                    .ok_or_else(||validation("missing parameter-qualified scalar field"))?);
            }
            Initializer::Physical(path) => {
                let slot = self
                    .slots
                    .get(&path.join("."))
                    .ok_or_else(|| validation("missing qualified scalar parent path"))?;
                *node = Initializer::Input(*slot);
            }
            Initializer::Record { members, .. } => {
                for (_, value) in members {
                    self.lower(value)?;
                }
            }
            Initializer::Guarded { condition, .. } => {
                self.lower(condition)?;
                let Initializer::Input(i) = condition.as_ref() else {
                    return Err(validation("missing projected guard result"));
                };
                let slot = *i;
                if self.types[slot] != "Bool" {
                    return Err(validation("expected Boolean call guard"));
                }
                let Initializer::Guarded { yes, no, .. } =
                    std::mem::replace(node, Initializer::Input(slot))
                else {
                    unreachable!()
                };
                *node = Initializer::Choice {
                    test: Test::Flag(slot),
                    yes,
                    no,
                };
                self.lower(node)?;
            }
            Initializer::Choice {
                test: Test::Flag(i),
                yes,
                no,
            } => {
                let name = self.names[*i].clone();
                for (take, arm) in [(true, yes), (false, no)] {
                    self.guards.push(if name.starts_with('$') {
                        json!({"result":name,"take":take})
                    } else {
                        json!(take)
                    });
                    self.lower(arm)?;
                    self.guards.pop();
                }
            }
            Initializer::Apply {
                reference,
                signature,
                arguments,
                ..
            } => {
                let mut actuals = Vec::new();
                for (arg, ty) in arguments.iter_mut().zip(&signature.parameters) {
                    self.lower(arg)?;
                    let Initializer::Input(i) = arg else {
                        return Err(validation("expected scalar call operand"));
                    };
                    if self.types[*i] != scalars::kind(*ty)? {
                        return Err(validation("projected scalar argument type mismatch"));
                    }
                    actuals.push(self.names[*i].clone());
                }
                let mut call = scalars::provider(self.package, reference, signature)?;
                let key = format!("$call{}", self.calls.len());
                call["arguments"] = json!(actuals);
                call["result"] = json!(key);
                call["guards"] = json!(self.guards);
                self.calls.push(call);
                let result = scalars::kind(signature.result)?;
                *node = Initializer::Input(self.names.len());
                self.parameters[&key] = json!(result);
                self.names.push(key);
                self.types.push(result.into());
            }
            _ => {}
        }
        Ok(())
    }
}

impl Plan<'_> {
    pub(super) fn sources(
        &mut self,
        sig: &FunctionSignature,
        root: &str,
        layout: &str,
        value: &Initializer,
    ) -> Result<()> {
        use llmlang_spg::named_function_text::record_mutation::Body;
        let mut reads = Reads {
            package: self.package,
            names: vec![],
            types: vec![],
            parameters: json!({}),
            slots: BTreeMap::new(),
            calls: vec![],
            guards: vec![],
            relation: true,
        };
        let mut sources = Vec::new();
        let mut rules = Vec::new();
        for (slot, p) in sig.typed["parameters"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
        {
            let name = p["name"]
                .as_str()
                .ok_or_else(|| validation("missing parameter name"))?;
            let ty = super::super::record_result::source_type(&p["type"]);
            let shape = Body::whole(ty).map_err(validation)?;
            let (checked, input) =
                mutation(self.package, &shape, syn::parse_quote!({}), &[], false)?;
            self.used.extend(checked.layouts);
            sources.push(
                json!({"name":name,"type":p["type"],"struct_impl_hash":ty["struct_impl_hash"]}),
            );
            for mut rule in input["rules"].as_array().unwrap().clone() {
                rule["argument_name"] = json!(name);
                rules.push(rule);
            }
            for field in input["mutation"]["record_fields"].as_array().unwrap() {
                let path = field["name"]
                    .as_str()
                    .and_then(|s| s.strip_prefix("p0_"))
                    .ok_or_else(|| validation("missing source field path"))?;
                let key = format!("{name}.{path}");
                reads
                    .slots
                    .insert(format!("{slot}:{path}"), reads.names.len());
                reads.parameters[&key] = field["type"].clone();
                reads.names.push(key);
                reads.types.push(field["type"].as_str().unwrap().to_owned());
            }
        }
        let mut lowered = serde_json::from_value(serde_json::to_value(value)?)?;
        reads.lower(&mut lowered)?;
        self.construct(&lowered, root, layout, &mut Vec::new(), Some(&reads.types))?;
        for job in &mut self.jobs {
            job["construction"]["parameters"] = reads.parameters.clone();
            job["construction"]["component_inputs"] = json!(reads.names);
            job["projected_input"] = json!({"sources":sources,"rules":rules});
        }
        Ok(())
    }

    pub(super) fn projected(
        &mut self,
        sig: &FunctionSignature,
        root: &str,
        layout: &str,
        pin: &str,
        guard: bool,
        value: &Initializer,
        syntax: &mut syn::Block,
        relation: bool,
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
        if !relation && !seen.contains(root) {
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
            if relation || decl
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
        let mut reads = Reads {
            package: self.package,
            names,
            types,
            parameters,
            slots,
            calls: vec![],
            guards: vec![],
            relation,
        };
        reads.lower(&mut lowered)?;
        let Reads {
            names,
            types,
            parameters,
            calls,
            ..
        } = reads;
        scalars::lower(syntax, &calls)?;
        self.construct(&lowered, root, layout, &mut Vec::new(), Some(&types))?;
        for job in &mut self.jobs {
            job["construction"]["parameters"] = parameters.clone();
            job["construction"]["component_inputs"] = json!(names);
            job["projected_input"] =
                json!({"name":name,"struct_impl_hash":pin,"rules":input["rules"]});
            if !calls.is_empty() {
                job["projected_input"]["calls"] = json!(calls);
            }
        }
        Ok(())
    }
}

pub(super) fn scalar(
    value: &Initializer,
    inputs: Option<&[String]>,
    expected: &str,
    abi: &llmlang_spg::structure_layout::TargetAbiProfile,
) -> Result<Value> {
    let (kind, literal) = match value {
        Initializer::Arithmetic { op, left, right } if llmlang_spg::scalar_integer_kind(expected).is_some() => {
            return Ok(json!({"op":op,"integer":expected,
                "left":scalar(left,inputs,expected,abi)?,"right":scalar(right,inputs,expected,abi)?}));
        }
        Initializer::Choice { test, yes, no } if inputs.is_some() => {
            return Ok(json!([
                test,
                scalar(yes, inputs, expected, abi)?,
                scalar(no, inputs, expected, abi)?
            ]))
        }
        Initializer::Input(i) => (
            inputs
                .and_then(|a| a.get(*i))
                .ok_or_else(|| validation("missing component input"))?
                .as_str(),
            json!({"slot":i}),
        ),
        Initializer::I64(n) => ("I64", json!(n)),
        Initializer::Bool(b) => ("Bool", json!(b)),
        Initializer::Pod(n) => n.typed(abi).map_err(validation)?,
        _ => return Err(validation("expected scalar initializer")),
    };
    if kind != expected {
        return Err(validation(
            "initialize host-order fields with exact types in declaration order",
        ));
    }
    Ok(literal)
}
