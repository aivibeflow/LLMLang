//! Exact static component inventories for immutable transfers and disjoint updates.
use super::*;
use llmlang_spg::structure::{CopyPolicy, ReceiverMode};

pub(super) fn applies(package: &Package, body: &record_mutation::Body) -> Result<bool> {
    if !body.immutable_exits() {
        return Ok(false);
    }
    if body.parameters.len() > 1 || !body.steps.is_empty() {
        return Ok(true);
    }
    let (pin, mode) =
        receiver_type(&body.parameters[0]).ok_or_else(|| validation("missing record origin"))?;
    // Preserve existing single-root qualified observation and copy proofs.
    if mode != ReceiverMode::Owned {
        return Ok(matches!(body.returned, Read::Field { .. })
            && !crate::parent_record::local_borrowed_leaf(
                package, body, mode, &crate::native_record::declaration(package, pin)?,
            ));
    }
    Ok(crate::native_record::declaration(package, pin)?.copy_policy == CopyPolicy::Forbidden)
}

fn inputs(
    package: &Package,
    body: &record_mutation::Body,
    syntax: syn::Block,
) -> Result<(CheckedRow, Value, BTreeMap<String, Value>, Option<usize>)> {
    let mut layouts = BTreeMap::new();
    let mut rules = Vec::new();
    let mut roles = Vec::new();
    let mut fields = BTreeMap::new();
    let mut owner = None;
    let mut release = None;
    let mixed = llmlang_spg::named_function_text::record_call::mixed_owner(&body.parameters);

    for (i, ty) in body.parameters.iter().enumerate() {
        if ty == "Bool" {
            continue;
        }
        let (pin, mode) = receiver_type(ty).ok_or_else(|| validation("missing record origin"))?;
        if mode == ReceiverMode::Owned && owner.replace(i).is_some() {
            return Err(validation("multiple live owners"));
        }
        let transfer = body.immutable_exits() && mixed == Some(i) && *ty == body.result;
        let (row, job) = crate::parent_record::immutable_input(package, pin, transfer)?;
        if let Some(op) = job.get("root_release") {
            release = Some(super::transfer_release(i, op));
        }
        for (id, layout) in row.layouts {
            if layouts
                .insert(id, layout.clone())
                .is_some_and(|x| x != layout)
            {
                return Err(validation("inconsistent physical layouts"));
            }
        }
        roles.push(json!({"name":format!("p{i}"),"shape":{"struct_impl_hash":pin}}));
        for mut rule in job["rules"]
            .as_array()
            .ok_or_else(|| validation("missing input invariants"))?
            .clone()
        {
            rule["parameter_index"] = json!(i);
            rules.push(rule);
        }
        for field in job["mutation"]["record_fields"]
            .as_array()
            .ok_or_else(|| validation("missing physical leaves"))?
        {
            let path = field["name"]
                .as_str()
                .and_then(|n| n.strip_prefix("p0_"))
                .ok_or_else(|| validation("missing physical path"))?;
            if fields
                .insert(place(i, path), field["type"].clone())
                .is_some()
            {
                return Err(validation("ambiguous record origin"));
            }
        }
    }
    let count = roles.len();
    let leaves = fields
        .iter()
        .map(|(name, ty)| json!({"name":name,"type":ty}))
        .collect::<Vec<_>>();
    let mut job = json!({"signature":{"roles":roles,"compatibility":"static"},"rules":rules,
        "mutation":{"record_fields":leaves,"parameters":{},"steps":[],
        "input_count":count,"result_slot":owner.unwrap_or(count)}});
    if let Some(edge) = release {
        job["transfer_release"] = edge;
    }
    Ok((
        CheckedRow {
            body: syntax,
            layouts,
        },
        job,
        fields,
        owner,
    ))
}

pub(super) fn plan(
    package: &Package,
    body: &record_mutation::Body,
    syntax: syn::Block,
) -> Result<(CheckedRow, Value)> {
    let (row, mut job, fields, owner) = inputs(package, body, syntax)?;
    let mut origins = Vec::new();
    let mut live = owner;
    let mut next = body.parameters.len();
    let mut moves = Vec::new();
    let mut exit = |read: &Read, live: Option<usize>, early: bool| -> Result<()> {
        if let Some(slot) = live {
            if !matches!(read,Read::Slot(s) if *s==slot) {
                return Err(validation("wrong owner at return"));
            }
            origins.push(json!({"exit":if early{"early"}else{"normal"},"transfer":slot}));
        } else {
            let (slot, path) = match read {
                Read::Field { slot, field } => (*slot, std::slice::from_ref(field)),
                Read::Path(path) => (0, path.as_slice()),
                Read::At { slot, path } => (*slot, path.as_slice()),
                _ => return Err(validation("expected scalar loan read")),
            };
            if fields.get(&place(slot, &path.join("."))) != Some(&body.result) {
                return Err(validation("missing qualified scalar or wrong result width"));
            }
            origins.push(json!({"exit":if early{"early"}else{"normal"},"borrow":slot,"path":path}));
        }
        Ok(())
    };
    for step in &body.steps {
        match step {
            Step::Bind(Read::Slot(from)) if live == Some(*from) => {
                moves.push(json!([from, next]));
                live = Some(next);
                next += 1;
            }
            Step::ReturnIf { value, .. } => exit(value, live, true)?,
            _ => return Err(validation("unsupported immutable owner step")),
        }
    }
    exit(&body.returned, live, false)?;
    job["immutable_exits"] =
        json!({"parameters":body.parameters,"owner":owner,"moves":moves,"origins":origins});
    job["mutation"]["whole_value"] = json!(owner.is_some());
    Ok((row, job))
}

