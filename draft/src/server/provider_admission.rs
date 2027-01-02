//! Prove bounded portable integer calls against independently checked providers.

use super::{hash, native, obligations, scalar_source, snapshot_id, validation, verification_runs, Result, Server, ServerError};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::BTreeSet;

#[derive(Debug, Serialize)]
struct ProviderSelection<'a> {
    target: native::Target<'static>,
    binding_scope: native::Target<'a>,
    implementation: &'a str,
    provided_contract: &'a str,
}

#[derive(Debug)]
struct ProviderAdmission {
    context_hash: String,
}

impl Server {
    fn verify_portable_scalar_providers(
        &self, snapshot: &str, pin: &native::InterfacePin, signature: &Value,
    ) -> Result<ProviderAdmission> {
        let program = self.state.snapshots.get(snapshot)
            .ok_or_else(|| validation("portable provider snapshot is not registered"))?;
        if snapshot_id(program)? != snapshot {
            return Err(validation("portable provider snapshot identity mismatch"));
        }
        if !program.manifest.dependencies.is_empty() {
            return Err(unsupported_provider(&pin.name));
        }
        let catalog = Self::native_catalog(program)?;
        let binding = catalog.get(&pin.name).filter(|binding| &binding.pin == pin && !binding.associated)
            .ok_or_else(|| validation("portable provider interface pin mismatch"))?;
        let functions = &program.tables["functions"];
        let selections = llmlang_spg::BUILD_TARGETS.iter().map(|&target| {
            let (binding_scope, implementation) = binding.select(target, functions)?;
            let provided_contract = functions[implementation]["provided_contract_hash"].as_str()
                .ok_or_else(|| validation("portable provider has no provided contract pin"))?;
            Ok(ProviderSelection { target, binding_scope, implementation, provided_contract })
        }).collect::<Result<Vec<_>>>()?;
        let roots = selections.iter().map(|selection| selection.implementation).collect::<BTreeSet<_>>();
        let package = self.validate(program)?;
        for &implementation in &roots {
            let row = &functions[implementation];
            if package.function_signature(row).map_err(validation)?
                .into_scalar().map_err(validation)?.typed != *signature
                || !scalar_source::supported_signature(&package, row)
            {
                return Err(unsupported_provider(implementation));
            }
            let (body, platform_premises) = scalar_source::proof_body(&package, row)?;
            let mut calls = BTreeSet::new();
            obligations::collect_pins(&body, &mut calls);
            // The existing backend takes proof roots, not an arbitrary target.
            // A leaf scalar body can be rechecked without selecting a target.
            if !body.is_array() || !calls.is_empty() || !platform_premises.is_empty() {
                return Err(unsupported_provider(implementation));
            }
        }

        let verification = self.backend("verify", program, &package, Some(&roots))?;
        let report = &verification["report"];
        for &implementation in &roots {
            let provided = &functions[implementation]["provided_contract_hash"];
            if !verified_exact_provider(report, implementation, provided, &pin.required_contract_hash) {
                return Err(ServerError::new("VerificationFailed",
                    format!("portable provider {implementation} lacks verified body conformance or public refinement"),
                ));
            }
        }
        if verification["ok"] != true || report["status"] != "VERIFIED" {
            return Err(ServerError::new("VerificationFailed", "portable provider proof set did not verify"));
        }
        let context_hash = hash(&(
            "llmlang-portable-provider-admission/v1", snapshot, pin, signature, &selections,
        ))?;
        Ok(ProviderAdmission { context_hash })
    }
}

fn unsupported_provider(implementation: &str) -> ServerError {
    ServerError::new("UnsupportedProfile",
        format!("portable provider {implementation} requires a matching leaf scalar signature and no platform premises"),
    )
}

pub(super) fn verified_exact_provider(report: &Value, implementation: &str, provided: &Value, required: &str) -> bool {
    report["checks"].as_array().into_iter().flatten().any(|check| {
        check["function"].as_str().is_some_and(|name| {
            let identity = &report["identities"][name];
            identity["implementation_hash"] == implementation
                && identity["provided_contract_hash"] == *provided
                && identity["required_or_public_contract_hash"] == required
                && verification_runs::scalar_status(report, check, "body") == "VERIFIED"
                && verification_runs::scalar_status(report, check, "refinement") == "VERIFIED"
        })
    })
}

