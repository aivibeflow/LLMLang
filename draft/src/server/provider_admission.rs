//! Exercise independent admission without enabling conditional caller proofs.

use super::{hash, native, obligations, scalar_source, snapshot_id, validation, verification_runs, Result, RevisionInput, Server, ServerError};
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
        &self, snapshot: &str, pin: &native::InterfacePin,
    ) -> Result<ProviderAdmission> {
        let program = self.state.snapshots.get(snapshot)
            .ok_or_else(|| validation("portable provider snapshot is not registered"))?;
        if snapshot_id(program)? != snapshot {
            return Err(validation("portable provider snapshot identity mismatch"));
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
        let signature = json!({"params": [], "result": "i32"});
        for &implementation in &roots {
            let row = &functions[implementation];
            if package.function_signature(row).map_err(validation)?
                .into_scalar().map_err(validation)?.typed != signature
                || !scalar_source::supported_signature(&package, row)
            {
                return Err(unsupported_provider(implementation));
            }
            let (body, platform_premises) = scalar_source::proof_body(&package, row)?;
            let mut calls = BTreeSet::new();
            obligations::collect_pins(&body, &mut calls);
            // The existing backend takes proof roots, not an arbitrary target.
            // A leaf scalar body can be rechecked without selecting a target.
            if !calls.is_empty() || !platform_premises.is_empty() {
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
            "llmlang-portable-provider-admission/v1", snapshot, pin, &signature, &selections,
        ))?;
        Ok(ProviderAdmission { context_hash })
    }
}

fn unsupported_provider(implementation: &str) -> ServerError {
    ServerError::new("UnsupportedProfile",
        format!("portable provider {implementation} requires a matching leaf scalar signature and no platform premises"),
    )
}

