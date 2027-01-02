//! ADR-057 quota settlement at logical result delivery.
//! Internal provider entry points. Public reads continue to use their existing provider.

use super::read_quota::{
    self, Admission, Ledger, ReadState, Reservation, RunningRead, Scope, ScopeRetirement,
};
use std::io::ErrorKind;
use std::sync::{Arc, Mutex, Weak};

#[derive(Debug, Eq, PartialEq)]
pub(super) struct PartialReadError {
    pub(super) cause: ErrorKind,
    pub(super) prefix: Vec<u8>,
}

pub(super) type ReadResult = Result<Vec<u8>, PartialReadError>;

#[derive(Debug, Eq, PartialEq)]
pub(super) enum Error {
    Quota(read_quota::Error),
    Recorded(ReadState),
    ScopeUnavailable,
    ScopeMismatch,
    ScopeUnauthorized,
    ForeignReceipt,
    ConflictingReceipt,
    OversizedResult,
    WaiterFinished,
    #[cfg(all(test, llmlang_managed_read_fixture))]
    OffloadUnavailable,
}

enum Phase {
    Waiting,
    Detached,
    Ready(Arc<ReadResult>),
    Finished(Weak<ReadResult>),
}

struct Operation {
    ledger: Arc<Ledger>,
    running: RunningRead,
    phase: Mutex<Phase>,
}

impl Operation {
    // The phase lock serializes the sole settlement on this running token.
    fn finish(&self, phase: &mut Phase, result: &Arc<ReadResult>, delivered: Option<u64>) {
        match delivered {
            Some(bytes) => self.ledger.confirm(&self.running, bytes),
            None => self.ledger.discard(&self.running),
        }.expect("the operation owns an unsettled read and a checked result");
        *phase = Phase::Finished(Arc::downgrade(result));
    }
}

pub(super) struct ReadWaiter(Arc<Operation>);
pub(super) struct ReadCompletion(Arc<Operation>);

pub(super) struct TerminalReceipt {
    operation: Weak<Operation>,
    result: Arc<ReadResult>,
}

/// Admit before handing the start right to the trusted provider. The provider
/// can finish inline or retain its completion handle independently.
pub(super) fn read(
    ledger: &Arc<Ledger>,
    scope: &Scope,
    invocation: u64,
    maximum: usize,
    submit: impl FnOnce(ReadCompletion),
) -> Result<ReadWaiter, Error> {
    let running = admit(ledger, scope, invocation, maximum)?;
    let (waiter, completion) = operation(ledger, running);
    submit(completion);
    Ok(waiter)
}

fn operation(ledger: &Arc<Ledger>, running: RunningRead) -> (ReadWaiter, ReadCompletion) {
    let operation = Arc::new(Operation {
        ledger: ledger.clone(),
        running,
        phase: Mutex::new(Phase::Waiting),
    });
    (ReadWaiter(operation.clone()), ReadCompletion(operation))
}

fn admit(
    ledger: &Ledger,
    scope: &Scope,
    invocation: u64,
    maximum: usize,
) -> Result<RunningRead, Error> {
    start_reserved(ledger, reserve(ledger, scope, invocation, maximum)?)
}

fn reserve(
    ledger: &Ledger,
    scope: &Scope,
    invocation: u64,
    maximum: usize,
) -> Result<Reservation, Error> {
    match ledger.reserve(scope, invocation, maximum as u64).map_err(Error::Quota)? {
        Admission::Granted(reservation) => Ok(reservation),
        Admission::Recorded(state) => Err(Error::Recorded(state)),
    }
}

fn start_reserved(ledger: &Ledger, reservation: Reservation) -> Result<RunningRead, Error> {
    match ledger.start(&reservation) {
        Ok(running) => Ok(running),
        Err(error) => {
            ledger.abandon(&reservation).map_err(Error::Quota)?;
            Err(Error::Quota(error))
        }
    }
}

/// Holding a queued job reserves its whole path. Dropping the job before it
/// reaches the worker proves the provider never received the start right.
pub(super) struct QueuedRead {
    ledger: Arc<Ledger>,
    reservation: Option<Reservation>,
}

impl QueuedRead {
    pub(super) fn new(
        ledger: &Arc<Ledger>,
        scope: &Scope,
        invocation: u64,
        maximum: usize,
    ) -> Result<Self, Error> {
        let reservation = reserve(ledger, scope, invocation, maximum)?;
        Ok(Self { ledger: ledger.clone(), reservation: Some(reservation) })
    }

