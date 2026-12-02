//! State-contract obligations and verifier integration (plan-classes.md C05).
//!
//! This module is the C05 surface over the frozen C02 authoring vocabulary
//! ([`super::state_contracts`]) and the C03/C04 ownership core
//! ([`super::records`], [`super::operations`]). It owns four responsibilities:
//!
//! # 1. State contracts and predicates
//!
//! [`load_contracts`] collects every stored state contract (`structure` or
//! `domain` kind) with its ordered rules. Rule predicates are lowered to the
//! shared Contract-IR term shape (`{"op", "type", "args"}`) by
//! [`predicate_ir`], which type-checks every state path against the declared
//! role shapes: an invariant reads one state (`role.field`), a transition
//! reads the declared interval (`before.role.field` / `after.role.field`).
//! Predicate arithmetic is mathematical integer arithmetic plus the
//! totalized `quotient`, mirroring the scalar contract profile. A predicate
//! that does not type-check is an authoring error, not an unsupported proof:
//! obligation derivation rejects the ChangeSet.
//!
//! # 2. Typed access and write footprints
//!
//! [`Footprint`] is derived per callable from its source with the same
//! syn-based surface the ownership core checks: direct writes to tracked
//! state places (exclusive receivers, `let mut` locals, deferred
//! declarations), record-literal constructions, whole-record copies, and
//! mutations through calls (resolved exact pins, qualified operations, and
//! dot calls). Reads are recorded as the access footprint. Calls contribute
//! the callee's own writes to the caller's *context* footprint; the proof of
//! a through-call mutation is charged to the callable that performs the
//! write, and the caller observes the callee's ensured post-state (modular
//! reasoning). A footprint is exact: it is part of every obligation's
//! verification context.
//!
//! # 3. Obligation rows
//!
//! [`rows`] derives one `state_contract` obligation per (callable, contract,
//! rule) whose affected state the callable writes. The row carries the exact
//! structure revision, contract and rule hashes, the rule kind, the declared
//! check boundary, and a [`verification_context_hash`] over the language
//! edition, the exact access/write footprints, the contract's declared
//! boundaries, and the verifier semantics tag
//! (`llmlang-state-verifier/v1`). Any change to a rule, provider, or
//! footprint changes the context hash, so evidence pinned to the previous
//! obligation identity is ineligible (the ChangeSet flow re-derives every
//! row and drops runs for inactive obligations).
//!
//! # 4. The verifier's state program
//!
//! [`program`] lowers each callable with state duties to the JSON IR the
//! Python verifier lowers to Boogie (`scalar_verification/state.py`). The
//! verifier contract is fail-closed on both sides:
//!
//! - Every tracked state place is a bundle of scalar shape fields; shapes
//!   are exactly the attached contract's role views, which the staging rules
//!   pin to the declaration's fields.
//! - A callable establishes the invariant on construction without assuming
//!   it at entry: fresh instances get no entry premise, while parameters of
//!   contracted revisions are assumed to satisfy the invariant (they were
//!   published valid).
//! - Boundary placement follows the ADR-054 table: `write` rules assert
//!   after each direct write over that write's interval; `operation_exit`
//!   rules hold at every observable return (procedure ensures);
//!   `transaction_commit` rules discharge at the managed publication (C07):
//!   the publication asserts the domain's rules over the staged candidate
//!   and swaps it into the published place as one assignment, and the exit
//!   remains only an earlier observation for invariant-kind rules. A rule
//!   due at a later boundary therefore stays subject to every earlier
//!   observation, and transition-kind rules at `transaction_commit` are
//!   publication-only — a staged-and-failed update completes no publication
//!   interval and preserves the prior version.
//! - Transitions bind the states before and after the declared interval:
//!   `before` symbols are the entry parameters at exit, and a per-write
//!   snapshot at write boundaries. Fresh instances (constructions, copies)
//!   have no before-state, so only invariants are asserted over them.
//! - Compatibility modes follow ADR-026 with the fail-closed static
//!   default: a per-contract probe havocs the role state and asserts the
//!   negation of the invariant conjunction. A probe that verifies is a
//!   proven contradiction and rejects publication in every mode. An unknown
//!   or timed-out probe blocks publication under the static default and is
//!   tolerated only when the contract explicitly requested `runtime`;
//!   `disabled` skips the probe while every individual rule remains due.
//! - Unsupported required proofs (bodies outside the modeled fragment:
//!   loops, matches, closures, bound values, non-scalar shapes, calls to
//!   scalar callees, writes through shared or owned parameters, and so on)
//!   are reported per callable and block publication; nothing degrades to a
//!   runtime check.
//!
//! # 5. Composition: affected paths and enclosing obligations (C06)
//!
//! State paths are not flat names anymore. A shape field may be a dotted
//! member path (`inner.lower`), so an enclosing contract states rules over
//! the fields of an embedded value, and a body may write or read through
//! member chains (`p.inner.lower`), call operations on components
//! (`p.inner.peek()`), borrow components (`&p.inner`), and project them
//! (`let inner = p.inner;`). Ordinary field access, borrows, and method
//! calls feed one and the same affected-state analysis: the walker records
//! every access as a source-level path and the verifier lowers each place
//! to the flat Boogie symbol of its tracked leaf fields.
//!
//! [`tracked_surface`] derives, per structure revision, the exact tracked
//! leaf paths of an instance: the attached contract's own shape paths plus
//! every contracted component subtree under its embedded members. The
//! surface carries two maps into the verifier program: `tracked` (flat
//! field symbols per revision) and the component chains the verifier walks
//! to resolve nested places. A write or read outside the tracked surface of
//! its revision is outside the verifier profile (fail-closed), because its
//! Boogie symbol would be undeclared.
//!
//! A write carries the whole owner chain of the written leaf: the entry
//! names the revision that owns the written field (`struct`) and
//! `enclosing` lists the revisions of the embedded-value prefixes above it.
//! [`write_contract_pairs`] turns every write into the set of (revision,
//! contract) duties: the leaf owner's contracts (the component's own
//! obligations) and every enclosing revision's contracts whose shape
//! depends on the component (enclosing obligations). Obligation rows follow
//! those pairs, so a direct component field write through the owner derives
//! and discharges both the component's and the enclosing contract's rules
//! at the same boundaries.
//!
//! # 6. Exposure tracking (C06)
//!
//! An exposure is any call boundary that hands instance state to another
//! callable: a shared, exclusive, or owning borrow argument, an owned value
//! argument, and the receiver of a dot call (which lowers to the same
//! borrow form). At every exposure the verifier asserts the invariant rules
//! of the contracts bound to the exposed instance — placement at "an
//! earlier actual observation" of the ADR-054 boundary table. This is also
//! what makes the modular scheme sound: a callee's body assumes the entry
//! invariants of its parameters, and the caller-side exposure assert is the
//! obligation that establishes them before the call.
//!
//! The exposure assert is footprint-granular: a rule is asserted at an
//! exposure only when the callee's exact read/write footprint over the
//! exposed parameter can observe an affected path of the rule. A proven
//! disjoint effect therefore runs during private staging without
//! establishing the staged invariant (the ADR's frame rule), while an
//! observer of the affected state forces the invariant at the observation —
//! a callback after a lower-first bounds write observes `[1, 0]` and is
//! rejected even when the return state or rollback is valid. The
//! conservative default for foreign code: native and builtin callees never
//! enter the state fragment (unsupported, fail-closed), and any write
//! recorded at whole-instance granularity observes every affected path.
//!
//! Suspension exposure has no mechanism in this edition: plan-threads T07
//! (callable effects and suspension boundaries) is unimplemented, the
//! record fragment admits no `async`/`await` form, and ADR-054's "no lock
//! or tentative managed reference crosses suspension" therefore has no
//! lowering to check. A body containing a suspension form is rejected at
//! authoring as outside the fragment, which is the conservative tracking:
//! an exposure the checker cannot model blocks publication instead of
//! being assumed safe.
//!
//! # 7. Managed regions and all-or-nothing publication (C07)
//!
//! A managed region is an aggregate revision that maps a `domain` state
//! contract's roles to same-named members ([`super::regions`]). Admission
//! ([`super::regions::ADMIT`]) validates the mapping and moves the initial
//! values; the handle is the admitted aggregate. An update opens one
//! exclusive scope (`region_lock` … `region_unlock` — the edition's single
//! shared-memory synchronization primitive, dedicated to managed regions),
//! stages an independent candidate of admitted stageable state, applies
//! writes to the candidate only, and publishes ([`super::regions::PUBLISH`])
//! as one version: the publication asserts every rule due at
//! `transaction_commit` over the candidate against the stage-to-publish
//! interval, then swaps the candidate into the published place in one
//! indivisible assignment. A failure path publishes nothing: the candidate
//! is destroyed and the prior version, which readers observe through their
//! bounded shared views, is preserved.
//!
//! The walker enforces the update protocol fail-closed: writes to the
//! published place use the update protocol only (no raw or shared backing
//! between candidate and published state), transactions never overlap or
//! nest, neither the candidate nor the locked handle escapes its scope,
//! and the scope is straight-line (lock, unlock, and staging happen outside
//! branches; publication may happen in a branch). Suspension stays
//! rejected as outside the fragment. The runtime mutex itself is a declared
//! boundary ([`super::regions::boundaries`]): the verification model proves
//! the update without it and every referencing callable carries an ASSUMED
//! contract row in the report.
//!
//! The module never proves a predicate itself; it derives exact duties and
//! feeds the existing Boogie/Z3 route.

use super::{
    hash, invalid, native, operations, records, scalar_source, state_contracts, validation,
    Package, Result, ServerError,
};
use llmlang_spg::{scalar_integer_kind, structure_reference_hash, supports_structures};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// The verifier semantics tag inside every state verification context. A
/// change of the lowering itself invalidates all prior state evidence. The
/// C06 composition model (tracked component paths, enclosing obligations,
/// and exposure asserts at observations) advanced the tag from `v1`, and
/// the C07 managed-commit model (publication-point `transaction_commit`
/// checks, member-mapped domain roles, and the region primitives) advanced
/// it again; the C08 inherited-path model (authored member paths spelled
/// through parent aliases, and exposure asserts that bind the enclosing
/// contracts of an inherited subobject borrow) advanced it to `v4`; the
/// C10 dispatch model (dynamic slot calls carry the slot public contract's
/// requires clause as a dispatch-site assert over the argument values, and
/// dispatch callers join the proof scope) advances it to `v5`: every
/// pre-C10 run is ineligible by construction.
pub(super) const VERIFIER_SEMANTICS: &str = "llmlang-state-verifier/v5";

/// The obligation kind stored in `verification_obligations` for state rules.
pub(super) const OBLIGATION_KIND: &str = "state_contract";

/// One role view: ordered scalar fields, or an exact structure reference for
/// domain roles whose shape names a revision.
#[derive(Clone, Debug)]
pub(super) struct RoleShape {
    pub name: String,
    pub fields: Vec<(String, String)>,
    pub struct_hash: Option<String>,
}

/// One loaded state contract with its ordered rules.
#[derive(Clone, Debug)]
pub(super) struct StateContract {
    pub hash: String,
    pub kind: state_contracts::StateContractKind,
    pub compatibility: String,
    pub roles: Vec<RoleShape>,
    /// (rule hash, rule kind, boundary, predicate source)
    pub rules: Vec<(String, String, String, Value)>,
}

/// Every stored state contract of the package keyed by contract hash.
///
/// A contract is loaded when its row declares a `structure` or `domain`
/// kind and every rule row resolves. Function contracts are ignored.
pub(super) fn load_contracts(package: &Package) -> Result<BTreeMap<String, StateContract>> {
    let mut by_contract: BTreeMap<&str, Vec<&Value>> = BTreeMap::new();
    for row in package.tables["contract_rules"].values() {
        if state_contracts::is_state_rule_kind(row["kind"].as_str().unwrap_or_default()) {
            if let Some(contract) = row["contract_hash"].as_str() {
                by_contract.entry(contract).or_default().push(row);
            }
        }
    }
    let mut contracts = BTreeMap::new();
    for (hash_value, row) in &package.tables["contracts"] {
        let Some(kind) = row["contract_kind"].as_str() else {
            continue;
        };
        let kind = match kind {
            "structure" => state_contracts::StateContractKind::Structure,
            "domain" => state_contracts::StateContractKind::Domain,
            _ => continue,
        };
        let signature: state_contracts::StateSignature =
            serde_json::from_value(row["state_signature"].clone())
                .map_err(|error| invalid(format!("invalid state signature: {error}")))?;
        let mut roles = Vec::new();
        for role in &signature.roles {
            let shape = &role.shape;
            if let Some(reference) = shape.get("struct_impl_hash").and_then(Value::as_str) {
                roles.push(RoleShape {
                    name: role.name.clone(),
                    fields: Vec::new(),
                    struct_hash: Some(reference.to_owned()),
                });
                continue;
            }
            let mut fields = Vec::new();
            for entry in shape["fields"].as_array().expect("validated shape fields") {
                let name = entry["name"].as_str().expect("validated field name");
                let descriptor = &entry["type"];
                let kind_name = match descriptor.as_str() {
                    Some("Bool") => "bool".to_owned(),
                    Some(name) => scalar_integer_kind(name)
                        .map(str::to_owned)
                        .unwrap_or_else(|| "struct".to_owned()),
                    // A structure-referencing field type: the C05 model
                    // tracks scalar shape fields only; derivation of an
                    // obligation over such a shape reports unsupported.
                    None => "struct".to_owned(),
                };
                fields.push((name.to_owned(), kind_name));
            }
            roles.push(RoleShape {
                name: role.name.clone(),
                fields,
                struct_hash: None,
            });
        }
        let mut rules = Vec::new();
        for rule in by_contract.get(hash_value.as_str()).into_iter().flatten() {
            let parsed: state_contracts::StateRule = serde_json::from_value(json!({
                "kind": rule["kind"], "predicate": rule["predicate"],
                "check_boundary": rule["check_boundary"],
            }))
            .map_err(|error| invalid(format!("invalid state rule: {error}")))?;
            rules.push((
                rule["rule_hash"].as_str().expect("staged rule hash").to_owned(),
                rule["kind"].as_str().expect("staged rule kind").to_owned(),
                rule["check_boundary"]
                    .as_str()
                    .expect("staged rule boundary")
                    .to_owned(),
                parsed.predicate,
            ));
        }
        rules.sort_by(|left, right| left.0.cmp(&right.0));
        contracts.insert(
            hash_value.clone(),
            StateContract {
                hash: hash_value.clone(),
                kind,
                compatibility: signature.compatibility,
                roles,
                rules,
            },
        );
    }
    Ok(contracts)
}

/// The contract obligations a structure revision carries: the attached
/// `structure` contract and every `domain` contract role whose shape pins
/// the revision.
pub(super) fn revision_contracts<'a>(
    contracts: &'a BTreeMap<String, StateContract>,
    attached: Option<&str>,
    revision: &str,
) -> Vec<&'a StateContract> {
    let mut found = Vec::new();
    if let Some(contract) = attached.and_then(|hash| contracts.get(hash)) {
        found.push(contract);
    }
    for contract in contracts.values() {
        if contract.kind != state_contracts::StateContractKind::Domain {
            continue;
        }
        if contract
            .roles
            .iter()
            .any(|role| role.struct_hash.as_deref() == Some(revision))
        {
            found.push(contract);
        }
    }
    found.sort_by_key(|contract| contract.hash.clone());
    found.dedup_by_key(|contract| contract.hash.clone());
    found
}

/// The canonical tracked leaf paths of one revision: the attached
/// contract's self-view paths plus every contracted component subtree under
/// its embedded members, spelled as the dotted paths predicates use (the
/// tracked surface's flattened names without the flattening). This is the
/// readable state of a struct-pinned domain role (C07).
fn canonical_revision_fields(
    context: &records::StructureContext,
    contracts: &BTreeMap<String, StateContract>,
    attached: &BTreeMap<&str, &str>,
    revision: &str,
    prefix: &[&str],
    memo: &mut BTreeMap<String, bool>,
) -> Result<Vec<(String, String)>> {
    let mut fields = Vec::new();
    if let Some(contract_hash) = attached.get(revision) {
        if let Some(contract) = contracts.get(*contract_hash) {
            if let Some(self_role) = contract.roles.iter().find(|role| role.name == "self") {
                for (path, kind) in &self_role.fields {
                    let mut parts: Vec<String> =
                        prefix.iter().map(|part| (*part).to_owned()).collect();
                    parts.push(path.clone());
                    fields.push((parts.join("."), kind.clone()));
                }
            }
        }
    }
    for (member, kind) in context.members(revision)? {
        let records::MemberKind::Record(child) = kind else {
            continue;
        };
        if !subtree_contracted(context, attached, &child, memo)? {
            continue;
        }
        let mut next: Vec<&str> = prefix.to_vec();
        next.push(&member);
        fields.extend(canonical_revision_fields(
            context, contracts, attached, &child, &next, memo,
        )?);
    }
    Ok(fields)
}

/// Fill the views of struct-pinned domain roles from the pinned revisions'
/// tracked surfaces, so predicate lowering can type-check the rule paths
/// against the state each role actually carries (C07).
fn fill_role_views(
    context: &records::StructureContext,
    contracts: &BTreeMap<String, StateContract>,
    attached: &BTreeMap<&str, &str>,
) -> Result<BTreeMap<String, StateContract>> {
    let mut filled = contracts.clone();
    for contract in filled.values_mut() {
        let mut resolved = Vec::with_capacity(contract.roles.len());
        for role in &contract.roles {
            if let Some(revision) = &role.struct_hash {
                if role.fields.is_empty() {
                    let mut memo = BTreeMap::new();
                    resolved.push(canonical_revision_fields(
                        context,
                        contracts,
                        attached,
                        revision,
                        &[],
                        &mut memo,
                    )?);
                    continue;
                }
            }
            resolved.push(Vec::new());
        }
        for (role, fields) in contract.roles.iter_mut().zip(resolved) {
            if !fields.is_empty() {
                role.fields = fields;
            }
        }
    }
    Ok(filled)
}

