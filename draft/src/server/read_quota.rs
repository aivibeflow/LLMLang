//! In-memory ADR-057 bookkeeping for cumulative logical bytes delivered by reads.
//!
//! A ledger belongs to one trusted provider and one lifetime of each scope.
//! The provider reports exact terminal delivery, including bytes exposed with
//! an error. An interrupted wait or a request to cancel is not such a receipt.
//! Used by the hosted read executor and the server read_quota test target.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug)]
pub(super) struct Scope(Arc<ScopeLifetime>);

#[derive(Debug)]
struct ScopeLifetime {
    index: usize,
    closed: AtomicBool,
}

impl Scope {
    pub(super) fn same_lifetime(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    fn is_closed(&self) -> bool {
        self.0.closed.load(Ordering::Acquire)
    }
}

/// Owner-only retirement authority. A scope identity alone cannot revoke it.
pub(super) struct ScopeRetirement(Arc<ScopeLifetime>);

impl ScopeRetirement {
    /// Close this subtree without waiting on the ledger. Operations that
    /// already started retain their settlement rights.
    pub(super) fn retire(&self) {
        self.0.closed.store(true, Ordering::Release);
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
    Discarded,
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
    PartitionCapacity,
    PartitionNotOwned,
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

/// Cumulative results delivered by this mediated provider. A delivered EOF or
/// error is one operation even when it contributes no bytes.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct ReadTotals {
    pub(super) bytes: u64,
    pub(super) operations: u128,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct ReadObservation {
    pub(super) own: ReadTotals,
    pub(super) subtree: ReadTotals,
}

struct Read {
    maximum: u64,
    state: ReadState,
}

struct Account {
    scope: Scope,
    parent: Option<usize>,
    ceiling: u64,
    // Retain the scope kind after reclamation for checked, idempotent revocation.
    reserved: bool,
    // This inclusive observation excludes unused delegated capacity.
    usage: Usage,
    // Enforcement includes the full charge of each active partition below
    // this account and excludes a second charge for its contents.
    charged: u64,
    unsettled_reads: u128,
    own_deliveries: ReadTotals,
    subtree_operations: u128,
    reads: BTreeMap<u64, Read>,
}

impl Account {
    fn new(index: usize, parent: Option<usize>, ceiling: u64) -> Self {
        Self {
            scope: Scope(Arc::new(ScopeLifetime { index, closed: AtomicBool::new(false) })),
            parent,
            ceiling,
            reserved: false,
            usage: Usage { held: 0, spent: 0 },
            charged: 0,
            unsettled_reads: 0,
            own_deliveries: ReadTotals::default(),
            subtree_operations: 0,
            reads: BTreeMap::new(),
        }
    }
}

struct State {
    accounts: Vec<Account>,
    partitions: BTreeMap<usize, u64>,
    provider_violated_bound: bool,
}

impl State {
    fn index(&self, scope: &Scope) -> Result<usize, Error> {
        let index = scope.0.index;
        self.accounts
            .get(index)
            .filter(|account| account.scope.same_lifetime(scope))
            .map(|_| index)
            .ok_or(Error::ForeignScope)
    }

    fn ancestors(&self, leaf: usize) -> impl Iterator<Item = usize> + '_ {
        std::iter::successors(Some(leaf), |&index| self.accounts[index].parent)
    }

    fn charge_parent(&self, index: usize) -> Option<usize> {
        if self.partitions.contains_key(&index) {
            return None;
        }
        self.accounts[index].parent
    }

    fn can_charge(&self, leaf: usize, amount: u64) -> bool {
        std::iter::successors(Some(leaf), |&index| self.charge_parent(index)).all(|index| {
            let account = &self.accounts[index];
            amount <= account.ceiling - account.charged
        })
    }

    fn adjust_charge(&mut self, leaf: usize, adjust: impl Fn(u64) -> u64) {
        let mut ancestor = Some(leaf);
        while let Some(index) = ancestor {
            let charge = &mut self.accounts[index].charged;
            *charge = adjust(*charge);
            ancestor = self.charge_parent(index);
        }
    }

    fn reclaim_closed_partitions(&mut self) {
        // Descendant reservations shrink first, so enclosing partitions can
        // release newly proven unused capacity in the same transaction.
        let closed: Vec<_> = self.partitions.keys().rev().copied()
            .filter(|&index| self.is_closed(index))
            .collect();
        for index in closed {
            let (used, spent, unsettled, parent) = {
                let account = &self.accounts[index];
                (account.charged, account.usage.spent, account.unsettled_reads, account.parent.unwrap())
            };
            let unused = self.partitions[&index] - used;
            self.adjust_charge(parent, |charged| charged - unused);
            if unsettled == 0 && used == spent {
                // The enclosing charge already contains exactly the spend.
                // Retiring the partition transfers that spend in place.
                self.partitions.remove(&index);
            } else {
                self.partitions.insert(index, used);
            }
        }
    }

    fn is_closed(&self, leaf: usize) -> bool {
        self.ancestors(leaf).any(|index| self.accounts[index].scope.is_closed())
    }

    fn close(&mut self, index: usize) {
        let scope = &self.accounts[index].scope;
        ScopeRetirement(scope.0.clone()).retire();
        self.reclaim_closed_partitions();
    }

    fn settle(&mut self, leaf: usize, invocation: u64, terminal: ReadState) {
        let read = self.accounts[leaf].reads.get_mut(&invocation).unwrap();
        let maximum = read.maximum;
        read.state = terminal;

        let (delivered, operations) = match terminal {
            ReadState::Delivered(bytes) => (bytes, 1),
            _ => (0, 0),
        };
        let own = &mut self.accounts[leaf].own_deliveries;
        own.bytes += delivered;
        own.operations += operations;
        self.adjust_charge(leaf, |charged| charged - (maximum - delivered));

        let mut ancestor = Some(leaf);
        while let Some(index) = ancestor {
            let account = &mut self.accounts[index];
            account.usage.held -= maximum;
            account.usage.spent += delivered;
            account.unsettled_reads -= 1;
            account.subtree_operations += operations;
            ancestor = account.parent;
        }
        self.reclaim_closed_partitions();
    }
}

pub(super) struct Ledger {
    state: Mutex<State>,
}

/// Read-only access to one scope lifetime. Holding an observer keeps the
/// accounting records available when the issuer retires the scope.
pub(super) struct ReadDeliveryObserver {
    ledger: Arc<Ledger>,
    scope: Scope,
}

impl ReadDeliveryObserver {
    pub(super) fn observe(&self) -> ReadObservation {
        self.ledger.observe_deliveries(&self.scope).expect("observer owns its ledger scope")
    }
}

impl Ledger {
    pub(super) fn new(ceiling: u64) -> (Self, Scope) {
        let root = Account::new(0, None, ceiling);
        let scope = root.scope.clone();
        let state = State {
            accounts: vec![root],
            partitions: BTreeMap::new(),
            provider_violated_bound: false,
        };
        (Self { state: Mutex::new(state) }, scope)
    }

