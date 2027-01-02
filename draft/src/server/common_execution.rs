//! Admit only bodies reproduced by the common source projectors.

use super::{changes, native, validation, Package, Program, Result, ServerError};
use llmlang_spg::unified_imports::ForeignDeclaration;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn check_program(program: &Program, selected: impl Fn(&str) -> bool) -> Result<()> {
    let mut candidate = program.package();
    for (id, row) in &program.tables["functions"] {
        if selected(id) {
            check_function(&program.name, &mut candidate, id, row)?;
        }
    }
    Ok(())
}

pub(super) fn check_reachable(
    program: &Program,
    package: &Package,
    dependencies: &BTreeMap<String, &Program>,
    roots: Option<&BTreeSet<&str>>,
) -> Result<()> {
    let mut edges = BTreeMap::<&str, Vec<&str>>::new();
    for row in package.tables["verification_obligations"].values() {
        if row["kind"] == "call_compatibility" {
            if let (Some(caller), Some(callee)) = (
                row["caller_impl_hash"].as_str(), row["callee_impl_hash"].as_str(),
            ) {
                edges.entry(caller).or_default().push(callee);
            }
        }
    }
    let mut pending: Vec<_> = match roots {
        Some(roots) => roots.iter().copied().collect(),
        None => program.tables["functions"].keys().map(String::as_str).collect(),
    };
    let mut reachable = BTreeSet::new();
    while let Some(id) = pending.pop() {
        if reachable.insert(id) {
            pending.extend(edges.get(id).into_iter().flatten().copied());
        }
    }
    let mut admitted = BTreeSet::new();
    for owner in std::iter::once(program).chain(dependencies.values().copied()) {
        check_program(owner, |id| reachable.contains(id))?;
        admitted.extend(owner.tables["functions"].keys().map(String::as_str));
    }
    if let Some(id) = reachable.difference(&admitted).next() {
        return Err(validation(format!("no owning package for reachable implementation {id}")));
    }
    Ok(())
}

fn check_function(owner: &str, package: &mut Package, id: &str, row: &Value) -> Result<()> {
    let unsupported = |reason: &str| {
        ServerError::new(
            "UnsupportedProfile",
            format!("implementation {id} in {owner} is outside the common execution profile: {reason}"),
        )
    };
    let signature = package.function_signature(row).map_err(validation)?;
    let provided = row["provided_contract_hash"].as_str()
        .ok_or_else(|| validation("missing provided function contract"))?;
    let target: native::Target<'_> = llmlang_spg::target_scope(row).map_err(validation)?;
    let body = &row["canonical_body"];
    let rebuilt = if body.get("foreign").is_some() {
        // A declaration may describe a native effect. The common verifier
        // has no model for these effects and cannot assume one from a symbol.
        if package.foreign_effect(provided).map_err(validation)?.is_some() {
            return Err(unsupported("native resource effects require a contract model"));
        }
        let declaration = ForeignDeclaration::from_body(body).map_err(validation)?;
        changes::put_unified_foreign_declaration(package, &signature, declaration, provided, target)
    } else {
        let source = row["named_text"]["text"].as_str()
            .ok_or_else(|| unsupported("source must be available for typed replay"))?;
        changes::put_unified_function(
            owner, package, &signature, &Value::String(source.to_owned()), provided, target,
        )
    };
    let replayed = rebuilt.map_err(|error| unsupported(&error.message))?;
    if replayed != id {
        return Err(unsupported("typed replay yields a different implementation"));
    }
    Ok(())
}
