//! Check the declaring package's own bounded Linux File provider before publication.

use super::{
    cleanup_edge::{bind_exit, CleanupExit}, cleanup_verification::{cleanup_subject, Emission},
    CallBindings, InterfaceBinding, InterfacePin, Output, LINUX_X86_64,
};
use crate::{
    boogie_lower, contract_frontend, hash, native_resource::direct_acquisition_exit,
    obligations::{self, ResolvedCall}, scalar_backend, scalar_source, snapshot_id, validation,
    verification_runs, run_timing, Package, Program, Result, Server,
};
use serde_json::{json, Map, Value};
use std::{collections::{BTreeMap, BTreeSet}, sync::Arc};

pub(crate) struct ProviderProof {
    pub(super) cleanup: CleanupExit,
    pub(super) provided_contract: String,
    pub(super) public_contract: String,
    interface: String,
    pub(super) returns: [i64; 2],
    pub(super) proof_hash: String,
}

impl ProviderProof {
    pub(crate) fn covers(&self, row: &Value) -> bool {
        row["implementation_hash"] == self.cleanup.caller && match row["kind"].as_str() {
            Some("structure_cleanup") => row["struct_impl_hash"] == self.cleanup.record,
            Some("body_conformance") => row["contract_hash"] == self.provided_contract,
            Some("public_refinement") => row["contract_hash"] == self.public_contract
                && row["interface_hash"] == self.interface,
            _ => false,
        }
    }

    pub(crate) fn attach(&self, reply: &mut Value) {
        if reply["ok"] != true {
            return;
        }
        let report = &mut reply["report"];
        if report["status"] == "NO_OBLIGATIONS" {
            report["status"] = json!("VERIFIED");
        } else if report["status"] == "ASSUMPTIONS_RECORDED" {
            report["status"] = json!("PARTIALLY_VERIFIED");
        }
        report["native_cleanup_checks"] = json!([
            {"kind": "body_conformance", "status": "VERIFIED",
             "implementation_hash": self.cleanup.caller, "contract_hash": self.provided_contract,
             "provider_cleanup_proof_hash": self.proof_hash, "cleanup": self.cleanup, "returns": self.returns},
            {"kind": "public_refinement", "status": "VERIFIED", "interface_hash": self.interface,
             "implementation_hash": self.cleanup.caller, "contract_hash": self.public_contract,
             "provider_cleanup_proof_hash": self.proof_hash},
        ]);
    }
}

impl Server {
    pub(crate) fn prove_own_cleanup_provider(
        &self, program: &Program, package: &Package, unsupported: &[Value], projection: &str,
        imported_snapshot: Option<&str>,
    ) -> Result<Option<Arc<ProviderProof>>> {
        if program.selection.entry_point.is_some()
            || program.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
        {
            return Ok(None);
        }
        let mut candidates = unsupported.iter().filter_map(cleanup_subject)
            .filter(|(provider, _)| program.tables["functions"].contains_key(*provider));
        let Some((provider, record)) = candidates.next() else { return Ok(None) };
        if candidates.next().is_some() {
            return Ok(None);
        }
        let catalog = Self::native_catalog(program)?;
        let mut exports = catalog.iter().filter(|(_, binding)| !binding.associated
            && binding.select(LINUX_X86_64, &package.tables["functions"])
                .is_ok_and(|(scope, implementation)| scope == LINUX_X86_64 && implementation == provider));
        let Some((name, binding)) = exports.next() else { return Ok(None) };
        if exports.next().is_some() {
            return Ok(None);
        }
        // Call refinement belongs to a particular caller edge, even though
        // the planner indexes it by the provider implementation. Leave those
        // rows in the ordinary plan and check only the provider's own subjects.
        let locals = unsupported.iter().filter(|row| {
            row["implementation_hash"] == provider && row["kind"] != "call_refinement"
        }).collect::<Vec<_>>();
        if locals.len() != 3 {
            return Ok(None);
        }
        let verifier = verification_runs::server_digest()?;
        let bindings = self.native_catalogs(program)?;
        let owners = self.native_owners(program, package)?;
        let Some(expected) = bind_exit(package, &bindings, &owners, provider, record, LINUX_X86_64, None)?
        else { return Ok(None) };
        let covers_own_obligations = |proof: &ProviderProof| {
            proof.cleanup == expected
                && ["structure_cleanup", "body_conformance", "public_refinement"].iter().all(|kind| {
                    locals.iter().filter(|row| row["kind"] == *kind && proof.covers(row)).count() == 1
                })
        };
        let cache_key = imported_snapshot.filter(|_| self.active_policies.selected(program).is_none()).map(|snapshot| {
            imported_native_proof_key(snapshot, projection, verifier, &binding.pin, &expected)
        }).transpose()?;
        if let Some(key) = cache_key.as_deref() {
            if let Some(proof) = self.imported_cleanup_proofs.get(key) {
                return run_timing::measure("backend-detail", "imported cleanup native proof cache hit", || {
                    let admitted = covers_own_obligations(&proof);
                    crate::cache_stats::native_cleanup_proof_lookup(admitted);
                    Ok(admitted.then_some(proof))
                });
            }
            crate::cache_stats::native_cleanup_proof_lookup(false);
        }

        let exports = BTreeMap::from([(name.clone(), provider.to_owned())]);
        let output = run_timing::measure("generator", "cleanup provider library root lowering", || {
            super::lower(&program.name, package, &exports, &bindings, &owners,
                LINUX_X86_64, None, None,
                #[cfg(test)]
                None)
        })?;
        let proof = prove_emitted_provider(&program.name, package, &output, &bindings, &owners, binding,
            record, verifier, projection)?.filter(covers_own_obligations).map(Arc::new);
        if let (Some(key), Some(proof)) = (cache_key, &proof) {
            self.imported_cleanup_proofs.save(key, proof.clone());
        }
        Ok(proof)
    }
}

