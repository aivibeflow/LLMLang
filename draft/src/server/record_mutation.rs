//! Resolve every place against the selected package. The solver uses distinct
//! symbols per parameter even when several arguments share a declaration.
mod evidence;
mod immutable;
pub(super) use evidence::check as check_evidence;
use super::{
    changes, native,
    structural_result::{record_layout, CheckedRow},
    validation, Package, Result,
};
use llmlang_spg::{
    named_function_text::{
        record_mutation::{self, Read, Step},
        NamedFunctionText,
    },
    structure::receiver_type,
    FunctionSignature,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;

fn place(slot: usize, field: &str) -> String {
    format!("p{slot}_{field}")
}

/// A component and its ancestors can both constrain the same leaf.
/// Resolve field operands against the exact physical occurrence. Shared
/// operands are entry facts and never count as writes.
pub(super) fn affected(rule: &Value, writes: &[Value]) -> Result<bool> {
    let slot = rule["parameter_index"]
        .as_u64()
        .ok_or_else(|| validation("missing loan origin"))?;
    let path = |v: &Value| -> Result<Vec<String>> {
        v.as_array()
            .ok_or_else(|| validation("missing component path"))?
            .iter()
            .map(|s| {
                s.as_str()
                    .map(str::to_owned)
                    .ok_or_else(|| validation("invalid component member"))
            })
            .collect()
    };
    let prefix = path(&rule["component_path"])?;
    let mut pending = vec![&rule["predicate"]];
    while let Some(v) = pending.pop() {
        match v["op"].as_str() {
            Some("bool" | "int") => (),
            Some("binary") => pending.extend([&v["left"], &v["right"]]),
            Some("not") => pending.push(&v["operand"]),
            Some("field") => {
                let mut leaf = prefix.clone();
                leaf.extend(path(&v["path"])?);
                let key = format!("p{slot}_{}", leaf.join("."));
                if writes.iter().any(|w| w[0] == key) {
                    return Ok(true);
                }
            }
            _ => return Err(validation("unsupported loan invariant")),
        }
    }
    Ok(false)
}

/// Field keys are generated as p{slot}_{member} by place().
pub(super) fn phase_reads(mutation: &Value, fields: &[Value], output: bool) -> Result<Vec<Value>> {
    let Some(slot) = mutation["result_slot"].as_u64() else { return Ok(fields.to_vec()) };
    let count = mutation["input_count"].as_u64().ok_or_else(|| validation("missing input count"))?;
    let prefix = format!("p{slot}_");
    Ok(fields.iter().filter(|f| {
        let matches = f[0].as_str().is_some_and(|key| key.starts_with(&prefix));
        if output { matches } else { slot < count || !matches }
    }).cloned().collect())
}

pub(super) fn project(
    package: &Package,
    sig: &FunctionSignature,
    provided: &str,
    source: &str,
    target: native::Target<'_>,
) -> Result<(NamedFunctionText, Value, CheckedRow, Value)> {
    if target != native::LINUX_X86_64 {
        return Err(validation("record mutation requires Linux x86-64 scope"));
    }
    changes::check_exact_function_contract(package, provided)?;
    let contracts = &package.tables["contract_rules"];
    let claims = contracts
        .values()
        .filter(|r| r["contract_hash"] == provided)
        .collect::<Vec<_>>();
    let scheduled = matches!(claims.as_slice(), [rule] if rule["kind"] == "scheduling_effects");
    if !scheduled && !claims.is_empty()
        && !matches!(claims.as_slice(),[rule] if super::record_result::is_record_result(rule) && sig.typed["result"]["struct_impl_hash"].is_string())
    {
        return Err(validation(
            "record mutation requires an empty, record_result or supported scheduling-only function contract",
        ));
    }
    let (text, body) = record_mutation::project(&sig.typed, source).map_err(validation)?;
    if scheduled {
        if immutable::applies(package,&body)? {
            return Err(validation("qualified record paths require an empty function contract"));
        }
    } else if let Some(rule) = claims.first() {
        if body.immutable_exits() && super::record_result::transfer_slot(&sig.typed).is_some() {
            super::record_result::validate_projection(package, &sig.typed, rule)?;
        } else {
            if body.qualified() || immutable::applies(package,&body)? {
                return Err(validation("qualified record paths require an empty function contract"));
            }
            result_fields(&body, &sig.typed, package)?;
        }
    }
    if super::record_call::multiple_values(sig) {
        super::record_call::value_call(package, sig, provided)?;
    }
    let cleanup = sig.typed["parameters"][0]["name"] == "self";
    if cleanup
        && (body.parameters.len() != 1
            || body.result != "Unit"
            || !matches!(receiver_type(&body.parameters[0]),
                Some((_, llmlang_spg::structure::ReceiverMode::Exclusive))))
    {
        return Err(validation("cleanup requires one exclusive receiver and Unit result"));
    }
    let (checked, mut job) = plan(
        package,
        &body,
        syn::parse_str(&text.text).map_err(validation)?,
        cleanup,
    )?;
    if claims.is_empty() && job.get("transfer_release").is_some() {
        return Err(validation("mixed release transfer requires record_result"));
    }
    if cleanup {
        job["cleanup_provider"] = json!(true);
    } else if scheduled && !job["selected_cleanups"].is_array() {
        return Err(validation("bounded mutation requires a checked cleanup plan"));
    }
    Ok((text, body.ast().map_err(validation)?, checked, job))
}

fn transfer_release(owner: usize, selected: &Value) -> Value {
    json!({"owner":owner,"selected":selected,"owner_exit":"transfer","cleanup_sequence":[]})
}

// Reuse the single-root physical walk for every occurrence. The solver
// namespace includes the ABI argument index even for identical child types.
fn composed_values(
    package: &Package,
    inputs: &[Value],
    result: &Value,
    returned: Option<usize>,
    syntax: syn::Block,
) -> Result<Option<(CheckedRow, Value)>> {
    let mixed = llmlang_spg::named_function_text::record_call::mixed_owner(inputs);
    let transfer = mixed.is_some_and(|i| &inputs[i] == result);
    let mut composed = mixed.is_some();
    for ty in inputs {
        let ty = if mixed.is_some() { super::record_result::source_type(ty) } else { ty };
        let Some(pin) = ty["struct_impl_hash"].as_str() else { return Ok(None) };
        let d = super::native_record::declaration(package, pin)?;
        composed |= !d.parents.is_empty() || d.fields.iter().any(|f|
            matches!(f.kind, llmlang_spg::structure::MemberType::Structure { .. }));
    }
    if !composed && inputs.len() != 1 { return Ok(None); }
    if (returned.is_some() && !inputs.contains(result)) || returned.is_some_and(|i| inputs.get(i) != Some(result)) {
        return Err(validation("expected an exact whole composed result"));
    }
    let mut layouts = BTreeMap::new();
    let mut roles = Vec::new();
    let mut rules = Vec::new();
    let mut fields = Vec::new();
    let mut release = None;
    let output = returned.is_none().then_some(result);
    for (i, ty) in inputs.iter().chain(output).enumerate() {
        let (row, job) = super::record_result::view(package, ty, transfer)?;
        if mixed == Some(i) {
            release = job.get("root_release").map(|op| transfer_release(i, op));
        } else if i == inputs.len() && release.as_ref().map(|r| &r["selected"]) != job.get("root_release") {
            return Err(validation("changed root release at record call result"));
        }
        let ty = super::record_result::source_type(ty);
        for (pin, layout) in row.layouts {
            if layouts.insert(pin, layout.clone()).is_some_and(|old| old != layout) {
                return Err(validation("inconsistent component layouts across value arguments"));
            }
        }
        roles.push(json!({"name":format!("p{i}"),"shape":ty}));
        for mut rule in job["rules"].as_array().ok_or_else(|| validation("missing component rules"))?.clone() {
            rule["parameter_index"] = json!(i);
            rules.push(rule);
        }
        for field in job["mutation"]["record_fields"].as_array().ok_or_else(|| validation("missing component fields"))? {
            let suffix = field["name"].as_str().and_then(|s| s.strip_prefix("p0_"))
                .ok_or_else(|| validation("missing physical field path"))?;
            fields.push(json!({"name":place(i,suffix),"type":field["type"]}));
        }
    }
    fields.sort_by(|a,b| a["name"].as_str().cmp(&b["name"].as_str()));
    let mut job = json!({"signature":{"roles":roles,"compatibility":"static"},"rules":rules,
        "mutation":{"whole_value":true,"record_fields":fields,"parameters":{},"steps":[],
        "input_count":inputs.len(),"result_slot":returned.unwrap_or(inputs.len())}});
    if let Some(edge) = release {
        job["transfer_release"] = edge;
    }
    Ok(Some((CheckedRow { body:syntax, layouts }, job)))
}

pub(super) fn plan(
    package: &Package,
    body: &record_mutation::Body,
    syntax: syn::Block,
    cleanup: bool,
) -> Result<(CheckedRow, Value)> {
    if !cleanup && body.multi_update() { return immutable::update(package,body,syntax); }
    if !cleanup && immutable::applies(package,body)? {
        return immutable::plan(package,body,syntax);
    }
    let copies = body.parameters.iter().filter(|p| p["struct_impl_hash"].is_string()).count() > 1;
    if copies && body.steps.is_empty() {
        let Read::Slot(slot) = body.returned else { return Err(validation("missing composed result slot")) };
        if let Some(plan) = composed_values(package, &body.parameters, &body.result, Some(slot), syntax.clone())? {
            return Ok(plan);
        }
    }
    let composed_layout = if cleanup || (body.steps.is_empty() && !copies) {
        let (pin, _) = receiver_type(&body.parameters[0])
            .ok_or_else(|| validation("missing exact record input"))?;
        let d = super::native_record::declaration(package, pin)?;
        !d.parents.is_empty() || d.fields.iter().any(|f| matches!(&f.kind, llmlang_spg::structure::MemberType::Scalar(t) if matches!(t.as_str(),"IWord"|"UWord")))
            || d.fields
                .iter()
                .any(|f| matches!(f.kind, llmlang_spg::structure::MemberType::Structure { .. } | llmlang_spg::structure::MemberType::Constant { .. }))
    } else {
        false
    };
    if composed_layout || body.qualified() {
        return super::parent_record::mutation(package, body, syntax, &[], cleanup);
    }
    flat_plan(package, &body.parameters, &body.steps, &body.returned, &body.result, syntax, cleanup)
}

/// Project immutable public record arguments at their original positions.
/// For multiple copies, append a fresh result role behind the input slots.
pub(super) fn result_call_plan(
    package: &Package,
    inputs: &[Value],
    result: &Value,
    syntax: syn::Block,
) -> Result<(CheckedRow, Value)> {
    if llmlang_spg::named_function_text::record_call::mixed_owner(inputs).is_some() {
        return composed_values(package,inputs,result,None,syntax)?
            .ok_or_else(||validation("missing mixed record result components"));
    }
    if !inputs.is_empty() && inputs.iter().all(|ty|ty["borrow"]=="shared") {
        let shapes = inputs.iter().map(|ty|super::record_result::source_type(ty).clone()).collect::<Vec<_>>();
        return composed_values(package,&shapes,result,None,syntax)?
            .ok_or_else(||validation("missing shared record result components"));
    }
    if inputs.len() == 1 && inputs[0]["struct_impl_hash"].is_string() {
        return composed_values(package, inputs, result, None, syntax)?
            .ok_or_else(|| validation("missing typed result components"));
    }
    if inputs.iter().filter(|p| p["struct_impl_hash"].is_string()).count() > 1 {
        if let Some(plan) = composed_values(package, inputs, result, None, syntax.clone())? {
            return Ok(plan);
        }
        // The public result has no alias to any input. Give it its own
        // role even if all input records share a declaration.
        let mut roles = inputs.to_vec();
        roles.push(result.clone());
        let (row, mut job) = flat_plan(package, &roles, &[], &Read::Slot(inputs.len()), result, syntax, false)?;
        job["mutation"]["input_count"] = json!(inputs.len());
        return Ok((row, job));
    }
    let slot = inputs.iter().position(|ty| ty == result)
        .ok_or_else(|| validation("missing whole record result slot"))?;
    flat_plan(package, inputs, &[], &Read::Slot(slot), result, syntax, false)
}

fn flat_plan(
    package: &Package,
    inputs: &[Value],
    updates: &[Step],
    returned: &Read,
    result: &Value,
    syntax: syn::Block,
    cleanup: bool,
) -> Result<(CheckedRow, Value)> {
    let copies = inputs.iter().filter(|p| p["struct_impl_hash"].is_string()).count() > 1;
    let contracts = &package.tables["contract_rules"];
    let mut layouts = BTreeMap::new();
    let mut fields = BTreeMap::new();
    let mut rules = Vec::new();
    let mut roles = Vec::new();
    let mut parameters = json!({});
    for (i, ty) in inputs.iter().enumerate() {
        let Some((pin, _)) = receiver_type(ty) else {
            parameters[format!("a{i}")] = ty.clone();
            continue;
        };
        let (decl, layout, type_hash) = if cleanup {
            super::structural_result::cleanup_layout(package, pin)?
        } else {
            record_layout(package, pin, "mutation", true)?
        };
        if (copies || updates.is_empty()) && decl.copy_policy != llmlang_spg::structure::CopyPolicy::Copyable {
            return Err(validation("whole value requires a copyable record"));
        }
        layouts.insert(pin.into(), layout);
        for f in decl.fields {
            let kind = serde_json::to_value(f.kind)?;
            if !record_mutation::scalar(&kind) {
                return Err(validation("record mutation requires flat scalar fields"));
            }
            fields.insert(place(i, &f.name), kind);
        }
        let contract = decl
            .contract_hash
            .ok_or_else(|| validation("missing static structure invariant"))?;
        let row = package.tables["contracts"]
            .get(&contract)
            .ok_or_else(|| validation("missing structure contract"))?;
        let selected = contracts
            .values()
            .filter(|r| r["contract_hash"] == contract)
            .collect::<Vec<_>>();
        if row["contract_kind"] != "structure"
            || row["state_signature"]["compatibility"] != "static"
            || !selected.iter().any(|r| r["kind"] == "invariant")
            || selected.iter().any(|r| {
                !matches!(r["kind"].as_str(), Some("invariant" | "transition"))
                    || !matches!(
                        r["check_boundary"].as_str(),
                        Some("write" | "operation_exit")
                    )
            })
        {
            return Err(validation(
                "expected static write or operation_exit invariants and transitions",
            ));
        }
        if (copies || updates.is_empty()) && selected.iter().any(|r| r["kind"] != "invariant") {
            return Err(validation("whole value requires invariant-only state"));
        }
        roles.push(json!({"name":format!("p{i}"),"shape":{"struct_impl_hash":pin},"signature":row["state_signature"]}));
        for rule in selected {
            let mut r = rule.clone();
            r["parameter_index"] = json!(i);
            r["struct_impl_hash"] = json!(pin);
            r["type_hash"] = json!(type_hash);
            r["layout_hash"] = package.tables["structure_types"][&type_hash]["layout_hash"].clone();
            rules.push(r);
        }
    }
    let field_type = |field: &str| {
        fields
            .get(field)
            .cloned()
            .ok_or_else(|| validation(format!("unknown record field {field}")))
    };
    let mut types = inputs.to_vec();
    let input = |read: &Read, types: &[Value]| -> Result<(Value, Value, Value)> {
        let (kind, value) = match read {
            Read::At {..} | Read::Path(_) | Read::OkOwner(_) | Read::Error(_) | Read::Binary {..} | Read::Select {..} | Read::Payload {..} | Read::FixedCast {..} | Read::WordCast {..} | Read::Variant {..} => return Err(validation("unexpected nested scalar read")),
            Read::Field { slot, field } => {
                let name = place(*slot, field);
                return Ok((field_type(&name)?, json!({"field":name}), json!([[name]])));
            }
            Read::Slot(i) => (
                types[*i].clone(),
                if *i < inputs.len() {
                    json!({"parameter":format!("a{i}")})
                } else {
                    json!({"local":format!("v{i}")})
                },
            ),
            Read::Unit => (json!("Unit"), Value::Null),
            Read::Pod(n) => {
                if n.is_word() { return Err(validation("word cast requires a selected qualified record")); }
                let abi = llmlang_spg::structure_layout::TargetAbiProfile::for_native_target(native::LINUX_X86_64).map_err(validation)?;
                let (kind, value) = n.typed(&abi).map_err(validation)?;
                (json!(kind),json!({"literal":value}))
            }
            Read::I64(v) => (json!("I64"), json!({"literal":v})),
            Read::Bool(v) => (json!("Bool"), json!({"literal":v})),
        };
        Ok((kind, value, json!([])))
    };
    let mut steps = Vec::new();
    for step in updates {
        steps.push(match step {
            Step::WriteAt { .. } | Step::ParentWrite { .. } | Step::WritePath { .. } | Step::ReturnIf { .. } => return Err(validation("mixed parent and flat mutation")),
            Step::Bind(read) => {
                let (ty, value, reads) = input(read, &types)?;
                let name = format!("v{}", types.len());
                types.push(ty);
                json!({"bind_local":name,"reads":reads,"value":value})
            }
            Step::Write { slot, field, value } => {
                let (ty, value, reads) = input(value, &types)?;
                let name = place(*slot, field);
                if ty != field_type(&name)? {
                    return Err(validation("incorrect record assignment type"));
                }
                json!({"write":[name],"reads":reads,"value":value})
            }
        });
    }
    if input(returned, &types)?.0 != *result {
        return Err(validation("incorrect record mutation result type"));
    }
    let checked = CheckedRow {
        body: syntax,
        layouts,
    };
    let record_fields = fields
        .into_iter()
        .map(|(name, ty)| json!({"name":name,"type":ty}))
        .collect::<Vec<_>>();
    let mut job = json!({"signature":{"roles":roles,"compatibility":"static"},"rules":rules,
        "mutation":{"record_fields":record_fields,"parameters":parameters,"steps":steps}});
    if copies {
        let Read::Slot(slot) = returned else { return Err(validation("missing record result slot")); };
        job["mutation"]["result_slot"] = json!(slot);
        job["mutation"]["input_count"] = json!(inputs.len());
    }
    if updates.is_empty() {
        job["mutation"]["whole_value"] = json!(true);
    }
    Ok((checked, job))
}

pub(super) fn checked(package: &Package, row: &Value) -> Result<(CheckedRow, Value)> {
    let sig = package.function_signature(row).map_err(validation)?;
    let (text, ast, mut checked, job) = project(
        package,
        &sig,
        row["provided_contract_hash"]
            .as_str()
            .ok_or_else(|| validation("missing mutation contract"))?,
        row["named_text"]["text"]
            .as_str()
            .ok_or_else(|| validation("missing mutation text"))?,
        llmlang_spg::target_scope(row).map_err(validation)?,
    )?;
    if serde_json::to_value(text)? != row["named_text"] || ast != row["canonical_body"] {
        return Err(validation(
            "record mutation differs from the exact named projection",
        ));
    }
    if job["cleanup_provider"] == true {
        let (receiver, _) = super::native_record::receiver_binding(package, row)?
            .ok_or_else(|| validation("missing cleanup receiver"))?;
        // Only paths accepted by the typed place reader reach emission.
        // Replace the receiver everywhere, including saved field reads.
        struct Receiver(syn::Ident);
        impl syn::visit_mut::VisitMut for Receiver {
            fn visit_expr_path_mut(&mut self, path: &mut syn::ExprPath) {
                if path.path.is_ident("self") { path.path = self.0.clone().into(); }
            }
        }
        syn::visit_mut::VisitMut::visit_block_mut(&mut Receiver(receiver), &mut checked.body);
    }
    Ok((checked, job))
}

// An integer result mapping is closed when the last assignment of each
// returned field reads a direct scalar argument. Never use an entry value
// or an earlier overwritten assignment to discharge this postcondition.
pub(super) fn result_fields(
    body: &record_mutation::Body,
    sig: &Value,
    package: &Package,
) -> Result<Vec<(String, syn::Expr)>> {
    let Read::Slot(owner) = body.returned else {
        return Err(validation("expected an owned result"));
    };
    let pin = body.result["struct_impl_hash"]
        .as_str()
        .ok_or_else(|| validation("missing result declaration"))?;
    let decl = super::native_record::declaration(package, pin)?;
    let mut final_values = BTreeMap::new();
    for step in &body.steps {
        if let Step::Write { slot, field, value } = step {
            if *slot == owner {
                final_values.insert(field, value);
            }
        }
    }
    decl.fields
        .into_iter()
        .map(|field| {
            let Some(Read::Slot(i)) = final_values.get(&field.name) else {
                return Err(validation(
                    "record_result requires a final scalar argument for every field",
                ));
            };
            let arg = &sig["parameters"][*i];
            if !matches!(arg["type"].as_str(), Some("U8" | "U16" | "U32" | "U64" | "I8" | "I16" | "I32" | "I64")) {
                return Err(validation("record_result requires integer scalar inputs"));
            }
            let name: syn::Ident = syn::parse_str(
                arg["name"]
                    .as_str()
                    .ok_or_else(|| validation("missing result input"))?,
            )
            .map_err(validation)?;
            Ok((field.name, syn::parse_quote!(#name)))
        })
        .collect()
}
