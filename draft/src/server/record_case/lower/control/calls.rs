//! A call selects an exact public theorem by tuple equality. The scalar
//! proof has no access to the target body or its private comparison ABI.
use super::*;
use llmlang_spg::named_function_text::record_call::Reference;

impl Projection<'_, '_> {
    pub(super) fn call(
        &mut self,
        reference: &Reference,
        args: Vec<Fields>,
        body: &mut Vec<Value>,
    ) -> Result<Fields> {
        let package = self.calls.package;
        structural_result::record_sum::check_target(package, self.calls.row, reference)?;
        let (target, required) = match reference {
            Reference::Direct(r) => {
                self.calls
                    .pins
                    .insert((r.impl_hash.clone(), r.required_contract_hash.clone()));
                (
                    package.tables["functions"].get(&r.impl_hash),
                    &r.required_contract_hash,
                )
            }
            Reference::Package(r) => {
                self.calls.interfaces.insert(r.clone());
                (
                    package.tables["interfaces"].get(&r.required_interface_hash),
                    &r.required_contract_hash,
                )
            }
        };
        let target = target.ok_or_else(bad)?;
        let sig = match reference {
            Reference::Direct(_) => package.function_signature(target).map_err(validation)?,
            Reference::Package(call) => crate::record_call::retained_signature(
                package, call, crate::native::LINUX_X86_64,
            )?.signature,
        };
        let schema = Schema::new(package, &sig.typed)?;
        if schema.inputs.len() != args.len() {
            return Err(bad());
        }

        // A missing inactive payload has one canonical padding. A missing
        // active value is never allowed to match a theorem about zero.
        let mut inputs = Vec::new();
        for (shape, fields) in schema.inputs.iter().zip(args) {
            if fields.keys().any(|k| !shape.fields.contains_key(k)) {
                return Err(bad());
            }
            for (key, kind) in &shape.fields {
                let term = if let Some(term) = fields.get(key) {
                    term.clone()
                } else {
                    require_inactive(key, &fields, body)?;
                    zero(kind)
                };
                inputs.push((kind, term));
            }
        }
        let mut output = Fields::new();
        let matched = self.local("matched", "bool", body);
        for (key, kind) in &schema.output.fields {
            let name = self.local("payload", kind, body);
            output.insert(key.clone(), json!(["var", name]));
        }
        let mut found = false;
        for rule in package.tables["contract_rules"]
            .values()
            .filter(|r| r["contract_hash"] == *required && r["kind"] == "function_case")
        {
            let expanded = schema.expand(&rule["predicate"])?;
            let values = expanded["args"].as_array().ok_or_else(bad)?;
            let (args, result) = values.split_at(inputs.len());
            let mut tests = inputs
                .iter()
                .zip(args)
                .map(|((kind, term), value)| binary("==", term.clone(), json!([kind, value])))
                .collect::<Vec<_>>();
            // Pair adjacent clauses to avoid linear expression depth.
            while tests.len() > 1 {
                tests = tests
                    .chunks(2)
                    .map(|pair| match pair {
                        [a, b] => binary("&&", a.clone(), b.clone()),
                        _ => pair[0].clone(),
                    })
                    .collect();
            }
            let mut assignments = vec![json!(["assign", matched, ["bool", true]])];
            for ((path, kind), value) in schema.output.fields.iter().zip(result) {
                assignments.push(json!(["assign", output[path][1], [kind, value]]));
            }
            body.push(json!([
                "if",
                tests.pop().unwrap_or(json!(["bool", true])),
                assignments,
                []
            ]));
            found = true;
        }
        if !found {
            return Err(validation(
                "mixed call requires public function_case evidence",
            ));
        }
        // The VC requires coverage only under the live path guard, even if
        // the program discards the result or a later ? exits early.
        body.push(json!([
            "let",
            format!("case_covered_{matched}"),
            ["var", matched]
        ]));
        Ok(output)
    }

    fn local(&mut self, prefix: &str, kind: &str, body: &mut Vec<Value>) -> String {
        let name = format!("{prefix}_{}", self.types.len());
        self.types.insert(name.clone(), kind.to_owned());
        body.push(json!(["let_mut", name, zero(kind)]));
        name
    }
}

fn zero(kind: &str) -> Value {
    if kind == "bool" {
        json!(["bool", false])
    } else {
        json!([kind, 0])
    }
}
