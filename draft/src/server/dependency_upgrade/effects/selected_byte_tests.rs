//! Check the projection of each live dispatcher member and its helper graph.
use super::*;
use llmlang_spg::{canonical_ast::AstEnvelope, hosted_vector::SelectedDispatch};

pub(crate) fn check(
    origin: &Package,
    base: &Program,
    selection: &SelectedDispatch,
    raw: &[u8],
    features: &Value,
) -> Result<()> {
    let helpers = base.feature_index()?;
    let f = selection.function();
    let (pin, row) = selection.reopen_staged(raw).map_err(validation)?;
    let derive = |r: &Value| dispatch_projection(origin, selection, r);
    let (summary, calls) = derive(&row)?;
    assert_eq!(pin, summary.impl_hash);
    assert_eq!(summary.status, "complete");
    assert_eq!(json!(summary.direct_features), json!(["lang.type.u64"]));
    assert_eq!(calls.local.len(), 8);
    assert_eq!(calls.packages.len(), 2);
    let rows = features["functions"].as_object().unwrap();
    assert_eq!(rows.len(), 15);
    assert_eq!(
        rows[&pin]["direct_features"],
        json!(summary.direct_features)
    );
    assert_eq!(
        rows[&pin]["reachable_source_features"],
        json!(["lang.cleanup", "lang.type.i64", "lang.type.u64"])
    );
    // Independently check each ordinary helper against its generic
    // summary, then recompute each reachable union from its call edges.
    let mut checked = 0;
    for (key, node) in rows {
        if node["owner"] == base.name && *key != pin {
            let ordinary = helpers
                .rows()
                .values()
                .find(|r| &r.impl_hash == key)
                .unwrap();
            assert_eq!(ordinary.status, "complete", "{key}");
            assert_eq!(node["direct_features"], json!(ordinary.direct_features));
            checked += 1;
        }
        let mut pending = vec![key.as_str()];
        let mut seen = std::collections::BTreeSet::new();
        let mut union = std::collections::BTreeSet::new();
        while let Some(next) = pending.pop() {
            if !seen.insert(next) {
                continue;
            }
            let callee = &rows[next];
            for flag in callee["direct_features"].as_array().unwrap() {
                union.insert(flag.as_str().unwrap());
            }
            for child in callee["callees"].as_array().unwrap() {
                pending.push(child.as_str().unwrap());
            }
        }
        assert_eq!(node["reachable_implementations"], json!(seen));
        assert_eq!(node["reachable_source_features"], json!(union));
    }
    assert_eq!(checked, 11);
    let mut ordinary = base.clone();
    ordinary
        .tables
        .get_mut("functions")
        .unwrap()
        .insert(pin.clone(), row.clone());
    let index = ordinary.feature_index()?;
    assert_eq!(
        index
            .rows()
            .values()
            .find(|r| r.impl_hash == pin)
            .unwrap()
            .status,
        "incomplete"
    );
    let ast: AstEnvelope = serde_json::from_value(f.canonical_body.clone())?;
    assert!(ast.validate().is_err());
    assert!(f.to_row().is_err());
    assert!(f
        .named_text
        .as_ref()
        .unwrap()
        .row_projector_calls()
        .is_err());
    for path in [
        "/os",
        "/impl_hash",
        "/function_signature_hash",
        "/provided_contract_hash",
        "/canonical_body/body/statements/0",
        "/named_text/text",
    ] {
        let mut changed = row.clone();
        *changed.pointer_mut(path).unwrap() = Value::Null;
        assert!(derive(&changed).is_err(), "{path}");
    }
    let mut stale = origin.clone();
    stale.tables.get_mut("versions").unwrap().clear();
    assert!(dispatch_projection(&stale, selection, &row).is_err());
    let mut missing = origin.clone();
    missing.tables.remove("functions");
    assert!(dispatch_projection(&missing, selection, &row).is_err());
    let mut altered = origin.clone();
    let old_id = selection.selection()["original"].as_str().unwrap();
    altered
        .tables
        .get_mut("functions")
        .unwrap()
        .get_mut(old_id)
        .unwrap()["body_hash"] = json!(f.body_hash);
    assert!(dispatch_projection(&altered, selection, &row).is_err());
    assert_eq!(derive(&row)?.0, summary);
    Ok(())
}
