//! ADR-075 publication membership projected from an admitted SPG graph.
//!
//! This module implements the production graph projection of plan item 019
//! and the automatic SelectedManifest construction of plan item 057: the
//! explicit publication selection seeds typed roots, and a worklist closure
//! over the graph's existing typed edges adds every semantically required
//! member to a fixed point. Rows that no root or closure edge reaches are
//! never members, so retained historical objects outside the selection do not
//! contribute to the version identity (ADR-075).
//!
//! Membership rules (plan items 019 and 020, the [publication inventory] and
//! [selected manifest schema] sections of `plan-adr.md`):
//!
//! - Implementations enter through explicit bindings, the entry point and
//!   admitted call references: each reached implementation contributes its
//!   provided contract, signature, exact call pins (callee implementation and
//!   required contract) and its body, signature and rule pins (constants,
//!   structure types and layouts, managed domains and records) as closure
//!   edges. The closure follows the admitted call references pinned by
//!   admitted bodies ([`Node::call_references`]); the pairs that
//!   call-compatibility verification obligations contribute to the calls
//!   adjacency never widen membership, so removing an obligation, or adding
//!   a run, cannot remove a callee and its required contract from the
//!   manifest or change the hash (ADR-075 excludes the verification history).
//! - Interfaces enter through explicit bindings and exports and contribute
//!   their public contract.
//! - Contracts contribute their complete rule membership through the inbound
//!   owning-contract edges of their rules (the contract hash already commits
//!   to the rule set) and carry their exact request texts into the manifest's
//!   `contract_requests`.
//! - Structure bindings and independent structure type or layout roots select
//!   types; closure follows type, layout and declaration edges, so selected
//!   structures enter through their exact types and layouts.
//! - Constants enter as explicit roots (a constants-only publication is a
//!   valid root case) and through reached definitions. The explicit root
//!   roles are persisted in the manifest's `roots`, so validation recovers
//!   the explicit selection from the roots and never promotes a claimed
//!   member to a root.
//! - Verification obligations, runs, versions rows, binding rows, export rows
//!   and import rows are never members: obligations and runs are excluded
//!   from VersionHash by ADR-075, version rows are the historical selection
//!   bookkeeping that the projection strips, binding and export tuples are
//!   carried by the manifest itself, and imports enter as declared
//!   `(library, type)` slots without versions (U-IMP-6).
//!
//! The caller must supply the candidate's own publication view of the graph:
//! a graph whose function rows, contracts, structures and call pins belong to
//! the published package, with provider rows and cross-package call
//! obligations already excluded (ADR-075: a provider selection never adds the
//! provider's rows to the caller's local publication membership). The server
//! builds that view in `server/publication.rs`.
//!
//! Unified graph admission checks the claimed projection of a stamped
//! publication once its local references resolve. Unstamped authoring views
//! project the selection before its VersionHash exists. The projection uses
//! the manifest language version as the profile and includes only import
//! slots. The IMPORTS rows retain their selected versions for exact builds.
//!
//! [publication inventory]: ../../../plan-adr.md#publication-membership-inventory-019
//! [selected manifest schema]: ../../../plan-adr.md#selected-manifest-schema-020

use crate::graph::{Graph, Node, Relation, Row};
use crate::selected_manifest::{
    ContractRequest, Export, FunctionBinding, SelectedManifest, SemanticRoot, StructureBinding,
};
use crate::structure_layout::TargetAbiProfile;
use crate::{invalid, Result};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// A selected function binding tuple: the exported interface, its target
/// scope and the selected implementation. Mirrors the BINDINGS selection the
/// authoring path writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionBindingRoot {
    pub interface_hash: String,
    pub arch: String,
    pub os: String,
    pub impl_hash: String,
}

/// A selected native export tuple: the exported interface and its exact
/// canonical declaration.
#[derive(Debug, Clone, PartialEq)]
pub struct ExportRoot {
    pub interface_hash: String,
    pub declaration: Value,
}

/// A selected exact structure binding tuple: the bound structure name, its
/// target ABI profile and the exact selected type revision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructureBindingRoot {
    pub structure_name: String,
    pub target_abi_profile: TargetAbiProfile,
    pub type_hash: String,
}

/// An explicitly selected contract request set. The contract also enters
/// membership through this root; the exact request texts are preserved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContractRequestRoot {
    pub contract_hash: String,
    pub user_request_texts: Vec<String>,
}

/// Fixed VersionHash vector of the fixture in
/// `version_hash_matches_the_independent_canonical_formula`, cross-checked
/// against the independent Python canonical-JSON SHA-256 script documented in
/// that test (plan item 017 vector discipline applied to the ADR-075
/// projection).
#[cfg(test)]
const VERSION_HASH_VECTOR: &str =
    "070c8d034217a6143b562cb867aee35543f8561c1a29650460865fc6ae4b2930";

/// The explicit publication selection: the typed root set of plan item 019.
/// Every field is a root that must resolve to an admitted graph row; the
/// closure contributes everything else.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PublicationSelection {
    /// The selected entry implementation, if the publication declares one.
    pub entry_point: Option<String>,
    /// Selected function binding tuples.
    pub bindings: Vec<FunctionBindingRoot>,
    /// Selected native export tuples.
    pub exports: Vec<ExportRoot>,
    /// Selected exact structure binding tuples.
    pub structure_bindings: Vec<StructureBindingRoot>,
    /// Independently selected type revisions (typed roots whose identity is
    /// not committed through a binding).
    pub structure_type_roots: Vec<String>,
    /// Independently selected exact layout revisions.
    pub structure_layout_roots: Vec<String>,
    /// Explicitly selected constants; a constants-only publication selects
    /// its whole constant set here.
    pub constants: Vec<String>,
    /// Exact revisions for each local static name (U-SV-3, ADR-062).
    /// Every such declaration contributes its initializer to startup,
    /// including slots that no function reads.
    pub static_variables: Vec<String>,
    /// Explicitly selected contract request sets.
    pub contract_requests: Vec<ContractRequestRoot>,
}

/// The identities the closure collects, keyed for deterministic output.
#[derive(Debug, Default)]
struct Membership {
    implementations: BTreeSet<String>,
    interfaces: BTreeSet<String>,
    constants: BTreeSet<String>,
    structures: BTreeSet<String>,
    contract_requests: BTreeMap<String, Vec<String>>,
}

fn resolve<'a>(graph: &'a Graph, table: &str, key: &str, role: &str) -> Result<Node<'a>> {
    graph
        .get(table, &[key])
        .ok_or_else(|| invalid(format!("{role} selects a missing {table} row {key}")))
}

fn visit<'a>(
    visited: &mut BTreeSet<(&'static str, String)>,
    queue: &mut Vec<Node<'a>>,
    node: Node<'a>,
) {
    let object = node.object();
    if visited.insert((object.table, object.storage_key.clone())) {
        queue.push(node);
    }
}

fn seed<'a>(
    graph: &'a Graph,
    visited: &mut BTreeSet<(&'static str, String)>,
    queue: &mut Vec<Node<'a>>,
    table: &str,
    key: &str,
    role: &str,
) -> Result<()> {
    let node = resolve(graph, table, key, role)?;
    visit(visited, queue, node);
    Ok(())
}

/// Project the publication membership of an admitted graph under an explicit
/// selection. The selection is the union across all supported targets (plan
/// item 057): the caller supplies the complete selection state of the
/// publication — every declared target's roots together — so the projected
/// membership is the full multi-target publication rather than a single
/// build's closure. Graph admission itself guarantees that every collected
/// identity resolves to an admitted row; [`validate_membership_closure`]
/// re-checks the complete membership of a projected manifest before
/// publication.
pub fn selected_manifest_from_graph(
    graph: &Graph,
    selection: &PublicationSelection,
) -> Result<SelectedManifest> {
    selected_manifest_and_layouts(graph, selection).map(|(manifest, _)| manifest)
}

/// Return the exact layouts already committed by the same traversal.
/// A nominal declaration alone does not select an ABI or field byte order.
/// Callers deriving additional typed roots can avoid repeating a closure
/// walk or promoting a layout already pinned through an inline parent.
pub fn selected_manifest_and_layouts(
    graph: &Graph,
    selection: &PublicationSelection,
) -> Result<(SelectedManifest, BTreeSet<String>)> {
    crate::record_checks::measure("derive selected manifest", || derive_manifest(graph, selection))
}

