//! ADR-075 publication projection over the admitted graph.
//!
//! The projection answers, for every workspace revision, what the
//! content-addressed publication membership of the candidate would be under
//! the finalized unified-profile design: the explicit selection seeds typed
//! roots in the candidate's own publication view — the declared static
//! variables among them as the lifecycle selection (plan item 045) — and the
//! library closure
//! ([`llmlang_spg::graph_membership::selected_manifest_from_graph`]) collects
//! every semantically required member to a fixed point. The report carries
//! the VersionHash and the canonical projection of that membership.
//!
//! The selection is the full multi-target publication (plan item 057): every
//! declared binding, export and structure binding row is a root regardless of
//! its target scope, so the projected membership is the union of the
//! target-specific selections across all supported targets, never a single
//! build's closure. The per-target build closures remain an independent
//! diagnostic ([`build_closures`]).
//!
//! The verify report includes a diagnostic projection. Unified verification,
//! commit and import also require closure independently of that report.
//! The publication view removes obligations that reference dependency rows
//! together with their runs. ADR-075 excludes provider selections from the
//! caller's membership and excludes obligations and runs from VersionHash.

mod semantic;
mod static_image;
#[cfg(test)]
mod cleanup_tests;
#[cfg(test)]
mod callback_tests;

use super::{hash, missing, obligations, scalar_source, unified_source, validation, Program, Result, Server};
use llmlang_spg::canonical_ast::PackageCall;
use llmlang_spg::graph_membership::{
    selected_manifest_from_graph, validate_membership_closure, ExportRoot, FunctionBindingRoot,
    PublicationSelection, StructureBindingRoot,
};
use llmlang_spg::structure_layout::TargetAbiProfile;
use llmlang_spg::unified_imports::{self, Import};
use llmlang_spg::Graph;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::{cell::RefCell, rc::Rc, sync::Arc};

type GraphMap = Rc<RefCell<BTreeMap<(bool, String), Arc<Graph>>>>;

/// Only the pruned, target-independent owner graph is shared. Every walk
/// resolves its own bindings, lifecycle, caller requirements and proofs.
pub(super) struct Views<'a> {
    server: &'a Server,
    root: &'a Program,
    graphs: GraphMap,
}

// Nested verification routines also invoke the ordinary publication walkers.
// The request runs synchronously. Address tokens are only compared, never
// dereferenced. The private guard cannot escape during(), which borrows both
// objects for the entire operation, including early returns and unwinding.
#[derive(Clone)]
struct NestedViews {
    server: *const Server,
    root: *const Program,
    graphs: GraphMap,
}

thread_local! {
    static NESTED: RefCell<Option<NestedViews>> = const { RefCell::new(None) };
}

impl<'a> Views<'a> {
    pub(super) fn new(server: &'a Server, root: &'a Program) -> Self {
        Self { server, root, graphs: Rc::default() }
    }

    pub(super) fn during<T>(&self, operation: impl FnOnce() -> T) -> T {
        struct Restore(Option<NestedViews>);
        impl Drop for Restore {
            fn drop(&mut self) {
                NESTED.replace(self.0.take());
            }
        }
        let _restore = Restore(NESTED.replace(Some(self.nested())));
        operation()
    }

    fn nested(&self) -> NestedViews {
        NestedViews { server: self.server, root: self.root, graphs: self.graphs.clone() }
    }
}

pub(super) fn owner_graph(
    server: &Server, owner: &Program, views: Option<&Views<'_>>,
) -> Result<Arc<Graph>> {
    let build = || crate::run_timing::measure("admission", "build owner graph", || {
        publication_view(server, owner).map(Arc::new)
    });
    let scope = views.map(Views::nested).or_else(|| NESTED.with(|v| v.borrow().clone()));
    let Some(scope) = scope.filter(|v| owner.unified && std::ptr::eq(v.server, server)) else {
        return build();
    };
    // A staged root and its active row may even have the same version.
    // Do not admit transient comparison programs or replacement overlays.
    let root = std::ptr::eq(scope.root, owner);
    if !root && !server.state.snapshots.get(&super::publication_storage::unified_key(&owner.name))
        .is_some_and(|current| std::ptr::eq(current, owner))
    {
        return build();
    }
    let key = (root, owner.name.clone());
    if let Some(graph) = scope.graphs.borrow().get(&key) {
        let event = match (views.is_some(), root) {
            (true, _) => "reuse owner graph",
            (false, true) => "reuse nested candidate",
            (false, false) => "reuse nested snapshot",
        };
        return crate::run_timing::measure("admission", event, || Ok(graph.clone()));
    }
    let graph = build()?;
    scope.graphs.borrow_mut().insert(key, graph.clone());
    Ok(graph)
}

fn string<'a>(row: &'a Value, field: &str) -> Result<&'a str> {
    row[field]
        .as_str()
        .ok_or_else(|| validation(format!("missing string field {field}")))
}

/// The candidate's own publication view. The view keeps the candidate's
/// declared dependency pins (their slots are part of the projection inputs)
/// and links legacy system signatures exactly like the combined package, so
/// the graph resolves signatures of imported system rows under their own
/// edition.
pub(super) fn publication_view(server: &Server, program: &Program) -> Result<Graph> {
    let mut view = program.package();
    // Only the historical bridge needs cross-edition signatures. A unified
    // publication is closed over its own rows, even during a target build.
    let legacy = if program.unified { BTreeMap::new() } else { server.dependency_packages(program)? };
    for dependency in legacy.values() {
        if dependency.manifest.language_version != view.manifest.language_version {
            view.link_legacy_system_signatures(
                &dependency.manifest,
                &dependency.name,
                dependency
                    .selection
                    .binding_version
                    .as_deref()
                    .expect("selected dependency version"),
                &dependency.tables,
            )
            .map_err(validation)?;
        }
    }
    prune_external_verification(&mut view);
    // The owning package name binds the unified STATIC_VARIABLES identity
    // (U-SV-2, U-SV-5); for historical packages the name is unused.
    Graph::from_named_package(&view, Some(&program.name)).map_err(validation)
}

/// Keep the internal call adjacency while excluding evidence with external endpoints from a local view.
pub(super) fn prune_external_verification(view: &mut llmlang_spg::Package) {
    let local = |table: &str, hash: Option<&str>| {
        hash.is_none_or(|hash| view.tables[table].contains_key(hash))
    };
    let dropped: BTreeSet<_> = view.tables["verification_obligations"].iter()
        .filter(|(_, row)| {
            !(local("functions", row["caller_impl_hash"].as_str())
                && local("functions", row["callee_impl_hash"].as_str())
                && local("structures", row["struct_impl_hash"].as_str())
                && local("contracts", row["public_contract_hash"].as_str())
                && local("contracts", row["caller_required_contract_hash"].as_str()))
        }).map(|(hash, _)| hash.clone()).collect();
    view.tables.get_mut("verification_obligations").expect("obligation table")
        .retain(|hash, _| !dropped.contains(hash));
    view.tables
        .get_mut("verification_runs")
        .expect("run table")
        .retain(|_, row| {
            row["obligation_hash"]
                .as_str()
                .is_none_or(|hash| !dropped.contains(hash))
        });
}

/// The explicit selection of the candidate, collected as the union across all
/// supported targets (plan item 057): every declared binding, export and
/// exact structure binding row is a root regardless of its target scope, the
/// entry point selects once for the whole publication, and a constants-only
/// publication selects its whole constant set. The candidate's own unified
/// STATIC_VARIABLES rows are its selection state (U-SV-3): static variables
/// are never closure-reached, so their hashes are selected explicitly.
/// Independent structure type or layout roots and per-contract request
/// selections have no authoring surface yet, so they stay empty here; the
/// schema keeps them for the adopting profile.
pub(super) fn publication_selection(program: &Program) -> Result<PublicationSelection> {
    let mut selection = PublicationSelection::default();
    selection.entry_point = program.selection.entry_point.clone();
    for row in program.tables["bindings"].values() {
        selection.bindings.push(FunctionBindingRoot {
            interface_hash: string(row, "interface_hash")?.to_owned(),
            arch: string(row, "arch")?.to_owned(),
            os: string(row, "os")?.to_owned(),
            impl_hash: string(row, "impl_hash")?.to_owned(),
        });
    }
    for row in program.tables["exports"].values() {
        selection.exports.push(ExportRoot {
            interface_hash: string(row, "interface_hash")?.to_owned(),
            declaration: row["declaration"].clone(),
        });
    }
    for row in program.tables["structure_bindings"].values() {
        let name = row["structure_name"].as_str();
        let profile: Option<TargetAbiProfile> =
            serde_json::from_value(row["target_abi_profile"].clone()).ok();
        let type_hash = row["type_hash"].as_str();
        let (Some(name), Some(profile), Some(type_hash)) = (name, profile, type_hash) else {
            // The unified profile stores the exact structure family for every
            // edition; historical family rows have no unified representation.
            return Err(validation(
                "publication projection requires exact structure bindings",
            ));
        };
        selection.structure_bindings.push(StructureBindingRoot {
            structure_name: name.to_owned(),
            target_abi_profile: profile,
            type_hash: type_hash.to_owned(),
        });
    }
    // The declared static variables are the explicit lifecycle selection
    // (ADR-062, U-SV-3): the STATIC_VARIABLES table is the only authoring
    // surface for package-wide storage, and every declared row installs its
    // checked initial value at startup, so each declared row enters the
    // membership and resolves its exact structure revision through the
    // graph's typed static-variable edge (plan item 045). The first profile
    // admits only closed structure-literal initializers (ADR-062), so a
    // static variable carries no call references. Associated cleanup
    // operations are function binding roots. Check them for each selected
    // record ABI independently of the native build target.
    selection.static_variables = program.tables.get("static_variables")
        .map(|rows| rows.keys().cloned().collect())
        .unwrap_or_default();
    // A constants-only publication selects its whole constant set; with
    // selected definitions in place, constants enter through the closure and
    // unreferenced constants stay outside the membership.
    if program.tables["functions"].is_empty() {
        selection.constants = program.tables["constants"].keys().cloned().collect();
    }
    Ok(selection)
}

/// Replay the owner's graph without consulting live providers. Unpinned
/// imports remain legal in a draft. Reproject from the actual local roots
/// so that omitting a static or a constants-only root also fails closed.
pub(super) fn check_draft_selection(server: &Server, program: &Program) -> Result<()> {
    // Check both sides so deleting the sole selected declaration still
    // triggers replay. Empty workspaces need no version stamp.
    let declarations = ["structures", "structure_layouts", "structure_types",
        "structure_bindings", "exports", "static_variables", "constants"];
    let present = declarations.iter().any(|table| {
        !program.tables[*table].is_empty() || program.tables["versions"].values().any(|row| {
            row["selected_manifest"][*table].as_array().is_some_and(|rows| !rows.is_empty())
        })
    });
    if !present {
        for (key, row) in &program.tables["functions"] {
            llmlang_spg::semantic_identity::SemanticFunction::from_row(key, row).map_err(validation)?;
        }
        return Ok(());
    }
    llmlang_spg::constant::validate_names(program.tables["constants"].values()).map_err(validation)?;
    let version = Server::unified_version_hash(program)?;
    let actual = projection(server, program)?;
    if actual["version_hash"] != version
        || program.tables["versions"].get(version).map(|row| &row["selected_manifest"])
            != Some(&actual["projection"])
    {
        return Err(validation("stored draft differs from its selected manifest"));
    }
    Ok(())
}

/// Compute the projection report for the candidate's own publication view.
fn projection(server: &Server, program: &Program) -> Result<Value> {
    let graph = publication_view(server, program)?;
    let selection = publication_selection(program)?;
    let manifest = selected_manifest_from_graph(&graph, &selection).map_err(validation)?;
    let version_hash = manifest.version_hash().map_err(validation)?;
    let projection = manifest.projection().map_err(validation)?;
    Ok(json!({
        "available": true,
        "version_hash": version_hash,
        "projection": projection,
    }))
}

/// The verify-response diagnostic. Never fails the revision: a candidate
/// whose projection cannot be computed (for example a candidate with a
/// historical structure binding) reports the projection as unavailable with
/// the reason. Legacy native-library provider records are not a source of
/// import declarations, so they never make the projection unavailable. The
/// per-target build closure is an independent diagnostic and is reported
/// alongside the membership projection whether or not that projection is
/// available.
#[cfg(test)]
pub(super) fn diagnostic(server: &Server, program: &Program) -> Value {
    revision_diagnostic(server, program, None, None)
}

