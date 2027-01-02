//! Signed and qualified integer postconditions. Resolve source paths to
//! complete logical and physical occurrences before constructing SMT terms.
use super::*;
use crate::{parent_record, state_solver};
use llmlang_spg::named_function_text::record_mutation::Body;
type Fields = BTreeMap<String, String>;

pub(super) fn path(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Path(p) if p.attrs.is_empty() && p.qself.is_none() => {
            Some(p.path.get_ident()?.to_string())
        }
        Expr::Field(f) if f.attrs.is_empty() => {
            let Member::Named(member) = &f.member else {
                return None;
            };
            Some(format!("{}.{member}", path(&f.base)?))
        }
        _ => None,
    }
}

fn term(expr: &Expr, kind: &str, types: &Fields, values: &Fields) -> Result<String> {
    let bad = || validation(format!("expected exact {kind} record_result operand"));
    Ok(match expr {
        Expr::Paren(p) if p.attrs.is_empty() => term(&p.expr, kind, types, values)?,
        Expr::Lit(l) if l.attrs.is_empty() => {
            let Lit::Int(n) = &l.lit else {
                return Err(bad());
            };
            if !n.suffix().is_empty() && n.suffix() != kind.to_ascii_lowercase() {
                return Err(bad());
            }
            n.base10_parse::<u128>().map_err(validation)?.to_string()
        }
        Expr::Unary(u)
            if u.attrs.is_empty() && matches!(u.op, syn::UnOp::Neg(_)) && kind.starts_with('I') =>
        {
            format!("(- {})", term(&u.expr, kind, types, values)?)
        }
        Expr::Binary(b) if b.attrs.is_empty() => {
            let a = term(&b.left, kind, types, values)?;
            let c = term(&b.right, kind, types, values)?;
            match b.op {
                BinOp::Add(_)=>format!("(+ {a} {c})"),
                BinOp::Sub(_)=>format!("(- {a} {c})"),
                BinOp::Mul(_)=>format!("(* {a} {c})"),
                BinOp::Div(_)=>format!("(let ((a {a}) (b {c})) (ite (= b 0) 0 (let ((q (div (abs a) (abs b)))) (ite (= (< a 0) (< b 0)) q (- q)))))"),
                _=>return Err(bad())
            }
        }
        _ => {
            let key = path(expr).ok_or_else(bad)?;
            if types.get(&key).map(String::as_str) != Some(kind) {
                return Err(bad());
            }
            values.get(&key).ok_or_else(bad)?.clone()
        }
    })
}

fn shape(package: &Package, ty: &Value, transfer: bool) -> Result<(Fields, Value)> {
    let (_, job) = view(package, ty, transfer)?;
    let mut fields = Fields::new();
    for field in job["mutation"]["record_fields"]
        .as_array()
        .ok_or_else(|| validation("missing typed fields"))?
    {
        let name = field["name"]
            .as_str()
            .and_then(|s| s.strip_prefix("p0_"))
            .ok_or_else(|| validation("missing physical name"))?;
        let kind = field["type"]
            .as_str()
            .ok_or_else(|| validation("missing field width"))?;
        state_solver::integer_bounds(kind)?;
        if fields.insert(name.into(), kind.into()).is_some() {
            return Err(validation("duplicate physical field"));
        }
    }
    Ok((fields, job["rules"].clone()))
}

fn guarantee(
    claim: &BTreeMap<String, Expr>,
    output: &Fields,
    types: &Fields,
    arguments: &Fields,
) -> Result<Fields> {
    if claim.keys().ne(output.keys()) {
        return Err(validation(
            "record_result must map each exact result leaf once",
        ));
    }
    output
        .iter()
        .map(|(name, kind)| Ok((name.clone(), term(&claim[name], kind, types, arguments)?)))
        .collect()
}