fn derive_manifest(graph: &Graph, selection: &PublicationSelection) -> Result<(SelectedManifest, BTreeSet<String>)> {
    let mut members = Membership::default();
    let mut layouts = BTreeSet::new();
    let mut visited = BTreeSet::new();
    let mut queue = Vec::new();

    // Seed the explicit selection. A root that does not resolve to an
    // admitted row fails closed: an unreachable selection never becomes a
    // member.
    if let Some(entry) = &selection.entry_point {
        let root = resolve(graph, "functions", entry, "entry point")?;
        if matches!(&root.object().row, Row::UnifiedFunction(f) if crate::checked_callback::invokes_callback(&f.canonical_body)) {
            return Err(invalid("unbounded callback entry point"));
        }
        visit(&mut visited, &mut queue, root);
    }
    let mut structure_types = BTreeMap::new();
    for root in &selection.structure_bindings {
        let key = (root.structure_name.as_str(), &root.target_abi_profile);
        graph.check_structure_root(&root.structure_name, &root.target_abi_profile, &root.type_hash)?;
        if structure_types.insert(key, root.type_hash.as_str()).is_some_and(|pin| pin != root.type_hash) {
            return Err(invalid("conflicting selected structure bindings"));
        }
        seed(graph, &mut visited, &mut queue, "structure_types", &root.type_hash, "selected structure binding")?;
    }
    let mut bound_names = BTreeMap::new();
    for binding in &selection.bindings {
        let implementation = resolve(graph, "functions", &binding.impl_hash, "selected binding")?;
        let interface = resolve(graph, "interfaces", &binding.interface_hash, "selected binding")?;
        // A pre-stamp projection has no BINDINGS rows to check during graph
        // admission. Check the selected pair before deriving its VersionHash.
        if let (Row::UnifiedInterface(revision), Row::UnifiedFunction(function)) =
            (&interface.object().row, &implementation.object().row)
        {
            implementation.check_binding_scope((&binding.arch, &binding.os))?;
            let name = revision.name.as_str();
            let pin = revision.interface_hash.as_str();
            let (previous, scopes) = bound_names.entry(name).or_insert((pin, Vec::new()));
            if *previous != pin {
                return Err(invalid(format!("multiple revisions of {name} in selection")));
            }
            scopes.push((binding.arch.as_str(), binding.os.as_str()));
            graph.check_bound_implementation(
                revision, function, (&binding.arch, &binding.os),
                |name, profile| structure_types.get(&(name, profile)).copied(),
            )?;
            if crate::checked_callback::invokes_callback(&function.canonical_body) {
                return Err(invalid("unbounded callback binding"));
            }
        }
        visit(&mut visited, &mut queue, implementation);
        visit(&mut visited, &mut queue, interface);
    }
    // Check complete sets of scopes, including local-only publications.
    // A later exact row can resolve an otherwise ambiguous pair.
    for (name, (_, scopes)) in &bound_names {
        if scopes.len() < 2 { continue; }
        for &(arch, os) in crate::BUILD_TARGETS {
            crate::select_target_binding(
                (arch, os),
                |a, o| Ok(scopes.contains(&(a, o)).then_some(())),
                || invalid(format!(
                    "ambiguous binding for {name}: matches both ({arch:?}, \"\") and (\"\", {os:?})"
                )),
            )?;
        }
    }
    let mut exports = Vec::with_capacity(selection.exports.len());
    for export in &selection.exports {
        seed(graph, &mut visited, &mut queue, "interfaces", &export.interface_hash, "selected export")?;
        // Stamped tuples compare the exact declaration. Serde alone accepts
        // positional structs and normalizes explicit nulls to absent fields.
        let declaration = crate::CExport::from_value(&graph.manifest, &export.declaration)?;
        if serde_json::to_value(&declaration)? != export.declaration {
            return Err(invalid("noncanonical selected export declaration"));
        }
        exports.push(Export { interface_hash: export.interface_hash.clone(), declaration });
    }
    for type_hash in &selection.structure_type_roots {
        seed(graph, &mut visited, &mut queue, "structure_types", type_hash, "selected structure type root")?;
    }
    for layout_hash in &selection.structure_layout_roots {
        seed(graph, &mut visited, &mut queue, "structure_layouts", layout_hash, "selected structure layout root")?;
    }
    for constant in &selection.constants {
        seed(graph, &mut visited, &mut queue, "constants", constant, "selected constant")?;
    }
    // O-6 selects one revision for each declared local name. Check the
    // names independently of the chosen hashes so that an omitted slot
    // cannot change startup without changing the owner's VersionHash.
    let mut unselected = graph.objects_in_tables(&["static_variables"]).filter_map(|node| {
        match &node.object().row {
            Row::StaticVariable(slot) => Some(slot.name.as_str()),
            _ => None,
        }
    }).collect::<BTreeSet<_>>();
    let mut static_variables = Vec::new();
    for static_variable in &selection.static_variables {
        seed(
            graph, &mut visited, &mut queue, "static_variables", static_variable,
            "selected static variable",
        )?;
        let (_, slot) = crate::semantic_identity::static_revision(static_variable)?;
        if !unselected.remove(slot.name.as_str()) {
            return Err(invalid("duplicate static variable name in selection"));
        }
        static_variables.push(slot);
    }
    if let Some(name) = unselected.first() {
        return Err(invalid(format!("missing selected static variable {name}")));
    }
    for request in &selection.contract_requests {
        seed(graph, &mut visited, &mut queue, "contracts", &request.contract_hash, "selected contract request")?;
    }

    // Worklist closure over the existing typed edges to a fixed point.
    while let Some(node) = queue.pop() {
        // Only reached requirements participate. The workspace can contain
        // independent candidates that are not part of this publication.
        if node.package_references().iter().any(|call| bound_names.contains_key(call.qualified_interface.as_str())) {
            return Err(invalid("ambiguous local and imported interface"));
        }
        let object = node.object();
        match &object.row {
            Row::Function(row) => {
                members.implementations.insert(row.impl_hash.clone());
                for (_, target) in node.outgoing() {
                    visit(&mut visited, &mut queue, target);
                }
                // Admitted call references: internal callees and their exact
                // required contracts are members reached through the caller's
                // own body call pins. Obligation-derived call pairs are not
                // followed: verification obligations and runs are excluded
                // from VersionHash by ADR-075, so membership must not depend
                // on them.
                for (callee, contract) in node.call_references() {
                    visit(&mut visited, &mut queue, callee);
                    visit(&mut visited, &mut queue, contract);
                }
            }
            // A unified-profile function row closes identically: its
            // semantic call references are the AST call pins, so the
            // unified admission feeds the same closure edges.
            Row::UnifiedFunction(row) => {
                members.implementations.insert(row.impl_hash.clone());
                for (_, target) in node.outgoing() {
                    visit(&mut visited, &mut queue, target);
                }
                for (callee, contract) in node.call_references() {
                    visit(&mut visited, &mut queue, callee);
                    visit(&mut visited, &mut queue, contract);
                }
            }
            Row::StaticVariable(_) => {
                // Startup selects the structure, initializer and required contract.
                for (_, target) in node.outgoing() {
                    visit(&mut visited, &mut queue, target);
                }
            }
            Row::Interface(_) | Row::UnifiedInterface(_) => {
                members.interfaces.insert(node.object().storage_key.clone());
                for (_, target) in node.outgoing() {
                    visit(&mut visited, &mut queue, target);
                }
            }
            Row::Contract(row) => {
                members
                    .contract_requests
                    .insert(row.contract_hash.clone(), row.user_request_texts.clone());
                for (_, target) in node.outgoing() {
                    visit(&mut visited, &mut queue, target);
                }
                // The contract's rules own their membership through this
                // contract only; inbound edges of any other relation
                // (callers, exposing interfaces, obligations) must not widen
                // the member set.
                for (relation, source) in node.incoming() {
                    if relation == Relation::OwningContract && matches!(source.object().row, Row::ContractRule(_)) {
                        visit(&mut visited, &mut queue, source);
                    }
                }
            }
            Row::ContractRule(_) | Row::SignatureRow(_) => {
                for (_, target) in node.outgoing() {
                    visit(&mut visited, &mut queue, target);
                }
            }
            Row::Constant(row) => {
                members.constants.insert(row.constant_hash.clone());
            }
            Row::Structure(row) => {
                members.structures.insert(row.struct_impl_hash.clone());
                for (_, target) in node.outgoing() {
                    visit(&mut visited, &mut queue, target);
                }
            }
            Row::ExactStructure(row) => {
                members.structures.insert(row.struct_impl_hash.clone());
                for (_, target) in node.outgoing() {
                    visit(&mut visited, &mut queue, target);
                }
            }
            Row::StructureType(_) | Row::ExactStructureType(_) => {
                for (_, target) in node.outgoing() {
                    visit(&mut visited, &mut queue, target);
                }
            }
            Row::StructureLayout(_) | Row::ExactStructureLayout(_) => {
                if let Row::ExactStructureLayout(layout) = &object.row {
                    layouts.insert(layout.layout_hash.clone());
                }
                for (_, target) in node.outgoing() {
                    visit(&mut visited, &mut queue, target);
                }
            }
            // Never members: versions rows are the selection bookkeeping the
            // projection strips (historical labels and unified self-verifying
            // rows alike); binding, structure binding and export rows are
            // carried by the manifest itself; imports enter as declared
            // slots; obligations and runs are excluded by ADR-075. None of
            // them is reachable from a semantic member, and none contributes
            // membership or edges when visited defensively.
            Row::Version(_) | Row::SelectedVersion(_) | Row::UnifiedImport(_)
            | Row::Binding(_) | Row::ExactStructureBinding(_)
            | Row::StructureBinding(_) | Row::Export(_) | Row::Import(_)
            | Row::VerificationObligation(_) | Row::VerificationRun(_) => {}
        }
    }

    // Declared import slots (ADR-075, U-IMP-6). The sole source of import
    // declarations is the admitted unified IMPORTS table: the projection
    // retains the complete canonical rows, including the selected
    // native-package versions, for exact builds, while VersionHash sees
    // the `(library, type)` slots only because the manifest projection strips
    // the versions. Legacy native-library provider records are not a source:
    // they are historical linkage rows, not selected ADR-073 import
    // declarations.
    let imports = graph.unified_imports().to_vec();

    let contract_requests = selection
        .contract_requests
        .iter()
        .map(|request| ContractRequest {
            contract_hash: request.contract_hash.clone(),
            user_request_texts: request.user_request_texts.iter().cloned().collect(),
        })
        .chain(members.contract_requests.iter().map(|(contract_hash, texts)| ContractRequest {
            contract_hash: contract_hash.clone(),
            user_request_texts: texts.iter().cloned().collect(),
        }))
        .collect();
    let mut roots = Vec::new();
    if let Some(entry) = &selection.entry_point {
        roots.push(SemanticRoot::EntryPoint { impl_hash: entry.clone() });
    }
    roots.extend(
        selection.structure_type_roots.iter()
            .map(|type_hash| SemanticRoot::StructureType { type_hash: type_hash.clone() }),
    );
    roots.extend(
        selection.structure_layout_roots.iter()
            .map(|layout_hash| SemanticRoot::StructureLayout { layout_hash: layout_hash.clone() }),
    );
    // The explicit root roles are persisted in the manifest: an explicitly
    // selected constant or contract request is a root, and every other
    // claimed member must be reachable by the closure. Validation therefore
    // recovers the explicit selection from these roots and never promotes a
    // claimed member to a root.
    roots.extend(
        selection.constants.iter()
            .map(|constant_hash| SemanticRoot::Constant { constant_hash: constant_hash.clone() }),
    );
    roots.extend(
        selection.contract_requests.iter()
            .map(|request| SemanticRoot::ContractRequest {
                contract_hash: request.contract_hash.clone(),
            }),
    );

    let manifest = SelectedManifest {
        // I-4: the profile is the manifest's language version, not a newly
        // invented string (owner decision, 2026-12-12).
        profile: graph.manifest.language_version.clone(),
        implementations: members.implementations.into_iter().collect(),
        interfaces: members.interfaces.into_iter().collect(),
        bindings: selection.bindings.iter().map(|binding| FunctionBinding {
            interface_hash: binding.interface_hash.clone(),
            arch: binding.arch.clone(),
            os: binding.os.clone(),
            impl_hash: binding.impl_hash.clone(),
        }).collect(),
        structure_bindings: selection.structure_bindings.iter().map(|binding| StructureBinding {
            structure_name: binding.structure_name.clone(),
            target_abi_profile: binding.target_abi_profile.clone(),
            type_hash: binding.type_hash.clone(),
        }).collect(),
        imports,
        exports,
        constants: members.constants.into_iter().collect(),
        structures: members.structures.into_iter().collect(),
        static_variables,
        contract_requests,
        roots,
    };
    Ok((manifest, layouts))
}

fn selected_static_keys(graph: &Graph, manifest: &SelectedManifest) -> Result<Vec<String>> {
    manifest.static_variables.iter().map(|slot| {
        let node = graph.by_content_hash("static_variables", &slot.content_hash)
            .ok_or_else(|| invalid("selected static variable selects a missing static_variables row"))?;
        let key = &node.object().storage_key;
        if crate::semantic_identity::static_revision(key)?.1 != *slot {
            return Err(invalid("selected static name does not match revision"));
        }
        Ok(key.clone())
    }).collect()
}

impl PublicationSelection {
    /// Recover the explicit selection from a projected manifest. The explicit
    /// root roles are persisted in the manifest's `roots`: the entry point,
    /// the independent type and layout roots, and the explicitly selected
    /// constants and contract requests are recovered from there and only
    /// from there, so a claimed member that no root selects can never become
    /// a root of the re-projection. The binding, export and structure
    /// binding tuples are recovered from the manifest's keyed collections;
    /// [`validate_membership_closure`] matches each recovered tuple against
    /// the version-stamped rows of the selected publication before
    /// re-projecting. Reached-only members (internal callees, reached
    /// contracts, structures) are deliberately not roots: their absence from
    /// a re-projection is exactly how an orphan or a missing slot is
    /// detected.
    pub(crate) fn from_manifest(graph: &Graph, manifest: &SelectedManifest) -> Result<Self> {
        let mut selection = Self::default();
        // Most publications reach contracts through functions only. Index
        // request rows once, and only if an explicit root needs them.
        let mut requests = None;
        for root in &manifest.roots {
            match root {
                SemanticRoot::EntryPoint { impl_hash } => {
                    if selection.entry_point.replace(impl_hash.clone()).is_some() {
                        return Err(invalid("more than one entry point root"));
                    }
                }
                SemanticRoot::StructureType { type_hash } => {
                    selection.structure_type_roots.push(type_hash.clone());
                }
                SemanticRoot::StructureLayout { layout_hash } => {
                    selection.structure_layout_roots.push(layout_hash.clone());
                }
                SemanticRoot::Constant { constant_hash } => {
                    selection.constants.push(constant_hash.clone());
                }
                SemanticRoot::ContractRequest { contract_hash } => {
                    let by_hash = requests.get_or_insert_with(|| {
                        let mut index = BTreeMap::new();
                        for row in &manifest.contract_requests {
                            // Keep the first occurrence as before. Projection
                            // independently rejects conflicting repetitions.
                            index.entry(row.contract_hash.as_str()).or_insert(row);
                        }
                        index
                    });
                    let texts = by_hash.get(contract_hash.as_str())
                        .ok_or_else(|| invalid(format!(
                            "the contract request root {contract_hash} selects no claimed request row"
                        )))?;
                    selection.contract_requests.push(ContractRequestRoot {
                        contract_hash: contract_hash.clone(),
                        user_request_texts: texts.user_request_texts.iter().cloned().collect(),
                    });
                }
            }
        }
        for row in &manifest.bindings {
            selection.bindings.push(FunctionBindingRoot {
                interface_hash: row.interface_hash.clone(),
                arch: row.arch.clone(),
                os: row.os.clone(),
                impl_hash: row.impl_hash.clone(),
            });
        }
        for row in &manifest.exports {
            selection.exports.push(ExportRoot {
                interface_hash: row.interface_hash.clone(),
                declaration: serde_json::to_value(&row.declaration)?,
            });
        }
        for row in &manifest.structure_bindings {
            selection.structure_bindings.push(StructureBindingRoot {
                structure_name: row.structure_name.clone(),
                target_abi_profile: row.target_abi_profile.clone(),
                type_hash: row.type_hash.clone(),
            });
        }
        // The claimed static-variable hash list is itself the explicit
        // selection (U-SV-3): no root role carries it, so validation
        // recovers it from the collection and requires every hash to
        // resolve to an admitted unified STATIC_VARIABLES row.
        selection.static_variables = selected_static_keys(graph, manifest)?;
        Ok(selection)
    }
}

/// Keep the original order of diagnostics and set semantics for repeated
/// stamps. The index borrows tuple fields and never supplies output order.
fn first_missing<T: Copy + Eq + std::hash::Hash>(required: &[T], available: &[T]) -> Option<T> {
    if required.is_empty() {
        return None;
    }
    let index: std::collections::HashSet<_> = available.iter().copied().collect();
    required.iter().copied().find(|tuple| !index.contains(tuple))
}

/// Match the claimed binding, export and structure binding tuples against
/// the version-stamped rows of the selected publication. A tuple that no
/// stamped row carries — for example a binding substituted between two
/// otherwise valid objects, or an export declaration no row stamps — fails
/// closed instead of being seeded into the re-projection.
fn check_version_stamped_tuples(graph: &Graph, selection: &PublicationSelection) -> Result<()> {
    let mut bindings = Vec::new();
    let mut exports = Vec::new();
    let mut structure_bindings = Vec::new();
    for node in graph.objects_in_tables(&["bindings", "exports", "structure_bindings"]) {
        match &node.object().row {
            Row::Binding(row) => bindings.push((
                &row.interface_hash, &row.arch, &row.os, &row.impl_hash,
            )),
            Row::Export(row) => exports.push((&row.interface_hash, &row.declaration)),
            Row::ExactStructureBinding(row) => structure_bindings.push((
                &row.structure_name, &row.target_abi_profile.abi,
                row.target_abi_profile.version, &row.type_hash,
            )),
            _ => {}
        }
    }
    let claimed_bindings: Vec<_> = selection.bindings.iter().map(|b| (
        &b.interface_hash, &b.arch, &b.os, &b.impl_hash,
    )).collect();
    let claimed_exports: Vec<_> = selection.exports.iter().map(|e| (
        &e.interface_hash, &e.declaration,
    )).collect();
    let claimed_structures: Vec<_> = selection.structure_bindings.iter().map(|b| (
        &b.structure_name, &b.target_abi_profile.abi, b.target_abi_profile.version, &b.type_hash,
    )).collect();
    if let Some((interface, arch, os, implementation)) = first_missing(&claimed_bindings, &bindings) {
        return Err(invalid(format!(
            "selected binding {interface}:{arch}:{os}:{implementation} is not stamped by a version-stamped binding row",
        )));
    }
    if let Some((interface, _)) = first_missing(&claimed_exports, &exports) {
        return Err(invalid(format!(
            "selected export {interface} is not stamped by a version-stamped export row",
        )));
    }
    if let Some((name, ..)) = first_missing(&claimed_structures, &structure_bindings) {
        return Err(invalid(format!(
            "selected structure binding {name} is not stamped by a version-stamped structure binding row",
        )));
    }

    // U058 completeness also rejects a dropped target of a multi-target
    // publication. Identical stamps under several versions need one claim.
    if let Some((interface, arch, os, implementation)) = first_missing(&bindings, &claimed_bindings) {
        return Err(invalid(format!(
            "version-stamped binding {interface}:{arch}:{os}:{implementation} is not claimed by the manifest",
        )));
    }
    if let Some((interface, _)) = first_missing(&exports, &claimed_exports) {
        return Err(invalid(format!(
            "version-stamped export {interface} is not claimed by the manifest",
        )));
    }
    if let Some((name, ..)) = first_missing(&structure_bindings, &claimed_structures) {
        return Err(invalid(format!(
            "version-stamped structure binding {name} is not claimed by the manifest",
        )));
    }
    Ok(())
}