fn verified_exact_provider(report: &Value, implementation: &str, provided: &Value, required: &str) -> bool {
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

// The fixture evaluates a conditional caller query and closes it using the
// current providers. The conditional cache is independent of provider checks.
pub(super) struct PortableAttempt {
    caller_snapshot: String,
    caller_implementation: String,
    caller_input: Value,
    caller_report: Value,
    admission: Result<ProviderAdmission>,
}

impl Server {
    fn verify_portable_fixture(&self, revision: &RevisionInput) -> Result<PortableAttempt> {
        use serde_json::json;
        use super::{boogie_lower, boogie_verify};

        // Same revision and package validation used by verify_revision before
        // dispatching the production backend. The fixture stops at one root.
        let program = &self.checked_workspace(revision)?.program;
        let package = self.validate(program)?;
        let functions: Vec<_> = program.tables["functions"].iter().collect();
        let [(implementation, row)] = functions.as_slice() else {
            return Err(validation("portable fixture requires one caller"));
        };
        let binding_rows: Vec<_> = program.tables["bindings"].values().collect();
        let [entry] = binding_rows.as_slice() else {
            return Err(validation("portable fixture requires one caller binding"));
        };
        let interface = &program.tables["interfaces"][entry["interface_hash"].as_str()
            .ok_or_else(|| validation("missing caller interface pin"))?];
        let provided = &row["provided_contract_hash"];
        let signature = package.function_signature(row).map_err(validation)?.into_scalar()
            .map_err(validation)?.typed;
        if revision.run_process_cases || program.selection.entry_point.is_some()
            || entry["impl_hash"] != implementation.as_str()
            || interface["public_contract_hash"] != *provided
            || signature != json!({"params": [], "result": "i32"})
            || llmlang_spg::target_scope(row).map_err(validation)? != ("", "")
        {
            return Err(validation("portable fixture requires one unscoped I32 caller and matching public contract"));
        }

        let body: syn::Block = syn::parse_str(row["canonical_body"].as_str()
            .ok_or_else(|| validation("missing portable caller body"))?).map_err(validation)?;
        let [syn::Stmt::Expr(syn::Expr::Call(call), None)] = body.stmts.as_slice() else {
            return Err(validation("portable fixture requires a qualified tail call"));
        };
        let syn::Expr::Path(path) = call.func.as_ref() else {
            return Err(validation("portable fixture requires a qualified tail call"));
        };
        if !call.attrs.is_empty() || !call.args.is_empty() || !path.attrs.is_empty() || path.qself.is_some()
            || path.path.leading_colon.is_some() || path.path.segments.len() != 2
            || path.path.segments.iter().any(|segment| !segment.arguments.is_empty())
        {
            return Err(validation("portable fixture requires a parameterless qualified tail call"));
        }

        let namespace = path.path.segments[0].ident.to_string();
        let version = program.manifest.dependencies.get(&namespace)
            .ok_or_else(|| validation("portable fixture requires a pinned dependency"))?;
        let (snapshot, provider) = self.dependency(&namespace, version)?;
        let catalogs = self.native_catalogs(program)?;
        let catalog = catalogs.interfaces.get(implementation.as_str())
            .ok_or_else(|| validation("portable caller catalog is absent"))?;
        let binding = native::interface_call(&native::call_spelling(&path.path), catalog)?;
        let selected = native::resolved_calls(&program.name, &package, row, &catalogs)?;
        let mut calls = selected.iter();
        let chosen = calls.next().ok_or_else(|| validation("missing exact portable call edge"))?;
        if calls.next().is_some() || chosen.binding.as_ref().is_none_or(|edge| edge.interface != binding.pin)
            || chosen.required_contract_hash != binding.pin.required_contract_hash
        {
            return Err(validation("qualified call disagrees with its exact binding pin"));
        }
        let pin = &binding.pin;
        let public = fixture_contract(provider, &json!(pin.required_contract_hash))?;
        let goal = fixture_contract(program, provided)?;
        let manifest = json!(program.manifest);
        let (caller, contracts, prepared) =
            boogie_lower::prepare_portable_fixture(implementation, &manifest, pin, &public, &goal, &self.boogie_queries)?;
        let caller_input = prepared["proof_inputs"]["portable_test_caller"].clone();
        let request = json!({
            "package": {"manifest": manifest},
            "proof_cache": {"directory": self.root.join("portable-fixture-caller-cache"),
                            "server_digest": verification_runs::server_digest()?},
        });
        let caller_report = boogie_verify::verify(
            &request, &caller, &contracts, &std::sync::OnceLock::from(prepared), &self.boogie_queries,
        )?;
        let admission = if caller_report["status"] == "VERIFIED" {
            self.verify_portable_scalar_providers(snapshot, pin)
        } else {
            Err(ServerError::new("VerificationFailed", "conditional portable caller did not verify"))
        };
        Ok(PortableAttempt {
            caller_snapshot: snapshot_id(program)?,
            caller_implementation: implementation.to_string(),
            caller_input,
            caller_report,
            admission,
        })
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

fn fixture_contract(program: &super::Program, hash: &Value) -> Result<super::contract_frontend::Contract> {
    use serde_json::json;
    let rules = program.tables["contract_rules"].values()
        .filter(|rule| rule["contract_hash"] == *hash)
        .collect::<Vec<_>>();
    let [rule] = rules.as_slice() else {
        return Err(validation("portable fixture requires one scalar result guarantee"));
    };
    if rule["kind"] != "ensures" || !rule["error_label"].is_null() || !rule["check_boundary"].is_null() {
        return Err(validation("portable fixture requires a scalar result guarantee"));
    }
    super::contract_frontend::compile(&json!({
        "parameters": [], "returns": "I32", "requires": [],
        "ensures": [rule["predicate"]], "errors": {},
    }))
}

fn author_qualified_fixture(server: &mut Server, version: &str, guarantee: &str) -> Value {
    use serde_json::json;
    let workspace = server.call("create_package", json!({
        "name": "portable_caller_fixture",
        "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
    })).unwrap();
    let edited = server.call("apply_change_set", json!({
        "workspace_id": workspace["workspace_id"], "expected_revision": 0,
        "idempotency_key": "portable-caller-fixture",
        "operations": [
            {"op": "set_version", "version": version, "expected_version": null},
            {"op": "pin_dependency", "name": "portable_provider_fixture", "version": version,
             "expected_version": null},
            {"op": "put_contract", "id": "goal", "rules": [{"kind": "ensures", "predicate": guarantee}]},
            {"op": "put_function", "id": "caller", "signature": "() -> I32",
             "canonical_body": "{ portable_provider_fixture::read() }", "provided_contract": {"local": "goal"}},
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
    use super::tests::private_state_directory;
    use serde_json::json;

    let authored = private_state_directory();
    let mut author = Server::open(authored.path()).unwrap();
    let imported = private_state_directory();
    let mut consumer = Server::open(imported.path()).unwrap();
    let mut first_context = None;
    let mut recorded_obligations = BTreeSet::new();
    let mut original_input = Value::Null;
    for (version, darwin_result) in [("1", 81), ("2", 91), ("3", -1)] {
        let darwin_body = format!("{{ return {darwin_result}i32; }}");
        let darwin_contract = format!("result == {}", if darwin_result < 0 { 81 } else { darwin_result });
        let workspace = author.call("create_package", json!({
            "name": "portable_provider_fixture",
            "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
        })).unwrap();
        let edited = author.call("apply_change_set", json!({
            "workspace_id": workspace["workspace_id"], "expected_revision": 0,
            "idempotency_key": "portable-provider-fixture",
            "operations": [
                {"op": "set_version", "version": version, "expected_version": null},
                {"op": "put_contract", "id": "public", "rules": [{"kind": "ensures", "predicate": "result >= 0"}]},
                {"op": "put_contract", "id": "default_contract", "rules": [{"kind": "ensures", "predicate": "result == 37"}]},
                {"op": "put_contract", "id": "darwin_contract", "rules": [{"kind": "ensures", "predicate": darwin_contract}]},
                {"op": "put_function", "id": "default", "signature": "() -> I32",
                 "canonical_body": "{ return 37i32; }", "provided_contract": {"local": "default_contract"}},
                {"op": "put_function", "id": "darwin", "signature": "() -> I32", "arch": "aarch64", "os": "macos",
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
            let caller = author_qualified_fixture(&mut consumer, version, "result >= 0");
            let caller_revision = serde_json::from_value(caller.clone()).unwrap();
            if version == "2" {
                let attempt = consumer.verify_portable_fixture(&caller_revision).unwrap();
                assert_eq!(attempt.caller_input, original_input);
                assert_eq!(attempt.caller_report["status"], "VERIFIED", "{}", attempt.caller_report);
                assert_eq!(attempt.caller_report["reused_checks"], 1, "{}", attempt.caller_report);
                assert_ne!(Some(attempt.admission.as_ref().unwrap().context_hash.clone()), first_context);
                let mut program = consumer.checked_workspace(&caller_revision).unwrap().program.clone();
                let verification = verification_runs::record_portable(&consumer, &mut program, attempt).unwrap();
                assert_portable_runs(&program, &verification, &recorded_obligations);
                continue;
            }
            // Both production dispatches still use verify_revision and refuse
            // this shape. The conditional backend is exercised only below.
            for method in ["verify_workspace", "commit_workspace"] {
                let refusal = consumer.call(method, caller.clone()).unwrap_err();
                assert_eq!(refusal.code, "UnsupportedProfile", "{refusal}");
                assert!(refusal.message.contains("same implementation on every supported target"), "{refusal}");
            }
            let attempt = consumer.verify_portable_fixture(&caller_revision).unwrap();
            assert_eq!(attempt.caller_report["status"], "VERIFIED", "{}", attempt.caller_report);
            assert!(attempt.caller_report.get("reused_obligations").is_none());
            assert!(!attempt.caller_input.is_null());
            original_input = attempt.caller_input.clone();
            let context_hash = attempt.admission.as_ref().unwrap().context_hash.clone();
            let mut program = consumer.checked_workspace(&caller_revision).unwrap().program.clone();
            let verification = verification_runs::record_portable(&consumer, &mut program, attempt).unwrap();
            recorded_obligations = assert_portable_runs(&program, &verification, &BTreeSet::new());
            let repeated = consumer.verify_portable_fixture(&caller_revision).unwrap();
            assert_eq!(repeated.admission.as_ref().unwrap().context_hash, context_hash);
            first_context = Some(context_hash);
            let caller = author_qualified_fixture(&mut consumer, version, "result == 37");
            let caller_revision = serde_json::from_value(caller).unwrap();
            let literal = consumer.verify_portable_fixture(&caller_revision).unwrap();
            assert!(matches!(literal.caller_report["status"].as_str(), Some("REJECTED" | "UNKNOWN")),
                    "{}", literal.caller_report);
            let mut program = consumer.checked_workspace(&caller_revision).unwrap().program.clone();
            let before = program.tables.clone();
            let stale = verification_runs::record_portable(&consumer, &mut program, repeated).unwrap_err();
            assert_eq!(stale.message, "portable caller revision changed before proof recording");
            assert_eq!(program.tables, before);
            let refusal = verification_runs::record_portable(&consumer, &mut program, literal).unwrap_err();
            assert_eq!(refusal.message, "conditional portable caller did not verify");
            assert_eq!(program.tables, before);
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
            let caller = author_qualified_fixture(&mut consumer, version, "result >= 0");
            let caller_revision = serde_json::from_value(caller).unwrap();
            let attempt = consumer.verify_portable_fixture(&caller_revision).unwrap();
            assert_eq!(attempt.caller_input, original_input);
            assert_eq!(attempt.caller_report["status"], "VERIFIED", "{}", attempt.caller_report);
            assert_eq!(attempt.caller_report["reused_checks"], 1, "{}", attempt.caller_report);
            let mut program = consumer.checked_workspace(&caller_revision).unwrap().program.clone();
            let before = program.tables.clone();
            let failure = verification_runs::record_portable(&consumer, &mut program, attempt).unwrap_err();
            assert_eq!(program.tables, before);
            assert_eq!(failure.code, "VerificationFailed");
            assert!(failure.message.contains(darwin), "{failure}");
        }
    }
}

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