pub(super) fn revision_diagnostic(
    server: &Server, program: &Program, checked: Option<Value>, views: Option<&Views>,
) -> Value {
    let closures = revision_closures(server, program, views);
    let mut report = match checked.map(Ok).unwrap_or_else(|| projection(server, program)) {
        Ok(report) => report,
        Err(error) => json!({"available": false, "reason": error.message}),
    };
    report["build_closures"] = closures;
    report
}

/// Only historical rows require obligation lowering to recover exact call pins.
fn historical_pins(
    package: &llmlang_spg::Package, row: &Value,
) -> Result<(BTreeSet<(String, String)>, BTreeSet<PackageCall>)> {
    let body = scalar_source::obligation_body(package, row)?;
    let mut calls = BTreeSet::new();
    obligations::collect_pins(&body, &mut calls);
    let pins = calls.into_iter().map(|call| (call.callee_impl_hash, call.required_contract_hash)).collect();
    let mut packages = BTreeSet::new();
    obligations::collect_package_calls(&body, &mut packages)?;
    Ok((pins, packages))
}

/// Recover the external requirements of a reached implementation.
/// Exact local edges already come from the graph. The envelope was strictly validated
/// before admission, so the walk reads the typed node spellings and never
/// inspects source text; unknown shapes carry no pins.
fn unified_ast_pins(
    value: &Value,
    package_calls: &mut BTreeSet<PackageCall>,
) -> Result<()> {
    match value {
        Value::Object(fields) => {
            match fields.get("kind").and_then(Value::as_str) {
                Some("syscall_adapter") => {
                    package_calls.extend(unified_source::adapter_calls(value)?
                        .into_iter().map(|(_, call)| call));
                    return Ok(());
                }
                Some("package_call") => {
                    let reference = fields.get("reference")
                        .ok_or_else(|| validation("the package call node carries no reference"))?;
                    let parsed: PackageCall = serde_json::from_value(reference.clone())
                        .map_err(|error| validation(format!("invalid package call reference: {error}")))?;
                    parsed.validate().map_err(|error| validation(error.to_string()))?;
                    package_calls.insert(parsed);
                }
                _ => {}
            }
            for child in fields.values() {
                unified_ast_pins(child, package_calls)?;
            }
        }
        Value::Array(items) => {
            for child in items {
                unified_ast_pins(child, package_calls)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// The lowered call pins of one package, keyed by caller implementation.
#[derive(Default)]
struct OwnerPins {
    direct: BTreeMap<String, BTreeSet<(String, String)>>,
    packages: BTreeMap<String, BTreeSet<PackageCall>>,
}

fn owner_pins(owner: &Program) -> Result<OwnerPins> {
    let package = owner.package();
    let mut result = OwnerPins::default();
    for (caller, row) in &package.tables["functions"] {
        let (pins, package_calls) = historical_pins(&package, row)?;
        if !pins.is_empty() {
            result.direct.insert(caller.clone(), pins);
        }
        if !package_calls.is_empty() {
            result.packages.insert(caller.clone(), package_calls);
        }
    }
    Ok(result)
}

/// Native lowering may use a revised callback interface only through
/// the exact caller, requirement and target selected by this graph walk.
/// Keep construction private to the gate which replays the implication.
#[derive(Default)]
pub(super) struct CallbackSelections(
    BTreeMap<(String, PackageCall), (String, obligations::ResolvedBinding, Option<Value>)>
);

impl CallbackSelections {
    pub(super) fn admits(&self, site: &(String, PackageCall), selected: &str,
        binding: &obligations::ResolvedBinding) -> bool
    {
        self.0.get(site).is_some_and(|(id, checked, _)| id == selected && checked == binding)
    }

    pub(super) fn admits_record(&self, site: &(String, PackageCall), replay: &Value) -> bool {
        self.0.get(site).and_then(|(_, _, proof)| proof.as_ref()) == Some(replay)
    }
}

/// The members one target's build closure collected, keyed for deterministic
/// output by the owning package's display key.
#[derive(Default)]
pub(super) struct ClosureMembers {
    pub(super) callbacks: CallbackSelections,
    pub(super) providers: BTreeSet<String>,
    pub(super) foreign: BTreeMap<String, super::unified_native::ForeignSlot>,
    required: super::unified_resolution::RequiredPins,
    pub(super) links: BTreeMap<(String, PackageCall), String>,
    pub(super) dependent_bindings: BTreeMap<(String, PackageCall), obligations::ResolvedBinding>,
    receipts: BTreeMap<(String, String), Value>,
    bindings: BTreeSet<(String, String, String)>,
    implementations: BTreeMap<String, BTreeSet<String>>,
    selected_functions: BTreeSet<(String, String)>,
    pub(super) requirements: BTreeSet<(String, String, PackageCall, String)>,
    slots: BTreeMap<String, BTreeSet<String>>,
    imports: BTreeMap<String, Vec<Import>>,
    semantic: semantic::Selection,
    initialization: Vec<(String, String)>,
    lowered: BTreeMap<String, OwnerPins>,
}

impl ClosureMembers {
    pub(super) fn closed_functions(&self) -> Result<&BTreeSet<(String, String)>> {
        if !self.callbacks.0.is_empty() || !self.foreign.is_empty() || !self.initialization.is_empty() {
            return Err(validation("closed scope admits no callback, foreign slot or static initializer"));
        }
        Ok(&self.selected_functions)
    }
    pub(super) fn has_lifecycle(&self) -> bool {
        !self.initialization.is_empty() || self.semantic.lifecycle_features.contains("lang.cleanup")
    }

    /// Only selected owners supply storage. A provider may be reached by
    /// multiple paths and is initialized exactly once.
    pub(super) fn static_plan(&self) -> Result<super::native_static::Plan> {
        if self.initialization != self.semantic.finish()? {
            return Err(validation("static initialization order differs from selected closure"));
        }
        for (owner, (_, roots)) in &self.semantic.static_roots {
            let selected = self.semantic.rows.get(owner).and_then(|rows| rows.get("static_variables"));
            if !roots.iter().eq(selected.into_iter().flatten()) {
                return Err(validation("selected owner has omitted static declarations or stale revisions"));
            }
        }
        if self.initialization.is_empty() { return Ok(Default::default()); }
        let mut images = BTreeMap::new();
        for (owner, _) in &self.initialization {
            if !images.contains_key(owner) {
                images.insert(owner, self.semantic.graphs[owner].static_literals().map_err(validation)?);
            }
        }
        let mut slots = Vec::new();
        for (owner, hash) in &self.initialization {
            let parts = images.get_mut(owner).and_then(|image| image.remove(hash))
                .ok_or_else(|| validation(format!("missing or repeated static {owner}/{hash}")))?;
            slots.push((llmlang_spg::semantic_identity::static_revision(hash).map_err(validation)?.1.content_hash, parts));
        }
        if images.values().any(|image| !image.is_empty()) {
            return Err(validation("selected owner has omitted static declarations"));
        }
        Ok(super::native_static::Plan(slots, Default::default()))
    }

    pub(super) fn selects_function(&self, owner: &str, id: &str) -> bool {
        self.selected_functions.contains(&(owner.to_owned(), id.to_owned()))
    }

    pub(super) fn selects_binding(&self, owner: &str, interface: &str, id: &str) -> bool {
        self.bindings.contains(&(owner.to_owned(), interface.to_owned(), id.to_owned()))
    }

    /// Report whether a local or imported implementation is reached by this target.
    pub(super) fn reaches(&self, implementation: &str) -> bool {
        self.implementations.values().any(|ids| ids.contains(implementation))
    }
}

/// The target-reachable build closure of a candidate (plan items 042 and
/// 043, diagnostic publication view). For every target the candidate's
/// BINDINGS declare — plus the portable designation when they declare only
/// portable roots — the closure seeds the required build roots (the entry
/// point, the implementations the bindings select for the target, and the
/// bound implementations behind the native exports), selects the
/// target-specific implementations through the existing BINDINGS selection
/// before any dependency traversal, and walks the admitted call references
/// and selected cleanup operations of every reached package to a fixed point.
/// Each reached package resolves its package-call slots in its own import context (plan item 041), the
/// reached slots are converted to exact pins through
/// [`unified_imports::reachable_package_pins`], and the report carries the
/// implementations and package pins the build for that target requires.
/// Never fails the revision: per-target failures degrade to an unavailable
/// view with the reason.
#[cfg(test)]
pub(super) fn build_closures(server: &Server, program: &Program) -> Value {
    revision_closures(server, program, None)
}

fn revision_closures(server: &Server, program: &Program, graphs: Option<&Views>) -> Value {
    // The portable designation is always reported: it walks the entry point
    // and the portable binding roots, which every target's build shares.
    let mut targets: BTreeSet<(String, String)> = BTreeSet::from([(String::new(), String::new())]);
    for row in program.tables["bindings"].values() {
        let (Some(arch), Some(os)) = (row["arch"].as_str(), row["os"].as_str()) else {
            return json!({"available": false, "reason": "a binding row carries no target"});
        };
        if !arch.is_empty() || !os.is_empty() {
            targets.insert((arch.to_owned(), os.to_owned()));
        }
    }
    if program.unified {
        for row in program.tables["structure_bindings"].values() {
            if let Some(abi) = row["target_abi_profile"]["abi"].as_str() {
                if let Ok(target) = llmlang_spg::abi_contract::target_profile(abi) {
                    targets.insert((target.arch.into(), target.os.into()));
                }
            }
        }
    }
    let mut views = Map::new();
    for (arch, os) in &targets {
        let key = if arch.is_empty() {
            "portable".to_owned()
        } else {
            format!("{arch}-{os}")
        };
        match build_closure(server, program, (arch, os), graphs) {
            Ok(closure) => {
                let mut view = Map::new();
                view.insert("available".to_owned(), json!(true));
                for (field, value) in closure {
                    view.insert(field, value);
                }
                views.insert(key, Value::Object(view));
            }
            Err(error) => {
                views.insert(key, json!({"available": false, "reason": error.message}));
            }
        }
    }
    json!({"available": true, "targets": views})
}

impl ClosureMembers {
    /// Bind only the declarations and implementations selected by this walk.
    /// Missing classification is explicit. This inventory is not a grant.
    pub(super) fn capability_graph(
        &self,
        server: &Server,
        root: &Program,
        target: (&str, &str),
        check_disk: bool,
    ) -> Result<Value> {
        self.capability_graph_in(server, root, target, check_disk, None)
    }

    pub(super) fn capability_graph_in(
        &self,
        server: &Server,
        root: &Program,
        target: (&str, &str),
        check_disk: bool,
        replacement: Option<&Program>,
    ) -> Result<Value> {
        let mut owners = BTreeMap::from([(format!("{}[candidate]", root.name), root)]);
        for key in &self.providers {
            let provider = server
                .state
                .snapshots
                .get(key)
                .ok_or_else(|| missing("missing capability provider"))?;
            let provider = replacement.filter(|p| p.name == provider.name).unwrap_or(provider);
            owners.insert(format!("{}[{key}]", provider.name), provider);
        }
        let mut selected = BTreeMap::new();
        let mut known = self
            .semantic
            .lifecycle_features
            .iter()
            .copied()
            .map(str::to_owned)
            .collect::<BTreeSet<_>>();
        let static_plan = self.static_plan_for(target)?;
        for (_, parts) in &static_plan.0 {
            known.extend(super::dependency_upgrade::effects::static_features(parts)?.into_iter().map(str::to_owned));
        }
        for (key, owner) in owners {
            if !owner.unified {
                selected.insert(key, json!({"status":"incomplete"}));
                continue;
            }
            let index = owner.feature_index()?;
            if check_disk {
                index
                    .check_stored(&server.package_path(owner)?)
                    .map_err(validation)?;
            }
            let ids = self.implementations.get(&key);
            let mut summaries = BTreeMap::new();
            for row in index
                .rows()
                .values()
                .filter(|row| ids.is_some_and(|ids| ids.contains(&row.impl_hash)))
            {
                if let Some(names) = &row.direct_features {
                    known.extend(names.iter().cloned());
                }
                summaries.insert(&row.impl_hash, row);
            }
            if summaries.len() != ids.map_or(0, BTreeSet::len) {
                return Err(validation("missing selected function feature row"));
            }
            selected.insert(
                key,
                json!({"inputs":owner.publication_inputs()?, "functions":summaries}),
            );
        }
        let mut graph = json!({
            "registry_digest":hash(&("adr-076/v1", llmlang_spg::capabilities::NAMES))?,
            "target":target, "owners":selected, "declarations":self.semantic.rows,
            "bindings":self.bindings, "requirements":self.requirements, "links":self.links.iter().collect::<Vec<_>>(),
            "initialization":self.initialization, "known_features":known
        });
        if !static_plan.1.is_empty() {
            graph["static_startup"] = self.static_evidence(&static_plan, &graph["owners"])?;
        }
        Ok(json!({"digest":hash(&("adr-076/selected-graph/v1",&graph))?, "inventory":graph}))
    }

    /// Capture selections during the target walk, before the lowerer consumes
    /// the owner-specific links. The same interface can have several targets.
    pub(super) fn selected_bindings(&self) -> Value {
        Value::Array(self.bindings.iter().map(|(package, interface, implementation)| {
            json!({"package_name":package, "interface_hash":interface, "impl_hash":implementation})
        }).collect())
    }

    pub(super) fn receipt(&self) -> Value {
        Value::Array(self.receipts.iter().map(|((owner, slot), inputs)| {
            json!({"importer":owner, "library":slot, "version_hash":inputs["version_hash"],
                "imports":inputs["imports"]})
        }).collect())
    }
}

/// Compute the exact target graph once for both the diagnostic and the emitter.
pub(super) fn target_members(
    server: &Server, program: &Program, target: (&str, &str), shared: bool,
) -> Result<ClosureMembers> {
    target_members_in(server, program, target, shared, None)
}

/// A proposed same-version replacement is visible only while walking
/// incoming dependencies. Never install it in the live catalog or cache.
#[derive(Clone, Copy)]
struct Walk<'a> {
    views: Option<&'a Views<'a>>,
    server: &'a Server,
    replacement: Option<&'a Program>,
}

pub(super) fn target_members_in(
    server: &Server, program: &Program, target: (&str, &str), shared: bool,
    replacement: Option<&Program>,
) -> Result<ClosureMembers> {
    let entry = program.selection.entry_point.as_deref().filter(|_| !shared);
    walk_target(server, program, target, shared, replacement, entry, None)
}

/// Publication checks the union of the declared targets. A portable export
/// does not make a platform-specific entry executable on every target.
pub(super) fn publication_entry<'a>(
    program: &'a Program, target: (&str, &str),
) -> Result<Option<&'a str>> {
    let Some(entry) = program.selection.entry_point.as_deref() else { return Ok(None) };
    let row = program.tables["functions"].get(entry)
        .ok_or_else(|| validation("missing publication entry implementation"))?;
    let scope = llmlang_spg::target_scope(row).map_err(validation)?;
    Ok(llmlang_spg::target_matches(scope, target).then_some(entry))
}

#[cfg(test)]
pub(super) fn lifecycle_members(
    server: &Server, program: &Program, target: (&str, &str), replacement: Option<&Program>,
) -> Result<ClosureMembers> {
    lifecycle_members_in(server, program, target, replacement, None)
}

pub(super) fn lifecycle_members_in(
    server: &Server, program: &Program, target: (&str, &str), replacement: Option<&Program>,
    views: Option<&Views>,
) -> Result<ClosureMembers> {
    walk_target(server, program, target, false, replacement, publication_entry(program, target)?, views)
}

fn walk_target(
    server: &Server, program: &Program, target: (&str, &str), shared: bool,
    replacement: Option<&Program>, entry: Option<&str>, views: Option<&Views>,
) -> Result<ClosureMembers> {
    let view = Walk { server, replacement, views };
    let candidate_key = format!("{}[candidate]", program.name);
    let mut members = ClosureMembers::default();
    members.required.path.push(program.name.clone());
    let mut walked = BTreeSet::new();
    visit_implementation(view, program, &candidate_key, None, None, target, &mut walked, &mut members)?;
    if let Some(entry) = entry {
        if program.unified || program.tables["functions"].contains_key(entry) {
            visit_implementation(view, program, &candidate_key, Some(entry), None, target, &mut walked, &mut members)?;
        }
    }
    if program.unified && !program.tables["versions"].is_empty() {
        for binding in Server::native_catalog(program)?.values() {
            if shared && program.native_export(&binding.pin.interface_hash).is_none() {
                continue;
            }
            match binding.select(target, &program.tables["functions"]) {
                Ok((_, implementation)) => {
                    members.bindings.insert((program.name.clone(),
                        binding.pin.interface_hash.clone(), implementation.to_owned()));
                    visit_implementation(view, program, &candidate_key, Some(implementation), Some(&binding.pin.interface_hash),
                        target, &mut walked, &mut members)?;
                }
                Err(error) if error.code == "MissingImplementation" && !shared => continue,
                Err(error) => return Err(error),
            }
        }
    } else {
        for row in program.tables["bindings"].values() {
            let scope = (string(row, "arch")?, string(row, "os")?);
            let implementation = string(row, "impl_hash")?;
            if llmlang_spg::target_matches(scope, target)
                && program.tables["functions"].contains_key(implementation)
            {
                visit_implementation(view, program, &candidate_key, Some(implementation), None, target,
                    &mut walked, &mut members)?;
            }
        }
    }
    if let Some(error) = members.required.missing.take() {
        return Err(error);
    }
    members.initialization = members.semantic.finish()?;
    Ok(members)
}

/// Unpublished diagnostic root. Use the same startup and requirement
/// traversal as a real entry, without inserting a provisional function.
pub(super) fn proposed_entry_calls(
    server: &Server, owner: &Program, site: &str, references: &BTreeSet<PackageCall>,
) -> Result<ClosureMembers> {
    if !site.starts_with("proposed:") || owner.selection.entry_point.is_some()
        || !owner.tables["functions"].is_empty() || !owner.tables["bindings"].is_empty() {
        return Err(validation("proposed scope requires a fresh application"));
    }
    let key = format!("{}[candidate]", owner.name);
    let mut members = ClosureMembers::default();
    members.required.path.push(owner.name.clone());
    let view = Walk { server, replacement: None, views: None };
    let mut walked = BTreeSet::new();
    let target = super::native::LINUX_X86_64;
    visit_implementation(view, owner, &key, None, None, target, &mut walked, &mut members)?;
    visit_requirements(view, owner, &key, site, target, &mut walked, &mut members, references, &BTreeSet::new())?;
    if let Some(e) = members.required.missing.take() { return Err(e); }
    members.initialization = members.semantic.finish()?;
    Ok(members)
}

/// Use the same target walk for explicit verification roots, including
/// unbound continuations. A verification root never creates a build binding.
pub(super) fn verification_members(
    server: &Server, program: &Program, target: (&str, &str), roots: &BTreeSet<&str>,
) -> Result<ClosureMembers> {
    let key = format!("{}[candidate]", program.name);
    let mut members = ClosureMembers::default();
    members.required.path.push(program.name.clone());
    let mut walked = BTreeSet::new();
    for &root in roots {
        let function = program.tables["functions"].get(root)
            .ok_or_else(|| validation("unknown verification root"))?;
        if llmlang_spg::checked_callback::invokes_callback(&function["canonical_body"]) {
            return Err(validation("unbounded callback verification root"));
        }
        if !llmlang_spg::target_matches(llmlang_spg::target_scope(function).map_err(validation)?, target) {
            return Err(validation("verification root has an incompatible target"));
        }
        visit_implementation(Walk { server, replacement: None, views: None }, program, &key, Some(root), None, target, &mut walked, &mut members)?;
    }
    if let Some(error) = members.required.missing.take() {
        return Err(error);
    }
    members.initialization = members.semantic.finish()?;
    Ok(members)
}

fn build_closure(
    server: &Server, program: &Program, target: (&str, &str), views: Option<&Views>,
) -> Result<Map<String, Value>> {
    let members = walk_target(server, program, target, false, None, program.selection.entry_point.as_deref(), views)?;
    let mut package_pins = Map::new();
    let mut pin_errors = Map::new();
    for (owner, slots) in &members.slots {
        let Some(imports) = members.imports.get(owner) else { continue };
        match unified_imports::reachable_package_pins(imports, slots.iter().map(String::as_str)) {
            Ok(pins) => {
                package_pins.insert(owner.clone(), json!(pins));
            }
            Err(error) => {
                pin_errors.insert(owner.clone(), json!(error.to_string()));
            }
        }
    }
    // A newly created workspace can describe an empty target closure before
    // its first edit. It has no publication identity to bind to a receipt.
    let inventory = (program.unified && !program.tables["versions"].is_empty())
        .then(|| members.capability_graph(server, program, target, false))
        .transpose()?;
    let implementations: Map<_, _> = members.implementations.into_iter()
        .map(|(owner, impls)| (owner, json!(impls)))
        .collect();
    let mut report = Map::new();
    if let Some(inventory) = inventory {
        report.insert("capability_graph".into(), inventory);
    }
    // Lower bound only. An edition-wide capability inventory must be
    // complete before these facts can discharge an only_features rule.
    if !members.semantic.lifecycle_features.is_empty() {
        report.insert("lifecycle_feature_requirements".into(), json!(members.semantic.lifecycle_features));
    }
    report.insert("semantic_rows".into(), json!(members.semantic.rows));
    report.insert("initialization_order".into(), json!(members.initialization));
    report.insert("implementations".to_owned(), Value::Object(implementations));
    report.insert("package_pins".to_owned(), Value::Object(package_pins));
    report.insert("package_pin_errors".to_owned(), Value::Object(pin_errors));
    Ok(report)
}

/// Walk one reached implementation inside its owning package's own context
/// (plan item 041): its exact call pins resolve inside the owner first and
/// then across the owner's own resolved dependencies, and its package-call
/// references resolve the slot in the OWNER'S OWN import context before the
/// existing BINDINGS selection picks the target implementation (plan item
/// 042) whose dependencies are then traversed.
fn visit_implementation<'a>(
    view: Walk<'a>,
    owner: &'a Program,
    owner_key: &str,
    root: Option<&str>,
    interface: Option<&str>,
    target: (&str, &str),
    walked: &mut BTreeSet<(String, String)>,
    members: &mut ClosureMembers,
) -> Result<()> {
    let server = view.server;
    let mut edges = members
        .semantic
        .expand(view, owner, owner_key, target, root, interface)?;
    for (hash, name, operation) in edges.retained_cleanups {
        if let Some(call) = semantic::retained_cleanup(
            server,
            owner,
            &mut members.required,
            view.replacement,
            target,
            &hash,
            &name,
            &operation,
        )? {
            edges.packages.insert(call);
        }
    }
    for (interface, implementation) in edges.bindings {
        members.bindings.insert((owner.name.clone(), interface, implementation));
    }
    let first = root.is_some_and(|hash| walked.insert((owner_key.to_owned(), hash.to_owned())));
    if !first && edges.functions.is_empty() && edges.packages.is_empty() {
        return Ok(());
    }
    if let Some(hash) = root {
        if first && owner.unified {
            let body = &owner.tables["functions"][hash]["canonical_body"];
            if let Some(app) = llmlang_spg::checked_callback::Application::from_body(body).map_err(validation)? {
                if let llmlang_spg::checked_callback::Target::DirectCall(reference) = app.target {
                    members.semantic.lifecycle_features.extend(super::dependency_upgrade::callbacks::provider_closure_in(
                        server, owner, &reference.impl_hash, target, view.replacement, None)?);
                }
            }
        }
        members.selected_functions.insert((owner.name.clone(), hash.to_owned()));
        members.implementations.entry(owner_key.to_owned()).or_default().insert(hash.to_owned());
    }
    for dependency in edges.functions {
        visit_implementation(view, owner, owner_key, Some(&dependency), None, target, walked, members)?;
    }
    if !members.imports.contains_key(owner_key) {
        let imports = if owner.unified {
            unified_imports::from_rows(&owner.tables["imports"], false).map_err(validation)?
        } else {
            owner.manifest.dependencies.iter().map(|(library, version)| Import {
                library: library.clone(),
                kind: unified_imports::ImportType::NativePackage,
                version: Some(version.clone()),
            }).collect()
        };
        members.imports.insert(owner_key.to_owned(), imports);
    }
    // The linked table can only express one version per key. Collect the
    // slot before combining packages, once for each reached (owner, impl).
    // An unused declaration in another package contributes no constraint.
    let impl_hash = root.unwrap_or_default();
    let function = owner.tables["functions"].get(impl_hash).unwrap_or(&Value::Null);
    if owner.unified && function["canonical_body"].get("foreign").is_some() {
        let declaration = unified_imports::ForeignDeclaration::from_body(&function["canonical_body"])
            .map_err(validation)?;
        let slot = declaration.resolve(&members.imports[owner_key]).map_err(validation)?;
        let bound = members.foreign.entry(impl_hash.to_owned()).or_insert_with(|| {
            super::unified_native::ForeignSlot { slot: slot.clone(), owners: BTreeMap::new() }
        });
        if &bound.slot != slot {
            return Err(validation(format!(
                "incompatible owner selections for native import {} of {impl_hash} in {} and {}",
                slot.key(), bound.owners.keys().cloned().collect::<Vec<_>>().join(", "), owner.name,
            )));
        }
        bound.owners.insert(owner.name.clone(), Server::unified_version_hash(owner)?.to_owned());
    }
    if !owner.unified && !members.lowered.contains_key(owner_key) {
        let pins = owner_pins(owner).map_err(validation)?;
        members.lowered.insert(owner_key.to_owned(), pins);
    }
    // The pins of the reached caller are copied out before the recursion:
    // the walk mutates `members` while the lowered cache stays shared.
    let direct: Vec<(String, String)> = members.lowered.get(owner_key).filter(|_| first && !owner.unified)
        .and_then(|lowered| lowered.direct.get(impl_hash))
        .map(|pins| pins.iter().cloned().collect())
        .unwrap_or_default();
    for (callee, _) in &direct {
        if owner.tables["functions"].contains_key(callee) {
            visit_implementation(
                view, owner, owner_key, Some(callee), None, target, walked, members,
            )?;
            continue;
        }
        // A cross-package exact pin: the caller's own resolved context
        // owns the callee row (the admission gate searched the same
        // owners at authoring).
        let dependencies = server.dependency_packages(owner)?;
        let mut owners = dependencies.iter()
            .filter(|(_, program)| program.tables["functions"].contains_key(callee));
        let Some((id, provider)) = owners.next() else {
            return Err(validation(format!(
                "the build closure does not resolve the pinned implementation {callee}"
            )));
        };
        let provider_key = format!("{}[{id}]", provider.name);
        visit_implementation(
            view, provider, &provider_key, Some(callee), None, target, walked, members,
        )?;
    }
    let mut references: BTreeSet<PackageCall> = members.lowered.get(owner_key).filter(|_| first)
        .and_then(|lowered| lowered.packages.get(impl_hash))
        .map(|calls| calls.iter().cloned().collect())
        .unwrap_or_default();
    if first && owner.unified {
        let ast = &function["canonical_body"];
        if let Some(close) = llmlang_spg::canonical_ast::file_release::FileRelease::close_requirement(ast).map_err(validation)? {
            references.insert(close);
        } else {
            unified_ast_pins(ast, &mut references)?;
        }
    }
    visit_requirements(view, owner, owner_key, impl_hash, target, walked, members,
        &references, &edges.packages)
}

