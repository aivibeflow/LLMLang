//! Hosted fixture for explicit handoff between existing managed tasks.
//! The test host supplies the scope and resource disposition evidence.

use super::{Acquisition, CleanupAttempt, Error as LedgerError, Lease, LeaseLedger, Scope};
use crate::managed_executor::{task_current_cancel_requested, TaskCompletion};
use std::sync::Arc;

#[derive(Debug, Eq, PartialEq)]
pub(crate) enum Error {
    Ledger(LedgerError),
    WrongTask,
    WrongScope,
    Cancelled,
    OfferPending,
    NoOffer,
    NoResource,
}

#[derive(Clone)]
pub(crate) struct TaskScope<'a> {
    ledger: &'a LeaseLedger,
    scope: Scope,
    task: TaskCompletion,
}

impl<'a> TaskScope<'a> {
    pub(crate) fn bind(ledger: &'a LeaseLedger, scope: &Scope, task: TaskCompletion) -> Result<Self, Error> {
        let binding = Self { ledger, scope: scope.clone(), task };
        binding.check_new_action()?;
        ledger.claimed(scope).map_err(Error::Ledger)?;
        Ok(binding)
    }

    fn check_current(&self) -> Result<(), Error> {
        if self.task.matches_current_task() == Some(true) {
            Ok(())
        } else {
            Err(Error::WrongTask)
        }
    }

    fn check_new_action(&self) -> Result<(), Error> {
        self.check_current()?;
        if task_current_cancel_requested() == Some(true) {
            return Err(Error::Cancelled);
        }
        Ok(())
    }
}

pub(crate) struct ManagedLease<'a, R> {
    owner: TaskScope<'a>,
    lease: Lease,
    resource: Option<R>,
    offered_to: Option<TaskScope<'a>>,
}

impl<'a, R> ManagedLease<'a, R> {
    pub(crate) fn acquired(owner: &TaskScope<'a>, acquisition: &Acquisition, resource: R)
        -> Result<Self, (R, Error)>
    {
        let settle = || {
            // A started acquisition retains its settlement right during cleanup.
            owner.check_current()?;
            if !Arc::ptr_eq(&owner.scope.0, &acquisition.0.scope.0) {
                return Err(Error::WrongScope);
            }
            owner.ledger.acquired(acquisition).map_err(Error::Ledger)
        };
        match settle() {
            Ok(lease) => Ok(Self { owner: owner.clone(), lease, resource: Some(resource), offered_to: None }),
            Err(error) => Err((resource, error)),
        }
    }

    pub(crate) fn is_current_owner(&self) -> bool {
        self.owner.check_current().is_ok()
    }

    pub(crate) fn with_resource<T>(&mut self, use_resource: impl FnOnce(&mut R) -> T) -> Result<T, Error> {
        self.owner.check_current()?;
        self.resource.as_mut().map(use_resource).ok_or(Error::NoResource)
    }

    pub(crate) fn offer(&mut self, recipient: &TaskScope<'a>) -> Result<(), Error> {
        self.owner.check_new_action()?;
        if self.resource.is_none() {
            return Err(Error::NoResource);
        }
        if !std::ptr::eq(self.owner.ledger, recipient.ledger) {
            return Err(Error::WrongScope);
        }
        if self.offered_to.is_some() {
            return Err(Error::OfferPending);
        }
        self.offered_to = Some(recipient.clone());
        Ok(())
    }

    /// Only the offered recipient may accept. On failure the original owner
    /// still has the resource and the only current cleanup right.
    pub(crate) fn accept(&mut self) -> Result<Lease, Error> {
        let recipient = self.offered_to.as_ref().ok_or(Error::NoOffer)?;
        recipient.check_new_action()?;
        let lease = self.owner.ledger.transfer(&self.lease, &recipient.scope).map_err(Error::Ledger)?;
        self.owner = self.offered_to.take().unwrap();
        Ok(std::mem::replace(&mut self.lease, lease))
    }

    /// The cancelled owner can start cleanup in its terminal task context.
    pub(crate) fn begin_cleanup(&mut self) -> Result<CleanupAttempt<R>, Error> {
        self.owner.check_current()?;
        let resource = self.resource.take().ok_or(Error::NoResource)?;
        match self.owner.ledger.begin_cleanup(&self.lease, resource) {
            Ok(attempt) => {
                self.offered_to = None;
                Ok(attempt)
            }
            Err((resource, error)) => {
                self.resource = Some(resource);
                Err(Error::Ledger(error))
            }
        }
    }
}
