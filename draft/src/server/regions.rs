//! Managed regions and all-or-nothing publication (plan-classes.md C07).
//!
//! This module owns the edition's managed-region surface: the reserved
//! source primitives, the admission mapping from a domain contract's roles
//! to a region aggregate's members, and the reviewable assumption rows the
//! verification report carries for the runtime synchronization primitive
//! (ADR-040 style: a documented provided contract with an ASSUMED boundary).
//!
//! # The region surface
//!
//! A managed region is an aggregate revision whose members map a `domain`
//! state contract's roles by name: the role `source` is filled by the
//! member `source`, and the member's exact revision must equal the role's
//! pinned structure reference. Admission validates that mapping before any
//! handle exists, so every later check can resolve each role to one member
//! place of the published version.
//!
//! The surface exposes exactly the ADR-054 operations, spelled as reserved
//! identifiers of the record fragment (the same reservation model as
//! `call`, `Some`, `Ok`, and `Err`; a bare call of one of these names is
//! always the primitive, never an interface binding):
//!
//! | Primitive | Shape | Contract |
//! | --- | --- | --- |
//! | `region_admit(initial)` | one record literal of a region revision | Takes ownership of the initial values, validates the role mapping, establishes the initial domain rules, and returns the handle. Inside an exclusive region scope the same form stages an independent candidate of admitted stageable (copyable) state. |
//! | `region_lock(region)` | `&mut` of a region place | Acquires the region's dedicated scoped mutex. This is the ONE shared-memory synchronization primitive of the slice; no other thread or atomic primitive exists. |
//! | `region_unlock(region)` | `&mut` of the locked region place | Releases the scoped mutex acquired in the same callable. |
//! | `region_publish(region, candidate)` | locked region place, owned candidate | Finishes every due check of the region's domain at the `transaction_commit` boundary and publishes the candidate as one observable version. On failure the candidate is destroyed and the prior version is preserved. |
//!
//! A scoped read view is an ordinary shared borrow of the admitted handle:
//! the reader observes exactly one published version for the lifetime of
//! its bounded view, because the published state is only ever mutated by
//! the atomic publication of one candidate.
//!
//! # The `transaction_commit` boundary (C07)
//!
//! A rule declared at `transaction_commit` discharges at the actual
//! publication: the publication asserts the domain's preconditions,
//! transition rules (over the stage-to-publish interval), and invariants
//! over the candidate, then swaps the candidate into the published place in
//! one indivisible assignment. C05 kept the boundary on the operation exit
//! because there was no publication mechanism; the exit remains an earlier
//! observation for invariant-kind rules (the exposure rule of ADR-054:
//! a rule due at a later boundary stays subject to every earlier
//! observation of its affected state), while transition-kind rules at this
//! boundary are publication-only — a callable that stages a candidate and
//! fails completes no publication interval and preserves the prior version.
//! A `transaction_commit` rule therefore requires the managed update
//! protocol: a structure-attached rule at this boundary has no publication
//! point and is an authoring error, and a domain rule at this boundary
//! requires an admitted region mapping.
//!
//! # Update discipline
//!
//! Inside one exclusive scope (`region_lock` … `region_unlock`) the update
//! writes only its staged candidate: a direct write to the published place
//! would share mutable backing between the candidate and the version
//! readers observe, so it is rejected, as is every other route into the
//! published state. Transactions never overlap or nest: a second lock while
//! a scope is open, and a call from inside a scope to a callable that opens
//! a transaction itself, are rejected. Neither view escapes its callback:
//! the candidate and the locked handle cannot be returned or handed to
//! another callable (a tentative reference), and this edition has no
//! suspension mechanism, so a suspension form is rejected at authoring as
//! outside the fragment (the C06 stance; ADR-054's "no lock or tentative
//! managed reference crosses suspension" has no lowering to check).
//! Raw or native access without an admitted contract is rejected: the
//! primitives accept only revisions that map an admitted domain contract,
//! and the state profile already rejects foreign and native callees
//! fail-closed. Irreversible external effects stay after publication: the
//! fragment admits no foreign effect inside a managed update at all, and a
//! verified effect disjoint from the affected state may run around the
//! publication (the ADR frame rule).
//!
//! # Runtime primitive status
//!
//! The scoped mutex is a runtime primitive without a target lowering in
//! this edition: plan-threads T05–T06 (synchronization semantics) are
//! unimplemented, so no native artifact can lower `region_lock` /
//! `region_unlock` yet, and the native build reports that boundary instead
//! of silently compiling a lock-free update. The verification model does
//! not depend on the mutex (candidates are private and the publication is
//! one assignment), and every callable that references a primitive carries
//! an ASSUMED boundary row with the documented contract below, so the
//! assumption is reviewable in every verification report.