// A conditional result reaches history through close, including cache hits.
pub(super) struct PortableAttempt {
    caller_snapshot: String,
    caller_implementation: String,
    caller_input: Value,
    pub(super) caller_report: Value,
    admission: Result<ProviderAdmission>,
}

impl Server {
    pub(super) fn verify_portable_call(
        &self, program: &super::Program, package: &llmlang_spg::Package,
    ) -> Result<Option<PortableAttempt>> {
        use super::{boogie_lower, boogie_verify};

        // This route discharges all obligations for one plain bound caller.
        // Leave packages with additional roots or other proof surfaces in
        // the ordinary planner.
        if program.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
            || program.selection.entry_point.is_some()
            || program.selection.binding_version.is_none()
            || program.manifest.dependencies.len() != 1
            || ["functions", "interfaces", "bindings", "contracts"]
                .iter().any(|table| program.tables[*table].len() != 1)
            || ["constants", "structures", "structure_bindings", "structure_types", "structure_layouts"]
                .iter().any(|table| !program.tables[*table].is_empty())
        {
            return Ok(None);
        }
        let (implementation, row) = program.tables["functions"].iter().next().unwrap();
        let entry = program.tables["bindings"].values().next().unwrap();
        let interface = program.tables["interfaces"].values().next().unwrap();
        let provided = &row["provided_contract_hash"];
        let Some(signature) = package.function_signature(row).ok()
            .and_then(|signature| signature.into_scalar().ok()) else {
            return Ok(None);
        };
        let signature = &signature.typed;
        if entry["impl_hash"] != implementation.as_str()
            || entry["interface_hash"] != interface["interface_hash"]
            || interface["public_contract_hash"] != *provided
            || signature["result"] != "i32"
            || llmlang_spg::target_scope(row).map_err(validation)? != ("", "")
            || llmlang_spg::target_scope(entry).map_err(validation)? != ("", "")
        {
            return Ok(None);
        }

        let Some(body) = row["canonical_body"].as_str().and_then(|body| syn::parse_str::<syn::Block>(body).ok()) else {
            return Ok(None);
        };
        let [syn::Stmt::Expr(syn::Expr::Call(call), None)] = body.stmts.as_slice() else {
            return Ok(None);
        };
        let syn::Expr::Path(path) = call.func.as_ref() else {
            return Ok(None);
        };
        if !call.attrs.is_empty() || !path.attrs.is_empty() || path.qself.is_some()
            || path.path.leading_colon.is_some() || path.path.segments.len() != 2
            || path.path.segments.iter().any(|segment| !segment.arguments.is_empty())
        {
            return Ok(None);
        }

        let (parameters, result) = super::scalar_backend::signature(signature)?;
        let argument = match parameters.as_slice() {
            [] if call.args.is_empty() => None,
            [(name, "i32")] if call.args.len() == 1
                && matches!(&call.args[0], syn::Expr::Path(arg)
                    if arg.attrs.is_empty() && arg.qself.is_none()
                        && arg.path.is_ident(*name)) => Some(*name),
            _ => return Ok(None),
        };
        let Some(goal_rules) = bounded_scalar_rules(program, provided, argument.is_some()) else {
            return Ok(None);
        };
        let namespace = path.path.segments[0].ident.to_string();
        let Some(version) = program.manifest.dependencies.get(&namespace) else {
            return Ok(None);
        };
        let (snapshot, provider) = self.dependency(&namespace, version)?;
        let catalogs = self.native_catalogs(program)?;
        let catalog = catalogs.interfaces.get(implementation.as_str())
            .ok_or_else(|| validation("portable caller catalog is absent"))?;
        let binding = native::interface_call(&native::call_spelling(&path.path), catalog)?;
        let selected = native::resolved_calls(&program.name, package, row, &catalogs)?;
        let mut calls = selected.iter();
        let chosen = calls.next().ok_or_else(|| validation("missing exact portable call edge"))?;
        if calls.next().is_some() || chosen.binding.as_ref().is_none_or(|edge| edge.interface != binding.pin)
            || chosen.required_contract_hash != binding.pin.required_contract_hash
        {
            return Err(validation("qualified call disagrees with its exact binding pin"));
        }
        if binding.associated {
            return Ok(None);
        }
        let functions = &package.tables["functions"];
        let selected = functions.get(&chosen.callee_impl_hash)
            .ok_or_else(|| validation("missing portable callee implementation"))?;
        // Positively classify the selected implementation as scalar before
        // intercepting the call. An I32 result alone also permits ADR-044.
        let Some((body, _)) = scalar_source::proof_body(package, selected).ok() else {
            return Ok(None);
        };
        if !body.is_array()
            || package.function_signature(selected).ok().and_then(|selected| selected.into_scalar().ok())
                .is_none_or(|selected| selected.typed != *signature)
        {
            return Ok(None);
        }
        if llmlang_spg::BUILD_TARGETS.iter().all(|&target| binding.select(target, functions)
            .is_ok_and(|(_, implementation)| implementation == chosen.callee_impl_hash))
        {
            return Ok(None);
        }

        let pin = &binding.pin;
        let required_hash = json!(pin.required_contract_hash);
        let public_rules = bounded_scalar_rules(provider, &required_hash, argument.is_some())
            .ok_or_else(|| ServerError::new("UnsupportedProfile",
                "portable integer call requires a scalar result guarantee and at most one input precondition"))?;
        let compile_contract = |rules: &[&Value]| {
            super::contract_frontend::compile(&super::scalar_backend::clauses(rules, &parameters, result)?)
        };
        let public = compile_contract(&public_rules)?;
        let goal = compile_contract(&goal_rules)?;
        let manifest = json!(program.manifest);
        let (caller, contracts, prepared) =
            boogie_lower::prepare_portable_call(implementation, &manifest, pin, argument, &public, &goal, &self.boogie_queries)?;
        let caller_input = prepared["proof_inputs"]["portable_caller"].clone();
        let prepared = boogie_verify::Prepared::new(prepared, &manifest)?;
        let mut request = json!({"package": {"manifest": manifest}});
        if self.active_policies.selected(program).is_none() {
            request["proof_cache"] = json!({"directory": self.cache_root.join("portable-caller-cache"),
                            "server_digest": verification_runs::server_digest()?});
        }
        // A portable verdict binds the selection on every supported target.
        // Close those premises before consulting the caller's journal.
        let selected = self.active_policies.selected(program);
        let prior = matches!(selected, Some(crate::verification_policy::Policy::Trust
            | crate::verification_policy::Policy::CertificateTrust))
            .then(|| self.verify_portable_scalar_providers(snapshot, pin, signature));
        let trusted = if let Some(Ok(admission)) = &prior {
            let input = hash(&("llmlang-portable-caller-proof-input/v1", &caller_input))?;
            verification_runs::History::selected(self, program, &self.dependency_packages(program)?)?
                .portable(implementation, &input, &admission.context_hash)
                .map(boogie_verify::Journal::Portable)
        } else { None };
        let caller_report = boogie_verify::verify(
            &request, &caller, &contracts, &std::sync::OnceLock::from(prepared), &self.boogie_queries, trusted,
        )?;
        let admission = if caller_report["status"] == "VERIFIED" {
            prior.unwrap_or_else(|| self.verify_portable_scalar_providers(snapshot, pin, signature))
        } else {
            Err(ServerError::new("VerificationFailed", "conditional portable caller did not verify"))
        };
        Ok(Some(PortableAttempt {
            caller_snapshot: snapshot_id(program)?,
            caller_implementation: implementation.to_string(),
            caller_input,
            caller_report,
            admission,
        }))
    }
}