// Projection binds the provider edition, registry, selected roots, call
// rows, and exact transitive dependency snapshots. The bound exit supplies
// the fresh owner and acquisition/disposal/release selections on this target.
pub(super) fn imported_native_proof_key(
    snapshot: &str, projection: &str, verifier: &str, pin: &InterfacePin, exit: &CleanupExit,
) -> Result<String> {
    hash(&("llmlang-imported-native-cleanup-proof/v1", snapshot, projection, verifier, pin, exit))
}

pub(crate) struct ImportedCallProof {
    caller: String,
    call: ResolvedCall,
    provider: Arc<ProviderProof>,
    proof_hash: String,
}

impl ImportedCallProof {
    pub(crate) fn covers(&self, row: &Value) -> bool {
        (row["kind"] != "public_refinement" && self.provider.covers(row))
            || (row["kind"] == "call_refinement"
                && row["caller_impl_hash"] == self.caller
                && row["implementation_hash"] == self.call.callee_impl_hash
                && row["contract_hash"] == self.call.required_contract_hash)
    }

    pub(crate) fn attach(&self, reply: &mut Value) {
        if reply["ok"] != true {
            return;
        }
        let report = &mut reply["report"];
        if report["status"] == "NO_OBLIGATIONS" {
            report["status"] = json!("VERIFIED");
        } else if report["status"] == "ASSUMPTIONS_RECORDED" {
            report["status"] = json!("PARTIALLY_VERIFIED");
        }
        report["native_cleanup_checks"] = json!([{
            "kind": "call_refinement", "status": "VERIFIED",
            "caller_impl_hash": self.caller, "implementation_hash": self.call.callee_impl_hash,
            "contract_hash": self.call.required_contract_hash,
            "provider_cleanup_proof_hash": self.proof_hash,
        }]);
    }
}

