//! Hosted Linux read executor. The scope owns admission, the movable child
//! issues one blocking job, and only the scope owner can claim its result.
#![cfg(all(target_os = "linux", target_arch = "x86_64"))]
#![allow(dead_code, unexpected_cfgs)]

pub mod read_meter;
mod mediated_read;
mod read_quota;
include!("native_local_tasks.rs");

use __llmlang_local_tasks as runtime;
use mediated_read::{PartialReadError, QueuedRead, ReadCompletion, ReadWaiter, TerminalReceipt};
use read_quota::{Denial, Ledger, ReadState};
use std::cell::Cell;
use std::fs::File;
use std::io::{self, Read};
use std::sync::{mpsc, Arc, OnceLock};
use std::thread::{self, ThreadId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Balance {
    pub held: u64,
    pub spent: u64,
    pub available: u64,
    pub deliveries: u128,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Capacity,
    Closed,
    NoReceipt,
    ForeignReceipt,
    AlreadyTaken,
    Provider,
}

/// Observed worker threads. These labels never grant settlement rights.
#[derive(Clone, Copy, Debug)]
pub struct Dispatch {
    pub source: ThreadId,
    pub destination: ThreadId,
    pub provider: ThreadId,
}

pub struct Scope<'a> {
    runtime: &'a runtime::MovableScope<'a>,
    ledger: Arc<Ledger>,
    root: read_quota::Scope,
    ceiling: u64,
    next: Cell<u64>,
}

/// Run the callback on the owner thread. All child frames and blocking work
/// settle before return. Keep file providers independently able to progress.
pub fn run(ceiling: u64, body: impl FnOnce(&Scope<'_>) -> i64) -> Option<i64> {
    runtime::task_run_movable_io_scope_i64(|runtime| {
        let (ledger, root) = Ledger::new(ceiling);
        body(&Scope { runtime, ledger: Arc::new(ledger), root, ceiling, next: Cell::new(1) })
    })
}

struct Ready {
    waiter: ReadWaiter,
    completion: ReadCompletion,
    receipt: Arc<TerminalReceipt>,
}

/// Opaque proof of a particular provider completion. The bytes remain private.
#[derive(Clone)]
pub struct Receipt(Arc<TerminalReceipt>);

pub struct Child<'a> {
    task: runtime::MovableChildI64<'a>,
    invocation: u64,
    dispatch: Arc<OnceLock<Dispatch>>,
    result: mpsc::Receiver<Ready>,
    ready: Option<Ready>,
    cancelled: Option<bool>,
}

