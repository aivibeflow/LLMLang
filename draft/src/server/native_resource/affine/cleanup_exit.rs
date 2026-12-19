//! Check one already admitted, terminal direct-acquisition match.

use super::{AcquisitionOutcome, AdmittedAcquisition, Checker};
use crate::{hash, native::LINUX_X86_64, obligations::ResolvedCall, validation, Result};
use serde::Serialize;

pub(crate) use crate::native::cleanup_edge::CleanupExit;

#[derive(Clone, Copy, Serialize)]
pub(crate) enum ExitArm {
    Success,
    Failure,
}

#[derive(Clone, Copy)]
pub(crate) struct Disposal<'a> {
    pub owner: &'a str,
    pub call: &'a ResolvedCall,
    pub release: &'a ResolvedCall,
    pub release_contract: &'a str,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct CheckedExit {
    pub release_attempts: usize,
}

impl CleanupExit {
    // Both terminal sites are fixed by the caller body identity. The arm
    // distinguishes the two sites within that one admitted match.
    pub(crate) fn key(&self, arm: ExitArm) -> Result<String> {
        hash(&("llmlang-bounded-cleanup-exit/v1", self, arm))
    }

    fn complete(&self) -> bool {
        self.target == LINUX_X86_64
            && [&self.caller, &self.owner_package, &self.owner_binding, &self.record,
                &self.disposal_provided_contract, &self.release_provided_contract,
                &self.release_syscall_contract].iter().all(|id| !id.is_empty())
            && [&self.acquisition, &self.disposal, &self.release].iter().all(|call| {
                !call.callee_impl_hash.is_empty() && !call.required_contract_hash.is_empty()
                    && call.binding.as_ref().is_some_and(|binding| {
                        (binding.target_arch.as_str(), binding.target_os.as_str()) == self.target
                            && matches!(binding.binding_arch.as_str(), "" | "x86_64")
                            && matches!(binding.binding_os.as_str(), "" | "linux")
                            && !binding.interface.name.is_empty()
                            && !binding.interface.version_hash.is_empty()
                            && !binding.interface.interface_hash.is_empty()
                            && binding.interface.required_contract_hash == call.required_contract_hash
                    })
            })
            && self.disposal.required_contract_hash == self.disposal_provided_contract
            && self.release.required_contract_hash == self.release_provided_contract
    }
}

