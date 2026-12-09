//! Exercise independent admission without enabling conditional caller proofs.

use super::{native, obligations, scalar_source, snapshot_id, validation, verification_runs, Result, Server, ServerError};
use serde_json::Value;
use std::collections::BTreeSet;

impl Server {
    fn verify_portable_scalar_providers(
        &self, snapshot: &str, pin: &native::InterfacePin,
    ) -> Result<BTreeSet<String>> {
        let program = self.state.snapshots.get(snapshot)
            .ok_or_else(|| validation("portable provider snapshot is not registered"))?;
        if snapshot_id(program)? != snapshot {
            return Err(validation("portable provider snapshot identity mismatch"));
        }
        let catalog = Self::native_catalog(program)?;
        let binding = catalog.get(&pin.name).filter(|binding| &binding.pin == pin && !binding.associated)
            .ok_or_else(|| validation("portable provider interface pin mismatch"))?;
        let functions = &program.tables["functions"];
        let roots = llmlang_spg::BUILD_TARGETS.iter()
            .map(|&target| binding.select(target, functions).map(|(_, implementation)| implementation))
            .collect::<Result<BTreeSet<_>>>()?;
        let package = self.validate(program)?;
        let mut common_signature = None;
        for &implementation in &roots {
            let row = &functions[implementation];
            let signature = package.function_signature(row).map_err(validation)?
                .into_scalar().map_err(validation)?.typed;
            if common_signature.get_or_insert(signature.clone()) != &signature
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
        Ok(roots.into_iter().map(str::to_owned).collect())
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
struct PortableAttempt {
    caller_input: Value,
    caller_report: Value,
    admission: Result<BTreeSet<String>>,
}

impl Server {
    fn verify_portable_fixture(
        &self, snapshot: &str, pin: &native::InterfacePin, caller_ensures: &str,
    ) -> Result<PortableAttempt> {
        use serde_json::json;
        use super::{boogie_lower, boogie_verify, contract_frontend};

        let program = self.state.snapshots.get(snapshot)
            .ok_or_else(|| validation("portable provider snapshot is not registered"))?;
        let rules = program.tables["contract_rules"].values()
            .filter(|rule| rule["contract_hash"] == pin.required_contract_hash)
            .collect::<Vec<_>>();
        let [rule] = rules.as_slice() else {
            return Err(validation("portable fixture requires one public guarantees rule"));
        };
        if rule["kind"] != "ensures" || !rule["error_label"].is_null() || !rule["check_boundary"].is_null() {
            return Err(validation("portable fixture requires a scalar result guarantee"));
        }
        let compile = |predicate: &str| contract_frontend::compile(&json!({
            "parameters": [], "returns": "I32", "requires": [],
            "ensures": [predicate], "errors": {},
        }));
        let public = compile(rule["predicate"].as_str().ok_or_else(|| validation("missing public guarantee"))?)?;
        let goal = compile(caller_ensures)?;
        let manifest = json!(program.manifest);
        let (caller, contracts, prepared) =
            boogie_lower::prepare_portable_fixture(&manifest, pin, &public, &goal, &self.boogie_queries)?;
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
        Ok(PortableAttempt { caller_input, caller_report, admission })
    }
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
    let mut admitted = BTreeSet::new();
    let mut original_input = Value::Null;
    for (version, darwin_body) in [("1", "{ return 81i32; }"), ("2", "{ return -1i32; }")] {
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
                {"op": "put_contract", "id": "darwin_contract", "rules": [{"kind": "ensures", "predicate": "result == 81"}]},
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
        let catalog_name = "portable_provider_fixture.read";
        let workspace_id = edited["workspace_id"].as_str().unwrap();
        if version == "1" {
            let published = author.call("commit_workspace", revision).unwrap();
            let loaded = consumer.call("import_package", json!({"path": published["package_path"]})).unwrap();
            assert_eq!(loaded["verification_status"], "unchecked");
            let snapshot = loaded["snapshot_id"].as_str().unwrap();
            let pin = Server::native_catalog(&consumer.state.snapshots[snapshot]).unwrap()
                [catalog_name].pin.clone();
            let attempt = consumer.verify_portable_fixture(snapshot, &pin, "result >= 0").unwrap();
            assert_eq!(attempt.caller_report["status"], "VERIFIED", "{}", attempt.caller_report);
            assert!(attempt.caller_report.get("reused_obligations").is_none());
            assert!(!attempt.caller_input.is_null());
            original_input = attempt.caller_input;
            admitted = attempt.admission.unwrap();
            assert_eq!(admitted, BTreeSet::from([
                edited["identities"]["default"].as_str().unwrap().to_owned(), darwin.to_owned(),
            ]));
            let literal = consumer.verify_portable_fixture(snapshot, &pin, "result == 37").unwrap();
            assert!(matches!(literal.caller_report["status"].as_str(), Some("REJECTED" | "UNKNOWN")),
                    "{}", literal.caller_report);
            let refusal = literal.admission.unwrap_err();
            assert_eq!(refusal.message, "conditional portable caller did not verify");
        } else {
            assert!(!admitted.contains(darwin));
            // Preserve the authored candidate before commit records its failed proof.
            let program = author.workspace(workspace_id).unwrap().program.clone();
            let failure = author.call("commit_workspace", revision).unwrap_err();
            assert_eq!(failure.code, "VerificationFailed");
            // Use the structural registration path for the unchecked candidate.
            assert!(program.tables["verification_runs"].is_empty());
            let snapshot = snapshot_id(&program).unwrap();
            let pin = Server::native_catalog(&program).unwrap()[catalog_name].pin.clone();
            let loaded = consumer.import_snapshot(program, snapshot.clone()).unwrap();
            assert_eq!(loaded["verification_status"], "unchecked");
            let attempt = consumer.verify_portable_fixture(&snapshot, &pin, "result >= 0").unwrap();
            assert_eq!(attempt.caller_input, original_input);
            assert_eq!(attempt.caller_report["status"], "VERIFIED", "{}", attempt.caller_report);
            assert_eq!(attempt.caller_report["reused_checks"], 1, "{}", attempt.caller_report);
            let failure = attempt.admission.unwrap_err();
            assert_eq!(failure.code, "VerificationFailed");
            assert!(failure.message.contains(darwin), "{failure}");
        }
    }
}