/// A pre-admission comparison can supply one independently checked call
/// without supplying a publication. Verify that exact retained requirement
/// against the real owner. Only the provider is a new graph root.
pub(super) fn verification_requirement(
    server: &Server, owner: &Program, comparison: &Program, target: (&str, &str),
    implementation: &str, reference: &PackageCall,
) -> Result<ClosureMembers> {
    let row = comparison.tables["functions"].get(implementation)
        .ok_or_else(|| validation("missing comparison function"))?;
    let function = llmlang_spg::semantic_identity::SemanticFunction::from_row(implementation, row)
        .map_err(validation)?;
    let expected = super::changes::pinned_package_requirement(
        &owner.package(), &reference.package_slot, &reference.qualified_interface,
    )?;
    if owner.name != comparison.name || !owner.unified || !comparison.unified
        || &expected != reference
        || !llmlang_spg::target_matches((&function.arch, &function.os), target)
        || comparison.tables["imports"].len() != 1
        || comparison.tables["imports"].iter().any(|(key, row)| owner.tables["imports"].get(key) != Some(row))
    {
        return Err(validation("comparison differs from its retained owner requirement"));
    }
    let mut members = ClosureMembers::default();
    members.required.path.push(owner.name.clone());
    visit_requirements(Walk { server, replacement: None, views: None }, comparison, &owner.name, implementation, target,
        &mut BTreeSet::new(), &mut members, &BTreeSet::from([reference.clone()]), &BTreeSet::new())?;
    if let Some(error) = members.required.missing.take() {
        return Err(error);
    }
    members.initialization = members.semantic.finish()?;
    Ok(members)
}

