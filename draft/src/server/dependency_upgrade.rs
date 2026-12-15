//! ADR-073 dependency admission for unified workspaces and replacements.
//!
//! Resolve the whole candidate on every verification. This deliberately
//! over-approximates a pin diff: a transitive replacement can leave every
//! direct VersionHash and every caller ImplHash unchanged. Providers must
//! close their own proofs. An implementation proof cannot substitute for
//! the universal relationship between two public contracts.

use super::*;
use llmlang_spg::canonical_ast::PackageCall;
use llmlang_spg::unified_imports::{from_rows, ImportType};

/// Visit occurrences, not just distinct pins. The canonical-body JSON pointer
/// remains deterministic when two call sites have identical requirements.
pub(super) fn sites(node: &Value, path: &str, result: &mut Vec<(String, PackageCall)>) -> Result<()> {
    match node {
        Value::Object(fields) => {
            if node["kind"] == "syscall_adapter" {
                for (suffix, call) in unified_source::adapter_calls(node)? {
                    result.push((format!("{path}{suffix}"), call));
                }
                return Ok(());
            }
            if node["kind"] == "package_call" {
                let call: PackageCall =
                    serde_json::from_value(node["reference"].clone()).map_err(validation)?;
                call.validate().map_err(validation)?;
                result.push((path.to_owned(), call));
            }
            for (field, child) in fields {
                sites(child, &format!("{path}/{field}"), result)?;
            }
        }
        Value::Array(children) => {
            for (index, child) in children.iter().enumerate() {
                sites(child, &format!("{path}/{index}"), result)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn scalar_contract(tables: &Tables, pin: &str, signature: &Value) -> Result<Value> {
    let contract = tables["contracts"]
        .get(pin)
        .ok_or_else(|| validation(format!("missing function contract {pin}")))?;
    let rules: Vec<_> = tables["contract_rules"]
        .values()
        .filter(|rule| rule["contract_hash"] == pin)
        .collect();
    // Never use a scalar VC to discharge obligations the scalar compiler
    // drops, such as a conversion-mode declaration or a process test.
    if contract["contract_kind"] != "function"
        || !contract["state_signature"].is_null()
        || rules.iter().any(|rule| {
            !matches!(
                rule["kind"].as_str(),
                Some("requires" | "ensures" | "error_declaration" | "error_guard")
            )
        })
    {
        return Err(ServerError::new(
            "UnsupportedProfile",
            format!("dependency proof has unsupported contract properties on {pin}"),
        ));
    }
    let (params, result) = scalar_backend::signature(signature)?;
    let clauses = scalar_backend::clauses(&rules, &params, result)?;
    Ok(contract_frontend::compile(&clauses)?.ir)
}

/// Build abstract declarations for modular caller proofs. The caller
/// can assume only its retained contract, never a concrete provider body
/// or a stronger guarantee introduced by an upgrade.
pub(super) fn declare_calls(
    package: &Package,
    body: &Value,
    declarations: &mut Rows,
) -> Result<()> {
    let mut calls = BTreeSet::new();
    obligations::collect_package_calls(body, &mut calls)?;
    for call in calls {
        let interface = package.tables["interfaces"]
            .get(&call.required_interface_hash)
            .ok_or_else(|| validation("unresolved required interface"))?;
        if interface["function_signature_hash"] != call.function_signature_hash
            || interface["public_contract_hash"] != call.required_contract_hash
            || interface["name"] != call.qualified_interface
        {
            return Err(validation(
                "package call differs from its retained interface",
            ));
        }
        let signature = package
            .function_signature(interface)
            .map_err(validation)?
            .into_scalar()
            .map_err(validation)?
            .typed;
        let ir = scalar_contract(&package.tables, &call.required_contract_hash, &signature)?;
        let declaration = boogie_lower::public_declaration(
            &json!(package.manifest),
            &call.required_interface_hash,
            &call.required_contract_hash,
            &signature,
            &ir,
        )?;
        declarations.insert(call.required_interface_hash, declaration);
    }
    Ok(())
}

fn prove_provider(
    server: &Server,
    provider: &Program,
    implementation: &str,
    public: &str,
) -> Result<Value> {
    let roots = BTreeSet::from([implementation]);
    let dependencies = server.dependency_packages(provider)?;
    let package = server.combine_selected(provider, &dependencies)?;
    // Always derive the plan from these exact inputs, including roots
    // with an empty contract. A solver receipt can cover only its own VC.
    let plan = server.prepare_selected_backend(
        "verify",
        provider,
        &package,
        Some(&roots),
        &dependencies,
        true,
    )?;
    let unsupported: Vec<_> = plan.unsupported.iter().collect();
    let result = server.check_plan("verify", &plan, &package, None, &unsupported)?;
    let report = &result["report"];
    let provided = &provider.tables["functions"][implementation]["provided_contract_hash"];
    if result["ok"] != true
        || report["status"] != "VERIFIED"
        || !provider_admission::verified_exact_provider(report, implementation, provided, public)
    {
        return Err(ServerError::new("VerificationFailed", format!(
            "implementation {implementation} lacks verified body conformance or public refinement ({})",
            report["status"].as_str().unwrap_or("UNKNOWN"),
        )));
    }
    Ok(json!({
        "backend": "Boogie",
        "query_hash": report["boogie_source_sha256"],
        "tools": report["tools"],
    }))
}

fn prove(
    server: &Server,
    owner: &Program,
    call: &PackageCall,
    provider: &Program,
    implementation: &str,
    public: &str,
    evidence: &mut Value,
) -> Result<()> {
    let function = &provider.tables["functions"][implementation];
    let package = provider.package();
    // This backend quantifies scalar inputs, normal and error outcomes.
    // Refuse effects, state, references, layouts, foreign ABI or ownership
    // boundaries until a verifier for that exact boundary is available.
    if !unified_source::is_unified_row(&package, function) {
        return Err(validation(
            "dependency proof requires an admitted scalar implementation",
        ));
    }
    let signature = package
        .function_signature(function)
        .map_err(validation)?
        .into_scalar()
        .map_err(validation)?
        .typed;
    let required = scalar_contract(&owner.tables, &call.required_contract_hash, &signature)?;
    let candidate = scalar_contract(&provider.tables, public, &signature)?;
    let provided = function["provided_contract_hash"]
        .as_str()
        .ok_or_else(|| validation("missing provided contract"))?;
    scalar_contract(&provider.tables, provided, &signature)?;

    evidence["obligation"] = json!("caller_contract_refinement");
    if candidate == required {
        evidence["refinement_proof"] = json!("identical_scalar_contract_ir");
    } else {
        let vc = boogie_lower::dependency_refinement(&signature, &required, &candidate)?;
        boogie_verify::dependency_refinement(&vc)?;
        evidence["refinement_proof"] = json!({"backend": "Boogie", "query_hash": hash(&vc)?});
    }
    evidence["obligation"] = json!("implementation_conformance_and_public_refinement");
    evidence["implementation_proof"] = prove_provider(server, provider, implementation, public)?;
    evidence["obligation"] = json!("dependency_compatibility");
    Ok(())
}

fn native_pins(program: &Program) -> Result<BTreeMap<String, Option<String>>> {
    Ok(from_rows(&program.tables["imports"], false)
        .map_err(validation)?
        .into_iter()
        .filter(|row| row.kind == ImportType::NativePackage)
        .map(|row| (row.library, row.version))
        .collect())
}

/// Select bindings before following implementation pins. Direct proof
/// edges were independently re-derived from the canonical bodies in
/// validate_sources. An unbound verification root uses its full scope.
fn caller_targets(owner: &Program) -> Result<BTreeMap<String, BTreeSet<native::Target<'static>>>> {
    let catalog = Server::native_catalog(owner)?;
    let functions = &owner.tables["functions"];
    let mut edges = BTreeMap::<&str, Vec<&str>>::new();
    for row in owner.tables["verification_obligations"].values() {
        if row["kind"] == "call_compatibility" {
            if let (Some(caller), Some(callee)) = (
                row["caller_impl_hash"].as_str(),
                row["callee_impl_hash"].as_str(),
            ) {
                edges.entry(caller).or_default().push(callee);
            }
        }
    }
    let mut targets = BTreeMap::<String, BTreeSet<_>>::new();
    for &target in llmlang_spg::BUILD_TARGETS {
        let mut pending = Vec::new();
        if let Some(entry) = &owner.selection.entry_point {
            pending.push(entry.as_str());
        }
        for binding in catalog.values() {
            match binding.select(target, functions) {
                Ok((_, implementation)) => pending.push(implementation),
                Err(error) if error.code == "MissingImplementation" => {}
                Err(error) => return Err(error),
            }
        }
        while let Some(caller) = pending.pop() {
            if targets.entry(caller.to_owned()).or_default().insert(target) {
                pending.extend(edges.get(caller).into_iter().flatten().copied());
            }
        }
    }
    Ok(targets)
}

struct Gate<'a> {
    server: &'a Server,
    previous: &'a str,
    previous_providers: &'a Value,
    providers: Value,
    // These scalar proofs have no target premises. Reuse within this one
    // immutable evaluation only for identical provider, implementation,
    // public, prototype and required identities. Each target and site still
    // has its own selected-binding check and context identity.
    proofs: BTreeMap<String, (Value, Result<()>)>,
    checks: Vec<Value>,
    failures: Vec<Value>,
}

impl Gate<'_> {
    fn check_owner(
        &mut self,
        owner: &Program,
        previous: Option<&Program>,
        selected: &BTreeMap<&str, (&str, &Program)>,
        incoming_only: bool,
    ) -> Result<()> {
        let before = previous.map(native_pins).transpose()?.unwrap_or_default();
        let pins = native_pins(owner)?;
        if pins.is_empty() {
            return Ok(());
        }
        let guarded: BTreeSet<_> = owner.tables["contract_rules"]
            .values()
            .filter(|rule| rule["kind"] == "requires")
            .filter_map(|rule| rule["contract_hash"].as_str())
            .collect();
        let targets = caller_targets(owner)?;
        let mut catalogs = BTreeMap::new();
        for (caller, row) in &owner.tables["functions"] {
            let mut calls = Vec::new();
            sites(&row["canonical_body"], "/canonical_body", &mut calls)?;
            if calls.is_empty() {
                continue;
            }
            let scope = llmlang_spg::target_scope(row).map_err(validation)?;
            for (path, call) in calls {
                let slot = call.package_slot.as_str();
                let Some(&(id, provider)) = selected.get(slot) else {
                    if incoming_only {
                        continue;
                    }
                    return Err(validation(format!("unresolved package call slot {slot}")));
                };
                let version = Server::unified_version_hash(provider)?;
                if !pins
                    .get(slot)
                    .is_some_and(|pin| pin.as_deref().is_none_or(|pin| pin == version))
                {
                    return Err(validation(format!(
                        "unresolved native_package pin for {slot}"
                    )));
                }
                if !catalogs.contains_key(slot) {
                    catalogs.insert(call.package_slot.clone(), Server::native_catalog(provider)?);
                }
                // A proof of contract refinement is conditional on the
                // caller meeting RequiredPre. Never discharge a nontrivial
                // application condition using a skipped caller proof.
                let missing_caller_proof = guarded.contains(call.required_contract_hash.as_str())
                    && !scalar_source::supported_signature(&owner.package(), row);
                let binding = catalogs[slot].get(&call.qualified_interface);
                for &target in llmlang_spg::BUILD_TARGETS {
                    if !llmlang_spg::target_matches(scope, target)
                        || targets
                            .get(caller)
                            .is_some_and(|supported| !supported.contains(&target))
                    {
                        continue;
                    }
                    let mut check = json!({
                        "obligation": "resolve_interface_and_target",
                        "package_slot": slot,
                        "candidate_version": version, "candidate_snapshot_id": id,
                        "caller_package": owner.name, "caller_impl_hash": caller,
                        "call_site": path, "target": {"arch": target.0, "os": target.1},
                        "qualified_interface": call.qualified_interface,
                        "required_interface_hash": call.required_interface_hash,
                        "required_contract_hash": call.required_contract_hash,
                        "function_signature_hash": call.function_signature_hash,
                        "candidate_interface_hash": binding.map(|b| &b.pin.interface_hash),
                        "candidate_contract_hash": binding.map(|b| &b.pin.required_contract_hash),
                        "assumptions": [],
                    });
                    let result = (|| -> Result<()> {
                        let binding = binding.ok_or_else(|| {
                            validation(format!(
                                "missing provider interface {}",
                                call.qualified_interface
                            ))
                        })?;
                        let interface = &provider.tables["interfaces"][&binding.pin.interface_hash];
                        let (binding_scope, implementation) =
                            binding.select(target, &provider.tables["functions"])?;
                        let function = &provider.tables["functions"][implementation];
                        check["binding_scope"] = json!(binding_scope);
                        check["impl_hash"] = json!(implementation);
                        check["provided_contract_hash"] =
                            function["provided_contract_hash"].clone();
                        if interface["function_signature_hash"] != call.function_signature_hash
                            || function["function_signature_hash"] != call.function_signature_hash
                        {
                            return Err(validation(
                                "candidate prototype differs from caller signature",
                            ));
                        }
                        let context = hash(&(
                            "llmlang-dependency-verification/v1",
                            &owner.manifest.language_version,
                            &owner.manifest.language_component_registry_digest,
                            &self.providers,
                            &check,
                        ))?;
                        check["verification_context_hash"] = json!(context);
                        if missing_caller_proof {
                            check["obligation"] = json!("caller_precondition");
                            return Err(ServerError::new("UnsupportedProfile",
                                "the calling convention has no scalar proof of the required precondition"));
                        }
                        let key = hash(&(id, implementation, &binding.pin, &call))?;
                        let (evidence, result) = self.proofs.entry(key).or_insert_with(|| {
                            let mut evidence =
                                json!({"obligation": "supported_contract_properties"});
                            let result = prove(
                                self.server,
                                owner,
                                &call,
                                provider,
                                implementation,
                                &binding.pin.required_contract_hash,
                                &mut evidence,
                            );
                            (evidence, result)
                        });
                        check
                            .as_object_mut()
                            .unwrap()
                            .extend(evidence.as_object().unwrap().clone());
                        if let Err(error) = result {
                            return Err(ServerError::new(error.code, &error.message));
                        }
                        Ok(())
                    })();
                    // Prior selections are diagnostics, never proof premises.
                    let old = &self.previous_providers[slot];
                    check["previous_version"] = if incoming_only || old["version_hash"].is_null() {
                        json!(before.get(slot))
                    } else {
                        old["version_hash"].clone()
                    };
                    check["previous_snapshot_id"] = if incoming_only {
                        json!(self.previous)
                    } else {
                        old["snapshot_id"].clone()
                    };
                    match result {
                        Ok(()) => {
                            check["status"] = json!("VERIFIED");
                            self.checks.push(check);
                        }
                        Err(error) => {
                            check["status"] = json!("REJECTED");
                            check["code"] = json!(error.code);
                            check["message"] = json!(error.message);
                            self.failures.push(check);
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

pub(super) fn check(server: &Server, program: &Program, previous: &str) -> Result<Option<Value>> {
    if !program.unified {
        return Ok(None);
    }
    let base = server.state.snapshots.get(previous);
    let previous_providers = server
        .state
        .workspaces
        .values()
        .find(|workspace| workspace.committed.as_deref() == Some(previous))
        .and_then(|workspace| workspace.reports.get(&workspace.revision))
        .map(|report| &report["dependency_upgrade"]["providers"])
        .unwrap_or(&Value::Null);
    let dependencies = server.resolve_unified_dependencies(program)?;
    let mut selected = BTreeMap::new();
    let mut providers = json!({});
    for (id, &provider) in &dependencies {
        let version = Server::unified_version_hash(provider)?;
        providers[&provider.name] = json!({"snapshot_id": id, "version_hash": version});
        selected.insert(provider.name.as_str(), (id.as_str(), provider));
    }
    let mut gate = Gate {
        server,
        previous,
        previous_providers,
        providers,
        proofs: BTreeMap::new(),
        checks: Vec::new(),
        failures: Vec::new(),
    };
    gate.check_owner(program, base, &selected, false)?;
    for &provider in dependencies.values() {
        gate.check_owner(provider, Some(provider), &selected, false)?;
    }
    // A stable pin can change its effective graph without changing
    // importer bytes. Also cover reactivation of a previously missing
    // version. Never expose the staged replacement to other workspaces.
    if base.is_some() {
        let version = Server::unified_version_hash(program)?;
        let id = snapshot_id(program)?;
        let overlay = BTreeMap::from([(program.name.as_str(), (id.as_str(), program))]);
        for importer in server
            .state
            .snapshots
            .values()
            .filter(|owner| owner.unified)
        {
            if native_pins(importer)?
                .get(&program.name)
                .is_some_and(|pin| pin.as_deref().is_none_or(|pin| pin == version))
            {
                gate.check_owner(importer, Some(importer), &overlay, true)?;
            }
        }
    }
    let mut report = json!({
        "ok": gate.failures.is_empty(), "providers": gate.providers,
        "checks": gate.checks, "failures": gate.failures,
    });
    if let Some(first) = gate.failures.first() {
        report["message"] = json!(format!(
            "dependency {} at {}: {}",
            first["package_slot"].as_str().unwrap_or_default(),
            first["call_site"].as_str().unwrap_or_default(),
            first["message"].as_str().unwrap_or_default()
        ));
    }
    Ok(Some(report))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::private_state_directory;

    fn create(server: &mut Server, name: &str) -> Value {
        server.call("create_package", json!({
            "name": name, "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "unified": true,
        })).unwrap()
    }

    fn edit(server: &mut Server, workspace: &Value, operations: Value) -> Value {
        server.call("apply_change_set", json!({
            "workspace_id": workspace["workspace_id"], "expected_revision": workspace["revision"],
            "idempotency_key": format!("stage-{}", workspace["revision"]),
            "operations": operations,
        })).unwrap()
    }

    fn scope(workspace: &Value) -> Value {
        json!({"workspace_id":workspace["workspace_id"], "expected_revision":workspace["revision"]})
    }

    /// Imports deliberately carry no trusted verdict. The dependency gate
    /// must prove the selected body, even if its provider asserts a stronger
    /// contract than the one the caller needs.
    fn replace_provider(
        server: &mut Server,
        public: &str,
        body: i32,
        os: &str,
    ) -> (String, String) {
        let directory = private_state_directory();
        let mut author = Server::open(directory.path()).unwrap();
        let workspace = create(&mut author, "provider");
        edit(
            &mut author,
            &workspace,
            json!([
                {"op":"put_contract","id":"public","rules":[{"kind":"ensures","predicate":public}]},
                {"op":"put_contract","id":"provided","rules":[{"kind":"ensures","predicate":"result == 7"}]},
                {"op":"put_function","id":"value","signature":"() -> I32",
                 "canonical_body":format!("{{ return {body}i32; }}"),"provided_contract":{"local":"provided"}},
                {"op":"put_interface","id":"api","name":"provider.value","signature":"() -> I32",
                 "public_contract":{"local":"public"}},
                {"op":"bind","interface":{"local":"api"},"implementation":{"local":"value"},
                 "os":os,"expected_implementation":null},
            ]),
        );
        let provider = author.state.workspaces[workspace["workspace_id"].as_str().unwrap()]
            .program
            .clone();
        let id = snapshot_id(&provider).unwrap();
        let version = Server::unified_version_hash(&provider).unwrap().to_owned();
        let previous = server
            .active_unified("provider")
            .unwrap()
            .map(|(id, _)| id.clone());
        server
            .import_snapshot_expected(provider, id.clone(), previous.as_deref())
            .unwrap();
        (id, version)
    }

    fn stage_consumer(server: &mut Server, version: &str) -> Value {
        let workspace = create(server, "consumer");
        let retained = edit(
            server,
            &workspace,
            json!([
                {"op":"put_import","library":"provider","type":"native_package","version":version},
                {"op":"put_contract","id":"required","rules":[{"kind":"ensures","predicate":"result >= 1"}]},
                {"op":"put_interface","id":"required_api","name":"provider.value","signature":"() -> I32",
                 "public_contract":{"local":"required"}},
            ]),
        );
        edit(
            server,
            &retained,
            json!([
                {"op":"put_contract","id":"plain","rules":[]},
                {"op":"put_function","id":"caller","signature":"() -> I32 effects(suspends)",
                 "canonical_body":"{ return provider::value(); }","provided_contract":{"local":"plain"}},
                {"op":"put_interface","id":"api","name":"consumer.caller",
                 "signature":"() -> I32 effects(suspends)","public_contract":{"local":"plain"}},
                {"op":"bind","interface":{"local":"api"},"implementation":{"local":"caller"},
                 "expected_implementation":null},
            ]),
        )
    }

    #[test]
    fn same_version_replacement_checks_incoming_calls_against_the_final_snapshot() {
        let directory = private_state_directory();
        let mut server = Server::open(directory.path()).unwrap();
        let (first, original) = replace_provider(&mut server, "result >= 1", 7, "");
        let staged = stage_consumer(&mut server, &original);
        server.call("commit_workspace", scope(&staged)).unwrap();

        // Rechecking an imported provider records fresh proof rows. These
        // change its Snapshot ID while preserving every caller's exact pin.
        let reopened = server
            .call("open_workspace", json!({"snapshot_id":first}))
            .unwrap();
        let preview = server.call("verify_workspace", scope(&reopened)).unwrap();
        assert_eq!(preview["report"]["ok"], true, "{preview}");
        let checks = &preview["dependency_upgrade"]["checks"];
        assert_eq!(checks[0]["caller_package"], "consumer");
        assert_eq!(checks[0]["previous_snapshot_id"], first);
        assert_ne!(checks[0]["candidate_snapshot_id"], first);
        assert_eq!(
            server.active_unified("provider").unwrap().unwrap().0,
            &first
        );
        let committed = server.call("commit_workspace", scope(&reopened)).unwrap();
        assert_eq!(committed["version_hash"], original);
        assert_eq!(
            committed["dependency_upgrade"]["checks"][0]["candidate_snapshot_id"],
            committed["snapshot_id"]
        );
    }

    #[test]
    fn scalar_caller_proves_only_against_its_retained_requirement() {
        for (postcondition, expected) in [("result >= 1", true), ("result >= 5", false)] {
            let directory = private_state_directory();
            let mut server = Server::open(directory.path()).unwrap();
            let (_, version) = replace_provider(&mut server, "result >= 5", 7, "");
            let workspace = create(&mut server, "consumer");
            let retained = edit(
                &mut server,
                &workspace,
                json!([
                    {"op":"put_import","library":"provider","type":"native_package","version":version},
                    {"op":"put_contract","id":"required","rules":[{"kind":"ensures","predicate":"result >= 1"}]},
                    {"op":"put_interface","id":"required_api","name":"provider.value","signature":"() -> I32",
                     "public_contract":{"local":"required"}},
                ]),
            );
            let staged = edit(
                &mut server,
                &retained,
                json!([
                    {"op":"put_contract","id":"goal","rules":[{"kind":"ensures","predicate":postcondition}]},
                    {"op":"put_function","id":"caller","signature":"() -> I32",
                     "canonical_body":"{ return provider::value(); }","provided_contract":{"local":"goal"}},
                    {"op":"put_interface","id":"api","name":"consumer.caller","signature":"() -> I32",
                     "public_contract":{"local":"goal"}},
                    {"op":"bind","interface":{"local":"api"},"implementation":{"local":"caller"},
                     "expected_implementation":null},
                ]),
            );
            let verified = server.call("verify_workspace", scope(&staged)).unwrap();
            assert_eq!(verified["dependency_upgrade"]["ok"], true, "{verified}");
            assert_eq!(verified["report"]["ok"], expected, "{verified}");
            assert_eq!(
                server.call("commit_workspace", scope(&staged)).is_ok(),
                expected
            );
        }
    }

    #[test]
    fn compatible_upgrade_preserves_caller_and_incompatible_repin_rolls_back() {
        let directory = private_state_directory();
        let mut server = Server::open(directory.path()).unwrap();
        let (first, original) = replace_provider(&mut server, "result >= 1", 7, "");
        let staged = stage_consumer(&mut server, &original);
        let caller = &staged["identities"]["caller"];
        let initial = server.call("commit_workspace", scope(&staged)).unwrap();
        let initial_id = initial["snapshot_id"].as_str().unwrap();
        // A fresh verifier must also see transitive changes under an
        // unchanged direct pin, even when it has no direct package calls.
        let dependent = create(&mut server, "dependent");
        let dependent = edit(
            &mut server,
            &dependent,
            json!([
                {"op":"put_import","library":"consumer","type":"native_package","version":initial["version_hash"]},
                {"op":"put_contract","id":"plain","rules":[]},
                {"op":"put_function","id":"entry","signature":"() -> I32",
                 "canonical_body":"{ return 1i32; }","provided_contract":{"local":"plain"}},
                {"op":"set_entry_point","implementation":{"local":"entry"},"expected_implementation":null},
            ]),
        );
        let frozen = server.call("verify_workspace", scope(&dependent)).unwrap();
        assert_eq!(
            frozen["dependency_upgrade"]["providers"]["provider"]["snapshot_id"],
            first
        );
        let (second, compatible) = replace_provider(&mut server, "result >= 5", 7, "");
        let reopened = server
            .call("open_workspace", json!({"snapshot_id":initial_id}))
            .unwrap();
        let repin = edit(
            &mut server,
            &reopened,
            json!([
                {"op":"put_import","library":"provider","type":"native_package","version":compatible}
            ]),
        );
        let verified = server.call("verify_workspace", scope(&repin)).unwrap();
        assert_eq!(verified["report"]["ok"], true, "{verified}");
        let gate = &verified["dependency_upgrade"];
        let checks = gate["checks"].as_array().unwrap();
        assert_eq!(checks.len(), llmlang_spg::BUILD_TARGETS.len());
        assert!(checks.iter().all(|row| row["caller_impl_hash"] == *caller
            && row["previous_snapshot_id"] == first
            && row["candidate_snapshot_id"] == second
            && row["candidate_interface_hash"] != row["required_interface_hash"]
            && row["refinement_proof"]["backend"] == "Boogie"
            && row["implementation_proof"]["backend"] == "Boogie"));
        assert_ne!(
            checks[0]["verification_context_hash"],
            initial["dependency_upgrade"]["checks"][0]["verification_context_hash"]
        );
        let committed = server.call("commit_workspace", scope(&repin)).unwrap();
        assert_eq!(committed["dependency_upgrade"], *gate);
        assert_eq!(committed["version_hash"], initial["version_hash"]);
        assert_ne!(committed["snapshot_id"], initial["snapshot_id"]);
        let stale = server
            .call("commit_workspace", scope(&dependent))
            .unwrap_err();
        assert!(
            stale
                .message
                .contains("verified dependency snapshots changed"),
            "{stale}"
        );
        let fresh = server.call("verify_workspace", scope(&dependent)).unwrap();
        let updates = &fresh["dependency_upgrade"];
        assert_eq!(updates["providers"]["provider"]["snapshot_id"], second);
        assert_eq!(
            updates["providers"]["consumer"]["version_hash"],
            initial["version_hash"]
        );
        assert_eq!(updates["checks"][0]["caller_impl_hash"], *caller);
        assert_ne!(
            updates["checks"][0]["verification_context_hash"],
            frozen["dependency_upgrade"]["checks"][0]["verification_context_hash"]
        );
        let current = committed["snapshot_id"].as_str().unwrap();
        let active = server.state.snapshots[current].clone();

        // The actual body still returns 7, but the new public contract
        // allows 0. Proving just the implementation must not admit it.
        let (third, weaker) = replace_provider(&mut server, "result >= 0", 7, "");
        let reopened = server
            .call("open_workspace", json!({"snapshot_id":current}))
            .unwrap();
        let repin = edit(
            &mut server,
            &reopened,
            json!([
                {"op":"put_import","library":"provider","type":"native_package","version":weaker}
            ]),
        );
        let rejected = server.call("verify_workspace", scope(&repin)).unwrap();
        assert_eq!(rejected["report"]["ok"], false, "{rejected}");
        let failure = &rejected["failures"][0];
        assert_eq!(failure["obligation"], "caller_contract_refinement");
        assert_eq!(failure["previous_snapshot_id"], second);
        assert_eq!(failure["candidate_snapshot_id"], third);
        assert_eq!(failure["previous_version"], compatible);
        assert_eq!(failure["candidate_version"], weaker);
        assert_eq!(failure["caller_impl_hash"], *caller);
        assert!(failure["call_site"]
            .as_str()
            .unwrap()
            .starts_with("/canonical_body/"));
        let error = server.call("commit_workspace", scope(&repin)).unwrap_err();
        assert_eq!(error.code, "VerificationFailed");
        assert_eq!(
            error.verification.unwrap()["failures"],
            rejected["failures"]
        );
        assert_eq!(
            server.active_unified("consumer").unwrap().unwrap().0,
            current
        );
        assert_eq!(server.state.snapshots[current].tables, active.tables);
        assert!(
            server.state.workspaces[repin["workspace_id"].as_str().unwrap()]
                .committed
                .is_none()
        );
    }

    #[test]
    fn missing_non_host_binding_and_unproved_body_each_block_publication() {
        for (body, os, obligation) in [
            (7, "linux", "resolve_interface_and_target"),
            (6, "", "implementation_conformance_and_public_refinement"),
        ] {
            let directory = private_state_directory();
            let mut server = Server::open(directory.path()).unwrap();
            let (_, version) = replace_provider(&mut server, "result >= 1", body, os);
            let staged = stage_consumer(&mut server, &version);
            let verified = server.call("verify_workspace", scope(&staged)).unwrap();
            assert_eq!(verified["report"]["ok"], false, "{verified}");
            let failures = verified["failures"].as_array().unwrap();
            assert!(!failures.is_empty());
            assert!(
                failures.iter().all(|row| row["obligation"] == obligation),
                "{verified}"
            );
            if os == "linux" {
                assert!(failures.iter().any(|row| row["target"]["os"] == "macos"));
                assert!(failures.iter().all(|row| row["target"]["os"] != "linux"));
            }
            let rejected = server.call("commit_workspace", scope(&staged)).unwrap_err();
            assert_eq!(rejected.code, "VerificationFailed");
            assert!(server.active_unified("consumer").unwrap().is_none());
        }
    }

    #[test]
    fn refinement_quantifies_inputs_and_normal_and_error_outcomes() {
        let signature = json!({"params":[["x","i32"]], "result":"i32"});
        let contract = |pre: &str, post: &str, errors: Value| {
            contract_frontend::compile(&json!({"parameters":[["x","I32"]], "returns":"I32",
                "requires":[pre],"ensures":[post],"errors":errors}))
            .unwrap()
            .ir
        };
        let required = contract("x >= 0", "result >= 0", json!({}));
        let prove = |candidate: Value| {
            let source =
                boogie_lower::dependency_refinement(&signature, &required, &candidate).unwrap();
            boogie_verify::dependency_refinement(&source)
        };
        prove(contract("x >= -1", "result == x", json!({}))).unwrap();
        assert!(prove(contract("x > 0", "result == x", json!({}))).is_err());
        assert!(prove(contract("x >= 0", "result >= -1", json!({}))).is_err());
        assert!(prove(contract("x >= 0", "result == x", json!({"NewError":[]}))).is_err());
    }
}
