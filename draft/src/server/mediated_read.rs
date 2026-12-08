//! ADR-057 quota settlement at logical result delivery.
//! Internal provider entry points. Public reads continue to use their existing provider.

use super::read_quota::{self, Admission, Ledger, ReadState, RunningRead, Scope};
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
    ForeignReceipt,
    ConflictingReceipt,
    OversizedResult,
    WaiterFinished,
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
    fn finish(&self, phase: &mut Phase, result: &Arc<ReadResult>, delivered: u64) {
        self.ledger
            .confirm(&self.running, delivered)
            .expect("the operation owns an unsettled read and a checked result");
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
    let operation = Arc::new(Operation {
        ledger: ledger.clone(),
        running,
        phase: Mutex::new(Phase::Waiting),
    });
    let waiter = ReadWaiter(operation.clone());
    submit(ReadCompletion(operation));
    Ok(waiter)
}

fn admit(
    ledger: &Ledger,
    scope: &Scope,
    invocation: u64,
    maximum: usize,
) -> Result<RunningRead, Error> {
    let reservation = match ledger
        .reserve(scope, invocation, maximum as u64)
        .map_err(Error::Quota)?
    {
        Admission::Granted(reservation) => reservation,
        Admission::Recorded(state) => return Err(Error::Recorded(state)),
    };
    match ledger.start(&reservation) {
        Ok(running) => Ok(running),
        Err(error) => {
            ledger.abandon(&reservation).map_err(Error::Quota)?;
            Err(Error::Quota(error))
        }
    }
}

#[derive(Debug, Eq, PartialEq)]
pub(super) struct ReadProgressError<E> {
    pub(super) cause: E,
    pub(super) transferred: usize,
}

/// Binding created by the trusted issuer for one synchronous read provider and
/// one scope lifetime. Only the native test profile can issue this binding.
pub(super) struct SyncReadProfile<'a, P> {
    ledger: &'a Ledger,
    scope: &'a Scope,
    provider: P,
}

impl<'a, P> SyncReadProfile<'a, P> {
    #[cfg(test)]
    pub(super) fn for_test(
        ledger: &'a Ledger,
        scope: &'a Scope,
        provider: P,
    ) -> Result<Self, Error> {
        ledger.observe(scope).map_err(Error::Quota)?;
        Ok(Self { ledger, scope, provider })
    }

    /// The caller presents its active scope. Check the exact lifetime before
    /// reserving or invoking the bound provider. The ledger checks closure
    /// during admission and again before issuing the start right.
    pub(super) fn read_into<E>(
        &mut self,
        active_scope: Option<&Scope>,
        invocation: u64,
        destination: &mut [u8],
    ) -> Result<Result<usize, ReadProgressError<E>>, Error>
    where
        P: FnMut(&mut [u8]) -> Result<usize, ReadProgressError<E>>,
    {
        let active_scope = active_scope.ok_or(Error::ScopeUnavailable)?;
        if !self.scope.same_lifetime(active_scope) {
            return Err(Error::ScopeMismatch);
        }

        let running = admit(self.ledger, self.scope, invocation, destination.len())?;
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
            self.0.finish(&mut phase, &receipt.result, 0);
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
        self.0.finish(&mut phase, &result, result_len(&result));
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
                self.0.finish(&mut phase, &result, 0);
            }
            Phase::Detached | Phase::Finished(_) => {}
        }
    }
}