impl Scope<'_> {
    /// Only the owner can submit. Every attempt receives a fresh invocation.
    /// Capacity refusal precedes both scheduler publication and file access.
    pub fn submit(&self, file: File, maximum: usize) -> Result<Child<'_>, Error> {
        self.enqueue(file, maximum, None)
    }

    fn enqueue(&self, mut file: File, maximum: usize, meter: Option<read_meter::Meter>)
        -> Result<Child<'_>, Error>
    {
        let invocation = self.next.get();
        self.next.set(invocation.checked_add(1).ok_or(Error::Closed)?);
        let account = self.ledger.child(&self.root, self.ceiling).map_err(|_| Error::Closed)?;
        let job = QueuedRead::new(&self.ledger, &account, invocation, maximum).map_err(|e| match e {
            mediated_read::Error::Recorded(ReadState::Denied(Denial::Capacity)) => Error::Capacity,
            _ => Error::Closed,
        })?;
        let (send, result) = mpsc::sync_channel(1);
        let dispatch = Arc::new(OnceLock::new());
        let worker = dispatch.clone();
        let trace = meter.as_ref().map(|m| m.trace.clone());
        let future = async move {
            let source = thread::current().id();
            if !runtime::task_switch_worker().await {
                return -1;
            }
            let destination = thread::current().id();
            let outcome = runtime::task_offload_i64(move || {
                let _span = meter.as_ref().map(|m|
                    read_meter::Bracket::new(&m.trace, read_meter::Phase::Provider));
                let ready = job.run_with_receipt(|| {
                    if let Some(m) = &meter {
                        worker.set(Dispatch { source, destination, provider: thread::current().id() }).unwrap();
                        return m.read(&mut file, maximum);
                    }
                    let mut bytes = Vec::new();
                    if bytes.try_reserve_exact(maximum).is_err() {
                        return Err(PartialReadError { cause: io::ErrorKind::OutOfMemory, prefix: bytes });
                    }
                    bytes.resize(maximum, 0);
                    worker.set(Dispatch { source, destination, provider: thread::current().id() }).unwrap();
                    match file.read(&mut bytes) {
                        Ok(n) => {
                            bytes.truncate(n);
                            Ok(bytes)
                        }
                        Err(e) => Err(PartialReadError { cause: e.kind(), prefix: Vec::new() }),
                    }
                });
                if let Ok((waiter, completion, receipt)) = ready {
                    // The owner may still receive an already-started operation
                    // after task cancellation. A dropped receiver discards it.
                    let _ = send.send(Ready { waiter, completion, receipt: Arc::new(receipt) });
                }
                0i64
            }).await;
            if outcome.is_some() { 0 } else { -1 }
        };
        let task = runtime::submit_observed(self.runtime, future, trace.map(read_meter::observer))
            .ok_or(Error::Closed)?;
        Ok(Child { task, invocation, dispatch, result, ready: None, cancelled: None })
    }

    /// Revoke new admissions and starts. Existing started operations retain
    /// their holds and the original owner can still claim their results.
    pub fn close(&self) {
        self.ledger.close(&self.root).expect("own scope");
    }

    /// Observe cumulative logical deliveries separately from outstanding holds.
    pub fn balance(&self) -> Balance {
        let (usage, deliveries) = self.ledger.snapshot(&self.root).expect("own scope");
        Balance { held: usage.held, spent: usage.spent,
                  available: self.ceiling - usage.held - usage.spent, deliveries }
    }
}

impl Child<'_> {
    /// Scope-relative labels only. The queue and operation capabilities carry authority.
    pub fn identity(&self) -> (usize, u64) {
        (runtime::movable_slot(&self.task), self.invocation)
    }

    pub fn dispatch(&self) -> Option<Dispatch> {
        self.dispatch.get().copied()
    }

    /// Point observation only. The active worker may finish immediately.
    pub fn awaiting_offload(&self) -> bool {
        runtime::movable_awaiting_offload(&self.task)
    }

    /// Acknowledges the scheduler's request, never a file disposition.
    pub fn cancel(&self) -> bool {
        runtime::task_cancel_movable_child_i64(&self.task)
    }

    /// Poll the native child result. None is pending. Some(true) is cancelled.
    /// This does not claim, discard or refund the logical read.
    pub fn cancelled(&mut self) -> Option<bool> {
        if self.cancelled.is_none() {
            let outcome = runtime::task_take_movable_result_i64(&mut self.task)
                .expect("sole task observer")?;
            self.cancelled = Some(outcome.is_none());
        }
        self.cancelled
    }

    /// Obtain a retryable terminal capability only after native task cleanup.
    pub fn receipt(&mut self) -> Result<Option<Receipt>, Error> {
        if self.cancelled().is_none() {
            return Ok(None);
        }
        if self.ready.is_none() {
            self.ready = Some(self.result.try_recv().map_err(|_| Error::NoReceipt)?);
        }
        Ok(Some(Receipt(self.ready.as_ref().unwrap().receipt.clone())))
    }

    /// Check exact operation and provider receipt, then atomically take and
    /// account the visible prefix. A File::read error exposes no bytes.
    pub fn take(&mut self, receipt: &Receipt) -> Result<io::Result<Vec<u8>>, Error> {
        let ready = self.ready.as_mut().ok_or(Error::NoReceipt)?;
        ready.completion.complete(&receipt.0).map_err(|e| match e {
            mediated_read::Error::ForeignReceipt => Error::ForeignReceipt,
            _ => Error::Provider,
        })?;
        let result = ready.waiter.try_take().map_err(|e| match e {
            mediated_read::Error::WaiterFinished => Error::AlreadyTaken,
            _ => Error::Provider,
        })?.ok_or(Error::NoReceipt)?;
        Ok(match result.as_ref() {
            Ok(bytes) => Ok(bytes.clone()),
            Err(error) => Err(error.cause.into()),
        })
    }
}