/// Replay historical adapter sites against the real provider graph. The
/// comparison rows cannot be publication roots, even after restamping the
/// transfer length. Keep this separate from active graph admission.
#[cfg(test)]
pub(super) fn compare_syscall_sites(
    server: &Server, program: &Program, target: (&str, &str), roots: &BTreeSet<&str>,
) -> Result<ClosureMembers> {
    if !program.unified || program.name != "syscalls" || program.tables["imports"].len() != 1 {
        return Err(validation("expected the syscall comparison package"));
    }
    let mut members = ClosureMembers::default();
    members.required.path.push(program.name.clone());
    let mut walked = BTreeSet::new();
    let package = program.package();
    for &root in roots {
        let row = program.tables["functions"].get(root)
            .ok_or_else(|| validation("missing adapter comparison root"))?;
        let function = llmlang_spg::semantic_identity::SemanticFunction::from_row(root, row)
            .map_err(validation)?;
        let body = &function.canonical_body["body"];
        if body["kind"] != "syscall_adapter"
            || (function.arch.as_str(), function.os.as_str()) != target
        {
            return Err(validation("expected a target-compatible comparison adapter"));
        }
        let mut sites = BTreeSet::new();
        for (_, call) in unified_source::adapter_calls(body)? {
            if call.package_slot != "builtin" || call != super::changes::pinned_package_requirement(
                &package, "builtin", &call.qualified_interface,
            )? {
                return Err(validation("adapter differs from its retained builtin requirement"));
            }
            sites.insert(call);
        }
        visit_requirements(Walk { server, replacement: None, views: None }, program, &program.name, root, target,
            &mut walked, &mut members, &sites, &BTreeSet::new())?;
    }
    if let Some(error) = members.required.missing.take() {
        return Err(error);
    }
    members.initialization = members.semantic.finish()?;
    Ok(members)
}

/// Resolve each package edge in its own retained slot before walking the
/// selected provider. Only executable sites produce lowering links.
fn visit_requirements(
    view: Walk<'_>, owner: &Program, owner_key: &str, impl_hash: &str,
    target: (&str, &str), walked: &mut BTreeSet<(String, String)>, members: &mut ClosureMembers,
    references: &BTreeSet<PackageCall>, proof: &BTreeSet<PackageCall>,
) -> Result<()> {
    let server = view.server;
    let function = owner.tables["functions"].get(impl_hash).unwrap_or(&Value::Null);
    // Resolve proof requirements in the owner's import context without
    // manufacturing a runtime call site for a contract or static root.
    for reference in references.union(proof) {
        // The slot resolves in the owner's own context (plan item 041):
        // the owner's own declared slot selects the provider publication.
        let Some((provider_id, provider)) =
            slot_provider(view, owner, reference, &mut members.required)?
        else {
            // Keep visiting other paths to detect conflicting requirements.
            continue;
        };
        members.providers.insert(provider_id.clone());
        if owner.unified {
            members.receipts.insert(
                (owner.name.clone(), reference.package_slot.clone()), provider.publication_inputs()?,
            );
        }
        let provider_key = format!("{}[{provider_id}]", provider.name);
        // The existing BINDINGS selection picks the exact target
        // implementation before its dependencies are traversed (plan
        // item 042); a target without a selected implementation fails
        // the closure view for that target only.
        // A unified call pins the caller's original requirement. The
        // selected provider may publish a different, compatible revision.
        let name = if provider.unified {
            reference.qualified_interface.as_str()
        } else {
            let interface = provider.tables["interfaces"]
                .get(&reference.required_interface_hash)
                .ok_or_else(|| validation(format!(
                    "the build closure does not resolve the required interface {}",
                    reference.required_interface_hash,
                )))?;
            string(interface, "name")?
        };
        let selected = select_package_binding(provider, reference, name, target)?;
        if let Some(app) = llmlang_spg::checked_callback::Application::from_body(&function["canonical_body"]).map_err(validation)? {
            if let llmlang_spg::checked_callback::Target::PackageCall(expected) = app.target {
                if &expected == reference {
                    let pin = llmlang_spg::checked_callback::Requirement {
                        signature_hash: reference.function_signature_hash.clone(),
                        required_contract_hash: selected.pin.required_contract_hash.clone(),
                    };
                    let key = format!("{}:native_package", reference.package_slot);
                    if !provider.unified || owner.tables["imports"].get(&key)
                        .and_then(|row| row["version"].as_str()) != Some(Server::unified_version_hash(provider)?) {
                        return Err(validation("callback provider requires the retained exact package version"));
                    }
                    // Never substitute a changed public revision on prototype
                    // equality alone. Replay the upgrade gate against the old
                    // caller-owned requirement and this target's pinned body.
                    let mut record_proof = None;
                    if llmlang_spg::checked_callback::record_operand(&owner.package()
                        .function_signature(function).map_err(validation)?.typed).is_some() {
                        record_proof = Some(super::dependency_upgrade::callbacks::records::selection(&owner.package(),&provider.package(),
                            reference,&provider.tables["functions"][selected.implementation_hash],
                            &selected.pin.required_contract_hash)?);
                    }
                    let refinement = (record_proof.is_none() && selected.interface_hash != reference.required_interface_hash)
                        .then_some((owner, reference, selected.pin.required_contract_hash.as_str()));
                    let hash = selected.implementation_hash;
                    members.semantic.lifecycle_features.extend(super::dependency_upgrade::callbacks::provider_closure_in(
                        server,provider,hash,target,view.replacement,refinement)?);
                    let row = &provider.tables["functions"][hash];
                    let function = llmlang_spg::semantic_identity::SemanticFunction::from_row(hash, row).map_err(validation)?;
                    let signature = provider.package().function_signature(row).map_err(validation)?;
                    llmlang_spg::checked_callback::check_provider(&publication_view(server,provider)?, &function, &signature.typed, &pin).map_err(validation)?;
                    let site = (impl_hash.to_owned(), reference.clone());
                    let checked = (hash.to_owned(), selected.resolved_dependent_binding(target, &provider.publication_inputs()?)?, record_proof);
                    if members.callbacks.0.insert(site, checked.clone()).is_some_and(|old| old != checked) {
                        return Err(validation("ambiguous selected callback authorization"));
                    }
                }
            }
        }
        let implementation = selected.implementation_hash;
        if provider.unified {
            members.bindings.insert((provider.name.clone(),
                selected.interface_hash.clone(), implementation.to_owned()));
        }
        if owner.unified {
            members.requirements.insert((owner.name.clone(), impl_hash.to_owned(), reference.clone(), implementation.to_owned()));
        }
        if provider.unified && references.contains(reference) {
            let key = (impl_hash.to_owned(), reference.clone());
            if super::startup_frame::reserved_output::covers(function)
                || super::file_buffer::covers(function)
                || super::stream_dispatch::covers(function) && reference.qualified_interface.starts_with("stdlib.io.")
                || super::startup_frame::ordinary_output::covers(function)
                || super::startup_frame::project_helper::covers(function)
                || super::startup_frame::ordinary_launcher::covers(function)
                || super::record_call::tail(function)
                || super::structural_result::nominal::external(function)?.is_some()
                || super::foreign_tail::covers(function)
                || function["canonical_body"]["body"]["kind"] == "checked_apply"
                || super::native::dependent_tail::is_body(&function["canonical_body"])
                || llmlang_spg::canonical_ast::bootstrap_stdio_forward::ordinary(&function["canonical_body"]).is_some()
                || matches!(function["canonical_body"]["body"]["kind"].as_str(), Some("file_release" | "file_open" | "file_close" | "file_seek" | "file_acquisition" | "file_read" | "file_write" | "stdio_entry" | "literal_write_loop" | "linux_errno_adapter"))
            {
                let binding = selected.resolved_dependent_binding(target, &provider.publication_inputs()?)?;
                if members.dependent_bindings.insert(key.clone(), binding.clone())
                    .is_some_and(|earlier| earlier != binding)
                {
                    return Err(validation("ambiguous binding for the dependent call"));
                }
            }
            if members.links.insert(key, implementation.to_owned())
                .is_some_and(|earlier| earlier != implementation)
            {
                return Err(validation("ambiguous owner-specific package call"));
            }
        }
        members.slots
            .entry(owner_key.to_owned())
            .or_default()
            .insert(reference.package_slot.clone());
        members.semantic.dependencies.entry(owner_key.into()).or_default().insert(provider_key.clone());
        members.required.path.push(provider.name.clone());
        visit_implementation(
            view, provider, &provider_key, Some(implementation), Some(&selected.interface_hash), target,
            walked, members,
        )?;
        members.required.path.pop();
    }
    Ok(())
}

