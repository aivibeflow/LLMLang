//! Read exact ordinary validator call references from the canonical candidate.

use crate::{validation, Result};
use llmlang_spg::canonical_ast::DirectCall;
#[cfg(test)]
use llmlang_spg::canonical_ast::{
    portable_frame_capacity, portable_frame_layout, portable_frame_signed_read,
    portable_frame_stride, empty_length_contract,
};
#[cfg(test)]
use serde_json::json;
use serde_json::Value;

#[cfg(test)]
fn expected_sites() -> [DirectCall; 5] {
    [
        portable_frame_capacity(),
        portable_frame_capacity(),
        portable_frame_layout(),
        portable_frame_stride(),
        portable_frame_signed_read(),
    ]
    .map(|implementation| DirectCall {
        impl_hash: implementation.into(),
        required_contract_hash: empty_length_contract().into(),
    })
}

/// Independently traverse the stored wire tree and compare each occurrence
/// with the origin recorded during typed lowering. Keep duplicate callees
/// distinct, including those with identical contract requirements.
pub(super) fn checked_occurrences<'a>(
    wire: &Value,
    mut expected: impl Iterator<Item = (&'a DirectCall, &'a str)>,
) -> Result<Vec<DirectCall>> {
    let mut calls = Vec::new();
    collect(wire, "", &mut calls)?;
    if calls.iter().any(|(path, call)| {
        !matches!(expected.next(), Some((reference, origin)) if reference == call && origin == path)
    }) || expected.next().is_some() {
        return Err(validation(
            "ordinary validator VIR changed the selected call sites or target",
        ));
    }
    Ok(calls.into_iter().map(|(_, call)| call).collect())
}

#[cfg(test)]
pub(super) fn check_controls(wire: &Value) {
    let mut original = Vec::new();
    collect(wire, "", &mut original).unwrap();
    let check = |value: &Value| {
        checked_occurrences(
            value,
            original.iter().map(|(path, call)| (call, path.as_str())),
        )
    };
    let calls = check(wire).expect("reopened validator calls");
    assert_eq!(calls, expected_sites());
    let path = |index: usize| original[index].0.as_str();
    for (at, replacement) in [
        (path(4).to_owned(), json!({"kind": "bool", "value": false})),
        (format!("{}/reference", path(1)), json!(calls[3])),
        (format!("{}/reference", path(3)), json!(calls[2])),
        (
            format!("{}/reference/required_contract_hash", path(2)),
            json!("f".repeat(64)),
        ),
    ] {
        let mut changed = wire.clone();
        *changed.pointer_mut(&at).unwrap() = replacement;
        assert!(check(&changed).is_err());
    }
    let mut extra = wire.clone();
    let duplicate = wire.pointer(path(0)).unwrap().clone();
    extra["body"]["statements"]
        .as_array_mut()
        .unwrap()
        .push(duplicate);
    assert!(check(&extra).is_err());

    let mut imported = wire.clone();
    imported["body"]["statements"]
        .as_array_mut()
        .unwrap()
        .push(json!({"kind": "package_call"}));
    assert!(check(&imported).is_err());

    // Preserve all references and their order, but shift every source origin.
    let mut shifted = wire.clone();
    shifted["body"]["statements"]
        .as_array_mut()
        .unwrap()
        .insert(0, json!({"kind":"bool","value":true}));
    assert!(check(&shifted).is_err());
}

#[test]
fn occurrence_check_tracks_nested_paths_and_repeated_edges() {
    let edge = DirectCall {
        impl_hash: "ab".repeat(32),
        required_contract_hash: "cd".repeat(32),
    };
    let call = json!({"kind":"direct_call", "reference":edge});
    let wire =
        json!({"body":{"statements":[{"kind":"return","value":{"left":call,"right":call}}]}});
    let sites = [
        (&edge, "/body/statements/0/value/left"),
        (&edge, "/body/statements/0/value/right"),
    ];
    assert_eq!(
        checked_occurrences(&wire, sites.into_iter()).unwrap().len(),
        2
    );
    assert!(checked_occurrences(&wire, sites.into_iter().rev()).is_err());
    assert!(checked_occurrences(&wire, sites.into_iter().take(1)).is_err());
}

fn collect(node: &Value, path: &str, calls: &mut Vec<(String, DirectCall)>) -> Result<()> {
    match node {
        Value::Array(items) => {
            for (index, node) in items.iter().enumerate() {
                collect(node, &format!("{path}/{index}"), calls)?;
            }
        }
        Value::Object(fields) => {
            match node["kind"].as_str() {
                Some("direct_call") => {
                    calls.push((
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
                collect(node, &format!("{path}/{key}"), calls)?;
            }
        }
        _ => {}
    }
    Ok(())
}