use super::{
    hash, invalid, records, state_contracts::StateContractKind, state_obligations::StateContract,
    BTreeMap, BTreeSet, Package, Result,
};
use serde_json::{json, Value};

pub(super) const ADMIT: &str = "region_admit";
pub(super) const LOCK: &str = "region_lock";
pub(super) const UNLOCK: &str = "region_unlock";
pub(super) const PUBLISH: &str = "region_publish";

/// The reserved managed-region primitive spellings of the edition.
pub(super) const PRIMITIVES: [&str; 4] = [ADMIT, LOCK, UNLOCK, PUBLISH];

pub(super) fn is_primitive(name: &str) -> bool {
    PRIMITIVES.contains(&name)
}

/// The reserved primitive identifiers referenced by one source body, by
/// token scan (no resolution: a spelling in the token stream is a use).
pub(super) fn referenced(source: &str) -> Result<BTreeSet<String>> {
    fn collect(tokens: proc_macro2::TokenStream, names: &mut BTreeSet<String>) {
        for token in tokens {
            match token {
                proc_macro2::TokenTree::Ident(identifier) => {
                    let spelling = identifier.to_string();
                    let name = spelling.strip_prefix("r#").unwrap_or(&spelling);
                    if is_primitive(name) {
                        names.insert(name.to_owned());
                    }
                }
                proc_macro2::TokenTree::Group(group) => collect(group.stream(), names),
                _ => {}
            }
        }
    }
    let mut names = BTreeSet::new();
    collect(source.parse().map_err(super::validation)?, &mut names);
    Ok(names)
}

/// The documented contract of one runtime primitive (ADR-040 style): the
/// outcome the verification model assumes and the effects the runtime
/// primitive carries. These payloads are part of the boundary row identity,
/// so changing the documented semantics changes the assumption identity.
fn primitive_contract(name: &str) -> Value {
    let (outcome, effects) = match name {
        ADMIT => (
            "AdmitRegion",
            json!(["move_initial_values", "establish_domain_rules"]),
        ),
        LOCK => ("ScopedMutexAcquire", json!(["synchronize_region"])),
        UNLOCK => ("ScopedMutexRelease", json!(["synchronize_region"])),
        PUBLISH => (
            "AtomicPublication",
            json!(["verify_transaction_commit", "publish_one_version"]),
        ),
        other => unreachable!("unknown region primitive {other}"),
    };
    json!({"outcome": outcome, "effects": effects})
}

/// The reviewable assumption rows for the runtime synchronization
/// primitive: one ASSUMED row per callable that references a region
/// primitive. These rows document the assumed boundary in every
/// verification report; they contribute no proof dependencies, because the
/// state route verifies the managed update without the mutex.
pub(super) fn boundaries(package: &Package, checked: &BTreeSet<&str>) -> Result<Vec<Value>> {
    let mut rows = Vec::new();
    for &implementation in checked {
        let function = &package.tables["functions"][implementation];
        let Some(source) = function["canonical_body"].as_str() else {
            continue;
        };
        let used = referenced(source)?;
        if used.is_empty() {
            continue;
        }
        let mut primitives = Vec::new();
        let mut contracts = BTreeMap::new();
        for name in &used {
            primitives.push(name.as_str());
            contracts.insert(name.as_str(), primitive_contract(name));
        }
        primitives.sort_unstable();
        let identity = hash(&(
            "llmlang-region-primitive-contract/v1",
            &primitives,
            &contracts,
        ))?;
        rows.push(json!({
            "kind": "region_primitive",
            "implementation_hash": implementation,
            "contract_hash": function["provided_contract_hash"],
            "primitive": primitives,
            "primitive_contract_hash": format!("sha256:{identity}"),
            "primitive_contract": contracts,
            "status": "ASSUMED",
            "reason": "the scoped mutex of a managed region has no target lowering in this edition; the verification model assumes the documented contract",
        }));
    }
    Ok(rows)
}

/// One admitted region: the domain contract it admits and the
/// role-to-member mapping admission validated. The keyed revision is the
/// region aggregate itself.
#[derive(Clone, Debug)]
pub(super) struct Region {
    pub contract: String,
    /// Role name to the same-named member that fills it.
    pub members: BTreeMap<String, String>,
}