/// Validate the shape of every attached structure contract against its
/// revision's declaration (the ADR's "attach a role to an instance only if
/// its fields and types meet that shape"). Every canonical field path must
/// resolve to a scalar member of the declaration, through embedded values
/// when dotted, with a kind that agrees with the shape's declared type.
/// This is what makes the C06 affected paths exact: a shape path the
/// declaration cannot name is an authoring error, not a silently untracked
/// obligation.
fn validate_attached_shapes(
    context: &records::StructureContext,
    contracts: &BTreeMap<String, StateContract>,
    attached: &BTreeMap<&str, &str>,
) -> Result<()> {
    for (revision, contract_hash) in attached {
        let contract = contracts.get(*contract_hash).expect("attached contract");
        // The revision must resolve in the closure; the member walk below
        // re-resolves it through the declaration members.
        context.declaration(revision)?;
        let Some(role) = contract.roles.iter().find(|role| role.name == "self") else {
            return Err(invalid(format!(
                "structure contract {} declares no self role",
                contract.hash
            )));
        };
        for (path, kind) in &role.fields {
            let mut current: String = (*revision).to_owned();
            let segments: Vec<&str> = path.split('.').collect();
            let (leaf, intermediates) = segments.split_last().expect("nonempty path");
            for (depth, segment) in intermediates.iter().enumerate() {
                let walk_path = format!("{}.{}", revision, segments[..=depth].join("."));
                current = match context.member(&current, segment).map_err(|error| {
                    invalid(format!("contract {} shape: {error}", contract.hash))
                })? {
                    records::MemberKind::Record(child) => child,
                    records::MemberKind::Plain => {
                        return Err(invalid(format!(
                            "contract {} shape path {:?} projects through a scalar member at {:?}",
                            contract.hash, path, walk_path
                        )));
                    }
                };
            }
            let field_kind = context
                .declaration(&current)?
                .fields
                .iter()
                .find(|field| &field.name == leaf)
                .map(|field| scalar_kind_of(&field.r#type))
                .ok_or_else(|| {
                    invalid(format!(
                        "contract {} shape path {:?} names no member {:?} of its declaration",
                        contract.hash, path, leaf
                    ))
                })?
                .ok_or_else(|| {
                    invalid(format!(
                        "contract {} shape path {:?} names a non-scalar member",
                        contract.hash, path
                    ))
                })?;
            let declared_kind = if kind == "bool" {
                "bool".to_owned()
            } else {
                kind.clone()
            };
            if declared_kind != field_kind {
                return Err(invalid(format!(
                    "contract {} shape path {:?} declares kind {:?} but the declaration has {:?}",
                    contract.hash, path, declared_kind, field_kind
                )));
            }
        }
    }
    Ok(())
}

/// The tracked leaf surface of every revision in the closure (C06): the
/// flat field symbols an instance carries and the contracted component
/// chains under its embedded members. `fields` are the flat Boogie leaf
/// names (dotted paths joined with `_`); `components` lists every prefix
/// level of every contracted component chain so the verifier can walk
/// nested places one member at a time.
fn tracked_surface(
    context: &records::StructureContext,
    contracts: &BTreeMap<String, StateContract>,
    attached: &BTreeMap<&str, &str>,
) -> Result<BTreeMap<String, Value>> {
    let mut contracted_subtree = BTreeMap::new();
    let mut surface = BTreeMap::new();
    for revision in context.declarations.keys() {
        let entry = tracked_entry(
            context,
            contracts,
            attached,
            revision,
            &mut contracted_subtree,
        )?;
        surface.insert(revision.clone(), entry);
    }
    Ok(surface)
}

/// Whether any revision reachable by value from `revision` carries an
/// attached structure contract (memoized; by-value cycles are rejected at
/// staging, so the walk terminates).
fn subtree_contracted(
    context: &records::StructureContext,
    attached: &BTreeMap<&str, &str>,
    revision: &str,
    memo: &mut BTreeMap<String, bool>,
) -> Result<bool> {
    if let Some(value) = memo.get(revision) {
        return Ok(*value);
    }
    memo.insert(revision.to_owned(), false); // cycle guard
    let mut found = attached.contains_key(revision);
    for (member, kind) in context.members(revision)? {
        let _ = member;
        if let records::MemberKind::Record(child) = kind {
            found |= subtree_contracted(context, attached, &child, memo)?;
        }
    }
    memo.insert(revision.to_owned(), found);
    Ok(found)
}

fn tracked_entry(
    context: &records::StructureContext,
    contracts: &BTreeMap<String, StateContract>,
    attached: &BTreeMap<&str, &str>,
    revision: &str,
    contracted: &mut BTreeMap<String, bool>,
) -> Result<Value> {
    let mut fields: Vec<(String, String)> = Vec::new();
    if let Some(contract_hash) = attached.get(revision) {
        let contract = contracts.get(*contract_hash).expect("attached contract");
        if let Some(role) = contract.roles.iter().find(|role| role.name == "self") {
            for (path, kind) in &role.fields {
                fields.push((path.replace('.', "_"), kind.clone()));
            }
        }
    }
    let mut components: Vec<Value> = Vec::new();
    let members = context.members(revision)?;
    for (member, kind) in members {
        let records::MemberKind::Record(child) = kind else {
            continue;
        };
        if !subtree_contracted(context, attached, &child, contracted)? {
            continue;
        }
        components.push(json!({"path": [member.as_str()], "struct": child}));
        collect_component_fields(
            context,
            contracts,
            attached,
            &child,
            &[member.as_str()],
            &mut fields,
            &mut components,
            contracted,
        )?;
    }
    fields.sort();
    fields.dedup();
    Ok(json!({"fields": fields.iter().map(|(name, kind)| json!({
        "name": name, "type": kind,
    })).collect::<Vec<_>>(), "components": components}))
}

/// Recursively flatten a contracted component's own surface under its
/// member path, registering every prefix level as a walkable component.
fn collect_component_fields(
    context: &records::StructureContext,
    contracts: &BTreeMap<String, StateContract>,
    attached: &BTreeMap<&str, &str>,
    revision: &str,
    prefix: &[&str],
    fields: &mut Vec<(String, String)>,
    components: &mut Vec<Value>,
    contracted: &mut BTreeMap<String, bool>,
) -> Result<()> {
    if let Some(contract_hash) = attached.get(revision) {
        let contract = contracts.get(*contract_hash).expect("attached contract");
        if let Some(role) = contract.roles.iter().find(|role| role.name == "self") {
            for (path, kind) in &role.fields {
                let mut parts: Vec<String> = prefix.iter().map(|part| (*part).to_owned()).collect();
                parts.extend(path.split('.').map(str::to_owned));
                fields.push((parts.join("_"), kind.clone()));
            }
        }
    }
    let members = context.members(revision)?;
    for (member, kind) in members {
        let records::MemberKind::Record(child) = kind else {
            continue;
        };
        if !subtree_contracted(context, attached, &child, contracted)? {
            continue;
        }
        let mut path: Vec<&str> = prefix.to_vec();
        path.push(&member);
        components.push(json!({"path": path, "struct": child}));
        collect_component_fields(
            context,
            contracts,
            attached,
            &child,
            &path,
            fields,
            components,
            contracted,
        )?;
    }
    Ok(())
}

/// The (revision, contract) duties of one callable's writes: the contracts
/// of each written revision and the contracts of every enclosing revision
/// above the written leaf. This is the C06 affected-path closure — a
/// component write is charged to the component's contract and to every
/// enclosing contract whose shape depends on the component. A C07
/// construction write of an admitted region also charges the region's
/// domain contract: admission establishes the initial domain rules.
fn write_contract_pairs(
    contracts: &BTreeMap<String, StateContract>,
    attached: &BTreeMap<&str, &str>,
    regions: &BTreeMap<String, super::regions::Region>,
    writes: &[Value],
) -> BTreeSet<(String, String)> {
    let mut pairs = BTreeSet::new();
    for write in writes {
        let Some(revision) = write["struct"].as_str() else {
            continue;
        };
        for contract in
            revision_contracts(contracts, attached.get(revision).copied(), revision)
        {
            pairs.insert((revision.to_owned(), contract.hash.clone()));
        }
        for enclosing in write["enclosing"].as_array().into_iter().flatten() {
            if let Some(revision) = enclosing.as_str() {
                for contract in
                    revision_contracts(contracts, attached.get(revision).copied(), revision)
                {
                    pairs.insert((revision.to_owned(), contract.hash.clone()));
                }
            }
        }
        if write["construction"].as_bool().unwrap_or(false) {
            if let Some(region) = regions.get(revision) {
                pairs.insert((revision.to_owned(), region.contract.clone()));
            }
        }
    }
    pairs
}

// ---------------------------------------------------------------------------
// Predicate lowering: source text to the shared Contract-IR term shape
// ---------------------------------------------------------------------------

/// The typed state path a predicate reads: the optional `before`/`after`
/// transition view, the role, and the canonical field path within its
/// shape — a dotted member path when the rule reads through an embedded
/// value (`self.inner.lower`, C06).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct StatePath {
    view: Option<String>,
    role: String,
    field: String,
}

impl StatePath {
    /// The canonical variable name of the path, for example
    /// `before.self.balance`.
    fn name(&self) -> String {
        match &self.view {
            Some(view) => format!("{view}.{}.{}", self.role, self.field),
            None => format!("{}.{}", self.role, self.field),
        }
    }
}

/// The symbolic term kinds of a lowered predicate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TermType {
    Int,
    Bool,
}

impl TermType {
    fn name(self) -> &'static str {
        match self {
            Self::Int => "Int",
            Self::Bool => "Bool",
        }
    }
}

/// Lower one state-rule predicate source to the Contract-IR term shape the
/// verifier shares with the scalar profile (`{"op", "type", "args"}`), with
/// state paths spelled as their canonical variable names. Type-checks every
/// operand: arithmetic is Int, logic is Bool, comparisons compare two Int
/// operands (equality also compares Bool), and the whole term is Bool.
///
/// A predicate that does not type-check against the declared shapes is an
/// authoring error: it rejects the ChangeSet rather than deferring an
/// unsupported proof.
pub(super) fn predicate_ir(
    kind: state_contracts::StateRuleKind,
    source: &str,
    contract: &StateContract,
) -> Result<Value> {
    let mut parser = PredicateParser {
        bytes: source.as_bytes(),
        source,
        position: 0,
    };
    let term = parser.disjunction(kind, contract)?;
    parser.expect_end()?;
    require_type(&term, TermType::Bool, source)?;
    Ok(term.value)
}

fn require_type(term: &Term, expected: TermType, source: &str) -> Result<()> {
    if term.kind == expected {
        Ok(())
    } else {
        Err(invalid(format!(
            "state rule predicate must be Bool: {source:?}"
        )))
    }
}

#[derive(Clone, Debug)]
struct Term {
    kind: TermType,
    value: Value,
}

fn term(op: &str, kind: TermType, args: Vec<Term>) -> Term {
    Term {
        kind,
        value: json!({
            "op": op, "type": kind.name(),
            "args": args.into_iter().map(|arg| arg.value).collect::<Vec<_>>(),
        }),
    }
}

fn literal_int(value: i128) -> Term {
    Term {
        kind: TermType::Int,
        value: json!({"op": "literal", "type": "Int", "value": value.to_string()}),
    }
}

fn literal_bool(value: bool) -> Term {
    Term {
        kind: TermType::Bool,
        value: json!({"op": "literal", "type": "Bool", "value": value}),
    }
}

fn variable(path: &StatePath, kind: TermType) -> Term {
    Term {
        kind,
        value: json!({"op": "variable", "type": kind.name(), "name": path.name()}),
    }
}

struct PredicateParser<'a> {
    bytes: &'a [u8],
    source: &'a str,
    position: usize,
}

impl PredicateParser<'_> {
    fn skip_spaces(&mut self) {
        while matches!(self.bytes.get(self.position), Some(b' ' | b'\t')) {
            self.position += 1;
        }
    }

    fn take(&mut self, token: &str) -> bool {
        self.skip_spaces();
        if self.source[self.position..].starts_with(token) {
            self.position += token.len();
            true
        } else {
            false
        }
    }

    fn expect(&mut self, token: &str) -> Result<()> {
        if self.take(token) {
            Ok(())
        } else {
            Err(invalid(format!(
                "state rule predicate expected {token:?} at offset {}: {:?}",
                self.position, self.source
            )))
        }
    }

    fn expect_end(&mut self) -> Result<()> {
        self.skip_spaces();
        if self.position == self.bytes.len() {
            Ok(())
        } else {
            Err(invalid(format!(
                "state rule predicate has trailing input at offset {}: {:?}",
                self.position, self.source
            )))
        }
    }

    /// `or` < `and` < comparison < additive < multiplicative < unary < primary.
    fn disjunction(
        &mut self,
        rule: state_contracts::StateRuleKind,
        contract: &StateContract,
    ) -> Result<Term> {
        let mut left = self.conjunction(rule, contract)?;
        loop {
            if self.take("||") {
                let right = self.conjunction(rule, contract)?;
                left = binary("or", left, right, TermType::Bool)?;
            } else {
                return Ok(left);
            }
        }
    }

    fn conjunction(
        &mut self,
        rule: state_contracts::StateRuleKind,
        contract: &StateContract,
    ) -> Result<Term> {
        let mut left = self.comparison(rule, contract)?;
        loop {
            if self.take("&&") {
                let right = self.comparison(rule, contract)?;
                left = binary("and", left, right, TermType::Bool)?;
            } else {
                return Ok(left);
            }
        }
    }

    fn comparison(
        &mut self,
        rule: state_contracts::StateRuleKind,
        contract: &StateContract,
    ) -> Result<Term> {
        let left = self.additive(rule, contract)?;
        let operator = [">=", "<=", "==", "!=", ">", "<"]
            .into_iter()
            .find(|token| {
                let saved = self.position;
                let matched = self.take(token);
                self.position = if matched { saved + token.len() } else { saved };
                matched
            });
        let Some(operator) = operator else {
            return Ok(left);
        };
        let right = self.additive(rule, contract)?;
        if left.kind != right.kind {
            return Err(invalid(format!(
                "state rule predicate compares {} with {}: {:?}",
                left.kind.name(),
                right.kind.name(),
                self.source
            )));
        }
        Ok(term(operator, TermType::Bool, vec![left, right]))
    }

    fn additive(
        &mut self,
        rule: state_contracts::StateRuleKind,
        contract: &StateContract,
    ) -> Result<Term> {
        let mut left = self.multiplicative(rule, contract)?;
        loop {
            let operator = if self.take("+") {
                "+"
            } else if self.take("-") {
                "-"
            } else {
                return Ok(left);
            };
            let right = self.multiplicative(rule, contract)?;
            require_type(&left, TermType::Int, self.source)?;
            require_type(&right, TermType::Int, self.source)?;
            left = term(operator, TermType::Int, vec![left, right]);
        }
    }

    fn multiplicative(
        &mut self,
        rule: state_contracts::StateRuleKind,
        contract: &StateContract,
    ) -> Result<Term> {
        let mut left = self.unary(rule, contract)?;
        loop {
            let operator = if self.take("*") {
                "*"
            } else {
                return Ok(left);
            };
            let right = self.unary(rule, contract)?;
            require_type(&left, TermType::Int, self.source)?;
            require_type(&right, TermType::Int, self.source)?;
            left = term(operator, TermType::Int, vec![left, right]);
        }
    }

    fn unary(
        &mut self,
        rule: state_contracts::StateRuleKind,
        contract: &StateContract,
    ) -> Result<Term> {
        if self.take("!") {
            let operand = self.unary(rule, contract)?;
            require_type(&operand, TermType::Bool, self.source)?;
            return Ok(term("not", TermType::Bool, vec![operand]));
        }
        if self.take("-") {
            let operand = self.unary(rule, contract)?;
            require_type(&operand, TermType::Int, self.source)?;
            return Ok(term("negate", TermType::Int, vec![operand]));
        }
        self.primary(rule, contract)
    }

    fn primary(
        &mut self,
        rule: state_contracts::StateRuleKind,
        contract: &StateContract,
    ) -> Result<Term> {
        if self.take("(") {
            let inner = self.disjunction(rule, contract)?;
            self.expect(")")?;
            return Ok(inner);
        }
        self.skip_spaces();
        let rest = &self.source[self.position..];
        if rest.starts_with("true") {
            self.position += 4;
            return Ok(literal_bool(true));
        }
        if rest.starts_with("false") {
            self.position += 5;
            return Ok(literal_bool(false));
        }
        if rest.starts_with("quotient(") {
            self.position += "quotient(".len();
            let numerator = self.additive(rule, contract)?;
            self.expect(",")?;
            let denominator = self.additive(rule, contract)?;
            self.expect(")")?;
            require_type(&numerator, TermType::Int, self.source)?;
            require_type(&denominator, TermType::Int, self.source)?;
            return Ok(term("quotient", TermType::Int, vec![numerator, denominator]));
        }
        if let Some(digits) = self.integer_literal() {
            return Ok(literal_int(digits));
        }
        let path = self.state_path()?;
        let kind = resolve_path_kind(rule, contract, &path)?;
        Ok(variable(&path, kind))
    }

    fn integer_literal(&mut self) -> Option<i128> {
        self.skip_spaces();
        let start = self.position;
        let mut end = start;
        while matches!(self.bytes.get(end), Some(byte) if byte.is_ascii_digit()) {
            end += 1;
        }
        if end == start {
            return None;
        }
        // An identifier may not start where a number ends without a break.
        if matches!(self.bytes.get(end), Some(byte) if byte.is_ascii_alphabetic() || *byte == b'_') {
            return None;
        }
        self.position = end;
        self.source[start..end].parse().ok()
    }

    fn state_path(&mut self) -> Result<StatePath> {
        self.skip_spaces();
        let start = self.position;
        let mut end = start;
        while matches!(self.bytes.get(end), Some(byte) if byte.is_ascii_alphanumeric() || *byte == b'_' || *byte == b'.')
        {
            end += 1;
        }
        if end == start {
            return Err(invalid(format!(
                "state rule predicate expected a value at offset {}: {:?}",
                start, self.source
            )));
        }
        let spelling = &self.source[start..end];
        self.position = end;
        let mut segments = spelling.split('.');
        let mut view = None;
        let mut head = segments.next().expect("nonempty spelling").to_owned();
        if matches!(head.as_str(), "before" | "after") && spelling.contains('.') {
            view = Some(head);
            head = segments.next().expect("view names a role").to_owned();
        }
        let mut rest: Vec<&str> = {
            let mut rest: Vec<&str> = segments.collect();
            rest.insert(0, &head);
            rest
        };
        if rest.len() == 1 {
            return Err(invalid(format!(
                "state rule predicate reads whole role {:?}; name a field of its shape",
                head
            )));
        }
        let role = rest.remove(0);
        let field = rest.join(".");
        Ok(StatePath {
            view,
            role: role.to_owned(),
            field,
        })
    }
}

fn binary(op: &str, left: Term, right: Term, kind: TermType) -> Result<Term> {
    require_type(&left, kind, "predicate")?;
    require_type(&right, kind, "predicate")?;
    Ok(term(op, kind, vec![left, right]))
}

/// The term type of one state path against the contract's declared roles.
fn resolve_path_kind(
    rule: state_contracts::StateRuleKind,
    contract: &StateContract,
    path: &StatePath,
) -> Result<TermType> {
    if path.view.is_some() && rule == state_contracts::StateRuleKind::Invariant {
        return Err(invalid(
            "invariant predicates read one state; the before and after views are transition-only",
        ));
    }
    if path.view.is_none() && rule == state_contracts::StateRuleKind::Transition {
        return Err(invalid(format!(
            "transition predicates read the before and after views; qualify {:?} with before or after",
            path.name()
        )));
    }
    let Some(shape) = contract.roles.iter().find(|shape| shape.name == path.role) else {
        return Err(invalid(format!(
            "state contract has no role {:?}",
            path.role
        )));
    };
    let field_type = shape
        .fields
        .iter()
        .find(|(name, _)| name == &path.field)
        .map(|(_, kind)| kind.clone())
        .ok_or_else(|| {
            invalid(format!(
                "state role {:?} has no field {:?}",
                path.role, path.field
            ))
        })?;
    if field_type == "bool" {
        Ok(TermType::Bool)
    } else if field_type == "struct" {
        Err(invalid(
            "state rule predicates read scalar shape fields; structure-typed fields are outside the C05 verifier profile",
        ))
    } else {
        Ok(TermType::Int)
    }
}

