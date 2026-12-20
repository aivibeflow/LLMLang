//! Compose ordinary-validator control coverage under exact returning providers.
//! Native behavior, provider totality and publication remain separate.

use super::{
    ordinary_layout_totality::CheckedLayout, ordinary_prefix_bounds::CheckedPrefix,
    ordinary_record_access::CheckedRecordQueries,
};
use crate::{
    frame_validator::{checked_provider_facts, resolve_providers},
    hash, native, validation, Package, Result,
};
use llmlang_spg::canonical_ast::{
    frame_validator::{
        dispatch::checked_ordinary_dispatch, state::checked_ordinary_state, ORDINARY_BODY_HASH,
    },
    DirectCall, ScalarBody, Statement as S, BOOTSTRAP_LENGTH_CONTRACT,
};
use serde::Serialize;
use serde_json::{json, Value};

const RECORD_LOOP: &str = "/body/statements/23";
const CLEARING_LOOP: &str = "/body/statements/23/body/24/then_branch/0";
const FINAL_RETURN: &str = "/body/statements/24";
const EARLY_REJECTS: [&str; 13] = [
    "/body/statements/1/then_branch/0",
    "/body/statements/5/then_branch/0",
    "/body/statements/6/then_branch/0",
    "/body/statements/12/then_branch/0",
    "/body/statements/15/then_branch/0",
    "/body/statements/23/body/1/then_branch/0",
    "/body/statements/23/body/4/then_branch/0",
    "/body/statements/23/body/7/then_branch/0",
    "/body/statements/23/body/20/then_branch/0/then_branch/0",
    "/body/statements/23/body/20/else_branch/0/then_branch/0",
    "/body/statements/23/body/22/statements/16/then_branch/1/then_branch/0",
    "/body/statements/23/body/22/statements/25/then_branch/2/then_branch/0",
    "/body/statements/23/body/22/statements/26/then_branch/0",
];
const CALL_PATHS: [&str; 5] = [
    "/body/statements/3/initializer",
    "/body/statements/4/initializer",
    "/body/statements/15/condition/left",
    "/body/statements/23/body/3/initializer",
    "/body/statements/23/body/6/initializer",
];

#[derive(Serialize)]
pub(super) struct Queries<'a> {
    pub correspondence: &'a str,
    pub header: &'a str,
    pub prefix: &'a str,
    pub record_and_tail: &'a str,
    pub block_state: &'a str,
    pub dispatch: &'a str,
    pub numeric: &'a str,
    pub layout_source_totality: &'a str,
}

#[derive(Debug, Default, Serialize)]
struct Inventory {
    rejecting_returns: Vec<String>,
    value_returns: Vec<String>,
    loops: Vec<String>,
    calls: Vec<(String, DirectCall)>,
}

