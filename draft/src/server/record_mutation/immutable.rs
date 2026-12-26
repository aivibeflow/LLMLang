//! Transfer one owner on every path or read fixed scalar leaves through
//! explicit loans. No writes, destructor, implicit copy or escaping alias.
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
        return Ok(matches!(body.returned, Read::Field { .. }));
    }
    Ok(crate::native_record::declaration(package, pin)?.copy_policy == CopyPolicy::Forbidden)
}

pub(super) fn plan(
    package: &Package,
    body: &record_mutation::Body,
    syntax: syn::Block,
) -> Result<(CheckedRow, Value)> {
    let mut layouts = BTreeMap::new();
    let mut rules = Vec::new();
    let mut roles = Vec::new();
    let mut fields = BTreeMap::new();
    let mut owner = None;
    let mut origins = Vec::new();
    for (i, ty) in body.parameters.iter().enumerate() {
        if ty == "Bool" {
            continue;
        }
        let (pin, mode) = receiver_type(ty).ok_or_else(|| validation("missing record origin"))?;
        if mode == ReceiverMode::Owned && owner.replace(i).is_some() {
            return Err(validation("multiple live owners"));
        }
        let (row, job) = crate::parent_record::immutable_input(package, pin)?;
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
    let count = roles.len();
    let fields = fields
        .into_iter()
        .map(|(name, ty)| json!({"name":name,"type":ty}))
        .collect::<Vec<_>>();
    let job = json!({"signature":{"roles":roles,"compatibility":"static"},"rules":rules,
        "immutable_exits":{"parameters":body.parameters,"owner":owner,"moves":moves,"origins":origins},
        "mutation":{"whole_value":owner.is_some(),"record_fields":fields,"parameters":{},"steps":[],
        "input_count":count,"result_slot":owner.unwrap_or(count)}});
    Ok((
        CheckedRow {
            body: syntax,
            layouts,
        },
        job,
    ))
}
