//! Match scoped verification against the actual native cleanup emission.

use super::{cleanup_edge::{bind_exit, CleanupExit}, cleanup_lowering, CallBindings, Output, Target, LINUX_X86_64};
use crate::{
    native_record, native_resource::{affine::cleanup_exit::{CleanupJob, Disposal, ExitArm},
        direct_acquisition_exit},
    obligations::{self, ResolvedCall},
    validation, Package, Result,
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) struct Emission<'a> {
    output: &'a Output,
    bindings: &'a CallBindings,
    owners: &'a BTreeMap<String, Option<String>>,
}

impl<'a> Emission<'a> {
    pub(crate) fn for_target(
        target: Target<'_>, output: &'a Output, bindings: &'a CallBindings,
        owners: &'a BTreeMap<String, Option<String>>,
    ) -> Option<Self> {
        (target == LINUX_X86_64).then_some(Self { output, bindings, owners })
    }

    // Only an already selected public call can supply this provider's private
    // premise. Require a single emitted incoming edge to keep the scope exact.
    fn incoming(
        &self,
        package: &Package,
        roots: &BTreeSet<&str>,
        provider: &str,
    ) -> Result<Option<(&str, &ResolvedCall)>> {
        let mut incoming = self.output.calls.iter().flat_map(|(caller, calls)| {
            calls.iter().filter(move |call| call.callee_impl_hash == provider)
                .map(move |call| (caller.as_str(), call))
        });
        let Some((caller, call)) = incoming.next() else { return Ok(None) };
        if incoming.next().is_some() || caller == provider || !roots.contains(caller)
            || self.output.calls[caller].len() != 1
        {
            return Ok(None);
        }
        let Some(binding) = &call.binding else { return Ok(None) };
        let Some(interface) = package.tables["interfaces"].get(&binding.interface.interface_hash)
            else { return Ok(None) };
        let Some(catalog) = self.bindings.interfaces.get(caller)
            .and_then(|entries| entries.get(&binding.interface.name))
            else { return Ok(None) };
        let functions = &package.tables["functions"];
        let Some(implementation) = functions.get(provider) else { return Ok(None) };
        if llmlang_spg::target_scope(implementation).map_err(validation)? != LINUX_X86_64
            || (binding.target_arch.as_str(), binding.target_os.as_str()) != LINUX_X86_64
            || catalog.pin != binding.interface
            || interface["public_contract_hash"] != call.required_contract_hash.as_str()
            || binding.interface.required_contract_hash != call.required_contract_hash
            || catalog.select(LINUX_X86_64, functions)?
                != ((binding.binding_arch.as_str(), binding.binding_os.as_str()), provider)
        {
            return Ok(None);
        }
        let rows = obligations::rows(package, &BTreeMap::from([(
            caller.to_owned(), BTreeSet::from([call.clone()]),
        )]))?;
        Ok(rows.iter().all(|(id, row)| package.tables["verification_obligations"].get(id) == Some(row))
            .then_some((caller, call)))
    }

    fn proves(
        &self, package: &Package, roots: &BTreeSet<&str>, emitted: &syn::File,
        provider: &str, record: &str, verifier: &str, projection: &str,
    ) -> Result<bool> {
        let Some((caller, incoming)) = self.incoming(package, roots, provider)? else { return Ok(false) };
        let Some(expected) = bind_exit(package, self.bindings, self.owners, provider, record,
            LINUX_X86_64, None)? else { return Ok(false) };
        let scoped = crate::hash(&("llmlang-pinned-cleanup-projection/v1", projection, caller, incoming))?;
        Ok(self.checked_exit(package, emitted, &expected, verifier, &scoped)?.is_some())
    }

    // Return the typed source only once the emitted edges and both arm
    // verdicts match the freshly bound provider facts.
    pub(super) fn checked_exit(
        &self, package: &Package, emitted: &syn::File, expected: &CleanupExit,
        verifier: &str, projection: &str,
    ) -> Result<Option<syn::Block>> {
        let Some(release) = emitted_release(self.output, expected) else { return Ok(None) };
        let source = &package.tables["functions"][&expected.caller]["canonical_body"];
        let body = syn::parse_str(source.as_str().expect("bound cleanup body")).map_err(validation)?;
        let Some(exit) = direct_acquisition_exit(&body, 0, &expected.record) else { return Ok(None) };
        let Some(witness) = cleanup_lowering::witness(
            emitted, &super::source_symbol(&expected.caller), &native_record::symbol(&expected.record),
            &super::source_symbol(&expected.disposal.callee_impl_hash), &exit,
        ).filter(|witness| witness.was_emitted) else { return Ok(None) };
        let disposal = Disposal {
            owner: &witness.success_owner,
            call: &expected.disposal,
            release,
            release_contract: &expected.release_syscall_contract,
        };
        for (arm, disposals, count) in [
            (ExitArm::Success, std::slice::from_ref(&disposal), 1),
            (ExitArm::Failure, &[][..], 0),
        ] {
            let checked = crate::run_timing::measure("backend-detail", "native cleanup release arm proof", || {
                let key = CleanupJob::expected_receipt_key(expected, arm, verifier, projection)?;
                let Some(job) = CleanupJob::prepare(expected, expected, arm, disposals, verifier, projection)?
                    else { return Ok::<_, crate::ServerError>(false) };
                Ok(job.solve_matching_receipt(key.as_deref())?
                    .is_some_and(|checked| checked.release_attempts == count))
            })?;
            if !checked {
                return Ok(None);
            }
        }
        Ok(Some(body))
    }

    pub(crate) fn remaining<'r>(
        &self, package: &Package, roots: &BTreeSet<&str>, unsupported: &'r [Value],
        verifier: &str, projection: &str,
    ) -> Vec<&'r Value> {
        let Ok(source) = syn::parse_file(&self.output.source) else { return unsupported.iter().collect() };
        unsupported.iter().filter(|row| {
            !cleanup_subject(row).is_some_and(|(provider, record)| matches!(
                self.proves(package, roots, &source, provider, record, verifier, projection), Ok(true)
            ))
        }).collect()
    }
}

pub(super) fn cleanup_subject(row: &Value) -> Option<(&str, &str)> {
    if row["kind"] != "structure_cleanup" {
        return None;
    }
    Some((row["implementation_hash"].as_str()?, row["struct_impl_hash"].as_str()?))
}

fn emitted_release<'a>(output: &'a Output, expected: &CleanupExit) -> Option<&'a ResolvedCall> {
    let exact = |caller: &str, call: &ResolvedCall| {
        let set = output.calls.get(caller)?;
        (set.len() == 1).then(|| set.get(call)).flatten()
    };
    exact(&expected.caller, &expected.acquisition)?;
    exact(&expected.disposal.callee_impl_hash, &expected.release)
}
