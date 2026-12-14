//! Experimental ADR-075 publication projection over the admitted graph.
//!
//! The projection answers, for every workspace revision, what the
//! content-addressed publication membership of the candidate would be under
//! the finalized unified-profile design: the explicit selection seeds typed
//! roots in the candidate's own publication view, and the library closure
//! ([`llmlang_spg::graph_membership::selected_manifest_from_graph`]) collects
//! every semantically required member to a fixed point. The report carries
//! the VersionHash and the canonical projection of that membership.
//!
//! Status: diagnostic only (plan item 019 evidence, AG-4 groundwork). The
//! report is attached to the verify response and is never written to the
//! wire, to the VERSIONS table or to any publication path; no identity or
//! admission decision consumes it yet. The publication view is a derived
//! in-memory projection: the candidate's own tables with verification
//! obligations that reference dependency rows (provider callees,
//! provider-staged contracts) removed together with their runs, because
//! ADR-075 excludes a provider selection from the caller's publication
//! membership and excludes obligations and runs from VersionHash. The
//! candidate itself is never mutated, and a projection failure never fails
//! the revision: it degrades to an unavailable diagnostic.

use super::{changes, validation, Program, Result, Server, ServerError};
use llmlang_spg::graph_membership::{
    selected_manifest_from_graph, ExportRoot, FunctionBindingRoot, PublicationSelection,
    StructureBindingRoot,
};
use llmlang_spg::structure_layout::TargetAbiProfile;
use llmlang_spg::Graph;
use serde_json::{json, Value};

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
fn publication_view(server: &Server, program: &Program) -> Result<Graph> {
    let mut view = program.package();
    for dependency in server.dependency_packages(program)?.values() {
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
    // Cross-package call obligations reference provider implementations and
    // provider-staged contracts; they are not members of the caller's
    // publication. Internal obligations stay and keep the calls adjacency
    // that brings internal callees into the membership.
    let local = |table: &str, hash: Option<&str>| {
        hash.is_none_or(|hash| program.tables[table].contains_key(hash))
    };
    let mut dropped = std::collections::BTreeSet::new();
    view.tables
        .get_mut("verification_obligations")
        .expect("obligation table")
        .retain(|_, row| {
            let keep = local("functions", row["caller_impl_hash"].as_str())
                && local("functions", row["callee_impl_hash"].as_str())
                && local("structures", row["struct_impl_hash"].as_str())
                && local("contracts", row["public_contract_hash"].as_str())
                && local("contracts", row["caller_required_contract_hash"].as_str());
            if !keep {
                dropped.insert(
                    row["obligation_hash"].as_str().unwrap_or_default().to_owned(),
                );
            }
            keep
        });
    view.tables
        .get_mut("verification_runs")
        .expect("run table")
        .retain(|_, row| {
            row["obligation_hash"]
                .as_str()
                .is_none_or(|hash| !dropped.contains(hash))
        });
    Graph::from_package(&view).map_err(validation)
}

/// The explicit selection of the candidate: its declared bindings, exports,
/// exact structure bindings and entry point, plus its whole constant set for
/// a constants-only publication. Independent structure type or layout roots
/// and per-contract request selections have no authoring surface yet, so
/// they stay empty here; the schema keeps them for the adopting profile.
fn publication_selection(program: &Program) -> Result<PublicationSelection> {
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
    // A constants-only publication selects its whole constant set; with
    // selected definitions in place, constants enter through the closure and
    // unreferenced constants stay outside the membership.
    if program.tables["functions"].is_empty() {
        selection.constants = program.tables["constants"].keys().cloned().collect();
    }
    Ok(selection)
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
/// whose projection cannot be computed (for example a system-library import
/// without proven linkage evidence, or a historical structure binding)
/// reports the projection as unavailable with the reason.
pub(super) fn diagnostic(server: &Server, program: &Program) -> Value {
    projection(server, program).unwrap_or_else(|error: ServerError| {
        json!({"available": false, "reason": error.message})
    })
}

#[cfg(test)]
mod tests {
    use super::*;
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
            selection: Selection { binding_version: Some("1".into()), entry_point: None },
            manifest: package.manifest.clone(),
            tables: package.tables,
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
            selection: Selection { binding_version: Some("1".into()), entry_point: None },
            manifest: package.manifest.clone(),
            tables: package.tables,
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
}