/// Validate the admission mapping of one revision against the domain
/// contracts of the package: exactly one domain contract may map the
/// revision (every role name is a member name), and every mapped member's
/// exact revision must equal the role's pinned structure reference. A
/// near-miss (a member with the role's name but another revision) is an
/// invalid role mapping; a revision no contract maps is not a region.
pub(super) fn admit_region(
    context: &records::StructureContext,
    contracts: &BTreeMap<String, StateContract>,
    revision: &str,
) -> Result<Region> {
    let name = || context.declaration(revision).map(|decl| decl.name.clone());
    let members = context.members(revision)?;
    let mut intended: Vec<&StateContract> = Vec::new();
    for contract in contracts.values() {
        if contract.kind != StateContractKind::Domain {
            continue;
        }
        if contract.roles.iter().all(|role| {
            role.struct_hash.is_some()
                && members.iter().any(|(member, _)| member == &role.name)
        }) {
            intended.push(contract);
        }
    }
    match intended.as_slice() {
        [] => Err(invalid(format!(
            "{} is not an admitted managed region: no domain contract maps its members by role name",
            name().map_err(|error| invalid(error.message))?
        ))),
        [contract, others @ ..] if others.is_empty() => {
            let mut members_map = BTreeMap::new();
            for role in &contract.roles {
                let pinned = role.struct_hash.as_deref().expect("struct-pinned role");
                let member = members
                    .iter()
                    .find(|(member, _)| member == &role.name)
                    .map(|(member, _)| member.clone())
                    .expect("intended contract covers every role by name");
                let actual = match context.member(revision, &member)? {
                    records::MemberKind::Record(hash) => hash,
                    records::MemberKind::Plain => {
                        return Err(invalid(format!(
                            "invalid role mapping for {}: role {:?} requires an instance, and member {:?} is a scalar",
                            name().map_err(|error| invalid(error.message))?,
                            role.name,
                            member
                        )));
                    }
                };
                if actual != pinned {
                    return Err(invalid(format!(
                        "invalid role mapping for {}: role {:?} pins revision {}, but member {:?} carries {}",
                        name().map_err(|error| invalid(error.message))?,
                        role.name,
                        pinned,
                        member,
                        actual
                    )));
                }
                members_map.insert(role.name.clone(), member);
            }
            Ok(Region {
                contract: contract.hash.clone(),
                members: members_map,
            })
        }
        intended => Err(invalid(format!(
            "{} has competing region admissions: {} domain contracts map its members; admit one domain per region",
            name().map_err(|error| invalid(error.message))?,
            intended.len()
        ))),
    }
}

/// The admitted regions of one package closure, keyed by revision.
pub(super) fn region_revisions(
    context: &records::StructureContext,
    contracts: &BTreeMap<String, StateContract>,
) -> Result<BTreeMap<String, Region>> {
    let mut regions = BTreeMap::new();
    for revision in context.declarations.keys() {
        if let Ok(region) = admit_region(context, contracts, revision) {
            regions.insert(revision.clone(), region);
        }
    }
    Ok(regions)
}

#[cfg(test)]
mod tests {
    use super::*;
    use llmlang_spg::{Manifest, STRUCTURE_LANGUAGE_VERSION};
    use serde_json::json;
    use super::super::state_obligations::RoleShape;

    fn manifest() -> Manifest {
        Manifest {
            language_version: STRUCTURE_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: Default::default(),
        }
    }

    /// Stage an Account/Journal/Ledger closure and return its decoded
    /// context with the exact revision names.
    fn ledger_context() -> Result<(records::StructureContext, BTreeMap<String, String>)> {
        let package = &mut Package::empty(manifest());
        let stage = |package: &mut Package, authored: Value| -> Result<String> {
            let declaration = llmlang_spg::canonicalize_declaration(
                &package.manifest,
                &llmlang_spg::StructureCatalog::new(),
                &authored,
            )
            .map_err(|error| invalid(error.to_string()))?;
            let mut resolved = llmlang_spg::StructureResolver::new();
            resolved.insert_package(package).map_err(|error| invalid(error.to_string()))?;
            Ok(package
                .stage_structure(&declaration, &json!({}), &resolved)
                .map_err(|error| invalid(error.to_string()))?
                .struct_impl_hash)
        };
        let declaration = |name: &str, fields: Value| {
            json!({
                "name": name, "fields": fields, "parents": [],
                "field_access": "owner", "copy_policy": "structural",
            })
        };
        let account = stage(
            package,
            declaration("ledger.Account", json!([{"name": "balance", "type": "I64"}])),
        )?;
        let journal = stage(
            package,
            declaration("ledger.Journal", json!([{"name": "count", "type": "I64"}])),
        )?;
        let ledger = stage(
            package,
            declaration(
                "ledger.Ledger",
                json!([
                    {"name": "source", "type": {"struct_impl_hash": account.clone()}},
                    {"name": "destination", "type": {"struct_impl_hash": account.clone()}},
                    {"name": "journal", "type": {"struct_impl_hash": journal.clone()}},
                ]),
            ),
        )?;
        // The near-miss aggregate: `journal` carries an Account instance.
        let mismatched = stage(
            package,
            declaration(
                "ledger.Mismatched",
                json!([
                    {"name": "source", "type": {"struct_impl_hash": account.clone()}},
                    {"name": "destination", "type": {"struct_impl_hash": account.clone()}},
                    {"name": "journal", "type": {"struct_impl_hash": account.clone()}},
                ]),
            ),
        )?;
        let mut context = records::StructureContext::default();
        context.manifest = package.manifest.clone();
        for (hash, row) in &package.tables["structures"] {
            let declaration = llmlang_spg::StructureDeclaration::decode(
                &package.manifest,
                &row["canonical_declaration"],
            )
            .map_err(|error| invalid(error.to_string()))?;
            let type_hash = row["type_hash"].as_str().expect("staged type hash");
            context.types.insert(hash.clone(), type_hash.to_owned());
            context.representations.insert(
                type_hash.to_owned(),
                package.tables["structure_types"][type_hash]["representation_requirements"]
                    .clone(),
            );
            context.declarations.insert(hash.clone(), declaration);
            context.owners.insert(hash.clone(), "ledger".to_owned());
        }
        let mut names = BTreeMap::new();
        names.insert("account".to_owned(), account);
        names.insert("journal".to_owned(), journal);
        names.insert("ledger".to_owned(), ledger);
        names.insert("mismatched".to_owned(), mismatched);
        Ok((context, names))
    }