/// Check the candidate disposal sequence against a freshly bound identity.
/// The caller supplies the exact candidate edge and its expected key.
pub(crate) fn check_exit(
    bound: Option<&CleanupExit>,
    arm: ExitArm,
    expected_key: Option<&str>,
    disposals: &[Disposal<'_>],
) -> Result<Option<CheckedExit>> {
    let (Some(bound), Some(expected_key)) = (bound, expected_key) else { return Ok(None) };
    if !bound.complete() || bound.key(arm)? != expected_key || !matches_disposals(bound, arm, disposals) {
        return Ok(None);
    }

    let acquisition = AdmittedAcquisition { kind: "LinuxFileDescriptor" };
    let outcome = match arm {
        ExitArm::Success => AcquisitionOutcome::Acquired(&bound.owner_binding),
        ExitArm::Failure => AcquisitionOutcome::Empty,
    };
    let mut checker = Checker::default();
    checker.enter_scope();
    let rejected = |error| validation(format!("bounded cleanup exit: {error:?}"));
    checker.acquire(&acquisition, outcome).map_err(rejected)?;

    let attempts = match arm {
        ExitArm::Success => {
            // The admitted disposal consumes before invoking the trusted release.
            checker.consume(&bound.owner_binding, acquisition.kind).map_err(rejected)?;
            1
        }
        ExitArm::Failure => 0,
    };
    checker.exit_scope().map_err(rejected)?;
    Ok(Some(CheckedExit { release_attempts: attempts }))
}

fn receipt_key_for_edge(
    edge: &str,
    acquisition_ordinal: usize,
    verifier_fingerprint: &str,
    projection_digest: &str,
) -> Option<String> {
    if acquisition_ordinal != 0 || verifier_fingerprint.is_empty() || projection_digest.is_empty() {
        return None;
    }
    crate::proof_receipts::receipt_key(
        verifier_fingerprint,
        &serde_json::json!(["llmlang-native-cleanup-query/v1", projection_digest,
            acquisition_ordinal, edge]),
    )
}

pub(crate) struct CleanupJob {
    bound: CleanupExit,
    arm: ExitArm,
    edge: String,
    pub receipt_key: String,
}

impl CleanupJob {
    pub(crate) fn expected_receipt_key(
        expected: &CleanupExit,
        arm: ExitArm,
        verifier_fingerprint: &str,
        projection_digest: &str,
    ) -> Result<Option<String>> {
        Ok(receipt_key_for_edge(&expected.key(arm)?, 0, verifier_fingerprint, projection_digest))
    }

    pub(crate) fn prepare(
        bound: &CleanupExit,
        expected: &CleanupExit,
        arm: ExitArm,
        disposals: &[Disposal<'_>],
        verifier_fingerprint: &str,
        projection_digest: &str,
    ) -> Result<Option<Self>> {
        let edge = expected.key(arm)?;
        if !bound.complete() || bound != expected || !matches_disposals(bound, arm, disposals) {
            return Ok(None);
        }
        let Some(receipt_key) = receipt_key_for_edge(&edge, 0, verifier_fingerprint, projection_digest)
        else { return Ok(None) };
        Ok(Some(Self { bound: bound.clone(), arm, edge, receipt_key }))
    }

    pub(crate) fn solve_matching_receipt(&self, key: Option<&str>) -> Result<Option<CheckedExit>> {
        if key != Some(self.receipt_key.as_str()) {
            return Ok(None);
        }
        self.solve()
    }

    fn solve(&self) -> Result<Option<CheckedExit>> {
        let disposal = Disposal {
            owner: &self.bound.owner_binding, call: &self.bound.disposal,
            release: &self.bound.release, release_contract: &self.bound.release_syscall_contract,
        };
        let disposals = match self.arm {
            ExitArm::Success => std::slice::from_ref(&disposal),
            ExitArm::Failure => &[],
        };
        check_exit(Some(&self.bound), self.arm, Some(&self.edge), disposals)
    }
}

fn matches_disposals(bound: &CleanupExit, arm: ExitArm, disposals: &[Disposal<'_>]) -> bool {
    match (arm, disposals) {
        (ExitArm::Success, [action]) => action.owner == bound.owner_binding
            && action.call == &bound.disposal
            && action.release == &bound.release
            && action.release_contract == bound.release_syscall_contract,
        (ExitArm::Failure, []) => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{native::InterfacePin, obligations::ResolvedBinding};

    fn call(name: &str) -> ResolvedCall {
        let required = format!("{name}-required");
        ResolvedCall {
            callee_impl_hash: format!("{name}-impl"),
            required_contract_hash: required.clone(),
            binding: Some(ResolvedBinding {
                target_arch: "x86_64".into(),
                target_os: "linux".into(),
                binding_arch: "x86_64".into(),
                binding_os: "linux".into(),
                provider_inputs_hash: None,
                interface: InterfacePin {
                    name: name.into(),
                    version_hash: format!("{name}-version"),
                    interface_hash: format!("{name}-interface"),
                    required_contract_hash: required,
                },
            }),
        }
    }

    fn bound() -> CleanupExit {
        let disposal = call("package.record.dispose");
        let release = call("syscalls.close");
        CleanupExit {
            caller: "caller".into(),
            owner_package: "package".into(),
            owner_binding: "owner".into(),
            record: "record".into(),
            target: LINUX_X86_64,
            acquisition: call("syscalls.fcntl"),
            disposal_provided_contract: disposal.required_contract_hash.clone(),
            release_provided_contract: release.required_contract_hash.clone(),
            disposal,
            release,
            release_syscall_contract: "trusted-release".into(),
        }
    }

    fn disposal(bound: &CleanupExit) -> Disposal<'_> {
        Disposal {
            owner: &bound.owner_binding,
            call: &bound.disposal,
            release: &bound.release,
            release_contract: &bound.release_syscall_contract,
        }
    }

    #[test]
    fn successful_acquisition_consumes_once_and_failure_consumes_nothing() {
        let fact = bound();
        for (arm, actions, attempts) in [
            (ExitArm::Success, vec![disposal(&fact)], 1),
            (ExitArm::Failure, vec![], 0),
        ] {
            let key = fact.key(arm).unwrap();
            assert_eq!(check_exit(Some(&fact), arm, Some(&key), &actions).unwrap(),
                Some(CheckedExit { release_attempts: attempts }));
        }
    }

    #[test]
    fn refuses_missing_duplicate_or_wrong_disposal() {
        let fact = bound();
        let action = disposal(&fact);
        let success = ExitArm::Success;
        let failure = ExitArm::Failure;
        let key = fact.key(success).unwrap();
        let other_call = call("other.dispose");
        let other_release = call("other.close");
        for actions in [
            vec![],
            vec![action, action],
            vec![Disposal { owner: "different", ..action }],
            vec![Disposal { call: &other_call, ..action }],
            vec![Disposal { release: &other_release, ..action }],
            vec![Disposal { release_contract: "other-receipt", ..action }],
        ] {
            assert_eq!(check_exit(Some(&fact), success, Some(&key), &actions).unwrap(), None);
        }
        let failure_key = fact.key(failure).unwrap();
        assert_eq!(check_exit(Some(&fact), failure, Some(&failure_key), &[action]).unwrap(), None);
        assert_eq!(check_exit(Some(&fact), failure, Some(&key), &[]).unwrap(), None);
    }

    #[test]
    fn refuses_missing_identities_and_stale_keys() {
        let fact = bound();
        let arm = ExitArm::Success;
        let key = fact.key(arm).unwrap();
        let actions = [disposal(&fact)];
        assert_eq!(check_exit(None, arm, Some(&key), &actions).unwrap(), None);
        assert_eq!(check_exit(Some(&fact), arm, None, &actions).unwrap(), None);

        let mut changed = fact.clone();
        changed.disposal.binding.as_mut().unwrap().interface.version_hash.push_str("-changed");
        assert_ne!(changed.key(arm).unwrap(), key);
        assert_eq!(check_exit(Some(&changed), arm, Some(&key), &[disposal(&changed)]).unwrap(), None);

        for incomplete in [
            CleanupExit { release_syscall_contract: String::new(), ..fact.clone() },
            CleanupExit { release_provided_contract: "wrong-provided".into(), ..fact.clone() },
            CleanupExit { target: ("aarch64", "linux"), ..fact.clone() },
            CleanupExit { acquisition: ResolvedCall { binding: None, ..fact.acquisition.clone() },
                ..fact.clone() },
        ] {
            let key = incomplete.key(arm).unwrap();
            assert_eq!(check_exit(Some(&incomplete), arm, Some(&key), &[disposal(&incomplete)])
                .unwrap(), None);
        }
    }

    // This test models a receipt lookup for the single acquisition site. The
    // existing fact key scopes the edge to caller, arm, owner, target, and pins.
    fn checked_receipt_key(
        bound: &CleanupExit,
        acquisition_ordinal: usize,
        arm: ExitArm,
        disposals: &[Disposal<'_>],
        verifier_fingerprint: &str,
        projection_digest: &str,
    ) -> Result<Option<String>> {
        if acquisition_ordinal != 0 || verifier_fingerprint.is_empty() || projection_digest.is_empty() {
            return Ok(None);
        }
        let edge = bound.key(arm)?;
        if check_exit(Some(bound), arm, Some(&edge), disposals)?.is_none() {
            return Ok(None);
        }
        Ok(receipt_key_for_edge(&edge, acquisition_ordinal, verifier_fingerprint, projection_digest))
    }

    #[test]
    fn cleanup_receipt_identity_reuses_only_the_exact_checked_edge() {
        let fact = bound();
        let success = ExitArm::Success;
        let action = disposal(&fact);
        let key = |fact: &CleanupExit, arm, actions: &[Disposal<'_>]| {
            checked_receipt_key(fact, 0, arm, actions, "verifier", "projection").unwrap()
        };
        let original = key(&fact, success, &[action]).unwrap();
        assert_eq!(key(&fact, success, &[action]).as_deref(), Some(original.as_str()));
        let success_job = CleanupJob::prepare(
            &fact, &fact, success, &[action], "verifier", "projection",
        ).unwrap().unwrap();
        assert_eq!(success_job.receipt_key, original);
        assert!(success_job.solve_matching_receipt(None).unwrap().is_none());
        assert!(success_job.solve_matching_receipt(Some("stale")).unwrap().is_none());
        assert_eq!(success_job.solve_matching_receipt(Some(&original))
            .unwrap().unwrap().release_attempts, 1);
        let failure_key = key(&fact, ExitArm::Failure, &[]).unwrap();
        let failure_job = CleanupJob::prepare(
            &fact, &fact, ExitArm::Failure, &[], "verifier", "projection",
        ).unwrap().unwrap();
        assert_eq!(failure_job.receipt_key, failure_key);
        assert_eq!(failure_job.solve_matching_receipt(Some(&failure_key))
            .unwrap().unwrap().release_attempts, 0);
        assert_ne!(success_job.receipt_key, failure_job.receipt_key);

        // A moved owner has no eligible drop at the original binding.
        assert!(key(&fact, success, &[]).is_none());
        assert!(key(&fact, success, &[Disposal { owner: "moved", ..action }]).is_none());
        assert!(key(&fact, ExitArm::Failure, &[action]).is_none());
        assert!(checked_receipt_key(&fact, 1, success, &[action], "verifier", "projection")
            .unwrap().is_none());

        let mut wrong_target = fact.clone();
        wrong_target.target = ("aarch64", "linux");
        assert!(key(&wrong_target, success, &[disposal(&wrong_target)]).is_none());

        let mut other_caller = fact.clone();
        other_caller.caller.push_str("-changed");
        let mut other_owner = fact.clone();
        other_owner.owner_binding.push_str("-changed");
        let mut other_acquisition = fact.clone();
        other_acquisition.acquisition.callee_impl_hash.push_str("-changed");
        let mut other_disposal = fact.clone();
        other_disposal.disposal.binding.as_mut().unwrap().interface.version_hash.push_str("-changed");
        assert!(CleanupJob::prepare(&fact, &other_disposal, success, &[action],
            "verifier", "projection").unwrap().is_none());
        let mut other_release = fact.clone();
        other_release.release_syscall_contract.push_str("-changed");
        for changed in [other_caller, other_owner, other_acquisition, other_disposal, other_release] {
            assert_ne!(key(&changed, success, &[disposal(&changed)]).unwrap(), original);
        }

        for (verifier, inputs) in [("verifier-v2", "projection"), ("verifier", "projection-v2")] {
            assert_ne!(checked_receipt_key(&fact, 0, success, &[action], verifier, inputs)
                .unwrap().unwrap(), original);
        }
        for (verifier, inputs) in [("", "projection"), ("verifier", "")] {
            assert!(checked_receipt_key(&fact, 0, success, &[action], verifier, inputs)
                .unwrap().is_none());
        }
    }

}
