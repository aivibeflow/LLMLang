//! In-memory ADR-057 bookkeeping for cumulative logical bytes delivered by reads.
//!
//! A ledger belongs to one trusted provider and one lifetime of each scope.
//! The provider reports exact terminal delivery, including bytes exposed with
//! an error. An interrupted wait or a request to cancel is not such a receipt.
//! This module is exercised by the server's read_quota test target.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug)]
pub(super) struct Scope(Arc<usize>);

impl Scope {
    pub(super) fn same_lifetime(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

#[derive(Debug)]
pub(super) struct Reservation {
    scope: Scope,
    invocation: u64,
}

/// Issued once, before the provider can start the read.
#[derive(Debug)]
pub(super) struct RunningRead {
    scope: Scope,
    invocation: u64,
    pub(super) maximum: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ReadState {
    Held,
    Running,
    NeverStarted,
    Delivered(u64),
    ProviderViolation(u64),
    Denied(Denial),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Denial {
    ClosedScope,
    Capacity,
    ProviderViolation,
}

#[derive(Debug)]
pub(super) enum Admission {
    Granted(Reservation),
    Recorded(ReadState),
}

#[derive(Debug, Eq, PartialEq)]
pub(super) enum Error {
    ForeignScope,
    ClosedScope,
    ConflictingRequest,
    ConflictingReceipt,
    InvalidTransition(ReadState),
    ProviderViolation,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Usage {
    pub(super) held: u64,
    pub(super) spent: u64,
}

struct Read {
    maximum: u64,
    state: ReadState,
}

struct Account {
    scope: Scope,
    parent: Option<usize>,
    ceiling: u64,
    usage: Usage,
    closed: bool,
    reads: BTreeMap<u64, Read>,
}

impl Account {
    fn new(index: usize, parent: Option<usize>, ceiling: u64) -> Self {
        Self {
            scope: Scope(Arc::new(index)),
            parent,
            ceiling,
            usage: Usage { held: 0, spent: 0 },
            closed: false,
            reads: BTreeMap::new(),
        }
    }
}

struct State {
    accounts: Vec<Account>,
    provider_violated_bound: bool,
}

impl State {
    fn index(&self, scope: &Scope) -> Result<usize, Error> {
        let index = *scope.0;
        self.accounts
            .get(index)
            .filter(|account| account.scope.same_lifetime(scope))
            .map(|_| index)
            .ok_or(Error::ForeignScope)
    }

    fn ancestors(&self, leaf: usize) -> impl Iterator<Item = usize> + '_ {
        std::iter::successors(Some(leaf), |&index| self.accounts[index].parent)
    }

    fn is_closed(&self, leaf: usize) -> bool {
        self.ancestors(leaf).any(|index| self.accounts[index].closed)
    }

    fn settle(&mut self, leaf: usize, invocation: u64, terminal: ReadState, delivered: u64) {
        let read = self.accounts[leaf].reads.get_mut(&invocation).unwrap();
        let maximum = read.maximum;
        read.state = terminal;

        let mut ancestor = Some(leaf);
        while let Some(index) = ancestor {
            let account = &mut self.accounts[index];
            account.usage.held -= maximum;
            account.usage.spent += delivered;
            ancestor = account.parent;
        }
    }
}

pub(super) struct Ledger {
    state: Mutex<State>,
    retired: AtomicBool,
}

impl Ledger {
    pub(super) fn new(ceiling: u64) -> (Self, Scope) {
        let root = Account::new(0, None, ceiling);
        let scope = root.scope.clone();
        let state = State {
            accounts: vec![root],
            provider_violated_bound: false,
        };
        (Self { state: Mutex::new(state), retired: AtomicBool::new(false) }, scope)
    }

    /// Retire this provider's private root during owner cleanup. Taking no
    /// ledger lock keeps cleanup independent of an in-flight receipt.
    pub(super) fn retire(&self) {
        self.retired.store(true, Ordering::Release);
    }

    fn is_closed(&self, state: &State, leaf: usize) -> bool {
        state.is_closed(leaf) || self.retired.load(Ordering::Acquire)
    }

    pub(super) fn child(&self, parent: &Scope, ceiling: u64) -> Result<Scope, Error> {
        let mut state = self.state.lock().unwrap();
        let parent = state.index(parent)?;
        if self.is_closed(&state, parent) {
            return Err(Error::ClosedScope);
        }
        let child = Account::new(state.accounts.len(), Some(parent), ceiling);
        let scope = child.scope.clone();
        state.accounts.push(child);
        Ok(scope)
    }

    pub(super) fn observe(&self, scope: &Scope) -> Result<Usage, Error> {
        let state = self.state.lock().unwrap();
        Ok(state.accounts[state.index(scope)?].usage)
    }

    pub(super) fn check_scope_open(&self, scope: &Scope) -> Result<(), Error> {
        let state = self.state.lock().unwrap();
        let leaf = state.index(scope)?;
        if state.provider_violated_bound {
            return Err(Error::ProviderViolation);
        }
        if self.is_closed(&state, leaf) {
            return Err(Error::ClosedScope);
        }
        Ok(())
    }

    /// Close admissions and starts in this subtree while retaining all holds.
    pub(super) fn close(&self, scope: &Scope) -> Result<(), Error> {
        let mut state = self.state.lock().unwrap();
        let leaf = state.index(scope)?;
        state.accounts[leaf].closed = true;
        Ok(())
    }

    /// The caller supplies a unique invocation ID within the scope. Retrying
    /// that request returns its recorded state without issuing another right.
    pub(super) fn reserve(
        &self,
        scope: &Scope,
        invocation: u64,
        maximum: u64,
    ) -> Result<Admission, Error> {
        let mut state = self.state.lock().unwrap();
        let leaf = state.index(scope)?;
        if let Some(read) = state.accounts[leaf].reads.get(&invocation) {
            if read.maximum != maximum {
                return Err(Error::ConflictingRequest);
            }
            return Ok(Admission::Recorded(read.state));
        }

        let path: Vec<_> = state.ancestors(leaf).collect();
        let outcome = if state.provider_violated_bound {
            ReadState::Denied(Denial::ProviderViolation)
        } else if self.is_closed(&state, leaf) {
            ReadState::Denied(Denial::ClosedScope)
        } else if path.iter().any(|&index| {
            let account = &state.accounts[index];
            maximum > account.ceiling - account.usage.spent - account.usage.held
        }) {
            ReadState::Denied(Denial::Capacity)
        } else {
            ReadState::Held
        };
        state.accounts[leaf].reads.insert(
            invocation,
            Read {
                maximum,
                state: outcome,
            },
        );
        if outcome != ReadState::Held {
            return Ok(Admission::Recorded(outcome));
        }

        for index in path {
            state.accounts[index].usage.held += maximum;
        }
        Ok(Admission::Granted(Reservation {
            scope: scope.clone(),
            invocation,
        }))
    }

    pub(super) fn start(&self, reservation: &Reservation) -> Result<RunningRead, Error> {
        let mut state = self.state.lock().unwrap();
        let leaf = state.index(&reservation.scope)?;
        if state.provider_violated_bound {
            return Err(Error::ProviderViolation);
        }
        if self.is_closed(&state, leaf) {
            return Err(Error::ClosedScope);
        }
        let read = state.accounts[leaf]
            .reads
            .get_mut(&reservation.invocation)
            .unwrap();
        if read.state != ReadState::Held {
            return Err(Error::InvalidTransition(read.state));
        }
        read.state = ReadState::Running;
        Ok(RunningRead {
            scope: reservation.scope.clone(),
            invocation: reservation.invocation,
            maximum: read.maximum,
        })
    }

    /// The ledger can prove no read started only while the start right is held.
    pub(super) fn abandon(&self, reservation: &Reservation) -> Result<(), Error> {
        let mut state = self.state.lock().unwrap();
        let leaf = state.index(&reservation.scope)?;
        let invocation = reservation.invocation;
        match state.accounts[leaf].reads[&invocation].state {
            ReadState::Held => state.settle(leaf, invocation, ReadState::NeverStarted, 0),
            ReadState::NeverStarted => (),
            other => return Err(Error::InvalidTransition(other)),
        }
        Ok(())
    }

    /// Commit only the bytes actually delivered on a matching terminal result.
    /// A conflicting count leaves the original disposition and balances intact.
    pub(super) fn confirm(&self, running: &RunningRead, delivered: u64) -> Result<(), Error> {
        let mut state = self.state.lock().unwrap();
        let leaf = state.index(&running.scope)?;
        let invocation = running.invocation;
        let read = state.accounts[leaf].reads.get_mut(&invocation).unwrap();
        match read.state {
            ReadState::Running if delivered <= read.maximum => {
                state.settle(leaf, invocation, ReadState::Delivered(delivered), delivered);
                Ok(())
            }
            ReadState::Running => {
                read.state = ReadState::ProviderViolation(delivered);
                state.provider_violated_bound = true;
                Err(Error::ProviderViolation)
            }
            ReadState::Delivered(previous) if previous == delivered => Ok(()),
            ReadState::ProviderViolation(previous) if previous == delivered => {
                Err(Error::ProviderViolation)
            }
            ReadState::Delivered(_) | ReadState::ProviderViolation(_) => {
                Err(Error::ConflictingReceipt)
            }
            other => Err(Error::InvalidTransition(other)),
        }
    }
}