    fn domain(
        hash: &str,
        roles: &[(&str, &str)],
        revisions: &BTreeMap<String, String>,
    ) -> StateContract {
        StateContract {
            hash: format!("sha256:{hash}"),
            kind: StateContractKind::Domain,
            compatibility: "static".into(),
            roles: roles
                .iter()
                .map(|(name, revision)| RoleShape {
                    name: (*name).to_owned(),
                    fields: Vec::new(),
                    struct_hash: Some(revisions[revision.to_owned()].clone()),
                })
                .collect(),
            rules: Vec::new(),
        }
    }

    #[test]
    fn admission_maps_roles_by_name_and_rejects_mismatches() -> Result<()> {
        let (context, revisions) = ledger_context()?;
        let mut contracts = BTreeMap::new();
        let contract = domain(
            "1",
            &[("source", "account"), ("destination", "account"), ("journal", "journal")],
            &revisions,
        );
        contracts.insert(contract.hash.clone(), contract);
        let region = admit_region(&context, &contracts, &revisions["ledger"])?;
        assert_eq!(region.contract, "sha256:1");
        assert_eq!(region.members.get("source").unwrap(), "source");
        assert_eq!(region.members.get("journal").unwrap(), "journal");
        // A member name matching a role but carrying another revision is an
        // invalid role mapping, not a silent non-region.
        let error = admit_region(&context, &contracts, &revisions["mismatched"]).unwrap_err();
        assert!(error.message.contains("invalid role mapping"), "{}", error.message);
        // An aggregate no domain contract maps is not a region.
        let error = admit_region(&context, &contracts, &revisions["account"]).unwrap_err();
        assert!(error.message.contains("not an admitted managed region"), "{}", error.message);
        // Two competing domain contracts over one aggregate are rejected.
        let second = domain(
            "2",
            &[("source", "account"), ("destination", "account"), ("journal", "journal")],
            &revisions,
        );
        contracts.insert(second.hash.clone(), second);
        let error = admit_region(&context, &contracts, &revisions["ledger"]).unwrap_err();
        assert!(error.message.contains("competing region admissions"), "{}", error.message);
        Ok(())
    }

    #[test]
    fn referenced_spells_and_rejects_broken_sources() {
        let names = referenced("{ region_lock(self); region_unlock(self); }").unwrap();
        assert_eq!(names, BTreeSet::from(["region_lock".to_owned(), "region_unlock".to_owned()]));
        assert!(referenced("{ region_lock(self) ").is_err());
        assert!(referenced("{ plain_call(); }").unwrap().is_empty());
    }

    #[test]
    fn boundary_rows_document_assumed_contracts() {
        let mut package = Package::empty(manifest());
        let implementation = format!("sha256:{}", "c".repeat(64));
        let function = json!({
            "impl_hash": implementation,
            "canonical_body": "{ region_lock(self); region_unlock(self); }",
            "provided_contract_hash": format!("sha256:{}", "d".repeat(64)),
        });
        package
            .tables
            .get_mut("functions")
            .expect("functions table")
            .insert(implementation.clone(), function);
        let checked = BTreeSet::from([implementation.as_str()]);
        let rows = boundaries(&package, &checked).unwrap();
        let row = &rows[0];
        assert_eq!(row["kind"], "region_primitive");
        assert_eq!(row["status"], "ASSUMED");
        assert_eq!(row["primitive"], json!(["region_lock", "region_unlock"]));
        assert!(row["primitive_contract_hash"].as_str().unwrap().starts_with("sha256:"));
        assert_eq!(row["primitive_contract"]["region_lock"]["outcome"], "ScopedMutexAcquire");
    }
}