fn collect(node: &Value, path: &str, inventory: &mut Inventory) -> Result<()> {
    match node {
        Value::Array(items) => {
            for (index, node) in items.iter().enumerate() {
                collect(node, &format!("{path}/{index}"), inventory)?;
            }
        }
        Value::Object(fields) => {
            match node["kind"].as_str() {
                Some("return") => {
                    if node["value"] == json!({"kind": "bool", "value": false}) {
                        inventory.rejecting_returns.push(path.into());
                    } else {
                        inventory.value_returns.push(path.into());
                    }
                }
                Some("while") => inventory.loops.push(path.into()),
                Some("direct_call") => {
                    inventory.calls.push((
                        path.into(),
                        serde_json::from_value(node["reference"].clone())?,
                    ));
                }
                Some(
                    "break" | "continue" | "for" | "loop" | "trap" | "await" | "callback_call"
                    | "interface_call",
                ) => {
                    return Err(validation(
                        "unsupported edge in ordinary validator control coverage",
                    ));
                }
                _ => {}
            }
            for (key, node) in fields {
                collect(node, &format!("{path}/{key}"), inventory)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// Recover the five ordered calls from the reopened ordinary validator body.
pub(super) fn reopened_calls(wire: &Value) -> Result<[DirectCall; 5]> {
    let mut inventory = Inventory::default();
    collect(wire, "", &mut inventory)?;
    inventory
        .calls
        .into_iter()
        .map(|(_, call)| call)
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| validation("reopened ordinary validator requires five calls"))
}

/// Independently classify control edges and call occurrences from the typed
/// tree. The exact state and dispatch checkers supply decrease and final value.
fn inspect(wire: &Value, expected_calls: &[DirectCall; 5]) -> Result<Inventory> {
    let mut inventory = Inventory::default();
    collect(wire, "", &mut inventory)?;
    let mut expected_rejects = EARLY_REJECTS.to_vec();
    expected_rejects.sort_unstable();
    inventory.rejecting_returns.sort_unstable();
    if inventory.rejecting_returns != expected_rejects
        || inventory.value_returns != [FINAL_RETURN]
        || inventory.loops != [RECORD_LOOP, CLEARING_LOOP]
        || inventory
            .calls
            .iter()
            .map(|(path, _)| path.as_str())
            .ne(CALL_PATHS)
        || inventory
            .calls
            .iter()
            .map(|(_, call)| call)
            .ne(expected_calls)
        || wire
            .pointer(&format!("{FINAL_RETURN}/value/kind"))
            .and_then(Value::as_str)
            != Some("compare")
    {
        return Err(validation(
            "ordinary validator changed its return, loop or call inventory",
        ));
    }
    Ok(inventory)
}

fn reject_mutations(wire: &Value, calls: &[DirectCall; 5]) -> Result<()> {
    let mutate = |path: &str, replacement: Value| -> Result<()> {
        let mut changed = wire.clone();
        *changed
            .pointer_mut(path)
            .ok_or_else(|| validation("missing ordinary validator mutation site"))? = replacement;
        assert!(inspect(&changed, calls).is_err());
        Ok(())
    };
    mutate(EARLY_REJECTS[0], json!({"kind": "break"}))?;
    mutate(
        EARLY_REJECTS[1],
        json!({"kind": "return", "value": {"kind": "bool", "value": true}}),
    )?;
    mutate(
        FINAL_RETURN,
        json!({"kind": "return", "value": {"kind": "bool", "value": false}}),
    )?;
    mutate(
        &format!("{}/reference", CALL_PATHS[4]),
        serde_json::to_value(&calls[2])?,
    )?;
    Ok(())
}

pub(super) struct CheckedControl {
    pub body: String,
    pub query: String,
    pub layout_source_totality: String,
}

pub(super) fn check(
    body: &ScalarBody,
    prefix: &CheckedPrefix,
    queries: Queries<'_>,
    (record, layout): (&CheckedRecordQueries, &CheckedLayout),
    sites: &[DirectCall; 5],
    package: &Package,
    providers: &[crate::obligations::ResolvedCall; 4],
) -> Result<CheckedControl> {
    let body_hash = body.body_hash().map_err(validation)?;
    let final_path = format!("/body/statements/{}", body.statements.len() - 1);
    let state = serde_json::to_value(checked_ordinary_state(body).map_err(validation)?)?;
    let dispatch = checked_ordinary_dispatch(body).map_err(validation)?;
    if body_hash != ORDINARY_BODY_HASH
        || body_hash != prefix.body_hash
        || prefix.query_hash != queries.prefix
        || record.bounds() != queries.record_and_tail
        || record.state() != queries.block_state
        || record.dispatch() != queries.dispatch
        || layout.query != queries.layout_source_totality
        || prefix.max_count != 256
        || format!("/body/statements/{}", prefix.record) != RECORD_LOOP
        || state["body_hash"] != body_hash
        || state["paths"]["clear_loop"] != CLEARING_LOOP
        || dispatch.final_return != FINAL_RETURN
        || final_path != FINAL_RETURN
        || !matches!(
            &body.statements[prefix.record..],
            [S::While { .. }, S::Return { .. }]
        )
    {
        return Err(validation(
            "ordinary validator control coverage changed its subject or premises",
        ));
    }
    for query in [
        queries.correspondence,
        queries.header,
        queries.prefix,
        queries.record_and_tail,
        queries.block_state,
        queries.dispatch,
        queries.numeric,
        queries.layout_source_totality,
    ] {
        llmlang_spg::check_hash(query).map_err(validation)?;
    }
    let wire = json!({"body": body});
    let inventory = inspect(&wire, sites)?;
    reject_mutations(&wire, sites)?;

    if &resolve_providers(package, BOOTSTRAP_LENGTH_CONTRACT, sites)? != providers {
        return Err(validation(
            "ordinary loop state uses a different provider selection",
        ));
    }
    let facts = checked_provider_facts(package, providers)?;
    let provider_rows = providers
        .iter()
        .map(|provider| {
            let row = &package.tables["functions"][&provider.callee_impl_hash];
            json!({
                "implementation_hash": provider.callee_impl_hash,
                "body_hash": row["body_hash"],
                "function_signature_hash": row["function_signature_hash"],
                "required_contract_hash": provider.required_contract_hash,
            })
        })
        .collect::<Vec<_>>();
    layout.check_subject(providers, &facts)?;
    let loop_state = record.loop_subject(body, prefix)?;
    if inventory.loops != [
        loop_state.record.statement.clone(),
        loop_state.clearing.statement.clone(),
    ] {
        return Err(validation(
            "ordinary loop state differs from the whole control inventory",
        ));
    }
    let loop_state_identity = hash(&(
        "llmlang-ordinary-validator-conditional-loop-state/v1",
        native::LINUX_X86_64,
        &package.manifest.language_version,
        &package.manifest.language_component_registry_digest,
        &body_hash,
        loop_state,
        prefix.max_count,
        queries.prefix,
        queries.record_and_tail,
        queries.block_state,
        queries.layout_source_totality,
        sites,
        &provider_rows,
        &facts,
    ))?;
    println!("Exact ordinary validator conditional loop state {loop_state_identity}");
    let layout_source_totality = queries.layout_source_totality.to_owned();
    let identity = hash(&(
        "llmlang-ordinary-validator-conditional-control-coverage/v2",
        native::LINUX_X86_64,
        &package.manifest.language_version,
        &package.manifest.language_component_registry_digest,
        &body_hash,
        queries,
        provider_rows,
        facts,
        state,
        dispatch,
        &inventory,
        [
            "exact provider source facts apply to the selected typed bodies and call contracts",
            "indexed and checked arithmetic sites satisfy the separately replayed conditions",
            "candidate returns follow the structural rule table",
        ],
    ))?;
    println!(
        "Exact ordinary validator conditional control coverage {identity}; {} rejecting exits, one final Bool, {} loops",
        inventory.rejecting_returns.len(), inventory.loops.len()
    );
    Ok(CheckedControl { body: body_hash, query: identity, layout_source_totality })
}
