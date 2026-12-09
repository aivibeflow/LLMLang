//! Private checker states for one prepared worker mapping and its kernel TID.
//!
//! The input is an already admitted, initialized mapping owner. The package
//! boundary cannot issue that owner yet: native_resource and syscall_contracts
//! admit descriptor effects, and an mmap result is still an address word.
//! Clone and clear-TID observations below are inputs from the trusted boundary.

use super::{Binding, Checker, Error, Resource};
use crate::native::{Target, LINUX_X86_64};
use std::{cell::Cell, rc::Rc};

include!("../../worker_mapping_layout.rs");

#[path = "worker_mapping_descriptor.rs"]
mod worker_mapping_descriptor;

const MAPPING_KIND: &str = "PreparedWorkerMapping";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stage {
    Prepared(usize),
    Live(usize),
}

#[derive(Debug)]
struct PreparedTid<'a> {
    owner: &'a str,
    resource: Resource,
    issuer: Rc<Cell<usize>>,
    epoch: usize,
}

#[derive(Debug)]
struct LiveTid<'a>(PreparedTid<'a>);

// These are admitted control-flow outcomes. A scalar return value is not
// authority to restore the owner or consume a live mapping.
enum CloneOutcome {
    Started,
    Failed,
}

#[derive(Debug)]
enum Launch<'a> {
    Live(LiveTid<'a>),
    Restored,
}

struct ClearedTid {
    issuer: Rc<Cell<usize>>,
    resource: Resource,
    epoch: usize,
}

impl<'a> PreparedTid<'a> {
    fn issue(checker: &mut Checker<'a>, owner: &'a str, target: Target<'_>) -> Result<Self, Error> {
        if target != LINUX_X86_64 {
            return Err(Error::WrongWorkerCapability);
        }
        let (scope, resource) = checker.unloaned_owner(owner)?;
        if resource.kind != MAPPING_KIND {
            return Err(Error::WrongResourceKind);
        }
        let issuer = Rc::clone(&checker.next_worker_epoch);
        let epoch = issuer.get();
        issuer.set(epoch.checked_add(1).ok_or(Error::WrongWorkerCapability)?);
        checker.scopes[scope].set(owner, Binding::WorkerTid(resource, Stage::Prepared(epoch)));
        Ok(Self { owner, resource, issuer, epoch })
    }

    fn exact_scope(&self, checker: &Checker<'_>, stage: Stage) -> Result<usize, Error> {
        if !Rc::ptr_eq(&self.issuer, &checker.next_worker_epoch) {
            return Err(Error::WrongWorkerCapability);
        }
        let (scope, binding) = checker.resolve(self.owner)?;
        if binding != Binding::WorkerTid(self.resource, stage) {
            return Err(Error::WrongWorkerCapability);
        }
        Ok(scope)
    }

