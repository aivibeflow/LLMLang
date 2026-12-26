//! Read exact ordinary validator call references from the canonical candidate.

use crate::{validation, Result};
use llmlang_spg::canonical_ast::{
    DirectCall, ACTIVE_BOOTSTRAP_CAPACITY, ACTIVE_BOOTSTRAP_FRAME_LAYOUT,
    ACTIVE_BOOTSTRAP_SIGNED_READ, ACTIVE_BOOTSTRAP_STRIDE, BOOTSTRAP_LENGTH_CONTRACT,
};
use serde::Serialize;
use serde_json::{json, Value};

pub(in crate::frame_validator) fn expected_sites() -> [DirectCall; 5] {
    [
        ACTIVE_BOOTSTRAP_CAPACITY,
        ACTIVE_BOOTSTRAP_CAPACITY,
        ACTIVE_BOOTSTRAP_FRAME_LAYOUT,
        ACTIVE_BOOTSTRAP_STRIDE,
        ACTIVE_BOOTSTRAP_SIGNED_READ,
    ]
    .map(|implementation| DirectCall {
        impl_hash: implementation.into(),
        required_contract_hash: BOOTSTRAP_LENGTH_CONTRACT.into(),
    })
}

/// Recover ordered dependency references from the exact replayed AST envelope.
/// This projection supplies reference identities only.
pub(in crate::frame_validator) fn reopened_calls(wire: &Value) -> Result<[DirectCall; 5]> {
    let mut inventory = Inventory::default();
    collect(wire, "", &mut inventory)?;
    if !sites_match(&inventory, &expected_sites()) {
        return Err(validation(
            "ordinary validator changed its ordered call references",
        ));
    }
    inventory
        .calls
        .into_iter()
        .map(|(_, call)| call)
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| validation("ordinary validator requires five call occurrences"))
}

pub(in crate::frame_validator) fn sites_match(
    inventory: &Inventory,
    expected: &[DirectCall; 5],
) -> bool {
    inventory
        .calls
        .iter()
        .map(|(path, _)| path.as_str())
        .eq(CALL_PATHS)
        && inventory.calls.iter().map(|(_, call)| call).eq(expected)
}

#[cfg(test)]
pub(in crate::frame_validator) fn check_controls(wire: &Value) {
    let calls = reopened_calls(wire).expect("reopened validator calls");
    assert_eq!(calls[0], calls[1]);
    assert_eq!(
        calls
            .iter()
            .map(|call| &call.impl_hash)
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        4,
    );
    for (path, replacement) in [
        (
            CALL_PATHS[4].to_owned(),
            json!({"kind": "bool", "value": false}),
        ),
        (format!("{}/reference", CALL_PATHS[1]), json!(calls[3])),
        (format!("{}/reference", CALL_PATHS[3]), json!(calls[2])),
        (
            format!("{}/reference/required_contract_hash", CALL_PATHS[2]),
            json!("f".repeat(64)),
        ),
    ] {
        let mut changed = wire.clone();
        *changed.pointer_mut(&path).unwrap() = replacement;
        assert!(reopened_calls(&changed).is_err());
    }
    let mut extra = wire.clone();
    let duplicate = wire.pointer(CALL_PATHS[0]).unwrap().clone();
    extra["body"]["statements"]
        .as_array_mut()
        .unwrap()
        .push(duplicate);
    assert!(reopened_calls(&extra).is_err());

    let mut imported = wire.clone();
    imported["body"]["statements"]
        .as_array_mut()
        .unwrap()
        .push(json!({"kind": "package_call"}));
    assert!(reopened_calls(&imported).is_err());
}

pub(in crate::frame_validator) const CALL_PATHS: [&str; 5] = [
    "/body/statements/3/initializer",
    "/body/statements/4/initializer",
    "/body/statements/15/condition/left",
    "/body/statements/23/body/3/initializer",
    "/body/statements/23/body/6/initializer",
];

#[derive(Debug, Default, Serialize)]
pub(in crate::frame_validator) struct Inventory {
    pub(in crate::frame_validator) rejecting_returns: Vec<String>,
    pub(in crate::frame_validator) value_returns: Vec<String>,
    pub(in crate::frame_validator) loops: Vec<String>,
    pub(in crate::frame_validator) calls: Vec<(String, DirectCall)>,
}

pub(in crate::frame_validator) fn collect(
    node: &Value,
    path: &str,
    inventory: &mut Inventory,
) -> Result<()> {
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
                    | "interface_call" | "package_call" | "method_call" | "primitive_call"
                    | "float_direct_call",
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
