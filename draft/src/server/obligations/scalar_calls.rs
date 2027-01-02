//! Non-admitting verification inputs for ordinary local scalar calls.
//! Keep the compatibility identity shared by identical edges. Only the
//! caller and canonical source pointer together identify a static site.

use super::{compatibility_row, Package, ResolvedCall, Result};
use crate::{changes, validation};
use llmlang_spg::canonical_ast::{
    build_exact_scalar_call_catalog, scalar_signature_from_row, verification_ir::scalar_calls,
};
use std::collections::BTreeSet;

#[derive(Debug, PartialEq, Eq)]
pub struct Site {
    pub caller_impl_hash: String,
    pub occurrence: scalar_calls::Occurrence,
    pub function_signature_hash: String,
    pub provided_contract_hash: String,
    /// Derived, not evidence of a stored or discharged obligation.
    pub obligation_hash: String,
}

/// The input is the caller-authorized snapshot. Resolve the entire reachable
/// direct-call closure so an unsupported callee cannot be treated as pure.
/// Visit each body once, but retain every occurrence within it. No provider
/// selection, contract substitution, or verification result is inferred.
pub fn project(package: &Package, root: &str) -> Result<Vec<Site>> {
    for table in [
        "functions",
        "function_signatures",
        "contracts",
        "contract_rules",
    ] {
        if !package.tables.contains_key(table) {
            return Err(validation(format!("missing {table} table")));
        }
    }
    let functions = &package.tables["functions"];
    let signature_pin = |row: &serde_json::Value| {
        row["function_signature_hash"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| validation("missing scalar signature"))
    };
    let mut pending = vec![root.to_owned()];
    let mut visited = BTreeSet::new();
    let mut sites = Vec::new();
    while let Some(caller) = pending.pop() {
        if !visited.insert(caller.clone()) {
            continue;
        }
        let occurrences = scalar_calls::project(package, &caller).map_err(validation)?;
        let row = &functions[&caller];
        let provided = row["provided_contract_hash"]
            .as_str()
            .ok_or_else(|| validation("missing caller contract"))?;
        if caller == root {
            // The root has no incoming edge to check its prototype and contract.
            scalar_signature_from_row(
                &package.manifest,
                &signature_pin(row)?,
                &package.tables["function_signatures"],
            )
            .map_err(validation)?;
            changes::check_exact_function_contract(package, provided)?;
        }
        let pins = occurrences
            .iter()
            .map(|site| {
                (
                    site.reference.impl_hash.clone(),
                    site.reference.required_contract_hash.clone(),
                )
            })
            .collect::<BTreeSet<_>>();
        let catalog = build_exact_scalar_call_catalog(
            &package.manifest,
            functions,
            &package.tables["function_signatures"],
            &pins.into_iter().collect::<Vec<_>>(),
            llmlang_spg::target_scope(row).map_err(validation)?,
            changes::exact_direct_contract_admission(package),
        )
        .map_err(validation)?;
        for occurrence in occurrences {
            let reference = &occurrence.reference;
            let edge = ResolvedCall {
                callee_impl_hash: reference.impl_hash.clone(),
                required_contract_hash: reference.required_contract_hash.clone(),
                binding: None,
            };
            if catalog.get(&(
                reference.impl_hash.clone(),
                reference.required_contract_hash.clone(),
            )) != Some(&occurrence.signature)
            {
                return Err(validation(
                    "scalar call prototype differs from selected implementation",
                ));
            }
            let callee = &functions[&reference.impl_hash];
            let contract = callee["provided_contract_hash"]
                .as_str()
                .ok_or_else(|| validation("missing callee contract"))?;
            let (obligation_hash, _) =
                compatibility_row(&package.manifest, &caller, provided, contract, &edge)?;
            pending.push(reference.impl_hash.clone());
            sites.push(Site {
                caller_impl_hash: caller.clone(),
                function_signature_hash: signature_pin(callee)?,
                provided_contract_hash: contract.into(),
                obligation_hash,
                occurrence,
            });
        }
    }
    Ok(sites)
}

#[cfg(test)]
mod tests;