    fn launch(self, checker: &mut Checker<'a>, outcome: CloneOutcome) -> Result<Launch<'a>, Error> {
        let scope = self.exact_scope(checker, Stage::Prepared(self.epoch))?;
        let owner = self.owner;
        let (binding, result) = match outcome {
            CloneOutcome::Started => (
                Binding::WorkerTid(self.resource, Stage::Live(self.epoch)),
                Launch::Live(LiveTid(self)),
            ),
            CloneOutcome::Failed => (Binding::Owner(self.resource), Launch::Restored),
        };
        checker.scopes[scope].set(owner, binding);
        Ok(result)
    }
}

impl LiveTid<'_> {
    fn consume_after_clear(&self, checker: &mut Checker<'_>, clear: &ClearedTid) -> Result<(), Error> {
        let lease = &self.0;
        if !Rc::ptr_eq(&lease.issuer, &clear.issuer) || lease.epoch != clear.epoch
            || lease.resource != clear.resource
        {
            return Err(Error::WrongWorkerCapability);
        }
        let scope = lease.exact_scope(checker, Stage::Live(lease.epoch))?;
        checker.scopes[scope].set(lease.owner, Binding::Consumed);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_resource::affine::{AcquisitionOutcome, AdmittedAcquisition};
    use llmlang_spg::structure::ReceiverMode;

    fn admitted_mapping(checker: &mut Checker<'_>, owner: &'static str) {
        // Model the private fact that an eventual checked mapping boundary
        // would supply. The source syscall does not mint this fact today.
        checker.acquire(&AdmittedAcquisition { kind: MAPPING_KIND },
            AcquisitionOutcome::Acquired(owner)).unwrap();
    }

    fn observed_kernel_clear(live: &LiveTid<'_>) -> ClearedTid {
        // No conversion from a source integer or AtomicRef produces this input.
        ClearedTid {
            issuer: Rc::clone(&live.0.issuer),
            resource: live.0.resource,
            epoch: live.0.epoch,
        }
    }

    #[test]
    fn issues_only_for_an_exclusive_mapping_owner_on_linux_x86_64() {
        let mut checker = Checker::default();
        checker.enter_scope();
        assert_eq!(PreparedTid::issue(&mut checker, "4096", LINUX_X86_64)
            .unwrap_err(), Error::UnknownBinding);
        checker.acquire(&AdmittedAcquisition { kind: "LinuxFileDescriptor" },
            AcquisitionOutcome::Acquired("fd")).unwrap();
        assert_eq!(PreparedTid::issue(&mut checker, "fd", LINUX_X86_64)
            .unwrap_err(), Error::WrongResourceKind);
        admitted_mapping(&mut checker, "mapping");
        assert_eq!(PreparedTid::issue(&mut checker, "mapping", ("aarch64", "linux"))
            .unwrap_err(), Error::WrongWorkerCapability);
        checker.enter_scope();
        checker.borrow("mapping", "alias", ReceiverMode::Shared).unwrap();
        assert_eq!(PreparedTid::issue(&mut checker, "alias", LINUX_X86_64)
            .unwrap_err(), Error::LoanIsNotOwner);
        assert_eq!(PreparedTid::issue(&mut checker, "mapping", LINUX_X86_64)
            .unwrap_err(), Error::ConflictingLoan);
        checker.exit_scope().unwrap();
        PreparedTid::issue(&mut checker, "mapping", LINUX_X86_64).unwrap();
        assert_eq!(checker.use_binding("mapping"), Err(Error::Unavailable));
    }

    #[test]
    fn failed_clone_restores_the_same_owner_and_success_waits_for_exact_clear() {
        let mut checker = Checker::default();
        checker.enter_scope();
        admitted_mapping(&mut checker, "mapping");
        let resource = checker.use_binding("mapping").unwrap();
        let prepared = PreparedTid::issue(&mut checker, "mapping", LINUX_X86_64).unwrap();
        assert!(matches!(prepared.launch(&mut checker, CloneOutcome::Failed).unwrap(), Launch::Restored));
        assert_eq!(checker.use_binding("mapping"), Ok(resource));

        let prepared = PreparedTid::issue(&mut checker, "mapping", LINUX_X86_64).unwrap();
        let Launch::Live(live) = prepared.launch(&mut checker, CloneOutcome::Started).unwrap()
            else { panic!("successful launch must transfer the owner") };
        assert_eq!(checker.move_to("mapping", "alias"), Err(Error::Unavailable));
        assert_eq!(checker.borrow("mapping", "alias", ReceiverMode::Shared), Err(Error::Unavailable));
        assert_eq!(checker.consume("mapping", MAPPING_KIND), Err(Error::Unavailable));
        assert!(matches!(checker.exit_scope(), Err(Error::OutstandingOwners(_))));

        let mut clear = observed_kernel_clear(&live);
        clear.epoch -= 1;
        assert_eq!(live.consume_after_clear(&mut checker, &clear), Err(Error::WrongWorkerCapability));
        let clear = observed_kernel_clear(&live);
        live.consume_after_clear(&mut checker, &clear).unwrap();
        assert_eq!(PreparedTid::issue(&mut checker, "mapping", LINUX_X86_64)
            .unwrap_err(), Error::Unavailable);
        assert_eq!(live.consume_after_clear(&mut checker, &clear), Err(Error::WrongWorkerCapability));
        checker.exit_scope().unwrap();
    }

    #[test]
    fn a_clear_from_another_owner_or_another_checker_cannot_consume_this_owner() {
        let mut checker = Checker::default();
        checker.enter_scope();
        admitted_mapping(&mut checker, "mapping");
        admitted_mapping(&mut checker, "other");
        let prepared = PreparedTid::issue(&mut checker, "mapping", LINUX_X86_64).unwrap();
        let Launch::Live(live) = prepared.launch(&mut checker, CloneOutcome::Started).unwrap()
            else { panic!("live mapping expected") };
        let other = PreparedTid::issue(&mut checker, "other", LINUX_X86_64).unwrap();
        let Launch::Live(other) = other.launch(&mut checker, CloneOutcome::Started).unwrap()
            else { panic!("other live mapping expected") };
        let clear = observed_kernel_clear(&other);
        assert_eq!(live.consume_after_clear(&mut checker, &clear), Err(Error::WrongWorkerCapability));

        let mut unrelated = Checker::default();
        unrelated.enter_scope();
        admitted_mapping(&mut unrelated, "mapping");
        let prepared = PreparedTid::issue(&mut unrelated, "mapping", LINUX_X86_64).unwrap();
        let Launch::Live(unrelated_live) = prepared.launch(&mut unrelated, CloneOutcome::Started).unwrap()
            else { panic!("unrelated live mapping expected") };
        let clear = observed_kernel_clear(&unrelated_live);
        assert_eq!(clear.resource, live.0.resource);
        assert_eq!(clear.epoch, live.0.epoch);
        assert_eq!(live.consume_after_clear(&mut checker, &clear), Err(Error::WrongWorkerCapability));
    }
}