impl PortableAttempt {
    pub(super) fn close(self, program: &super::Program) -> Result<(String, String, String, Value)> {
        let admitted = self.admission?;
        if self.caller_snapshot != snapshot_id(program)? {
            return Err(validation("portable caller revision changed before proof recording"));
        }
        let mut report = self.caller_report;
        report["scalar_status"] = report["status"].clone();
        let proof = report["checks"].as_array().and_then(|checks| match checks.as_slice() {
            [proof] => Some(proof),
            _ => None,
        });
        if self.caller_input.is_null() || report["status"] != "VERIFIED" || !proof.is_some_and(|proof| {
            proof["impl_hash"] == self.caller_implementation
                && verification_runs::scalar_status(&report, proof, "body") == "VERIFIED"
                && verification_runs::scalar_status(&report, proof, "refinement") == "VERIFIED"
        }) {
            return Err(ServerError::new("VerificationFailed", "portable caller proof is incomplete"));
        }
        let input = hash(&("llmlang-portable-caller-proof-input/v1", &self.caller_input))?;
        Ok((self.caller_implementation, input, admitted.context_hash, report))
    }
}

fn bounded_scalar_rules<'a>(program: &'a super::Program, hash: &Value, can_require: bool) -> Option<Vec<&'a Value>> {
    let rules = program.tables["contract_rules"].values()
        .filter(|rule| rule["contract_hash"] == *hash)
        .collect::<Vec<_>>();
    let mut ensures = false;
    let mut requires = false;
    for rule in &rules {
        if !rule["error_label"].is_null() || !rule["check_boundary"].is_null() {
            return None;
        }
        match rule["kind"].as_str() {
            Some("ensures") if !ensures => ensures = true,
            Some("requires") if can_require && !requires => requires = true,
            _ => return None,
        }
    }
    ensures.then_some(rules)
}