pub(super) struct SelectedPackageBinding<'a> {
    pub interface_hash: String,
    pub implementation_hash: &'a str,
    pub binding_target: (String, String),
    pub(super) pin: super::native::InterfacePin,
}

impl SelectedPackageBinding<'_> {
    /// Retain the selected interface, scope and exact provider import pins.
    pub(super) fn resolved_dependent_binding(
        &self, target: super::native::Target<'_>, provider_inputs: &Value,
    ) -> Result<obligations::ResolvedBinding> {
        if provider_inputs["version_hash"] != self.pin.version_hash {
            return Err(validation("dependent provider inputs have a different selected version"));
        }
        let inputs_hash = obligations::dependent_provider_inputs(&self.pin.version_hash, &provider_inputs["imports"])?;
        Ok(obligations::ResolvedBinding {
            target_arch: target.0.into(),
            target_os: target.1.into(),
            binding_arch: self.binding_target.0.clone(),
            binding_os: self.binding_target.1.clone(),
            interface: self.pin.clone(),
            provider_inputs_hash: Some(inputs_hash),
        })
    }
}

/// Select the target implementation and check its prototype against the
/// retained unified requirement. Contract refinement is a separate check.
pub(super) fn select_package_binding<'a>(
    provider: &'a Program,
    reference: &PackageCall,
    name: &str,
    target: super::native::Target<'_>,
) -> Result<SelectedPackageBinding<'a>> {
    let catalog = Server::native_catalog(provider)?;
    let binding = catalog.get(name).ok_or_else(|| validation(format!(
        "the build closure has no binding for interface {name}"
    )))?;
    let (binding_target, implementation) = binding.select(target, &provider.tables["functions"])
        .map_err(validation)?;
    let interface_hash = &binding.pin.interface_hash;
    if provider.unified {
        let interface = &provider.tables["interfaces"][interface_hash];
        let function = &provider.tables["functions"][implementation];
        if interface["function_signature_hash"] != reference.function_signature_hash
            || function["function_signature_hash"] != reference.function_signature_hash
        {
            return Err(validation(format!("selected prototype differs for {name}")));
        }
    }
    // The catalog borrows its implementation spelling from the binding.
    // Return the equal key from the selected provider's function table.
    let (implementation, _) = provider.tables["functions"].get_key_value(implementation)
        .ok_or_else(|| validation(format!("missing selected implementation for {name}")))?;
    Ok(SelectedPackageBinding {
        interface_hash: interface_hash.clone(),
        implementation_hash: implementation,
        binding_target: (binding_target.0.to_owned(), binding_target.1.to_owned()),
        pin: binding.pin.clone(),
    })
}

/// Resolve only the slot of the reached caller in the owner's own scope.
fn slot_provider<'a>(
    view: Walk<'a>, owner: &Program, reference: &PackageCall,
    required: &mut super::unified_resolution::RequiredPins,
) -> Result<Option<(&'a String, &'a Program)>> {
    let server = view.server;
    let slot = reference.package_slot.as_str();
    if !owner.unified {
        let pin = owner.manifest.dependencies.get(slot).ok_or_else(|| {
            validation(format!("the package call slot {slot} is not declared"))
        })?;
        let (id, provider) = server.dependency(slot, pin)?;
        return Ok(Some((id, provider)));
    }
    let imports = unified_imports::from_rows(&owner.tables["imports"], false)
        .map_err(validation)?;
    let row = imports.iter()
        .find(|row| row.library == slot
            && row.kind == unified_imports::ImportType::NativePackage)
        .ok_or_else(|| validation(format!("the package call slot {slot} is not declared")))?;
    required.select_in(server, owner, row, view.replacement)
}

/// Validate every unified candidate. The historical projection remains
/// optional because historical structure bindings cannot always be expressed.
pub(super) fn check_revision(server: &Server, program: &Program) -> Result<()> {
    check_revision_projection(server, program, None).map(drop)
}

/// Reuse the projection computed by the mandatory gate only within this
/// immutable verification call. Commit still checks the final stamped rows.
pub(super) fn check_revision_projection(server: &Server, program: &Program, views: Option<&Views>) -> Result<Option<Value>> {
    if !program.unified && !program.selection.publication_projection {
        return Ok(None);
    }
    let graph = owner_graph(server, program, views)?;
    let selection = publication_selection(program)?;
    let manifest = selected_manifest_from_graph(&graph, &selection).map_err(validation)?;
    let mut checked = None;
    if program.unified {
        let version = Server::unified_version_hash(program)?;
        if manifest.version_hash().map_err(validation)? != version {
            return Err(validation("unified publication selection differs from the stamped manifest"));
        }
        let projection = manifest.projection().map_err(validation)?;
        if projection != program.tables["versions"][version]["selected_manifest"] {
            return Err(validation("unified publication selection differs from the stamped manifest"));
        }
        checked = Some(json!({"available": true, "version_hash": version, "projection": projection}));
    }
    validate_membership_closure(&graph, &manifest).map_err(validation)?;
    if program.unified { semantic::check_bound_lifecycle(&graph, program)?; }
    Ok(checked)
}