// ---------------------------------------------------------------------------
// Footprints and the state program: the per-callable source walk
// ---------------------------------------------------------------------------

/// Why one callable's state proof is unsupported. Unsupported required
/// proofs block publication; the reason travels to the verification report.
#[derive(Debug)]
struct UnsupportedState(String);

impl From<UnsupportedState> for ServerError {
    fn from(error: UnsupportedState) -> Self {
        validation(error.0)
    }
}

fn unsupported<T>(reason: impl Into<String>) -> Result<T> {
    Err(UnsupportedState(reason.into()).into())
}

/// The unsupported-proof error form for `map_err` sites.
fn uns(reason: impl std::fmt::Display) -> ServerError {
    UnsupportedState(reason.to_string()).into()
}

/// The derived state surface of one callable.
#[derive(Clone, Debug, Default)]
struct StateFunction {
    impl_hash: String,
    /// Ordered parameters: `{"name", "type": {"kind"} | {"record", "mode"}}`.
    params: Vec<Value>,
    /// `{"kind"} | {"record"} | {"kind": "none"}`.
    result: Value,
    /// Provided contract scalar rules: `{"requires": [ir], "ensures": [ir]}`.
    provided: Option<Value>,
    body: Vec<Value>,
    /// Write footprint entries: `{"path": "root.field", "struct": hash,
    /// "construction": bool}` with source-level spellings.
    writes: Vec<Value>,
    /// Access footprint entries (source-level spellings).
    reads: BTreeSet<String>,
    /// Contracts due at this callable's observations, from its writes.
    due: BTreeSet<String>,
    /// Whether the body lowers any dynamic slot call (C10). Dispatch
    /// callers join the proof scope even without contracted writes: their
    /// bodies carry the dispatch-site precondition asserts.
    has_dispatch: bool,
}

