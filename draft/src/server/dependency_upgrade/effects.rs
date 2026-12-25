//! Reconstruct typed source effects for a selected scalar implementation.
//! These facts are inputs to verification. They do not certify a machine,
//! generated runtime, or any scheduling or feature clause in a future edition.
use super::*;
use llmlang_spg::scheduling::{
    check_scheduling_exclusions, SchedulingBoundary, SchedulingCall, SchedulingNode,
};
use llmlang_spg::SchedulingEffectEvidence;

#[derive(Serialize)]
pub(crate) struct SourceEffects {
    pub features: BTreeSet<&'static str>,
    feature_paths: BTreeMap<&'static str, Vec<String>>,
    // Exact identities include the owner as identical ImplHashes may
    // resolve their package calls in different import environments.
    inline_calls: BTreeMap<String, BTreeSet<String>>,
    publication_inputs: BTreeMap<String, Value>,
    scheduling_scope: &'static str,
    excluded_source_effects: [&'static str; 5],
}

fn identity(program: &Program, id: &str) -> String {
    format!("{}@{id}", program.name)
}

// The admitted IR contains scalar values, arithmetic, conditionals, local
// bindings, outcomes and linked calls. It contains no task, foreign, loan,
// cleanup, pointer or primitive operation. Check every call boundary before
// claiming absence, including an implementation with no contract clauses.
fn check_inline(root: &str, edges: &BTreeMap<String, BTreeSet<String>>) -> Result<()> {
    let boundaries: BTreeMap<_, Vec<_>> = edges
        .iter()
        .map(|(id, children)| {
            (
                id.as_str(),
                children
                    .iter()
                    .map(|c| {
                        SchedulingBoundary::ordinary(
                            llmlang_spg::CallableKind::Synchronous,
                            SchedulingCall::Exact(c),
                        )
                    })
                    .collect(),
            )
        })
        .collect();
    let local_evidence = SchedulingEffectEvidence::from_masks(0, 0).map_err(validation)?;
    let nodes = boundaries
        .iter()
        .map(|(&id, children)| {
            (
                id,
                SchedulingNode {
                    local_evidence,
                    boundaries: children.as_slice(),
                },
            )
        })
        .collect();
    // ADR-070's five levels, unrelated to ADR-076 textual feature names.
    if let Some(violation) =
        check_scheduling_exclusions(root, &nodes, 0b11111).map_err(validation)?
    {
        return Err(validation(format!(
            "unproved inline scheduling boundary {violation:?}"
        )));
    }
    Ok(())
}

pub(crate) fn resolve<'a>(
    server: &'a Server,
    owner: &'a Program,
    root: &str,
    target: native::Target<'_>,
) -> Result<SourceEffects> {
    let mut inline_calls = BTreeMap::<String, BTreeSet<String>>::new();
    let mut publication_inputs = BTreeMap::new();
    let mut direct = BTreeMap::<String, BTreeSet<&'static str>>::new();
    let mut pending = vec![(owner, root.to_owned(), false)];
    let mut active = BTreeSet::new();
    let mut visited = BTreeSet::new();
    while let Some((program, id, leaving)) = pending.pop() {
        let key = (program.name.as_str(), id.clone());
        let subject = identity(program, &id);
        if leaving {
            active.remove(&key);
            continue;
        }
        if active.contains(&key) {
            direct
                .entry(subject.clone())
                .or_default()
                .insert("lang.recursion");
        }
        if !visited.insert(key.clone()) {
            continue;
        }
        active.insert(key);
        if !publication_inputs.contains_key(&program.name) {
            publication_inputs.insert(program.name.clone(), program.publication_inputs()?);
        }
        let children = inline_calls.entry(subject.clone()).or_default();
        let features = direct.entry(subject).or_default();
        pending.push((program, id.clone(), true));
        let row = program.tables["functions"]
            .get(&id)
            .ok_or_else(|| validation(format!("missing callback helper {id}")))?;
        let scope = llmlang_spg::target_scope(row).map_err(validation)?;
        if !llmlang_spg::target_matches(scope, target) {
            return Err(validation(format!(
                "incompatible callback helper {id} for {target:?}"
            )));
        }
        let package = program.package();
        let typed = package.function_signature(row).map_err(validation)?;
        if typed.callable_kind() != llmlang_spg::CallableKind::Synchronous
            || native::requires_unsafe_call(&program.manifest.language_version, &typed.typed, row)
            || !unified_source::is_unified_row(&package, row)
            || unified_source::is_foreign_row(&package, row)
        {
            return Err(validation(format!(
                "unsupported callback helper effect or ABI {id}"
            )));
        }
        let signature = typed.into_unified_scalar().map_err(validation)?.typed;
        let (params, result) = scalar_backend::signature(&signature)?;
        for kind in params.iter().map(|(_, ty)| *ty).chain([result]) {
            match kind {
                "i64" => {
                    features.insert("lang.type.i64");
                }
                "u64" => {
                    features.insert("lang.type.u64");
                }
                "bool" | "i8" | "u8" | "i16" | "u16" | "i32" | "u32" => {}
                _ => {
                    return Err(validation(format!(
                        "unsupported callback helper type {kind} on {target:?}"
                    )))
                }
            }
        }
        let provided = row["provided_contract_hash"]
            .as_str()
            .ok_or_else(|| validation("missing callback helper contract"))?;
        scalar_contract(&program.tables, provided, &signature)?;
        // The checked application projection proves exact forwarding. Retain
        // a separate consumer occurrence per wrapper: sharing one consumer
        // must not create a Cartesian product of unrelated target choices.
        let body = unified_source::proof_ir(&package, row)?;
        intermediates(&body, features)?;
        let children = if let Some(app) =
            llmlang_spg::checked_callback::Application::from_body(&row["canonical_body"])
                .map_err(validation)?
        {
            let consumer = program.tables["functions"]
                .get(&app.consumer.impl_hash)
                .ok_or_else(|| validation("missing scalar callback consumer"))?;
            if !llmlang_spg::target_matches(
                llmlang_spg::target_scope(consumer).map_err(validation)?,
                target,
            ) {
                return Err(validation("incompatible callback consumer scope"));
            }
            let occurrence = format!("{}:{}", identity(program, &app.consumer.impl_hash), id);
            children.insert(occurrence.clone());
            direct
                .entry(occurrence.clone())
                .or_default()
                .insert("lang.indirect_call");
            inline_calls.entry(occurrence).or_default()
        } else {
            children
        };
        let mut local = BTreeSet::new();
        obligations::collect_pins(&body, &mut local);
        for edge in local {
            let child = program.tables["functions"]
                .get(&edge.callee_impl_hash)
                .ok_or_else(|| validation("missing exact callback helper"))?;
            let sig = package
                .function_signature(child)
                .map_err(validation)?
                .into_unified_scalar()
                .map_err(validation)?
                .typed;
            scalar_contract(&program.tables, &edge.required_contract_hash, &sig)?;
            children.insert(identity(program, &edge.callee_impl_hash));
            pending.push((program, edge.callee_impl_hash, false));
        }
        let mut packages = BTreeSet::new();
        obligations::collect_package_calls(&body, &mut packages)?;
        for edge in packages {
            let slot = &edge.package_slot;
            let (_, provider) = server
                .active_unified(slot)?
                .ok_or_else(|| validation(format!("missing callback provider {slot}")))?;
            if native_pins(program)?.get(slot).and_then(Option::as_deref)
                != Some(Server::unified_version_hash(provider)?)
            {
                return Err(validation(format!(
                    "stale or missing callback package pin {slot}"
                )));
            }
            let selected = publication::select_package_binding(
                provider,
                &edge,
                &edge.qualified_interface,
                target,
            )?;
            let sig = provider
                .package()
                .function_signature(&provider.tables["functions"][selected.implementation_hash])
                .map_err(validation)?
                .into_unified_scalar()
                .map_err(validation)?
                .typed;
            scalar_contract(&program.tables, &edge.required_contract_hash, &sig)?;
            scalar_contract(
                &provider.tables,
                provider.tables["interfaces"][&selected.interface_hash]["public_contract_hash"]
                    .as_str()
                    .ok_or_else(|| validation("missing callback public contract"))?,
                &sig,
            )?;
            children.insert(identity(provider, selected.implementation_hash));
            pending.push((provider, selected.implementation_hash.to_owned(), false));
        }
    }
    let start = identity(owner, root);
    check_inline(&start, &inline_calls)?;
    // Sorted BFS produces deterministic shortest witnesses without copying
    // all intermediate paths on a long chain.
    let mut feature_paths = BTreeMap::new();
    let mut parent = BTreeMap::from([(&start, None::<&String>)]);
    let mut queue = std::collections::VecDeque::from([&start]);
    while let Some(node) = queue.pop_front() {
        for &feature in &direct[node] {
            feature_paths.entry(feature).or_insert_with(|| {
                let mut path = Vec::new();
                let mut next = Some(node);
                while let Some(id) = next {
                    path.push(id.clone());
                    next = parent[id];
                }
                path.reverse();
                path
            });
        }
        for child in &inline_calls[node] {
            if !parent.contains_key(child) {
                parent.insert(child, Some(node));
                queue.push_back(child);
            }
        }
    }
    Ok(SourceEffects {
        features: feature_paths.keys().copied().collect(),
        feature_paths,
        inline_calls,
        publication_inputs,
        scheduling_scope: "typed_scalar_source",
        excluded_source_effects: [
            "kernel_entry",
            "coroutine_switch",
            "coroutine_wait",
            "thread_switch",
            "thread_block",
        ],
    })
}