impl Server {
    // The admitted caller has no behavioral requirement beyond the selected
    // plain contract. Its existing target and exact public edge control this
    // proof. Provider bodies and private guarantees stay in the provider plan.
    pub(crate) fn prove_imported_cleanup_call(
        &self, program: &Program, package: &Package, unsupported: &[Value],
    ) -> Result<Option<ImportedCallProof>> {
        if program.selection.entry_point.is_some()
            || program.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
            || program.manifest.dependencies.len() != 1
            || ["functions", "bindings", "interfaces", "contracts"].iter().any(|table| program.tables[*table].len() != 1)
            || !program.tables["contract_rules"].is_empty()
            || !unsupported.iter().any(|row| row["kind"] == "call_refinement")
        {
            return Ok(None);
        }
        let Some((slot, version)) = program.manifest.dependencies.first_key_value() else { return Ok(None) };
        if slot == &program.name { return Ok(None); }
        let (caller, row) = program.tables["functions"].iter().next().unwrap();
        let binding = program.tables["bindings"].values().next().unwrap();
        let interface = program.tables["interfaces"].values().next().unwrap();
        let provided = &row["provided_contract_hash"];
        let signature = package.function_signature(row).ok().and_then(|signature| signature.into_scalar().ok());
        if llmlang_spg::target_scope(row).map_err(validation)? != LINUX_X86_64
            || llmlang_spg::target_scope(binding).map_err(validation)? != LINUX_X86_64
            || signature.is_none_or(|signature| signature.typed != json!({"params": [], "result": "i32"}))
            || binding["impl_hash"] != caller.as_str() || binding["interface_hash"] != interface["interface_hash"]
            || interface["public_contract_hash"] != *provided
        {
            return Ok(None);
        }
        let Some(body) = row["canonical_body"].as_str().and_then(|source| syn::parse_str::<syn::Block>(source).ok())
        else { return Ok(None) };
        let [syn::Stmt::Expr(syn::Expr::Call(expression), None)] = body.stmts.as_slice()
        else { return Ok(None) };
        let syn::Expr::Path(path) = expression.func.as_ref() else { return Ok(None) };
        if !expression.attrs.is_empty() || !expression.args.is_empty() || !path.attrs.is_empty()
            || path.qself.is_some() || path.path.leading_colon.is_some() || path.path.segments.len() != 2
            || path.path.segments[0].ident != slot.as_str()
            || path.path.segments.iter().any(|segment| !segment.arguments.is_empty())
        {
            return Ok(None);
        }

        let catalogs = self.native_catalogs(program)?;
        let calls = super::resolved_calls(&program.name, package, row, &catalogs)?;
        let Some(call) = calls.first().filter(|call| calls.len() == 1
            && provided.as_str() == Some(&call.required_contract_hash))
        else { return Ok(None) };
        let Some(edge) = &call.binding else { return Ok(None) };
        let mut cleanups = unsupported.iter().filter_map(cleanup_subject)
            .filter(|(implementation, _)| *implementation == call.callee_impl_hash);
        let Some((_, record)) = cleanups.next() else { return Ok(None) };
        if cleanups.next().is_some() || !unsupported.iter().any(|row| {
            row["kind"] == "call_refinement" && row["caller_impl_hash"] == caller.as_str()
                && row["implementation_hash"] == call.callee_impl_hash
                && row["contract_hash"] == call.required_contract_hash
        }) {
            return Ok(None);
        }
        let (snapshot, provider) = self.dependency(slot, version)?;
        if snapshot_id(provider)? != *snapshot {
            return Err(validation("imported cleanup provider snapshot identity mismatch"));
        }
        let catalog = Self::native_catalog(provider)?;
        let Some(binding) = catalog.get(&edge.interface.name).filter(|binding| !binding.associated && binding.pin == edge.interface)
        else { return Ok(None) };
        if (edge.target_arch.as_str(), edge.target_os.as_str()) != LINUX_X86_64
            || (edge.binding_arch.as_str(), edge.binding_os.as_str()) != LINUX_X86_64
            || binding.select(LINUX_X86_64, &provider.tables["functions"])? != (LINUX_X86_64, &call.callee_impl_hash)
            || run_timing::measure("backend-detail", "imported cleanup caller public domain", || {
                Ok::<_, crate::ServerError>(package.tables["contract_rules"].values()
                    .any(|rule| rule["contract_hash"] == call.required_contract_hash))
            })?
        {
            return Ok(None);
        }
        let expected = obligations::rows(package, &BTreeMap::from([(caller.clone(), calls.clone())]))?;
        if expected.iter().any(|(id, row)| program.tables["verification_obligations"].get(id) != Some(row)) {
            return Ok(None);
        }

        // Regenerate the provider's own scoped plan from the exact snapshot.
        // No history input is supplied to the independent verification.
        let provider_package = run_timing::measure(
            "backend-detail", "imported cleanup provider validation", || self.validate(provider),
        )?;
        let roots = BTreeSet::from([call.callee_impl_hash.as_str()]);
        let projection = self.generator_inputs("llmlang-imported-cleanup-provider/v1", provider,
            Some(&roots), Some(&provider_package.tables["verification_obligations"]))?;
        let plan = run_timing::measure("generator", "imported cleanup provider scoped plan", || {
            self.prepare_backend("verify", provider, &provider_package, Some(&roots))
        })?;
        let Some(proof) = run_timing::measure(
            "backend-detail", "imported cleanup native provider proof", || {
                self.prove_own_cleanup_provider(provider, &provider_package, &plan.unsupported, &projection, Some(snapshot))
            },
        )? else { return Ok(None) };
        if proof.cleanup.caller != call.callee_impl_hash || proof.cleanup.record != record
            || proof.public_contract != call.required_contract_hash || proof.interface != edge.interface.interface_hash
        {
            return Ok(None);
        }
        let remaining = plan.unsupported.iter().filter(|row| !proof.covers(row)).collect::<Vec<_>>();
        let checked = run_timing::measure("backend-detail", "imported cleanup provider remaining checks", || {
            self.check_plan("verify", &plan, &provider_package, provider, &remaining)
        })?;
        if checked["ok"] != true {
            return Ok(None);
        }
        let proof_hash = hash(&("llmlang-imported-cleanup-call/v1", snapshot, caller, call, &proof.proof_hash))?;
        Ok(Some(ImportedCallProof { caller: caller.clone(), call: call.clone(), provider: proof, proof_hash }))
    }
}

