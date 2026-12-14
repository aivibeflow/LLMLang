//! Production admission gate for direct-call graph membership.
//!
//! Every direct scalar call pin (`callee_impl_hash`,
//! `required_contract_hash`) projected from a candidate's function bodies is
//! admitted only when an exact immutable authorized snapshot owns both the
//! callee implementation row and the complete required function contract,
//! the callee row re-derives its implementation identity, and the callee's
//! declared target scope covers the caller scope. Rows merged into the
//! combined package lose their owning snapshot, so attribution always
//! consults the authorized snapshots, never the merged table.

use super::{changes, native, obligations, scalar_source, validation, Package, Program, Result, ServerError};
use serde_json::Value;
use std::collections::BTreeMap;

/// The authorized admission context for a candidate workspace: the candidate
/// program itself plus the dependency snapshots selected by its exact
/// manifest pins (exactly what
/// [`super::Server::dependencies_for_manifest`] returns, keyed by snapshot
/// ID). Direct-call membership is authorized against these snapshots because
/// the combined merge loses row ownership and legitimately admits equivalent
/// replicated rows.
pub(super) struct AuthorizedGraph<'a> {
    pub(super) local: &'a Program,
    pub(super) dependencies: &'a BTreeMap<String, &'a Program>,
}

/// Lazily built admission context for one authorized snapshot. `package` is
/// the snapshot's own package view (its manifest resolves its rows);
/// `catalog` is the native interface catalog rebuilt only when a callee row
/// needs the linked native identity.
struct Snapshot<'a> {
    program: &'a Program,
    package: Package,
    catalog: Option<native::Catalog>,
}