#[cfg(test)]
fn result_rules(require: Option<&str>, guarantee: &str) -> Vec<Value> {
    require.into_iter().map(|predicate| json!({"kind": "requires", "predicate": predicate}))
        .chain(std::iter::once(json!({"kind": "ensures", "predicate": guarantee}))).collect()
}

#[cfg(test)]
fn author_qualified_fixture(server: &mut Server, version: &str, forward: bool, negative: bool) -> Value {
    let name = if negative { "portable_negative_fixture" } else { "portable_caller_fixture" };
    let (signature, body, rules) = if forward {
        ("(value: I32) -> I32", "{ portable_provider_fixture::read(value) }",
            result_rules(Some(if negative { "value >= 0" } else { "value > 0" }), "result >= value"))
    } else {
        ("() -> I32", "{ portable_provider_fixture::read() }",
            result_rules(None, if negative { "result == 37" } else { "result >= 0" }))
    };
    let workspace = server.call("create_package", json!({
        "name": name,
        "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
    })).unwrap();
    let edited = server.call("apply_change_set", json!({
        "workspace_id": workspace["workspace_id"], "expected_revision": 0,
        "idempotency_key": "portable-caller-fixture",
        "operations": [
            {"op": "set_version", "version": version, "expected_version": null},
            {"op": "pin_dependency", "name": "portable_provider_fixture", "version": version,
             "expected_version": null},
            {"op": "put_contract", "id": "goal", "rules": rules},
            {"op": "put_function", "id": "caller", "signature": signature,
             "canonical_body": body, "provided_contract": {"local": "goal"}},
            {"op": "put_interface", "id": "caller_api", "name": "run", "public_contract": {"local": "goal"}},
            {"op": "bind", "interface": {"local": "caller_api"}, "implementation": {"local": "caller"},
             "expected_implementation": null},
        ],
    })).unwrap();
    json!({"workspace_id": edited["workspace_id"], "expected_revision": edited["revision"]})
}

#[test]
#[ignore = "requires the pinned Boogie and Z3 toolchain"]
fn portable_caller_admission_rechecks_changed_provider_on_caller_cache_hit() {
    check_portable_provider_variants(false);
}

#[test]
#[ignore = "requires the pinned Boogie and Z3 toolchain"]
fn forwarded_i32_requires_public_precondition_and_rechecks_changed_provider() {
    check_portable_provider_variants(true);
}

