//! Production admission gate for resolved-call graph membership.
//!
//! Every call pin projected from a candidate's function bodies is admitted
//! only when an exact immutable authorized snapshot owns the callee
//! implementation row and the required function contract passes complete
//! membership either in that owning snapshot or — when the owning snapshot
//! does not stage the contract at all — in the caller candidate itself (the
//! caller-owned required contract authorizes the pin against a provider
//! implementation). The callee row always re-derives its implementation
//! identity against the same authoring inputs that produced it, and the
//! callee's declared target scope shares at least one registered build
//! target with the caller scope.
//! Pins come from two projections: the direct scalar pins
//! (`callee_impl_hash`, `required_contract_hash`) lowered from candidate
//! bodies, and the native resolved interface pins a native body's binding
//! catalog selects. Rows merged into the combined package lose their owning
//! snapshot, so attribution always consults the authorized snapshots, never
//! the merged table.

use super::{changes, native, obligations, scalar_source, validation, Package, Program, Result, ServerError};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// The authorized admission context for a candidate workspace: the candidate
/// program itself plus the dependency snapshots selected by its exact
/// manifest pins (exactly what
/// [`super::Server::dependencies_for_manifest`] returns, keyed by snapshot
/// ID). Direct-call membership is authorized against these snapshots because
/// the combined merge loses row ownership and legitimately admits equivalent
/// replicated rows.
///
/// `combine` is the production combined-package builder
/// ([`super::Server::combined_package`]). For any authorized snapshot it
/// returns exactly the package that snapshot's rows were validated against
/// when it was authored and when it was imported: the snapshot's own rows
/// merged with the pinned rows of its exact dependencies. The identity
/// re-derivation uses it instead of reconstructing those inputs.
pub(super) struct AuthorizedGraph<'a> {
    pub(super) local: &'a Program,
    pub(super) dependencies: &'a BTreeMap<String, &'a Program>,
    pub(super) combine: &'a dyn Fn(&Program) -> Result<Package>,
}

/// Lazily built admission context for one authorized snapshot. `package` is
/// the snapshot's own package view (its manifest resolves its rows); it
/// decides contract membership. `combined` is the snapshot's authoring-time
/// combined package, rebuilt only when a callee row's identity is
/// re-derived; `catalog` is the native interface catalog rebuilt only when
/// that row needs the linked native identity.
struct Snapshot<'a> {
    program: &'a Program,
    package: Package,
    combined: Option<Package>,
    catalog: Option<native::Catalog>,
    // One immutable owner per admission. Cache only successful derivations,
    // never caller compatibility or the result of admitting a whole edge.
    identities: BTreeSet<String>,
    contracts: BTreeSet<String>,
}

/// Authorize every resolved call pin against the exact authorized snapshots.
///
/// Contract: `authorized` supplies the candidate program and the dependency
/// snapshots resolved by its exact manifest pins; `combined` is the merged
/// package whose functions, contracts and obligations the graph actually
/// resolves. The pins come from two projections. First, each direct pin found
/// in a lowered candidate body (`callee_impl_hash`,
/// `required_contract_hash`). Second, each native resolved interface pin: a
/// native body's interface call resolved through the candidate's own binding
/// catalog to an exact implementation and required contract, using the same
/// [`native::resolved_calls`] mechanism the authoring path and obligation
/// derivation use. For each pin the validator requires an authorized snapshot
/// that owns the callee implementation row (local first, then dependencies in
/// snapshot ID order) and, for that same snapshot:
///
/// 1. owns the required contract with complete, identity-consistent rule
///    membership ([`changes::check_exact_function_contract`]), or — when the
///    snapshot does not stage that contract at all — the caller candidate
///    itself stages it with complete membership, so a caller-owned required
///    contract authorizes the pin against a provider implementation (rule
///    refined by owner decision, 2026-12-10). A contract staged by the
///    owning snapshot always passes complete membership there: the caller's
///    equivalent copy never masks a defective authorized row, and a contract
///    staged by neither the owner nor the caller is rejected with a
///    diagnostic naming both failed authorization sources;
/// 2. re-derives the callee row's implementation identity through the same
///    formulas and the same inputs the authoring path uses: the owning
///    snapshot's authoring-time combined package and its own native
///    interface catalog, including the foreign declaration identity and the
///    linked native identity. A callee row the candidate's own package-call
///    classification names ([`obligations::from_ir`] over the local package
///    view — the same derivation the authoring path consumes) is checked
///    against the authored source identity alone, because authoring commits
///    package-call caller rows to that identity and never derives a linked
///    native one for them (owner decision, 2026-12-10);
/// 3. declares a callee target scope compatible with the caller scope: both
///    match at least one registered build target.
///
/// Target compatibility is the target-unresolved form of the build-time
/// rule that the caller function and the selected callee implementation
/// must both match the requested pair (ADR-050). The gate has no resolved
/// target, so it does not require the callee to cover every target the
/// caller matches: a portable caller reaches a platform implementation
/// through its interface binding, and the binding selects a scope-matching
/// implementation for each requested target
/// ([`native::InterfaceBinding::select`]; another platform yields
/// `MissingImplementation`). For a direct pin the compatible pair is only a
/// necessary condition: exact direct calls stay limited to
/// platform-independent functions, which the resolved-call admission
/// ([`native::check_direct_target`]) enforces after this gate.
///
/// Equivalent rows replicated in several snapshots are admitted by any
/// qualifying owner; a unique owner is not required. A pin with no owner, an
/// owner whose staged required contract fails complete membership, an owner
/// and a caller that both fail to stage the required contract, an owner whose
/// callee identity no longer re-derives, or a callee scope that shares no
/// registered build target with the caller scope is rejected fail-closed
/// with one deterministic `ValidationFailed` diagnostic naming the pin and
/// the first rejection reason. Any rejection leaves the ChangeSet atomically
/// rejected without mutating the candidate workspace.
///
/// This is the server-side equivalent admission for historical production
/// FUNCTIONS rows (identity `llmlang-server-implementation-v1`). Canonical
/// `SemanticFunction` rows do not exist in production yet; when they do,
/// [`llmlang_spg::canonical_ast::build_exact_scalar_call_catalog`] provides
/// the AST-level catalog path and this validator keeps enforcing ownership,
/// contract membership and target-scope compatibility. Membership is not
/// call compatibility: `call_compatibility` obligations and their
/// verification remain unchanged.
pub(super) fn validate_call_membership(
    authorized: &AuthorizedGraph<'_>,
    combined: &Package,
) -> Result<()> {
    if authorized.local.manifest.language_version == llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION {
        // The exact-layout profile admits calls through its own exact
        // lowering; scalar catalog membership there remains future work.
        return Ok(());
    }
    let local_package = authorized.local.package();
    let (calls, package_calls) = obligations::from_ir(&local_package)?;
    let owners: Vec<&Program> = std::iter::once(authorized.local)
        .chain(authorized.dependencies.values().copied())
        .collect();
    let mut snapshots: Vec<Option<Snapshot>> = (0..owners.len()).map(|_| None).collect();
    for (caller, pins) in &calls {
        let caller_row = authorized.local.tables["functions"]
            .get(caller)
            .ok_or_else(|| validation("caller row disappeared from the candidate"))?;
        let caller_scope = llmlang_spg::target_scope(caller_row).map_err(validation)?;
        for call in pins {
            admit_pin(authorized, combined, &local_package, &owners, &mut snapshots, caller_scope, call, &package_calls)?;
        }
    }
    // ADR-073 package call references: the caller must declare the exact
    // package slot, the combined graph must resolve the retained
    // interface/contract/signature rows, and one authorized snapshot must own
    // the requirement with its committed signature/contract association.
    // A unified candidate declares its slots in its own IMPORTS table
    // (ADR-073); its manifest prohibits dependencies (R-1), so the declared
    // native-package libraries come from the admitted import rows.
    let unified_slots: BTreeSet<String> = if authorized.local.unified {
        llmlang_spg::unified_imports::from_rows(&authorized.local.tables["imports"], false)
            .map_err(validation)?
            .into_iter()
            .filter(|row| row.kind == llmlang_spg::unified_imports::ImportType::NativePackage)
            .map(|row| row.library)
            .collect()
    } else {
        BTreeSet::new()
    };
    // Each retained requirement has the same candidate slots, prototype
    // catalog and set of authorized owners throughout this invocation.
    let mut admitted_requirements = BTreeSet::new();
    for references in package_calls.values() {
        for reference in references {
            if admitted_requirements.contains(reference) {
                continue;
            }
            let declared = if authorized.local.unified {
                unified_slots.contains(&reference.package_slot)
            } else {
                authorized.local.manifest.dependencies.contains_key(&reference.package_slot)
            };
            if !declared {
                return Err(rejected_package(
                    reference,
                    "the caller does not declare the package import slot",
                ));
            }
            if !combined.tables["interfaces"].contains_key(&reference.required_interface_hash)
                || !combined.tables["contracts"].contains_key(&reference.required_contract_hash)
                || !combined.tables["function_signatures"]
                    .contains_key(&reference.function_signature_hash)
            {
                return Err(rejected_package(
                    reference,
                    "the combined graph does not resolve the required interface, contract and signature rows",
                ));
            }
            // A provider may expose a new revision with a refined contract.
            // Its selected prototype must still match the immutable call pin.
            if let Some(dependency) = authorized
                .dependencies
                .values()
                .find(|program| program.name == reference.package_slot)
            {
                let reject = |reason: &str| super::dependency_upgrade::rejected_prototype(
                    authorized.local, reference, dependency, rejected_package(reference, reason),
                );
                match declared_interface_signatures(dependency, &reference.qualified_interface) {
                    DeclaredInterfaceSignature::Absent if dependency.unified => {
                        return Err(reject("the selected dependency has no matching interface prototype"));
                    }
                    DeclaredInterfaceSignature::Absent => {}
                    DeclaredInterfaceSignature::Exact(signature) if signature == reference.function_signature_hash => {}
                    DeclaredInterfaceSignature::Exact(signature) => {
                        return Err(reject(&format!(
                            "the selected dependency declares signature {signature} for the referenced interface, which differs from the caller's pinned signature {}",
                            reference.function_signature_hash
                        )));
                    }
                    DeclaredInterfaceSignature::Ambiguous => {
                        return Err(reject(
                            "the selected dependency commits distinct signature identities for the referenced interface",
                        ));
                    }
                }
            }
            let mut first_rejection = None;
            let mut admitted = false;
            for (index, owner) in owners.iter().enumerate() {
                let snapshot = snapshots[index].get_or_insert_with(|| Snapshot::new(owner));
                match changes::exact_package_requirement_admission(&snapshot.package)(reference) {
                    Ok(()) => {
                        admitted = true;
                        break;
                    }
                    Err(error) if first_rejection.is_none() => {
                        first_rejection = Some(error.to_string())
                    }
                    Err(_) => {}
                }
            }
            if admitted {
                admitted_requirements.insert(reference);
            } else {
                let reason = first_rejection.unwrap_or_else(|| {
                    "no authorized snapshot owns the retained requirement".to_owned()
                });
                return Err(rejected_package(reference, &reason));
            }
        }
    }
    // Native resolved interface pins: the same owner attribution for the
    // implementation rows the candidate's binding catalog selects.
    validate_native_resolved_pins(authorized, combined, &local_package, &owners, &mut snapshots, &package_calls)
}

/// Read the selected public prototype. Ignore unselected historical revisions
/// and unrelated implementations that happen to share the public contract.
/// Historical providers have no declared prototype, so keep their witness check.
fn declared_interface_signatures(dependency: &Program, name: &str) -> DeclaredInterfaceSignature {
    let mut signatures = BTreeSet::new();
    for (identity, row) in &dependency.tables["interfaces"] {
        if row["name"].as_str() != Some(name) {
            continue;
        }
        if dependency.unified {
            if !dependency.tables["bindings"].values().any(|binding| binding["interface_hash"] == *identity) {
                continue;
            }
            let Ok(interface) = llmlang_spg::semantic_identity::UnifiedInterface::from_row(identity, row)
                else { return DeclaredInterfaceSignature::Absent };
            if !dependency.tables["function_signatures"].contains_key(&interface.function_signature_hash) {
                return DeclaredInterfaceSignature::Absent;
            }
            signatures.insert(interface.function_signature_hash);
            continue;
        }
        let Some(contract) = row["public_contract_hash"].as_str() else {
            continue;
        };
        for function in dependency.tables["functions"].values() {
            if function["provided_contract_hash"].as_str() == Some(contract) {
                if let Some(signature) = function["function_signature_hash"].as_str() {
                    signatures.insert(signature.to_owned());
                }
            }
        }
    }
    if signatures.is_empty() {
        return DeclaredInterfaceSignature::Absent;
    }
    let mut committed = signatures.into_iter();
    let first = committed.next().expect("nonempty");
    if committed.next().is_some() {
        return DeclaredInterfaceSignature::Ambiguous;
    }
    DeclaredInterfaceSignature::Exact(first)
}

enum DeclaredInterfaceSignature {
    Absent,
    Exact(String),
    Ambiguous,
}