/// Signature types cover parameters and call results. In the scalar IR,
/// literals and explicit conversions can also introduce an intermediate
/// type even when neither endpoint exposes it. Only inspect typed slots.
fn intermediates(ir: &Value, features: &mut BTreeSet<&'static str>) -> Result<()> {
    if let Some(items) = ir.as_array() {
        let tag = items.first().and_then(Value::as_str);
        let kind = if tag == Some("integer_conversion") {
            items.get(1).and_then(Value::as_str)
        } else {
            tag
        };
        match kind {
            Some("i64") => {
                features.insert("lang.type.i64");
            }
            Some("u64") => {
                features.insert("lang.type.u64");
            }
            Some("usize") => {
                return Err(validation(
                    "callback intermediate requires a target word profile",
                ))
            }
            _ => {}
        }
        for item in items {
            intermediates(item, features)?;
        }
    } else if let Some(arguments) = ir.get("arguments") {
        intermediates(arguments, features)?;
    }
    Ok(())
}

#[test]
fn checked_callback_intermediate_features() {
    let mut features = BTreeSet::new();
    intermediates(
        &json!([["return",{"arguments":[["bin","<",["i64",1],["i64",2]],["var","u64"]]}]]),
        &mut features,
    )
    .unwrap();
    assert_eq!(features, BTreeSet::from(["lang.type.i64"]));
    assert!(intermediates(
        &json!([[
            "return",
            ["integer_conversion", "usize", "checked", 1, 1, ["u32", 2]]
        ]]),
        &mut features
    )
    .is_err());
}

#[test]
fn unresolved_inline_effects_are_not_empty() {
    let mut graph = BTreeMap::from([("root".to_owned(), BTreeSet::from(["missing".to_owned()]))]);
    let error = check_inline("root", &graph).unwrap_err();
    assert!(error.message.contains("missing") && error.message.contains("Unresolved"));
    graph.insert("missing".into(), BTreeSet::from(["root".to_owned()]));
    check_inline("root", &graph).unwrap();
}