#[cfg(test)]
fn check_portable_provider_variants(forward: bool) {
    use super::tests::private_state_directory;
    use serde_json::json;

    let authored = private_state_directory();
    let mut author = Server::open(authored.path()).unwrap();
    let imported = private_state_directory();
    let mut consumer = Server::open(imported.path()).unwrap();
    let mut recorded_obligations = BTreeSet::new();
    for (version, darwin_result) in [("1", 81), ("2", 91), ("3", -1)] {
        let (signature, require, guarantee, default_body, default_post) = if forward {
            ("(value: I32) -> I32", Some("value > 0"), "result >= value", "{ return value; }", "result == value")
        } else {
            ("() -> I32", None, "result >= 0", "{ return 37i32; }", "result == 37")
        };
        let darwin_body = if forward && darwin_result >= 0 {
            format!("{{ if value < {darwin_result}i32 {{ return {darwin_result}i32; }} return value; }}")
        } else {
            format!("{{ return {darwin_result}i32; }}")
        };
        let darwin_post = if forward {
            guarantee.to_owned()
        } else {
            format!("result == {}", if darwin_result < 0 { 81 } else { darwin_result })
        };
        let workspace = author.call("create_package", json!({
            "name": "portable_provider_fixture",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
        })).unwrap();
        let edited = author.call("apply_change_set", json!({
            "workspace_id": workspace["workspace_id"], "expected_revision": 0,
            "idempotency_key": "portable-provider-fixture",
            "operations": [
                {"op": "set_version", "version": version, "expected_version": null},
                {"op": "put_contract", "id": "public", "rules": result_rules(require, guarantee)},
                {"op": "put_contract", "id": "default_contract", "rules": result_rules(require, default_post)},
                {"op": "put_contract", "id": "darwin_contract", "rules": result_rules(require, &darwin_post)},
                {"op": "put_function", "id": "default", "signature": signature,
                 "canonical_body": default_body, "provided_contract": {"local": "default_contract"}},
                {"op": "put_function", "id": "darwin", "signature": signature, "arch": "aarch64", "os": "macos",
                 "canonical_body": darwin_body, "provided_contract": {"local": "darwin_contract"}},
                {"op": "put_interface", "id": "read_api", "name": "read", "public_contract": {"local": "public"}},
                {"op": "bind", "interface": {"local": "read_api"}, "implementation": {"local": "default"},
                 "expected_implementation": null},
                {"op": "bind", "interface": {"local": "read_api"}, "implementation": {"local": "darwin"},
                 "expected_implementation": null, "arch": "aarch64", "os": "macos"},
            ],
        })).unwrap();
        let revision = json!({"workspace_id": edited["workspace_id"], "expected_revision": edited["revision"]});
        let darwin = edited["identities"]["darwin"].as_str().unwrap();
        let workspace_id = edited["workspace_id"].as_str().unwrap();
        if darwin_result >= 0 {
            let published = author.call("commit_workspace", revision).unwrap();
            let loaded = consumer.call("import_package", json!({"path": published["package_path"]})).unwrap();
            assert_eq!(loaded["verification_status"], "unchecked");
            let caller = author_qualified_fixture(&mut consumer, version, forward, false);
            let caller_revision = serde_json::from_value(caller.clone()).unwrap();
            let checked = consumer.call("verify_workspace", caller.clone()).unwrap();
            assert_eq!(checked["report"]["report"]["status"], "VERIFIED", "{checked}");
            if version == "2" {
                assert_eq!(checked["report"]["report"]["reused_checks"], 1, "{checked}");
            }

            let program = &consumer.checked_workspace(&caller_revision).unwrap().program;
            recorded_obligations = assert_portable_runs(program, &checked, &recorded_obligations);
            let published = consumer.call("commit_workspace", caller).unwrap();
            let snapshot = published["snapshot_id"].as_str().unwrap();
            let program = &consumer.state.snapshots[snapshot];
            assert_eq!(program.tables["verification_runs"].len(), 4);
            assert!(std::path::Path::new(published["package_path"].as_str().unwrap()).is_dir());

            if version == "1" {
                let trusted = consumer.call("open_workspace", json!({
                    "snapshot_id":snapshot, "verification_policy":"trust",
                })).unwrap();
                let replay = consumer.call("verify_workspace", json!({
                    "workspace_id":trusted["workspace_id"], "expected_revision":0,
                })).unwrap();
                assert_eq!(replay["cache_stats"]["boogie_batches_started"], 0, "{replay}");
                assert_eq!(replay["report"]["report"]["checks"][0]["trusted_runs"].as_array().unwrap().len(), 2);
                assert!(replay["run_ids"].as_array().unwrap().iter().all(|id|
                    consumer.state.snapshots[snapshot].tables["verification_runs"].contains_key(id.as_str().unwrap())));
                let caller = author_qualified_fixture(&mut consumer, version, forward, true);
                assert_portable_refusal(&mut consumer, &caller, "conditional portable caller did not verify", false, forward);
            }
        } else {
            // Preserve the authored candidate before commit records its failed proof.
            let program = author.workspace(workspace_id).unwrap().program.clone();
            let failure = author.call("commit_workspace", revision).unwrap_err();
            assert_eq!(failure.code, "VerificationFailed");
            // Use the structural registration path for the unchecked candidate.
            assert!(program.tables["verification_runs"].is_empty());
            let snapshot = snapshot_id(&program).unwrap();
            let loaded = consumer.import_snapshot(program, snapshot).unwrap();
            assert_eq!(loaded["verification_status"], "unchecked");
            let caller = author_qualified_fixture(&mut consumer, version, forward, false);
            assert_portable_refusal(&mut consumer, &caller, darwin, true, false);
        }
    }
}