/// Reconstruct the SelectedManifest of an imported unified package and
/// recompute its VersionHash at import (plan item 062, U-VER-2 to U-VER-6 at
/// the publication level). The library's record codec already recomputed the
/// VersionHash from the carried manifest bytes when the package was read
/// (plan item 028); this check re-derives the same facts from the loaded
/// rows instead of trusting the decode: the claimed manifest must be its own
/// canonical projection, its recomputed VersionHash must equal the
/// self-verifying VERSIONS row key, and the reconstruction — the selection
/// recovered from the claimed manifest's explicit roots and keyed
/// collections — must re-project identically over the package's own
/// publication view, so substituted stamped tuples, content that does not
/// re-project to the claimed manifest and orphans fail closed before the
/// package is admitted.
pub(super) fn check_import(server: &Server, program: &Program) -> Result<()> {
    if !program.unified {
        return Ok(());
    }
    let version_hash = Server::unified_version_hash(program)?;
    let row = &program.tables["versions"][version_hash];
    let document = &row["selected_manifest"];
    let claimed: llmlang_spg::selected_manifest::SelectedManifest =
        serde_json::from_value(document.clone()).map_err(validation)?;
    if claimed.projection().map_err(validation)? != *document {
        return Err(validation("the claimed selected manifest is not its canonical projection"));
    }
    if claimed.version_hash().map_err(validation)? != version_hash {
        return Err(validation("the claimed VersionHash does not match the carried manifest"));
    }
    // The package.pb metadata is stored separately. Its executable
    // entry must still be the one selected by the hashed manifest.
    let entry = claimed.roots.iter().find_map(|root| match root {
        llmlang_spg::selected_manifest::SemanticRoot::EntryPoint { impl_hash } => {
            Some(impl_hash.as_str())
        }
        _ => None,
    });
    if entry != program.selection.entry_point.as_deref() {
        return Err(validation("package entry point differs from the selected manifest"));
    }
    let graph = publication_view(server, program)?;
    validate_membership_closure(&graph, &claimed).map_err(validation)?;
    if program.unified { semantic::check_bound_lifecycle(&graph, program)?; }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::changes;
    use crate::changes::Selection;
    use llmlang_spg::{language_component_registry_digest, Manifest};
    use serde_json::json;
    use std::collections::BTreeMap;

    fn exact_program() -> Program {
        use llmlang_spg::structure::Declaration;
        use llmlang_spg::structure_layout::{exact_declaration_row, ExactLayout, TargetAbiProfile};

        let declaration: Declaration = serde_json::from_value(json!({
            "name": "exact_abi.Socket", "parents": [], "copy_policy": "copyable",
            "fields": [{"name": "port", "type": "U16"}],
        })).unwrap();
        let row = exact_declaration_row(&declaration, |_| unreachable!("scalar record")).unwrap();
        let structure = row["struct_impl_hash"].as_str().unwrap().to_owned();
        let target = TargetAbiProfile { abi: "linux-x86_64-sysv".into(), version: 1 };
        let layout = ExactLayout::derive_record(
            &structure, &declaration, target.clone(),
            serde_json::from_value(json!({"port": {"byte_order": "net"}})).unwrap(), |_| None,
        ).unwrap();
        let layout_hash = layout.layout_hash().to_owned();
        let type_hash = layout.type_hash().unwrap().to_owned();
        let version_hash = changes::version_identity("1").unwrap();
        let binding_key = format!(
            "{version_hash}:{}:{}:{}",
            declaration.name, target.abi, target.version
        );
        let mut package = llmlang_spg::Package::empty(Manifest {
            language_version: llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: language_component_registry_digest(),
            dependencies: BTreeMap::new(),
        });
        for (table, key, value) in [
            ("structures", structure.clone(), row),
            ("structure_layouts", layout_hash.clone(), json!(layout)),
            ("structure_types", type_hash.clone(),
                json!({"type_hash": type_hash, "layout_hash": layout_hash})),
            ("structure_bindings", binding_key.clone(), json!({
                "version_hash": version_hash, "structure_name": declaration.name,
                "target_abi_profile": target, "type_hash": type_hash,
            })),
        ] {
            package.tables.get_mut(table).unwrap().insert(key, value);
        }
        let binding_hash = changes::binding_identity(&package, &version_hash).unwrap();
        package.tables.get_mut("versions").unwrap().insert(version_hash.clone(), json!({
            "version_hash": version_hash, "version": "1", "binding_hash": binding_hash,
        }));
        Program {
            name: "exact_abi".into(),
            selection: Selection { binding_version: Some("1".into()), entry_point: None, publication_projection: false },
            manifest: package.manifest.clone(),
            tables: package.tables,
            unified: false,
        }
    }

    #[test]
    fn exact_structure_candidate_reports_its_projection() {
        let source = crate::tests::private_state_directory();
        let server = Server::open(source.path()).unwrap();
        let program = exact_program();
        let report = diagnostic(&server, &program);
        assert_eq!(report["available"], json!(true), "{report}");
        let hash = report["version_hash"].as_str().unwrap();
        assert_eq!(hash.len(), 64);
        let projection = &report["projection"];
        let expected_structure = program.tables["structures"].keys().next().unwrap().clone();
        assert_eq!(
            projection["structures"][0],
            json!(expected_structure),
            "the bound structure enters through its exact binding"
        );
        assert_eq!(projection["structure_bindings"].as_array().unwrap().len(), 1);
        assert_eq!(projection["roots"], json!([]));
        assert_eq!(
            projection["profile"],
            json!(llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION),
            "the profile is the manifest language version (I-4)"
        );
        // Recomputing is deterministic.
        let again = diagnostic(&server, &program);
        assert_eq!(report, again);
    }

    #[test]
    fn historical_structure_bindings_report_the_projection_unavailable() {
        use llmlang_spg::structure::Declaration;

        let source = crate::tests::private_state_directory();
        let server = Server::open(source.path()).unwrap();
        let mut package = llmlang_spg::Package::empty(Manifest {
            language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: language_component_registry_digest(),
            dependencies: BTreeMap::new(),
        });
        let declaration: Declaration = serde_json::from_value(json!({
            "name": "legacy.Pair", "parents": [], "copy_policy": "copyable",
            "fields": [{"name": "v", "type": "I64"}],
        })).unwrap();
        let structure = package.stage_structure(&declaration).unwrap();
        let version_hash = changes::version_identity("1").unwrap();
        package.tables.get_mut("versions").unwrap().insert(version_hash.clone(), json!({
            "version_hash": version_hash, "version": "1", "binding_hash": version_hash,
        }));
        package.tables.get_mut("structure_bindings").unwrap().insert(
            format!("{version_hash}:legacy.Pair"),
            json!({
                "version_hash": version_hash, "name": "legacy.Pair",
                "struct_impl_hash": structure,
            }),
        );
        let program = Program {
            name: "legacy".into(),
            selection: Selection { binding_version: Some("1".into()), entry_point: None, publication_projection: false },
            manifest: package.manifest.clone(),
            tables: package.tables,
            unified: false,
        };
        let report = diagnostic(&server, &program);
        assert_eq!(report["available"], json!(false), "{report}");
        assert!(
            report["reason"].as_str().unwrap().contains("exact structure bindings"),
            "{report}"
        );
    }

    #[test]
    fn verify_workspace_reports_the_publication_projection() {
        let source = crate::tests::private_state_directory();
        let mut author = Server::open(source.path()).unwrap();
        let workspace = author.call("create_package", json!({
            "name": "projected",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
        })).unwrap();
        let changed = author.call("apply_change_set", json!({
            "workspace_id": workspace["workspace_id"], "expected_revision": 0,
            "idempotency_key": "projection-report",
            "operations": [
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "first", "signature": "() -> I64 effects(suspends)",
                 "canonical_body": "{ let mut n: U64 = 128u64; while n > 0u64 { n = n - 1u64; } 19i64 }",
                 "provided_contract": {"local": "plain"}},
                {"op": "put_interface", "id": "export", "name": "projected.first",
                 "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "export"},
                 "implementation": {"local": "first"}, "expected_implementation": null},
            ],
        })).unwrap();
        let scope = json!({
            "workspace_id": workspace["workspace_id"], "expected_revision": changed["revision"],
        });
        let verified = author.call("verify_workspace", scope).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        let report = &verified["publication_projection"];
        assert_eq!(report["available"], json!(true), "{verified}");
        let projection = &report["projection"];
        let first = changed["identities"]["first"].as_str().unwrap();
        assert_eq!(projection["implementations"], json!([first]));
        assert_eq!(projection["interfaces"].as_array().unwrap().len(), 1);
        assert_eq!(projection["bindings"].as_array().unwrap().len(), 1);
        assert_eq!(projection["roots"], json!([]), "no entry point is selected");
        assert_eq!(
            projection["profile"], json!(llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION),
            "the profile is the manifest language version (I-4)"
        );
        assert_eq!(report["version_hash"].as_str().unwrap().len(), 64);
        // A re-verify of the unchanged revision reports the identical digest.
        let scope = json!({
            "workspace_id": workspace["workspace_id"], "expected_revision": changed["revision"],
        });
        let again = author.call("verify_workspace", scope).unwrap();
        assert_eq!(again["publication_projection"], verified["publication_projection"]);
    }

    /// One callable candidate whose selection also carries a historical
    /// (V15 family) structure binding: the projection cannot represent it,
    /// so the flagged gate fails while the historical path stays intact.
    fn gated_workspace(server: &mut Server) -> (String, u64) {
        let workspace = server.call("create_package", json!({
            "name": "gated",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
        })).unwrap();
        let changed = server.call("apply_change_set", json!({
            "workspace_id": workspace["workspace_id"], "expected_revision": 0,
            "idempotency_key": "gated-candidate",
            "operations": [
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "first", "signature": "() -> I64 effects(suspends)",
                 "canonical_body": "{ let mut n: U64 = 128u64; while n > 0u64 { n = n - 1u64; } 19i64 }",
                 "provided_contract": {"local": "plain"}},
                {"op": "put_interface", "id": "export", "name": "gated.first",
                 "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "export"},
                 "implementation": {"local": "first"}, "expected_implementation": null},
                {"op": "put_structure", "id": "pair", "name": "gated.Pair",
                 "fields": [{"name": "v", "type": "I64"}], "parents": [],
                 "copy_policy": "copyable", "cleanup": null, "resource": null,
                 "contract_hash": null},
                {"op": "bind_structure", "name": "gated.Pair",
                 "structure": {"local": "pair"}, "expected_structure": null},
            ],
        })).unwrap();
        let id = workspace["workspace_id"].as_str().unwrap().to_owned();
        (id, changed["revision"].as_u64().unwrap())
    }

    fn set_flag(server: &mut Server, workspace_id: &str, enabled: bool) {
        server
            .state
            .workspaces
            .get_mut(workspace_id)
            .expect("workspace")
            .program
            .selection
            .publication_projection = enabled;
    }

    #[test]
    fn historical_projection_opt_in_rolls_back_atomically() {
        let source = crate::tests::private_state_directory();
        let mut author = Server::open(source.path()).unwrap();
        let (workspace_id, revision) = gated_workspace(&mut author);
        let scope = json!({"workspace_id": workspace_id, "expected_revision": revision});

        // Unflagged: the historical path is untouched and verify succeeds.
        let verified = author.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        assert_eq!(verified["publication_projection"]["available"], json!(false));

        // Flagged: the gate runs in verify and rejects the candidate.
        set_flag(&mut author, &workspace_id, true);
        let error = author.call("verify_workspace", scope.clone()).unwrap_err();
        assert!(
            error.message.contains("exact structure bindings"),
            "verify verdict: {error}"
        );

        // The commit gate is the same implementation and fails before
        // anything is written: no snapshot of the candidate is recorded,
        // nothing is published and the committed state stays untouched.
        // (create_package itself registers the empty program as the base
        // snapshot; it must stay the only one.)
        let base_snapshots: Vec<_> = author.state.snapshots.keys().cloned().collect();
        let error = author.call("commit_workspace", scope.clone()).unwrap_err();
        assert!(
            error.message.contains("exact structure bindings"),
            "commit verdict: {error}"
        );
        let after: Vec<_> = author.state.snapshots.keys().cloned().collect();
        assert_eq!(after, base_snapshots, "a failed commit must not record a snapshot");
        let destination = author.package_path(
            &author.state.workspaces[&workspace_id].program,
        ).unwrap();
        assert!(!destination.exists(), "{destination:?}");

        // Verify and commit give one verdict for the flagged candidate.
        let flagged = author.call("verify_workspace", scope.clone()).unwrap_err();
        let committed = author.call("commit_workspace", scope).unwrap_err();
        assert_eq!(flagged.message, committed.message);

        // Unflagging restores the historical publication path: the commit
        // succeeds after the failed attempts, so nothing was left locked.
        set_flag(&mut author, &workspace_id, false);
        let published = author.call("commit_workspace", json!({
            "workspace_id": workspace_id, "expected_revision": revision,
        })).unwrap();
        assert_eq!(published["version"], json!("1"));
        assert!(author.state.snapshots.contains_key(published["snapshot_id"].as_str().unwrap()));
    }

    #[test]
    fn flagged_clean_candidates_pass_the_gate() {
        let source = crate::tests::private_state_directory();
        let mut author = Server::open(source.path()).unwrap();
        let workspace = author.call("create_package", json!({
            "name": "flagged_clean",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
        })).unwrap();
        let changed = author.call("apply_change_set", json!({
            "workspace_id": workspace["workspace_id"], "expected_revision": 0,
            "idempotency_key": "flagged-clean",
            "operations": [
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "first", "signature": "() -> I64 effects(suspends)",
                 "canonical_body": "{ let mut n: U64 = 128u64; while n > 0u64 { n = n - 1u64; } 19i64 }",
                 "provided_contract": {"local": "plain"}},
                {"op": "put_interface", "id": "export", "name": "flagged_clean.first",
                 "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "export"},
                 "implementation": {"local": "first"}, "expected_implementation": null},
            ],
        })).unwrap();
        let id = workspace["workspace_id"].as_str().unwrap().to_owned();
        set_flag(&mut author, &id, true);
        let scope = json!({
            "workspace_id": workspace["workspace_id"], "expected_revision": changed["revision"],
        });
        let verified = author.call("verify_workspace", scope).unwrap();
        assert_eq!(verified["report"]["ok"], json!(true), "{verified}");
        assert_eq!(verified["publication_projection"]["available"], json!(true));
    }

    #[test]
    fn graph_reuse_requires_the_borrowed_revision() {
        let directory = crate::tests::private_state_directory();
        let mut server = Server::open(directory.path()).unwrap();
        let workspace = server.call("create_package", json!({
            "name": "borrowed", "unified": true,
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
        })).unwrap();
        let root = &server.state.workspaces[workspace["workspace_id"].as_str().unwrap()].program;
        let views = Views::new(&server, root);
        let graph = owner_graph(&server, root, Some(&views)).unwrap();
        let repeated = owner_graph(&server, root, Some(&views)).unwrap();
        assert!(Arc::ptr_eq(&graph, &repeated));
        let mut replacement = root.clone();
        let separate = owner_graph(&server, &replacement, Some(&views)).unwrap();
        assert!(!Arc::ptr_eq(&graph, &separate));
        replacement.tables.get_mut("functions").unwrap().insert("invalid".into(), json!({}));
        assert!(owner_graph(&server, &replacement, Some(&views)).is_err());
        views.during(|| {
            let nested = || owner_graph(&server, root, None).unwrap();
            assert!(Arc::ptr_eq(&graph, &nested()));
            assert!(owner_graph(&server, &replacement, None).is_err());
            let other = Views::new(&server, root);
            other.during(|| assert!(!Arc::ptr_eq(&graph, &nested())));
            assert!(Arc::ptr_eq(&graph, &nested()));
        });
        assert!(!Arc::ptr_eq(&graph, &owner_graph(&server, root, None).unwrap()));
        let next = Views::new(&server, root);
        let fresh = owner_graph(&server, root, Some(&next)).unwrap();
        assert!(!Arc::ptr_eq(&graph, &fresh));
    }

    #[test]
    fn unflagged_unified_selection_is_mandatory_at_verify_and_commit() {
        let directory = crate::tests::private_state_directory();
        let mut server = Server::open(directory.path()).unwrap();
        let workspace = server.call("create_package", json!({
            "name": "mandatory", "unified": true,
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
        })).unwrap();
        let id = workspace["workspace_id"].as_str().unwrap();
        let empty = build_closures(&server, &server.state.workspaces[id].program);
        assert_eq!(empty["targets"]["portable"]["available"], true, "{empty}");
        assert!(empty["targets"]["portable"].get("capability_graph").is_none());
        let index = server.call("inspect_spg", json!({"workspace_id":id, "table":"function_features"})).unwrap();
        assert_eq!(index["tables"]["function_features"], json!({}));
        let staged = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": 0, "idempotency_key": "mandatory",
            "operations": [
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "main", "signature": "() -> ExitStatus",
                 "canonical_body": "{ return 1i32; }", "provided_contract": {"local": "plain"}},
                {"op": "set_entry_point", "implementation": {"local": "main"},
                 "expected_implementation": null},
            ],
        })).unwrap();
        let scope = json!({"workspace_id": id, "expected_revision": staged["revision"]});
        server.call("verify_workspace", scope.clone()).unwrap();
        let program = &mut server.state.workspaces.get_mut(id).unwrap().program;
        assert!(!program.selection.publication_projection);
        program.tables.get_mut("versions").unwrap().clear();
        assert!(check_revision(&server, &server.state.workspaces[id].program).is_err());
        for operation in ["verify_workspace", "commit_workspace"] {
            assert!(server.call(operation, scope.clone()).is_err());
            assert!(server.state.snapshots.is_empty());
            assert!(!server.root.join("pending-package").exists());
        }
    }

    /// One unified candidate with static-variable storage (plan item 045):
    /// two exact structure revisions — the nested member `lifecycle.Inner`
    /// and the variable's own type `lifecycle.Pair` — and declared static
    /// variables whose rows bind the owning package name (U-SV-2, U-SV-5).
    /// `reverse` flips the table insertion order for the determinism
    /// fixture; the content is identical either way. Returns (program,
    /// (variable name, hash) pairs, structure hashes, VersionHash).
    fn lifecycle_program(
        name: &str, statics: &[&str], reverse: bool,
    ) -> (Program, Vec<(String, String)>, Vec<String>, String) {
        use llmlang_spg::selected_manifest::SelectedManifest;
        use llmlang_spg::semantic_identity::static_revision_key;
        use llmlang_spg::structure::Declaration;
        use llmlang_spg::structure_layout::{exact_declaration_row, ExactLayout, TargetAbiProfile};

        let edition = llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION;
        let manifest = llmlang_spg::Manifest {
            language_version: edition.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: BTreeMap::new(),
        };
        let mut package =
            llmlang_spg::Package::empty(manifest.clone()).as_unified_profile().unwrap();
        let inner: Declaration = serde_json::from_value(json!({
            "name": "lifecycle.Inner", "parents": [], "copy_policy": "copyable",
            "fields": [{"name": "value", "type": "I64"}],
        })).unwrap();
        let inner_row = exact_declaration_row(&inner, |_| unreachable!("scalar record")).unwrap();
        let inner_structure = inner_row["struct_impl_hash"].as_str().unwrap().to_owned();
        let inner_identity = inner_row["identity_hash"].as_str().unwrap().to_owned();
        let pair: Declaration = serde_json::from_value(json!({
            "name": "lifecycle.Pair", "parents": [], "copy_policy": "copyable",
            "fields": [
                {"name": "first", "type": "I64"},
                {"name": "second", "type": {"struct_impl_hash": inner_structure}},
            ],
        })).unwrap();
        let pair_row = exact_declaration_row(&pair, |pin| {
            if pin == inner_structure {
                Ok(inner_identity.clone())
            } else {
                unreachable!("the pair declares exactly one nested structure")
            }
        }).unwrap();
        let pair_structure = pair_row["struct_impl_hash"].as_str().unwrap().to_owned();
        let target = TargetAbiProfile { abi: "linux-x86_64-sysv".into(), version: 1 };
        let inner_layout = ExactLayout::derive_record(
            &inner_structure, &inner, target.clone(),
            serde_json::from_value(json!({})).unwrap(), |_| None,
        ).unwrap();
        let inner_layout_hash = inner_layout.layout_hash().to_owned();
        let inner_type_hash = inner_layout.type_hash().unwrap();
        let pair_layout = ExactLayout::derive_record(
            &pair_structure, &pair, target.clone(),
            serde_json::from_value(json!(
                {"second": {"layout_hash": inner_layout_hash}}
            )).unwrap(),
            |pin| (pin == inner_layout_hash).then_some(&inner_layout),
        ).unwrap();
        let pair_layout_hash = pair_layout.layout_hash().to_owned();
        let pair_type_hash = pair_layout.type_hash().unwrap();
        let variables: Vec<(String, String)> = statics.iter().map(|variable| (
            variable.to_string(),
            static_revision_key(name,
                variable, &pair_structure, "Pair { first: 0, second: Inner { value: 0 } }",
            ).unwrap(),
        )).collect();
        let selected = SelectedManifest {
            profile: edition.into(),
            implementations: vec![], interfaces: vec![], bindings: vec![],
            structure_bindings: vec![],
            imports: vec![], exports: vec![], constants: vec![],
            structures: vec![inner_structure.clone(), pair_structure.clone()],
            static_variables: variables.iter().map(|(_, hash)| llmlang_spg::semantic_identity::static_revision(hash).unwrap().1).collect(),
            contract_requests: vec![], roots: vec![],
        };
        let version_hash = selected.version_hash().unwrap();
        let mut rows: Vec<(&'static str, String, Value)> = vec![
            ("structures", inner_structure.clone(), inner_row),
            ("structures", pair_structure.clone(), pair_row),
            ("structure_layouts", inner_layout_hash.clone(), json!(inner_layout)),
            ("structure_layouts", pair_layout_hash.clone(), json!(pair_layout)),
            ("structure_types", inner_type_hash.clone(),
                json!({"type_hash": inner_type_hash, "layout_hash": inner_layout_hash})),
            ("structure_types", pair_type_hash.clone(),
                json!({"type_hash": pair_type_hash, "layout_hash": pair_layout_hash})),
            ("versions", version_hash.clone(),
                json!({"version_hash": version_hash, "selected_manifest": selected.projection().unwrap()})),
        ];
        for (variable, hash) in &variables {
            rows.push(("static_variables", hash.clone(), json!({
                "name": variable,
                "struct_impl_hash": pair_structure,
                "canonical_initializer": "Pair { first: 0, second: Inner { value: 0 } }",
            })));
        }
        if reverse {
            rows.reverse();
        }
        for (table, key, value) in rows {
            package.tables.get_mut(table).unwrap().insert(key, value);
        }
        let program = Program {
            name: name.into(),
            selection: Selection {
                binding_version: None, entry_point: None, publication_projection: true,
            },
            manifest: package.manifest.clone(),
            tables: package.tables,
            unified: true,
        };
        (program, variables, vec![inner_structure, pair_structure], version_hash)
    }

    /// The lifecycle dependency closure (plan item 045): the declared static
    /// variables are the explicit lifecycle selection (U-SV-3), the
    /// projection binds each row over the owning package name (U-SV-5) and
    /// the closure resolves every selected row's exact structure revision
    /// through the graph's typed static-variable edge — the variable's own
    /// structure and the nested member reached through the declaration's
    /// structure references close into the membership and the VersionHash.
    /// The first profile's initializers are closed structure literals
    /// (ADR-062), so no call-carrying lifecycle body exists. The gate
    /// closes the selection idempotently.
    #[test]
    fn static_variable_lifecycle_selection_closes_over_the_exact_chain() {
        let source = crate::tests::private_state_directory();
        let server = Server::open(source.path()).unwrap();
        let (program, variables, mut structures, _) =
            lifecycle_program("lifecycle", &["counter"], false);
        structures.sort();
        let report = diagnostic(&server, &program);
        assert_eq!(report["available"], json!(true), "{report}");
        let projection = &report["projection"];
        let counter = &variables[0].1;
        assert_eq!(projection["static_variables"], json!([llmlang_spg::semantic_identity::static_revision(&counter).unwrap().1]), "{report}");
        assert_eq!(
            projection["structures"], json!(structures),
            "the static variable resolves its exact structure revision and \
             the nested member through the declaration edges",
        );
        assert_eq!(report["version_hash"].as_str().unwrap().len(), 64);
        // The gate re-projects the claimed lifecycle selection and
        // requires it to close: re-validating the validated manifest is the
        // same operation.
        check_revision(&server, &program).unwrap();
        // Recomputing is deterministic.
        let again = diagnostic(&server, &program);
        assert_eq!(report, again);
    }

    /// A static alone reaches both nested declarations. The selected binding
    /// adds its exact nested layouts only on the matching native target.
    #[test]
    fn static_binding_selects_native_layout_chain_and_rejects_mutations() {
        let source = crate::tests::private_state_directory();
        let server = Server::open(source.path()).unwrap();
        let (mut program, variables, structures, _) =
            lifecycle_program("lifecycle", &["counter"], false);
        let mut package = program.package();
        let pair = package.tables["structure_types"].iter().find(|(_, ty)| {
            package.tables["structure_layouts"][ty["layout_hash"].as_str().unwrap()]["struct_impl_hash"]
                == structures[1]
        }).unwrap().0.clone();
        let linux = crate::native::LINUX_X86_64;
        package.tables.get_mut("structure_bindings").unwrap().insert("staged".into(), json!({
            "structure_name":"lifecycle.Pair", "type_hash":pair,
            "target_abi_profile":TargetAbiProfile::for_native_target(linux).unwrap(),
        }));
        changes::stamp_unified_selection("lifecycle", &mut package, None, []).unwrap();
        program.tables = package.tables;
        check_revision(&server, &program).unwrap();
        let targets: Vec<_> = llmlang_spg::BUILD_TARGETS.iter().copied()
            .filter(|&t| crate::dependency_upgrade::lifecycle::selected_target(&program, t))
            .collect();
        assert_eq!(targets, [linux]);
        let report = build_closures(&server, &program);
        let key = "lifecycle[candidate]";
        let native = &report["targets"]["x86_64-linux"];
        assert_eq!(native["initialization_order"], json!([[key, variables[0].1]]), "{report}");
        let rows = &native["semantic_rows"][key];
        assert_eq!(rows["structure_types"], json!([pair]));
        assert_eq!(rows["structure_layouts"].as_array().unwrap().len(), 2);
        assert_eq!(rows["structures"].as_array().unwrap().len(), 2);
        assert!(report["targets"]["portable"]["semantic_rows"][key]["structure_layouts"].is_null());
        let error = target_members(&server, &program, crate::native::MACOS_AARCH64, false).err().unwrap();
        assert!(error.message.contains("missing structure binding"), "{error}");
        for (table, field) in [("structure_bindings", "version_hash"), ("structure_bindings", "type_hash"),
            ("structure_types", "layout_hash")] {
            let mut changed = program.clone();
            changed.tables.get_mut(table).unwrap().values_mut().next().unwrap()[field] = json!("ab".repeat(32));
            assert!(target_members(&server, &changed, linux, false).is_err(), "{table}.{field}");
        }
    }

    /// Recompute the declaration identity to exercise the initializer grammar
    /// independently from the digest check. Even self reads are forbidden.
    #[test]
    fn static_initializer_cannot_create_a_read_cycle() {
        let (program, _, declarations, _) = lifecycle_program("lifecycle", &["counter"], false);
        let mut package = program.package();
        let value = "Pair { first: counter.first, second: Inner { value: 0 } }";
        let hash = llmlang_spg::semantic_identity::static_revision_key("lifecycle",
            "counter", &declarations[1], value,
        ).unwrap();
        let rows = package.tables.get_mut("static_variables").unwrap();
        rows.clear();
        rows.insert(hash.clone(), json!({"name": "counter",
            "struct_impl_hash": declarations[1], "canonical_initializer": value}));
        let error = changes::stamp_unified_selection("lifecycle", &mut package, None, []).unwrap_err();
        assert!(error.to_string().contains("initializer"), "{error}");
    }

    /// The deterministic initialization order (plan item 046): the closed
    /// literal profile makes startup order-independent by construction
    /// (ADR-062 — the generated initializer performs only stores of values
    /// prepared at build time), and the projection order is content order,
    /// not insertion order: building the same publication with the table
    /// rows inserted in the opposite order yields the identical VersionHash,
    /// the identical sorted static-variable list and the identical
    /// projection.
    #[test]
    fn static_variable_projection_order_is_insertion_independent() {
        let source = crate::tests::private_state_directory();
        let server = Server::open(source.path()).unwrap();
        let (forward, forward_variables, _, forward_hash) =
            lifecycle_program("lifecycle", &["counter", "spare"], false);
        let (reversed, reversed_variables, _, reversed_hash) =
            lifecycle_program("lifecycle", &["counter", "spare"], true);
        assert_eq!(forward_hash, reversed_hash, "the VersionHash is content order");
        let mut sorted = |mut pairs: Vec<(String, String)>| {
            pairs.sort_by(|a, b| a.1.cmp(&b.1));
            pairs.into_iter().map(|(name, _)| name).collect::<Vec<_>>()
        };
        assert_eq!(
            sorted(forward_variables), sorted(reversed_variables),
            "the hash list is content order, not insertion order",
        );
        assert_eq!(
            diagnostic(&server, &forward)["projection"],
            diagnostic(&server, &reversed)["projection"],
        );
    }

    #[test]
    fn native_static_rejects_changed_schedules_and_dependency_cycles() -> Result<()> {
        let state = crate::tests::private_state_directory();
        let server = Server::open(state.path())?;
        let (program, _, _, _) = lifecycle_program("lifecycle", &["counter", "spare"], false);
        let mut members = target_members(&server, &program, crate::native::LINUX_X86_64, false)?;
        members.static_plan()?;
        members.initialization.reverse();
        assert!(members.static_plan().err().unwrap().message.contains("initialization order"));
        members.initialization.clear();
        assert!(members.static_plan().err().unwrap().message.contains("initialization order"));
        let key = members.semantic.rows.keys().next().unwrap().clone();
        let omitted = members.semantic.rows.get_mut(&key).unwrap()
            .get_mut("static_variables").unwrap().pop_first().unwrap();
        members.initialization = members.semantic.finish()?;
        assert!(members.static_plan().err().unwrap().message.contains("omitted static"));
        members.semantic.rows.get_mut(&key).unwrap()
            .get_mut("static_variables").unwrap().insert(omitted);
        members.initialization = members.semantic.finish()?;
        let roots = members.semantic.rows.get_mut(&key).unwrap().remove("static_variables").unwrap();
        members.initialization.clear();
        assert!(members.static_plan().err().unwrap().message.contains("omitted static"));
        members.semantic.rows.get_mut(&key).unwrap().insert("static_variables", roots);
        members.initialization = members.semantic.finish()?;
        let other = "other[unified:other]".to_owned();
        members.semantic.rows.insert(other.clone(), Default::default());
        members.semantic.dependencies.entry(key.clone()).or_default().insert(other.clone());
        members.semantic.dependencies.entry(other.clone()).or_default().insert(key.clone());
        let cycle = members.static_plan().err().unwrap();
        assert!(cycle.message.contains("initialization dependency cycle")
            && cycle.message.contains(&key) && cycle.message.contains(&other), "{cycle}");
        members.semantic.dependencies.clear();
        members.semantic.dependencies.entry(key.clone()).or_default().insert(key.clone());
        let error = members.static_plan().err().unwrap();
        assert!(error.message.contains("initialization dependency cycle") && error.message.contains(&key), "{error}");
        Ok(())
    }

    /// The build-closure traversal terminates on a dependency diamond and
    /// keeps shared callees single members (plan item 046): the entry calls
    /// two siblings and both siblings call the same leaf, so the leaf is
    /// walked once through the `(owner, implementation)` visited set and the
    /// closure collects exactly the four implementations. The report is
    /// deterministic across recomputation.
    #[test]
    fn build_closure_walks_a_diamond_once_and_terminates() {
        let source = crate::tests::private_state_directory();
        let mut server = Server::open(source.path()).unwrap();
        let workspace = server.call("create_package", json!({
            "name": "diamond",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "unified": true,
        })).unwrap();
        let id = workspace["workspace_id"].as_str().unwrap().to_owned();
        let staged = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": 0,
            "idempotency_key": "diamond-leaf",
            "operations": [
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "leaf", "signature": "() -> I32",
                 "canonical_body": "{ return 4i32; }", "provided_contract": {"local": "plain"}},
            ],
        })).unwrap();
        let leaf = staged["identities"]["leaf"].as_str().unwrap().to_owned();
        let plain = staged["identities"]["plain"].as_str().unwrap().to_owned();
        let leaf_call = format!(r#"call("{leaf}", "{plain}")"#);
        // Distinct sibling bodies: identical bodies would be one
        // implementation identity, and the diamond needs two distinct
        // intermediate rows over the shared callee.
        let staged = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": staged["revision"],
            "idempotency_key": "diamond-siblings",
            "operations": [
                {"op": "put_function", "id": "left", "signature": "() -> I32",
                 "canonical_body": format!("{{ let v = {leaf_call}; return v + 1i32; }}"),
                 "provided_contract": plain},
                {"op": "put_function", "id": "right", "signature": "() -> I32",
                 "canonical_body": format!("{{ let v = {leaf_call}; return v + 2i32; }}"),
                 "provided_contract": plain},
            ],
        })).unwrap();
        let left = staged["identities"]["left"].as_str().unwrap().to_owned();
        let right = staged["identities"]["right"].as_str().unwrap().to_owned();
        let staged = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": staged["revision"],
            "idempotency_key": "diamond-top",
            "operations": [
                {"op": "put_function", "id": "top", "signature": "() -> I32",
                 "canonical_body": format!(
                     r#"{{ let a = call("{left}", "{plain}"); let b = call("{right}", "{plain}"); return a + b; }}"#),
                 "provided_contract": plain},
                {"op": "put_interface", "signature": "() -> I32", "id": "entry", "name": "diamond.top",
                 "public_contract": plain},
                {"op": "bind", "interface": {"local": "entry"},
                 "implementation": {"local": "top"}, "expected_implementation": null},
                {"op": "set_entry_point", "implementation": {"local": "top"},
                 "expected_implementation": null},
            ],
        })).unwrap();
        let program = &server.state.workspaces[&id].program;
        let mut implementations = vec![
            staged["identities"]["top"].as_str().unwrap().to_owned(),
            left,
            right,
            leaf,
        ];
        implementations.sort();
        let report = build_closures(&server, program);
        assert_eq!(report["available"], json!(true), "{report}");
        assert_eq!(
            report["targets"]["portable"]["implementations"]["diamond[candidate]"],
            json!(implementations),
            "{report}",
        );
        // Recomputing is deterministic.
        assert_eq!(report, build_closures(&server, program));
    }

    /// Graph-level cycle fixture. A proof rule points back to its owning
    /// function. A forged self-call with an unchanged ImplHash must still
    /// fail admission before the target walk.
    #[test]
    fn build_closure_terminates_on_a_self_edge() {
        let source = crate::tests::private_state_directory();
        let mut server = Server::open(source.path()).unwrap();
        let workspace = server.call("create_package", json!({
            "name": "self_edge",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "unified": true,
        })).unwrap();
        let id = workspace["workspace_id"].as_str().unwrap().to_owned();
        let staged = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": 0,
            "idempotency_key": "self-edge-authoring",
            "operations": [
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "recur", "signature": "() -> I32",
                 "canonical_body": "{ return 1i32; }", "provided_contract": {"local": "plain"}},
                {"op": "put_interface", "signature": "() -> I32", "id": "entry", "name": "self_edge.recur",
                 "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "entry"},
                 "implementation": {"local": "recur"}, "expected_implementation": null},
                {"op": "set_entry_point", "implementation": {"local": "recur"},
                 "expected_implementation": null},
            ],
        })).unwrap();
        let identity = staged["identities"]["recur"].as_str().unwrap().to_owned();
        let plain = staged["identities"]["plain"].as_str().unwrap().to_owned();
        let mut cycle = server.state.workspaces[&id].program.clone();
        let rule = "ab".repeat(32);
        let key = format!("{plain}:{rule}");
        cycle.tables.get_mut("contract_rules").unwrap().insert(key.clone(), json!({
            "contract_hash":plain,"rule_hash":rule,"kind":"ensures",
            "predicate":{"callee_impl_hash":identity,"required_contract_hash":plain,"arguments":[]}
        }));
        let report = build_closures(&server, &cycle);
        let portable = &report["targets"]["portable"];
        assert_eq!(portable["implementations"]["self_edge[candidate]"], json!([identity]), "{report}");
        assert_eq!(portable["semantic_rows"]["self_edge[candidate]"]["contract_rules"], json!([key]));
        for field in ["callee_impl_hash", "required_contract_hash"] {
            let mut changed = cycle.clone();
            changed.tables.get_mut("contract_rules").unwrap().get_mut(&key).unwrap()["predicate"][field] =
                json!("fe".repeat(32));
            assert!(target_members(&server, &changed, ("",""), false).is_err());
        }
        // Rewrite the admitted body into the self-call: the pin names the
        // function's own implementation through the same required contract.
        {
            let program = &mut server.state.workspaces.get_mut(&id).unwrap().program;
            let row = program.tables.get_mut("functions").unwrap()
                .get_mut(&identity).unwrap();
            row["canonical_body"]["body"]["statements"] = json!([
                {"kind": "return", "value": {"kind": "direct_call",
                    "reference": {"impl_hash": identity, "required_contract_hash": plain},
                    "signature": {"parameters": [], "result": "i32"}, "arguments": []}},
            ]);
        }
        let program = &server.state.workspaces[&id].program;
        let report = build_closures(&server, program);
        assert_eq!(report["targets"]["portable"]["available"], false, "{report}");
    }

    /// The self-import package cycle fails closed with the deterministic
    /// diagnostic (plan item 046, the degenerate cycle of the resolver's
    /// chain detection). A content-consistent self-pin cannot exist under
    /// content addressing — the VersionHash would cover its own preimage —
    /// so the fixture pins the published snapshot's slot to its own recorded
    /// VersionHash in place, the same catalog surgery the cycle test of the
    /// resolver uses, and the chain detection rejects the resolution naming
    /// the importing scope and the snapshot exactly once per hop.
    #[test]
    fn package_self_import_cycle_fails_with_the_deterministic_diagnostic() {
        let state = crate::tests::private_state_directory();
        let mut server = Server::open(state.path()).unwrap();
        let workspace = server.call("create_package", json!({
            "name": "solo",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "unified": true,
        })).unwrap();
        let id = workspace["workspace_id"].as_str().unwrap().to_owned();
        let staged = server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": 0,
            "idempotency_key": "solo-authoring",
            "operations": [
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "value", "signature": "() -> I32",
                 "canonical_body": "{ return 7i32; }", "provided_contract": {"local": "plain"}},
                {"op": "put_interface", "signature": "() -> I32", "id": "entry", "name": "solo.value",
                 "public_contract": {"local": "plain"}},
                {"op": "bind", "interface": {"local": "entry"},
                 "implementation": {"local": "value"}, "expected_implementation": null},
                {"op": "set_entry_point", "implementation": {"local": "value"},
                 "expected_implementation": null},
            ],
        })).unwrap();
        let scope = json!({"workspace_id": id, "expected_revision": staged["revision"]});
        let committed = server.call("commit_workspace", scope).unwrap();
        let key = crate::unified_key(committed["package_name"].as_str().unwrap());
        let version_hash = committed["version_hash"].clone();
        // Inject a self edge under the only live name to test cycle rejection.
        let mut mutated = server.state.snapshots[&key].clone();
        mutated.tables.get_mut("imports").unwrap()
            .insert("solo:native_package".to_owned(),
                json!({"library": "solo", "type": "native_package", "version": version_hash}));
        server.state.snapshots.insert(key, mutated);

        // The consumer candidate triggers the transitive resolution.
        let consumer = server.call("create_package", json!({
            "name": "solo_consumer",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "unified": true,
        })).unwrap();
        let consumer_id = consumer["workspace_id"].as_str().unwrap().to_owned();
        server.state.workspaces.get_mut(&consumer_id).unwrap().program.tables
            .get_mut("imports").unwrap()
            .insert("solo:native_package".to_owned(),
                json!({"library": "solo", "type": "native_package", "version": version_hash}));
        let program = &server.state.workspaces[&consumer_id].program;
        let expected = "unified dependency cycle: solo_consumer -> solo -> solo";
        let error = match server.dependency_packages(program) {
            Err(error) => error,
            Ok(_) => panic!("a package self-import cycle was accepted"),
        };
        assert_eq!(error.code, "ValidationFailed", "{error}");
        assert_eq!(error.message, expected, "{error}");
        // The diagnostic is deterministic: the same catalog resolves to the
        // same message.
        let error = match server.dependency_packages(program) {
            Err(error) => error,
            Ok(_) => panic!("a package self-import cycle was accepted twice"),
        };
        assert_eq!(error.message, expected);
    }

    /// The unified STATIC_VARIABLES selection (plan item 057, U-SV-3): the
    /// candidate's own static-variable rows are its selection state, the
    /// projection carries them in its `static_variables` list, and the
    /// gate closes idempotently over the selection. The owning
    /// package name of admission comes from the candidate (U-SV-5).
    #[test]
    fn unified_static_variables_project_as_the_explicit_selection() {
        use llmlang_spg::structure::Declaration;
        use llmlang_spg::structure_layout::exact_declaration_row;

        let source = crate::tests::private_state_directory();
        let server = Server::open(source.path()).unwrap();
        let edition = llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION;
        let mut package = llmlang_spg::Package::empty(llmlang_spg::Manifest {
            language_version: edition.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: BTreeMap::new(),
        }).as_unified_profile().unwrap();
        let declaration: Declaration = serde_json::from_value(json!({
            "name": "statics.Pair", "parents": [], "copy_policy": "copyable",
            "fields": [{"name": "v", "type": "I64"}],
        })).unwrap();
        let structure_row = exact_declaration_row(&declaration, |_| unreachable!("scalar record")).unwrap();
        let structure = structure_row["struct_impl_hash"].as_str().unwrap().to_owned();
        package.tables.get_mut("structures").unwrap().insert(structure.clone(), structure_row);
        let static_hash = llmlang_spg::semantic_identity::static_revision_key("statics",
            "counter", &structure, "Pair { v: 0 }",
        ).unwrap();
        package.tables.get_mut("static_variables").unwrap().insert(static_hash.clone(), json!({
            "name": "counter",
            "struct_impl_hash": structure, "canonical_initializer": "Pair { v: 0 }",
        }));
        changes::stamp_unified_selection("statics", &mut package, None, []).unwrap();
        let program = Program {
            name: "statics".into(),
            selection: Selection { binding_version: None, entry_point: None, publication_projection: true },
            manifest: package.manifest.clone(),
            tables: package.tables,
            unified: true,
        };

        let report = diagnostic(&server, &program);
        assert_eq!(report["available"], json!(true), "{report}");
        assert_eq!(
            report["projection"]["static_variables"],
            json!([llmlang_spg::semantic_identity::static_revision(&static_hash).unwrap().1]),
            "{report}",
        );
        assert_eq!(
            report["projection"]["structures"].as_array().unwrap().len(), 1,
            "the static variable reaches its structure revision",
        );
        // The gate closes over the selection and is idempotent.
        check_revision(&server, &program).unwrap();
        check_revision(&server, &program).unwrap();
    }
}