/// Derive state obligation rows, the verifier's state program, and the
/// unsupported entries for one program over its combined closure.
///
/// `program` is the local package's tables (rows derive per local callable);
/// `package` is the combined authoring closure that resolves revisions,
/// contracts, and call bindings.
pub(super) fn derive(
    program_tables: &llmlang_spg::Tables,
    package: &Package,
    context: &records::StructureContext,
    catalogs: &native::CallBindings,
) -> Result<Derived> {
    let mut derived = Derived::default();
    if !supports_structures(&package.manifest.language_version) || context.declarations.is_empty() {
        return Ok(derived);
    }
    let contracts = load_contracts(package)?;
    // The contract attached to each structure revision, and the revisions
    // every contract's roles bind.
    let mut attached: BTreeMap<&str, &str> = BTreeMap::new();
    for (revision, row) in &package.tables["structures"] {
        if let Some(contract) = row["contract_hash"].as_str() {
            if contracts.contains_key(contract) {
                attached.insert(revision.as_str(), contract);
            }
        }
    }
    // C06: the shape of every attached contract must name members of its
    // declaration exactly, and the tracked leaf surface fixes the paths any
    // body may write or read.
    validate_attached_shapes(context, &contracts, &attached)?;
    let tracked = tracked_surface(context, &contracts, &attached)?;
    // C07: the admitted regions of the closure and the boundary guards. A
    // `transaction_commit` rule discharges at the managed publication, so a
    // structure-attached rule at this boundary has no publication point and
    // a domain rule at this boundary requires an admitted region mapping.
    let regions = super::regions::region_revisions(context, &contracts)?;
    // C07: struct-pinned domain roles read the tracked surface of their
    // pinned revisions; fill the role views before any predicate lowers.
    let contracts = fill_role_views(context, &contracts, &attached)?;
    for contract in contracts.values() {
        if !contract
            .rules
            .iter()
            .any(|(_, _, boundary, _)| boundary == "transaction_commit")
        {
            continue;
        }
        match contract.kind {
            state_contracts::StateContractKind::Structure => {
                return Err(invalid(format!(
                    "contract {} declares a transaction_commit rule; the boundary discharges at a managed publication and a structure contract has no region in this profile",
                    contract.hash
                )));
            }
            state_contracts::StateContractKind::Domain => {
                // The mapping requirement is name-cover: an aggregate whose
                // members carry the role names can admit the domain; a
                // revision mismatch is the admission-time invalid role
                // mapping ([`super::regions::admit_region`]). A contract
                // no aggregate name-covers has no publication point.
                let mapped = context.declarations.keys().any(|revision| {
                    context.members(revision).is_ok_and(|members| {
                        contract.roles.iter().all(|role| {
                            role.struct_hash.is_some()
                                && members.iter().any(|(member, _)| member == &role.name)
                        })
                    })
                });
                if !mapped {
                    return Err(invalid(format!(
                        "domain contract {} declares a transaction_commit rule but no aggregate maps its roles; admit a managed region for the domain",
                        contract.hash
                    )));
                }
            }
        }
    }
    // Every revision that carries contract duties: structure attachments,
    // domain role bindings, and admitted regions. A callable whose lowering
    // fails but whose surface touches contracted state must block
    // publication, because its write footprint could hide behind the
    // unsupported form.
    let mut contracted_revisions = BTreeSet::new();
    for (revision, contract) in &attached {
        contracted_revisions.insert(revision.to_string());
        let _ = contract;
    }
    for contract in contracts.values() {
        for role in &contract.roles {
            if let Some(revision) = &role.struct_hash {
                contracted_revisions.insert(revision.clone());
            }
        }
    }
    for revision in regions.keys() {
        contracted_revisions.insert(revision.clone());
    }
    // Domain contracts with rules over view-shaped roles cannot bind their
    // roles to exact revisions, so per-callable duties would silently go
    // underived. That is an authoring error in the C05 verifier profile,
    // not an unsupported proof.
    for contract in contracts.values() {
        if contract.kind != state_contracts::StateContractKind::Domain
            || contract.rules.is_empty()
        {
            continue;
        }
        if contract.roles.iter().any(|role| role.struct_hash.is_none()) {
            return Err(invalid(format!(
                "domain contract {} declares rules over a role without an exact structure reference; the C05 verifier profile cannot derive those duties",
                contract.hash
            )));
        }
    }
    let touches_contracts = |signature: &Value| -> bool {
        let mut descriptors: Vec<&Value> = signature["parameters"]
            .as_array()
            .map(|parameters| {
                parameters
                    .iter()
                    .map(|parameter| &parameter["type"])
                    .collect()
            })
            .unwrap_or_default();
        descriptors.push(&signature["result"]);
        for descriptor in descriptors {
            let revision = llmlang_spg::structure_reference_hash(descriptor)
                .ok()
                .flatten()
                .or_else(|| {
                    descriptor
                        .get("type")
                        .and_then(|inner| llmlang_spg::structure_reference_hash(inner).ok().flatten())
                });
            if let Some(revision) = revision {
                if contracted_revisions.contains(revision) {
                    return true;
                }
            }
        }
        false
    };

    // C07: the callables that open a managed transaction, by token scan.
    // A call from inside an open scope to one of these is a nested
    // transaction entry, which the slice rejects.
    let mut txn_openers = BTreeSet::new();
    for (hash_value, row) in &program_tables["functions"] {
        if row["canonical_body"]
            .as_str()
            .and_then(|source| super::regions::referenced(source).ok())
            .is_some_and(|names| names.contains(super::regions::LOCK))
        {
            txn_openers.insert(hash_value.clone());
        }
    }

    // First pass: lower every native-path callable and collect its duties.
    let mut lowerings: BTreeMap<String, Result<StateFunction>> = BTreeMap::new();
    for (hash_value, row) in &program_tables["functions"] {
        if scalar_source::supported_signature(package, row) {
            continue;
        }
        let Some(source) = row["canonical_body"].as_str() else {
            continue;
        };
        let signature = match package.function_signature(row) {
            Ok(signature) => signature.typed.clone(),
            Err(error) => {
                lowerings.insert(
                    hash_value.clone(),
                    Err(uns(format!(
                        "the callable signature does not resolve: {error}"
                    ))),
                );
                continue;
            }
        };
        let lowered = StateWalker::run(
            context,
            package,
            catalogs,
            &tracked,
            &regions,
            &contracts,
            &txn_openers,
            hash_value,
            &signature,
            source,
        );
        let lowered = lowered.map(|mut function| {
            let pairs = write_contract_pairs(&contracts, &attached, &regions, &function.writes);
            let due: BTreeSet<String> = pairs.into_iter().map(|(_, contract)| contract).collect();
            function.due = due;
            function
        });
        lowerings.insert(hash_value.clone(), lowered);
    }
    // A lowering failure over a callable whose surface mentions a contracted
    // revision blocks publication: the write footprint could hide behind the
    // unsupported form.
    let mut unsupported: BTreeMap<String, String> = BTreeMap::new();
    for (hash_value, row) in &program_tables["functions"] {
        if scalar_source::supported_signature(package, row) {
            continue;
        }
        if lowerings
            .get(hash_value)
            .is_some_and(|lowered| lowered.is_err())
            && touches_contracts(&signature_value(package, row))
        {
            unsupported.insert(
                hash_value.clone(),
                lowerings[hash_value].as_ref().unwrap_err().to_string(),
            );
        }
    }

    // The proof scope: every callable with duties plus its transitive
    // state-callee closure (callees need procedures for modular reasoning).
    let mut calls: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (hash_value, lowered) in &lowerings {
        if let Ok(function) = lowered {
            calls.insert(
                hash_value.clone(),
                function
                    .body
                    .iter()
                    .flat_map(|statement| call_callees(statement))
                    .collect(),
            );
        }
    }
    let mut scope: BTreeSet<String> = BTreeSet::new();
    let mut always_due = BTreeSet::new();
    for (hash_value, lowered) in &lowerings {
        // C09/C10: a slot provider's body participates in the state proof
        // even when it only reads (its provided contract rides the
        // concrete receiver revision), and a dispatch caller's body
        // carries the dispatch-site precondition asserts. Both are proved
        // in the state contour on every verify and are always due.
        let provider = super::protocols::is_provider(package, hash_value);
        if lowered.as_ref().is_ok_and(|function| {
            !function.due.is_empty() || function.has_dispatch || provider
        }) {
            scope.insert(hash_value.clone());
            if lowered
                .as_ref()
                .is_ok_and(|function| function.has_dispatch || provider)
            {
                always_due.insert(hash_value.clone());
            }
        }
    }
    let mut pending: Vec<_> = scope.iter().cloned().collect();
    while let Some(hash_value) = pending.pop() {
        for callee in calls.get(&hash_value).into_iter().flatten() {
            if lowerings.contains_key(callee) && scope.insert(callee.clone()) {
                pending.push(callee.clone());
            }
        }
    }

    // Assemble the program and the rows; unsupported duties block.
    let mut functions = BTreeMap::new();
    for hash_value in &scope {
        match lowerings.get(hash_value) {
            Some(Ok(function)) => {
                functions.insert(hash_value.clone(), function.clone());
            }
            Some(Err(error)) => {
                unsupported.entry(hash_value.clone()).or_insert_with(|| error.to_string());
            }
            None => {}
        }
    }
    for (hash_value, reason) in &unsupported {
        derived.unsupported.push(json!({
            "kind": "state_program",
            "implementation_hash": hash_value,
            "contract_hash": Value::Null,
            "reason": reason,
        }));
    }

    // Obligation rows: one per (callable, affected revision, contract, rule).
    // The affected revisions of a callable are its writes' leaf owners and
    // every enclosing revision of those writes (C06).
    for hash_value in scope.iter() {
        let Some(Ok(function)) = lowerings.get(hash_value) else {
            continue;
        };
        let pairs =
            write_contract_pairs(&contracts, &attached, &regions, &function.writes);
        for (revision, contract_hash) in &pairs {
            let contract = contracts.get(contract_hash).expect("pair contract");
            for (rule_hash, rule_kind, _rule_boundary, predicate) in &contract.rules {
                let _ = predicate_ir(
                    if rule_kind == "invariant" {
                        state_contracts::StateRuleKind::Invariant
                    } else {
                        state_contracts::StateRuleKind::Transition
                    },
                    predicate.as_str().unwrap_or_default(),
                    contract,
                )
                .map_err(|error| invalid(format!("rule {rule_hash}: {}", error.message)))?;
                let mut boundaries = contract
                    .rules
                    .iter()
                    .map(|(_, _, boundary, _)| boundary.as_str())
                    .collect::<Vec<_>>();
                boundaries.sort_unstable();
                boundaries.dedup();
                // The row keeps the SPG's obligation columns: the state
                // contract rides in `public_contract_hash` (the contract
                // whose rule is due), the affected revision in
                // `struct_impl_hash`, and the rule identity inside the
                // exact verification context hash.
                let mut row = json!({
                    "kind": OBLIGATION_KIND,
                    "caller_impl_hash": hash_value,
                    "struct_impl_hash": revision,
                    "public_contract_hash": contract.hash,
                    "verification_context_hash": verification_context_hash(
                        package,
                        hash_value,
                        revision,
                        &contract.hash,
                        rule_hash,
                        &boundaries,
                        &function.writes,
                        &function.reads,
                    )?,
                });
                let id = format!(
                    "sha256:{}",
                    hash(&("llmlang-verification-obligation/v1", &row))?
                );
                row["obligation_hash"] = json!(id);
                derived.rows.insert(id, row);
            }
        }
    }

    // The program: every scoped callable plus every contract (compatibility
    // probes run for contracts without callable writers too).
    let mut attached_by_contract = BTreeMap::new();
    for (revision, contract) in &attached {
        attached_by_contract.insert(contract.to_string(), revision.to_string());
    }
    let mut program_contracts = Vec::new();
    for contract in contracts.values() {
        let mut rules = Vec::new();
        for (rule_hash, rule_kind, _rule_boundary, predicate) in &contract.rules {
            let predicate = match predicate.as_str() {
                Some(source) => predicate_ir(
                    if rule_kind == "invariant" {
                        state_contracts::StateRuleKind::Invariant
                    } else {
                        state_contracts::StateRuleKind::Transition
                    },
                    source,
                    contract,
                )
                .map_err(|error| invalid(format!("rule {rule_hash}: {}", error.message)))?,
                None => json!(rule_kind == "invariant"),
            };
            rules.push(json!({
                "rule_hash": rule_hash, "kind": rule_kind,
                "boundary": _rule_boundary, "predicate": predicate,
            }));
        }
        program_contracts.push(json!({
            "contract_hash": contract.hash,
            "kind": contract.kind.as_str(),
            "compatibility": contract.compatibility,
            "roles": contract.roles.iter().map(|role| {
                let struct_binding = role.struct_hash.clone().or_else(|| {
                    attached_by_contract.get(&contract.hash).cloned()
                });
                // C07: a domain contract admitted by a region resolves each
                // role to the same-named member of the region aggregate; the
                // member travels with the role so the verifier can bind the
                // role's state to the member place of any admitted instance.
                let member = regions
                    .values()
                    .find(|region| region.contract == contract.hash)
                    .and_then(|region| region.members.get(&role.name).cloned());
                json!({
                    "name": role.name,
                    "struct": struct_binding,
                    "member": member,
                    "fields": role.fields.iter().map(|(name, kind)| json!({
                        "name": name, "type": kind,
                    })).collect::<Vec<_>>(),
                })
            }).collect::<Vec<_>>(),
            "rules": rules,
        }));
    }
    derived.program = json!({
        "semantics": VERIFIER_SEMANTICS,
        "tracked": tracked,
        "contracts": program_contracts,
        "regions": regions.iter().map(|(revision, region)| (revision.clone(), json!({
            "contract": region.contract,
            "members": region.members,
        }))).collect::<BTreeMap<_, _>>(),
        "functions": functions.values().map(|function| json!({
            "impl_hash": function.impl_hash,
            "params": function.params,
            "result": function.result,
            "provided": function.provided,
            "body": function.body,
            "writes": function.writes,
            "reads": function.reads.iter().collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    });
    derived.scope = scope;
    derived.always_due = always_due;
    Ok(derived)
}

fn signature_value(package: &Package, row: &Value) -> Value {
    package
        .function_signature(row)
        .map(|signature| signature.typed)
        .unwrap_or(Value::Null)
}

fn call_callees(statement: &Value) -> Vec<String> {
    let mut found = Vec::new();
    fn walk(value: &Value, found: &mut Vec<String>) {
        match value {
            Value::Array(items) if items.first().and_then(Value::as_str) == Some("call") => {
                if let Some(callee) = items.get(1).and_then(Value::as_str) {
                    found.push(callee.to_owned());
                }
                for item in items.iter().skip(3) {
                    walk(item, found);
                }
            }
            Value::Array(items) => items.iter().for_each(|item| walk(item, found)),
            Value::Object(fields) => fields.values().for_each(|item| walk(item, found)),
            _ => {}
        }
    }
    walk(statement, &mut found);
    found
}

fn verification_context_hash(
    package: &Package,
    caller: &str,
    revision: &str,
    contract: &str,
    rule: &str,
    declared_boundaries: &[&str],
    writes: &[Value],
    reads: &BTreeSet<String>,
) -> Result<String> {
    let context = json!({
        "semantics": VERIFIER_SEMANTICS,
        "language_version": package.manifest.language_version,
        "language_component_registry_digest": package.manifest.language_component_registry_digest,
        "caller_impl_hash": caller,
        "struct_impl_hash": revision,
        "contract_hash": contract,
        "rule_hash": rule,
        "declared_boundaries": declared_boundaries,
        "write_footprint": writes,
        "access_footprint": reads.iter().collect::<Vec<_>>(),
    });
    Ok(format!(
        "sha256:{}",
        hash(&("llmlang-verification-context/v1", &context))?
    ))
}

/// The derived C05 surface: obligation rows for the SPG, the verifier's
/// state program, unsupported entries, and the proof scope.
#[derive(Debug, Default)]
pub(super) struct Derived {
    pub rows: BTreeMap<String, Value>,
    pub program: Value,
    pub unsupported: Vec<Value>,
    /// The callables whose state procedures participate in verification.
    pub scope: BTreeSet<String>,
    /// The callables whose state bodies are always due: dispatch callers
    /// (C10 dispatch-site precondition asserts) and slot providers (C09
    /// bodies over their concrete receiver revisions). A rebinding or a
    /// changed body re-establishes the evidence; cached runs never stand
    /// in for these proofs.
    pub always_due: BTreeSet<String>,
}

impl Derived {
    pub(super) fn is_empty(&self) -> bool {
        self.program["contracts"].as_array().is_none_or(Vec::is_empty)
            && self.program["functions"].as_array().is_none_or(Vec::is_empty)
            && self.unsupported.is_empty()
    }
}

// ---------------------------------------------------------------------------
// The state walker: source body to the verifier's IR
// ---------------------------------------------------------------------------

/// One tracked slot of the state walk: a scalar local (with its verifier
/// kind) or a record place (exact revision, IR name, place mode).
#[derive(Clone, Debug)]
enum Slot {
    Scalar { ir: String, kind: String },
    Record { hash: String, ir: String, mode: SlotMode, param: bool },
    /// A dynamic dispatch handle (C10): the resolved implementation, the
    /// receiver record slot root it captured, and the ownership view. The
    /// handle is a source-level binding; its slot calls lower to the exact
    /// provider calls with the receiver spelled as the slot mode demands.
    Handle {
        handle: std::sync::Arc<super::dispatch::ResolvedHandle>,
        root: String,
        view: super::dispatch::HandleView,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SlotMode {
    Owned,
    Shared,
    Exclusive,
}

/// The kind an expression produces: a scalar verifier kind, a record
/// revision, or a dynamic handle (C10).
#[derive(Clone, Debug)]
enum ExprKind {
    Scalar(String),
    Record(String),
    Handle(std::sync::Arc<super::dispatch::ResolvedHandle>, String, super::dispatch::HandleView),
}

/// One open managed transaction (C07): the locked region root, its admitted
/// revision, and whether a publication already happened in this scope.
#[derive(Clone, Debug)]
struct Transaction {
    region: String,
    region_hash: String,
    published: bool,
}

/// The syn-based lowering walk over one callable body. The walk rejects any
/// form outside the C05 verifier fragment with [`UnsupportedState`]; the
/// ownership core ([`super::records`]) still runs its own full check in the
/// same validation pass, so a rejected body never reaches compilation.
struct StateWalker<'a> {
    context: &'a records::StructureContext,
    package: &'a Package,
    bindings: &'a native::CallBindings,
    /// The tracked leaf surface per revision ([`tracked_surface`]): a write
    /// or read must land on a tracked flat field, or its Boogie symbol
    /// would be undeclared.
    tracked: &'a BTreeMap<String, Value>,
    /// The admitted regions of the closure (C07).
    regions: &'a BTreeMap<String, super::regions::Region>,
    /// The stored state contracts: admission validates the exact role
    /// mapping against them.
    contracts: &'a BTreeMap<String, StateContract>,
    /// The callables whose bodies open a managed transaction: a call to one
    /// of them from inside an open scope is a nested transaction entry.
    txn_openers: &'a BTreeSet<String>,
    caller: String,
    scopes: Vec<BTreeMap<String, Slot>>,
    body: Vec<Value>,
    writes: Vec<Value>,
    reads: BTreeSet<String>,
    fresh: usize,
    terminated: bool,
    /// The open managed transaction, if any.
    txn: Option<Transaction>,
    /// The staged candidates of the callable: root to whether the
    /// publication (or the scope's close) already consumed them. A consumed
    /// candidate is destroyed; any later use is a use-after-destruction.
    staged: BTreeMap<String, bool>,
    /// The current branch nesting: the scope is straight-line, so lock,
    /// unlock, and staging happen only at the top level.
    branches: usize,
    /// Whether the walk lowered any dynamic slot call (C10).
    has_dispatch: bool,
}

impl StateWalker<'_> {
    fn run(
        context: &records::StructureContext,
        package: &Package,
        bindings: &native::CallBindings,
        tracked: &BTreeMap<String, Value>,
        regions: &BTreeMap<String, super::regions::Region>,
        contracts: &BTreeMap<String, StateContract>,
        txn_openers: &BTreeSet<String>,
        caller: &str,
        signature: &Value,
        source: &str,
    ) -> Result<StateFunction> {
        let block: syn::Block = syn::parse_str(source)
            .map_err(|error| UnsupportedState(format!("the body does not parse: {error}")))
            ?;
        let mut walker = StateWalker {
            context,
            package,
            bindings,
            tracked,
            regions,
            contracts,
            txn_openers,
            caller: caller.to_owned(),
            scopes: Vec::new(),
            body: Vec::new(),
            writes: Vec::new(),
            reads: BTreeSet::new(),
            fresh: 0,
            terminated: false,
            txn: None,
            staged: BTreeMap::new(),
            branches: 0,
            has_dispatch: false,
        };
        let mut params = Vec::new();
        let mut entry = BTreeMap::new();
        for (index, parameter) in signature["parameters"]
            .as_array()
            .ok_or_else(|| uns("missing parameters"))?
            .iter()
            .enumerate()
        {
            let name = parameter["name"].as_str().unwrap_or_default().to_owned();
            let descriptor = &parameter["type"];
            let slot = match Self::descriptor(descriptor)? {
                Descriptor::Scalar(kind) => {
                    let ir = format!("arg{index}");
                    params.push(json!({"name": ir, "source": name, "type": {"kind": kind}}));
                    Slot::Scalar { ir, kind }
                }
                Descriptor::Record(hash, mode) => {
                    let ir = format!("p{index}");
                    params.push(json!({
                        "name": ir, "source": name, "param": true,
                        "type": {"record": hash, "mode": mode_name(mode)},
                    }));
                    Slot::Record { hash, ir, mode, param: true }
                }
            };
            entry.insert(name, slot);
        }
        let result = match Self::descriptor(&signature["result"])? {
            Descriptor::Scalar(kind) => json!({"kind": kind}),
            Descriptor::Record(hash, _) => {
                // The declared shape of the result must be a contracted
                // scalar view when a contract is attached; the result model
                // is uniform either way.
                json!({"record": hash})
            }
        };
        walker.scopes.push(entry);
        walker.block(&block.stmts)?;
        // A body must end in a return or a tail expression; the fragment's
        // checker rejects falling off the end for non-unit results.
        if !walker.terminated {
            return unsupported("the body has no reachable return; the result value is undefined");
        }
        if walker.txn.is_some() {
            return unsupported(
                "the managed scope is not closed; unlock the region before the callable returns",
            );
        }
        let provided = walker.provided_rules(package)?;
        Ok(StateFunction {
            impl_hash: caller.to_owned(),
            has_dispatch: walker.has_dispatch,
            params,
            result,
            provided,
            body: walker.body,
            writes: walker.writes,
            reads: walker.reads,
            due: BTreeSet::new(),
        })
    }

    /// One signature type descriptor: a scalar kind, an owned record, or a
    /// borrowed record.
    fn descriptor(descriptor: &Value) -> Result<Descriptor> {
        if let Some(name) = descriptor.as_str() {
            if name == "Bool" {
                return Ok(Descriptor::Scalar("bool".to_owned()));
            }
            if let Some(kind) = scalar_integer_kind(name) {
                return Ok(Descriptor::Scalar(kind.to_owned()));
            }
            return unsupported(format!("signature type {name:?} is outside the state verifier profile"));
        }
        if let Some(fields) = descriptor.as_object().filter(|fields| fields.len() == 2) {
            if let (Some(mode), Some(inner)) =
                (fields.get("borrow").and_then(Value::as_str), fields.get("type"))
            {
                let mode = match mode {
                    "shared" => SlotMode::Shared,
                    "exclusive" => SlotMode::Exclusive,
                    other => {
                        return unsupported(format!("unknown borrow mode {other:?}"));
                    }
                };
                let hash = structure_reference_hash(inner)
                    .map_err(|error| uns(&error))?
                    .ok_or_else(|| uns("a borrow must wrap a structure reference"))?;
                return Ok(Descriptor::Record(hash.to_owned(), mode));
            }
        }
        if let Some(hash) = structure_reference_hash(descriptor)
            .map_err(|error| uns(&error))?
        {
            return Ok(Descriptor::Record(hash.to_owned(), SlotMode::Owned));
        }
        unsupported("signature descriptor is outside the state verifier profile")
    }

    /// The scalar rules of the callable's provided function contract, if it
    /// carries any. State functions with rule-bearing contracts must prove
    /// them; a rule outside the scalar profile (error outcomes, record
    /// operands) is unsupported.
    fn provided_rules(&self, package: &Package) -> Result<Option<Value>> {
        let row = &package.tables["functions"][&self.caller];
        let Some(provided) = row["provided_contract_hash"].as_str() else {
            return unsupported("the callable has no provided contract");
        };
        let contract = &package.tables["contracts"][provided];
        if contract.get("contract_kind").and_then(Value::as_str) != Some("function") {
            return unsupported("the provided contract is not a function contract");
        }
        let signature = package
            .function_signature(row)
            .map_err(|error| uns(&error))?
            .typed;
        let mut names = BTreeMap::new();
        for parameter in signature["parameters"].as_array().expect("typed parameters") {
            let name = parameter["name"].as_str().expect("parameter name");
            if let Descriptor::Scalar(kind) = Self::descriptor(&parameter["type"])? {
                names.insert(name.to_owned(), kind);
            }
            // Record parameters carry no rule operands: a rule that names
            // one fails to resolve below (fail-closed).
        }
        let has_scalar_result = self::scalar_kind_of(&signature["result"]).is_some();
        let mut requires = Vec::new();
        let mut ensures = Vec::new();
        let mut rules = BTreeMap::new();
        for rule in package.tables["contract_rules"].values() {
            if rule["contract_hash"].as_str() != Some(provided) {
                continue;
            }
            rules.insert(rule["rule_hash"].as_str().unwrap_or_default().to_owned(), rule.clone());
        }
        for (_, rule) in rules {
            let kind = rule["kind"].as_str().unwrap_or_default();
            let predicate = rule["predicate"].as_str().unwrap_or_default();
            match kind {
                "requires" => requires.push(plain_predicate_ir(predicate, &names, has_scalar_result)?),
                "ensures" => {
                    if !has_scalar_result {
                        return unsupported(
                            "ensures rules require a scalar result in the state verifier profile",
                        );
                    }
                    ensures.push(plain_predicate_ir(predicate, &names, true)?);
                }
                "conversion_check" | "error_declaration" | "error_guard" | "process_case" => {
                    return unsupported(format!(
                        "the provided contract rule {kind:?} is outside the state verifier profile"
                    ));
                }
                other => {
                    return unsupported(format!("unknown contract rule {other:?}"));
                }
            }
        }
        if requires.is_empty() && ensures.is_empty() {
            return Ok(None);
        }
        Ok(Some(json!({"requires": requires, "ensures": ensures})))
    }

    fn lookup(&self, name: &str) -> Option<&Slot> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name))
    }

    fn fresh_name(&mut self) -> String {
        self.fresh += 1;
        format!("v{}", self.fresh)
    }

    /// Whether `member` names a tracked flat leaf field of `revision`'s
    /// tracked surface.
    fn tracked_leaf(&self, revision: &str, member: &str) -> bool {
        self.tracked
            .get(revision)
            .and_then(|entry| entry["fields"].as_array())
            .is_some_and(|fields| {
                fields
                    .iter()
                    .any(|field| field["name"].as_str() == Some(member))
            })
    }

    /// Walk a member path from `revision` through embedded values: the
    /// revision owning the addressed leaf, its scalar member name (None for
    /// a whole-component address), and the enclosing revisions above the
    /// leaf owner (C06 affected paths). Authored paths resolve through the
    /// parent aliases first (C08): an inherited name expands to its complete
    /// path before the walk, so the owner chain spells parent subobjects.
    fn place_target(
        &self,
        revision: &str,
        members: &[String],
    ) -> Result<(String, Option<String>, Vec<String>)> {
        let members = if members.is_empty() {
            members.to_vec()
        } else {
            self.context
                .complete_path(revision, members)
                .map_err(|error| uns(&error))?
        };
        let mut current = revision.to_owned();
        let mut enclosing = Vec::new();
        for member in &members {
            match self
                .context
                .member(&current, member)
                .map_err(|error| uns(&error))?
            {
                records::MemberKind::Record(child) => {
                    enclosing.push(current.clone());
                    current = child;
                }
                records::MemberKind::Plain => {
                    return Ok((current, Some(member.clone()), enclosing));
                }
            }
        }
        Ok((current, None, enclosing))
    }

    /// The tracked-surface membership of an addressed leaf: a scalar leaf
    /// must be a tracked field of its owner (its Boogie symbol must be
    /// declared); a whole-component address is always fine — its tracked
    /// fields, if any, are declared by the owner's surface.
    fn require_tracked_place(&self, revision: &str, leaf: &Option<String>) -> Result<()> {
        match leaf {
            Some(member) if !self.tracked_leaf(revision, member) => unsupported(format!(
                "field {member:?} of {revision} is outside the tracked composition surface"
            )),
            _ => Ok(()),
        }
    }

    fn block(&mut self, statements: &[syn::Stmt]) -> Result<()> {
        self.terminated = false;
        for statement in statements {
            if self.terminated {
                break;
            }
            self.statement(statement)?;
        }
        Ok(())
    }

    fn statement(&mut self, statement: &syn::Stmt) -> Result<()> {
        // C07: the region primitives are statements. A call of one of the
        // reserved names is always the primitive (never an interface
        // binding), in statement position and in tail position alike.
        if let syn::Stmt::Expr(syn::Expr::Call(call), semicolon) = statement {
            if let Some(name) = Self::primitive_name(call) {
                if semicolon.is_some() {
                    return self.region_statement(&name, call);
                }
                if name != super::regions::ADMIT {
                    return unsupported(
                        "the region primitives are statements; a call of one of them cannot be a tail value",
                    );
                }
                // A tail admission falls through: it is the handle a
                // factory returns.
            }
        }
        match statement {
            syn::Stmt::Local(local) => self.local(local),
            syn::Stmt::Expr(syn::Expr::Assign(assign), _) => {
                self.assign(assign)?;
                Ok(())
            }
            syn::Stmt::Expr(syn::Expr::Return(value), _) => {
                let Some(value) = &value.expr else {
                    return unsupported("a bare return has no value in the state verifier profile");
                };
                self.reject_escaping(value, "returned")?;
                let expression = self.expression(value, true)?;
                self.body.push(json!(["return", expression.0]));
                self.terminated = true;
                Ok(())
            }
            syn::Stmt::Expr(syn::Expr::If(branch), None) => {
                let condition = self.condition(&branch.cond)?;
                let mut yes = Vec::new();
                let mut no = Vec::new();
                self.branch(&branch.then_branch, &mut yes)?;
                match branch.else_branch.as_ref().map(|(_, body)| body.as_ref()) {
                    Some(syn::Expr::Block(body)) => self.branch(&body.block, &mut no)?,
                    Some(syn::Expr::If(nested)) => {
                        // Fold an else-if into the nested statement form.
                        self.terminated = false;
                        let saved = std::mem::take(&mut self.body);
                        self.statement(&syn::Stmt::Expr(
                            syn::Expr::If(nested.clone()),
                            None,
                        ))?;
                        no = std::mem::replace(&mut self.body, saved);
                        if !self.terminated {
                            // The nested if is itself the else branch.
                            let nested_body = self.body.pop().expect("nested if statement");
                            no = vec![nested_body];
                            self.terminated = false;
                        }
                    }
                    Some(_) => return unsupported("expected an else block"),
                    None => {}
                }
                self.body.push(json!(["if", condition, yes, no]));
                Ok(())
            }
            syn::Stmt::Expr(expr, None) => {
                // A tail expression is the block's value: the return form.
                // A tail `region_admit` admits the handle the factory
                // returns; the other primitives produce no value.
                if let syn::Expr::Call(call) = expr {
                    if let Some(name) = Self::primitive_name(call) {
                        if name != super::regions::ADMIT {
                            return unsupported(
                                "the region primitives are statements; a call of one of them cannot be a tail value",
                            );
                        }
                        let (value, _) = self.region_expression(&name, call)?;
                        self.body.push(json!(["return", value]));
                        self.terminated = true;
                        return Ok(());
                    }
                }
                self.reject_escaping(expr, "returned")?;
                let (expression, _) = self.expression(expr, true)?;
                self.body.push(json!(["return", expression]));
                self.terminated = true;
                Ok(())
            }
            syn::Stmt::Expr(expr, Some(_)) => {
                let (expression, _) = self.expression(expr, false)?;
                // A discarded value still happens: keep the statement so
                // the verifier lowers it (a call statement carries its
                // exposure asserts and its write-back, C06 observations).
                let name = self.fresh_name();
                self.body.push(json!(["let", name, expression]));
                Ok(())
            }
            _ => unsupported("the statement is outside the state verifier profile"),
        }
    }

    /// The reserved region primitive a call spells, if any.
    fn primitive_name(call: &syn::ExprCall) -> Option<String> {
        let syn::Expr::Path(path) = call.func.as_ref() else {
            return None;
        };
        if path.qself.is_some() || !path.attrs.is_empty() || path.path.get_ident().is_none() {
            return None;
        }
        let name = path.path.get_ident().unwrap().to_string();
        super::regions::is_primitive(&name).then_some(name)
    }

    /// One region primitive in statement position (C07). The discipline is
    /// fail-closed: the scope is straight-line (lock, unlock, and staging
    /// at the top level; publication may happen in a branch), transactions
    /// never overlap or nest, and the publication consumes the staged
    /// candidate of the locked region.
    fn region_statement(&mut self, name: &str, call: &syn::ExprCall) -> Result<()> {
        let arguments: Vec<&syn::Expr> = call.args.iter().collect();
        match name {
            super::regions::LOCK | super::regions::UNLOCK => {
                if self.branches > 0 {
                    return unsupported(
                        "the managed scope is straight-line in this slice; lock and unlock outside branches",
                    );
                }
                let [region] = arguments.as_slice() else {
                    return unsupported(format!("{name} takes the region place"));
                };
                let root = self.region_root(region, name)?;
                let ir = self.region_ir(&root).expect("region root slot");
                if name == super::regions::LOCK {
                    if self.txn.is_some() {
                        return unsupported(
                            "a managed transaction is already open; regions never overlap",
                        );
                    }
                    let hash = match self.lookup(&root).expect("region root slot") {
                        Slot::Record { hash, .. } => hash.clone(),
                        Slot::Scalar { .. } | Slot::Handle { .. } => {
                            return unsupported("the lock takes a region record place")
                        }
                    };
                    self.txn = Some(Transaction {
                        region: root,
                        region_hash: hash,
                        published: false,
                    });
                    self.body.push(json!(["region_lock", [ir]]));
                    return Ok(());
                }
                let Some(txn) = &self.txn else {
                    return unsupported("region_unlock without an open managed scope");
                };
                if txn.region != root {
                    return unsupported("region_unlock names another region than the open scope");
                }
                self.txn = None;
                // Failure destroys every candidate the scope staged: the
                // prior version is the only state left.
                for consumed in self.staged.values_mut() {
                    *consumed = true;
                }
                self.body.push(json!(["region_unlock", [ir]]));
                Ok(())
            }
            super::regions::PUBLISH => {
                let [region, candidate] = arguments.as_slice() else {
                    return unsupported("region_publish takes the region place and the candidate");
                };
                let root = self.region_root(region, name)?;
                let Some(txn) = self.txn.as_ref() else {
                    return unsupported("region_publish without an open managed scope");
                };
                if txn.region != root {
                    return unsupported("region_publish names another region than the open scope");
                }
                if txn.published {
                    return unsupported("an update publishes one version; this scope already published");
                }
                let region_ir = self.region_ir(&root).expect("region root slot");
                let Some((candidate_root, candidate_ir, candidate_hash)) =
                    self.whole_place(candidate, "the region_publish candidate")?
                else {
                    return unsupported("the region_publish candidate is a whole local place");
                };
                if candidate_hash != txn.region_hash {
                    return unsupported(
                        "the candidate has another structure revision than the published region",
                    );
                }
                match self.staged.get(&candidate_root) {
                    Some(true) => {
                        return unsupported("use after publication: the candidate is consumed");
                    }
                    Some(false) => {}
                    None => {
                        return unsupported(
                            "the publication stages an admitted candidate; pass the value region_admit staged",
                        );
                    }
                }
                self.txn.as_mut().expect("open transaction").published = true;
                self.staged.insert(candidate_root, true);
                self.body
                    .push(json!(["region_publish", [region_ir], [candidate_ir]]));
                Ok(())
            }
            other => unsupported(format!("unknown region primitive {other:?}")),
        }
    }

    /// The source root of a whole region place argument, validated as a
    /// record place of an admitted region.
    fn region_root(&self, expr: &syn::Expr, what: &str) -> Result<String> {
        let Some((root, members)) = place_path(expr) else {
            return unsupported(format!("{what} takes a place path rooted at a local"));
        };
        if !members.is_empty() {
            return unsupported(format!("{what} takes a whole region place"));
        }
        let slot = self
            .lookup(&root)
            .ok_or_else(|| uns(format!("unknown local {root}")))?;
        let Slot::Record { hash, .. } = slot else {
            return unsupported(format!("{what} takes a region record place"));
        };
        if !self.regions.contains_key(hash) {
            return unsupported(format!(
                "{what} takes an admitted managed region; {root} carries no domain mapping"
            ));
        }
        Ok(root)
    }

    /// The IR name of a whole record place root.
    fn region_ir(&self, root: &str) -> Option<String> {
        match self.lookup(root)? {
            Slot::Record { ir, .. } => Some(ir.clone()),
            Slot::Scalar { .. } | Slot::Handle { .. } => None,
        }
    }

    /// The (root, ir, revision) of a whole record place argument.
    fn whole_place(
        &self,
        expr: &syn::Expr,
        what: &str,
    ) -> Result<Option<(String, String, String)>> {
        let Some((root, members)) = place_path(expr) else {
            return unsupported(format!("{what} is a place path rooted at a local"));
        };
        if !members.is_empty() {
            return Ok(None);
        }
        match self.lookup(&root) {
            Some(Slot::Record { hash, ir, .. }) => {
                Ok(Some((root, ir.clone(), hash.clone())))
            }
            _ => unsupported(format!("{what} is a record place")),
        }
    }

    /// Reject a value that moves a staged candidate or the locked region
    /// handle out of its scope (a tentative reference escaping, C07).
    /// A whole-place move is the escape; a scalar leaf read is a copy.
    fn reject_escaping(&self, expr: &syn::Expr, what: &str) -> Result<()> {
        let Some((root, members)) = place_path(expr) else {
            return Ok(());
        };
        if !members.is_empty() {
            return Ok(());
        }
        if let Some(txn) = &self.txn {
            if root == txn.region {
                return unsupported(format!(
                    "the region handle escapes its update scope: {what} while the scope is open"
                ));
            }
        }
        if self.staged.get(&root).copied() == Some(false) {
            return unsupported(format!(
                "the tentative candidate escapes its update scope: {what}"
            ));
        }
        Ok(())
    }

    fn branch(&mut self, block: &syn::Block, out: &mut Vec<Value>) -> Result<()> {
        self.scopes.push(self.scopes.last().expect("open scope").clone());
        self.terminated = false;
        let saved = std::mem::take(&mut self.body);
        let saved_txn = self.txn.clone();
        let saved_published = saved_txn.as_ref().map(|txn| txn.published);
        self.branches += 1;
        let result = self.block(&block.stmts);
        self.branches -= 1;
        *out = std::mem::replace(&mut self.body, saved);
        let terminated = self.terminated;
        self.scopes.pop();
        self.terminated = false;
        result?;
        let _ = terminated;
        // A branch may publish the open scope, nothing else: lock and
        // unlock and staging are straight-line, so the transaction state
        // leaves the branch as it entered, with `published` OR-ed in.
        if let Some(txn) = &self.txn {
            if txn.region != saved_txn.as_ref().map(|saved| saved.region.as_str()).unwrap_or_default() {
                return unsupported("the managed scope is straight-line in this slice");
            }
            let published = saved_published.unwrap_or(false) || txn.published;
            self.txn = Some(Transaction {
                published,
                ..txn.clone()
            });
        } else if saved_txn.is_some() {
            return unsupported("the managed scope is straight-line in this slice");
        }
        Ok(())
    }

    fn condition(&mut self, condition: &syn::Expr) -> Result<Value> {
        let (expression, kind) = self.expression(condition, false)?;
        match kind {
            ExprKind::Scalar(_) => Ok(expression),
            ExprKind::Record(_) => unsupported("loop and branch conditions are scalar"),
            ExprKind::Handle(..) => {
                unsupported("a handle is not a condition; invoke its slots")
            }
        }
    }

    fn local(&mut self, local: &syn::Local) -> Result<()> {
        let syn::Pat::Type(typed) = &local.pat else {
            return self.bound_local(local);
        };
        let syn::Pat::Ident(binding) = typed.pat.as_ref() else {
            return unsupported("record bodies bind plain local names");
        };
        if local.init.is_some() {
            return unsupported("deferred declarations take no initializer");
        }
        let name = binding.ident.to_string();
        let syn::Type::Path(path) = typed.ty.as_ref() else {
            return unsupported("deferred initialization is only available for records");
        };
        let spelling = path
            .path
            .segments
            .iter()
            .map(|segment| segment.ident.to_string())
            .collect::<Vec<_>>()
            .join("::");
        let Some(hash) = self.context.resolve(&spelling) else {
            return unsupported(format!("type {spelling:?} does not name a structure"));
        };
        let ir = self.fresh_name();
        self.bind(name, Slot::Record {
            hash,
            ir,
            mode: SlotMode::Owned,
            param: false,
        });
        Ok(())
    }

    fn bound_local(&mut self, local: &syn::Local) -> Result<()> {
        let syn::Pat::Ident(binding) = &local.pat else {
            return unsupported("record bodies bind plain local names");
        };
        if binding.by_ref.is_some() || binding.subpat.is_some() {
            return unsupported("record bodies bind plain local names");
        }
        let Some(init) = local.init.as_ref() else {
            return unsupported("locals require an initializer");
        };
        let name = binding.ident.to_string();
        let (expression, kind) = self.expression(&init.expr, true)?;
        let ir = self.fresh_name();
        match &kind {
            ExprKind::Scalar(_) => {
                self.body.push(json!(["let", ir, expression]));
                let kind = match &expression[0] {
                    Value::String(tag) => scalar_kind_of_tag(tag).unwrap_or_else(|| "bool".to_owned()),
                    _ => "i64".to_owned(),
                };
                self.bind(name, Slot::Scalar { ir, kind });
            }
            ExprKind::Record(hash) => {
                self.body.push(json!(["let", ir, expression]));
                self.bind(name.clone(), Slot::Record {
                    hash: hash.clone(),
                    ir,
                    mode: SlotMode::Owned,
                    param: false,
                });
                // C07: an admission under an open scope stages a candidate
                // of the locked region; the binding registers it until the
                // publication consumes it or the scope destroys it.
                if expression[0] == "region_admit" && self.txn.is_some() {
                    self.staged.insert(name, false);
                }
            }
            ExprKind::Handle(handle, root, view) => {
                // A handle is a source-level binding: no verifier statement
                // exists for the construction, and the dispatch calls name
                // the exact provider. The receiver is exposed through the
                // dispatch call's borrow arguments, so the handle binding
                // itself adds no exposure (C10).
                let _ = &ir;
                self.bind(
                    name,
                    Slot::Handle {
                        handle: handle.clone(),
                        root: root.clone(),
                        view: *view,
                    },
                );
            }
        }
        Ok(())
    }

    fn bind(&mut self, name: String, slot: Slot) {
        self.scopes
            .last_mut()
            .expect("open scope")
            .insert(name, slot);
    }

    fn assign(&mut self, assign: &syn::ExprAssign) -> Result<()> {
        let Some((root, members)) = place_path(&assign.left) else {
            return unsupported("assignment targets a place path rooted at a local");
        };
        self.reject_destroyed(&root)?;
        let slot = self
            .lookup(&root)
            .cloned()
            .ok_or_else(|| uns(format!("unknown local {root}")))?;
        let (expression, _) = self.expression(&assign.right, true)?;
        match &slot {
            Slot::Scalar { ir, kind: _ } if members.is_empty() => {
                self.body.push(json!(["assign", [ir.clone()], expression]));
            }
            Slot::Handle { root: handle_root, .. } => {
                let _ = handle_root;
                return unsupported("a handle has no members; invoke its slots");
            }
            Slot::Record { hash, ir, mode, param } => {
                if *mode == SlotMode::Shared || (*mode == SlotMode::Owned && *param) {
                    return unsupported(
                        "writes through shared borrows or owned record parameters are outside the state verifier profile; use an exclusive receiver or a local",
                    );
                }
                // C08: spell the authored path through the parent aliases
                // before the update-protocol chain walk, so inherited names
                // resolve like every other body path.
                let members = if members.is_empty() {
                    members.clone()
                } else {
                    self.context
                        .complete_path(hash, &members)
                        .map_err(|error| uns(&error))?
                };
                // C07 update protocol: a write into a managed instance uses
                // the region's update protocol. The touched chain is the
                // written leaf's owner and every enclosing revision above
                // it; if any of them is an admitted region, only the write
                // into an unconsumed staged candidate is legal — a direct
                // write to the published place would share mutable backing
                // between the candidate and the version readers observe.
                let mut chain: Vec<String> = Vec::new();
                if members.is_empty() {
                    chain.push(hash.clone());
                } else {
                    let mut current = hash.clone();
                    for member in &members {
                        match self
                            .context
                            .member(&current, member)
                            .map_err(|error| uns(&error))?
                        {
                            records::MemberKind::Record(child) => {
                                chain.push(std::mem::replace(&mut current, child));
                            }
                            records::MemberKind::Plain => break,
                        }
                    }
                    chain.push(current);
                }
                if chain
                    .iter()
                    .any(|revision| self.regions.contains_key(revision))
                    && self.staged.get(&root).copied() != Some(false)
                {
                    return unsupported(
                        "a write into a managed region uses the update protocol: stage a candidate with region_admit and publish it",
                    );
                }
                if members.is_empty() {
                    // A whole-record write copies every tracked field.
                    self.body
                        .push(json!(["assign_record", [ir.clone()], expression]));
                    self.writes.push(json!({
                        "path": root, "struct": hash, "construction": false,
                        "enclosing": [],
                    }));
                    return Ok(());
                }
                let (leaf_owner, leaf, enclosing) = self.place_target(hash, &members)?;
                self.require_tracked_place(&leaf_owner, &leaf)?;
                let mut place: Vec<Value> = vec![json!(ir.clone())];
                place.extend(members.iter().map(|member| json!(member)));
                match leaf {
                    Some(_) => {
                        self.body.push(json!(["assign", place, expression]));
                        self.writes.push(json!({
                            "path": format!("{root}.{}", members.join(".")),
                            "struct": leaf_owner,
                            "construction": false,
                            "enclosing": enclosing,
                        }));
                    }
                    None => {
                        // A whole-component write replaces every tracked
                        // field of the embedded value.
                        self.body.push(json!(["assign_record", place, expression]));
                        self.writes.push(json!({
                            "path": format!("{root}.{}", members.join(".")),
                            "struct": leaf_owner,
                            "construction": false,
                            "enclosing": enclosing,
                        }));
                    }
                }
            }
            Slot::Scalar { .. } => {
                return unsupported("projection through a scalar value");
            }
        }
        Ok(())
    }

    fn expression(&mut self, expr: &syn::Expr, consumed: bool) -> Result<(Value, ExprKind)> {
        match expr {
            syn::Expr::Lit(literal) if literal.attrs.is_empty() => match &literal.lit {
                syn::Lit::Int(value) => {
                    let spelling = value.to_string();
                    let digits = spelling
                        .trim_end_matches(|c: char| c.is_ascii_alphanumeric() && !c.is_ascii_digit()
                            || c == '_');
                    let suffix = spelling.trim_start_matches(|c: char| c.is_ascii_digit() || c == '_');
                    // The canonical body spelling emits lowercase Rust literal
                    // suffixes (the scalar fragment's own canonical form), so
                    // the walker maps them through the same kind table as the
                    // uppercase signature spellings.
                    let kind = scalar_integer_kind(if suffix.is_empty() { "I64" } else { suffix })
                        .or_else(|| scalar_integer_kind(&suffix.to_ascii_uppercase()))
                        .ok_or_else(|| uns(format!("unsupported integer suffix {suffix:?}")))?;
                    let magnitude: i128 = value
                        .base10_parse()
                        .map_err(|_| uns("integer literal out of range"))
                        ?;
                    let negative = digits.starts_with('-');
                    let _ = negative;
                    Ok((json!([kind, magnitude]), ExprKind::Scalar(kind.to_owned())))
                }
                syn::Lit::Bool(value) => Ok((
                    json!(["bool", value.value]),
                    ExprKind::Scalar("bool".to_owned()),
                )),
                _ => unsupported("expected a scalar literal"),
            },
            syn::Expr::Paren(group) if group.attrs.is_empty() => self.expression(&group.expr, consumed),
            syn::Expr::Group(group) if group.attrs.is_empty() => self.expression(&group.expr, consumed),
            syn::Expr::Unary(unary) if unary.attrs.is_empty() => match unary.op {
                syn::UnOp::Neg(_) => {
                    if let syn::Expr::Lit(literal) = unary.expr.as_ref() {
                        if let syn::Lit::Int(value) = &literal.lit {
                            let magnitude: i128 = value
                                .base10_parse()
                                .map_err(|_| uns("integer literal out of range"))
                                ?;
                            let (kind, _) = signed_kind(&value.to_string())?;
                            return Ok((
                                json!([kind, -magnitude]),
                                ExprKind::Scalar(kind.to_owned()),
                            ));
                        }
                    }
                    let (operand, kind) = self.expression(&unary.expr, false)?;
                    match kind {
                        ExprKind::Scalar(_) => {
                            Ok((json!(["un", "-", operand]), ExprKind::Scalar(scalar_kind_of_expr(&operand).unwrap_or_else(|| "i64".to_owned()))))
                        }
                        ExprKind::Record(_) => unsupported("unary minus applies to scalars"),
                        ExprKind::Handle(..) => {
                            unsupported("unary minus applies to scalars")
                        }
                    }
                }
                syn::UnOp::Not(_) => {
                    let (operand, kind) = self.expression(&unary.expr, false)?;
                    match kind {
                        ExprKind::Scalar(_) => Ok((json!(["un", "!", operand]), ExprKind::Scalar("bool".to_owned()))),
                        ExprKind::Record(_) => unsupported("not applies to booleans"),
                        ExprKind::Handle(..) => unsupported("not applies to booleans"),
                    }
                }
                _ => unsupported("unsupported unary operator"),
            },
            syn::Expr::Binary(binary) if binary.attrs.is_empty() => {
                let (left, left_kind) = self.expression(&binary.left, false)?;
                let (right, right_kind) = self.expression(&binary.right, false)?;
                let operator = match binary.op {
                    syn::BinOp::Add(_) => "+",
                    syn::BinOp::Sub(_) => "-",
                    syn::BinOp::Mul(_) => "*",
                    syn::BinOp::Div(_) => "/",
                    syn::BinOp::Eq(_) => "==",
                    syn::BinOp::Ne(_) => "!=",
                    syn::BinOp::Lt(_) => "<",
                    syn::BinOp::Le(_) => "<=",
                    syn::BinOp::Gt(_) => ">",
                    syn::BinOp::Ge(_) => ">=",
                    syn::BinOp::And(_) => "&&",
                    syn::BinOp::Or(_) => "||",
                    _ => {
                        return unsupported(
                            "the operator is outside the state verifier profile",
                        )
                    }
                };
                let ExprKind::Scalar(kind) = left_kind else {
                    return unsupported("binary operands are scalars");
                };
                let ExprKind::Scalar(right_kind) = right_kind else {
                    return unsupported("binary operands are scalars");
                };
                if kind != right_kind {
                    return unsupported(format!(
                        "inconsistent operand types {kind:?} and {right_kind:?}"
                    ));
                }
                let result_kind = match operator {
                    "==" | "!=" | "<" | "<=" | ">" | ">=" | "&&" | "||" => "bool".to_owned(),
                    _ => kind,
                };
                Ok((
                    json!(["bin", operator, left, right]),
                    ExprKind::Scalar(result_kind),
                ))
            }
            syn::Expr::Path(path) if path.qself.is_none() && path.attrs.is_empty() => {
                if path.path.get_ident().is_none() {
                    return unsupported("qualified value paths are outside the state verifier profile");
                }
                let name = path.path.get_ident().unwrap().to_string();
                self.reject_destroyed(&name)?;
                match self.lookup(&name).cloned() {
                    Some(Slot::Scalar { ir, kind }) => {
                        Ok((json!(["var", ir]), ExprKind::Scalar(kind)))
                    }
                    Some(Slot::Record { hash, ir, mode, param: _ }) => {
                        if consumed && mode != SlotMode::Owned {
                            return unsupported("cannot move a borrowed place");
                        }
                        let _ = consumed;
                        Ok((json!(["place", ir]), ExprKind::Record(hash)))
                    }
                    Some(Slot::Handle { .. }) => unsupported(
                        "a handle is not a value; invoke its slots",
                    ),
                    None => unsupported(format!("unknown local {name}")),
                }
            }
            syn::Expr::Field(field) if field.attrs.is_empty() => {
                let Some((root, members)) = place_path(expr) else {
                    return unsupported("projections of temporary values are outside the state verifier profile");
                };
                self.reject_destroyed(&root)?;
                let slot = self
                    .lookup(&root)
                    .cloned()
                    .ok_or_else(|| uns(format!("unknown local {root}")))?;
                let Slot::Record { hash, ir, mode: _, param: _ } = slot else {
                    return unsupported("projection through a scalar value");
                };
                let (leaf_owner, leaf, _) = self.place_target(&hash, &members)?;
                self.require_tracked_place(&leaf_owner, &leaf)?;
                let mut place: Vec<Value> = vec![json!(ir.clone())];
                place.extend(members.iter().map(|member| json!(member)));
                match leaf {
                    Some(leaf_member) => {
                        self.reads
                            .insert(format!("{root}.{}", members.join(".")));
                        let kind = member_scalar_kind(&self.context, &leaf_owner, &leaf_member)?;
                        Ok((json!(["field", place]), ExprKind::Scalar(kind)))
                    }
                    None => {
                        // A component projection copies the embedded value's
                        // tracked fields; the ownership core rejects moving
                        // a non-copyable member out of its owner.
                        self.reads
                            .insert(format!("{root}.{}", members.join(".")));
                        Ok((json!(["place", place]), ExprKind::Record(leaf_owner)))
                    }
                }
            }
            syn::Expr::Struct(record) if record.attrs.is_empty() => {
                let spelling = record
                    .path
                    .segments
                    .iter()
                    .map(|segment| segment.ident.to_string())
                    .collect::<Vec<_>>()
                    .join("::");
                let Some(hash) = self.context.resolve(&spelling) else {
                    return unsupported(format!(
                        "record literal {spelling:?} does not name a structure"
                    ));
                };
                // C07: a managed region admits through region_admit — the
                // admission validates the role mapping and establishes the
                // initial domain rules. A plain literal of a region revision
                // would bypass admission.
                if self.regions.contains_key(&hash) {
                    return Err(invalid(format!(
                        "a managed region admits through region_admit; {spelling:?} is an admitted aggregate"
                    )));
                }
                let (construct, hash) = self.record_literal(record, &hash)?;
                Ok((construct, ExprKind::Record(hash)))
            }
            syn::Expr::Call(call) if call.attrs.is_empty() => self.call(call),
            syn::Expr::MethodCall(call) => self.method_call(call),
            syn::Expr::Reference(reference) if reference.attrs.is_empty() => {
                // Borrowed call arguments resolve inside [`StateWalker::call`];
                // a reference anywhere else is outside the profile.
                unsupported("borrows may only be passed directly to a call")
            }
            _ => unsupported("the expression is outside the state verifier profile"),
        }
    }

    /// One call: an exact pin, a bound (short or qualified) interface name,
    /// or a builtin trap. State callees lower to the verifier's modular call
    /// form; scalar callees and every other builtin are unsupported.
    fn call(&mut self, call: &syn::ExprCall) -> Result<(Value, ExprKind)> {        let syn::Expr::Path(path) = call.func.as_ref() else {
            return unsupported("record bodies call plain source names");
        };
        if path.qself.is_some() || !path.attrs.is_empty() {
            return unsupported("record bodies call plain source names");
        }
        let name = path
            .path
            .segments
            .iter()
            .map(|segment| segment.ident.to_string())
            .collect::<Vec<_>>()
            .join("::");
        if name == "builtin__trap" {
            if !call.args.is_empty() {
                return unsupported("builtin__trap takes no arguments");
            }
            self.terminated = true;
            return Ok((json!(["trap"]), ExprKind::Scalar("never".to_owned())));
        }
        // C07: region_admit is an expression — admission of a fresh handle
        // outside a scope, and candidate staging inside one. The argument is
        // a record literal of an admitted region revision.
        if super::regions::is_primitive(&name) {
            return self.region_expression(&name, call);
        }
        // C10: the reserved dynamic-handle construction. The handle binds a
        // source-level dispatch descriptor over an exact implementation and
        // its matching receiver; no verifier statement is emitted for it.
        if name == super::dispatch::CONSTRUCTOR {
            return self.handle_construction(call);
        }
        // Resolve the callee: exact pin, qualified spelling, or the unique
        // short bound name (the same resolution order the ownership core
        // uses).
        let resolved = if name == "call" {
            let mut args = call.args.iter();
            let callee = scalar_source::exact_hash(
                args.next(),
                proc_macro2::Span::call_site(),
                "implementation",
            )
            .map_err(|error| uns(&error))?;
            let required = scalar_source::exact_hash(
                args.next(),
                proc_macro2::Span::call_site(),
                "contract",
            )
            .map_err(|error| uns(&error))?;
            (callee, required, call.args.iter().skip(2).collect::<Vec<_>>())
        } else if path.path.get_ident().is_none() {
            let dotted = name.replace("::", ".");
            let operation = operations::resolve_qualified(
                self.package,
                self.bindings,
                &self.caller,
                native::LINUX_X86_64,
                &dotted,
            )
            .map_err(|error| uns(&error))?;
            (
                operation.impl_hash,
                operation.required_contract_hash,
                call.args.iter().collect::<Vec<_>>(),
            )
        } else {
            let dotted = self.bound_name(&name)?;
            let operation = operations::resolve_qualified(
                self.package,
                self.bindings,
                &self.caller,
                native::LINUX_X86_64,
                &dotted,
            )
            .map_err(|error| uns(&error))?;
            (
                operation.impl_hash,
                operation.required_contract_hash,
                call.args.iter().collect::<Vec<_>>(),
            )
        };
        let (callee, required, arguments) = resolved;
        // C07: a call from inside an open scope to a callable that opens a
        // transaction itself is a nested managed transaction, which the
        // slice rejects.
        if self.txn.is_some() && self.txn_openers.contains(&callee) {
            return unsupported("nested managed transaction entry: the open scope cannot call an update protocol of its own");
        }
        let callee_row = self.package.tables["functions"]
            .get(&callee)
            .ok_or_else(|| uns("the callee does not resolve in the closure"))?;
        if scalar_source::supported_signature(self.package, callee_row) {
            return unsupported("calls to scalar callees are outside the state verifier profile");
        }
        let signature = self
            .package
            .function_signature(callee_row)
            .map_err(|error| uns(&error))?
            .typed;
        let parameters = signature["parameters"]
            .as_array()
            .ok_or_else(|| uns("missing callee parameters"))?;
        if parameters.len() != arguments.len() {
            return unsupported("the call arity disagrees with the callee");
        }
        let mut lowered = Vec::new();
        for (parameter, argument) in parameters.iter().zip(arguments) {
            lowered.push(self.argument(parameter, argument)?);
        }
        let result = match Self::descriptor(&signature["result"])? {
            Descriptor::Scalar(kind) => ExprKind::Scalar(kind),
            Descriptor::Record(hash, _) => ExprKind::Record(hash),
        };
        Ok((
            json!(["call", callee, required, lowered]),
            result,
        ))
    }

    /// The dotted interface spelling of one short bound name, uniquely
    /// matched like the ownership core's [`super::records`] bound calls.
    fn bound_name(&self, name: &str) -> Result<String> {
        let catalog = self
            .bindings
            .get(&self.caller)
            .ok_or_else(|| uns("missing native interface catalog"))?;
        let mut matches = catalog.values().filter(|binding| {
            let (namespace, symbol) = binding.pin.name.rsplit_once('.').unwrap();
            name == binding.pin.name.replace('.', "::")
                || (namespace != crate::BUILTIN && name == symbol)
        });
        let binding = matches
            .next()
            .ok_or_else(|| uns(format!("call has no interface binding: {name}")))?;
        if matches.next().is_some() {
            return unsupported(format!("ambiguous interface call {name}"));
        }
        Ok(binding.pin.name.clone())
    }

    /// The lowered record literal of one `region_admit` argument: admission
    /// validates the role mapping (the revision must be an admitted
    /// aggregate) and moves the initial values; under an open scope the
    /// same form stages a candidate of the published revision, which the
    /// binding registers as staged.
    fn region_expression(&mut self, name: &str, call: &syn::ExprCall) -> Result<(Value, ExprKind)> {
        if name != super::regions::ADMIT {
            return unsupported(format!("{name} is a statement of the update protocol; it produces no value"));
        }
        if self.branches > 0 {
            return unsupported(
                "staging is straight-line in this slice; stage the candidate outside branches",
            );
        }
        let Some(syn::Expr::Struct(literal)) = call.args.first() else {
            return unsupported("region_admit stages a record literal of an admitted region");
        };
        let spelling = literal
            .path
            .segments
            .iter()
            .map(|segment| segment.ident.to_string())
            .collect::<Vec<_>>()
            .join("::");
        let Some(hash) = self.context.resolve(&spelling) else {
            return unsupported(format!("record literal {spelling:?} does not name a structure"));
        };
        // C07: admission validates the exact role mapping of the aggregate;
        // the error names the precise fault (invalid mapping, or raw access
        // without an admitted contract when nothing maps).
        let region = super::regions::admit_region(self.context, self.contracts, &hash)?;
        let _ = region;
        if let Some(txn) = &self.txn {
            if txn.region_hash != hash {
                return unsupported(
                    "the candidate stages the published region's revision",
                );
            }
        }
        let (construct, hash) = self.record_literal(literal, &hash)?;
        Ok((
            json!(["region_admit", construct]),
            ExprKind::Record(hash),
        ))
    }

    /// The lowered record literal of one construction: declaration-ordered
    /// members, every initializer consumed, and a construction write.
    fn record_literal(
        &mut self,
        record: &syn::ExprStruct,
        hash: &str,
    ) -> Result<(Value, String)> {
        let spelling = record
            .path
            .segments
            .iter()
            .map(|segment| segment.ident.to_string())
            .collect::<Vec<_>>()
            .join("::");
        let shape = self.context.members(hash).map_err(|error| uns(&error))?;
        let mut fields = Vec::new();
        for (index, field) in record.fields.iter().enumerate() {
            let syn::Member::Named(member) = &field.member else {
                return unsupported("record literals name members");
            };
            let member = member.to_string();
            let Some((expected, _)) = shape.get(index) else {
                return unsupported("record literal initializes more members than declared");
            };
            if expected != &member {
                return unsupported(format!(
                    "record literal initializes {member:?} out of declaration order"
                ));
            }
            let (expression, _) = self.expression(&field.expr, true)?;
            fields.push(json!([member.clone(), expression]));
        }
        if fields.len() != shape.len() {
            return unsupported("record literal is missing initializers");
        }
        self.writes.push(json!({
            "path": spelling.replace("::", "."), "struct": hash.to_owned(),
            "construction": true, "enclosing": [],
        }));
        Ok((json!(["construct", hash.to_owned(), fields]), hash.to_owned()))
    }

    /// Any use of a consumed candidate is a use after destruction: the
    /// publication consumed it, or its scope failed and destroyed it.
    fn reject_destroyed(&self, root: &str) -> Result<()> {
        if self.staged.get(root).copied() == Some(true) {
            return unsupported(
                "use after destruction: the staged candidate was consumed by the publication or destroyed with its scope",
            );
        }
        Ok(())
    }

    /// The update-scope exposure discipline of one call argument (C07): a
    /// tentative candidate never leaves the scope, and the locked region is
    /// handed out only as a shared borrow — the bounded read view a barrier
    /// reader takes. Exclusive borrows and whole-value moves of the locked
    /// region escape the protocol.
    fn reject_exposure(&self, argument: &syn::Expr, borrowed: bool, exclusive: bool) -> Result<()> {
        let Some(txn) = &self.txn else {
            return Ok(());
        };
        let place_expr = match argument {
            syn::Expr::Reference(reference) if reference.attrs.is_empty() => &reference.expr,
            other => other,
        };
        let Some((root, members)) = place_path(place_expr) else {
            return Ok(());
        };
        if !members.is_empty() {
            return Ok(());
        }
        if root == txn.region && (exclusive || !borrowed) {
            return unsupported(if exclusive {
                "the locked region is not handed out for mutation during its update; share it read-only"
            } else {
                "the region handle escapes its update scope: the update consumes no version"
            });
        }
        if self.staged.get(&root).copied() == Some(false) {
            return unsupported("the tentative candidate escapes its update scope");
        }
        Ok(())
    }

    /// One call argument: a scalar expression, a borrowed place, or a moved
    /// record value, matching the callee parameter mode.
    fn argument(&mut self, parameter: &Value, argument: &syn::Expr) -> Result<Value> {
        if let Some(fields) = parameter["type"].as_object().filter(|fields| fields.len() == 2) {
            if let (Some(mode), Some(inner)) =
                (fields.get("borrow").and_then(Value::as_str), fields.get("type"))
            {
                let expected = structure_reference_hash(inner)
                    .map_err(|error| invalid(error.to_string()))?
                    .ok_or_else(|| uns("a borrow parameter must wrap a structure"))?;
                self.reject_exposure(argument, true, mode == "exclusive")?;
                let (place, slot_hash, members_len) = self.borrowed_place(argument)?;
                if slot_hash != expected {
                    return unsupported("the borrowed argument has another structure revision");
                }
                let _ = members_len;
                return Ok(json!(["arg_borrow", place, mode]));
            }
        }
        self.reject_exposure(argument, false, false)?;
        match Self::descriptor(&parameter["type"])? {
            Descriptor::Scalar(_) => {
                let (expression, kind) = self.expression(argument, false)?;
                match kind {
                    ExprKind::Scalar(_) => Ok(json!(["arg_expr", expression])),
                    ExprKind::Record(_) => unsupported("the parameter expects a scalar value"),
                    ExprKind::Handle(..) => {
                        unsupported("a handle is not a value; invoke its slots")
                    }
                }
            }
            Descriptor::Record(expected, _) => {
                let (expression, kind) = self.expression(argument, true)?;
                match kind {
                    ExprKind::Record(actual) if actual == expected => {
                        Ok(json!(["arg_value", expression]))
                    }
                    ExprKind::Record(_) => {
                        unsupported("the argument has another structure revision")
                    }
                    ExprKind::Scalar(_) => unsupported("the parameter expects a record value"),
                    ExprKind::Handle(..) => {
                        unsupported("a handle is not a value; invoke its slots")
                    }
                }
            }
        }
    }

    /// The borrowed place of a `&place` / `&mut place` argument, or a
    /// pass-through of a whole borrowed place.
    fn borrowed_place(&mut self, argument: &syn::Expr) -> Result<(Value, String, usize)> {
        let place_expr = match argument {
            syn::Expr::Reference(reference) if reference.attrs.is_empty() => {
                match reference.mutability {
                    Some(_) => unreachable!("checked by the caller's mode"),
                    None => &reference.expr,
                }
            }
            other => other,
        };
        let Some((root, members)) = place_path(place_expr) else {
            return unsupported("borrow arguments take a place rooted at a local");
        };
        let slot = self
            .lookup(&root)
            .cloned()
            .ok_or_else(|| uns(format!("unknown local {root}")))?;
        let Slot::Record { hash, ir, .. } = slot else {
            return unsupported("borrow arguments borrow record places");
        };
        if members.is_empty() {
            self.reads.insert(root.clone());
            return Ok((json!([ir]), hash, 0));
        }
        // A whole-component borrow reaches through embedded values; a
        // scalar leaf borrow keeps its unsupported form (a record parameter
        // cannot alias a scalar field).
        let (leaf_owner, leaf, _) = self.place_target(&hash, &members)?;
        if leaf.is_some() {
            return unsupported("scalar member borrows are outside the state verifier profile");
        }
        self.reads
            .insert(format!("{root}.{}", members.join(".")));
        let mut place: Vec<Value> = vec![json!(ir)];
        place.extend(members.iter().map(|member| json!(member)));
        Ok((json!(place), leaf_owner, members.len()))
    }

    /// One dot call `value.operation(args)`: the receiver resolves to its
    /// exact revision — through a member path when the receiver names an
    /// embedded value (C06) — and the operation through the owning
    /// package's catalog. The receiver lowers to the same borrow form an
    /// explicit `&place` argument uses, so field access and method calls
    /// share one affected-state analysis.
    /// One reserved dynamic-handle construction
    /// `protocol_handle("sha256:<impl>", receiver)` (C10). The handle pins
    /// an exact admitted implementation over a whole owned record slot
    /// whose revision matches the implementation's declaration; the view
    /// follows the receiver spelling (plain, `&`, `&mut`).
    fn handle_construction(&mut self, call: &syn::ExprCall) -> Result<(Value, ExprKind)> {
        let mut args = call.args.iter();
        let Some(syn::Expr::Lit(literal)) = args.next() else {
            return unsupported("protocol_handle requires a literal implementation hash");
        };
        let syn::Lit::Str(text) = &literal.lit else {
            return unsupported("protocol_handle requires a literal implementation hash");
        };
        let spelled = text.value();
        let key = if let Some(rest) = spelled.strip_prefix("sha256:") {
            format!("sha256:{rest}")
        } else {
            format!("sha256:{spelled}")
        };
        let Some(receiver) = args.next() else {
            return unsupported("protocol_handle requires a receiver");
        };
        if args.next().is_some() {
            return unsupported("protocol_handle takes the implementation and the receiver");
        }
        let (mut view, place_expr) = match receiver {
            syn::Expr::Reference(reference) if reference.attrs.is_empty() => {
                let view = if reference.mutability.is_some() {
                    super::dispatch::HandleView::Exclusive
                } else {
                    super::dispatch::HandleView::Shared
                };
                (view, reference.expr.as_ref())
            }
            other => (super::dispatch::HandleView::Owning, other),
        };
        let Some((root, members)) = place_path(place_expr) else {
            return unsupported("the receiver of a handle is a place path rooted at a local");
        };
        if !members.is_empty() {
            return unsupported("the receiver of a handle is a whole local place");
        }
        let Some(Slot::Record {
            hash, ir, mode, ..
        }) = self.lookup(&root).cloned()
        else {
            return unsupported(format!(
                "the receiver of a handle is a record place; {root} is not one"
            ));
        };
        if mode == SlotMode::Shared {
            return unsupported(format!(
                "the receiver of a handle is an owned or exclusive place; {root} is shared"
            ));
        }
        if mode == SlotMode::Exclusive && view == super::dispatch::HandleView::Owning {
            // A plain spelling over an exclusive borrow passes the
            // borrow's exclusivity through (the C04 convention).
            view = super::dispatch::HandleView::Exclusive;
        }
        let handle = super::dispatch::resolve_handle(self.package, &key)
            .map_err(|error| uns(&error))?;
        if handle.struct_impl_hash != hash {
            return unsupported(
                "the receiver does not match the implementation's receiver revision",
            );
        }
        Ok((
            json!(["handle_construct", key]),
            ExprKind::Handle(
                std::sync::Arc::new(handle),
                ir,
                view,
            ),
        ))
    }

    /// One dynamic slot invocation `h.slot(arguments…)` through a handle
    /// (C10). The dispatch lowers to the exact provider of the handle's
    /// implementation with the receiver spelled as an ordinary borrow or
    /// value argument, and carries the slot's public contract requires
    /// clause in the call: the caller-side proof of the dynamic call, which
    /// the verifier asserts with the argument values at the dispatch site.
    fn handle_slot_call(
        &mut self,
        call: &syn::ExprMethodCall,
        handle: std::sync::Arc<super::dispatch::ResolvedHandle>,
        receiver_ir: String,
        view: super::dispatch::HandleView,
    ) -> Result<(Value, ExprKind)> {
        let operation = call.method.to_string();
        let Some(slot) = handle.slot(&operation) else {
            return unsupported(format!(
                "the protocol implementation {} provides no slot {operation:?}",
                handle.protocol_impl_hash
            ));
        };
        if !view.admits(slot.mode) {
            return unsupported(format!(
                "a {} handle cannot invoke the {operation:?} slot",
                view.as_str()
            ));
        }
        // The exposure discipline rides the dispatch call: the receiver is
        // handed to the exact provider as an ordinary borrow or value
        // argument (C06/C07 rules apply unchanged).
        self.reject_exposure(
            &call.receiver,
            true,
            slot.mode != llmlang_spg::SelfMode::Shared,
        )?;
        if self.txn.is_some() && self.txn_openers.contains(&slot.provider) {
            return unsupported("nested managed transaction entry: the open scope cannot call an update protocol of its own");
        }
        let parameters = slot.signature.typed["parameters"]
            .as_array()
            .expect("typed parameters")
            .clone();
        let arguments = call.args.iter().collect::<Vec<_>>();
        let remaining = &parameters[1..];
        if remaining.len() != arguments.len() {
            return unsupported("the call arity disagrees with the slot");
        }
        let mut lowered = vec![match slot.mode {
            llmlang_spg::SelfMode::Shared => json!(["arg_borrow", [json!(receiver_ir.clone())], "shared"]),
            llmlang_spg::SelfMode::Exclusive => {
                json!(["arg_borrow", [json!(receiver_ir.clone())], "exclusive"])
            }
            llmlang_spg::SelfMode::Owning => json!(["arg_value", ["place", [json!(receiver_ir.clone())]]]),
        }];
        for (parameter, argument) in remaining.iter().zip(arguments) {
            lowered.push(self.argument(parameter, argument)?);
        }
        let result = match Self::descriptor(&slot.signature.typed["result"])? {
            Descriptor::Scalar(kind) => ExprKind::Scalar(kind),
            Descriptor::Record(hash, _) => ExprKind::Record(hash),
        };
        // The caller-side proof of the dynamic call: the slot public
        // contract's requires clause, lowered over the provider's scalar
        // parameter names and asserted with the argument values at this
        // site. A rule naming a record operand fails to resolve and
        // reports unsupported (fail-closed).
        let mut names = BTreeMap::new();
        for parameter in &parameters {
            if let Descriptor::Scalar(kind) = Self::descriptor(&parameter["type"])? {
                names.insert(
                    parameter["name"].as_str().unwrap_or_default().to_owned(),
                    kind,
                );
            }
        }
        let mut slot_requires = Vec::new();
        for rule in self.package.tables["contract_rules"].values() {
            if rule["contract_hash"].as_str().map(|hash| {
                hash.trim_start_matches("sha256:")
                    == slot.public_contract_hash.trim_start_matches("sha256:")
            }) != Some(true)
                || rule["kind"].as_str() != Some("requires")
            {
                continue;
            }
            let predicate = rule["predicate"].as_str().unwrap_or_default();
            slot_requires.push(plain_predicate_ir(predicate, &names, false).map_err(|error| {
                uns(&format!(
                    "the slot contract rule is outside the state verifier profile: {}",
                    error.message
                ))
            })?);
        }
        let mut expression = json!(["call", slot.provider, slot.public_contract_hash, lowered]);
        if !slot_requires.is_empty() {
            expression.as_array_mut().expect("call expression").push(json!({
                "slot_requires": slot_requires,
            }));
        }
        self.has_dispatch = true;
        Ok((expression, result))
    }

    fn method_call(&mut self, call: &syn::ExprMethodCall) -> Result<(Value, ExprKind)> {
        let operation_name = call.method.to_string();
        // A whole-local receiver may name a live handle: the slot call
        // dispatches through the handle's exact implementation (C10). The
        // handle slot stores the receiver record slot's verifier symbol.
        if let Some((root, members)) = place_path(&call.receiver) {
            if members.is_empty() {
                if let Some(Slot::Handle { handle, root: receiver_ir, view }) =
                    self.lookup(&root).cloned()
                {
                    return self.handle_slot_call(call, handle, receiver_ir, view);
                }
            }
        }
        let Some((root, members)) = place_path(&call.receiver) else {
            return unsupported("the receiver of a dot call must be a place path");
        };
        let slot = self
            .lookup(&root)
            .cloned()
            .ok_or_else(|| uns(format!("unknown local {root}")))?;
        let Slot::Record { hash, ir, mode: _, param: _ } = slot else {
            return unsupported("method calls apply to record receivers");
        };
        let (receiver_revision, leaf, _) = self.place_target(&hash, &members)?;
        if leaf.is_some() {
            return unsupported("method receivers resolve to record places");
        }
        self.reads
            .insert(format!("{root}.{}", members.join(".")));
        let operation = operations::resolve(
            self.context,
            self.package,
            self.bindings,
            &self.caller,
            native::LINUX_X86_64,
            &receiver_revision,
            &operation_name,
        )
        .map_err(|error| uns(&error))?;
        // C07: the update-scope exposure discipline (the receiver is an
        // ordinary borrow argument) and the nested-transaction rule.
        self.reject_exposure(
            &call.receiver,
            true,
            operation.mode == super::operations::ReceiverMode::Exclusive
                || operation.mode == super::operations::ReceiverMode::Owning,
        )?;
        if self.txn.is_some() && self.txn_openers.contains(&operation.impl_hash) {
            return unsupported("nested managed transaction entry: the open scope cannot call an update protocol of its own");
        }
        self.reject_destroyed(&root)?;
        let callee_row = &self.package.tables["functions"][&operation.impl_hash];
        if scalar_source::supported_signature(self.package, callee_row) {
            return unsupported("calls to scalar callees are outside the state verifier profile");
        }
        let parameters = operation.signature["parameters"]
            .as_array()
            .expect("typed parameters");
        let mut receiver_place: Vec<Value> = vec![json!(ir)];
        receiver_place.extend(members.iter().map(|member| json!(member)));
        let mut lowered = vec![json!(["arg_borrow", receiver_place, match operation.mode {
            super::operations::ReceiverMode::Shared => "shared",
            super::operations::ReceiverMode::Exclusive => "exclusive",
            super::operations::ReceiverMode::Owning => "owning",
        }])];
        let arguments = call.args.iter().collect::<Vec<_>>();
        let remaining = &parameters[1..];
        if remaining.len() != arguments.len() {
            return unsupported("the call arity disagrees with the operation");
        }
        for (parameter, argument) in remaining.iter().zip(arguments) {
            lowered.push(self.argument(parameter, argument)?);
        }
        let result = match Self::descriptor(&operation.signature["result"])? {
            Descriptor::Scalar(kind) => ExprKind::Scalar(kind),
            Descriptor::Record(hash, _) => ExprKind::Record(hash),
        };
        Ok((
            json!(["call", operation.impl_hash, operation.required_contract_hash, lowered]),
            result,
        ))
    }
}