pub(crate) fn validate(package: &Package, sig: &Value, rule: &Value) -> Result<()> {
    let transfer = transfer_slot(sig).is_some();
    let (output, _) = shape(package, &sig["result"], transfer)?;
    let mut types = Fields::new();
    for arg in sig["parameters"]
        .as_array()
        .ok_or_else(|| validation("missing record_result inputs"))?
    {
        let (input, _) = shape(package, &arg["type"], transfer)?;
        for (p, k) in input {
            let name = format!("{}.{p}", arg["name"].as_str().unwrap());
            if types.insert(name, k).is_some() {
                return Err(validation("duplicate record_result source"));
            }
        }
    }
    let claim = fields(&rule["predicate"])?.ok_or_else(|| validation("missing record_result"))?;
    guarantee(&claim, &output, &types, &types)?;
    Ok(())
}

pub(super) fn job(
    package: &Package,
    id: &str,
    obligation: &Value,
    rule: &Value,
    sig: &Value,
    claim: &BTreeMap<String, Expr>,
    helper_projection: Option<llmlang_spg::canonical_ast::ScalarBody>,
) -> Result<Value> {
    let row = &package.tables["functions"][id];
    let parameters = sig["parameters"]
        .as_array()
        .ok_or_else(|| validation("missing parameters"))?;
    let root = &sig["result"];
    let pin = root["struct_impl_hash"]
        .as_str()
        .ok_or_else(|| validation("missing record_result type"))?;
    let mut job = obligation.clone();
    let mut script = String::new();
    let mut goals = Vec::new();
    let transfer = transfer_slot(sig);
    let closed = parameters.is_empty() && row["canonical_body"]["body"]["kind"]
        == llmlang_spg::named_function_text::parent_record::KIND;
    let flat = !closed && parameters.iter().all(|p| p["type"].is_string());
    let (types, output, premises) = if flat {
        let mut types = Fields::new();
        for p in sig["parameters"].as_array().unwrap() {
            let ty = p["type"]
                .as_str()
                .ok_or_else(|| validation("expected scalar parameter"))?;
            state_solver::integer_bounds(ty)?;
            types.insert(p["name"].as_str().unwrap().into(), ty.into());
        }
        let (d, l, t) =
            crate::structural_result::value_layout(package, pin, "typed result", true, crate::native::LINUX_X86_64)?;
        let mut output = Fields::new();
        for f in d.fields {
            let MemberType::Scalar(k) = f.kind else {
                return Err(validation("expected scalar result"));
            };
            state_solver::integer_bounds(&k)?;
            output.insert(f.name, k);
        }
        (
            types,
            output,
            json!({"layout_hash":l.layout_hash(),"type_hash":t,"contract_hash":d.contract_hash}),
        )
    } else {
        let (output, result_rules) = shape(package, root, transfer.is_some())?;
        let mut types = Fields::new();
        let mut input_rules = Vec::new();
        for p in parameters {
            let name = p["name"].as_str().unwrap();
            if let Some(kind) = p["type"].as_str() {
                state_solver::integer_bounds(kind)?;
                types.insert(name.to_owned(), kind.to_owned());
            } else {
                let (inputs, rules) = shape(package, &p["type"], transfer.is_some())?;
                for (path, k) in inputs {
                    types.insert(format!("{name}.{path}"), k);
                }
                for mut rule in rules.as_array().unwrap().clone() {
                    rule["argument_name"] = json!(name);
                    input_rules.push(rule);
                }
            }
        }
        (
            types,
            output,
            json!({"input":input_rules,"result":result_rules}),
        )
    };
    let args = state_solver::arguments(&mut script, &json!(types))?;
    if !flat {
        for r in premises["input"].as_array().unwrap() {
            let predicate = state_solver::term(&r["predicate"], &mut |operand| {
                let key = std::iter::once(&r["argument_name"])
                    .chain(r["component_path"].as_array().unwrap())
                    .chain(
                        operand["path"]
                            .as_array()
                            .ok_or_else(|| validation("missing invariant path"))?,
                    )
                    .map(|v| v.as_str().ok_or_else(|| validation("bad invariant path")))
                    .collect::<Result<Vec<_>>>()?
                    .join(".");
                args.get(&key)
                    .cloned()
                    .ok_or_else(|| validation("invalid invariant field"))
            })?;
            writeln!(script, "(assert {predicate})").unwrap();
        }
    }
    let promised = guarantee(claim, &output, &types, &args)?;
    if helper_projection.is_some() && (!flat || !parameters.is_empty()) {
        return Err(validation("expected a closed helper result"));
    }
    let actual = if flat {
        // Expand only checked calls. The field expressions still generate
        // their own arithmetic obligations under the original caller's pins.
        let body = if let Some(body) = helper_projection {
            crate::structural_result::checked_row(package, row)?
                .ok_or_else(|| validation("missing checked constructor"))?;
            body
        } else {
            crate::unified_source::decode_row(package, row)?.body
        };
        let symbols = sig["parameters"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| args[p["name"].as_str().unwrap()].clone())
            .collect();
        let d = native_record::declaration(package, pin)?;
        let model = crate::record_values::Model::build(&body, symbols, Some(&d))?;
        script.push_str(&model.script);
        goals.extend(model.arithmetic);
        model.result
    } else if crate::record_call::covers(row) {
        let checked = crate::record_call::checked(package, row)?;
        if let Some(edge) = checked.jobs.first().and_then(|j| j.get("transfer_release")) {
            job["transfer_release"] = edge.clone();
        }
        let (slots, reference, _) = checked.public_mapping(row)?;
        let callee = &checked.call.callee_impl_hash;
        let provider = &package.tables["functions"][callee];
        let formal = package
            .function_signature(provider)
            .map_err(validation)?
            .typed;
        let formals = formal["parameters"].as_array().unwrap();
        if slots.len() != formals.len()
            || formal["result"] != *root
            || checked.call.required_contract_hash != obligation["contract_hash"]
        {
            return Err(validation("incorrect typed record_result substitution"));
        }
        let layout = &checked.outcome.layouts[pin];
        job["public_result_call"] = json!({"callee_impl_hash":callee,"reference":reference,
            "required_contract_hash":checked.call.required_contract_hash,"argument_slots":slots,
            "function_signature_hash":provider["function_signature_hash"],"layout_hash":layout.layout_hash(),
            "type_hash":layout.type_hash().map_err(validation)?});
        // Instantiate only the exact public mapping on the ordered actuals.
        let mut actual_types = Fields::new();
        let mut actual_values = Fields::new();
        for (slot, formal) in slots.iter().zip(formals) {
            let actual = slot
                .as_u64()
                .and_then(|i| parameters.get(i as usize))
                .filter(|p| p["type"] == formal["type"])
                .ok_or_else(|| validation("invalid typed slot"))?;
            for (key, kind) in &types {
                let (stem, suffix) = key.split_at(key.find('.').unwrap_or(key.len()));
                if actual["name"] == stem {
                    let dest = format!("{}{suffix}", formal["name"].as_str().unwrap());
                    actual_types.insert(dest.clone(), kind.clone());
                    actual_values.insert(dest, args[key].clone());
                }
            }
        }
        guarantee(claim, &output, &actual_types, &actual_values)?
    } else if row["canonical_body"]["body"]["kind"]
        == llmlang_spg::named_function_text::record_mutation::KIND
    {
        let body: Body = serde_json::from_value(row["canonical_body"]["body"].clone())?;
        if let Some(slot) = transfer {
            // Only the provider knows that each leaf comes from the live
            // owner. Callers above get just the required public equations.
            let (_, checked) = crate::record_mutation::checked(package, row)?;
            let exits = &checked["immutable_exits"];
            if !body.immutable_exits() || exits["owner"] != slot {
                return Err(validation("missing exact whole-owner transfer"));
            }
            job["immutable_exits"] = exits.clone();
            if let Some(edge) = checked.get("transfer_release") {
                job["transfer_release"] = edge.clone();
            }
            let name = parameters[slot]["name"].as_str().unwrap();
            output
                .keys()
                .map(|path| {
                    let v = args
                        .get(&format!("{name}.{path}"))
                        .ok_or_else(|| validation("missing transferred result leaf"))?;
                    Ok((path.clone(), v.clone()))
                })
                .collect::<Result<Fields>>()?
        } else {
            let finals = crate::record_mutation::result_fields(&body, sig, package)?
                .into_iter()
                .collect();
            guarantee(&finals, &output, &types, &args)?
        }
    } else {
        let (_, jobs) = parent_record::checked(package, row)?;
        let construction = jobs
            .iter()
            .find(|j| j["construction"]["component_path"] == json!([]))
            .ok_or_else(|| validation("missing root construction"))?;
        let mut resolved;
        let construction = if closed {
            if construction.get("projected_input").is_some() || premises["input"] != json!([]) {
                return Err(validation("unexpected closed constructor input"));
            }
            resolved = construction.clone();
            resolved["construction"]["component_inputs"] = json!([]);
            &resolved
        } else { construction };
        let mut input = premises["input"].clone();
        if construction["projected_input"].get("sources").is_none() {
            for r in input.as_array_mut().unwrap() {
                r.as_object_mut().unwrap().remove("argument_name");
            }
        }
        if construction["construction"]["parameters"] != json!(types)
            || (!closed && construction["projected_input"]["rules"] != input)
        {
            return Err(validation("typed record_result input context mismatch"));
        }
        state_solver::component_values(&mut script, construction, &mut goals, &args)?
    };
    if output.keys().ne(actual.keys()) {
        return Err(validation("missing actual output path"));
    }
    let mut result = Fields::new();
    let mut expected = Fields::new();
    for (i, (name, kind)) in output.iter().enumerate() {
        let a = format!("result_{i}");
        let b = format!("expected_{i}");
        writeln!(
            script,
            "(define-fun {a} () Int {})\n(define-fun {b} () Int {})",
            actual[name], promised[name]
        )
        .unwrap();
        let (lo, hi) = state_solver::integer_bounds(kind)?;
        goals.push(format!("(and (<= {lo} {a} {hi}) (= {a} {b}))"));
        result.insert(name.clone(), a);
        expected.insert(name.clone(), b);
    }
    job["implementation_hash"] = json!(id);
    job["struct_impl_hash"] = json!(pin);
    job["signature"] = json!({"roles":[{"name":"result","shape":root}]});
    job["rule_hash"] = rule["rule_hash"].clone();
    job["record_result"] = json!({"script":script,"guarantee":format!("(and {})",goals.join(" ")),"inputs":args,"result":result,"expected":expected});
    job["typed_paths"] = json!({"schema":"llmlang-record-result-paths/v1","inputs":types,"result":output,
        "signature_hash":row["function_signature_hash"],"premises":premises,"target":["x86_64","linux"]});
    let edge = if let Some(call) = job.get("public_result_call") {
        Some((&job["implementation_hash"], &call["callee_impl_hash"]))
    } else if job["kind"] == "call_refinement" {
        Some((&job["caller_impl_hash"], &job["implementation_hash"]))
    } else {
        None
    };
    if let Some((caller, callee)) = edge {
        let mut obligations = package.tables["verification_obligations"]
            .values()
            .filter(|o| {
                o["kind"] == "call_compatibility"
                    && o["caller_impl_hash"] == *caller
                    && o["callee_impl_hash"] == *callee
                    && o["caller_required_contract_hash"] == obligation["contract_hash"]
            });
        let selected = obligations
            .next()
            .filter(|_| obligations.next().is_none())
            .ok_or_else(|| validation("missing unique typed record_result call context"))?;
        job["typed_paths"]["selected_call"] = selected.clone();
    }
    job["context_hash"] = json!(crate::hash(&("llmlang-record-result-paths/v1", &job))?);
    Ok(job)
}