    pub(super) fn child(&self, parent: &Scope, ceiling: u64) -> Result<Scope, Error> {
        let mut state = self.state.lock().unwrap();
        let parent = state.index(parent)?;
        if state.is_closed(parent) {
            return Err(Error::ClosedScope);
        }
        let ceiling = ceiling.min(state.accounts[parent].ceiling);
        let child = Account::new(state.accounts.len(), Some(parent), ceiling);
        let scope = child.scope.clone();
        state.accounts.push(child);
        Ok(scope)
    }

    /// Reserve a distinct child lifetime without sharing its capacity with
    /// siblings. Partition admission and its enclosing debit are atomic.
    pub(super) fn partition(&self, parent: &Scope, capacity: u64) -> Result<Scope, Error> {
        let mut state = self.state.lock().unwrap();
        let parent = state.index(parent)?;
        if state.provider_violated_bound {
            return Err(Error::ProviderViolation);
        }
        state.reclaim_closed_partitions();
        if state.is_closed(parent) {
            return Err(Error::ClosedScope);
        }
        if !state.can_charge(parent, capacity) {
            return Err(Error::PartitionCapacity);
        }

        let index = state.accounts.len();
        let mut child = Account::new(index, Some(parent), capacity);
        child.reserved = true;
        let scope = child.scope.clone();
        state.adjust_charge(parent, |charged| charged + capacity);
        state.accounts.push(child);
        state.partitions.insert(index, capacity);
        Ok(scope)
    }

    pub(super) fn owns_scope(&self, scope: &Scope) -> bool {
        self.state.lock().unwrap().index(scope).is_ok()
    }

    pub(super) fn retirement(&self, scope: &Scope) -> Result<ScopeRetirement, Error> {
        self.state.lock().unwrap().index(scope)?;
        Ok(ScopeRetirement(scope.0.clone()))
    }

    pub(super) fn observe(&self, scope: &Scope) -> Result<Usage, Error> {
        let state = self.state.lock().unwrap();
        Ok(state.accounts[state.index(scope)?].usage)
    }

    /// Read holds and settled operation count at the same linearization point.
    pub(super) fn snapshot(&self, scope: &Scope) -> Result<(Usage, u128), Error> {
        let state = self.state.lock().unwrap();
        let account = &state.accounts[state.index(scope)?];
        Ok((account.usage, account.subtree_operations))
    }