#[cfg(test)]
fn assert_portable_refusal(
    server: &mut Server, caller: &Value, reason: &str, cached: bool, weak_precondition: bool,
) {
    let revision = serde_json::from_value(caller.clone()).unwrap();
    let program = &server.checked_workspace(&revision).unwrap().program;
    let before = program.tables.clone();
    let path = server.package_path(program).unwrap();
    assert!(!path.exists());
    for method in ["verify_workspace", "commit_workspace"] {
        let refusal = server.call(method, caller.clone()).unwrap_err();
        assert_eq!(refusal.code, "VerificationFailed", "{refusal}");
        assert!(refusal.message.contains(reason), "{refusal}");
        let verification = refusal.verification.unwrap();
        assert!(verification.get("run_ids").is_none());
        assert_eq!(verification["report"]["ok"], false);
        assert_eq!(verification["report"]["report"]["status"], "REJECTED");
        if cached {
            assert_eq!(verification["report"]["report"]["conditional_status"], "VERIFIED");
            assert_eq!(verification["report"]["report"]["reused_checks"], 1);
        }
        if weak_precondition {
            let report = &verification["report"]["report"];
            assert_eq!(report["conditional_status"], "REJECTED", "{report}");
            let witnesses = report["checks"][0]["body_counterexamples"].as_array().unwrap();
            assert!(witnesses.iter().any(|witness| {
                witness["kind"] == "callee-precondition"
                    && witness["status"] == "confirmed-contract"
                    && witness["invalid_call"]["arguments"] == json!({"value": 0})
                    && witness.get("observed_outcome").is_none()
            }), "{report}");
        }
        assert_eq!(server.checked_workspace(&revision).unwrap().program.tables, before);
        assert!(!path.exists());
    }
}

#[cfg(test)]
fn assert_portable_runs(
    program: &super::Program, verification: &Value, previous_obligations: &BTreeSet<String>,
) -> BTreeSet<String> {
    let ids = verification["run_ids"].as_array().unwrap();
    assert_eq!(ids.len(), 2);
    let mut kinds = BTreeSet::new();
    let mut obligations = BTreeSet::new();
    for id in ids {
        let run = &program.tables["verification_runs"][id.as_str().unwrap()];
        assert_eq!(run["status"], "VERIFIED");
        let obligation = run["obligation_hash"].as_str().unwrap();
        obligations.insert(obligation.to_owned());
        kinds.insert(program.tables["verification_obligations"][obligation]["kind"].as_str().unwrap());
    }
    assert_eq!(kinds, BTreeSet::from(["body_conformance", "public_refinement"]));
    assert!(obligations.is_disjoint(previous_obligations));
    obligations
}