/// Resolve every claimed hash member to its admitted row (plan item 058:
/// the resolution of every reference). Admission keys every row by its
/// primary identity, so a resolved row also re-derives the claimed member
/// identity. A claimed member naming a row the graph does not admit at all
/// fails with its exact per-collection diagnostic instead of the generic
/// closure mismatch: a reference to a missing row is distinguishable from
/// an unreachable admitted row, whose rejection is the orphan mismatch of
/// the projection identity comparison.
pub(super) fn visit_claimed_members<'a>(
    graph: &'a Graph,
    manifest: &SelectedManifest,
    mut visit: impl FnMut(Node<'a>),
) -> Result<()> {
    let mut member = |collection: &str, table: &str, hash: &str| -> Result<()> {
        let node = graph.get(table, &[hash]).ok_or_else(|| invalid(format!(
            "claimed {collection} member {hash} does not resolve to an admitted {table} row",
        )))?;
        visit(node);
        Ok(())
    };
    for (collection, table, hashes) in [
        ("implementations", "functions", &manifest.implementations),
        ("interfaces", "interfaces", &manifest.interfaces),
        ("constants", "constants", &manifest.constants),
        ("structures", "structures", &manifest.structures),

    ] {
        for hash in hashes {
            member(collection, table, hash)?;
        }
    }
    for key in selected_static_keys(graph, manifest)? { member("static_variables", "static_variables", &key)?; }
    for request in &manifest.contract_requests {
        member("contract_requests", "contracts", &request.contract_hash)?;
    }
    Ok(())
}

/// Validate the publication closure of a projected manifest against the
/// admitted graph. Both graph admission and the publication gate use this
/// check for stamped-table equality, local members and request texts
/// (U-VER-5..7).
///
/// The check re-projects the manifest's own selection — its persisted
/// explicit root roles and its keyed tuple collections — over the same graph
/// and requires the canonical projection to be identical to the claimed one:
///
/// 1. every member is reachable from a declared root: an implementation,
///    interface or structure that no root or closure edge reaches is an
///    orphan and makes the projections differ; a claimed constant or
///    contract request that no explicit root selects is likewise rejected,
///    because claimed members are never promoted to roots;
/// 2. every root selects an admitted member: a root naming a missing row
///    fails the re-projection's root resolution;
/// 3. the claimed binding, export and structure binding tuples are stamped
///    by version-stamped rows, and the match is complete in both
///    directions: every stamped binding, export and structure binding row
///    of the selected publication is claimed, so a manifest that silently
///    narrows the selection (a dropped target binding of a multi-target
///    publication) fails before the re-projection;
/// 4. every claimed hash member resolves to an admitted row: a member
///    naming a row the graph does not admit at all fails with its exact
///    per-collection reference diagnostic, distinguished from an orphan
///    (an admitted but unreachable row);
/// 5. lifecycle selections resolve exactly: a single entry point that
///    selects a member implementation, structure type and layout roots that
///    resolve, and a constants-only publication that closes on its own
///    constant set;
/// 6. conflicts fail closed: two records with one key (for example request
///    texts that disagree with the contract's staged texts) fail the
///    canonical projection;
/// 7. the check is idempotent: validating a manifest and re-validating the
///    validated manifest are the same operation, because the re-projection
///    of a closing manifest is the manifest itself.
///
/// The manifest's profile must equal the re-projection's (the manifest
/// language version of the graph), which ties the version to the edition
/// (I-4). The unified-profile static-variable selection is recovered from
/// the claimed `static_variables` list and every claimed hash must resolve
/// to an admitted row; on a historical graph the list stays empty.
pub fn validate_membership_closure(graph: &Graph, manifest: &SelectedManifest) -> Result<()> {
    validate_and_visit_members(graph, manifest, |_| {})
}