/// Admit one resolved call pin: the merged graph the obligations and backend
/// resolve against must contain the pinned implementation before attribution,
/// and one authorized snapshot must own that implementation row with the
/// required contract admitted under the refined rule (complete membership in
/// the owning snapshot, or — when the owning snapshot does not stage the
/// contract at all — complete membership in the caller's own `local_package`),
/// a re-derivable callee identity and target-scope compatibility with the
/// caller. `package_calls` is the candidate's own package-call classification
/// ([`obligations::from_ir`] over the local package view); it identifies
/// pinned callee rows whose identity the authoring path commits to the
/// authored source alone. `Err` rejects the pin fail-closed with one
/// deterministic diagnostic naming it and the first rejection reason.
fn admit_pin<'a>(
    authorized: &AuthorizedGraph<'_>,
    combined: &Package,
    local_package: &Package,
    owners: &[&'a Program],
    snapshots: &mut [Option<Snapshot<'a>>],
    caller_scope: (&str, &str),
    call: &obligations::ResolvedCall,
    package_calls: &obligations::PackageCallsByCaller,
) -> Result<()> {
    if !combined.tables["functions"].contains_key(&call.callee_impl_hash) {
        return Err(rejected(
            call,
            "the combined graph does not resolve the pinned implementation",
        ));
    }
    let mut first_rejection = None;
    for (index, owner) in owners.iter().enumerate() {
        let Some(row) = owner.tables["functions"].get(&call.callee_impl_hash) else {
            continue;
        };
        let snapshot = snapshots[index].get_or_insert_with(|| Snapshot::new(owner));
        match snapshot.admit(authorized, local_package, row, caller_scope, call, package_calls)? {
            None => return Ok(()),
            Some(reason) if first_rejection.is_none() => first_rejection = Some(reason),
            Some(_) => {}
        }
    }
    let reason = first_rejection
        .unwrap_or_else(|| "no authorized snapshot owns the pinned implementation".to_owned());
    Err(rejected(call, &reason))
}

/// ADR-073 native resolved interface pins: an interface call in a native body
/// resolves through the caller's own binding catalog to an exact implementation
/// row and required contract. Those pins are invisible to the lowered-body scan
/// above (native bodies stay plain source), so the gate resolves them with the
/// same production mechanism the authoring path and obligation derivation use —
/// [`native::resolved_calls`] over catalogs rebuilt exactly like
/// [`super::Server::native_catalogs`] — and attributes every resolved pin
/// through the same owner admission as a direct pin. `package_calls` holds the
/// candidate's package-call callers as classified once by
/// [`obligations::from_ir`] from the candidate's own package view; their rows
/// are excluded here because their package call references stay
/// provider-unresolved and were admitted by the package-call branch above.
/// Resolution runs last so the direct-pin and package-call diagnostics keep
/// their historical precedence, and only when the candidate actually has
/// native rows, so pure scalar candidates pay nothing.
fn validate_native_resolved_pins<'a>(
    authorized: &AuthorizedGraph<'_>,
    combined: &Package,
    local_package: &Package,
    owners: &[&'a Program],
    snapshots: &mut [Option<Snapshot<'a>>],
    package_calls: &obligations::PackageCallsByCaller,
) -> Result<()> {
    // The candidate's native rows: the exact branch condition of the resolved
    // call obligation derivation (non-C-import, non-package-call, non-scalar),
    // with the package-call classification taken from the candidate's own
    // lowered view, never from the merged graph.
    let mut native_rows = Vec::new();
    for (implementation, row) in &authorized.local.tables["functions"] {
        if combined.c_import(row).map_err(validation)?.is_some() {
            continue;
        }
        // A unified foreign declaration has no resolvable native pins in
        // this profile: the concrete target ABI and the selected artifact
        // belong to native-library resolution (ADR-073, 040+).
        if super::unified_source::is_foreign_row(combined, row) {
            continue;
        }
        if package_calls.contains_key(implementation) {
            continue;
        }
        // A unified-profile row has no source text: its exact call pins were
        // already admitted from the AST above, and there is no interface
        // resolution to rebuild from a lowered body.
        if super::unified_source::is_unified_row(combined, row) {
            continue;
        }
        if scalar_source::supported_signature(combined, row) {
            continue;
        }
        native_rows.push(row);
    }
    if native_rows.is_empty() {
        return Ok(());
    }
    // Rebuild the resolved-call inputs exactly like the obligation derivation:
    // every authorized candidate contributes its syscall contract registry and
    // its own binding catalog merged with its declared dependency pins, keyed
    // by implementation identity with local rows taking precedence.
    let mut bindings = native::CallBindings::default();
    bindings.cleanup_owners = super::Server::selected_owners(
        authorized.local, combined, authorized.dependencies,
    )?;
    for candidate in std::iter::once(authorized.local).chain(authorized.dependencies.values().copied()) {
        bindings.syscall_contracts.insert(
            &candidate.tables["functions"], &candidate.tables["contract_rules"],
        )?;
        let catalog = std::sync::Arc::new(owning_catalog(authorized, candidate)?);
        for implementation in candidate.tables["functions"].keys() {
            bindings.interfaces
                .entry(implementation.clone())
                .or_insert_with(|| catalog.clone());
        }
    }
    let mut resolved = Vec::new();
    for row in &native_rows {
        let caller_scope = llmlang_spg::target_scope(row).map_err(validation)?;
        let pins = native::resolved_calls(authorized.local.name.as_str(), combined, row, &bindings)?;
        if !pins.is_empty() {
            resolved.push((caller_scope, pins));
        }
    }
    for (caller_scope, pins) in &resolved {
        for call in pins {
            admit_pin(authorized, combined, local_package, owners, snapshots, *caller_scope, call, package_calls)?;
        }
    }
    Ok(())
}

fn rejected(call: &obligations::ResolvedCall, reason: &str) -> ServerError {
    validation(format!(
        "call membership rejected for callee {} with required contract {}: {reason}",
        call.callee_impl_hash, call.required_contract_hash,
    ))
}

fn rejected_package(
    reference: &llmlang_spg::canonical_ast::PackageCall,
    reason: &str,
) -> ServerError {
    validation(format!(
        "package call membership rejected for interface {} in package slot {}: {reason}",
        reference.qualified_interface, reference.package_slot,
    ))
}

impl<'a> Snapshot<'a> {
    fn new(program: &'a Program) -> Self {
        Self {
            program, package: program.package(), combined: None, catalog: None,
            identities: BTreeSet::new(), contracts: BTreeSet::new(),
        }
    }

    /// Admit one pinned callee row owned by this snapshot. `local_package` is
    /// the caller candidate's own package view: it authorizes the required
    /// contract when this snapshot does not stage the contract at all.
    /// `package_calls` is the candidate's own package-call classification; a
    /// callee row it names is admitted on the authored identity alone.
    /// `Ok(None)` authorizes the pin; `Ok(Some(reason))` rejects it with a
    /// deterministic reason; `Err` is a hard admission failure.
    fn admit(
        &mut self,
        authorized: &AuthorizedGraph<'_>,
        local_package: &Package,
        row: &Value,
        caller_scope: (&str, &str),
        call: &obligations::ResolvedCall,
        package_calls: &obligations::PackageCallsByCaller,
    ) -> Result<Option<String>> {
        if let Err(error) = self.contract(&call.required_contract_hash) {
            if self.package.tables["contracts"].contains_key(&call.required_contract_hash) {
                // The owning snapshot stages the contract row, so its
                // defective membership is an authorized-snapshot corruption
                // signal that stays fail-closed: the caller's equivalent copy
                // never masks it.
                return Ok(Some(format!(
                    "owning snapshot {} does not admit the required contract: {error}",
                    self.label(),
                )));
            }
            // The owning snapshot does not stage the required contract: the
            // caller candidate's own complete contract authorizes the
            // requirement (refined by owner decision, 2026-12-10).
            if let Err(caller_error) =
                changes::check_exact_function_contract(local_package, &call.required_contract_hash)
            {
                return Ok(Some(format!(
                    "the required contract belongs neither to the owning snapshot {} ({error}) nor to the caller ({caller_error})",
                    self.label(),
                )));
            }
        }
        let package_call_caller = package_calls.contains_key(&call.callee_impl_hash);
        if let Err(error) = self.callee_identity(authorized, &call.callee_impl_hash, row, package_call_caller) {
            return Ok(Some(format!(
                "owning snapshot {} does not re-derive the callee identity: {error}",
                self.label(),
            )));
        }
        let callee_scope = llmlang_spg::target_scope(row).map_err(validation)?;
        if !compatible(callee_scope, caller_scope) {
            return Ok(Some(format!(
                "owning snapshot {} callee scope ({:?}, {:?}) shares no registered build target with the caller scope ({:?}, {:?})",
                self.label(), callee_scope.0, callee_scope.1, caller_scope.0, caller_scope.1,
            )));
        }
        Ok(None)
    }

    fn contract(&mut self, hash: &str) -> Result<()> {
        if !self.contracts.contains(hash) {
            super::run_timing::measure("admission", "derive owner contract", || {
                changes::check_exact_function_contract(&self.package, hash)
            })?;
            self.contracts.insert(hash.to_owned());
        } else {
            return super::run_timing::measure("admission", "reuse owner contract", || Ok(()));
        }
        Ok(())
    }

    /// Re-derive the callee row identity exactly like the authoring path
    /// ([`super::Server::derive_call_rows`]): the foreign declaration
    /// identity, the server function identity formula, or the linked native
    /// identity for rows outside the scalar proof fragment.
    ///
    /// A row the candidate's own package-call classification names
    /// (`package_call_caller`, from [`obligations::from_ir`] over the
    /// candidate's own package view — the same derivation the authoring path
    /// consumes) is checked against the authored source identity alone: the
    /// authoring path never derives a linked native identity for package-call
    /// caller rows, and deriving one here would reject a valid row because
    /// the linked derivation cannot resolve the provider-unresolved qualified
    /// spellings (owner decision, 2026-12-10). An identity mismatch still
    /// refuses the row.
    ///
    /// Every input is the authoring input. The lookups run against the
    /// owning snapshot's authoring-time combined package — its own rows plus
    /// the pinned rows of its exact dependencies, built by the same
    /// [`super::Server::combined_package`] that validated the row when the
    /// snapshot was authored and imported — and the linked identity uses the
    /// snapshot's owning catalog. A body that references a dependency's
    /// constant, structure, implementation or domain contract therefore
    /// resolves exactly as it did when the identity was computed. The
    /// snapshot's own package view cannot resolve those rows: deriving
    /// against it rejected legitimate published providers whose bodies use
    /// dependency constants (Required CI run 48600937794). Fail-closed is
    /// unchanged: with the honest inputs a row whose content no longer
    /// matches its stored identity still fails.
    fn callee_identity(
        &mut self,
        authorized: &AuthorizedGraph<'_>,
        implementation: &str,
        row: &Value,
        package_call_caller: bool,
    ) -> Result<()> {
        if self.combined.is_none() {
            self.combined = Some((authorized.combine)(self.program)?);
        }
        let package = self.combined.as_ref().expect("combined owner package");
        // A unified-profile row re-derives its ADR-074 identity through the
        // shared semantic function validation; the historical server
        // formula never sees a unified row (rules R-3 and R-5). The foreign
        // declaration envelope is a unified row of the same identity rules.
        if super::unified_source::is_unified_row(package, row)
            || super::unified_source::is_foreign_row(package, row)
        {
            if !self.identities.contains(implementation) {
                super::run_timing::measure("admission", "derive unified callee", || {
                    llmlang_spg::semantic_identity::SemanticFunction::from_row(implementation, row)
                        .map_err(validation)
                })?;
                self.identities.insert(implementation.to_owned());
            } else {
                return super::run_timing::measure("admission", "reuse unified callee", || Ok(()));
            }
            return Ok(());
        }
        let signature = package.function_signature(row).map_err(validation)?;
        let contract = row["provided_contract_hash"]
            .as_str()
            .ok_or_else(|| validation("missing provided contract"))?;
        if let Some(import) = package.c_import(row).map_err(validation)? {
            if changes::foreign_identity(
                &signature.typed, import, contract, row.get("c_import").is_some(),
            )? != implementation
            {
                return Err(validation("C import implementation identity mismatch"));
            }
            return Ok(());
        }
        let authored = changes::function_identity(
            &signature.typed, &row["canonical_body"], contract,
            llmlang_spg::target_scope(row).map_err(validation)?,
        )?;
        if package_call_caller {
            if authored != implementation {
                return Err(validation("function source identity mismatch"));
            }
            return Ok(());
        }
        if scalar_source::supported_signature(package, row) {
            if authored != implementation {
                return Err(validation("function source identity mismatch"));
            }
            return Ok(());
        }
        if self.catalog.is_none() {
            self.catalog = Some(owning_catalog(authorized, self.program)?);
        }
        let catalog = self.catalog.as_ref().expect("rebuilt native catalog");
        let linked = native::implementation_identity(self.program.name.as_str(), package, row, catalog)?;
        if authored != implementation && linked != implementation {
            return Err(validation("function source or interface identity mismatch"));
        }
        Ok(())
    }

    fn label(&self) -> String {
        match self.program.selection.binding_version.as_deref() {
            Some(version) => format!("{} at {version}", self.program.name),
            None => format!("{} (candidate)", self.program.name),
        }
    }
}

/// Rebuild the owning snapshot's native interface catalog exactly like the
/// authoring path merges it: the snapshot's own bindings followed by the
/// catalogs of its declared dependency pins, resolved inside the authorized
/// graph.
fn owning_catalog(authorized: &AuthorizedGraph<'_>, program: &Program) -> Result<native::Catalog> {
    let mut catalog = super::Server::native_catalog(program)?;
    for (name, version) in &program.manifest.dependencies {
        let dependency = authorized
            .dependencies
            .values()
            .copied()
            .find(|candidate| {
                candidate.name == *name
                    && candidate.selection.binding_version.as_deref() == Some(version.as_str())
            })
            .ok_or_else(|| {
                validation(format!("dependency {name} at {version} is outside the authorized graph"))
            })?;
        for (name, binding) in super::Server::native_catalog(dependency)? {
            if catalog.insert(name, binding).is_some() {
                return Err(validation("ambiguous native dependency interface"));
            }
        }
    }
    Ok(catalog)
}

/// A callee scope is compatible with a caller scope when both match at
/// least one registered build target. This is the target-unresolved form of
/// the two build-time checks (`require_function_target` on the caller,
/// `target_matches` on the implementation inside
/// [`native::InterfaceBinding::select`]): for the requested pair, the caller
/// function and the selected callee implementation must both match it.
///
/// Membership has no resolved target, so subsumption — the callee matching
/// every target the caller matches — would be the wrong rule: it rejects the
/// portable caller that reaches a platform implementation through its
/// binding, which is exactly how ADR-050 binds target-specific
/// implementations (the shipped stdlib binds `stdlib.io.stdout` to an
/// x86_64/linux and an aarch64/macos implementation). Disjoint scopes share
/// no requested pair and stay rejected.
fn compatible(callee: (&str, &str), caller: (&str, &str)) -> bool {
    llmlang_spg::BUILD_TARGETS.iter().copied().any(|target| {
        llmlang_spg::target_matches(caller, target) && llmlang_spg::target_matches(callee, target)
    })
}

#[cfg(test)]
mod scope_tests {
    use super::compatible;

    #[test]
    fn compatible_scopes_share_a_registered_build_target() {
        // A platform callee is compatible with a portable caller and with a
        // caller on the same platform.
        assert!(compatible(("x86_64", "linux"), ("", "")));
        assert!(compatible(("x86_64", "linux"), ("x86_64", "linux")));
        assert!(compatible(("x86_64", "linux"), ("x86_64", "")));
        assert!(compatible(("x86_64", "linux"), ("", "linux")));
        assert!(compatible(("", ""), ("aarch64", "macos")));
        // Disjoint scopes share no registered build target.
        assert!(!compatible(("x86_64", "linux"), ("aarch64", "macos")));
        assert!(!compatible(("aarch64", "linux"), ("x86_64", "linux")));
        assert!(!compatible(("", "macos"), ("", "linux")));
        assert!(!compatible(("", "linux"), ("x86_64", "windows")));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{PackageMetadata, Server, snapshot_id, write_atomic};
    use serde_json::json;
    use std::fs::Permissions;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    fn state_directory() -> tempfile::TempDir {
        tempfile::Builder::new()
            .permissions(Permissions::from_mode(0o700))
            .tempdir()
            .unwrap()
    }
    /// Author the provider rows through the production apply path in a local
    /// workspace, then save the resulting snapshot to disk with the package
    /// metadata the publication writes. The verification backend that
    /// normally confirms this snapshot in CI is not exercised here; the
    /// saved package feeds the real production `import_package` path.
    fn publish_provider(dir: &Path, version: &str, restrict_target: bool) -> (String, (String, String)) {
        let mut server = Server::open(dir).unwrap();
        let workspace = server.call("create_package", json!({
            "name": "membership_providers",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
        })).unwrap();
        let mut function = json!({
            "op": "put_function", "id": "bounded", "signature": "() -> I32",
            "canonical_body": "{ return 37i32; }",
            "provided_contract": {"local": "provided"},
        });
        let mut bind = json!({
            "op": "bind", "interface": {"local": "bounded_api"},
            "implementation": {"local": "bounded"}, "expected_implementation": null,
        });
        if restrict_target {
            function["arch"] = json!("x86_64");
            function["os"] = json!("linux");
            bind["arch"] = json!("x86_64");
            bind["os"] = json!("linux");
        }
        let changed = server.call("apply_change_set", json!({
            "workspace_id": workspace["workspace_id"], "expected_revision": 0,
            "idempotency_key": format!("membership-provider-{version}"),
            "operations": [
                {"op": "set_version", "version": version, "expected_version": null},
                {"op": "put_contract", "id": "provided",
                 "rules": [{"kind": "ensures", "predicate": "result == 37"}]},
                {"op": "put_contract", "id": "public",
                 "rules": [{"kind": "ensures", "predicate": "result >= 0"}]},
                function,
                {"op": "put_interface", "id": "bounded_api", "name": "membership_providers.bounded",
                 "public_contract": {"local": "public"}},
                bind,
            ],
        })).unwrap();
        let pins = (
            changed["identities"]["bounded"].as_str().unwrap().to_owned(),
            changed["identities"]["public"].as_str().unwrap().to_owned(),
        );
        let workspace_id = workspace["workspace_id"].as_str().unwrap().to_owned();
        let program = server.state.workspaces[&workspace_id].program.clone();
        let path = dir.join("packages").join("membership_providers").join(version);
        std::fs::create_dir_all(path.parent().expect("package parent directory")).unwrap();
        llmlang_spg::save(&path, &program.package(), llmlang_spg::SaveOptions::default()).unwrap();
        write_atomic(&path.join("package.json"), &PackageMetadata {
            name: program.name.clone(),
            selection: program.selection.clone(),
            snapshot_id: snapshot_id(&program).unwrap(),
        }).unwrap();
        (path.to_string_lossy().into_owned(), pins)
    }

    /// Save a staged candidate exactly as `import_package` reads it: the
    /// package tables next to the publication metadata, without running the
    /// verification backend (as in `publish_provider`).
    fn save_published(
        dir: &Path, server: &Server, workspace_id: &str, name: &str, version: &str,
    ) -> String {
        let program = server.state.workspaces[workspace_id].program.clone();
        let path = dir.join("packages").join(name).join(version);
        std::fs::create_dir_all(path.parent().expect("package parent directory")).unwrap();
        llmlang_spg::save(&path, &program.package(), llmlang_spg::SaveOptions::default()).unwrap();
        write_atomic(&path.join("package.json"), &PackageMetadata {
            name: program.name.clone(),
            selection: program.selection.clone(),
            snapshot_id: snapshot_id(&program).unwrap(),
        }).unwrap();
        path.to_string_lossy().into_owned()
    }

    /// Publish the constants-only dependency of the native provider below.
    /// It owns the enum the provider's body references, like the published
    /// stdlib owns `IoError` for the `stdio_cleanup_probe` fixture.
    fn publish_enum_owner(dir: &Path) -> String {
        let mut server = Server::open(dir).unwrap();
        let workspace = server.call("create_package", json!({
            "name": "membership_enums",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
        })).unwrap();
        server.call("apply_change_set", json!({
            "workspace_id": workspace["workspace_id"], "expected_revision": 0,
            "idempotency_key": "membership-enum-owner",
            "operations": [
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_enum", "id": "errors", "name": "membership_enums.IoError",
                 "copy_policy": "copyable",
                 "variants": [{"name": "Unsupported", "payload": []}, {"name": "Closed", "payload": []}]},
            ],
        })).unwrap();
        save_published(dir, &server, workspace["workspace_id"].as_str().unwrap(),
            "membership_enums", "1")
    }

    /// Publish a native provider whose body references an enum its dependency
    /// owns, the Required CI run 48600937794 `stdio_cleanup_probe` pattern:
    /// the authored `constant::membership_enums::IoError::…` spellings lower
    /// to `Constant_<pin>::…` paths whose constant rows live only in the
    /// dependency. Authoring admitted the body through the production apply
    /// path, and the import below revalidates the saved snapshot.
    fn publish_native_constant_provider(dir: &Path, enums: &str) -> String {
        let mut server = Server::open(dir).unwrap();
        let enums = server.call("import_package", json!({"path": enums})).unwrap();
        let workspace = server.call("create_package", json!({
            "name": "membership_native_providers",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
        })).unwrap();
        server.call("apply_change_set", json!({
            "workspace_id": workspace["workspace_id"], "expected_revision": 0,
            "idempotency_key": "membership-native-constant-provider",
            "operations": [
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": "provided", "rules": []},
                {"op": "put_contract", "id": "public",
                 "rules": [{"kind": "ensures", "predicate": "result >= 0"}]},
                {"op": "pin_dependency", "name": "membership_enums",
                 "version": enums["version"], "expected_version": null},
                {"op": "put_function", "id": "probe", "signature": "(explicit: Bool) -> I32",
                 "canonical_body": NATIVE_CONSTANT_BODY, "provided_contract": {"local": "provided"}},
                {"op": "put_interface", "id": "probe_api", "name": "membership_native_providers.probe",
                 "public_contract": {"local": "public"}},
                {"op": "bind", "interface": {"local": "probe_api"},
                 "implementation": {"local": "probe"}, "expected_implementation": null},
            ],
        })).unwrap();
        save_published(dir, &server, workspace["workspace_id"].as_str().unwrap(),
            "membership_native_providers", "1")
    }

    const NATIVE_CONSTANT_BODY: &str = "{
    if explicit { return 1i32; }
    let outcome = Err(constant::membership_enums::IoError::Unsupported);
    match outcome {
        Ok(value) => value,
        Err(constant::membership_enums::IoError::Unsupported) => -1i32,
        Err(_) => -2i32,
    }
}";

    /// Import a published provider into the consumer, create the consumer
    /// workspace, stage the dependency pin and the goal contract, and return
    /// the revision scope, workspace ID and staged goal contract hash.
    fn stage_consumer(
        consumer: &mut Server, package_path: &str, goal_rules: Value,
    ) -> (Value, String, String) {
        let workspace = consumer.call("create_package", json!({
            "name": "membership_consumer",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
        })).unwrap();
        let imported = consumer.call("import_package", json!({"path": package_path})).unwrap();
        let version = imported["version"].as_str().unwrap().to_owned();
        let changed = consumer.call("apply_change_set", json!({
            "workspace_id": workspace["workspace_id"], "expected_revision": 0,
            "idempotency_key": format!("membership-consumer-goal-{}", workspace["workspace_id"]),
            "operations": [
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "pin_dependency", "name": "membership_providers",
                 "version": version, "expected_version": null},
                {"op": "put_contract", "id": "goal", "rules": [goal_rules]},
            ],
        })).unwrap();
        let workspace_id = workspace["workspace_id"].as_str().unwrap().to_owned();
        let goal = changed["identities"]["goal"].as_str().unwrap().to_owned();
        (json!({"workspace_id": workspace_id, "expected_revision": changed["revision"]}),
            workspace_id, goal)
    }

    fn caller_operations(body: String, goal: &str) -> Vec<Value> {
        // Staged rows from an earlier change set are referenced by their
        // resolved identity, never by their authoring local ID.
        vec![
            json!({"op": "put_function", "id": "probe", "signature": "() -> I32",
                "canonical_body": body, "provided_contract": goal}),
            json!({"op": "put_interface", "id": "probe_api", "name": "membership_consumer.probe",
                "public_contract": goal}),
            json!({"op": "bind", "interface": {"local": "probe_api"},
                "implementation": {"local": "probe"}, "expected_implementation": null}),
        ]
    }

    /// Stage a native caller whose provided contract differs from the provider
    /// interface's public contract, so the merged requirement catalog retains
    /// no association for the qualified spelling and the call keeps the
    /// historical native resolution through the binding catalog.
    fn native_caller_operations(body: String) -> Vec<Value> {
        vec![
            json!({"op": "put_contract", "id": "caller_provided", "rules": []}),
            json!({"op": "put_function", "id": "probe", "signature": "() -> I32",
                "canonical_body": body, "provided_contract": {"local": "caller_provided"}}),
            json!({"op": "put_interface", "id": "probe_api", "name": "membership_consumer.probe",
                "public_contract": {"local": "caller_provided"}}),
            json!({"op": "bind", "interface": {"local": "probe_api"},
                "implementation": {"local": "probe"}, "expected_implementation": null}),
        ]
    }

    /// Restrict the caller function and its public binding of `operations`
    /// to `scope`. A binding must preserve every nonempty target field of
    /// its implementation (ADR-050).
    fn scoped(mut operations: Vec<Value>, (arch, os): (&str, &str)) -> Vec<Value> {
        for operation in &mut operations {
            if matches!(operation["op"].as_str(), Some("put_function" | "bind")) {
                operation["arch"] = json!(arch);
                operation["os"] = json!(os);
            }
        }
        operations
    }

    /// The revision of a workspace as the last inspect_workspace reports it.
    fn workspace_revision(consumer: &mut Server, workspace_id: &str) -> Value {
        consumer.call("inspect_workspace", json!({"workspace_id": workspace_id}))
            .unwrap()["revision"].clone()
    }

    fn provider_snapshot_id(consumer: &Server) -> String {
        consumer.state.snapshots.iter()
            .find(|(_, program)| program.name == "membership_providers")
            .map(|(id, _)| id.clone())
            .expect("imported provider snapshot")
    }

    /// The e2e cross-package direct-pin scenario: the caller pins a callee
    /// and its required contract from one provider snapshot, so the
    /// membership gate admits the change set.
    #[test]
    fn cross_package_direct_pin_passes_membership() {
        let provider_dir = state_directory();
        let (_path, (callee, required)) = publish_provider(provider_dir.path(), "1", false);
        let consumer_dir = state_directory();
        let mut consumer = Server::open(consumer_dir.path()).unwrap();
        let goal = json!({"kind": "ensures", "predicate": "result >= 0"});
        let (scope, workspace_id, goal) =
            stage_consumer(&mut consumer, &_path, goal);
        // Equivalent contract rows share identity, so the locally staged goal
        // equals the provider public contract the caller requires.
        assert_eq!(goal, required);
        let body = format!(r#"{{ return call("{callee}", "{required}"); }}"#);
        let changed = consumer.call("apply_change_set", json!({
            "workspace_id": workspace_id, "expected_revision": scope["expected_revision"],
            "idempotency_key": "membership-consumer-caller",
            "operations": caller_operations(body, &goal),
        })).unwrap();
        assert_eq!(changed["revision"], scope["expected_revision"].as_u64().unwrap() + 1);
        assert!(changed["identities"]["probe"].is_string());
    }

    /// The caller-owned required contract authorizes a direct pin against a
    /// provider implementation (refined by owner decision, 2026-12-10): the
    /// contract is staged only in the caller candidate and passes complete
    /// membership there, so the owning provider snapshot — which never staged
    /// that contract — does not block the change set, and apply and verify
    /// both proceed. The ruled caller-only contract keeps a distinct identity
    /// from every provider contract and makes the scalar callee a proof
    /// obligation, so a toolchain-equipped environment verifies the revision
    /// outright, while a toolchain-less environment reports only the pinned
    /// Boogie availability probe — never a membership or authoring rejection.
    #[test]
    fn own_contract_authorizes_pin_against_provider_implementation() {
        let provider_dir = state_directory();
        let (_path, (callee, required)) = publish_provider(provider_dir.path(), "1", false);
        let consumer_dir = state_directory();
        let mut consumer = Server::open(consumer_dir.path()).unwrap();
        let goal = json!({"kind": "ensures", "predicate": "result <= 100"});
        let (scope, workspace_id, goal) = stage_consumer(&mut consumer, &_path, goal);
        // The goal contract shares no identity with any provider contract, so
        // only the caller candidate stages it.
        assert_ne!(goal, required);
        let body = format!(r#"{{ return call("{callee}", "{goal}"); }}"#);
        let changed = consumer.call("apply_change_set", json!({
            "workspace_id": workspace_id, "expected_revision": scope["expected_revision"],
            "idempotency_key": "membership-consumer-own-contract",
            "operations": caller_operations(body, &goal),
        })).unwrap();
        assert_eq!(changed["revision"], scope["expected_revision"].as_u64().unwrap() + 1);
        assert!(changed["identities"]["probe"].is_string());
        let verified = consumer.call("verify_workspace", json!({
            "workspace_id": workspace_id, "expected_revision": changed["revision"],
        })).unwrap();
        let report = &verified["report"];
        assert!(report["failures"].as_array().is_none_or(|failures| failures.is_empty()), "{verified}");
        assert!(
            report["ok"] == json!(true)
                || report["report"]["diagnostic"].as_str().is_some_and(|diagnostic| {
                    diagnostic.contains("scalar verification requires Boogie")
                }),
            "{verified}",
        );
    }

    /// A required contract staged nowhere in the authorized graph — neither
    /// in the owning provider snapshot nor in the caller candidate — fails
    /// the pin with a diagnostic naming both failed authorization sources.
    #[test]
    fn contract_from_neither_owner_nor_caller_fails() {
        let provider_dir = state_directory();
        let (_path, (callee, _required)) = publish_provider(provider_dir.path(), "1", false);
        let consumer_dir = state_directory();
        let mut consumer = Server::open(consumer_dir.path()).unwrap();
        // Stage the stray contract in a throwaway workspace so the pin names
        // a real contract identity that no authorized snapshot and not the
        // caller candidate stage.
        let stray_workspace = consumer.call("create_package", json!({
            "name": "membership_stray",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
        })).unwrap();
        let staged = consumer.call("apply_change_set", json!({
            "workspace_id": stray_workspace["workspace_id"], "expected_revision": 0,
            "idempotency_key": "membership-stray-contract",
            "operations": [
                {"op": "put_contract", "id": "stray",
                 "rules": [{"kind": "ensures", "predicate": "result == 1"}]},
            ],
        })).unwrap();
        let stray = staged["identities"]["stray"].as_str().unwrap().to_owned();
        let goal = json!({"kind": "ensures", "predicate": "result >= 0"});
        let (scope, workspace_id, goal) = stage_consumer(&mut consumer, &_path, goal);
        let body = format!(r#"{{ return call("{callee}", "{stray}"); }}"#);
        let refused = consumer.call("apply_change_set", json!({
            "workspace_id": workspace_id, "expected_revision": scope["expected_revision"],
            "idempotency_key": "membership-consumer-stray-nowhere",
            "operations": caller_operations(body, &goal),
        })).err().expect("a contract staged neither by the owner nor by the caller must fail");
        assert!(refused.message.contains("call membership rejected"), "{refused}");
        assert!(refused.message.contains("belongs neither to the owning snapshot"), "{refused}");
        assert!(refused.message.contains("nor to the caller"), "{refused}");
        assert_eq!(
            consumer.call("inspect_workspace", json!({"workspace_id": workspace_id}))
                .unwrap()["revision"],
            scope["expected_revision"],
        );
    }

    /// A caller-owned contract with a defective rule row fails the pin even
    /// though the owning provider snapshot never staged the contract, and
    /// authoring cannot repair the corrupted staged contract: the put_contract
    /// pre-merge admission rejects the operation before merging metadata.
    #[test]
    fn incomplete_local_contract_membership_fails() {
        let provider_dir = state_directory();
        let (_path, (callee, required)) = publish_provider(provider_dir.path(), "1", false);
        let consumer_dir = state_directory();
        let mut consumer = Server::open(consumer_dir.path()).unwrap();
        let goal = json!({"kind": "ensures", "predicate": "result <= 100"});
        let (scope, workspace_id, goal) = stage_consumer(&mut consumer, &_path, goal);
        assert_ne!(goal, required);
        // Remove one rule row from the caller's own staged contract.
        let rule_key = consumer.state.workspaces[&workspace_id].program.tables["contract_rules"]
            .keys()
            .find(|key| key.starts_with(&format!("{goal}:")))
            .expect("caller rule row").clone();
        consumer.state.workspaces.get_mut(&workspace_id).unwrap()
            .program.tables.get_mut("contract_rules").unwrap().remove(&rule_key);
        let body = format!(r#"{{ return call("{callee}", "{goal}"); }}"#);
        let refused = consumer.call("apply_change_set", json!({
            "workspace_id": workspace_id, "expected_revision": scope["expected_revision"],
            "idempotency_key": "membership-consumer-incomplete-local",
            "operations": caller_operations(body, &goal),
        })).err().expect("an incomplete caller-owned contract must fail the pin");
        assert!(refused.message.contains("call membership rejected"), "{refused}");
        assert!(refused.message.contains("belongs neither to the owning snapshot"), "{refused}");
        assert!(refused.message.contains("nor to the caller"), "{refused}");
        assert!(refused.message.contains("invalid contract identity"), "{refused}");
        assert_eq!(
            consumer.call("inspect_workspace", json!({"workspace_id": workspace_id}))
                .unwrap()["revision"],
            scope["expected_revision"],
        );

        // Authoring never repairs a corrupted staged contract: re-staging the
        // same identity fails the pre-merge membership check.
        let refused = consumer.call("apply_change_set", json!({
            "workspace_id": workspace_id, "expected_revision": scope["expected_revision"],
            "idempotency_key": "membership-consumer-local-repair",
            "operations": [
                {"op": "put_contract", "id": "goal",
                 "rules": [{"kind": "ensures", "predicate": "result <= 100"}]},
            ],
        })).err().expect("authoring must not repair a corrupted staged contract");
        assert!(refused.message.contains("invalid contract identity"), "{refused}");
    }

    /// Removing one rule row from the owning provider snapshot breaks the
    /// contract membership and fails the caller change set.
    #[test]
    fn incomplete_rule_membership_in_provider_fails() {
        let provider_dir = state_directory();
        let (_path, (callee, required)) = publish_provider(provider_dir.path(), "1", false);
        let consumer_dir = state_directory();
        let mut consumer = Server::open(consumer_dir.path()).unwrap();
        let goal = json!({"kind": "ensures", "predicate": "result >= 0"});
        let (scope, workspace_id, goal) = stage_consumer(&mut consumer, &_path, goal);
        let dependency_id = provider_snapshot_id(&consumer);
        let rule_key = consumer.state.snapshots[&dependency_id].tables["contract_rules"].keys()
            .find(|key| key.starts_with(&format!("{required}:")))
            .expect("provider rule row").clone();
        let mut corrupted = consumer.state.snapshots[&dependency_id].clone();
        corrupted.tables.get_mut("contract_rules").unwrap().remove(&rule_key);
        consumer.state.snapshots.insert(dependency_id, corrupted);
        let body = format!(r#"{{ return call("{callee}", "{required}"); }}"#);
        let refused = consumer.call("apply_change_set", json!({
            "workspace_id": workspace_id, "expected_revision": scope["expected_revision"],
            "idempotency_key": "membership-consumer-incomplete",
            "operations": caller_operations(body, &goal),
        })).err().expect("incomplete provider rule membership must fail");
        assert!(refused.message.contains("call membership rejected"), "{refused}");
        assert!(refused.message.contains("invalid contract identity"), "{refused}");
    }

    /// A stale rule row forged under the required contract's key prefix but
    /// owned by another contract fails the owning snapshot's admission.
    #[test]
    fn stale_rule_row_owned_by_other_contract_fails() {
        let provider_dir = state_directory();
        let (_path, (callee, required)) = publish_provider(provider_dir.path(), "1", false);
        let consumer_dir = state_directory();
        let mut consumer = Server::open(consumer_dir.path()).unwrap();
        let goal = json!({"kind": "ensures", "predicate": "result >= 0"});
        let (scope, workspace_id, goal) = stage_consumer(&mut consumer, &_path, goal);
        let dependency_id = provider_snapshot_id(&consumer);
        let mut corrupted = consumer.state.snapshots[&dependency_id].clone();
        corrupted.tables.get_mut("contract_rules").unwrap().insert(
            format!("{required}:forged"),
            json!({"contract_hash": "ab".repeat(32), "rule_hash": "cd".repeat(32)}),
        );
        consumer.state.snapshots.insert(dependency_id, corrupted);
        let body = format!(r#"{{ return call("{callee}", "{required}"); }}"#);
        let refused = consumer.call("apply_change_set", json!({
            "workspace_id": workspace_id, "expected_revision": scope["expected_revision"],
            "idempotency_key": "membership-consumer-stale-rule",
            "operations": caller_operations(body, &goal),
        })).err().expect("a stale rule row owned by another contract must fail");
        assert!(refused.message.contains("call membership rejected"), "{refused}");
    }

    /// A forged callee identity in the pin, and a provider row whose content
    /// no longer re-derives its implementation identity, both fail closed.
    #[test]
    fn forged_callee_identity_fails_change_set() {
        let provider_dir = state_directory();
        let (_path, (callee, required)) = publish_provider(provider_dir.path(), "1", false);
        let consumer_dir = state_directory();
        let mut consumer = Server::open(consumer_dir.path()).unwrap();
        let goal = json!({"kind": "ensures", "predicate": "result >= 0"});
        let (scope, workspace_id, goal) = stage_consumer(&mut consumer, &_path, goal);

        // A pin naming an implementation no authorized snapshot owns.
        let forged_body = format!(r#"{{ return call("{}", "{required}"); }}"#, "f".repeat(64));
        let refused = consumer.call("apply_change_set", json!({
            "workspace_id": workspace_id, "expected_revision": scope["expected_revision"],
            "idempotency_key": "membership-consumer-forged-pin",
            "operations": caller_operations(forged_body, &goal),
        })).err().expect("a forged callee identity must fail");
        assert!(refused.message.contains("call membership rejected"), "{refused}");
        assert!(refused.message.contains("does not resolve the pinned implementation"), "{refused}");

        // A tampered provider row no longer re-derives its identity.
        let dependency_id = provider_snapshot_id(&consumer);
        let mut corrupted = consumer.state.snapshots[&dependency_id].clone();
        corrupted.tables.get_mut("functions").unwrap().get_mut(&callee).unwrap()
            ["canonical_body"] = json!("{ return 38i32; }");
        consumer.state.snapshots.insert(dependency_id, corrupted);
        let body = format!(r#"{{ return call("{callee}", "{required}"); }}"#);
        let refused = consumer.call("apply_change_set", json!({
            "workspace_id": workspace_id, "expected_revision": scope["expected_revision"],
            "idempotency_key": "membership-consumer-tampered-row",
            "operations": caller_operations(body, &goal),
        })).err().expect("a tampered provider row must fail");
        assert!(refused.message.contains("call membership rejected"), "{refused}");
        assert!(refused.message.contains("does not re-derive the callee identity"), "{refused}");
    }

    /// The caller and callee scopes must share a registered build target.
    /// No requested pair can match both a macOS ARM64 caller and a Linux
    /// x86-64 implementation, so the ADR-050 build-time rule — the caller
    /// function and the callee implementation must both match the requested
    /// pair — can never hold, and the pin is rejected fail-closed at the
    /// membership gate.
    #[test]
    fn callee_scope_disjoint_from_caller_fails() {
        let provider_dir = state_directory();
        let (_path, (callee, required)) = publish_provider(provider_dir.path(), "1", true);
        let consumer_dir = state_directory();
        let mut consumer = Server::open(consumer_dir.path()).unwrap();
        let goal = json!({"kind": "ensures", "predicate": "result >= 0"});
        let (scope, workspace_id, goal) = stage_consumer(&mut consumer, &_path, goal);
        let body = format!(r#"{{ return call("{callee}", "{required}"); }}"#);
        let refused = consumer.call("apply_change_set", json!({
            "workspace_id": workspace_id, "expected_revision": scope["expected_revision"],
            "idempotency_key": "membership-consumer-disjoint-scope",
            "operations": scoped(caller_operations(body, &goal), ("aarch64", "macos")),
        })).err().expect("a callee scope disjoint from the caller scope must fail");
        assert!(refused.message.contains("call membership rejected"), "{refused}");
        assert!(refused.message.contains("shares no registered build target"), "{refused}");
        assert_eq!(workspace_revision(&mut consumer, &workspace_id), scope["expected_revision"]);
    }

    /// Exact direct calls stay limited to platform-independent functions
    /// (ADR-050). The membership gate has no resolved target, so it admits
    /// a direct pin whose callee scope is compatible with the caller scope —
    /// the caller portable or on the callee's platform — and the resolved-call
    /// admission (`native::check_direct_target`) rejects the pin with its
    /// historical diagnostic: only a binding may select a platform
    /// implementation.
    #[test]
    fn platform_callee_direct_pin_requires_binding() {
        let provider_dir = state_directory();
        let (_path, (callee, required)) = publish_provider(provider_dir.path(), "1", true);
        let consumer_dir = state_directory();
        let mut consumer = Server::open(consumer_dir.path()).unwrap();
        let goal = json!({"kind": "ensures", "predicate": "result >= 0"});
        let (scope, workspace_id, goal) = stage_consumer(&mut consumer, &_path, goal);
        let body = format!(r#"{{ return call("{callee}", "{required}"); }}"#);
        let callers =
            [("portable", None), ("platform", Some(("x86_64", "linux")))];
        for (label, caller_scope) in callers {
            let operations = caller_scope.map_or_else(
                || caller_operations(body.clone(), &goal),
                |caller_scope| scoped(caller_operations(body.clone(), &goal), caller_scope),
            );
            let refused = consumer.call("apply_change_set", json!({
                "workspace_id": workspace_id, "expected_revision": scope["expected_revision"],
                "idempotency_key": format!("membership-consumer-platform-direct-{label}"),
                "operations": operations,
            })).err().expect("a direct pin to a platform implementation must fail");
            assert_eq!(refused.code, "ValidationFailed", "{refused}");
            assert!(
                refused.message.contains("platform-dependent calls require a binding"),
                "{refused}"
            );
            assert!(!refused.message.contains("call membership rejected"), "{refused}");
        }
        assert_eq!(workspace_revision(&mut consumer, &workspace_id), scope["expected_revision"]);
    }

    /// The native resolved-pin scenario: a native caller body calls the
    /// provider through its binding catalog (`membership_providers::bounded`).
    /// The gate resolves the interface call with the production mechanism and
    /// attributes the selected implementation row and required contract to the
    /// owning provider snapshot, so the change set is admitted.
    #[test]
    fn native_resolved_pin_requires_authorized_binding_owner() {
        let provider_dir = state_directory();
        let (_path, _pins) = publish_provider(provider_dir.path(), "1", false);
        let consumer_dir = state_directory();
        let mut consumer = Server::open(consumer_dir.path()).unwrap();
        let goal = json!({"kind": "ensures", "predicate": "result >= 0"});
        let (scope, workspace_id, _goal) = stage_consumer(&mut consumer, &_path, goal);
        let body = "{ return membership_providers::bounded(); }".to_owned();
        let changed = consumer.call("apply_change_set", json!({
            "workspace_id": workspace_id, "expected_revision": scope["expected_revision"],
            "idempotency_key": "membership-consumer-native-resolved",
            "operations": native_caller_operations(body),
        })).unwrap();
        assert_eq!(changed["revision"], scope["expected_revision"].as_u64().unwrap() + 1);
        assert!(changed["identities"]["probe"].is_string());
    }

    /// Removing the pinned implementation row from the owning provider snapshot
    /// leaves the resolved interface call without a provider: neither the
    /// binding resolution nor any authorized owner can supply it, so the
    /// change set fails closed atomically.
    #[test]
    fn resolved_pin_missing_provider_snapshot_fails() {
        let provider_dir = state_directory();
        let (_path, (callee, _required)) = publish_provider(provider_dir.path(), "1", false);
        let consumer_dir = state_directory();
        let mut consumer = Server::open(consumer_dir.path()).unwrap();
        let goal = json!({"kind": "ensures", "predicate": "result >= 0"});
        let (scope, workspace_id, _goal) = stage_consumer(&mut consumer, &_path, goal);
        let dependency_id = provider_snapshot_id(&consumer);
        let mut corrupted = consumer.state.snapshots[&dependency_id].clone();
        corrupted.tables.get_mut("functions").unwrap().remove(&callee).unwrap();
        consumer.state.snapshots.insert(dependency_id, corrupted);
        let body = "{ return membership_providers::bounded(); }".to_owned();
        let refused = consumer.call("apply_change_set", json!({
            "workspace_id": workspace_id, "expected_revision": scope["expected_revision"],
            "idempotency_key": "membership-consumer-resolved-missing",
            "operations": native_caller_operations(body),
        })).err().expect("a resolved pin without its provider implementation row must fail");
        assert!(refused.message.contains("unresolved native implementation"), "{refused}");
        assert_eq!(
            consumer.call("inspect_workspace", json!({"workspace_id": workspace_id}))
                .unwrap()["revision"],
            scope["expected_revision"],
        );
    }

    /// The owning provider snapshot must admit the resolved pin's required
    /// contract: removing one rule row from the provider's public contract
    /// breaks the contract membership and fails the caller change set, even
    /// though the caller staged its own contract locally.
    #[test]
    fn resolved_pin_owner_without_required_contract_fails() {
        let provider_dir = state_directory();
        let (_path, (_callee, required)) = publish_provider(provider_dir.path(), "1", false);
        let consumer_dir = state_directory();
        let mut consumer = Server::open(consumer_dir.path()).unwrap();
        let goal = json!({"kind": "ensures", "predicate": "result >= 0"});
        let (scope, workspace_id, staged_goal) = stage_consumer(&mut consumer, &_path, goal);
        assert_eq!(staged_goal, required);
        let dependency_id = provider_snapshot_id(&consumer);
        let rule_key = consumer.state.snapshots[&dependency_id].tables["contract_rules"].keys()
            .find(|key| key.starts_with(&format!("{required}:")))
            .expect("provider rule row").clone();
        let mut corrupted = consumer.state.snapshots[&dependency_id].clone();
        corrupted.tables.get_mut("contract_rules").unwrap().remove(&rule_key);
        consumer.state.snapshots.insert(dependency_id, corrupted);
        let body = "{ return membership_providers::bounded(); }".to_owned();
        let refused = consumer.call("apply_change_set", json!({
            "workspace_id": workspace_id, "expected_revision": scope["expected_revision"],
            "idempotency_key": "membership-consumer-resolved-incomplete",
            "operations": native_caller_operations(body),
        })).err().expect("an incomplete provider contract must fail the resolved pin");
        assert!(refused.message.contains("call membership rejected"), "{refused}");
        assert!(refused.message.contains("does not admit the required contract"), "{refused}");
        assert_eq!(
            consumer.call("inspect_workspace", json!({"workspace_id": workspace_id}))
                .unwrap()["revision"],
            scope["expected_revision"],
        );
    }

    /// A portable caller reaches a platform implementation through its
    /// interface binding: the binding selects the implementation for the
    /// requested target (ADR-050), so the membership gate — which has no
    /// resolved target — admits the compatible scope pair instead of
    /// requiring the callee to cover every target the caller matches. The
    /// derived call obligation records the binding-selected platform
    /// implementation.
    #[test]
    fn resolved_pin_portable_caller_selects_platform_implementation() {
        let provider_dir = state_directory();
        let (_path, (callee, required)) = publish_provider(provider_dir.path(), "1", true);
        let consumer_dir = state_directory();
        let mut consumer = Server::open(consumer_dir.path()).unwrap();
        let goal = json!({"kind": "ensures", "predicate": "result >= 0"});
        let (scope, workspace_id, _goal) = stage_consumer(&mut consumer, &_path, goal);
        let body = "{ return membership_providers::bounded(); }".to_owned();
        let changed = consumer.call("apply_change_set", json!({
            "workspace_id": workspace_id, "expected_revision": scope["expected_revision"],
            "idempotency_key": "membership-consumer-resolved-platform",
            "operations": native_caller_operations(body),
        })).unwrap();
        assert_eq!(changed["revision"], scope["expected_revision"].as_u64().unwrap() + 1);
        let caller = changed["identities"]["probe"].as_str().unwrap();
        let obligations = &consumer.state.workspaces[&workspace_id].program.tables["verification_obligations"];
        let obligation = obligations.values()
            .find(|row| row["caller_impl_hash"] == caller)
            .unwrap_or_else(|| panic!("no call obligation for the platform resolved pin: {obligations:?}"));
        assert_eq!(obligation["callee_impl_hash"], callee);
        assert_eq!(obligation["caller_required_contract_hash"], required);
    }

    /// Platform substitution through a binding still fails closed, and the
    /// production binding selection rejects it rather than the membership
    /// gate: a caller scoped to macOS ARM64 finds no eligible binding for the
    /// Linux x86-64 implementation of the interface.
    #[test]
    fn resolved_pin_platform_substitution_fails() {
        let provider_dir = state_directory();
        let (_path, _pins) = publish_provider(provider_dir.path(), "1", true);
        let consumer_dir = state_directory();
        let mut consumer = Server::open(consumer_dir.path()).unwrap();
        let goal = json!({"kind": "ensures", "predicate": "result >= 0"});
        let (scope, workspace_id, _goal) = stage_consumer(&mut consumer, &_path, goal);
        let body = "{ return membership_providers::bounded(); }".to_owned();
        let refused = consumer.call("apply_change_set", json!({
            "workspace_id": workspace_id, "expected_revision": scope["expected_revision"],
            "idempotency_key": "membership-consumer-resolved-substitution",
            "operations": scoped(native_caller_operations(body), ("aarch64", "macos")),
        })).err().expect("a resolved pin for another platform must fail");
        assert_eq!(refused.code, "MissingImplementation", "{refused}");
        assert!(refused.message.contains("has no binding for (aarch64, macos)"), "{refused}");
        assert_eq!(workspace_revision(&mut consumer, &workspace_id), scope["expected_revision"]);
    }

    /// The Required CI run 48600937794 incident, reproduced with a native
    /// provider whose body references constants owned by its dependency. The
    /// callee identity re-derivation must see the same authoring inputs the
    /// owning snapshot was validated with — its whole combined package, so
    /// the dependency's constant rows resolve — and admit the caller, while
    /// a tampered native row still fails closed.
    #[test]
    fn native_callee_with_dependency_constants_rederives_identity() {
        let owner_dir = state_directory();
        let enums = publish_enum_owner(owner_dir.path());
        let provider_dir = state_directory();
        let path = publish_native_constant_provider(provider_dir.path(), &enums);
        let consumer_dir = state_directory();
        let mut consumer = Server::open(consumer_dir.path()).unwrap();
        consumer.call("import_package", json!({"path": enums})).unwrap();
        let imported = consumer.call("import_package", json!({"path": path})).unwrap();
        // The constant rows live only in the dependency, never in the
        // provider: the provider's own package view cannot resolve them.
        let provider = &consumer.state.snapshots[imported["snapshot_id"].as_str().unwrap()];
        let enum_owner = consumer.state.snapshots.values()
            .find(|program| program.name == "membership_enums").unwrap();
        let pin = enum_owner.tables["constants"].keys().next().unwrap().clone();
        assert!(provider.tables.get("constants").is_none_or(|rows| rows.is_empty()));
        let callee = provider.tables["functions"].values()
            .find(|row| row["canonical_body"].as_str().is_some_and(|body| {
                body.contains(&format!("Constant_{pin} :: Unsupported"))
            }))
            .expect("the native provider row")
            ["impl_hash"].as_str().unwrap().to_owned();
        assert!(!scalar_source::supported_signature(&provider.package(),
            &provider.tables["functions"][callee.as_str()]));

        let workspace = consumer.call("create_package", json!({
            "name": "membership_consumer",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
        })).unwrap();
        let workspace_id = workspace["workspace_id"].as_str().unwrap();
        let mut operations = vec![
            json!({"op": "set_version", "version": "1", "expected_version": null}),
            json!({"op": "pin_dependency", "name": "membership_native_providers",
                "version": imported["version"], "expected_version": null}),
        ];
        operations.extend(native_caller_operations(
            "{ return membership_native_providers::probe(false); }".to_owned()));
        let changed = consumer.call("apply_change_set", json!({
            "workspace_id": workspace_id, "expected_revision": 0,
            "idempotency_key": "membership-native-constant-caller",
            "operations": operations,
        })).unwrap();
        assert_eq!(changed["revision"], 1);
        let obligations = &consumer.state.workspaces[workspace_id].program.tables["verification_obligations"];
        let obligations = obligations.values()
            .filter(|row| row["kind"] == "call_compatibility")
            .map(|row| row["callee_impl_hash"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>();
        assert_eq!(obligations, [callee.as_str()], "the resolved native pin");

        // A tampered native row no longer re-derives its identity, even with
        // the honest authoring inputs: the forged body keeps the dependency
        // constant reference, so every lookup still resolves and only the
        // identity comparison refuses.
        let snapshot_id = imported["snapshot_id"].as_str().unwrap();
        let mut corrupted = consumer.state.snapshots[snapshot_id].clone();
        let row = corrupted.tables.get_mut("functions").unwrap().get_mut(&callee).unwrap();
        row["canonical_body"] = json!(row["canonical_body"].as_str().unwrap().replacen("- 1i32", "- 3i32", 1));
        assert!(row["canonical_body"].as_str().unwrap().contains(&format!("Constant_{pin} :: Unsupported")));
        consumer.state.snapshots.insert(snapshot_id.to_owned(), corrupted);
        let refused = consumer.call("apply_change_set", json!({
            "workspace_id": workspace_id, "expected_revision": changed["revision"],
            "idempotency_key": "membership-native-constant-tampered",
            "operations": [
                {"op": "put_function", "id": "other", "signature": "() -> I32",
                 "canonical_body": "{ return membership_native_providers::probe(true); }",
                 "provided_contract": changed["identities"]["caller_provided"]},
            ],
        })).err().expect("a tampered native provider row must fail");
        assert!(refused.message.contains("call membership rejected"), "{refused}");
        assert!(refused.message.contains("does not re-derive the callee identity"), "{refused}");
        assert!(refused.message.contains("function source or interface identity mismatch"), "{refused}");
        assert_eq!(workspace_revision(&mut consumer, workspace_id), changed["revision"]);
    }

    /// The same incident when the candidate itself owns the native callee
    /// (the scheduling job's `keyed_fls` fixture): the candidate's row uses a
    /// dependency's enum and its caller reaches that row through the
    /// candidate's own binding, so the owning snapshot is the candidate.
    #[test]
    fn local_native_callee_with_dependency_constants_rederives_identity() {
        let owner_dir = state_directory();
        let enums = publish_enum_owner(owner_dir.path());
        let consumer_dir = state_directory();
        let mut consumer = Server::open(consumer_dir.path()).unwrap();
        let enums = consumer.call("import_package", json!({"path": enums})).unwrap();
        let workspace = consumer.call("create_package", json!({
            "name": "membership_local",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
        })).unwrap();
        let workspace_id = workspace["workspace_id"].as_str().unwrap();
        let changed = consumer.call("apply_change_set", json!({
            "workspace_id": workspace_id, "expected_revision": 0,
            "idempotency_key": "membership-local-native-constant",
            "operations": [
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": "provided", "rules": []},
                {"op": "put_contract", "id": "public",
                 "rules": [{"kind": "ensures", "predicate": "result >= 0"}]},
                {"op": "pin_dependency", "name": "membership_enums",
                 "version": enums["version"], "expected_version": null},
                {"op": "put_function", "id": "probe", "signature": "(explicit: Bool) -> I32",
                 "canonical_body": NATIVE_CONSTANT_BODY, "provided_contract": {"local": "provided"}},
                {"op": "put_interface", "id": "probe_api", "name": "membership_local.probe",
                 "public_contract": {"local": "public"}},
                {"op": "bind", "interface": {"local": "probe_api"},
                 "implementation": {"local": "probe"}, "expected_implementation": null},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "caller", "signature": "() -> I32",
                 "canonical_body": "{ return membership_local::probe(false); }",
                 "provided_contract": {"local": "plain"}},
            ],
        })).unwrap();
        assert_eq!(changed["revision"], 1);
        let program = &consumer.state.workspaces[workspace_id].program;
        // The callee row is the candidate's own native row outside the
        // scalar proof fragment, and the constant rows it references live
        // only in the dependency.
        assert!(program.tables.get("constants").is_none_or(|rows| rows.is_empty()));
        assert!(!scalar_source::supported_signature(&program.package(),
            &program.tables["functions"][changed["identities"]["probe"].as_str().unwrap()]));
        let obligations = &program.tables["verification_obligations"];
        let obligations = obligations.values()
            .filter(|row| row["kind"] == "call_compatibility")
            .map(|row| row["callee_impl_hash"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>();
        assert_eq!(obligations, [changed["identities"]["probe"].as_str().unwrap()], "the resolved native pin");
    }

    /// A historical native callee can combine a qualified interface call
    /// with a constant pin. A direct caller checks its identity in the
    /// owning catalog, rejecting a tampered body before updating the edit.
    #[test]
    fn historical_native_callee_checks_qualified_call_and_constant_identity() {
        let dir = state_directory();
        let mut consumer = Server::open(dir.path()).unwrap();
        let provider_dir = state_directory();
        let provider = publish_requirement_provider(provider_dir.path(), true);
        let workspace = consumer.call("create_package", json!({
            "name": "requirement_consumer",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
        })).unwrap();
        let workspace_id = workspace["workspace_id"].as_str().unwrap().to_owned();
        let imported = consumer.call("import_package", json!({"path": provider})).unwrap();
        let staged = consumer.call("apply_change_set", json!({
            "workspace_id": workspace_id, "expected_revision": 0,
            "idempotency_key": "package-call-gate-requirement",
            "operations": [
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "pin_dependency", "name": "org.pkg",
                 "version": imported["version"], "expected_version": null},
                {"op": "put_contract", "id": "requirement_public",
                 "rules": [{"kind": "ensures", "predicate": "result >= 0"}]},
                {"op": "put_interface", "id": "api", "name": "org.pkg.read",
                 "public_contract": {"local": "requirement_public"}},
                {"op": "put_function", "id": "requirement", "signature": "(a: I64) -> I64",
                 "canonical_body": "{ return a; }",
                 "provided_contract": {"local": "requirement_public"}},
            ],
        })).unwrap();

        // A constant pin keeps this bound call outside the scalar profile.
        let staged = consumer.call("apply_change_set", json!({
            "workspace_id": workspace_id, "expected_revision": staged["revision"],
            "idempotency_key": "package-call-gate-callee",
            "operations": [
                {"op": "put_contract", "id": "callee_boundary", "rules": []},
                {"op": "put_constant", "id": "limit", "name": "requirement_consumer.LIMIT",
                 "type": "I64", "value": "7"},
                {"op": "put_function", "id": "callee", "signature": "(a: I64) -> I64",
                 "canonical_body":
                     "{ let limit = constant::requirement_consumer::LIMIT; return org::pkg::read(a); }",
                 "provided_contract": {"local": "callee_boundary"}},
                {"op": "put_interface", "id": "callee_api", "name": "requirement_consumer.callee",
                 "public_contract": {"local": "callee_boundary"}},
                {"op": "bind", "interface": {"local": "callee_api"},
                 "implementation": {"local": "callee"}, "expected_implementation": null},
            ],
        })).unwrap();
        let callee = staged["identities"]["callee"].as_str().unwrap().to_owned();
        let boundary = staged["identities"]["callee_boundary"].as_str().unwrap().to_owned();
        let program = &consumer.state.workspaces[&workspace_id].program;
        let row = &program.tables["functions"][&callee];
        assert!(row["canonical_body"].as_str().unwrap().contains("Constant_"));
        assert!(!scalar_source::supported_signature(&program.package(), row));

        // The next edit references the native callee by its immutable pin.
        let caller = |id: &str, boundary: &str| json!({
            "op": "put_function", "id": id, "signature": "(a: I64) -> I64",
            "canonical_body": format!(
                r#"{{ let value = call("{callee}", "{boundary}", a); let limit = constant::requirement_consumer::LIMIT; return value; }}"#),
            "provided_contract": boundary,
        });
        let changed = consumer.call("apply_change_set", json!({
            "workspace_id": workspace_id, "expected_revision": staged["revision"],
            "idempotency_key": "package-call-gate-caller",
            "operations": [caller("caller", &boundary)],
        })).unwrap();
        assert_eq!(changed["revision"], staged["revision"].as_u64().unwrap() + 1);
        let obligations = &consumer.state.workspaces[&workspace_id].program.tables["verification_obligations"];
        assert!(obligations.values().any(|row| {
            row["kind"] == "call_compatibility" && row["callee_impl_hash"] == callee
        }), "the resolved binding pin targets the package-call row");

        // Neither the authored nor the linked identity permits changing the body.
        {
            let workspace = consumer.state.workspaces.get_mut(&workspace_id).unwrap();
            let body = workspace.program.tables.get_mut("functions")
                .unwrap().get_mut(&callee).unwrap();
            body["canonical_body"] = json!(
                body["canonical_body"].as_str().unwrap().replacen("let limit", "let held", 1));
        }
        let refused = consumer.call("apply_change_set", json!({
            "workspace_id": workspace_id, "expected_revision": changed["revision"],
            "idempotency_key": "package-call-gate-tampered",
            "operations": [caller("other_caller", &boundary)],
        })).err().expect("a tampered package-call caller row must fail the gate");
        assert!(refused.message.contains("call membership rejected"), "{refused}");
        assert!(refused.message.contains("does not re-derive the callee identity"), "{refused}");
        assert!(refused.message.contains("function source or interface identity mismatch"), "{refused}");
        assert_eq!(workspace_revision(&mut consumer, &workspace_id), changed["revision"]);
    }

    /// The Required CI run 48592345081 incident, reproduced with the shipped
    /// packages. The unified stdlib 0.9.42 binds `stdlib.io.stdout` to a
    /// Linux x86-64 implementation and to a macOS ARM64 implementation, and
    /// its portable callers — the published calculator among them — reach them
    /// through the binding. Importing the calculator validates the snapshot,
    /// so the membership gate must admit its portable caller against the
    /// platform implementations; a new portable caller applies and verifies;
    /// and a direct pin to the same platform implementation is still
    /// rejected, by the exact-direct-call rule rather than by membership.
    #[test]
    fn portable_callers_reach_platform_stdlib_implementations() {
        let dir = state_directory();
        let mut server = Server::open(dir.path()).unwrap();
        let draft = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut stdlib = None;
        for name in ["builtin", "syscalls", "darwin_io", "stdlib"] {
            let imported = server.call("import_package",
                json!({"path": draft.join("packages").join(name)})).unwrap();
            if name == "stdlib" {
                stdlib = Some(imported);
            }
        }
        let stdlib = stdlib.expect("the unified stdlib snapshot");
        let calculator = server.call("import_package",
            json!({"path": draft.join("examples").join("0003-calculator")})).unwrap();
        assert!(calculator["snapshot_id"].is_string(), "{calculator}");

        // The Linux x86-64 implementation `stdlib.io.stdout` is bound to.
        let snapshot = &server.state.snapshots[stdlib["snapshot_id"].as_str().unwrap()];
        let interface = snapshot.tables["interfaces"].values()
            .find(|row| row["name"] == "stdlib.io.stdout")
            .expect("the stdlib.io.stdout interface");
        let contract = interface["public_contract_hash"].as_str().unwrap().to_owned();
        let implementation = snapshot.tables["bindings"].values()
            .find(|row| row["interface_hash"] == interface["interface_hash"]
                && row["arch"] == "x86_64" && row["os"] == "linux")
            .and_then(|row| row["impl_hash"].as_str())
            .expect("the Linux x86-64 binding of stdlib.io.stdout")
            .to_owned();
        let callee = &snapshot.tables["functions"][&implementation];
        assert_eq!(llmlang_spg::target_scope(callee).unwrap(), ("x86_64", "linux"));

        let workspace = server.call("create_package", json!({
            "name": "platform_stdlib_consumer",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
        })).unwrap();
        let workspace_id = workspace["workspace_id"].as_str().unwrap();

        // A portable caller reaches the platform implementation through the binding.
        let changed = server.call("apply_change_set", json!({
            "workspace_id": workspace_id, "expected_revision": 0,
            "idempotency_key": "platform-stdlib-portable-caller",
            "operations": [
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "pin_dependency", "name": "stdlib",
                 "version": stdlib["version"], "expected_version": null},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "caller", "signature": "() -> ExitStatus",
                 "canonical_body": "{\n    let Ok(mut output) = stdlib::io::stdout() else { return 1; };\n    match stdlib::io::close(output) { Ok(()) => 0, Err(_) => 2 }\n}",
                 "provided_contract": {"local": "plain"}},
            ],
        })).unwrap();
        let verified = server.call("verify_workspace", json!({
            "workspace_id": workspace_id, "expected_revision": changed["revision"],
        })).unwrap();
        assert_eq!(verified["report"]["ok"], true, "{verified}");

        // The same platform implementation stays unreachable by an exact
        // direct call. The staged plain contract is referenced by its
        // resolved identity, never by its authoring local ID.
        let refused = server.call("apply_change_set", json!({
            "workspace_id": workspace_id, "expected_revision": changed["revision"],
            "idempotency_key": "platform-stdlib-direct-pin",
            "operations": [json!({"op": "put_function", "id": "direct",
                "signature": "() -> I32",
                "canonical_body": format!(r#"{{ return call("{implementation}", "{contract}"); }}"#),
                "provided_contract": changed["identities"]["plain"]})],
        })).err().expect("a direct pin to the platform implementation must fail");
        assert_eq!(refused.code, "ValidationFailed", "{refused}");
        assert!(
            refused.message.contains("platform-dependent calls require a binding"),
            "{refused}"
        );
        assert_eq!(workspace_revision(&mut server, workspace_id), changed["revision"]);
    }

    /// Re-publishing the identical provider content under another binding
    /// version label preserves the membership verdict.
    #[test]
    fn provider_pin_label_change_preserves_verdict() {
        let provider_dir = state_directory();
        let (path, (callee, required)) = publish_provider(provider_dir.path(), "1", false);
        let (path2, (callee2, required2)) = publish_provider(provider_dir.path(), "2", false);
        assert_eq!(callee2, callee);
        assert_eq!(required2, required);
        let consumer_dir = state_directory();
        let mut consumer = Server::open(consumer_dir.path()).unwrap();
        for (version, package_path) in [("1", &path), ("2", &path2)] {
            let goal = json!({"kind": "ensures", "predicate": "result >= 0"});
            let (scope, workspace_id, goal) =
                stage_consumer(&mut consumer, package_path, goal);
            let body = format!(r#"{{ return call("{callee}", "{required}"); }}"#);
            consumer.call("apply_change_set", json!({
                "workspace_id": workspace_id, "expected_revision": scope["expected_revision"],
                "idempotency_key": format!("membership-consumer-label-{version}"),
                "operations": caller_operations(body, &goal),
            })).unwrap_or_else(|error| panic!("version {version} must preserve the verdict: {error}"));
        }
    }

    /// A failed membership admission rejects the whole change set atomically:
    /// the candidate workspace keeps its revision and rows, and a corrected
    /// change set is accepted afterwards.
    #[test]
    fn atomic_rollback_on_failed_membership() {
        let provider_dir = state_directory();
        let (_path, (callee, required)) = publish_provider(provider_dir.path(), "1", false);
        let consumer_dir = state_directory();
        let mut consumer = Server::open(consumer_dir.path()).unwrap();
        let goal = json!({"kind": "ensures", "predicate": "result >= 0"});
        let (scope, workspace_id, goal) = stage_consumer(&mut consumer, &_path, goal);

        let forged_body = format!(r#"{{ return call("{}", "{required}"); }}"#, "f".repeat(64));
        let refused = consumer.call("apply_change_set", json!({
            "workspace_id": workspace_id, "expected_revision": scope["expected_revision"],
            "idempotency_key": "membership-consumer-rollback-refused",
            "operations": caller_operations(forged_body, &goal),
        }));
        assert!(refused.is_err());
        let workspace = &consumer.state.workspaces[&workspace_id];
        assert_eq!(workspace.revision, scope["expected_revision"].as_u64().unwrap());
        assert!(workspace.committed.is_none());
        assert!(workspace.program.tables["functions"].is_empty());

        let body = format!(r#"{{ return call("{callee}", "{required}"); }}"#);
        let accepted = consumer.call("apply_change_set", json!({
            "workspace_id": workspace_id, "expected_revision": scope["expected_revision"],
            "idempotency_key": "membership-consumer-rollback-accepted",
            "operations": caller_operations(body, &goal),
        })).unwrap();
        assert_eq!(accepted["revision"], scope["expected_revision"].as_u64().unwrap() + 1);
    }

    /// A historical provider with or without a native binding.
    fn publish_requirement_provider(dir: &Path, bound: bool) -> String {
        let mut server = Server::open(dir).unwrap();
        let workspace = server.call("create_package", json!({
            "name": "org.pkg",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
        })).unwrap();
        let mut operations = vec![json!({"op":"set_version","version":"1","expected_version":null})];
        if bound {
            operations.extend([
                json!({"op":"put_contract","id":"public","rules":[{"kind":"ensures","predicate":"result >= 0"}]}),
                json!({"op":"put_interface","id":"api","name":"org.pkg.read","public_contract":{"local":"public"}}),
                json!({"op":"put_function","id":"read","signature":"(a: I64) -> I64",
                       "canonical_body":"{ return 7; }","provided_contract":{"local":"public"}}),
                json!({"op":"bind","interface":{"local":"api"},"implementation":{"local":"read"},
                       "expected_implementation":null}),
            ]);
        }
        server.call("apply_change_set", json!({
            "workspace_id": workspace["workspace_id"], "expected_revision": 0,
            "idempotency_key": "requirement-provider",
            "operations": operations,
        })).unwrap();
        save_published(dir, &server, workspace["workspace_id"].as_str().unwrap(), "org.pkg", "1")
    }

    /// Publish an actual unified prototype and binding. A different body
    /// produces a fresh version without changing the retained interface.
    fn replace_requirement_provider(
        consumer: &mut Server, slot: &str, name: &str, signature: &str, body: &str,
    ) -> String {
        let dir = state_directory();
        let mut author = Server::open(dir.path()).unwrap();
        let workspace = author.call("create_package", json!({
            "name": slot, "unified": true,
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
        })).unwrap();
        author.call("apply_change_set", json!({
            "workspace_id": workspace["workspace_id"], "expected_revision": 0,
            "idempotency_key": "requirement-provider",
            "operations": [
                {"op": "put_contract", "id": "public", "rules": []},
                {"op": "put_interface", "id": "api", "name": name, "signature": signature,
                 "public_contract": {"local": "public"}},
                {"op": "put_function", "id": "read", "signature": signature,
                 "canonical_body": body, "provided_contract": {"local": "public"}},
                {"op": "bind", "interface": {"local": "api"}, "implementation": {"local": "read"},
                 "expected_implementation": null},
            ],
        })).unwrap();
        let program = author.state.workspaces[workspace["workspace_id"].as_str().unwrap()].program.clone();
        let version = Server::unified_version_hash(&program).unwrap().to_owned();
        let previous = consumer.active_unified(slot).unwrap().map(|(_, p)| p.publication_inputs().unwrap());
        let id = crate::catalog_key(&program).unwrap();
        consumer.import_snapshot_expected(program, id, previous.as_ref()).unwrap();
        version
    }

    /// The caller retains its own prototype with no implementation witness.
    fn stage_requirement_consumer(
        consumer: &mut Server, slots: &[(&str, &str)], interface_name: &str, keys: &str,
    ) -> (Value, String, String, String) {
        let workspace = consumer.call("create_package", json!({
            "name": "requirement_consumer", "unified": true,
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
        })).unwrap();
        let workspace_id = workspace["workspace_id"].as_str().unwrap().to_owned();
        let mut operations = Vec::new();
        for (slot, body) in slots {
            let version = replace_requirement_provider(
                consumer, slot, &format!("{slot}.read"), "(a: I64) -> I64", body,
            );
            operations.push(json!({
                "op": "put_import", "type": "native_package", "library": slot, "version": version,
            }));
        }
        operations.extend([
            json!({"op": "put_contract", "id": "public", "rules": []}),
            json!({"op": "put_interface", "id": "api", "name": interface_name,
                   "signature": "(a: I64) -> I64", "public_contract": {"local": "public"}}),
        ]);
        let changed = consumer.call("apply_change_set", json!({
            "workspace_id": workspace_id, "expected_revision": 0,
            "idempotency_key": format!("requirement-consumer-stage-{keys}"),
            "operations": operations,
        })).unwrap();
        let scope = json!({"workspace_id": workspace_id, "expected_revision": changed["revision"]});
        let interface = changed["identities"]["api"].as_str().unwrap().to_owned();
        let public = changed["identities"]["public"].as_str().unwrap().to_owned();
        (scope, workspace_id, interface, public)
    }

    fn caller_apply(
        consumer: &mut Server, scope: &Value, key: &str, body: &str, contract: &str,
    ) -> Result<Value> {
        consumer.call("apply_change_set", json!({
            "workspace_id": scope["workspace_id"],
            "expected_revision": scope["expected_revision"],
            "idempotency_key": format!("requirement-consumer-caller-{key}"),
            "operations": [
                {"op": "put_function", "id": "caller", "signature": "(a: I64) -> I64",
                 "canonical_body": body, "provided_contract": contract},
            ],
        }))
    }

    /// The ADR-073 production authoring path: a qualified package call resolves
    /// against the declared slot and the caller-owned retained requirement, the
    /// stored AST keeps the exact reference, and the same
    /// operations reproduce the identity in an independent server.
    #[test]
    fn qualified_call_authors_against_declared_pin() {
        let dir = state_directory();
        let mut consumer = Server::open(dir.path()).unwrap();
        let (scope, workspace_id, interface, public) = stage_requirement_consumer(
            &mut consumer, &[("org.pkg", "{ return a; }")], "org.pkg.read", "author",
        );
        let changed = caller_apply(&mut consumer, &scope, "author",
            "{ return org::pkg::read(a); }", &public).unwrap();
        let caller = changed["identities"]["caller"].as_str().unwrap().to_owned();
        assert_eq!(changed["revision"], scope["expected_revision"].as_u64().unwrap() + 1);
        let row = &consumer.state.workspaces[&workspace_id].program.tables["functions"][&caller];
        assert!(row["canonical_body"].is_object());
        let package = consumer.state.workspaces[&workspace_id].program.package();
        let (_, calls) = obligations::from_ir(&package).unwrap();
        assert_eq!(calls[&caller].len(), 1);
        let reference = calls[&caller].first().unwrap();
        assert_eq!(reference.required_interface_hash, interface);
        assert_eq!(reference.required_contract_hash, public);
        assert_eq!(reference.qualified_interface, "org.pkg.read");
        assert_eq!(row["provided_contract_hash"], json!(public));

        let other_dir = state_directory();
        let mut other = Server::open(other_dir.path()).unwrap();
        let (other_scope, _, other_interface, other_public) = stage_requirement_consumer(
            &mut other, &[("org.pkg", "{ return a; }")], "org.pkg.read", "replay",
        );
        let replayed = caller_apply(&mut other, &other_scope, "replay",
            "{ return org::pkg::read(a); }", &other_public).unwrap();
        assert_eq!(replayed["identities"]["caller"].as_str().unwrap(), caller.as_str());
        assert_eq!(other_interface, interface);
    }

    #[test]
    fn unified_direct_and_imported_calls_keep_distinct_pins() {
        let dir = state_directory();
        let mut consumer = Server::open(dir.path()).unwrap();
        let (scope, workspace_id, interface, public) = stage_requirement_consumer(
            &mut consumer, &[("org.pkg", "{ return a; }")], "org.pkg.read", "mixed",
        );
        let local = caller_apply(&mut consumer, &scope, "local",
            "{ return org::pkg::read(a); }", &public).unwrap();
        let callee = local["identities"]["caller"].as_str().unwrap();
        let scope = json!({"workspace_id": workspace_id, "expected_revision": local["revision"]});
        let source = format!(r#"{{ return call("{callee}", "{public}", org::pkg::read(a)); }}"#);
        let mixed = caller_apply(&mut consumer, &scope, "mixed", &source, &public).unwrap();
        let caller = mixed["identities"]["caller"].as_str().unwrap();
        let package = consumer.state.workspaces[&workspace_id].program.package();
        let (direct, imported) = obligations::from_ir(&package).unwrap();
        assert_eq!(direct[caller].len(), 1);
        assert_eq!(direct[caller].first().unwrap().callee_impl_hash, callee);
        assert_eq!(imported[caller].len(), 1);
        assert_eq!(imported[caller].first().unwrap().required_interface_hash, interface);
        assert_eq!(imported[callee], imported[caller]);
    }

    #[test]
    fn unified_provider_replacement_never_substitutes_a_direct_pin() {
        let dir = state_directory();
        let mut consumer = Server::open(dir.path()).unwrap();
        let (scope, workspace_id, interface, public) = stage_requirement_consumer(
            &mut consumer, &[("org.pkg", "{ return a; }")], "org.pkg.read", "direct-upgrade",
        );
        let provider_impl = |server: &Server| {
            let (_, provider) = server.active_unified("org.pkg").unwrap().unwrap();
            provider.tables["bindings"].values().next().unwrap()["impl_hash"]
                .as_str().unwrap().to_owned()
        };
        let old = provider_impl(&consumer);
        let local = caller_apply(&mut consumer, &scope, "local",
            "{ return org::pkg::read(a); }", &public).unwrap();
        let callee = local["identities"]["caller"].as_str().unwrap();
        let scope = json!({"workspace_id": workspace_id, "expected_revision": local["revision"]});
        let source = |pin: &str| format!(r#"{{ return call("{pin}", "{public}", org::pkg::read(a)); }}"#);
        let mixed = caller_apply(&mut consumer, &scope, "mixed", &source(callee), &public).unwrap();
        let caller = mixed["identities"]["caller"].as_str().unwrap();
        let functions = consumer.state.workspaces[&workspace_id].program.tables["functions"].clone();

        // The same public name, prototype and contract now select a different
        // implementation. The local pin and the retained requirement survive.
        let version = replace_requirement_provider(
            &mut consumer, "org.pkg", "org.pkg.read", "(a: I64) -> I64", "{ return a + 1; }",
        );
        let current = provider_impl(&consumer);
        assert_ne!(old, current);
        let repinned = consumer.call("apply_change_set", json!({
            "workspace_id": workspace_id, "expected_revision": mixed["revision"],
            "idempotency_key": "direct-upgrade-repin",
            "operations": [
                {"op": "put_import", "library": "org.pkg", "type": "native_package",
                 "version": version},
            ],
        })).unwrap();
        let package = consumer.state.workspaces[&workspace_id].program.package();
        assert_eq!(package.tables["functions"], functions);
        let (direct, imported) = obligations::from_ir(&package).unwrap();
        assert_eq!(direct[caller].first().unwrap().callee_impl_hash, callee);
        assert_eq!(imported[caller].first().unwrap().required_interface_hash, interface);

        // Neither the retired hash nor the new provider-only hash is an
        // authorized local direct callee, even alongside a valid package call.
        let scope = json!({"workspace_id": workspace_id, "expected_revision": repinned["revision"]});
        for (key, pin) in [("retired", old), ("provider-only", current)] {
            assert!(!functions.contains_key(&pin));
            let error = caller_apply(&mut consumer, &scope, key, &source(&pin), &public).unwrap_err();
            assert_eq!(error.code, "InvalidArguments");
            assert!(error.message.contains("missing exact implementation row"), "{error}");
            let workspace = &consumer.state.workspaces[&workspace_id];
            assert_eq!(workspace.revision, repinned["revision"].as_u64().unwrap());
            assert_eq!(workspace.program.tables, package.tables);
        }
    }

    /// Qualified spellings that no retained requirement covers, and overlapping
    /// declared slots that make one retained requirement ambiguous, both fail
    /// the change set atomically.
    #[test]
    fn unknown_alias_and_ambiguous_slots_fail() {
        let dir = state_directory();
        let mut consumer = Server::open(dir.path()).unwrap();
        let (scope, workspace_id, _, public) = stage_requirement_consumer(
            &mut consumer, &[("org.pkg", "{ return a; }")], "org.pkg.read", "alias",
        );
        let refused = caller_apply(&mut consumer, &scope, "alias",
            "{ return alias::read(a); }", &public).unwrap_err();
        assert!(refused.message.contains("missing qualified package interface"), "{refused}");
        assert_eq!(consumer.state.workspaces[&workspace_id].revision,
            scope["expected_revision"].as_u64().unwrap());

        let ambiguous_dir = state_directory();
        let mut ambiguous = Server::open(ambiguous_dir.path()).unwrap();
        let (scope, workspace_id, _, public) = stage_requirement_consumer(
            &mut ambiguous,
            &[("org", "{ return a; }"), ("org.pkg", "{ return a; }")],
            "org.pkg.read", "overlap",
        );
        let refused = caller_apply(&mut ambiguous, &scope, "ambiguous",
            "{ return org::pkg::read(a); }", &public).unwrap_err();
        assert!(refused.message.contains("ambiguous qualified package interface"), "{refused}");
        assert_eq!(ambiguous.state.workspaces[&workspace_id].revision,
            scope["expected_revision"].as_u64().unwrap());
    }

    /// Changing only the selected provider version pin preserves the retained
    /// requirement identities and the caller identity (ADR-073).
    #[test]
    fn provider_pin_change_preserves_requirement_and_identity() {
        let project = |body: &str, keys: &str| {
            let dir = state_directory();
            let mut consumer = Server::open(dir.path()).unwrap();
            let (scope, workspace, interface, public) = stage_requirement_consumer(
                &mut consumer, &[("org.pkg", body)], "org.pkg.read", keys,
            );
            let changed = caller_apply(&mut consumer, &scope, keys,
                "{ return org::pkg::read(a); }", &public).unwrap();
            (
                changed["identities"]["caller"].as_str().unwrap().to_owned(),
                interface,
                public,
                consumer.state.workspaces[&workspace].program.tables["imports"]
                    .values().next().unwrap()["version"].clone(),
            )
        };
        let (first, interface, public, pin) = project("{ return a; }", "pin-v1");
        let (second, interface2, public2, pin2) = project("{ return a + 1; }", "pin-v2");
        assert_ne!(pin, pin2);
        assert_eq!(first, second);
        assert_eq!(interface, interface2);
        assert_eq!(public, public2);
    }

    /// Two historical interfaces sharing one public contract cannot each pin an exact
    /// signature when the caller rows sharing that contract commit distinct
    /// signature identities: the contract carries no signature, so the join
    /// has no exact pin for either interface and both qualified spellings
    /// fail closed instead of manufacturing an ambiguous or unrelated
    /// signature.
    #[test]
    fn historical_requirements_still_need_an_unambiguous_signature_witness() {
        let dir = state_directory();
        let mut consumer = Server::open(dir.path()).unwrap();
        let provider_dir = state_directory();
        let provider = publish_requirement_provider(provider_dir.path(), false);
        let workspace = consumer.call("create_package", json!({
            "name": "requirement_consumer",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
        })).unwrap();
        let workspace_id = workspace["workspace_id"].as_str().unwrap().to_owned();
        let imported = consumer.call("import_package", json!({"path": provider})).unwrap();
        let staged = consumer.call("apply_change_set", json!({
            "workspace_id": workspace_id, "expected_revision": 0,
            "idempotency_key": "shared-contract-distinct-signatures-stage",
            "operations": [
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "pin_dependency", "name": "org.pkg",
                 "version": imported["version"], "expected_version": null},
                {"op": "put_contract", "id": "public", "rules": []},
                {"op": "put_interface", "id": "read_api", "name": "org.pkg.io.read",
                 "public_contract": {"local": "public"}},
                {"op": "put_interface", "id": "write_api", "name": "org.pkg.io.write",
                 "public_contract": {"local": "public"}},
                {"op": "put_function", "id": "req_i64", "signature": "(a: I64) -> I64",
                 "canonical_body": "{ return a; }", "provided_contract": {"local": "public"}},
                {"op": "put_function", "id": "req_bool", "signature": "(a: Bool) -> Bool",
                 "canonical_body": "{ return a; }", "provided_contract": {"local": "public"}},
            ],
        })).unwrap();
        let scope = json!({"workspace_id": workspace_id, "expected_revision": staged["revision"]});
        let public = staged["identities"]["public"].as_str().unwrap().to_owned();

        for (key, spelling) in [
            ("read", "{ return org::pkg::io::read(a); }"),
            ("write", "{ return org::pkg::io::write(a); }"),
        ] {
            let refused = caller_apply(&mut consumer, &scope, key, spelling, &public).unwrap_err();
            // The explicit historical witness query remains ambiguous. The
            // source itself cannot call an unbound interface.
            let program = &consumer.state.workspaces[&workspace_id].program;
            assert!(matches!(declared_interface_signatures(program, &format!("org.pkg.io.{key}")),
                DeclaredInterfaceSignature::Ambiguous));
            assert!(refused.message.contains("call is outside the native profile"), "{refused}");
            assert_eq!(consumer.state.workspaces[&workspace_id].revision,
                scope["expected_revision"].as_u64().unwrap());
        }
    }

    #[test]
    fn unified_shared_contract_distinct_signatures_resolve_and_reject_swapped_pins() {
        let mut package = Package::empty(llmlang_spg::Manifest {
            language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: Default::default(),
        }).as_unified_profile().unwrap();
        let staged = changes::apply("consumer", &mut package, &mut changes::Selection::default(), json!([
            {"op":"put_import","type":"native_package","library":"org.pkg","version":"01".repeat(32)},
            {"op":"put_contract","id":"plain","rules":[]},
            {"op":"put_interface","id":"read","name":"org.pkg.io.read",
                "signature":"(a: I64) -> I64","public_contract":{"local":"plain"}},
            {"op":"put_interface","id":"write","name":"org.pkg.io.write",
                "signature":"(a: Bool) -> Bool","public_contract":{"local":"plain"}},
            {"op":"put_function","id":"one","signature":"(a: I64) -> I64",
                "canonical_body":"{ return a; }","provided_contract":{"local":"plain"}},
            {"op":"put_function","id":"two","signature":"(a: Bool) -> Bool",
                "canonical_body":"{ return a; }","provided_contract":{"local":"plain"}},
        ]), |_| Ok(vec![])).unwrap();
        let context = crate::scalar_source::unified_requirement_context(
            &package, "{ org::pkg::io::write(org::pkg::io::read(1i64) == 0i64); }",
        ).unwrap().unwrap();
        let catalog = context.packages();
        assert_eq!(catalog.len(), 2);
        let pin = |id: &str| catalog.keys().find(|call| {
            call.required_interface_hash == staged.identities[id]
        }).unwrap().clone();
        let mut read = pin("read");
        let write = pin("write");
        assert_eq!(read.required_contract_hash, write.required_contract_hash);
        assert_eq!(read.function_signature_hash, package.tables["functions"][&staged.identities["one"]]["function_signature_hash"]);
        assert_eq!(write.function_signature_hash, package.tables["functions"][&staged.identities["two"]]["function_signature_hash"]);
        let mut admit = changes::exact_package_requirement_admission(&package);
        admit(&read).unwrap();
        admit(&write).unwrap();
        read.function_signature_hash = write.function_signature_hash;
        assert!(admit(&read).is_err());
    }

    /// Loading the selected dependency resolves the referenced interface and
    /// requires the signature the dependency commits through its public
    /// contract to match the caller's pinned signature: an upgrade to a
    /// dependency that declares a different signature is rejected atomically
    /// and the caller's pin stays intact, while an upgrade that declares the
    /// same signature keeps every identity unchanged.
    #[test]
    fn dependency_declared_signature_mismatch_rejects_and_upgrade_keeps_pin() {
        let dir = state_directory();
        let mut consumer = Server::open(dir.path()).unwrap();
        let (scope, workspace_id, interface, public) = stage_requirement_consumer(
            &mut consumer, &[("org.pkg", "{ return a; }")], "org.pkg.read", "declared-signature",
        );
        let changed = caller_apply(&mut consumer, &scope, "author",
            "{ return org::pkg::read(a); }", &public).unwrap();
        let caller = changed["identities"]["caller"].as_str().unwrap().to_owned();
        let scope = json!({"workspace_id": workspace_id, "expected_revision": changed["revision"]});

        // The same declared signature under a new version keeps the pin and
        // every identity intact across the upgrade.
        let same_version = replace_requirement_provider(
            &mut consumer, "org.pkg", "org.pkg.read", "(a: I64) -> I64", "{ return a + 1; }",
        );
        let upgraded = consumer.call("apply_change_set", json!({
            "workspace_id": workspace_id, "expected_revision": scope["expected_revision"],
            "idempotency_key": "declared-signature-upgrade-same",
            "operations": [
                {"op": "put_import", "library": "org.pkg", "type": "native_package",
                 "version": same_version},
            ],
        })).unwrap();
        assert_eq!(upgraded["revision"], scope["expected_revision"].as_u64().unwrap() + 1);
        assert!(consumer.state.workspaces[&workspace_id].program.tables["functions"]
            .contains_key(&caller));
        assert!(consumer.state.workspaces[&workspace_id].program.tables["interfaces"]
            .contains_key(&interface));

        // A dependency whose interface declares a different signature is
        // rejected atomically: the caller's pinned signature stays intact and
        // the workspace keeps its revision and rows.
        let other_version = replace_requirement_provider(
            &mut consumer, "org.pkg", "org.pkg.read", "(a: I64) -> Bool", "{ return a == 0; }",
        );
        let refused = consumer.call("apply_change_set", json!({
            "workspace_id": workspace_id, "expected_revision": upgraded["revision"],
            "idempotency_key": "declared-signature-upgrade-mismatch",
            "operations": [
                {"op": "put_import", "library": "org.pkg", "type": "native_package",
                 "version": other_version},
            ],
        })).unwrap_err();
        assert!(
            refused.message.contains("declares signature")
                && refused.message.contains("differs from the caller's pinned signature"),
            "{refused}"
        );
        assert_eq!(consumer.state.workspaces[&workspace_id].revision,
            upgraded["revision"].as_u64().unwrap());
        assert!(consumer.state.workspaces[&workspace_id].program.tables["functions"]
            .contains_key(&caller));
        assert!(consumer.state.workspaces[&workspace_id].program.tables["interfaces"]
            .contains_key(&interface));
    }

    /// A retained imported interface and a matching signature witness in
    /// the callable-effects edition must not opt historical source into
    /// ADR-073. Both qualified calls resolve through their native bindings.
    #[test]
    fn historical_mcp_mixes_qualified_local_and_imported_calls() {
        let provider = state_directory();
        let (path, (external, required)) = publish_provider(provider.path(), "1", false);
        let dir = state_directory();
        let mut consumer = Server::open(dir.path()).unwrap();
        let (scope, workspace_id, public) = stage_consumer(&mut consumer, &path,
            json!({"kind":"ensures","predicate":"result >= 0"}));
        assert_eq!(public, required);
        let source = "{ return membership_consumer::local() + membership_providers::bounded(); }";
        let changed = consumer.call("apply_change_set", json!({
            "workspace_id": workspace_id, "expected_revision": scope["expected_revision"],
            "idempotency_key": "historical-mixed-qualified-calls",
            "operations": [
                {"op":"put_interface","id":"retained","name":"membership_providers.bounded",
                 "public_contract":public},
                {"op":"put_function","id":"local","signature":"() -> I32",
                 "canonical_body":"{ return 5i32; }","provided_contract":public},
                {"op":"put_interface","id":"api","name":"membership_consumer.local",
                 "public_contract":public},
                {"op":"bind","interface":{"local":"api"},"implementation":{"local":"local"},
                 "expected_implementation":null},
                {"op":"put_function","id":"caller","signature":"() -> I32",
                 "canonical_body":source,"provided_contract":public},
            ],
        })).unwrap();
        let program = &consumer.state.workspaces[&workspace_id].program;
        let caller = changed["identities"]["caller"].as_str().unwrap();
        assert_eq!(program.tables["functions"][caller]["canonical_body"], source);
        let package = program.package();
        assert!(scalar_source::unified_requirement_context(&package, source).unwrap().is_none());
        assert!(obligations::from_ir(&package).unwrap().1.is_empty());
        for target in [changed["identities"]["local"].as_str().unwrap(), &external] {
            assert!(program.tables["verification_obligations"].values().any(|row|
                row["kind"] == "call_compatibility" && row["caller_impl_hash"] == caller
                    && row["callee_impl_hash"] == target && row["caller_required_contract_hash"] == public),
                "missing binding pin to {target}");
        }
    }

    /// A scalar body calling its own interface keeps verifying in a workspace
    /// with declared slots next to a real provider catalog: the package-call
    /// classification must come from the candidate's own package view, so the
    /// provider's non-scalar anchor rows merged into the combined graph never
    /// enter the retained requirement catalog.
    #[test]
    fn own_interface_call_verifies_next_to_imported_provider_catalog() {
        let dir = state_directory();
        let mut consumer = Server::open(dir.path()).unwrap();
        let packages = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages");
        let imported = consumer.call("import_package",
            json!({"path": packages.join("builtin")})).unwrap();
        let workspace = consumer.call("create_package", json!({
            "name": "requirement_consumer",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
        })).unwrap();
        let workspace_id = workspace["workspace_id"].as_str().unwrap().to_owned();
        let changed = consumer.call("apply_change_set", json!({
            "workspace_id": workspace_id, "expected_revision": 0,
            "idempotency_key": "own-interface-call-next-to-provider",
            "operations": [
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "pin_dependency", "name": "builtin",
                 "version": imported["version"], "expected_version": null},
                {"op": "put_contract", "id": "public", "rules": []},
                {"op": "put_function", "id": "anchor", "signature": "(a: I64) -> I64",
                 "canonical_body": "{ return a; }", "provided_contract": {"local": "public"}},
                {"op": "put_interface", "id": "api", "name": "requirement_consumer.probe",
                 "public_contract": {"local": "public"}},
                {"op": "bind", "interface": {"local": "api"},
                 "implementation": {"local": "anchor"}, "expected_implementation": null},
                {"op": "put_function", "id": "caller",
                 "signature": "(a: I64) -> I64 effects(suspends)",
                 "canonical_body": "{ return requirement_consumer::probe(a); }",
                 "provided_contract": {"local": "public"}},
            ],
        })).unwrap();
        let row = &consumer.state.workspaces[&workspace_id].program.tables["functions"]
            [changed["identities"]["caller"].as_str().unwrap()];
        assert_eq!(row["canonical_body"], json!("{ return requirement_consumer::probe(a); }"));

        let verified = consumer.call("verify_workspace", json!({
            "workspace_id": workspace_id,
            "expected_revision": changed["revision"],
        })).unwrap();
        assert_eq!(verified["report"]["ok"], true, "{verified}");
    }

    /// Historical authoring refuses missing bindings before a revision is
    /// installed. Stage the same source through the row builder alone to
    /// exercise verification and native emission on an invalid snapshot too.
    #[test]
    fn package_call_body_stays_rejected_for_verify_and_compile() {
        for proof in [true, false] {
            let dir = state_directory();
            let mut consumer = Server::open(dir.path()).unwrap();
            let provider_dir = state_directory();
            let path = publish_requirement_provider(provider_dir.path(), false);
            let imported = consumer.call("import_package", json!({"path": path})).unwrap();
            let workspace = consumer.call("create_package", json!({
                "name":"requirement_consumer",
                "language_version":llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            })).unwrap();
            let id = workspace["workspace_id"].as_str().unwrap();
            let source = if proof {
                "{ total_scalar({ return org::pkg::io::read(a); }) }"
            } else {
                "{ return org::pkg::io::read(a); }"
            };
            let operations = json!([
                {"op":"set_version","version":"1","expected_version":null},
                {"op":"pin_dependency","name":"org.pkg","version":imported["version"],"expected_version":null},
                {"op":"put_contract","id":"public","rules":[]},
                {"op":"put_interface","id":"retained","name":"org.pkg.io.read",
                 "public_contract":{"local":"public"}},
                {"op":"put_function","id":"anchor","signature":"(a: I64) -> I64",
                 "canonical_body":"{ return a; }","provided_contract":{"local":"public"}},
                {"op":"put_function","id":"probe","signature":"(a: I64) -> I64",
                 "canonical_body":source,"provided_contract":{"local":"public"}},
                {"op":"put_interface","id":"api","name":"requirement_consumer.probe",
                 "public_contract":{"local":"public"}},
                {"op":"bind","interface":{"local":"api"},"implementation":{"local":"probe"},
                 "expected_implementation":null},
            ]);
            let rejected = consumer.call("apply_change_set", json!({
                "workspace_id":id,"expected_revision":0,"idempotency_key":"unbound-historical",
                "operations":operations,
            })).unwrap_err();
            assert!(rejected.message.contains("call is outside the native profile"), "{rejected}");
            let mut program = consumer.state.workspaces[id].program.clone();
            let mut package = program.package();
            let staged = changes::apply(&program.name, &mut package, &mut program.selection,
                operations, |_| Ok(vec![])).unwrap();
            program.tables = package.tables;
            program.manifest = package.manifest;
            let error = if proof {
                consumer.state.workspaces.get_mut(id).unwrap().program = program;
                consumer.call("verify_workspace", json!({"workspace_id":id,"expected_revision":0})).unwrap_err()
            } else {
                program.selection.entry_point = Some(staged.identities["probe"].clone());
                let mut package = consumer.combined_package(&program).unwrap();
                consumer.native_output_for(
                    &program, &mut package, native::LINUX_X86_64, false, crate::RuntimeProfile::Auto,
                    None, None,
                ).err().expect("an unbound call must not compile")
            };
            assert!(error.message.contains("call is outside the native profile"), "{error}");
        }
    }

    /// Graph admission of package call references: a reference inside a
    /// JSON-IR body needs its exact interface, contract and signature rows
    /// inside the graph and a declared native package slot; dangling rows and
    /// undeclared slots fail closed. The in-memory graph admission is the
    /// library-level complement to the server membership gate; the historical
    /// wire codec still only carries source or foreign bodies, so this
    /// admission guards the adopting profile's stored references.
    #[test]
    fn graph_rejects_dangling_package_call_reference() {
        let manifest = |dependencies: BTreeMap<String, String>| llmlang_spg::Manifest {
            language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies,
        };
        let mut package = llmlang_spg::Package::empty(manifest(BTreeMap::from([
            ("org.pkg".into(), "1".into()),
        ])));
        let signature = package.stage_function_signature(&json!({
            "parameters": [{"name": "a", "type": "I64"}], "result": "I64",
        })).unwrap();
        let reference = json!({
            "package_slot": "org.pkg", "qualified_interface": "org.pkg.io.read",
            "required_interface_hash": "ab".repeat(32),
            "required_contract_hash": "cd".repeat(32),
            "function_signature_hash": signature,
        });
        package.tables.get_mut("contracts").unwrap().insert("cd".repeat(32), json!({
            "contract_hash": "cd".repeat(32), "contract_kind": "function",
            "state_signature": null, "user_request_texts": [], "review_records": [],
        }));
        package.tables.get_mut("interfaces").unwrap().insert("ab".repeat(32), json!({
            "interface_hash": "ab".repeat(32), "name": "org.pkg.io.read",
            "public_contract_hash": "cd".repeat(32),
        }));
        package.tables.get_mut("functions").unwrap().insert("12".repeat(32), json!({
            "impl_hash": "12".repeat(32), "function_signature_hash": signature,
            "canonical_body": {"package_call": reference, "arguments": [["var", "a"]]},
            "provided_contract_hash": "cd".repeat(32), "arch": "", "os": "",
        }));

        // Every required row and the declared slot resolve in the caller graph.
        llmlang_spg::Graph::from_package(&package).unwrap();

        // A dangling required interface row fails closed.
        let mut dangling = package.clone();
        dangling.tables.get_mut("interfaces").unwrap().clear();
        let error = llmlang_spg::Graph::from_package(&dangling).unwrap_err();
        assert!(error.to_string().contains("missing Interface target"), "{error}");

        // An undeclared package slot fails closed.
        let mut undeclared = package.clone();
        undeclared.manifest.dependencies.clear();
        let error = llmlang_spg::Graph::from_package(&undeclared).unwrap_err();
        assert!(error.to_string().contains("undeclared package slot"), "{error}");
    }
}