enum Descriptor {
    Scalar(String),
    Record(String, SlotMode),
}

fn mode_name(mode: SlotMode) -> &'static str {
    match mode {
        SlotMode::Owned => "owned",
        SlotMode::Shared => "shared",
        SlotMode::Exclusive => "exclusive",
    }
}

/// The source-level root and member path of a place expression.
fn place_path(expr: &syn::Expr) -> Option<(String, Vec<String>)> {
    match expr {
        syn::Expr::Path(path)
            if path.qself.is_none() && path.attrs.is_empty() && path.path.get_ident().is_some() =>
        {
            Some((path.path.get_ident().unwrap().to_string(), Vec::new()))
        }
        syn::Expr::Field(field) if field.attrs.is_empty() => {
            let (root, mut members) = place_path(&field.base)?;
            members.push(match &field.member {
                syn::Member::Named(ident) => ident.to_string(),
                syn::Member::Unnamed(_) => return None,
            });
            Some((root, members))
        }
        _ => None,
    }
}

fn scalar_kind_of(descriptor: &Value) -> Option<String> {
    match descriptor.as_str() {
        Some("Bool") => Some("bool".to_owned()),
        Some(name) => scalar_integer_kind(name).map(str::to_owned),
        None => None,
    }
}

fn scalar_kind_of_tag(tag: &str) -> Option<String> {
    scalar_integer_kind(tag).map(str::to_owned).or({
        if tag == "bool" {
            Some("bool".to_owned())
        } else {
            None
        }
    })
}