    pub(super) fn delivery_observer(
        self: &Arc<Self>,
        scope: &Scope,
    ) -> Result<ReadDeliveryObserver, Error> {
        self.state.lock().unwrap().index(scope)?;
        Ok(ReadDeliveryObserver { ledger: self.clone(), scope: scope.clone() })
    }

    /// Observe this scope's lifetime totals at one ledger snapshot. Pending or
    /// discarded results and raw reads contribute neither bytes nor operations.
    pub(super) fn observe_deliveries(&self, scope: &Scope) -> Result<ReadObservation, Error> {
        let state = self.state.lock().unwrap();
        let account = &state.accounts[state.index(scope)?];
        Ok(ReadObservation {
            own: account.own_deliveries,
            subtree: ReadTotals {
                bytes: account.usage.spent,
                operations: account.subtree_operations,
            },
        })
    }

    pub(super) fn check_scope_open(&self, scope: &Scope) -> Result<(), Error> {
        let state = self.state.lock().unwrap();
        let leaf = state.index(scope)?;
        if state.provider_violated_bound {
            return Err(Error::ProviderViolation);
        }
        if state.is_closed(leaf) {
            return Err(Error::ClosedScope);
        }
        Ok(())
    }

    /// Close admissions and starts in this subtree while retaining all holds.
    pub(super) fn close(&self, scope: &Scope) -> Result<(), Error> {
        let mut state = self.state.lock().unwrap();
        let index = state.index(scope)?;
        state.close(index);
        Ok(())
    }

    /// Revoke exactly the reserved child this parent issued. The child scope
    /// identity survives retirement, so retries cannot target a replacement.
    pub(super) fn revoke_partition(&self, parent: &Scope, child: &Scope) -> Result<(), Error> {
        let mut state = self.state.lock().unwrap();
        let parent = state.index(parent)?;
        let child = state.index(child)?;
        let account = &state.accounts[child];
        if account.parent != Some(parent) || !account.reserved {
            return Err(Error::PartitionNotOwned);
        }
        state.close(child);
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

        state.reclaim_closed_partitions();
        let outcome = if state.provider_violated_bound {
            ReadState::Denied(Denial::ProviderViolation)
        } else if state.is_closed(leaf) {
            ReadState::Denied(Denial::ClosedScope)
        } else if !state.can_charge(leaf, maximum) {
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

        state.adjust_charge(leaf, |charged| charged + maximum);
        let mut ancestor = Some(leaf);
        while let Some(index) = ancestor {
            let account = &mut state.accounts[index];
            account.usage.held += maximum;
            account.unsettled_reads += 1;
            ancestor = account.parent;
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
        if state.is_closed(leaf) {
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
            ReadState::Held => state.settle(leaf, invocation, ReadState::NeverStarted),
            ReadState::NeverStarted => (),
            other => return Err(Error::InvalidTransition(other)),
        }
        Ok(())
    }

    /// Commit exactly one delivered API result and its visible bytes.
    pub(super) fn confirm(&self, running: &RunningRead, delivered: u64) -> Result<(), Error> {
        self.finish(running, Some(delivered))
    }

    /// Resolve a matching terminal result whose bytes were never delivered.
    pub(super) fn discard(&self, running: &RunningRead) -> Result<(), Error> {
        self.finish(running, None)
    }

    fn finish(&self, running: &RunningRead, delivered: Option<u64>) -> Result<(), Error> {
        let mut state = self.state.lock().unwrap();
        let leaf = state.index(&running.scope)?;
        let invocation = running.invocation;
        let read = state.accounts[leaf].reads.get_mut(&invocation).unwrap();
        let terminal = match delivered {
            Some(bytes) if bytes > read.maximum => ReadState::ProviderViolation(bytes),
            Some(bytes) => ReadState::Delivered(bytes),
            None => ReadState::Discarded,
        };
        let violation = matches!(terminal, ReadState::ProviderViolation(_));
        match read.state {
            ReadState::Running if violation => {
                read.state = terminal;
                state.provider_violated_bound = true;
                Err(Error::ProviderViolation)
            }
            ReadState::Running => {
                state.settle(leaf, invocation, terminal);
                Ok(())
            }
            previous if previous == terminal && violation => Err(Error::ProviderViolation),
            previous if previous == terminal => Ok(()),
            ReadState::Delivered(_) | ReadState::Discarded | ReadState::ProviderViolation(_) => {
                Err(Error::ConflictingReceipt)
            }
            other => Err(Error::InvalidTransition(other)),
        }
    }
}
