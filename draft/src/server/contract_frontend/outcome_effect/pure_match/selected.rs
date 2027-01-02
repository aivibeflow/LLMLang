//! Read one occurrence in an exact, locally selected portable implementation.
//! No caller-supplied AST, substituted rule list or public/provided refinement.
use super::{Constructor, TypedMatch};
use crate::{changes::check_exact_function_contract, validation, Result};
use llmlang_spg::{
    canonical_ast::{
        verification_ir::terms::{Obligation, Term},
        AstEnvelope,
    },
    semantic_identity::{SemanticFunction, UnifiedInterface},
    FunctionSignature, Graph, Package, StagedFunctionRule,
};

/// Pins expected by the caller. Position is zero-based within the contract's
/// SPG rows in primary-key order, never the order of a put_contract request.
/// The caller supplies the owning snapshot, not a union of provider tables.
#[derive(Clone, Copy, Debug)]
pub struct MatchSite<'a> {
    pub owner: &'a str,
    pub version_hash: &'a str,
    pub interface_hash: &'a str,
    pub impl_hash: &'a str,
    pub function_signature_hash: &'a str,
    pub contract_hash: &'a str,
    pub rule_hash: &'a str,
    pub position: usize,
    pub source: &'a str,
}

/// Conditional terms only. This does not certify applicability, contract
/// truth, body refinement, or the other rules' expression semantics.
pub struct SelectedMatch<'a> {
    site: MatchSite<'a>,
    typed: TypedMatch,
    cases: [(Constructor, Term, Obligation); 2],
}

impl<'a> SelectedMatch<'a> {
    pub fn site(&self) -> MatchSite<'a> {
        self.site
    }
    pub fn expression(&self) -> &TypedMatch {
        &self.typed
    }
    pub fn cases(&self) -> &[(Constructor, Term, Obligation); 2] {
        &self.cases
    }
}

fn declaration(package: &Package, site: MatchSite<'_>) -> Result<(FunctionSignature, AstEnvelope)> {
    if !package.is_unified_profile() || site.owner.is_empty() {
        return Err(validation("expected a local unified package"));
    }
    // Includes selected-manifest identity, membership closure, row keys,
    // canonical named source replay and local references. Never link providers.
    Graph::from_named_package(package, Some(site.owner)).map_err(validation)?;
    let row = |table: &str, key: &str| {
        package.tables[table]
            .get(key)
            .ok_or_else(|| validation(format!("missing selected {table} row")))
    };
    let binding = row(
        "bindings",
        &format!("{}:{}::", site.version_hash, site.interface_hash),
    )?;
    let version = row("versions", site.version_hash)?;
    let selected: llmlang_spg::selected_manifest::SelectedManifest =
        serde_json::from_value(version["selected_manifest"].clone()).map_err(validation)?;
    if binding["impl_hash"] != site.impl_hash
        || !selected.bindings.iter().any(|b| {
            b.interface_hash == site.interface_hash
                && b.impl_hash == site.impl_hash
                && b.arch.is_empty()
                && b.os.is_empty()
        })
    {
        return Err(validation("expected exact portable binding"));
    }
    let api =
        UnifiedInterface::from_row(site.interface_hash, row("interfaces", site.interface_hash)?)
            .map_err(validation)?;
    let implementation = row("functions", site.impl_hash)?;
    let function =
        SemanticFunction::from_row(site.impl_hash, implementation).map_err(validation)?;
    if !llmlang_spg::unified_imports::slot_prefixes_interface(site.owner, &api.name)
        .map_err(validation)?
        || api.public_contract_hash != site.contract_hash
        || function.provided_contract_hash != site.contract_hash
        || api.function_signature_hash != site.function_signature_hash
        || function.function_signature_hash != site.function_signature_hash
        || function.named_text.is_none()
        || !function.arch.is_empty()
        || !function.os.is_empty()
    {
        return Err(validation(
            "contract, signature or implementation scope mismatch",
        ));
    }
    let signature = package
        .function_signature(implementation)
        .map_err(validation)?;
    let ast = crate::unified_source::decode_row(package, implementation)?;
    Ok((signature, ast))
}

// The stored text alone confers no scope. Verify the whole set before
// selecting one occurrence, including rows not referenced by its predicate.
fn records(
    package: &Package,
    contract: &str,
    position: usize,
    rule_hash: &str,
) -> Result<Vec<StagedFunctionRule>> {
    check_exact_function_contract(package, contract)?;
    let mut records = Vec::new();
    let mut found = false;
    for row in package.tables["contract_rules"]
        .values()
        .filter(|r| r["contract_hash"] == contract)
    {
        if records.len() == position {
            found = row["rule_hash"] == rule_hash;
        }
        let mut content = row.clone();
        let fields = content
            .as_object_mut()
            .ok_or_else(|| validation("invalid rule row"))?;
        fields.remove("rule_hash");
        fields.remove("contract_hash");
        let record = StagedFunctionRule::new(contract, &content).map_err(validation)?;
        if record.rule().map_err(validation)? != content {
            return Err(validation("noncanonical contract rule"));
        }
        records.push(record);
    }
    if !found {
        return Err(validation("rule identity or position mismatch"));
    }
    Ok(records)
}

// This step can also be tested on an authored contract before binding.
// Only inspect can return a SelectedMatch, after resolving the declaration.
fn occurrence(
    package: &Package,
    signature: &FunctionSignature,
    contract: &str,
    position: usize,
    rule_hash: &str,
    source: &str,
) -> Result<TypedMatch> {
    let rules = records(package, contract, position, rule_hash)?;
    let typed = TypedMatch::from_occurrence(&package.manifest, signature, &rules, position)?;
    if typed.source() != source {
        return Err(validation("match source mismatch"));
    }
    Ok(typed)
}

impl<'a> MatchSite<'a> {
    /// Staged inspection only. All identities must describe the same
    /// declaration. There is no fallback to an unattached expression.
    pub fn inspect(self, package: &Package) -> Result<SelectedMatch<'a>> {
        let (signature, ast) = declaration(package, self)?;
        let typed = occurrence(
            package,
            &signature,
            self.contract_hash,
            self.position,
            self.rule_hash,
            self.source,
        )?;
        let cases = typed.definedness(&ast)?;
        Ok(SelectedMatch {
            site: self,
            typed,
            cases,
        })
    }
}

#[cfg(test)]
mod tests;