/// Let the graph retain resolved indices without a second lookup of each
/// hash. The caller publishes the collected edges only after validation.
pub(super) fn validate_and_visit_members<'a>(
    graph: &'a Graph,
    manifest: &SelectedManifest,
    visit: impl FnMut(Node<'a>),
) -> Result<()> {
    let selection = PublicationSelection::from_manifest(graph, manifest)?;
    check_version_stamped_tuples(graph, &selection)?;
    let rederived = selected_manifest_from_graph(graph, &selection)?;
    visit_claimed_members(graph, manifest, visit)?;
    if rederived.projection()? != manifest.projection()? {
        return Err(invalid(
            "publication membership does not close over the declared roots",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use crate::state_contract::Kind;
    use crate::unified_imports::{Import, ImportType};
    use crate::{Manifest, Package};
    use std::collections::BTreeMap;

    fn manifest(edition: &str) -> Manifest {
        Manifest {
            language_version: edition.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: BTreeMap::new(),
        }
    }

    fn hash(prefix: char) -> String {
        prefix.to_string().repeat(64)
    }

    fn constant_declaration() -> crate::constant::Declaration {
        crate::constant::Declaration::Literal { kind: "I64".into(), value: json!("42") }
    }

    /// One callable-effects package with the full member families: two bound
    /// functions with one internal call reference, an export, structures
    /// reached through managed signature pins, a selected type root, a
    /// contract with request texts, an explicit constant and an admitted
    /// unified IMPORTS table with one native-package slot.
    fn callable_fixture(with_obligation: bool) -> (Package, Fixture) {
        let edition = crate::CALLABLE_EFFECTS_LANGUAGE_VERSION;
        let mut package = Package::empty(manifest(edition));
        package
            .manifest
            .dependencies
            .insert("provider".into(), "0.3.1".into());

        let account = package
            .stage_structure(&serde_json::from_value(json!({
                "name": "ledger.Account", "parents": [], "copy_policy": "copyable",
                "fields": [{"name": "amount", "type": "I64"}],
            })).unwrap())
            .unwrap();
        let ledger = package
            .stage_structure(&serde_json::from_value(json!({
                "name": "ledger.Ledger", "parents": [], "copy_policy": "copyable",
                "fields": [
                    {"name": "left", "type": {"struct_impl_hash": account}},
                    {"name": "right", "type": {"struct_impl_hash": account}},
                ],
            })).unwrap())
            .unwrap();
        let domain = package
            .stage_state_contract(Kind::Domain, &serde_json::from_value(json!({
                "compatibility": "runtime",
                "roles": [
                    {"name": "source", "shape": {"struct_impl_hash": account}},
                    {"name": "destination", "shape": {"struct_impl_hash": account}},
                ],
            })).unwrap(), &[], &[])
            .unwrap();

        let signature = package
            .stage_function_signature(&json!({
                "parameters": [{"name": "region", "type": {"managed_region": {
                    "mode": "shared", "domain_contract_hash": domain,
                    "record": {"struct_impl_hash": ledger},
                    "role_mapping": {"source": "left", "destination": "right"},
                }}}],
                "result": "I64",
            }))
            .unwrap();

        let constant = package.stage_constant("fixture.Limit", &constant_declaration()).unwrap();

        let (caller, callee, public, required, entry_contract) =
            (hash('a'), hash('b'), hash('c'), hash('d'), hash('e'));
        {
            let functions = package.tables.get_mut("functions").unwrap();
            // The caller's body carries the semantic call reference: the
            // exact callee implementation and required contract pins. The
            // optional obligation below duplicates this pair for the calls
            // adjacency only.
            functions.insert(caller.clone(), json!({
                "impl_hash": caller,
                "function_signature_hash": signature,
                "canonical_body": {
                    "callee_impl_hash": callee, "required_contract_hash": required,
                },
                "provided_contract_hash": entry_contract,
                "arch": "", "os": "",
            }));
            functions.insert(callee.clone(), json!({
                "impl_hash": callee,
                "function_signature_hash": signature,
                "canonical_body": "{ 8i64 }",
                "provided_contract_hash": public,
                "arch": "", "os": "",
            }));
        }
        for (contract, texts) in [
            (&entry_contract, vec!["keep the entry total"]),
            (&public, Vec::<&str>::new()),
            (&required, vec!["keep the callee total"]),
        ] {
            package.tables.get_mut("contracts").unwrap().insert(
                contract.to_owned(),
                json!({
                    "contract_hash": contract, "contract_kind": "function",
                    "user_request_texts": texts, "review_records": [],
                }),
            );
        }
        if with_obligation {
            package.tables.get_mut("verification_obligations").unwrap().insert(
                hash('f'),
                json!({
                    "obligation_hash": hash('f'), "kind": "call_compatibility",
                    "caller_impl_hash": caller, "callee_impl_hash": callee,
                    "caller_required_contract_hash": required,
                    "verification_context_hash": hash('9'),
                }),
            );
        }

        let interface = hash('1');
        package.tables.get_mut("interfaces").unwrap().insert(
            interface.clone(),
            json!({
                "interface_hash": interface, "name": "fixture.entry",
                "public_contract_hash": entry_contract,
            }),
        );
        let version_hash = hash('2');
        package.tables.get_mut("versions").unwrap().insert(
            version_hash.clone(),
            json!({"version_hash": version_hash, "version": "1", "binding_hash": hash('3')}),
        );
        package.tables.get_mut("bindings").unwrap().insert(
            format!("{version_hash}:{interface}::"),
            json!({
                "version_hash": version_hash, "interface_hash": interface,
                "arch": "", "os": "", "impl_hash": caller,
            }),
        );
        package.tables.get_mut("exports").unwrap().insert(
            format!("{version_hash}:{interface}"),
            json!({
                "version_hash": version_hash, "interface_hash": interface,
                "declaration": {"abi": crate::LINUX_X86_64_C_ABI, "symbol": "llmlang_c_fixture"},
            }),
        );
        // The admitted unified IMPORTS table: one native-package slot with
        // its exact selected version. This pin stays outside VersionHash (ADR-075).
        let imports = vec![Import {
            library: "provider.pkg".into(),
            kind: ImportType::NativePackage,
            version: Some(hash('4')),
        }];

        // The selected type root is the ledger type the managed signature
        // pins; the declaration row carries it explicitly.
        let ledger_type = package.tables["structures"][&ledger]["type_hash"]
            .as_str().unwrap().to_owned();

        (package, Fixture {
            caller, callee, interface, version_hash, ledger, account, domain,
            constant, ledger_type, entry_contract, required, public, imports,
        })
    }

    #[derive(Clone)]
    struct Fixture {
        caller: String,
        callee: String,
        interface: String,
        version_hash: String,
        ledger: String,
        account: String,
        domain: String,
        constant: String,
        ledger_type: String,
        entry_contract: String,
        required: String,
        public: String,
        imports: Vec<Import>,
    }

    fn selection(fixture: &Fixture) -> PublicationSelection {
        PublicationSelection {
            entry_point: Some(fixture.caller.clone()),
            bindings: vec![FunctionBindingRoot {
                interface_hash: fixture.interface.clone(),
                arch: "".into(),
                os: "".into(),
                impl_hash: fixture.caller.clone(),
            }],
            exports: vec![ExportRoot {
                interface_hash: fixture.interface.clone(),
                declaration: json!({
                    "abi": crate::LINUX_X86_64_C_ABI, "symbol": "llmlang_c_fixture",
                }),
            }],
            structure_bindings: vec![],
            structure_type_roots: vec![fixture.ledger_type.clone()],
            structure_layout_roots: vec![],
            constants: vec![fixture.constant.clone()],
            static_variables: vec![],
            contract_requests: vec![ContractRequestRoot {
                contract_hash: fixture.required.clone(),
                user_request_texts: vec!["keep the callee total".into()],
            }],
        }
    }

    fn project(
        package: &Package,
        selection: &PublicationSelection,
        imports: &[Import],
    ) -> (SelectedManifest, String, Value) {
        let manifest = selected_manifest_from_graph(&admitted_graph(package, imports), selection).unwrap();
        let version_hash = manifest.version_hash().unwrap();
        let projection = manifest.projection().unwrap();
        (manifest, version_hash, projection)
    }

    /// The candidate's graph with the admitted unified IMPORTS table, exactly
    /// like the publication view the server builds for a projection.
    fn admitted_graph(package: &Package, imports: &[Import]) -> Graph {
        let mut graph = Graph::from_package(package).unwrap();
        graph
            .admit_unified_imports(&crate::unified_imports::to_rows(imports, true).unwrap())
            .unwrap();
        graph
    }

    #[test]
    fn closure_covers_every_member_family_and_stays_order_independent() {
        let (package, fixture) = callable_fixture(true);
        let selection = selection(&fixture);
        let (manifest, version_hash, projection) = project(&package, &selection, &fixture.imports);

        // Implementations: the entry and the internal callee through the
        // admitted call reference; the bound interface; the reached
        // contracts with their exact texts; the structures through their
        // managed signature pins; the explicit constant root.
        assert_eq!(manifest.implementations, vec![fixture.caller.clone(), fixture.callee.clone()]);
        assert_eq!(manifest.interfaces, vec![fixture.interface.clone()]);
        assert_eq!(manifest.constants, vec![fixture.constant.clone()]);
        assert_eq!(
            manifest.structures,
            vec![fixture.account.clone(), fixture.ledger.clone()],
            "the closure follows managed record and declaration pins"
        );
        assert!(manifest.static_variables.is_empty());

        let requests: Vec<String> = manifest.contract_requests.iter()
            .map(|row| row.contract_hash.clone())
            .collect();
        assert!(requests.contains(&fixture.entry_contract), "{requests:?}");
        assert!(requests.contains(&fixture.public), "{requests:?}");
        assert!(requests.contains(&fixture.domain), "{requests:?}");
        assert!(requests.contains(&fixture.required), "{requests:?}");
        let requested = manifest.contract_requests.iter()
            .find(|row| row.contract_hash == fixture.required)
            .unwrap();
        assert_eq!(
            requested.user_request_texts,
            std::collections::BTreeSet::from(["keep the callee total".to_owned()]),
            "explicit request texts are preserved exactly"
        );
        let entry = manifest.contract_requests.iter()
            .find(|row| row.contract_hash == fixture.entry_contract)
            .unwrap();
        assert_eq!(
            entry.user_request_texts,
            std::collections::BTreeSet::from(["keep the entry total".to_owned()]),
        );

        // Roots: the entry point, the independently selected type root and
        // the persisted explicit root roles of the selected constant and
        // contract request.
        assert_eq!(manifest.roots.len(), 4, "{:?}", manifest.roots);
        assert!(manifest.roots.iter().any(|root| root == &SemanticRoot::EntryPoint {
            impl_hash: fixture.caller.clone(),
        }));
        assert!(manifest.roots.iter().any(|root| root == &SemanticRoot::StructureType {
            type_hash: fixture.ledger_type.clone(),
        }));
        assert!(manifest.roots.iter().any(|root| root == &SemanticRoot::Constant {
            constant_hash: fixture.constant.clone(),
        }));
        assert!(manifest.roots.iter().any(|root| root == &SemanticRoot::ContractRequest {
            contract_hash: fixture.required.clone(),
        }));

        // Import declarations come from the admitted unified IMPORTS table:
        // the complete rows, including the selected native-package version,
        // are retained, and the version projection sees the (library, type)
        // slots only. No native package slot is derived from the historical
        // dependency label, which is not a selected ADR-073 version.
        assert_eq!(manifest.imports, fixture.imports);
        assert_eq!(
            projection["imports"],
            json!([{"library": "provider.pkg", "type": "native_package"}])
        );
        assert_eq!(projection["profile"], json!(crate::CALLABLE_EFFECTS_LANGUAGE_VERSION));

        // Order independence: permuting every selection input must not move
        // the digest or the projection.
        let mut reversed = selection.clone();
        reversed.bindings.reverse();
        reversed.exports.reverse();
        reversed.constants.reverse();
        reversed.contract_requests.reverse();
        reversed.structure_type_roots.reverse();
        let (_, reversed_hash, reversed_projection) =
            project(&package, &reversed, &fixture.imports);
        assert_eq!(version_hash, reversed_hash);
        assert_eq!(projection, reversed_projection);

        // Relabeling historical dependencies leaves unified import pins intact.
        let mut repinned = package.clone();
        repinned.manifest.dependencies.insert("provider".into(), "9.9.9".into());
        let (repinned_manifest, repinned_hash, _) =
            project(&repinned, &selection, &fixture.imports);
        assert_eq!(repinned_hash, version_hash);
        assert_eq!(repinned_manifest.imports, fixture.imports);
    }

    #[test]
    fn unreachable_rows_are_never_members_and_do_not_move_the_digest() {
        let (mut package, fixture) = callable_fixture(true);
        // Retained historical rows outside the selection: an unbound
        // implementation with its own contract, an unreferenced constant and
        // an unbound interface.
        let (stray, stray_contract, stray_interface) = (hash('7'), hash('8'), hash('4'));
        let stray_constant =
            package.stage_constant("fixture.Stray", &constant_declaration()).unwrap();
        let stray_signature = package.tables["functions"][&fixture.caller]
            ["function_signature_hash"].clone();
        package.tables.get_mut("functions").unwrap().insert(
            stray.clone(),
            json!({
                "impl_hash": stray,
                "function_signature_hash": stray_signature,
                "canonical_body": "{ 9i64 }",
                "provided_contract_hash": stray_contract,
                "arch": "", "os": "",
            }),
        );
        package.tables.get_mut("contracts").unwrap().insert(
            stray_contract.clone(),
            json!({
                "contract_hash": stray_contract, "contract_kind": "function",
                "user_request_texts": [], "review_records": [],
            }),
        );
        package.tables.get_mut("interfaces").unwrap().insert(
            stray_interface.clone(),
            json!({
                "interface_hash": stray_interface, "name": "fixture.stray",
                "public_contract_hash": stray_contract,
            }),
        );

        // The selection spans two targets (plan item 057): the portable
        // binding plus a macOS binding of the same interface, both stamped
        // rows. Unreachable rows stay excluded under the multi-target
        // selection, and the digest still equals the digest of the clean
        // package under the same selection.
        let mut multi_target = selection(&fixture);
        multi_target.bindings.push(FunctionBindingRoot {
            interface_hash: fixture.interface.clone(),
            arch: "aarch64".into(),
            os: "macos".into(),
            impl_hash: fixture.caller.clone(),
        });
        let macos_key = format!("{}:{}:aarch64:macos", fixture.version_hash, fixture.interface);
        let macos_binding = json!({
            "version_hash": fixture.version_hash, "interface_hash": fixture.interface,
            "arch": "aarch64", "os": "macos", "impl_hash": fixture.caller,
        });
        package.tables.get_mut("bindings").unwrap()
            .insert(macos_key.clone(), macos_binding.clone());
        let (manifest, version_hash, projection) = project(&package, &multi_target, &fixture.imports);
        assert_eq!(manifest.bindings.len(), 2, "{:?}", manifest.bindings);
        assert!(!manifest.implementations.contains(&stray), "{:?}", manifest.implementations);
        assert!(!manifest.interfaces.contains(&stray_interface));
        assert!(!manifest.constants.contains(&stray_constant));
        assert!(!manifest.contract_requests.iter()
            .any(|row| row.contract_hash == stray_contract));
        // The multi-target manifest closes idempotently over its own
        // selection.
        let graph = admitted_graph(&package, &fixture.imports);
        validate_membership_closure(&graph, &manifest).unwrap();

        // The same selection over the package without the stray rows must
        // produce the identical projection and digest: unreachable retained
        // objects do not contribute to the version identity.
        let (mut clean, clean_fixture) = callable_fixture(true);
        clean.tables.get_mut("bindings").unwrap().insert(macos_key, macos_binding);
        let (_, clean_hash, clean_projection) =
            project(&clean, &multi_target, &clean_fixture.imports);
        assert_eq!(version_hash, clean_hash);
        assert_eq!(projection, clean_projection);
    }

    /// Plan item 057: the publication membership is the union of the
    /// target-specific selections across all supported targets, not a single
    /// build's closure. A second implementation bound only on macOS joins the
    /// membership through the macOS binding, the union projection contains
    /// every member each single-target closure reaches, and the union
    /// manifest closes idempotently over its own selection.
    #[test]
    fn multi_target_selection_projects_the_union_of_the_target_closures() {
        let (mut package, fixture) = callable_fixture(false);
        // A second implementation with its own interface, bound only on
        // macOS: the portable closure never reaches it.
        let aux = hash('9');
        let aux_interface = hash('5');
        let caller_signature = package.tables["functions"][&fixture.caller]
            ["function_signature_hash"].clone();
        package.tables.get_mut("functions").unwrap().insert(aux.clone(), json!({
            "impl_hash": aux,
            "function_signature_hash": caller_signature,
            "canonical_body": {
                "callee_impl_hash": fixture.callee, "required_contract_hash": fixture.required,
            },
            "provided_contract_hash": fixture.public,
            "arch": "", "os": "",
        }));
        package.tables.get_mut("interfaces").unwrap().insert(
            aux_interface.clone(),
            json!({
                "interface_hash": aux_interface, "name": "fixture.aux",
                "public_contract_hash": fixture.public,
            }),
        );
        package.tables.get_mut("bindings").unwrap().insert(
            format!("{}:{}:aarch64:macos", fixture.version_hash, aux_interface),
            json!({
                "version_hash": fixture.version_hash, "interface_hash": aux_interface,
                "arch": "aarch64", "os": "macos", "impl_hash": aux,
            }),
        );

        // The single-target selections share the entry point, the export and
        // the independent roots; only the binding tuples differ per target.
        let mut base = selection(&fixture);
        let portable = base.bindings.remove(0);
        let macos = FunctionBindingRoot {
            interface_hash: aux_interface.clone(),
            arch: "aarch64".into(),
            os: "macos".into(),
            impl_hash: aux.clone(),
        };
        let portable_only =
            PublicationSelection { bindings: vec![portable.clone()], ..base.clone() };
        let macos_only = PublicationSelection { bindings: vec![macos.clone()], ..base.clone() };
        let multi = PublicationSelection { bindings: vec![portable, macos], ..base };

        let (_, _, portable_projection) = project(&package, &portable_only, &fixture.imports);
        let (_, _, macos_projection) = project(&package, &macos_only, &fixture.imports);
        let (multi_manifest, multi_hash, multi_projection) =
            project(&package, &multi, &fixture.imports);

        // Each single-target closure misses the other target's member: the
        // publication is the union, not one of them.
        assert!(
            !portable_projection["implementations"].as_array().unwrap().contains(&json!(aux)),
            "{portable_projection}",
        );
        assert!(
            macos_projection["implementations"].as_array().unwrap().contains(&json!(aux)),
            "{macos_projection}",
        );
        // Union completeness: both binding tuples and the members of both
        // closures.
        assert_eq!(multi_manifest.bindings.len(), 2, "{:?}", multi_manifest.bindings);
        assert!(multi_manifest.implementations.contains(&fixture.caller));
        assert!(multi_manifest.implementations.contains(&aux));
        assert!(multi_manifest.implementations.contains(&fixture.callee));
        assert_eq!(
            multi_manifest.interfaces,
            vec![fixture.interface.clone(), aux_interface.clone()],
            "the bound interfaces of both targets are members",
        );
        // Consistency: every member of each single-target closure is a member
        // of the union projection.
        for single in [portable_projection, macos_projection] {
            for family in ["implementations", "interfaces", "constants", "structures"] {
                for member in single[family].as_array().unwrap() {
                    let union = multi_projection[family].as_array().unwrap();
                    assert!(
                        union.contains(member),
                        "the union is missing the {family} member {member}",
                    );
                }
            }
            for request in single["contract_requests"].as_array().unwrap() {
                assert!(
                    multi_projection["contract_requests"].as_array().unwrap().contains(request),
                    "the union is missing the contract request {request}",
                );
            }
        }
        // The union manifest closes idempotently over its own selection, and
        // permuting the binding input order does not move the digest.
        let graph = admitted_graph(&package, &fixture.imports);
        validate_membership_closure(&graph, &multi_manifest).unwrap();
        let mut reversed = multi.clone();
        reversed.bindings.reverse();
        let (_, reversed_hash, reversed_projection) =
            project(&package, &reversed, &fixture.imports);
        assert_eq!(reversed_hash, multi_hash);
        assert_eq!(reversed_projection, multi_projection);
    }

    #[test]
    fn call_references_bring_callees_and_required_contracts_regardless_of_obligations() {
        let (with_calls, fixture) = callable_fixture(true);
        // Drop the explicit contract request root so the required contract
        // can only enter through the caller's admitted call reference.
        let closure_only = PublicationSelection {
            contract_requests: vec![],
            ..selection(&fixture)
        };
        let (reached, reached_hash, _) = project(&with_calls, &closure_only, &fixture.imports);
        assert!(reached.implementations.contains(&fixture.callee));
        let required = reached.contract_requests.iter()
            .find(|row| row.contract_hash == fixture.required)
            .expect("the required contract enters through the admitted call reference");
        assert_eq!(
            required.user_request_texts,
            std::collections::BTreeSet::from(["keep the callee total".to_owned()]),
        );

        // Removing the call-compatibility obligation removes neither the
        // callee nor its required contract and does not move the digest:
        // membership follows the admitted call references pinned by bodies,
        // not the verification obligations.
        let (without_calls, _) = callable_fixture(false);
        let (still_reached, still_hash, _) =
            project(&without_calls, &closure_only, &fixture.imports);
        assert!(still_reached.implementations.contains(&fixture.callee));
        assert!(still_reached.contract_requests.iter()
            .any(|row| row.contract_hash == fixture.required));
        assert_eq!(reached_hash, still_hash);
    }

    #[test]
    fn selected_iterator_application_reaches_only_its_private_provider() -> Result<()> {
        use crate::{canonical_ast::borrowed_iterators::Profile, named_function_text::owned_event, semantic_identity::SemanticFunction};

        let mut package = Package::empty(manifest(crate::CALLABLE_EFFECTS_LANGUAGE_VERSION)).as_unified_profile()?;
        let provider = Profile::recognize("<T>(value: MutIterator<T>) -> Option<T>").unwrap();
        let generic = crate::parse_function_signature(&package.manifest, provider.signature)?;
        let concrete = crate::parse_function_signature(&package.manifest, "(stream: MutIterator<ByteVec>) -> Option<ByteVec>")?;
        let provider_sig = package.stage_function_signature(&generic.typed)?;
        let caller_sig = package.stage_function_signature(&concrete.typed)?;
        let mut branch = |provided: String, required: String, entry: String| -> Result<(String, String)> {
            for contract in [&provided, &required, &entry] {
                package.tables.get_mut("contracts").unwrap().insert(contract.clone(), json!({
                    "contract_hash":contract, "contract_kind":"function", "user_request_texts":[], "review_records":[],
                }));
            }
            let named = provider.named("{ for item in value { return Some(item); } None }")?;
            let next = SemanticFunction::from_projection(&provider_sig, provider.body(), &provided, "", "", Some(named))?;
            let text = format!("{{ call::<ByteVec>({:?}, {required:?}, stream) }}", next.impl_hash);
            let (named, body) = owned_event::project(&concrete.typed, &text)?;
            let caller = SemanticFunction::from_projection(&caller_sig, body, &entry, "", "", Some(named))?;
            let functions = package.tables.get_mut("functions").unwrap();
            for function in [&next, &caller] {
                functions.insert(function.impl_hash.clone(), function.to_row()?);
            }
            Ok((caller.impl_hash, next.impl_hash))
        };
        let (caller, next) = branch(hash('1'), hash('2'), hash('3'))?;
        branch(hash('4'), hash('5'), hash('6'))?;
        let graph = Graph::from_package(&package)?;
        let node = graph.get("functions", &[&caller]).unwrap();
        let calls = node.call_references().map(|(callee, contract)| (
            callee.object().storage_key.clone(), contract.object().storage_key.clone()
        )).collect::<Vec<_>>();
        let selection = PublicationSelection { entry_point: Some(caller.clone()), ..Default::default() };
        let selected = selected_manifest_from_graph(&graph, &selection)?;
        assert_eq!(calls, [(next.clone(), hash('2'))]);
        validate_membership_closure(&graph, &selected)?;
        assert_eq!(selected.implementations.into_iter().collect::<BTreeSet<_>>(), BTreeSet::from([caller, next.clone()]));
        assert_eq!(selected.contract_requests.into_iter().map(|r| r.contract_hash).collect::<Vec<_>>(),
            [hash('1'), hash('2'), hash('3')]);
        package.tables.get_mut("functions").unwrap().remove(&next);
        let error = Graph::from_package(&package).unwrap_err().to_string();
        assert!(error.contains("missing Callee target functions"), "{error}");
        Ok(())
    }

    #[test]
    fn selected_contracts_move_the_version_hash_while_obligations_and_runs_do_not() {
        let (package, fixture) = callable_fixture(true);
        let selection = selection(&fixture);
        let (_, version_hash, _) = project(&package, &selection, &fixture.imports);

        // Changing a selected contract — here the exact request texts of the
        // entry contract that the bound interface reaches — changes the
        // VersionHash, and the changed texts are projected exactly.
        let mut changed = package.clone();
        changed.tables.get_mut("contracts").unwrap()
            .get_mut(&fixture.entry_contract).unwrap()["user_request_texts"] =
            json!(["keep the entry total on every path"]);
        let (changed_manifest, changed_hash, _) =
            project(&changed, &selection, &fixture.imports);
        assert_ne!(changed_hash, version_hash);
        let requested = changed_manifest.contract_requests.iter()
            .find(|row| row.contract_hash == fixture.entry_contract)
            .unwrap();
        assert_eq!(
            requested.user_request_texts,
            std::collections::BTreeSet::from(["keep the entry total on every path".to_owned()]),
        );

        // Adding a verification run for the existing obligation preserves
        // the digest: runs are excluded from VersionHash by ADR-075.
        let mut with_run = package.clone();
        let run_id = format!("{}1", "9".repeat(63));
        with_run.tables.get_mut("verification_runs").unwrap().insert(
            run_id.clone(),
            json!({
                "run_id": run_id, "obligation_hash": hash('f'), "status": "pass",
                "toolchain_digest": hash('8'), "checked_at": "2026-12-14T00:00:00Z",
            }),
        );
        let (_, run_hash, _) = project(&with_run, &selection, &fixture.imports);
        assert_eq!(run_hash, version_hash);

        // Omission represents an absent certificate. An explicit null
        // has no representation in the stored record.
        with_run.tables.get_mut("verification_runs").unwrap().get_mut(&run_id).unwrap()
            ["certificate"] = Value::Null;
        assert!(Graph::from_package(&with_run).is_err());
    }

    #[test]
    fn roots_fail_closed_on_missing_rows() {
        let (package, fixture) = callable_fixture(true);
        let graph = Graph::from_package(&package).unwrap();
        let base = selection(&fixture);

        let mut missing_entry = base.clone();
        missing_entry.entry_point = Some(hash('0'));
        let error = selected_manifest_from_graph(&graph, &missing_entry).unwrap_err();
        assert!(error.to_string().contains("entry point"), "{error}");

        let mut missing_binding = base.clone();
        missing_binding.bindings[0].impl_hash = hash('0');
        let error = selected_manifest_from_graph(&graph, &missing_binding).unwrap_err();
        assert!(error.to_string().contains("selected binding"), "{error}");

        let mut missing_export = base.clone();
        missing_export.exports[0].interface_hash = hash('0');
        let error = selected_manifest_from_graph(&graph, &missing_export).unwrap_err();
        assert!(error.to_string().contains("selected export"), "{error}");

        let mut missing_root = base.clone();
        missing_root.structure_type_roots[0] = hash('0');
        let error = selected_manifest_from_graph(&graph, &missing_root).unwrap_err();
        assert!(error.to_string().contains("structure type root"), "{error}");

        let mut missing_request = base.clone();
        missing_request.contract_requests[0].contract_hash = hash('0');
        let error = selected_manifest_from_graph(&graph, &missing_request).unwrap_err();
        assert!(error.to_string().contains("contract request"), "{error}");

        let mut missing_constant = base.clone();
        missing_constant.constants[0] = hash('0');
        let error = selected_manifest_from_graph(&graph, &missing_constant).unwrap_err();
        assert!(error.to_string().contains("selected constant"), "{error}");
    }

    /// One exact-layout package: a scalar record with a network-order field,
    /// bound through an exact structure binding. Layouts and declarations are
    /// derived with the exact admission helpers so every identity re-derives.
    fn exact_fixture() -> (Package, String, String, String, String) {
        use crate::structure_layout::{exact_declaration_row, ExactLayout, TargetAbiProfile};

        let edition = crate::EXACT_LAYOUTS_LANGUAGE_VERSION;
        let mut package = Package::empty(manifest(edition));
        let declaration: crate::structure::Declaration =
            serde_json::from_value(json!({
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
        let version_hash = hash('2');
        let binding_key = format!(
            "{version_hash}:{}:{}:{}",
            declaration.name, target.abi, target.version
        );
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
        package.tables.get_mut("versions").unwrap().insert(
            version_hash.clone(),
            json!({"version_hash": version_hash, "version": "1", "binding_hash": hash('3')}),
        );
        let declaration_name = declaration.name.clone();
        (package, structure, declaration_name, type_hash, version_hash)
    }

    #[test]
    fn exact_structure_bindings_project_types_layouts_and_structures() {
        let (package, structure, name, type_hash, _) = exact_fixture();
        let graph = Graph::from_package(&package).unwrap();
        let target = crate::structure_layout::TargetAbiProfile {
            abi: "linux-x86_64-sysv".into(), version: 1,
        };
        let selection = PublicationSelection {
            structure_bindings: vec![StructureBindingRoot {
                structure_name: name.clone(),
                target_abi_profile: target.clone(),
                type_hash: type_hash.clone(),
            }],
            ..PublicationSelection::default()
        };
        let manifest = selected_manifest_from_graph(&graph, &selection).unwrap();
        assert_eq!(manifest.structures, vec![structure.clone()]);
        assert_eq!(manifest.structure_bindings.len(), 1);
        assert_eq!(manifest.structure_bindings[0].type_hash, type_hash);
        assert!(manifest.roots.is_empty(), "a bound type needs no independent root");
        assert_eq!(manifest.profile, crate::EXACT_LAYOUTS_LANGUAGE_VERSION);
        let version = manifest.version_hash().unwrap();

        // Re-projecting the same selection is idempotent and the digest is
        // independent of the binding input order.
        let mut reversed = selection.clone();
        reversed.structure_bindings.reverse();
        let graph = Graph::from_package(&package).unwrap();
        let again = selected_manifest_from_graph(&graph, &reversed).unwrap();
        assert_eq!(again.version_hash().unwrap(), version);
        assert_eq!(again.projection().unwrap(), manifest.projection().unwrap());

        // A binding root that selects a missing type revision fails closed.
        let mut other = selection.clone();
        other.structure_bindings[0].type_hash = hash('5');
        let error = selected_manifest_from_graph(&graph, &other).unwrap_err();
        assert!(error.to_string().contains("structure binding"), "{error}");
    }

    #[test]
    fn fixed_array_layout_can_stage_but_cannot_publish_a_structure_binding() -> Result<()> {
        let (tables, type_hash) = crate::structure_layout::fixed_array_layout_tests::linux_stat_layout_candidate()?;
        let mut package = Package::empty(manifest(crate::CALLABLE_EFFECTS_LANGUAGE_VERSION)).as_unified_profile()?;
        package.tables.extend(tables);
        let graph = Graph::from_package(&package)?;
        let selection = PublicationSelection {
            structure_bindings: vec![StructureBindingRoot {
                structure_name: "syscalls.Stat".into(),
                target_abi_profile: TargetAbiProfile::for_native_target(("x86_64", "linux"))?,
                type_hash,
            }],
            ..Default::default()
        };
        let error = selected_manifest_from_graph(&graph, &selection).unwrap_err();
        assert!(error.to_string().contains("fixed array is unsupported"), "{error}");
        Ok(())
    }

    #[test]
    fn version_hash_matches_the_independent_canonical_formula() {
        // The expected digest is reproduced independently of Rust with the
        // Python script below over the exact projection of this fixture
        // (canonical JSON with sorted object keys; collections sorted; the
        // domain-separated VersionHash of ADR-075):
        //
        //   import hashlib, json
        //   def canon(v):
        //       if isinstance(v, dict):
        //           return "{" + ",".join(json.dumps(k) + ":" + canon(x)
        //               for k, x in sorted(v.items())) + "}"
        //       if isinstance(v, list):
        //           return "[" + ",".join(canon(x) for x in v) + "]"
        //       return json.dumps(v, separators=(",", ":"))
        //   decl = {"kind": "literal", "type": "I64", "value": "42"}
        //   const = hashlib.sha256(b"llmlang-constant/v1\x00"
        //       + canon(["fixture.Limit", decl]).encode()).hexdigest()
        //   projection = {
        //       "profile": "2.5.8.1.1",
        //       "implementations": ["11"*32, "22"*32],
        //       "interfaces": ["cd"*32],
        //       "bindings": [{"arch": "", "impl_hash": "11"*32,
        //                     "interface_hash": "cd"*32, "os": ""}],
        //       "structure_bindings": [],
        //       "imports": [{"library": "support", "type": "native_package"}],
        //       "exports": [],
        //       "constants": [const],
        //       "structures": [],
        //       "static_variables": [],
        //       "contract_requests": [{"contract_hash": "aa"*32,
        //                              "user_request_texts": ["total"]}],
        //       "roots": [{"constant_hash": const, "kind": "constant"},
        //                 {"contract_hash": "aa"*32, "kind": "contract_request"},
        //                 {"impl_hash": "11"*32, "kind": "entry_point"}],
        //   }
        //   print(hashlib.sha256(b"llmlang-selected-publication/v1\x00"
        //       + canon(projection).encode()).hexdigest())
        let mut package = Package::empty(manifest(crate::CALLABLE_EFFECTS_LANGUAGE_VERSION));
        let caller = "11".repeat(32);
        let callee = "22".repeat(32);
        let interface = "cd".repeat(32);
        let contract = "aa".repeat(32);
        let constant = crate::constant::row("fixture.Limit", &constant_declaration()).unwrap()
            ["constant_hash"].as_str().unwrap().to_owned();
        let signature = package.stage_function_signature(&json!({
            "parameters": [], "result": "I64",
        })).unwrap();
        package.tables.get_mut("functions").unwrap().insert(
            caller.clone(),
            json!({
                "impl_hash": caller, "function_signature_hash": signature,
                "canonical_body": {
                    "callee_impl_hash": callee, "required_contract_hash": contract,
                },
                "provided_contract_hash": contract,
                "arch": "", "os": "",
            }),
        );
        package.tables.get_mut("functions").unwrap().insert(
            callee.clone(),
            json!({
                "impl_hash": callee, "function_signature_hash": signature,
                "canonical_body": "{ 8i64 }", "provided_contract_hash": contract,
                "arch": "", "os": "",
            }),
        );
        package.tables.get_mut("contracts").unwrap().insert(
            contract.clone(),
            json!({
                "contract_hash": contract, "contract_kind": "function",
                "user_request_texts": ["total"], "review_records": [],
            }),
        );
        package.tables.get_mut("interfaces").unwrap().insert(
            interface.clone(),
            json!({
                "interface_hash": interface, "name": "fixture.entry",
                "public_contract_hash": contract,
            }),
        );
        let version_hash = "22".repeat(32);
        package.tables.get_mut("versions").unwrap().insert(
            version_hash.clone(),
            json!({"version_hash": version_hash, "version": "1", "binding_hash": "33".repeat(32)}),
        );
        package.tables.get_mut("bindings").unwrap().insert(
            format!("{version_hash}:{interface}::"),
            json!({
                "version_hash": version_hash, "interface_hash": interface,
                "arch": "", "os": "", "impl_hash": caller,
            }),
        );
        package.tables.get_mut("constants").unwrap().insert(
            constant.clone(),
            crate::constant::row("fixture.Limit", &constant_declaration()).unwrap(),
        );
        let imports = vec![Import {
            library: "support".into(),
            kind: ImportType::NativePackage,
            version: Some("44".repeat(32)),
        }];

        let selection = PublicationSelection {
            entry_point: Some(caller.clone()),
            bindings: vec![FunctionBindingRoot {
                interface_hash: interface.clone(),
                arch: "".into(), os: "".into(), impl_hash: caller.clone(),
            }],
            constants: vec![constant.clone()],
            contract_requests: vec![ContractRequestRoot {
                contract_hash: contract.clone(),
                user_request_texts: vec!["total".into()],
            }],
            ..PublicationSelection::default()
        };
        let (manifest, version, _) = project(&package, &selection, &imports);
        assert_eq!(manifest.implementations, vec![caller, callee]);
        assert_eq!(manifest.constants, vec![constant]);
        assert!(manifest.structures.is_empty());
        assert_eq!(version, VERSION_HASH_VECTOR);
    }

    #[test]
    fn closure_validation_accepts_the_projected_manifest_idempotently() {
        let (package, fixture) = callable_fixture(true);
        let graph = admitted_graph(&package, &fixture.imports);
        let (manifest, _, _) = project(&package, &selection(&fixture), &fixture.imports);
        // The projection of a closing manifest closes: repeated validation is
        // the same operation.
        validate_membership_closure(&graph, &manifest).unwrap();
        validate_membership_closure(&graph, &manifest).unwrap();
    }

    #[test]
    fn closure_validation_rejects_orphans_and_missing_slots() {
        let (mut package, fixture) = callable_fixture(true);
        // Admitted but unselected rows: an unbound implementation with its
        // own contract, an unbound interface and an unreached structure are
        // orphans, not missing-row references.
        let stray_contract = hash('8');
        let stray_interface = hash('4');
        let stray_signature = package.tables["functions"][&fixture.caller]
            ["function_signature_hash"].clone();
        package.tables.get_mut("functions").unwrap().insert(
            hash('7').clone(),
            json!({
                "impl_hash": hash('7'),
                "function_signature_hash": stray_signature,
                "canonical_body": "{ 9i64 }",
                "provided_contract_hash": stray_contract,
                "arch": "", "os": "",
            }),
        );
        package.tables.get_mut("contracts").unwrap().insert(
            stray_contract.clone(),
            json!({
                "contract_hash": stray_contract, "contract_kind": "function",
                "user_request_texts": [], "review_records": [],
            }),
        );
        package.tables.get_mut("interfaces").unwrap().insert(
            stray_interface.clone(),
            json!({
                "interface_hash": stray_interface, "name": "fixture.stray",
                "public_contract_hash": stray_contract,
            }),
        );
        let stray_structure = package.stage_structure(&serde_json::from_value(json!({
            "name": "fixture.Stray", "parents": [], "copy_policy": "copyable",
            "fields": [{"name": "amount", "type": "I64"}],
        })).unwrap()).unwrap();
        let graph = admitted_graph(&package, &fixture.imports);
        let (manifest, _, _) = project(&package, &selection(&fixture), &fixture.imports);

        // An orphan implementation: admitted, but no binding, entry or
        // closure edge selects it.
        let mut orphaned = manifest.clone();
        orphaned.implementations.push(hash('7'));
        let error = validate_membership_closure(&graph, &orphaned).unwrap_err();
        assert!(error.to_string().contains("does not close"), "{error}");

        // An orphan interface.
        let mut orphaned = manifest.clone();
        orphaned.interfaces.push(stray_interface.clone());
        assert!(validate_membership_closure(&graph, &orphaned).is_err());

        // An orphan structure.
        let mut orphaned = manifest.clone();
        orphaned.structures.push(stray_structure);
        assert!(validate_membership_closure(&graph, &orphaned).is_err());

        // A nonmember collection that cannot close.
        let mut orphaned = manifest.clone();
        orphaned.static_variables.push(crate::selected_manifest::SelectedStatic { name: "missing".into(), content_hash: hash('6') });
        assert!(validate_membership_closure(&graph, &orphaned).is_err());

        // A missing reachable slot: the callee reached through the admitted
        // call reference disappears from the claim.
        let mut incomplete = manifest.clone();
        incomplete.implementations.retain(|hash| *hash != fixture.callee);
        assert!(validate_membership_closure(&graph, &incomplete).is_err());

        // A missing reached contract: the public contract of the bound
        // interface disappears from the request set.
        let mut incomplete = manifest.clone();
        incomplete.contract_requests.retain(|row| {
            row.contract_hash != fixture.public
        });
        assert!(validate_membership_closure(&graph, &incomplete).is_err());

        // A claimed constant the graph does not admit fails the
        // claimed-member reference resolution.
        let mut unadmitted = manifest.clone();
        unadmitted.constants.push(hash('0'));
        assert!(validate_membership_closure(&graph, &unadmitted).is_err());

        // A root that does not select an admitted member: the entry root
        // claims an implementation the claim itself does not carry.
        let mut unadmitted = manifest.clone();
        unadmitted.roots[0] = SemanticRoot::EntryPoint { impl_hash: hash('0') };
        assert!(validate_membership_closure(&graph, &unadmitted).is_err());

        // A root naming a row the claim does not carry fails the entry
        // selection rule of the strict schema.
        let mut unadmitted = manifest.clone();
        unadmitted.implementations[0] = hash('0');
        assert!(validate_membership_closure(&graph, &unadmitted).is_err());

        // A conflicting claim: request texts that disagree with the
        // contract's staged texts fail the canonical projection.
        let mut conflicting = manifest.clone();
        for row in &mut conflicting.contract_requests {
            if row.contract_hash == fixture.required {
                row.user_request_texts =
                    std::collections::BTreeSet::from(["different".to_owned()]);
            }
        }
        let error = validate_membership_closure(&graph, &conflicting).unwrap_err();
        assert!(!error.to_string().is_empty());

        // An unknown root role cannot exist in the typed manifest value; the
        // strict wire schema rejects the role at the parse boundary (the
        // fail-closed path of the typed record schema).
        let mut unknown_role = manifest.projection().unwrap();
        unknown_role["roots"].as_array_mut().unwrap().push(
            json!({"kind": "unknown_role", "impl_hash": "x"}),
        );
        let error = serde_json::from_value::<SelectedManifest>(unknown_role)
            .unwrap_err()
            .to_string();
        assert!(error.contains("unknown variant"), "{error}");
    }

    #[test]
    fn named_scalar_body_selects_only_its_exact_typed_constant() {
        use crate::{named_function_text::NamedFunctionText, semantic_identity::SemanticFunction};

        let mut package = Package::empty(manifest(crate::CALLABLE_EFFECTS_LANGUAGE_VERSION))
            .as_unified_profile().unwrap();
        let signed = package.stage_constant("fixture.Signed", &constant_declaration()).unwrap();
        let unsigned = package.stage_constant("fixture.Unsigned", &crate::constant::Declaration::Literal {
            kind: "U64".into(), value: json!("42"),
        }).unwrap();
        let signature = crate::parse_function_signature(&package.manifest, "() -> I64").unwrap();
        let prototype = package.stage_function_signature(&signature.typed).unwrap();
        let contract = hash('c');
        package.tables.get_mut("contracts").unwrap().insert(contract.clone(), json!({
            "contract_hash":contract, "contract_kind":"function", "user_request_texts":[], "review_records":[],
        }));
        // Recompute both function identities so a type error can only be
        // detected by following the reference to the declaration.
        let install = |package: &mut Package, pin: &str| {
            let ir = json!([["return", ["var", format!("Constant_{pin}")]]]);
            let ast = json!({"encoding_version":1, "body":{"parameters":[], "result":"i64",
                "statements":[{"kind":"return", "value":{"kind":"constant",
                    "reference":{"constant_hash":pin}, "ty":"i64"}}]}});
            let text = NamedFunctionText::from_ordinary_scalar(&ir, &signature, &ast).unwrap().unwrap();
            let row = SemanticFunction::from_projection(&prototype, ast, &contract, "", "", Some(text)).unwrap();
            let functions = package.tables.get_mut("functions").unwrap();
            functions.clear();
            functions.insert(row.impl_hash.clone(), row.to_row().unwrap());
            row.impl_hash
        };
        let entry = install(&mut package, &signed);
        let graph = Graph::from_package(&package).unwrap();
        let selection = PublicationSelection { entry_point: Some(entry), ..Default::default() };
        let selected = selected_manifest_from_graph(&graph, &selection).unwrap();
        assert_eq!(selected.constants, vec![signed.clone()]);
        validate_membership_closure(&graph, &selected).unwrap();

        package.tables.get_mut("constants").unwrap().remove(&signed);
        let missing = Graph::from_package(&package).unwrap_err().to_string();
        assert!(missing.contains("missing Constant target constants"), "{missing}");
        install(&mut package, &unsigned);
        let mismatch = Graph::from_package(&package).unwrap_err().to_string();
        assert!(mismatch.contains("scalar constant disagrees with its declaration"), "{mismatch}");
    }

    #[test]
    fn constants_only_publications_close_on_their_own_set() {
        let mut package = Package::empty(manifest(crate::CALLABLE_EFFECTS_LANGUAGE_VERSION));
        let first = package.stage_constant("fixture.One", &constant_declaration()).unwrap();
        let second = package
            .stage_constant("fixture.Two", &crate::constant::Declaration::Literal {
                kind: "I64".into(), value: json!("7"),
            })
            .unwrap();
        let graph = Graph::from_package(&package).unwrap();
        let selection = PublicationSelection {
            constants: vec![first.clone(), second.clone()],
            ..PublicationSelection::default()
        };
        let manifest = selected_manifest_from_graph(&graph, &selection).unwrap();
        let mut expected = vec![first.clone(), second.clone()];
        expected.sort();
        assert_eq!(manifest.constants, expected, "constants-only membership is the selection");
        assert!(manifest.implementations.is_empty());
        validate_membership_closure(&graph, &manifest).unwrap();

        // The lifecycle selection resolves exactly: dropping one constant
        // yields a different, but equally closing, constants-only
        // publication.
        let smaller = PublicationSelection {
            constants: vec![first.clone()],
            ..PublicationSelection::default()
        };
        let manifest = selected_manifest_from_graph(&graph, &smaller).unwrap();
        assert_eq!(manifest.constants, vec![first]);
        validate_membership_closure(&graph, &manifest).unwrap();

        // A claim that names a constant the graph does not stage fails.
        let mut unadmitted = manifest.clone();
        unadmitted.constants.push(hash('0'));
        assert!(validate_membership_closure(&graph, &unadmitted).is_err());
    }

    #[test]
    fn claimed_members_without_explicit_roots_fail_the_closure() {
        let (mut package, fixture) = callable_fixture(true);
        // Admitted but unselected rows: an unreached constant and an
        // unreached contract exist in the graph outside the selection.
        let stray_constant =
            package.stage_constant("fixture.Stray", &constant_declaration()).unwrap();
        let stray_contract = hash('8');
        package.tables.get_mut("contracts").unwrap().insert(
            stray_contract.clone(),
            json!({
                "contract_hash": stray_contract, "contract_kind": "function",
                "user_request_texts": [], "review_records": [],
            }),
        );
        let graph = admitted_graph(&package, &fixture.imports);
        let (manifest, _, _) = project(&package, &selection(&fixture), &fixture.imports);

        // An admitted but unselected constant claimed without an explicit
        // root never survives the re-projection: claimed members are not
        // promoted to roots.
        let mut claimed = manifest.clone();
        claimed.constants.push(stray_constant.clone());
        let error = validate_membership_closure(&graph, &claimed).unwrap_err();
        assert!(error.to_string().contains("does not close"), "{error}");

        // The same for an admitted but unselected contract request: the
        // claim carries the contract's own texts, and the closure still
        // refuses it because no explicit root selects the contract.
        let mut claimed = manifest.clone();
        claimed.contract_requests.push(ContractRequest {
            contract_hash: stray_contract.clone(),
            user_request_texts: Default::default(),
        });
        let error = validate_membership_closure(&graph, &claimed).unwrap_err();
        assert!(error.to_string().contains("does not close"), "{error}");

        // The identical claims close when the explicit root roles are
        // persisted, exactly like the forward projection emits them.
        let mut rooted = claimed;
        rooted.constants.push(stray_constant.clone());
        rooted.roots.push(SemanticRoot::Constant { constant_hash: stray_constant });
        rooted.roots.push(SemanticRoot::ContractRequest { contract_hash: stray_contract });
        validate_membership_closure(&graph, &rooted).unwrap();
    }

    #[test]
    fn substituted_tuples_between_valid_objects_fail_the_row_match() {
        let (package, fixture) = callable_fixture(true);
        let graph = admitted_graph(&package, &fixture.imports);
        let (manifest, _, _) = project(&package, &selection(&fixture), &fixture.imports);

        // A substituted function binding between otherwise valid objects:
        // the callee implementation and the bound interface are both
        // admitted members, but no version-stamped binding row stamps the
        // substituted tuple, so the claim fails before the re-projection.
        let mut substituted = manifest.clone();
        substituted.bindings[0].impl_hash = fixture.callee.clone();
        let error = validate_membership_closure(&graph, &substituted).unwrap_err();
        assert!(
            error.to_string().contains("not stamped by a version-stamped binding row"),
            "{error}"
        );

        // A substituted export declaration: both the interface and the
        // declaration shape are valid, but no version-stamped export row
        // carries the substituted symbol.
        let mut substituted = manifest.clone();
        substituted.exports[0].declaration.symbol = "llmlang_c_other".into();
        let error = validate_membership_closure(&graph, &substituted).unwrap_err();
        assert!(
            error.to_string().contains("not stamped by a version-stamped export row"),
            "{error}"
        );

        // A substituted structure binding between otherwise valid objects
        // fails the same stamped-row match: the claimed tuple matches no
        // version-stamped structure binding row, and the match precedes the
        // re-projection's root resolution.
        let (exact_package, _, name, type_hash, _) = exact_fixture();
        let exact_graph = Graph::from_package(&exact_package).unwrap();
        let target = crate::structure_layout::TargetAbiProfile {
            abi: "linux-x86_64-sysv".into(), version: 1,
        };
        let selection = PublicationSelection {
            structure_bindings: vec![StructureBindingRoot {
                structure_name: name.clone(),
                target_abi_profile: target,
                type_hash: type_hash.clone(),
            }],
            ..PublicationSelection::default()
        };
        let exact_manifest = selected_manifest_from_graph(&exact_graph, &selection).unwrap();
        let mut substituted = exact_manifest.clone();
        substituted.structure_bindings[0].type_hash = hash('5');
        let error = validate_membership_closure(&exact_graph, &substituted).unwrap_err();
        assert!(
            error.to_string().contains("not stamped by a version-stamped structure binding row"),
            "{error}"
        );
    }

    #[test]
    fn closure_validation_rejects_unresolvable_member_references() {
        let (mut package, fixture) = callable_fixture(true);
        let graph = admitted_graph(&package, &fixture.imports);
        let (manifest, _, _) = project(&package, &selection(&fixture), &fixture.imports);
        let missing = hash('0');

        // A claimed member that no admitted row carries fails with its
        // exact per-collection reference diagnostic: a reference to a row
        // the graph does not admit at all is not an unreachable row.
        let mut unresolvable = manifest.clone();
        unresolvable.implementations.push(missing.clone());
        let error = validate_membership_closure(&graph, &unresolvable).unwrap_err();
        assert!(
            error.to_string().contains(
                &format!("claimed implementations member {missing} does not resolve to an admitted functions row"),
            ),
            "{error}",
        );

        let mut unresolvable = manifest.clone();
        unresolvable.interfaces.push(missing.clone());
        let error = validate_membership_closure(&graph, &unresolvable).unwrap_err();
        assert!(
            error.to_string().contains("does not resolve to an admitted interfaces row"),
            "{error}",
        );

        let mut unresolvable = manifest.clone();
        unresolvable.constants.push(missing.clone());
        let error = validate_membership_closure(&graph, &unresolvable).unwrap_err();
        assert!(
            error.to_string().contains("does not resolve to an admitted constants row"),
            "{error}",
        );

        let mut unresolvable = manifest.clone();
        unresolvable.structures.push(missing.clone());
        let error = validate_membership_closure(&graph, &unresolvable).unwrap_err();
        assert!(
            error.to_string().contains("does not resolve to an admitted structures row"),
            "{error}",
        );

        // The claimed static-variable selection is recovered from the list
        // and seeds the re-projection, so its missing-row reference fails
        // the seed resolution with the exact role.
        let mut unresolvable = manifest.clone();
        unresolvable.static_variables.push(crate::selected_manifest::SelectedStatic { name: "missing".into(), content_hash: missing.clone() });
        let error = validate_membership_closure(&graph, &unresolvable).unwrap_err();
        assert!(
            error.to_string().contains("selects a missing static_variables row"),
            "{error}",
        );

        // A claimed contract request row naming a contract the graph does
        // not admit fails the same reference resolution.
        let mut unresolvable = manifest.clone();
        unresolvable.contract_requests.push(ContractRequest {
            contract_hash: missing.clone(),
            user_request_texts: Default::default(),
        });
        let error = validate_membership_closure(&graph, &unresolvable).unwrap_err();
        assert!(
            error.to_string().contains("does not resolve to an admitted contracts row"),
            "{error}",
        );

        // The contrast that fixes the distinction: an admitted but unrooted
        // member is an orphan, not a missing-row reference — its rejection
        // is the closure mismatch.
        let stray = package.stage_constant("fixture.Orphan", &constant_declaration()).unwrap();
        let graph = admitted_graph(&package, &fixture.imports);
        let mut orphaned = manifest.clone();
        orphaned.constants.push(stray);
        let error = validate_membership_closure(&graph, &orphaned).unwrap_err();
        assert!(error.to_string().contains("does not close"), "{error}");
    }

    #[test]
    fn closure_validation_rejects_tampered_members_under_declared_roots() {
        let (package, fixture) = callable_fixture(true);
        let graph = admitted_graph(&package, &fixture.imports);
        let (manifest, _, _) = project(&package, &selection(&fixture), &fixture.imports);
        let missing = hash('0');

        // The entry root references a tampered member: the claimed
        // implementation hash resolves to no admitted functions row.
        let mut tampered = manifest.clone();
        tampered.implementations[0] = missing.clone();
        tampered.roots[0] = SemanticRoot::EntryPoint { impl_hash: missing.clone() };
        let error = validate_membership_closure(&graph, &tampered).unwrap_err();
        assert!(
            error.to_string().contains(
                &format!("entry point selects a missing functions row {missing}"),
            ),
            "{error}",
        );

        // The constant root references a tampered constant hash.
        let mut tampered = manifest.clone();
        let index = tampered.roots.iter().position(|root| matches!(
            root, SemanticRoot::Constant { .. },
        )).unwrap();
        tampered.roots[index] = SemanticRoot::Constant { constant_hash: missing.clone() };
        let error = validate_membership_closure(&graph, &tampered).unwrap_err();
        assert!(
            error.to_string().contains(
                &format!("selected constant selects a missing constants row {missing}"),
            ),
            "{error}",
        );

        // The contract request root references a tampered contract hash,
        // and the claim carries the tampered request row.
        let mut tampered = manifest.clone();
        tampered.contract_requests.push(ContractRequest {
            contract_hash: missing.clone(),
            user_request_texts: Default::default(),
        });
        tampered.roots.push(SemanticRoot::ContractRequest { contract_hash: missing.clone() });
        let error = validate_membership_closure(&graph, &tampered).unwrap_err();
        assert!(
            error.to_string().contains(
                &format!("selected contract request selects a missing contracts row {missing}"),
            ),
            "{error}",
        );
    }

    #[test]
    fn closure_validation_rejects_contradictory_request_claims() {
        let (package, fixture) = callable_fixture(true);
        let graph = admitted_graph(&package, &fixture.imports);
        let (manifest, _, _) = project(&package, &selection(&fixture), &fixture.imports);

        // The claim's request set contradicts the selected contract's own
        // staged texts: the entry contract stages one request text and the
        // claim carries none.
        let mut contradictory = manifest.clone();
        for row in &mut contradictory.contract_requests {
            if row.contract_hash == fixture.entry_contract {
                row.user_request_texts = Default::default();
            }
        }
        let error = validate_membership_closure(&graph, &contradictory).unwrap_err();
        assert!(error.to_string().contains("does not close"), "{error}");
    }

    /// One minimal multi-target package (plan item 057): one portable
    /// caller with one internal callee, bound to the same interface for two
    /// registered targets. The mini fixture stays in this module; the
    /// server-side multi-target helper is a neighbor this test must not
    /// touch.
    fn multi_target_fixture() -> (Package, String, String, String) {
        let edition = crate::CALLABLE_EFFECTS_LANGUAGE_VERSION;
        let mut package = Package::empty(manifest(edition));
        let signature = package.stage_function_signature(&json!({
            "parameters": [], "result": "I64",
        })).unwrap();
        let (caller, callee, entry, public, required, interface) =
            (hash('a'), hash('b'), hash('c'), hash('d'), hash('e'), hash('1'));
        {
            let functions = package.tables.get_mut("functions").unwrap();
            functions.insert(caller.clone(), json!({
                "impl_hash": caller,
                "function_signature_hash": signature,
                "canonical_body": {"callee_impl_hash": callee, "required_contract_hash": required},
                "provided_contract_hash": entry,
                "arch": "", "os": "",
            }));
            functions.insert(callee.clone(), json!({
                "impl_hash": callee,
                "function_signature_hash": signature,
                "canonical_body": "{ 8i64 }",
                "provided_contract_hash": public,
                "arch": "", "os": "",
            }));
        }
        for (contract, texts) in [
            (&entry, vec!["keep the entry total"]),
            (&public, Vec::<&str>::new()),
            (&required, vec!["keep the callee total"]),
        ] {
            package.tables.get_mut("contracts").unwrap().insert(
                contract.to_owned(),
                json!({
                    "contract_hash": contract, "contract_kind": "function",
                    "user_request_texts": texts, "review_records": [],
                }),
            );
        }
        package.tables.get_mut("interfaces").unwrap().insert(
            interface.clone(),
            json!({
                "interface_hash": interface, "name": "fixture.entry",
                "public_contract_hash": entry,
            }),
        );
        let version_hash = hash('2');
        package.tables.get_mut("versions").unwrap().insert(
            version_hash.clone(),
            json!({"version_hash": version_hash, "version": "1", "binding_hash": hash('3')}),
        );
        let bindings = package.tables.get_mut("bindings").unwrap();
        for (arch, os) in [("x86_64", "linux"), ("aarch64", "linux")] {
            bindings.insert(
                format!("{version_hash}:{interface}:{arch}:{os}"),
                json!({
                    "version_hash": version_hash, "interface_hash": interface,
                    "arch": arch, "os": os, "impl_hash": caller,
                }),
            );
        }
        (package, caller, callee, interface)
    }

    #[test]
    fn repeated_stamps_preserve_one_claim_and_stable_diagnostics() {
        let (mut package, caller, _, interface) = multi_target_fixture();
        let version = hash('4');
        package.tables.get_mut("versions").unwrap().insert(
            version.clone(),
            json!({"version_hash": version, "version": "2", "binding_hash": hash('5')}),
        );
        package.tables.get_mut("bindings").unwrap().insert(
            format!("{version}:{interface}:aarch64:linux"),
            json!({
                "version_hash": version, "interface_hash": interface,
                "arch": "aarch64", "os": "linux", "impl_hash": caller,
            }),
        );
        let graph = Graph::from_package(&package).unwrap();
        let mut selection = PublicationSelection {
            bindings: ["x86_64", "aarch64"].map(|arch| FunctionBindingRoot {
                interface_hash: interface.clone(), arch: arch.into(),
                os: "linux".into(), impl_hash: caller.clone(),
            }).into(),
            ..PublicationSelection::default()
        };
        check_version_stamped_tuples(&graph, &selection).unwrap();
        // The first missing claim follows the selection. The first
        // unclaimed stamp follows graph admission order.
        for binding in &mut selection.bindings {
            binding.os = "macos".into();
        }
        let error = check_version_stamped_tuples(&graph, &selection).unwrap_err();
        assert!(error.to_string().contains(":x86_64:macos:"), "{error}");
        selection.bindings.clear();
        let first = graph.objects().find_map(|node| match &node.object().row {
            Row::Binding(row) => Some(&row.arch),
            _ => None,
        }).unwrap();
        let error = check_version_stamped_tuples(&graph, &selection).unwrap_err();
        assert!(error.to_string().contains(&format!(":{first}:linux:")), "{error}");
    }

    #[test]
    fn multi_target_membership_closes_completely() {
        let (package, caller, callee, interface) = multi_target_fixture();
        let graph = Graph::from_package(&package).unwrap();
        let selection = PublicationSelection {
            entry_point: Some(caller.clone()),
            bindings: vec![
                FunctionBindingRoot {
                    interface_hash: interface.clone(),
                    arch: "x86_64".into(), os: "linux".into(),
                    impl_hash: caller.clone(),
                },
                FunctionBindingRoot {
                    interface_hash: interface.clone(),
                    arch: "aarch64".into(), os: "linux".into(),
                    impl_hash: caller.clone(),
                },
            ],
            ..PublicationSelection::default()
        };
        let manifest = selected_manifest_from_graph(&graph, &selection).unwrap();

        // The union across all supported targets: both stamped binding
        // tuples are members, and the closure brings the internal callee
        // and the reached contracts.
        assert_eq!(manifest.bindings.len(), 2, "{:?}", manifest.bindings);
        assert_eq!(manifest.implementations, vec![caller.clone(), callee.clone()]);
        assert_eq!(manifest.interfaces, vec![interface.clone()]);
        validate_membership_closure(&graph, &manifest).unwrap();

        // Completeness: dropping one target's stamped binding from the
        // claim narrows the selection and fails the stamped-row
        // completeness check instead of re-projecting to the narrowed
        // claim.
        let mut incomplete = manifest.clone();
        incomplete.bindings.remove(0);
        let error = validate_membership_closure(&graph, &incomplete).unwrap_err();
        assert!(
            error.to_string().contains("is not claimed by the manifest"),
            "{error}",
        );

        // The forward direction still holds: a binding tuple no stamped
        // row carries fails the stamped-row match.
        let mut substituted = manifest.clone();
        substituted.bindings.push(FunctionBinding {
            interface_hash: interface.clone(),
            arch: "i686".into(), os: "linux".into(),
            impl_hash: caller.clone(),
        });
        let error = validate_membership_closure(&graph, &substituted).unwrap_err();
        assert!(
            error.to_string().contains("not stamped by a version-stamped binding row"),
            "{error}",
        );
    }

    #[test]
    fn internal_dependencies_resolve_through_admission_and_close_into_membership() {
        // A member row whose internal dependency does not resolve cannot
        // form the graph at all: admission fails closed on the missing
        // signature pin before any projection runs.
        let (mut package, fixture) = callable_fixture(true);
        let dangling = hash('8');
        package.tables.get_mut("functions").unwrap().insert(
            dangling.clone(),
            json!({
                "impl_hash": dangling,
                "function_signature_hash": hash('0'),
                "canonical_body": "{ 1i64 }",
                "provided_contract_hash": fixture.entry_contract,
                "arch": "", "os": "",
            }),
        );
        let error = Graph::from_package(&package).unwrap_err().to_string();
        assert!(error.contains("missing Signature target"), "{error}");

        // On the clean package the closure carries every internal
        // dependency of each member: dropping a member reached only through
        // another member's internal pins — the record structure the
        // caller's signature pins through its managed region — fails the
        // closure.
        let (package, fixture) = callable_fixture(true);
        let graph = admitted_graph(&package, &fixture.imports);
        let (manifest, _, _) = project(&package, &selection(&fixture), &fixture.imports);
        let mut incomplete = manifest.clone();
        incomplete.structures.retain(|hash| *hash != fixture.account);
        assert!(validate_membership_closure(&graph, &incomplete).is_err());

        // The provided contract of the entry implementation is its internal
        // dependency: dropping the reached entry contract from the claim
        // fails the same way.
        let mut incomplete = manifest.clone();
        incomplete.contract_requests.retain(|row| {
            row.contract_hash != fixture.entry_contract
        });
        assert!(validate_membership_closure(&graph, &incomplete).is_err());
    }

    #[test]
    fn legacy_provider_records_are_not_a_source_of_import_declarations() {
        let (mut package, fixture) = callable_fixture(true);
        // A historical native-library provider record: legacy linkage
        // bookkeeping that the projection never consumes.
        package.stage_c_import(&crate::CImportProvider {
            abi: crate::LINUX_X86_64_C_ABI.into(),
            linkage: crate::CImportLinkage::StaticArchive,
            library: "support".into(),
        }).unwrap();
        let selection = selection(&fixture);
        let (without_imports, _, _) = project(&package, &selection, &[]);
        assert!(without_imports.imports.is_empty(), "{:?}", without_imports.imports);

        // Only the admitted unified IMPORTS table produces declarations.
        let imports = vec![Import {
            library: "provider.pkg".into(),
            kind: ImportType::StaticLibraryOnly,
            version: None,
        }];
        let (manifest, _, _) = project(&package, &selection, &imports);
        assert_eq!(
            manifest.imports, imports,
            "the admitted unified IMPORTS table is the sole source"
        );
    }

    #[test]
    fn native_package_slots_drive_version_hash_and_retain_exact_pins() {
        let (package, fixture) = callable_fixture(true);
        let selection = selection(&fixture);
        let (manifest, version_hash, projection) =
            project(&package, &selection, &fixture.imports);
        assert_eq!(manifest.imports, fixture.imports);

        // Changing only the selected version of the native-package slot
        // preserves VersionHash. The exact build still sees the new pin.
        let mut repinned = fixture.imports.clone();
        repinned[0].version = Some(hash('5'));
        let (repinned_manifest, repinned_hash, repinned_projection) =
            project(&package, &selection, &repinned);
        assert_eq!(
            repinned_hash, version_hash,
            "the selected import version stays outside VersionHash"
        );
        assert_eq!(repinned_projection, projection);
        assert_eq!(repinned_manifest.imports, repinned);
        assert_ne!(repinned_manifest.imports, manifest.imports);

        // Changing the slot itself changes VersionHash.
        let mut other_slot = fixture.imports.clone();
        other_slot[0].library = "other.pkg".into();
        let (_, moved_hash, _) = project(&package, &selection, &other_slot);
        assert_ne!(moved_hash, version_hash);
    }

    #[test]
    fn exact_closure_requires_the_admitted_binding_type() {
        let (package, structure, _, type_hash, _) = exact_fixture();
        let graph = Graph::from_package(&package).unwrap();
        let target = crate::structure_layout::TargetAbiProfile {
            abi: "linux-x86_64-sysv".into(), version: 1,
        };
        let selection = PublicationSelection {
            structure_bindings: vec![StructureBindingRoot {
                structure_name: "exact_abi.Socket".into(),
                target_abi_profile: target.clone(),
                type_hash: type_hash.clone(),
            }],
            ..PublicationSelection::default()
        };
        let manifest = selected_manifest_from_graph(&graph, &selection).unwrap();
        assert_eq!(manifest.structures, vec![structure]);
        validate_membership_closure(&graph, &manifest).unwrap();

        // A claim whose binding selects a type the graph does not admit
        // fails the root resolution.
        let mut unadmitted = manifest.clone();
        unadmitted.structure_bindings[0].type_hash = hash('5');
        let error = validate_membership_closure(&graph, &unadmitted).unwrap_err();
        assert!(error.to_string().contains("structure binding"), "{error}");
    }

    /// One complete unified-profile publication (plan items 034-036): an
    /// internal call, a native-package import slot, a version-stamped
    /// binding and export, and one static variable bound to the owning
    /// package name.
    fn unified_fixture() -> (Package, UnifiedMembers) {
        let edition = crate::CALLABLE_EFFECTS_LANGUAGE_VERSION;
        let manifest = Manifest {
            language_version: edition.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: BTreeMap::new(),
        };
        let mut package = Package::empty(manifest).as_unified_profile().unwrap();
        let signature = package
            .stage_function_signature(&json!({"parameters": [], "result": "I64"}))
            .unwrap();
        let (entry, public, required) = (hash('e'), hash('c'), hash('d'));
        let interface = crate::semantic_identity::interface_hash("example.API", &entry, &signature).unwrap();
        {
            let contracts = package.tables.get_mut("contracts").unwrap();
            for contract in [&entry, &public, &required] {
                contracts.insert(contract.clone(), json!({
                    "contract_hash": contract, "contract_kind": "function",
                    "user_request_texts": [], "review_records": [],
                }));
            }
        }
        package.tables.get_mut("interfaces").unwrap().insert(interface.clone(), json!({
            "interface_hash": interface, "name": "example.API", "public_contract_hash": entry,
            "function_signature_hash": signature,
        }));
        let imports = vec![Import {
            library: "provider.pkg".into(),
            kind: ImportType::NativePackage,
            version: Some("12".repeat(32)),
        }];
        *package.tables.get_mut("imports").unwrap() =
            crate::unified_imports::to_rows(&imports, true).unwrap();

        // The functions: the callee returns a literal, the caller's body
        // direct-calls it through the exact reference.
        let callee_body = json!({"encoding_version":1, "body":{"parameters":[], "result":"i64",
            "statements":[{"kind":"return","value":{"kind":"i64","value":8}}]}});
        let callee = crate::semantic_identity::SemanticFunction::new(
            &signature, callee_body, &public, "", "",
        ).unwrap();
        let caller_body = json!({"encoding_version":1, "body":{"parameters":[], "result":"i64",
            "statements":[{"kind":"return","value":{"kind":"direct_call",
                "reference":{"impl_hash": callee.impl_hash, "required_contract_hash": required},
                "signature":{"parameters":[], "result":"i64"}, "arguments":[]}}]}});
        let caller = crate::semantic_identity::SemanticFunction::new(
            &signature, caller_body, &entry, "", "",
        ).unwrap();
        {
            let functions = package.tables.get_mut("functions").unwrap();
            for function in [&callee, &caller] {
                functions.insert(
                    function.impl_hash.clone(),
                    serde_json::to_value(function).unwrap(),
                );
            }
        }

        // The static variable over one exact structure revision.
        let declaration: crate::structure::Declaration = serde_json::from_value(json!({
            "name": "example.Pair", "parents": [], "copy_policy": "copyable",
            "fields": [{"name": "first", "type": "I64"}, {"name": "second", "type": "I64"}],
        })).unwrap();
        let structure_row = crate::structure_layout::exact_declaration_row(
            &declaration, |_| unreachable!(),
        ).unwrap();
        let structure = structure_row["struct_impl_hash"].as_str().unwrap().to_owned();
        package.tables.get_mut("structures").unwrap().insert(structure.clone(), structure_row);
        let plain = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509".to_string();
        package.tables.get_mut("contracts").unwrap().insert(plain.clone(), json!({
            "contract_hash":plain,"contract_kind":"function","user_request_texts":[],"review_records":[]}));
        let layout = crate::structure_layout::ExactLayout::derive_record(
            &structure, &declaration,
            crate::structure_layout::TargetAbiProfile { abi: "linux-x86_64-sysv".into(), version: 1 },
            serde_json::from_value(json!({})).unwrap(), |_| None,
        ).unwrap();
        let ty = layout.type_hash().unwrap();
        package.tables.get_mut("structure_types").unwrap().insert(ty.clone(),
            json!({"type_hash":ty,"layout_hash":layout.layout_hash()}));
        package.tables.get_mut("structure_layouts").unwrap().insert(layout.layout_hash().into(), json!(layout));
        let sig = package.stage_function_signature(&json!({"parameters":[],"result":{"struct_impl_hash":structure}})).unwrap();
        let signature = crate::resolve_function_signature(&package.manifest, &sig,
            package.tables["function_signatures"][&sig]["function_signature_content"].as_str().unwrap()).unwrap();
        let (text, ast) = crate::named_function_text::NamedFunctionText::from_record_constructor(
            &format!("{{ return Record_{structure} {{ first: 0i64, second: 0i64 }}; }}"), &signature, ty,
        ).unwrap();
        let init = crate::semantic_identity::SemanticFunction::from_projection(
            &sig, json!(ast), &plain, "x86_64", "linux", Some(text),
        ).unwrap();
        package.tables.get_mut("functions").unwrap().insert(init.impl_hash.clone(), json!(init));
        let call = format!(r#"call("{}", "{plain}")"#, init.impl_hash);
        let static_hash = crate::semantic_identity::static_revision_key("example.pkg",
            "counter", &structure, &call,
        ).unwrap();
        package.tables.get_mut("static_variables").unwrap().insert(static_hash.clone(), json!({
            "name": "counter",
            "struct_impl_hash": structure, "canonical_initializer": call,
        }));

        // The version-stamped selection: the version row is self-verifying,
        // so the carried manifest is the real canonical projection.
        let selected = crate::selected_manifest::SelectedManifest {
            profile: edition.into(),
            implementations: vec![caller.impl_hash.clone(), callee.impl_hash.clone(), init.impl_hash.clone()],
            interfaces: vec![interface.clone()],
            bindings: vec![crate::selected_manifest::FunctionBinding {
                interface_hash: interface.clone(),
                impl_hash: caller.impl_hash.clone(),
                arch: String::new(),
                os: String::new(),
            }],
            structure_bindings: vec![],
            imports: imports.clone(),
            exports: vec![crate::selected_manifest::Export {
                interface_hash: interface.clone(),
                declaration: crate::c_abi::CExport {
                    abi: crate::LINUX_X86_64_C_ABI.into(),
                    symbol: "llmlang_c_f".into(),
                    signature: None,
                },
            }],
            constants: vec![],
            structures: vec![structure.clone()],
            static_variables: vec![crate::semantic_identity::static_revision(&static_hash).unwrap().1],
            contract_requests: [entry, public, required.clone(), plain].into_iter()
                .map(|contract_hash| crate::selected_manifest::ContractRequest {
                    contract_hash, user_request_texts: Default::default(),
                }).collect(),
            roots: vec![crate::selected_manifest::SemanticRoot::EntryPoint {
                impl_hash: caller.impl_hash.clone(),
            }],
        };
        let version = selected.version_hash().unwrap();
        package.tables.get_mut("versions").unwrap().insert(
            version.clone(),
            json!({"version_hash": version, "selected_manifest": selected.projection().unwrap()}),
        );
        package.tables.get_mut("bindings").unwrap().insert(
            format!("{version}:{interface}::"),
            json!({
                "version_hash": version, "interface_hash": interface,
                "impl_hash": caller.impl_hash, "arch": "", "os": "",
            }),
        );
        package.tables.get_mut("exports").unwrap().insert(
            format!("{version}:{interface}"),
            json!({
                "version_hash": version, "interface_hash": interface,
                "declaration": {"abi": crate::LINUX_X86_64_C_ABI, "symbol": "llmlang_c_f"},
            }),
        );
        (package, UnifiedMembers {
            initializer: init.impl_hash, caller: caller.impl_hash, callee: callee.impl_hash,
            interface, static_hash, imports,
        })
    }

    struct UnifiedMembers {
        caller: String,
        callee: String,
        interface: String,
        static_hash: String,
        initializer: String,
        imports: Vec<Import>,
    }

    #[test]
    fn unified_projection_and_closure_close_over_the_unified_graph() {
        let (package, members) = unified_fixture();
        let graph = Graph::from_named_package(&package, Some("example.pkg")).unwrap();
        let selection = PublicationSelection {
            entry_point: Some(members.caller.clone()),
            bindings: vec![FunctionBindingRoot {
                interface_hash: members.interface.clone(),
                arch: "".into(), os: "".into(),
                impl_hash: members.caller.clone(),
            }],
            exports: vec![ExportRoot {
                interface_hash: members.interface.clone(),
                declaration: json!({"abi": crate::LINUX_X86_64_C_ABI, "symbol": "llmlang_c_f"}),
            }],
            static_variables: vec![members.static_hash.clone()],
            ..PublicationSelection::default()
        };

        let manifest = selected_manifest_from_graph(&graph, &selection).unwrap();
        // The entry implementation and the callee reached through its
        // admitted AST call reference; the bound interface; the claimed
        // static variables; the complete import rows with their versions.
        let mut expected = vec![members.caller.clone(), members.callee.clone(), members.initializer.clone()];
        expected.sort();
        assert_eq!(manifest.implementations, expected);
        assert_eq!(manifest.interfaces, vec![members.interface.clone()]);
        assert_eq!(manifest.static_variables, vec![crate::semantic_identity::static_revision(&members.static_hash).unwrap().1]);
        assert_eq!(manifest.imports, members.imports);
        // The required contract enters through the admitted call reference.
        assert!(manifest.contract_requests.iter()
            .any(|row| row.contract_hash == hash('d')));

        // The closure validation of the projected manifest is idempotent
        // over the unified graph.
        validate_membership_closure(&graph, &manifest).unwrap();

        // Even rows selecting the same implementation need an unambiguous
        // scope. The portable fallback cannot break a tie between partials.
        let scope = |arch: &str, os: &str| FunctionBindingRoot {
            arch: arch.into(), os: os.into(), ..selection.bindings[0].clone()
        };
        let mut crossing = selection.clone();
        crossing.bindings.extend([scope("x86_64", ""), scope("", "linux")]);
        let error = selected_manifest_from_graph(&graph, &crossing).unwrap_err();
        assert!(error.to_string().contains("ambiguous binding for example.API"));
        crossing.bindings.push(scope("x86_64", "linux"));
        selected_manifest_from_graph(&graph, &crossing).unwrap();

        let mut changed = selection.clone();
        for signature in [Value::Null, json!([[],null]), json!({"parameters":[]})] {
            changed.exports[0].declaration["signature"] = signature;
            assert!(selected_manifest_from_graph(&graph, &changed).is_err());
        }

        let mut substituted = manifest.clone();
        substituted.static_variables[0].name = "other".into();
        assert!(validate_membership_closure(&graph, &substituted).unwrap_err()
            .to_string().contains("name does not match revision"));
        let mut duplicate = manifest.clone();
        duplicate.static_variables.push(manifest.static_variables[0].clone());
        assert!(duplicate.version_hash().unwrap_err().to_string().contains("duplicate static variable name"));

        // A claimed static variable no row admits fails the root
        // resolution.
        let mut missing = selection.clone();
        missing.static_variables = vec![hash('9')];
        let error = selected_manifest_from_graph(&graph, &missing)
            .unwrap_err()
            .to_string();
        assert!(error.contains("selects a missing static_variables row"), "{error}");

        // The same missing-row reference in a claim fails the closure
        // validation the same way: the recovered selection seeds the
        // re-projection.
        let mut missing_claim = manifest.clone();
        missing_claim.static_variables.push(crate::selected_manifest::SelectedStatic { name: "missing".into(), content_hash: hash('9') });
        let error = validate_membership_closure(&graph, &missing_claim)
            .unwrap_err()
            .to_string();
        assert!(error.contains("selects a missing static_variables row"), "{error}");

        // A binding tuple no stamped row carries fails before the
        // re-projection.
        let mut unbound = manifest.clone();
        unbound.bindings[0].impl_hash = hash('8');
        let error = validate_membership_closure(&graph, &unbound).unwrap_err().to_string();
        assert!(error.contains("is not stamped by a version-stamped binding row"), "{error}");
    }
}