fn scalar_kind_of_expr(expression: &Value) -> Option<String> {
    match expression.as_array().map(Vec::as_slice) {
        Some([tag, _]) if tag.as_str().and_then(scalar_kind_of_tag).is_some() => {
            tag.as_str().and_then(scalar_kind_of_tag)
        }
        _ => None,
    }
}

fn signed_kind(spelling: &str) -> Result<(String, bool)> {
    let suffix = spelling.trim_start_matches(|c: char| c.is_ascii_digit() || c == '_');
    let kind = scalar_integer_kind(if suffix.is_empty() { "I64" } else { suffix })
        .filter(|kind| kind.starts_with('i'))
        .ok_or_else(|| uns("negated literals must be signed integers"))?;
    Ok((kind.to_owned(), true))
}

/// The scalar verifier kind of one record member, resolved through the
/// declaration's field types.
fn member_scalar_kind(
    context: &records::StructureContext,
    hash: &str,
    member: &str,
) -> Result<String> {
    let declaration = context
        .declaration(hash)
        .map_err(|error| uns(&error))?;
    let field = declaration
        .fields
        .iter()
        .find(|field| field.name == member)
        .ok_or_else(|| uns(format!("structure has no field {member:?}")))?;
    scalar_kind_of(&field.r#type).ok_or_else(|| uns("member types must be scalars"))
}

/// Lower one provided-contract rule: operands are scalar parameters and
/// `result`, with the shared Contract-IR term shape.
fn plain_predicate_ir(
    source: &str,
    names: &BTreeMap<String, String>,
    has_result: bool,
) -> Result<Value> {
    let mut parser = PlainParser {
        bytes: source.as_bytes(),
        source,
        position: 0,
    };
    let term = parser.disjunction(names, has_result)?;
    parser.expect_end()?;
    if term.kind != TermType::Bool {
        return Err(invalid(format!(
            "contract rule must be Bool: {source:?}"
        )));
    }
    Ok(term.value)
}

struct PlainParser<'a> {
    bytes: &'a [u8],
    source: &'a str,
    position: usize,
}