/// All roots are distinct record parameters. A local freezes a scalar at
/// the binding position. The sole owner (if any) stays live until return.
pub(super) fn update(
    package: &Package,
    body: &record_mutation::Body,
    syntax: syn::Block,
) -> Result<(CheckedRow, Value)> {
    let (row, mut job, fields, owner) = inputs(package, body, syntax)?;
    let mut locals = BTreeMap::<usize, Value>::new();
    let mut steps = Vec::new();
    let ty = |key: &str| {
        fields
            .get(key)
            .cloned()
            .ok_or_else(|| validation(format!("unknown physical field {key}")))
    };
    let scalar = |v: &Read, locals: &BTreeMap<usize, Value>| -> Result<(Value, Value, Value)> {
        let key = match v {
            Read::Field { slot, field } => place(*slot, field),
            Read::Path(path) => place(0, &path.join(".")),
            Read::At { slot, path } => place(*slot, &path.join(".")),
            Read::Slot(i) => {
                return Ok((
                    locals
                        .get(i)
                        .ok_or_else(|| validation("expected initialized scalar local"))?
                        .clone(),
                    json!({"local":format!("v{i}")}),
                    json!([]),
                ))
            }
            Read::I64(n) => return Ok((json!("I64"), json!({"literal":n}), json!([]))),
            Read::Bool(n) => return Ok((json!("Bool"), json!({"literal":n}), json!([]))),
            Read::Pod(n) if !n.is_word() => {
                let abi = llmlang_spg::structure_layout::TargetAbiProfile::for_native_target(
                    native::LINUX_X86_64,
                )
                .map_err(validation)?;
                let (kind, value) = n.typed(&abi).map_err(validation)?;
                return Ok((json!(kind), json!({"literal":value}), json!([])));
            }
            _ => return Err(validation("expected a fixed scalar leaf")),
        };
        Ok((ty(&key)?, json!({"field":key}), json!([[key]])))
    };
    let exit = |v: &Read, locals: &BTreeMap<usize, Value>| -> Result<Value> {
        if let Some(i) = owner {
            if !matches!(v,Read::Slot(j) if *j==i) {
                return Err(validation("missing owned result"));
            }
            return Ok(json!([]));
        }
        if matches!(v, Read::Unit) {
            return Ok(json!([]));
        }
        let (kind, _, reads) = scalar(v, locals)?;
        if kind != body.result {
            return Err(validation("incorrect qualified result type"));
        }
        Ok(reads)
    };
    for step in &body.steps {
        let (key, (kind, value, reads)) = match step {
            Step::Bind(v) => {
                let (kind, value, reads) = scalar(v, &locals)?;
                let i = body.parameters.len() + locals.len();
                locals.insert(i, kind);
                steps.push(json!({"bind_local":format!("v{i}"),"reads":reads,"value":value}));
                continue;
            }
            Step::ReturnIf { condition, value } => {
                steps.push(json!({"early_return":condition,"reads":exit(value,&locals)?}));
                continue;
            }
            Step::Write { slot, field, value } => (place(*slot, field), scalar(value, &locals)?),
            Step::WritePath { path, value } => (place(0, &path.join(".")), scalar(value, &locals)?),
            Step::WriteAt { slot, path, value } => {
                (place(*slot, &path.join(".")), scalar(value, &locals)?)
            }
            Step::ParentWrite { path, value } => (
                place(0, &path.join(".")),
                scalar(&Read::I64(*value), &locals)?,
            ),
        };
        if ty(&key)? != kind {
            return Err(validation("incorrect physical field assignment type"));
        }
        steps.push(json!({"write":[key],"value":value,"reads":reads}));
    }
    job["mutation"]["steps"] = json!(steps);
    job["mutation"]["return_reads"] = exit(&body.returned, &locals)?;
    job["loan_update"] = json!({"parameters":body.parameters,"transfer":owner});
    Ok((row, job))
}
