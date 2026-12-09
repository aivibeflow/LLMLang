//! Check the declaring package's own bounded Linux File provider before publication.

use super::{
    cleanup_edge::{bind_exit, CleanupExit}, cleanup_verification::{cleanup_subject, Emission},
    CallBindings, InterfaceBinding, Output, LINUX_X86_64,
};
use crate::{
    boogie_lower, contract_frontend, hash, native_resource::direct_acquisition_exit,
    scalar_backend, scalar_source, validation, verification_runs, Package, Program, Result, Server,
};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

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
    ) -> Result<Option<ProviderProof>> {
        if program.name != "stdlib" || program.selection.entry_point.is_some()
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
        if bind_exit(package, &bindings, &owners, provider, record, LINUX_X86_64, None)?.is_none() {
            return Ok(None);
        }
        let exports = BTreeMap::from([(name.clone(), provider.to_owned())]);
        let output = super::lower(&program.name, package, &exports, &bindings, &owners,
            LINUX_X86_64, None,
            #[cfg(test)]
            None)?;
        let proof = prove_emitted_provider(package, &output, &bindings, &owners, binding,
            record, verifier, projection)?;
        Ok(proof.filter(|proof| {
            ["structure_cleanup", "body_conformance", "public_refinement"].iter().all(|kind| {
                locals.iter().filter(|row| row["kind"] == *kind && proof.covers(row)).count() == 1
            })
        }))
    }
}

pub(super) fn prove_emitted_provider(
    package: &Package, output: &Output, bindings: &CallBindings,
    owners: &BTreeMap<String, Option<String>>, binding: &InterfaceBinding, record: &str,
    verifier: &str, projection: &str,
) -> Result<Option<ProviderProof>> {
    let (scope, provider) = binding.select(LINUX_X86_64, &package.tables["functions"])?;
    if scope != LINUX_X86_64 || output.executable || binding.associated
        || owners.get(provider).and_then(Option::as_deref) != Some("stdlib")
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
