//! Replay the ordinary validator's typed arithmetic under its checked path premises.

use super::ordinary_prefix_bounds::CheckedPrefix;
use crate::{frame_validator::numeric, hash, native, validation, Result};
use llmlang_spg::canonical_ast::{
    frame_validator::{
        numeric::{checked_numeric_sites, checked_ordinary_numeric_sites, Operation},
        state::checked_ordinary_state,
    },
    ScalarBody,
};

/// Rebuild the full numeric inventory and reject missing or stale site evidence.
pub(super) fn check_controls(
    original: &ScalarBody,
    ordinary: &ScalarBody,
    header: &str,
    prefix: &CheckedPrefix,
) -> Result<String> {
    let body_hash = ordinary.body_hash().map_err(validation)?;
    if prefix.body_hash != body_hash {
        return Err(validation("ordinary numeric replay requires its exact checked prefix"));
    }
    llmlang_spg::check_hash(header).map_err(validation)?;
    let sites = checked_ordinary_numeric_sites(ordinary).map_err(validation)?;
    let state = checked_ordinary_state(ordinary).map_err(validation)?;
    let bounds = numeric::check_ordinary(&sites)?;
    assert!(checked_numeric_sites(ordinary).is_err());
    assert!(checked_ordinary_numeric_sites(original).is_err());
    assert!(numeric::check(&sites).is_err());

    let mut missing = sites.clone();
    let conversion = missing
        .iter()
        .position(|site| matches!(site.operation, Operation::Convert { .. }))
        .expect("ordinary validator conversion");
    missing.remove(conversion);
    assert!(numeric::check_ordinary(&missing).is_err());
    let mut repeated = sites.clone();
    repeated[1].path = repeated[0].path.clone();
    assert!(numeric::check_ordinary(&repeated).is_err());

    let query = hash(&(
        "llmlang-ordinary-validator-numeric/v1",
        native::LINUX_X86_64,
        body_hash,
        header,
        &prefix.query_hash,
        state,
        sites,
        &bounds,
    ))?;
    println!(
        "Exact ordinary validator numeric bounds {query}; {} arithmetic sites and {} conversions",
        bounds["arithmetic_count"], bounds["proof_conversion_count"]
    );
    Ok(query)
}
