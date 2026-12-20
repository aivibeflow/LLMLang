//! Link the exact layout source totality check to the package-selected leaves.

use crate::{hash, unified_source, validation, Package, Result};
use llmlang_spg::canonical_ast::{
    frame_validator::layout_totality::checked_source_totality, Comparison, Expression as E,
    Statement as S, ACTIVE_BOOTSTRAP_FRAME_LAYOUT, ACTIVE_BOOTSTRAP_SIGNED_READ,
    ACTIVE_BOOTSTRAP_STRIDE, BOOTSTRAP_LENGTH_CONTRACT,
};
use serde_json::json;

pub(super) struct CheckedLayout {
    pub(super) query: String,
    rows: [serde_json::Value; 3],
}

impl CheckedLayout {
    pub(super) fn check_subject(
        &self,
        providers: &[crate::obligations::ResolvedCall; 4],
        facts: &serde_json::Value,
    ) -> Result<()> {
        for ((name, provider), row) in ["layout", "stride", "read"]
            .into_iter()
            .zip(&providers[1..])
            .zip(&self.rows)
        {
            if row["implementation_hash"] != provider.callee_impl_hash
                || row["required_contract_hash"] != provider.required_contract_hash
                || row["body_hash"] != facts[name]["body_hash"]
            {
                return Err(validation(
                    "ordinary layout totality has a different record-cut provider subject",
                ));
            }
        }
        Ok(())
    }
}

pub(super) fn check(
    package: &Package,
    providers: &[crate::obligations::ResolvedCall; 4],
) -> Result<CheckedLayout> {
    let [_, layout, stride, reader] = providers;
    let expected = [
        ACTIVE_BOOTSTRAP_FRAME_LAYOUT,
        ACTIVE_BOOTSTRAP_STRIDE,
        ACTIVE_BOOTSTRAP_SIGNED_READ,
    ];
    let selected = [layout, stride, reader];
    if !selected.iter().zip(expected).all(|(provider, pin)| {
        provider.callee_impl_hash == pin
            && provider.required_contract_hash == BOOTSTRAP_LENGTH_CONTRACT
            && provider.binding.is_none()
    }) {
        return Err(validation(
            "layout totality requires the exact portable provider chain",
        ));
    }
    let mut rows = Vec::new();
    let mut bodies = Vec::new();
    for provider in selected {
        let row = package.tables["functions"]
            .get(&provider.callee_impl_hash)
            .ok_or_else(|| validation("missing layout totality provider row"))?;
        let body = unified_source::decode_row(package, row)?.body;
        let body_hash = body.body_hash().map_err(validation)?;
        if row["body_hash"] != body_hash
            || row["provided_contract_hash"] != provider.required_contract_hash
        {
            return Err(validation(
                "stale source identity or contract in layout totality",
            ));
        }
        rows.push(json!({
            "implementation_hash": provider.callee_impl_hash,
            "body_hash": body_hash,
            "function_signature_hash": row["function_signature_hash"],
            "required_contract_hash": provider.required_contract_hash,
        }));
        bodies.push(body);
    }
    let [layout, stride, reader] = bodies.as_slice() else {
        unreachable!("one decoded source body per resolved provider");
    };
    let totality = checked_source_totality(layout, stride, reader).map_err(validation)?;

    let mut changed_layout = layout.clone();
    let S::If {
        condition: E::Compare { operator, .. },
        ..
    } = &mut changed_layout.statements[4]
    else {
        unreachable!("exact final layout reader guard");
    };
    *operator = Comparison::Greater;
    assert!(checked_source_totality(&changed_layout, stride, reader).is_err());

    let mut changed_stride = stride.clone();
    let S::Return {
        value: E::CheckedArithmetic { left, .. },
    } = &mut changed_stride.statements[2]
    else {
        unreachable!("exact signed stride arithmetic");
    };
    let E::Integer { value, .. } = left.as_mut() else {
        unreachable!("literal stride base");
    };
    *value = "5".into();
    assert!(checked_source_totality(layout, &changed_stride, reader).is_err());

    let mut changed_reader = reader.clone();
    let S::If {
        condition: E::Compare { operator, .. },
        ..
    } = &mut changed_reader.statements[2]
    else {
        unreachable!("exact guarded signed reader");
    };
    *operator = Comparison::Greater;
    assert!(checked_source_totality(layout, stride, &changed_reader).is_err());

    let query = hash(&(
        "llmlang-ordinary-validator-layout-source-totality/v1",
        &package.manifest.language_version,
        &package.manifest.language_component_registry_digest,
        &rows,
        totality,
    ))?;
    println!("Exact layout source totality {query} with linked stride and signed reader");
    Ok(CheckedLayout {
        query,
        rows: rows.try_into().expect("three exact layout rows"),
    })
}