/// Authorize every direct call pin against the exact authorized snapshots.
///
/// Contract: `authorized` supplies the candidate program and the dependency
/// snapshots resolved by its exact manifest pins; `combined` is the merged
/// package whose functions, contracts and obligations the graph actually
/// resolves. For each direct pin found in a candidate body the validator
/// requires an authorized snapshot that owns the callee implementation row
/// (local first, then dependencies in snapshot ID order) and, for that same
/// snapshot:
///
/// 1. owns the required contract with complete, identity-consistent rule
///    membership ([`changes::check_exact_function_contract`]);
/// 2. re-derives the callee row's implementation identity through the same
///    formulas the authoring path uses, including the foreign declaration
///    identity and the linked native identity;
/// 3. declares a callee target scope covering every registered target the
///    caller scope matches (the ADR-050 subsumption rule used by the exact
///    scalar catalog).
///
/// Equivalent rows replicated in several snapshots are admitted by any
/// qualifying owner; a unique owner is not required. A pin with no owner, an
/// owner without the required contract, an owner whose callee identity no
/// longer re-derives, or a callee scope narrower than the caller scope is
/// rejected fail-closed with one deterministic `ValidationFailed` diagnostic
/// naming the pin and the first rejection reason. Any rejection leaves the
/// ChangeSet atomically rejected without mutating the candidate workspace.
///
/// This is the server-side equivalent admission for historical production
/// FUNCTIONS rows (identity `llmlang-server-implementation-v1`). Canonical
/// `SemanticFunction` rows do not exist in production yet; when they do,
/// [`llmlang_spg::canonical_ast::build_exact_scalar_call_catalog`] provides
/// the AST-level catalog path and this validator keeps enforcing ownership,
/// contract membership and target coverage. Membership is not call
/// compatibility: `call_compatibility` obligations and their verification
/// remain unchanged.
pub(super) fn validate_call_membership(
    authorized: &AuthorizedGraph<'_>,
    combined: &Package,
) -> Result<()> {
    if authorized.local.manifest.language_version == llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION {
        // The exact-layout profile admits calls through its own exact
        // lowering; scalar catalog membership there remains future work.
        return Ok(());
    }
    let calls = obligations::from_ir(&authorized.local.package())?;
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
            // The merged graph the obligations and backend resolve against
            // must contain the pinned implementation before attribution.
            if !combined.tables["functions"].contains_key(&call.callee_impl_hash) {
                return Err(rejected(
                    call,
                    "the combined graph does not resolve the pinned implementation",
                ));
            }
            let mut first_rejection = None;
            let mut admitted = false;
            for (index, owner) in owners.iter().enumerate() {
                let Some(row) = owner.tables["functions"].get(&call.callee_impl_hash) else {
                    continue;
                };
                let snapshot = snapshots[index].get_or_insert_with(|| Snapshot::new(owner));
                match snapshot.admit(authorized, row, caller_scope, call)? {
                    None => {
                        admitted = true;
                        break;
                    }
                    Some(reason) if first_rejection.is_none() => first_rejection = Some(reason),
                    Some(_) => {}
                }
            }
            if !admitted {
                let reason = first_rejection.unwrap_or_else(|| {
                    "no authorized snapshot owns the pinned implementation".to_owned()
                });
                return Err(rejected(call, &reason));
            }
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

impl<'a> Snapshot<'a> {
    fn new(program: &'a Program) -> Self {
        Self { program, package: program.package(), catalog: None }
    }

    /// Admit one pinned callee row owned by this snapshot. `Ok(None)`
    /// authorizes the pin; `Ok(Some(reason))` rejects it with a
    /// deterministic reason; `Err` is a hard admission failure.
    fn admit(
        &mut self,
        authorized: &AuthorizedGraph<'_>,
        row: &Value,
        caller_scope: (&str, &str),
        call: &obligations::ResolvedCall,
    ) -> Result<Option<String>> {
        if let Err(error) = changes::check_exact_function_contract(&self.package, &call.required_contract_hash) {
            return Ok(Some(format!(
                "owning snapshot {} does not admit the required contract: {error}",
                self.label(),
            )));
        }
        if let Err(error) = self.callee_identity(authorized, &call.callee_impl_hash, row) {
            return Ok(Some(format!(
                "owning snapshot {} does not re-derive the callee identity: {error}",
                self.label(),
            )));
        }
        let callee_scope = llmlang_spg::target_scope(row).map_err(validation)?;
        if !covers(callee_scope, caller_scope) {
            return Ok(Some(format!(
                "owning snapshot {} callee scope ({:?}, {:?}) does not cover the caller scope ({:?}, {:?})",
                self.label(), callee_scope.0, callee_scope.1, caller_scope.0, caller_scope.1,
            )));
        }
        Ok(None)
    }

    /// Re-derive the callee row identity exactly like the authoring path:
    /// the foreign declaration identity, the server function identity
    /// formula, or the linked native identity for rows outside the scalar
    /// proof fragment.
    fn callee_identity(
        &mut self,
        authorized: &AuthorizedGraph<'_>,
        implementation: &str,
        row: &Value,
    ) -> Result<()> {
        let program = self.program;
        let signature = self.package.function_signature(row).map_err(validation)?;
        let contract = row["provided_contract_hash"]
            .as_str()
            .ok_or_else(|| validation("missing provided contract"))?;
        if let Some(import) = self.package.c_import(row).map_err(validation)? {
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
        if scalar_source::supported_signature(&self.package, row) {
            if authored != implementation {
                return Err(validation("function source identity mismatch"));
            }
            return Ok(());
        }
        if self.catalog.is_none() {
            self.catalog = Some(owning_catalog(authorized, program)?);
        }
        let catalog = self.catalog.as_ref().expect("rebuilt native catalog");
        let linked = native::implementation_identity(program.name.as_str(), &self.package, row, catalog)?;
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

/// A callee scope covers the caller when it matches every registered target
/// the caller scope matches (the same rule as the exact scalar catalog).
fn covers(callee: (&str, &str), caller: (&str, &str)) -> bool {
    llmlang_spg::BUILD_TARGETS
        .iter()
        .copied()
        .filter(|target| llmlang_spg::target_matches(caller, *target))
        .all(|target| llmlang_spg::target_matches(callee, target))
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

    /// The owning provider snapshot must contain the required contract; a
    /// contract staged only in the caller does not authorize the pin.
    #[test]
    fn required_contract_missing_from_owning_snapshot_fails() {
        let provider_dir = state_directory();
        let (_path, (callee, _required)) = publish_provider(provider_dir.path(), "1", false);
        let consumer_dir = state_directory();
        let mut consumer = Server::open(consumer_dir.path()).unwrap();
        let goal = json!({"kind": "ensures", "predicate": "result >= 100"});
        let (scope, workspace_id, goal) = stage_consumer(&mut consumer, &_path, goal);
        let body = format!(r#"{{ return call("{callee}", "{goal}"); }}"#);
        let refused = consumer.call("apply_change_set", json!({
            "workspace_id": workspace_id, "expected_revision": scope["expected_revision"],
            "idempotency_key": "membership-consumer-stranger-contract",
            "operations": caller_operations(body, &goal),
        })).err().expect("a required contract outside the owning snapshot must fail");
        assert!(refused.message.contains("call membership rejected"), "{refused}");
        assert!(refused.message.contains("does not admit the required contract"), "{refused}");
        assert_eq!(
            consumer.call("inspect_workspace", json!({"workspace_id": workspace_id}))
                .unwrap()["revision"],
            scope["expected_revision"],
        );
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

    /// A portable caller cannot pin a callee whose declared target scope is
    /// narrower than the caller scope.
    #[test]
    fn callee_scope_narrower_than_caller_fails() {
        let provider_dir = state_directory();
        let (_path, (callee, required)) = publish_provider(provider_dir.path(), "1", true);
        let consumer_dir = state_directory();
        let mut consumer = Server::open(consumer_dir.path()).unwrap();
        let goal = json!({"kind": "ensures", "predicate": "result >= 0"});
        let (scope, workspace_id, goal) = stage_consumer(&mut consumer, &_path, goal);
        let body = format!(r#"{{ return call("{callee}", "{required}"); }}"#);
        let refused = consumer.call("apply_change_set", json!({
            "workspace_id": workspace_id, "expected_revision": scope["expected_revision"],
            "idempotency_key": "membership-consumer-narrow-scope",
            "operations": caller_operations(body, &goal),
        })).err().expect("a narrower callee scope must fail");
        assert!(refused.message.contains("call membership rejected"), "{refused}");
        assert!(refused.message.contains("does not cover the caller scope"), "{refused}");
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
}