    pub(super) fn run(self, provider: impl FnOnce() -> ReadResult) -> Result<ReadWaiter, Error> {
        self.run_with_receipt(provider).map(|(waiter, _, _)| waiter)
    }

    /// Preserve the exact terminal capability for a retry at the owner boundary.
    pub(super) fn run_with_receipt(
        mut self, provider: impl FnOnce() -> ReadResult,
    ) -> Result<(ReadWaiter, ReadCompletion, TerminalReceipt), Error> {
        let running = start_reserved(&self.ledger, self.reservation.take().unwrap())?;
        let (waiter, completion) = operation(&self.ledger, running);
        let receipt = completion.terminal(provider());
        let delivered = result_len(&receipt.result);
        if delivered > completion.maximum() {
            // A typed provider result outside its bound disables admission.
            // Keep the hold because the provider's strict guarantee failed.
            assert_eq!(
                self.ledger.confirm(&completion.0.running, delivered),
                Err(read_quota::Error::ProviderViolation),
            );
            return Err(Error::OversizedResult);
        }
        completion.complete(&receipt)?;
        Ok((waiter, completion, receipt))
    }
}

impl Drop for QueuedRead {
    fn drop(&mut self) {
        if let Some(reservation) = self.reservation.take() {
            self.ledger.abandon(&reservation).expect("queued read owns its unstarted reservation");
        }
    }
}

#[derive(Debug, Eq, PartialEq)]
pub(super) struct ReadProgressError<E> {
    pub(super) cause: E,
    pub(super) transferred: usize,
}

/// Host authority for one synchronous provider and its private scope lifetime.
/// The executor can retain the profile without receiving issuance authority.
pub(super) struct SyncReadIssuer {
    ledger: Arc<Ledger>,
    scope: Scope,
    retirement: ScopeRetirement,
}

/// An opaque authorization for this provider's cumulative logical read bytes.
pub(super) struct SyncReadGrant {
    scope: Scope,
}

pub(super) struct SyncReadProfile<P> {
    ledger: Arc<Ledger>,
    provider: P,
}

impl SyncReadIssuer {
    fn new(ledger: Arc<Ledger>, scope: Scope) -> Self {
        let retirement = ledger.retirement(&scope).expect("issuer owns its ledger scope");
        Self { ledger, scope, retirement }
    }

    pub(super) fn scope(&self) -> &Scope {
        &self.scope
    }

    pub(super) fn issue(&self, scope: &Scope) -> Result<SyncReadGrant, Error> {
        if !self.scope.same_lifetime(scope) {
            return Err(Error::ScopeMismatch);
        }
        self.ledger.check_scope_open(scope).map_err(Error::Quota)?;
        Ok(SyncReadGrant { scope: self.scope.clone() })
    }

    /// Give a child owner a local ceiling within this provider's shared budget.
    /// The child may narrow its own subtree but cannot issue a grant for a peer.
    pub(super) fn shared_child(&self, ceiling: u64) -> Result<Self, Error> {
        let scope = self.ledger.child(&self.scope, ceiling).map_err(Error::Quota)?;
        Ok(Self::new(self.ledger.clone(), scope))
    }

    pub(super) fn reserved_child(&self, capacity: u64) -> Result<Self, Error> {
        let scope = self.ledger.partition(&self.scope, capacity).map_err(Error::Quota)?;
        Ok(Self::new(self.ledger.clone(), scope))
    }

    pub(super) fn revoke_partition(&self, child: &Scope) -> Result<(), Error> {
        self.ledger.revoke_partition(&self.scope, child).map_err(Error::Quota)
    }

    pub(super) fn revoke(&self) -> Result<(), Error> {
        self.ledger.close(&self.scope).map_err(Error::Quota)
    }

    /// Retain observation rights independently of the grant issuer's lifetime.
    pub(super) fn delivery_observer(&self) -> read_quota::ReadDeliveryObserver {
        self.ledger.delivery_observer(&self.scope).expect("issuer owns its ledger scope")
    }

    /// Read-only delivery totals for the host that owns this scope.
    pub(super) fn observe_deliveries(&self) -> read_quota::ReadObservation {
        self.ledger.observe_deliveries(&self.scope).expect("issuer owns its ledger scope")
    }