impl PlainParser<'_> {
    fn skip_spaces(&mut self) {
        while matches!(self.bytes.get(self.position), Some(b' ' | b'\t')) {
            self.position += 1;
        }
    }

    fn take(&mut self, token: &str) -> bool {
        self.skip_spaces();
        if self.source[self.position..].starts_with(token) {
            self.position += token.len();
            true
        } else {
            false
        }
    }

    fn expect(&mut self, token: &str) -> Result<()> {
        if self.take(token) {
            Ok(())
        } else {
            Err(invalid(format!(
                "contract rule expected {token:?} at offset {}: {:?}",
                self.position, self.source
            )))
        }
    }

    fn expect_end(&mut self) -> Result<()> {
        self.skip_spaces();
        if self.position == self.bytes.len() {
            Ok(())
        } else {
            Err(invalid(format!(
                "contract rule has trailing input at offset {}: {:?}",
                self.position, self.source
            )))
        }
    }

    fn disjunction(&mut self, names: &BTreeMap<String, String>, has_result: bool) -> Result<Term> {
        let mut left = self.conjunction(names, has_result)?;
        loop {
            if self.take("||") {
                let right = self.conjunction(names, has_result)?;
                left = plain_binary("or", left, right, TermType::Bool)?;
            } else {
                return Ok(left);
            }
        }
    }

    fn conjunction(&mut self, names: &BTreeMap<String, String>, has_result: bool) -> Result<Term> {
        let mut left = self.comparison(names, has_result)?;
        loop {
            if self.take("&&") {
                let right = self.comparison(names, has_result)?;
                left = plain_binary("and", left, right, TermType::Bool)?;
            } else {
                return Ok(left);
            }
        }
    }

    fn comparison(&mut self, names: &BTreeMap<String, String>, has_result: bool) -> Result<Term> {
        let left = self.additive(names, has_result)?;
        let operator = [">=", "<=", "==", "!=", ">", "<"]
            .into_iter()
            .find(|token| self.source[self.position..].trim_start().starts_with(token)
                && {
                    let saved = self.position;
                    let matched = self.take(token);
                    if !matched {
                        self.position = saved;
                    }
                    matched
                });
        let Some(operator) = operator else {
            return Ok(left);
        };
        let right = self.additive(names, has_result)?;
        if left.kind != right.kind {
            return Err(invalid(format!(
                "contract rule compares {} with {}: {:?}",
                left.kind.name(),
                right.kind.name(),
                self.source
            )));
        }
        Ok(term(operator, TermType::Bool, vec![left, right]))
    }

    fn additive(&mut self, names: &BTreeMap<String, String>, has_result: bool) -> Result<Term> {
        let mut left = self.multiplicative(names, has_result)?;
        loop {
            let operator = if self.take("+") {
                "+"
            } else if self.take("-") {
                "-"
            } else {
                return Ok(left);
            };
            let right = self.multiplicative(names, has_result)?;
            require_int(&left)?;
            require_int(&right)?;
            left = term(operator, TermType::Int, vec![left, right]);
        }
    }

    fn multiplicative(&mut self, names: &BTreeMap<String, String>, has_result: bool) -> Result<Term> {
        let mut left = self.unary(names, has_result)?;
        loop {
            if !self.take("*") {
                return Ok(left);
            }
            let right = self.unary(names, has_result)?;
            require_int(&left)?;
            require_int(&right)?;
            left = term("*", TermType::Int, vec![left, right]);
        }
    }

    fn unary(&mut self, names: &BTreeMap<String, String>, has_result: bool) -> Result<Term> {
        if self.take("!") {
            let operand = self.unary(names, has_result)?;
            if operand.kind != TermType::Bool {
                return Err(invalid("contract rule operand must be Bool"));
            }
            return Ok(term("not", TermType::Bool, vec![operand]));
        }
        if self.take("-") {
            let operand = self.unary(names, has_result)?;
            require_int(&operand)?;
            return Ok(term("negate", TermType::Int, vec![operand]));
        }
        self.primary(names, has_result)
    }

    fn primary(&mut self, names: &BTreeMap<String, String>, has_result: bool) -> Result<Term> {
        if self.take("(") {
            let inner = self.disjunction(names, has_result)?;
            self.expect(")")?;
            return Ok(inner);
        }
        self.skip_spaces();
        let rest = &self.source[self.position..];
        if rest.starts_with("true") {
            self.position += 4;
            return Ok(literal_bool(true));
        }
        if rest.starts_with("false") {
            self.position += 5;
            return Ok(literal_bool(false));
        }
        if let Some(digits) = self.integer_literal() {
            return Ok(literal_int(digits));
        }
        let start = self.position;
        let mut end = start;
        while matches!(self.bytes.get(end), Some(byte) if byte.is_ascii_alphanumeric() || *byte == b'_')
        {
            end += 1;
        }
        if end == start {
            return Err(invalid(format!(
                "contract rule expected a value at offset {}: {:?}",
                start, self.source
            )));
        }
        let name = self.source[start..end].to_owned();
        self.position = end;
        if name == "result" {
            if !has_result {
                return Err(invalid("contract rule references result without a scalar result"));
            }
            return Ok(Term {
                kind: TermType::Int,
                value: json!({"op": "variable", "type": "Int", "name": "result"}),
            });
        }
        let Some(kind) = names.get(&name) else {
            return Err(invalid(format!(
                "contract rule operand {name:?} is not a scalar parameter"
            )));
        };
        Ok(Term {
            kind: if kind == "bool" { TermType::Bool } else { TermType::Int },
            value: json!({
                "op": "variable", "type": if kind == "bool" { "Bool" } else { "Int" },
                "name": name,
            }),
        })
    }

    fn integer_literal(&mut self) -> Option<i128> {
        self.skip_spaces();
        let start = self.position;
        let mut end = start;
        while matches!(self.bytes.get(end), Some(byte) if byte.is_ascii_digit()) {
            end += 1;
        }
        if end == start {
            return None;
        }
        if matches!(self.bytes.get(end), Some(byte) if byte.is_ascii_alphabetic() || *byte == b'_') {
            return None;
        }
        self.position = end;
        self.source[start..end].parse().ok()
    }
}

fn require_int(term: &Term) -> Result<()> {
    require_type(term, TermType::Int, "rule")
}