pub(super) fn prove_emitted_provider(
    owner: &str, package: &Package, output: &Output, bindings: &CallBindings,
    owners: &BTreeMap<String, Option<String>>, binding: &InterfaceBinding, record: &str,
    verifier: &str, projection: &str,
) -> Result<Option<ProviderProof>> {
    let (scope, provider) = binding.select(LINUX_X86_64, &package.tables["functions"])?;
    if scope != LINUX_X86_64 || output.executable || binding.associated
        || owners.get(provider).and_then(Option::as_deref) != Some(owner)
    {
        return Ok(None);
    }
    let row = &package.tables["functions"][provider];
    let signature = package.function_signature(row).map_err(validation)?;
    if llmlang_spg::target_scope(row).map_err(validation)? != LINUX_X86_64
        || signature.callable_kind() != llmlang_spg::CallableKind::Synchronous
        || signature.typed["safety"] != "safe" || signature.typed["parameters"] != json!([])
        || signature.typed["result"] != "I32" || signature.typed.get("type_parameters").is_some()
    {
        return Ok(None);
    }

    let provided_hash = row["provided_contract_hash"].as_str().expect("validated contract");
    let public = &binding.pin.required_contract_hash;
    let interface = &package.tables["interfaces"][&binding.pin.interface_hash];
    if interface["public_contract_hash"] != public.as_str()
        || [provided_hash, public.as_str()].iter().any(|hash| {
            package.tables["contracts"][*hash]["contract_kind"] != "function"
        })
    {
        return Ok(None);
    }
    let rules = |hash: &str| package.tables["contract_rules"].values()
        .filter(|rule| rule["contract_hash"] == hash).collect::<Vec<_>>();
    let provided_rules = rules(provided_hash);
    let public_rules = rules(public);
    let [rule] = provided_rules.as_slice() else { return Ok(None) };
    if rule["kind"] != "ensures" || !public_rules.is_empty() {
        return Ok(None);
    }
    let provided = contract_frontend::compile(&scalar_backend::clauses(&provided_rules, &[], "i32")?)?;
    let required = contract_frontend::compile(&scalar_backend::clauses(&public_rules, &[], "i32")?)?;

    let Some(cleanup) = bind_exit(package, bindings, owners, provider, record, LINUX_X86_64, None)?
    else { return Ok(None) };
    let emitted = syn::parse_file(&output.source).map_err(validation)?;
    let emission = Emission::for_target(LINUX_X86_64, output, bindings, owners).unwrap();
    let scope = hash(&("llmlang-own-provider-cleanup/v1", projection, &binding.pin, &cleanup, provided_hash))?;
    let Some(body) = emission.checked_exit(package, &emitted, &cleanup, verifier, &scope)?
    else { return Ok(None) };
    let Some(exit) = direct_acquisition_exit(&body, 0, record) else { return Ok(None) };
    let mut returns = [0; 2];
    for (result, source) in returns.iter_mut().zip([exit.success_exit, exit.failure_exit]) {
        let lowered = scalar_source::lower(&quote::quote!({ #source; }).to_string(),
            &package.manifest.language_version)?;
        if lowered[0][0] != "return" || lowered[0][1][0] != "i32" {
            return Ok(None);
        }
        let Some(value) = lowered[0][1][1].as_i64() else { return Ok(None) };
        let outcome = Map::from_iter([("result".to_owned(), json!(value))]);
        if !boogie_lower::holds(&provided.ir["ensures"], &outcome)?
            || !boogie_lower::holds(&required.ir["ensures"], &outcome)?
        {
            return Ok(None);
        }
        *result = value;
    }
    let emitted_digest = hash(&output.source)?;
    let proof_hash = hash(&("llmlang-own-provider-cleanup-proof/v1", scope, verifier, emitted_digest, returns))?;
    Ok(Some(ProviderProof {
        cleanup, provided_contract: provided_hash.to_owned(), public_contract: public.clone(),
        interface: binding.pin.interface_hash.clone(), returns, proof_hash,
    }))
}