    #[cfg(test)]
    pub(super) fn usage(&self) -> read_quota::Usage {
        self.ledger.observe(&self.scope).expect("issuer owns its ledger scope")
    }
}

impl Drop for SyncReadIssuer {
    fn drop(&mut self) {
        self.retirement.retire();
    }
}

impl<P> SyncReadProfile<P> {
    /// Establish one trusted provider, ceiling, and scope at the host boundary.
    /// The host retains the issuer. Public reads have no registration here.
    pub(super) fn new<E>(ceiling: u64, provider: P) -> (SyncReadIssuer, Self)
    where
        P: FnMut(&mut [u8]) -> Result<usize, ReadProgressError<E>>,
    {
        let (ledger, scope) = Ledger::new(ceiling);
        let ledger = Arc::new(ledger);
        let profile = Self { ledger: ledger.clone(), provider };
        (SyncReadIssuer::new(ledger, scope), profile)
    }

    /// Check the active scope and its issued grant before reserving bytes.
    /// The ledger rechecks scope closure before granting the start right.
    pub(super) fn read_into<E>(
        &mut self,
        active_scope: Option<&Scope>,
        grant: Option<&SyncReadGrant>,
        invocation: u64,
        destination: &mut [u8],
    ) -> Result<Result<usize, ReadProgressError<E>>, Error>
    where
        P: FnMut(&mut [u8]) -> Result<usize, ReadProgressError<E>>,
    {
        let active_scope = active_scope.ok_or(Error::ScopeUnavailable)?;
        if !grant.is_some_and(|grant| active_scope.same_lifetime(&grant.scope)) {
            return if self.ledger.owns_scope(active_scope) {
                Err(Error::ScopeUnauthorized)
            } else {
                Err(Error::ScopeMismatch)
            };
        }

        let running = admit(&self.ledger, active_scope, invocation, destination.len())
            .map_err(|error| match error {
                Error::Quota(read_quota::Error::ForeignScope) => Error::ScopeMismatch,
                other => other,
            })?;
        let mut staging = vec![0; destination.len()];
        let outcome = (self.provider)(&mut staging);
        let delivered = match &outcome {
            Ok(count) => *count,
            Err(error) => error.transferred,
        };
        if delivered > destination.len() {
            return Err(Error::OversizedResult);
        }
        self.ledger.confirm(&running, delivered as u64).map_err(Error::Quota)?;
        destination[..delivered].copy_from_slice(&staging[..delivered]);
        Ok(outcome)
    }
}

/// The hosted test profile supplies the already-admitted scope owner and the
/// executor's identity. Provider registration remains a deployment decision.
#[cfg(all(test, llmlang_managed_read_fixture))]
pub(super) struct ManagedReadBinding {
    task: crate::managed_executor::TaskCompletion,
    issuer: SyncReadIssuer,
    grant: SyncReadGrant,
}

#[cfg(all(test, llmlang_managed_read_fixture))]
impl ManagedReadBinding {
    pub(super) fn bind(
        task: crate::managed_executor::TaskCompletion,
        issuer: SyncReadIssuer,
    ) -> Result<Self, Error> {
        Self::check_task(&task)?;
        let grant = issuer.issue(issuer.scope())?;
        Ok(Self { task, issuer, grant })
    }

    fn check_task(task: &crate::managed_executor::TaskCompletion) -> Result<(), Error> {
        match task.matches_current_task() {
            Some(true) => Ok(()),
            Some(false) => Err(Error::ScopeMismatch),
            None => Err(Error::ScopeUnavailable),
        }
    }

    pub(super) fn read_into<P, E>(
        &self,
        profile: &mut SyncReadProfile<P>,
        invocation: u64,
        destination: &mut [u8],
    ) -> Result<Result<usize, ReadProgressError<E>>, Error>
    where
        P: FnMut(&mut [u8]) -> Result<usize, ReadProgressError<E>>,
    {
        Self::check_task(&self.task)?;
        profile.read_into(Some(self.issuer.scope()), Some(&self.grant), invocation, destination)
    }
}

/// The test host binds this provider to its own ledger. Worker completion
/// supplies a typed receipt, while only the originating task can deliver it.
#[cfg(all(test, llmlang_managed_read_fixture))]
pub(super) struct ManagedDelegatedRead<P> {
    ledger: Arc<Ledger>,
    provider: Arc<P>,
}

