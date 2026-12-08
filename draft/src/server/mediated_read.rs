//! ADR-057 quota settlement at logical result delivery.
//! Built by the mediated_read test target until a runtime provider is ready.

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
    let reservation = match ledger
        .reserve(scope, invocation, maximum as u64)
        .map_err(Error::Quota)?
    {
        Admission::Granted(reservation) => reservation,
        Admission::Recorded(state) => return Err(Error::Recorded(state)),
    };
    let running = match ledger.start(&reservation) {
        Ok(running) => running,
        Err(error) => {
            ledger.abandon(&reservation).map_err(Error::Quota)?;
            return Err(Error::Quota(error));
        }
    };
    let operation = Arc::new(Operation {
        ledger: ledger.clone(),
        running,
        phase: Mutex::new(Phase::Waiting),
    });
    let waiter = ReadWaiter(operation.clone());
    submit(ReadCompletion(operation));
    Ok(waiter)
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