fn plain_binary(op: &str, left: Term, right: Term, kind: TermType) -> Result<Term> {
    require_type(&left, kind, "rule")?;
    require_type(&right, kind, "rule")?;
    Ok(term(op, kind, vec![left, right]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use llmlang_spg::{Manifest, STRUCTURE_LANGUAGE_VERSION};

    fn manifest() -> Manifest {
        Manifest {
            language_version: STRUCTURE_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: Default::default(),
        }
    }

    fn contract_with_rules(rules: &[(&str, &str, &str)]) -> StateContract {
        StateContract {
            hash: format!("sha256:{}", "a".repeat(64)),
            kind: state_contracts::StateContractKind::Structure,
            compatibility: "static".into(),
            roles: vec![RoleShape {
                name: "self".into(),
                fields: vec![("balance".into(), "i64".into())],
                struct_hash: Some(format!("sha256:{}", "b".repeat(64))),
            }],
            rules: rules
                .iter()
                .map(|(hash, kind, source)| {
                    (
                        format!("sha256:{hash}"),
                        kind.to_string(),
                        "operation_exit".to_string(),
                        Value::String(source.to_string()),
                    )
                })
                .collect(),
        }
    }

    #[test]
    fn lowers_and_type_checks_state_predicates() {
        let contract = contract_with_rules(&[("r1", "invariant", "self.balance >= 0")]);
        let term = predicate_ir(
            state_contracts::StateRuleKind::Invariant,
            "self.balance >= 0",
            &contract,
        )
        .unwrap();
        assert_eq!(term["op"], ">=");
        assert_eq!(term["args"][0]["name"], "self.balance");

        let transition = contract_with_rules(&[(
            "r1",
            "transition",
            "after.self.balance >= before.self.balance",
        )]);
        let term = predicate_ir(
            state_contracts::StateRuleKind::Transition,
            "after.self.balance >= before.self.balance + 1",
            &transition,
        )
        .unwrap();
        assert_eq!(term["args"][1]["op"], "+");
        assert_eq!(term["args"][1]["args"][0]["name"], "before.self.balance");
        assert_eq!(term["args"][0]["name"], "after.self.balance");

        // An invariant may not read the transition views.
        let error = predicate_ir(
            state_contracts::StateRuleKind::Invariant,
            "before.self.balance >= 0",
            &contract,
        )
        .unwrap_err();
        assert!(error.message.contains("transition-only"), "{}", error.message);
        // A transition must qualify with a view.
        let error = predicate_ir(
            state_contracts::StateRuleKind::Transition,
            "self.balance >= 0",
            &transition,
        )
        .unwrap_err();
        assert!(error.message.contains("before or after"), "{}", error.message);
        // Unknown roles, fields, and type mismatches are authoring errors.
        let error = predicate_ir(
            state_contracts::StateRuleKind::Invariant,
            "other.balance >= 0",
            &contract,
        )
        .unwrap_err();
        assert!(error.message.contains("no role"), "{}", error.message);
        let error = predicate_ir(
            state_contracts::StateRuleKind::Invariant,
            "self.balanc >= 0",
            &contract,
        )
        .unwrap_err();
        assert!(error.message.contains("no field"), "{}", error.message);
        let error = predicate_ir(
            state_contracts::StateRuleKind::Invariant,
            "self.balance",
            &contract,
        )
        .unwrap_err();
        assert!(error.message.contains("Bool"), "{}", error.message);
        let error = predicate_ir(
            state_contracts::StateRuleKind::Invariant,
            "self.balance && true",
            &contract,
        )
        .unwrap_err();
        assert!(error.message.contains("Bool"), "{}", error.message);
        // The totalized quotient shares the scalar profile's arithmetic.
        let term = predicate_ir(
            state_contracts::StateRuleKind::Invariant,
            "quotient(self.balance, 2) >= 0",
            &contract,
        )
        .unwrap();
        assert_eq!(term["op"], ">=");
        assert_eq!(term["args"][0]["op"], "quotient");
    }

    #[test]
    fn context_hashes_track_rules_and_footprints() {
        let package = Package {
            manifest: manifest(),
            tables: llmlang_spg::Tables::default(),
        };
        let writes = vec![json!({"path": "self.balance", "construction": false})];
        let mut reads = BTreeSet::new();
        reads.insert("self.balance".to_owned());
        let first = verification_context_hash(
            &package,
            format!("sha256:{}", "c".repeat(64)).as_str(),
            format!("sha256:{}", "b".repeat(64)).as_str(),
            format!("sha256:{}", "a".repeat(64)).as_str(),
            "rule-one",
            &["operation_exit"],
            &writes,
            &reads,
        )
        .unwrap();
        let same = verification_context_hash(
            &package,
            format!("sha256:{}", "c".repeat(64)).as_str(),
            format!("sha256:{}", "b".repeat(64)).as_str(),
            format!("sha256:{}", "a".repeat(64)).as_str(),
            "rule-one",
            &["operation_exit"],
            &writes,
            &reads,
        )
        .unwrap();
        assert_eq!(first, same);
        // A different rule or footprint invalidates the context.
        let other_rule = verification_context_hash(
            &package,
            format!("sha256:{}", "c".repeat(64)).as_str(),
            format!("sha256:{}", "b".repeat(64)).as_str(),
            format!("sha256:{}", "a".repeat(64)).as_str(),
            "rule-two",
            &["operation_exit"],
            &writes,
            &reads,
        )
        .unwrap();
        assert_ne!(first, other_rule);
        let mut wider_writes = writes.clone();
        wider_writes.push(json!({"path": "self.extra", "construction": false}));
        let wider = verification_context_hash(
            &package,
            format!("sha256:{}", "c".repeat(64)).as_str(),
            format!("sha256:{}", "b".repeat(64)).as_str(),
            format!("sha256:{}", "a".repeat(64)).as_str(),
            "rule-one",
            &["operation_exit"],
            &wider_writes,
            &reads,
        )
        .unwrap();
        assert_ne!(first, wider);
        let mut wider_reads = reads.clone();
        wider_reads.insert("self.extra".to_owned());
        let read_wider = verification_context_hash(
            &package,
            format!("sha256:{}", "c".repeat(64)).as_str(),
            format!("sha256:{}", "b".repeat(64)).as_str(),
            format!("sha256:{}", "a".repeat(64)).as_str(),
            "rule-one",
            &["operation_exit"],
            &writes,
            &wider_reads,
        )
        .unwrap();
        assert_ne!(first, read_wider);
    }

    #[test]
    fn revision_contracts_bind_attachments_and_domain_roles() {
        let structure = StateContract {
            hash: format!("sha256:{}", "1".repeat(64)),
            kind: state_contracts::StateContractKind::Structure,
            compatibility: "static".into(),
            roles: vec![RoleShape {
                name: "self".into(),
                fields: vec![("balance".into(), "i64".into())],
                struct_hash: Some(format!("sha256:{}", "b".repeat(64))),
            }],
            rules: Vec::new(),
        };
        let mut domain = structure.clone();
        let domain_hash = format!("sha256:{}", "2".repeat(64));
        domain.hash = domain_hash.clone();
        domain.kind = state_contracts::StateContractKind::Domain;
        let mut contracts = BTreeMap::new();
        contracts.insert(structure.hash.clone(), structure);
        contracts.insert(domain_hash.clone(), domain);
        let revision = format!("sha256:{}", "b".repeat(64));
        let bound = revision_contracts(
            &contracts,
            Some(contracts.keys().next().unwrap().as_str()),
            revision.as_str(),
        );
        // The attached structure contract and the domain role both bind.
        assert_eq!(bound.len(), 2, "{:?}", bound.iter().map(|c| &c.hash).collect::<Vec<_>>());
        // Without an attachment only the domain role binds.
        let bound = revision_contracts(&contracts, None, &revision);
        assert_eq!(bound.len(), 1);
        assert_eq!(bound[0].hash, domain_hash);
    }

    #[test]
    fn lowers_nested_state_paths() {
        let contract = StateContract {
            hash: format!("sha256:{}", "a".repeat(64)),
            kind: state_contracts::StateContractKind::Structure,
            compatibility: "static".into(),
            roles: vec![RoleShape {
                name: "self".into(),
                fields: vec![
                    ("inner.lower".into(), "i64".into()),
                    ("inner.upper".into(), "i64".into()),
                ],
                struct_hash: Some(format!("sha256:{}", "b".repeat(64))),
            }],
            rules: Vec::new(),
        };
        // A rule over a component path resolves to the canonical dotted
        // state path.
        let term = predicate_ir(
            state_contracts::StateRuleKind::Invariant,
            "self.inner.lower <= self.inner.upper",
            &contract,
        )
        .unwrap();
        assert_eq!(term["op"], "<=");
        assert_eq!(term["args"][0]["name"], "self.inner.lower");
        assert_eq!(term["args"][1]["name"], "self.inner.upper");
        let transition = predicate_ir(
            state_contracts::StateRuleKind::Transition,
            "after.self.inner.lower >= before.self.inner.lower",
            &contract,
        )
        .unwrap();
        assert_eq!(transition["args"][0]["name"], "after.self.inner.lower");
        // A path the shape does not declare is an authoring error.
        let error = predicate_ir(
            state_contracts::StateRuleKind::Invariant,
            "self.inner.mid >= 0",
            &contract,
        )
        .unwrap_err();
        assert!(error.message.contains("no field"), "{}", error.message);
        let error = predicate_ir(
            state_contracts::StateRuleKind::Invariant,
            "self.inner >= 0",
            &contract,
        )
        .unwrap_err();
        assert!(error.message.contains("no field"), "{}", error.message);
    }

    #[test]
    fn write_contract_pairs_cover_enclosing_revisions() {
        let contract_one = format!("sha256:{}", "1".repeat(64));
        let contract_two = format!("sha256:{}", "2".repeat(64));
        let mut contract_one_rules =
            contract_with_rules(&[("r1", "invariant", "self.balance >= 0")]);
        let mut contract_two_rules =
            contract_with_rules(&[("r2", "invariant", "self.balance >= 0")]);
        contract_one_rules.hash = contract_one.clone();
        contract_two_rules.hash = contract_two.clone();
        let contracts = BTreeMap::from([
            (contract_one.clone(), contract_one_rules),
            (contract_two.clone(), contract_two_rules),
        ]);
        let inner = format!("sha256:{}", "b".repeat(64));
        let outer = format!("sha256:{}", "c".repeat(64));
        let attached: BTreeMap<&str, &str> = BTreeMap::from([
            (inner.as_str(), contract_one.as_str()),
            (outer.as_str(), contract_two.as_str()),
        ]);
        let writes = vec![
            json!({"path": "self.balance", "struct": inner, "construction": false,
                   "enclosing": []}),
            json!({"path": "self.inner.balance", "struct": inner, "construction": false,
                   "enclosing": [outer]}),
        ];
        let pairs = write_contract_pairs(&contracts, &attached, &BTreeMap::new(), &writes);
        // Both writes charge the component contract; the nested write adds
        // the enclosing revision's contract.
        assert!(pairs.contains(&(inner.clone(), contract_one.clone())), "{pairs:?}");
        assert!(pairs.contains(&(outer.clone(), contract_two.clone())), "{pairs:?}");
        assert_eq!(pairs.len(), 2, "{pairs:?}");
    }

    /// Decode a staged structure context for the tracked-surface test: the
    /// same decode path [`super::records::structure_context`] uses, without
    /// a version catalog (bodies resolve declarations directly).
    fn context_of(package: &Package) -> Result<records::StructureContext> {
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
                package.tables["structure_types"][type_hash]
                    ["representation_requirements"]
                    .clone(),
            );
            context.declarations.insert(hash.clone(), declaration);
            context.owners.insert(hash.clone(), "nest".to_owned());
        }
        Ok(context)
    }

    /// Stage one declaration (C08 helper): authored payload with explicit
    /// parents and fields, default representation.
    fn stage_decl(package: &mut Package, authored: Value) -> Result<String> {
        let declaration = llmlang_spg::canonicalize_declaration(
            &package.manifest,
            &llmlang_spg::StructureCatalog::new(),
            &authored,
        )
        .map_err(|error| invalid(error.to_string()))?;
        let mut resolved = llmlang_spg::StructureResolver::new();
        resolved
            .insert_package(package)
            .map_err(|error| invalid(error.to_string()))?;
        Ok(package
            .stage_structure(&declaration, &json!({}), &resolved)
            .map_err(|error| invalid(error.to_string()))?
            .struct_impl_hash)
    }

    /// The staged inheritance closure: `mid.D { id }` (the shared base),
    /// `mid.B { parent d -> D, field b_extra }`, `mid.C { parent d -> D,
    /// field c_extra }`, and `mid.Child { parents left -> B, right -> C,
    /// field own }` — the acceptance diamond.
    fn inheritance_context() -> Result<(
        Package,
        records::StructureContext,
        BTreeMap<String, String>,
    )> {
        let package = &mut Package::empty(manifest());
        let authored = |name: &str, parents: Value, fields: Value| {
            json!({
                "name": name, "fields": fields, "parents": parents,
                "field_access": "open", "copy_policy": "structural",
            })
        };
        let base = stage_decl(
            package,
            authored("mid.D", json!([]), json!([{"name": "id", "type": "I64"}])),
        )?;
        let b = stage_decl(
            package,
            authored(
                "mid.B",
                json!([{"name": "d", "struct_impl_hash": base.clone()}]),
                json!([{"name": "b_extra", "type": "I64"}]),
            ),
        )?;
        let c = stage_decl(
            package,
            authored(
                "mid.C",
                json!([{"name": "d", "struct_impl_hash": base.clone()}]),
                json!([{"name": "c_extra", "type": "I64"}]),
            ),
        )?;
        let child = stage_decl(
            package,
            authored(
                "mid.Child",
                json!([
                    {"name": "left", "struct_impl_hash": b.clone()},
                    {"name": "right", "struct_impl_hash": c.clone()}
                ]),
                json!([{"name": "own", "type": "I64"}]),
            ),
        )?;
        let context = context_of(package)?;
        let names = BTreeMap::from([
            ("D".to_owned(), base),
            ("B".to_owned(), b),
            ("C".to_owned(), c),
            ("Child".to_owned(), child),
        ]);
        Ok((package.clone(), context, names))
    }

    #[test]
    fn tracked_surface_flattens_parent_chains() -> Result<()> {
        let (_, context, names) = inheritance_context()?;
        let base = &names["D"];
        let child = &names["Child"];
        // Contracts: the base carries a rule over `id`; the child carries an
        // enclosing rule over one inherited path and its own field.
        let base_contract = StateContract {
            hash: format!("sha256:{}", "1".repeat(64)),
            kind: state_contracts::StateContractKind::Structure,
            compatibility: "static".into(),
            roles: vec![RoleShape {
                name: "self".into(),
                fields: vec![("id".into(), "i64".into())],
                struct_hash: Some(base.clone()),
            }],
            rules: Vec::new(),
        };
        let child_contract = StateContract {
            hash: format!("sha256:{}", "2".repeat(64)),
            kind: state_contracts::StateContractKind::Structure,
            compatibility: "static".into(),
            roles: vec![RoleShape {
                name: "self".into(),
                fields: vec![
                    ("left.d.id".into(), "i64".into()),
                    ("right.d.id".into(), "i64".into()),
                    ("own".into(), "i64".into()),
                ],
                struct_hash: Some(child.clone()),
            }],
            rules: Vec::new(),
        };
        let contracts = BTreeMap::from([
            (base_contract.hash.clone(), base_contract),
            (child_contract.hash.clone(), child_contract),
        ]);
        let attached: BTreeMap<&str, &str> = BTreeMap::from([
            (base.as_str(), contracts.keys().next().unwrap().as_str()),
            (child.as_str(), contracts.keys().last().unwrap().as_str()),
        ]);
        validate_attached_shapes(&context, &contracts, &attached)?;
        let tracked = tracked_surface(&context, &contracts, &attached)?;
        // The child's surface flattens both inherited base chains under
        // their complete paths.
        let fields: Vec<String> = tracked[child]["fields"]
            .as_array()
            .unwrap()
            .iter()
            .map(|field| field["name"].as_str().unwrap().to_owned())
            .collect();
        assert!(fields.contains(&"left_d_id".to_owned()), "{fields:?}");
        assert!(fields.contains(&"right_d_id".to_owned()), "{fields:?}");
        assert!(fields.contains(&"own".to_owned()), "{fields:?}");
        // The component chains register every alias level, so the verifier
        // can walk nested places through the parents.
        let components = tracked[child]["components"].as_array().unwrap();
        let paths: Vec<Vec<String>> = components
            .iter()
            .map(|entry| {
                entry["path"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|part| part.as_str().unwrap().to_owned())
                    .collect()
            })
            .collect();
        assert!(paths.contains(&vec!["left".to_owned()]), "{paths:?}");
        assert!(
            paths.contains(&vec!["left".to_owned(), "d".to_owned()]),
            "{paths:?}"
        );
        assert!(paths.contains(&vec!["right".to_owned()]), "{paths:?}");
        assert!(
            paths.contains(&vec!["right".to_owned(), "d".to_owned()]),
            "{paths:?}"
        );
        Ok(())
    }

    #[test]
    fn inherited_path_writes_charge_leaf_and_enclosing_contracts() -> Result<()> {
        let (_, _context, names) = inheritance_context()?;
        let base = names["D"].clone();
        let b = names["B"].clone();
        let child = names["Child"].clone();
        let base_contract_hash = format!("sha256:{}", "1".repeat(64));
        let child_contract_hash = format!("sha256:{}", "2".repeat(64));
        let base_contract = StateContract {
            hash: base_contract_hash.clone(),
            kind: state_contracts::StateContractKind::Structure,
            compatibility: "static".into(),
            roles: vec![RoleShape {
                name: "self".into(),
                fields: vec![("id".into(), "i64".into())],
                struct_hash: Some(base.clone()),
            }],
            rules: Vec::new(),
        };
        let child_contract = StateContract {
            hash: child_contract_hash.clone(),
            kind: state_contracts::StateContractKind::Structure,
            compatibility: "static".into(),
            roles: vec![RoleShape {
                name: "self".into(),
                fields: vec![
                    ("left.d.id".into(), "i64".into()),
                    ("right.d.id".into(), "i64".into()),
                    ("own".into(), "i64".into()),
                ],
                struct_hash: Some(child.clone()),
            }],
            rules: Vec::new(),
        };
        let contracts = BTreeMap::from([
            (base_contract_hash.clone(), base_contract),
            (child_contract_hash.clone(), child_contract),
        ]);
        let attached: BTreeMap<&str, &str> = BTreeMap::from([
            (base.as_str(), base_contract_hash.as_str()),
            (child.as_str(), child_contract_hash.as_str()),
        ]);
        // A write to the inherited base path through the parent aliases: the
        // leaf owner is the base revision and the enclosing chain names the
        // parent and the child.
        let writes = vec![json!({
            "path": "self.left.d.id", "struct": base,
            "construction": false, "enclosing": [child, b],
        })];
        let pairs = write_contract_pairs(&contracts, &attached, &BTreeMap::new(), &writes);
        assert!(
            pairs.contains(&(base.clone(), base_contract_hash.clone())),
            "{pairs:?}"
        );
        assert!(
            pairs.contains(&(child.clone(), child_contract_hash.clone())),
            "{pairs:?}"
        );
        Ok(())
    }

    #[test]
    fn tracked_surface_flattens_component_paths() -> Result<()> {
        let mut package = Package::empty(manifest());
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
        let bounds = stage(
            &mut package,
            declaration(
                "nest.Bounds",
                json!([
                    {"name": "lower", "type": "I64"},
                    {"name": "upper", "type": "I64"},
                ]),
            ),
        )?;
        let box_revision = stage(
            &mut package,
            declaration(
                "nest.Box",
                json!([
                    {"name": "inner", "type": {"struct_impl_hash": bounds.clone()}},
                    {"name": "cap", "type": "I64"},
                ]),
            ),
        )?;
        let bounds_contract_hash = format!("sha256:{}", "1".repeat(64));
        let box_contract_hash = format!("sha256:{}", "2".repeat(64));
        let bounds_contract = StateContract {
            hash: bounds_contract_hash.clone(),
            kind: state_contracts::StateContractKind::Structure,
            compatibility: "static".into(),
            roles: vec![RoleShape {
                name: "self".into(),
                fields: vec![
                    ("lower".into(), "i64".into()),
                    ("upper".into(), "i64".into()),
                ],
                struct_hash: Some(bounds.clone()),
            }],
            rules: Vec::new(),
        };
        let box_contract = StateContract {
            hash: box_contract_hash.clone(),
            kind: state_contracts::StateContractKind::Structure,
            compatibility: "static".into(),
            roles: vec![RoleShape {
                name: "self".into(),
                fields: vec![("inner.lower".into(), "i64".into())],
                struct_hash: Some(box_revision.clone()),
            }],
            rules: Vec::new(),
        };
        let contracts = BTreeMap::from([
            (bounds_contract_hash.clone(), bounds_contract),
            (box_contract_hash.clone(), box_contract),
        ]);
        let attached: BTreeMap<&str, &str> = BTreeMap::from([
            (bounds.as_str(), bounds_contract_hash.as_str()),
            (box_revision.as_str(), box_contract_hash.as_str()),
        ]);
        let context = context_of(&package)?;
        validate_attached_shapes(&context, &contracts, &attached)?;
        let tracked = tracked_surface(&context, &contracts, &attached)?;
        // The component surface: its own two fields, no components.
        let bounds_fields: Vec<String> = tracked[&bounds]["fields"]
            .as_array()
            .unwrap()
            .iter()
            .map(|field| field["name"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(bounds_fields, vec!["lower", "upper"]);
        // The owner surface: its own dotted rule path, the component's two
        // fields flattened under `inner`, and its own untracked `cap` is
        // absent from the tracked surface.
        let box_fields: Vec<String> = tracked[&box_revision]["fields"]
            .as_array()
            .unwrap()
            .iter()
            .map(|field| field["name"].as_str().unwrap().to_owned())
            .collect();
        assert!(box_fields.contains(&"inner_lower".to_owned()), "{box_fields:?}");
        assert!(box_fields.contains(&"inner_upper".to_owned()), "{box_fields:?}");
        assert!(!box_fields.contains(&"cap".to_owned()), "{box_fields:?}");
        let components = tracked[&box_revision]["components"].as_array().unwrap();
        assert_eq!(components.len(), 1);
        assert_eq!(components[0]["path"], json!(["inner"]));
        assert_eq!(components[0]["struct"], json!(bounds));
        Ok(())
    }

    #[test]
    fn provided_rules_lower_scalar_operands() {
        // plain_predicate_ir accepts parameter names and `result` only.
        let mut names = BTreeMap::new();
        names.insert("amount".to_owned(), "i64".to_owned());
        let term = plain_predicate_ir("amount >= 0", &names, true).unwrap();
        assert_eq!(term["op"], ">=");
        let term = plain_predicate_ir("result == 0", &names, true).unwrap();
        assert_eq!(term["op"], "==");
        assert_eq!(term["args"][0]["name"], "result");
        let error = plain_predicate_ir("missing >= 0", &names, true).unwrap_err();
        assert!(error.message.contains("not a scalar parameter"), "{}", error.message);
        let error = plain_predicate_ir("result == 0", &names, false).unwrap_err();
        assert!(error.message.contains("without a scalar result"), "{}", error.message);
    }
}