#[cfg(all(test, llmlang_managed_read_fixture))]
impl<P: Fn(usize) -> ReadResult + Send + Sync + 'static> ManagedDelegatedRead<P> {
    pub(super) fn new(ceiling: u64, provider: P) -> (SyncReadIssuer, Self) {
        let (ledger, scope) = Ledger::new(ceiling);
        let ledger = Arc::new(ledger);
        let profile = Self { ledger: ledger.clone(), provider: Arc::new(provider) };
        (SyncReadIssuer::new(ledger, scope), profile)
    }

    pub(super) async fn read(
        &self,
        binding: &ManagedReadBinding,
        invocation: u64,
        maximum: usize,
    ) -> Result<Arc<ReadResult>, Error> {
        ManagedReadBinding::check_task(&binding.task)?;
        if !Arc::ptr_eq(&self.ledger, &binding.issuer.ledger) {
            return Err(Error::ScopeMismatch);
        }
        let job = QueuedRead::new(&self.ledger, &binding.grant.scope, invocation, maximum)?;
        let provider = self.provider.clone();
        let receipt = Arc::new(Mutex::new(None));
        let worker_receipt = receipt.clone();
        crate::managed_executor::task_offload_i64(move || {
            let result = job.run(|| provider(maximum));
            *worker_receipt.lock().unwrap() = Some(result);
            0i64
        }).await.ok_or(Error::OffloadUnavailable)?;

        // On cancellation the executor drops this future without polling it
        // again. Dropping the ready waiter records discard, not delivery.
        let mut waiter = receipt.lock().unwrap().take().expect("offload published its receipt")?;
        Ok(waiter.try_take()?.expect("worker receipt is ready"))
    }
}

fn result_len(result: &ReadResult) -> u64 {
    result
        .as_ref()
        .map_or_else(|error| error.prefix.len(), Vec::len) as u64
}

impl ReadCompletion {
    pub(super) fn maximum(&self) -> u64 {
        self.0.running.maximum
    }

    /// Only bytes eligible for delivery belong in the result. Read-ahead and
    /// discarded transport data stay with the provider.
    pub(super) fn terminal(&self, result: ReadResult) -> TerminalReceipt {
        TerminalReceipt {
            operation: Arc::downgrade(&self.0),
            result: Arc::new(result),
        }
    }

    /// Retry with the original receipt. After delivery or discard its identity
    /// remains recognizable without retaining its bytes.
    pub(super) fn complete(&self, receipt: &TerminalReceipt) -> Result<(), Error> {
        if !receipt.operation.ptr_eq(&Arc::downgrade(&self.0)) {
            return Err(Error::ForeignReceipt);
        }
        let mut phase = self.0.phase.lock().unwrap();
        let same_receipt = match &*phase {
            Phase::Ready(result) => Some(Arc::ptr_eq(result, &receipt.result)),
            Phase::Finished(result) => Some(result.ptr_eq(&Arc::downgrade(&receipt.result))),
            Phase::Waiting | Phase::Detached => None,
        };
        if let Some(same_receipt) = same_receipt {
            return if same_receipt {
                Ok(())
            } else {
                Err(Error::ConflictingReceipt)
            };
        }
        if result_len(&receipt.result) > self.maximum() {
            return Err(Error::OversizedResult);
        }

        if matches!(*phase, Phase::Detached) {
            self.0.finish(&mut phase, &receipt.result, None);
        } else {
            *phase = Phase::Ready(receipt.result.clone());
        }
        Ok(())
    }
}

impl ReadWaiter {
    /// Take the result and account for its bytes in the same delivery.
    pub(super) fn try_take(&mut self) -> Result<Option<Arc<ReadResult>>, Error> {
        let mut phase = self.0.phase.lock().unwrap();
        let result = match &*phase {
            Phase::Waiting => return Ok(None),
            Phase::Ready(result) => result.clone(),
            Phase::Detached | Phase::Finished(_) => return Err(Error::WaiterFinished),
        };
        self.0.finish(&mut phase, &result, Some(result_len(&result)));
        Ok(Some(result))
    }
}

impl Drop for ReadWaiter {
    fn drop(&mut self) {
        let mut phase = self.0.phase.lock().unwrap();
        match &*phase {
            Phase::Waiting => *phase = Phase::Detached,
            Phase::Ready(result) => {
                let result = result.clone();
                self.0.finish(&mut phase, &result, None);
            }
            Phase::Detached | Phase::Finished(_) => {}
        }
    }
}
