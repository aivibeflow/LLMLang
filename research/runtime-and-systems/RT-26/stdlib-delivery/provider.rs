//! Hosted adapter for a selected synchronous package. Only the owner has the
//! grant, the destination loan and the receiver. No public provider admission.
use super::{mediated_read as mediated, native, read_quota as quota, runtime};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{mpsc, Arc, Mutex, Weak};

#[derive(Clone, Copy)]
pub enum Request {
    Read,
    Exact,
}

pub enum Reply {
    Read(Result<native::ReadOutcome, native::IoError>),
    Exact(Result<(), native::TransferError>),
}

impl Request {
    fn invoke(self, file: &mut native::File, dst: &mut [u8]) -> Reply {
        match self {
            Self::Read => Reply::Read(native::read(file, dst)),
            Self::Exact => Reply::Exact(native::read_exact(file, dst)),
        }
    }
}

impl Reply {
    fn visible(&self, maximum: usize) -> usize {
        use native::ReadOutcome::*;
        match self {
            Self::Read(Ok(Bytes(n))) => *n as usize,
            Self::Read(Ok(EmptyRequest | Eof) | Err(_)) => 0,
            Self::Exact(Ok(())) => maximum,
            Self::Exact(Err(e)) => e.transferred as usize,
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum Error {
    Busy,
    Capacity,
    Closed,
    NoResult,
    ForeignReceipt,
    AlreadyTaken,
    Provider,
}

pub struct Owner<'s> {
    runtime: &'s runtime::MovableScope<'s>,
    ledger: Arc<quota::Ledger>,
    root: quota::Scope,
    file: Arc<Mutex<native::File>>,
    loan: RefCell<Weak<()>>,
    next: Cell<u64>,
    ceiling: u64,
    // The host owner cannot migrate into a coroutine.
    _local: Rc<()>,
}

pub fn run(
    file: native::File,
    ceiling: u64,
    body: impl FnOnce(&Owner<'_>) -> i64,
) -> (native::File, Option<i64>) {
    let file = Arc::new(Mutex::new(file));
    let result = runtime::task_run_movable_io_scope_i64(|scope| {
        let (ledger, root) = quota::Ledger::new(ceiling);
        body(&Owner {
            runtime: scope,
            ledger: Arc::new(ledger),
            root,
            file: file.clone(),
            loan: RefCell::new(Weak::new()),
            next: Cell::new(1),
            ceiling,
            _local: Rc::new(()),
        })
    });
    // The host holds the descriptor across cancellation and scope drain.
    (
        Arc::into_inner(file)
            .expect("drained scope")
            .into_inner()
            .unwrap(),
        result,
    )
}

struct Ready {
    waiter: mediated::ReadWaiter,
    completion: mediated::ReadCompletion,
    receipt: Arc<mediated::TerminalReceipt>,
    reply: Option<Reply>,
}

#[derive(Clone)]
pub struct Receipt(Arc<mediated::TerminalReceipt>);

pub struct Pending<'a> {
    task: runtime::MovableChildI64<'a>,
    invocation: u64,
    receiver: mpsc::Receiver<Result<Ready, Error>>,
    ready: Option<Ready>,
    cancelled: Option<bool>,
    destination: &'a mut [u8],
    // Exclusive use extends through settlement, or through worker exit if
    // disowned earlier. No other code can obtain a file reference.
    _loan: Arc<()>,
    _local: Rc<()>,
}

impl Owner<'_> {
    pub fn balance(&self) -> (u64, u64, u128) {
        let (usage, deliveries) = self.ledger.snapshot(&self.root).unwrap();
        (usage.held, usage.spent, deliveries)
    }

    pub fn revoke(&self) {
        self.ledger.close(&self.root).unwrap();
    }

    pub fn submit<'a>(
        &'a self,
        request: Request,
        destination: &'a mut [u8],
    ) -> Result<Pending<'a>, Error> {
        // Only this non-Send owner can issue a fresh exclusive loan.
        if self.loan.borrow().upgrade().is_some() {
            return Err(Error::Busy);
        }
        let invocation = self.next.get();
        self.next
            .set(invocation.checked_add(1).ok_or(Error::Closed)?);
        let scope = self
            .ledger
            .child(&self.root, self.ceiling)
            .map_err(|_| Error::Closed)?;
        let n = destination.len();
        let job =
            mediated::QueuedRead::new(&self.ledger, &scope, invocation, n).map_err(
                |e| match e {
                    mediated::Error::Recorded(quota::ReadState::Denied(
                        quota::Denial::Capacity,
                    )) => Error::Capacity,
                    _ => Error::Closed,
                },
            )?;
        let mut staging = Vec::new();
        staging.try_reserve_exact(n).map_err(|_| Error::Provider)?;
        staging.resize(n, 0);
        let loan = Arc::new(());
        self.loan.replace(Arc::downgrade(&loan));
        let delegated = loan.clone();
        let file = self.file.clone();
        let (sender, receiver) = mpsc::sync_channel(1);
        let task = runtime::task_submit_movable_child_i64(self.runtime, async move {
            let offload = runtime::task_offload_i64(move || {
                let mut reply = None;
                let terminal = job.run_with_receipt(|| {
                    let outcome = request.invoke(&mut file.try_lock().unwrap(), &mut staging);
                    let count = outcome.visible(n);
                    // Never silently clamp an inconsistent provider result.
                    // A panic before receipt retains the running hold.
                    assert!(count <= n);
                    staging.truncate(count);
                    reply = Some(outcome);
                    // This is the private byte payload. The original typed
                    // result (including a partial error) travels separately.
                    Ok(staging)
                });
                drop(file);
                drop(delegated);
                let ready = terminal
                    .map(|(waiter, completion, receipt)| Ready {
                        waiter,
                        completion,
                        receipt: Arc::new(receipt),
                        reply,
                    })
                    .map_err(|_| Error::Closed);
                // Disconnected owner drops the waiter with a private result.
                let _ = sender.try_send(ready);
                0i64
            })
            .await;
            if offload.is_some() {
                0
            } else {
                -1
            }
        })
        .ok_or(Error::Closed)?;
        Ok(Pending {
            task,
            invocation,
            receiver,
            ready: None,
            cancelled: None,
            destination,
            _loan: loan,
            _local: self._local.clone(),
        })
    }
}

impl Pending<'_> {
    pub fn identity(&self) -> (usize, u64) {
        (runtime::movable_slot(&self.task), self.invocation)
    }

    pub fn cancel(&self) -> bool {
        runtime::task_cancel_movable_child_i64(&self.task)
    }

    /// Only the owner polls the scheduler. Cancellation is independent of delivery.
    pub fn cancelled(&mut self) -> Option<bool> {
        if self.cancelled.is_none() {
            let terminal = runtime::task_take_movable_result_i64(&mut self.task)
                .expect("sole task observer")?;
            self.cancelled = Some(terminal.is_none());
        }
        self.cancelled
    }

    pub fn poll(&mut self) -> Result<Option<Receipt>, Error> {
        if self.cancelled().is_none() {
            return Ok(None);
        }
        if self.ready.is_none() {
            match self.receiver.try_recv() {
                Ok(ready) => self.ready = Some(ready?),
                Err(mpsc::TryRecvError::Empty) => return Ok(None),
                Err(_) => return Err(Error::NoResult),
            }
        }
        Ok(Some(Receipt(self.ready.as_ref().unwrap().receipt.clone())))
    }

    pub fn claim(&mut self, receipt: &Receipt) -> Result<Reply, Error> {
        let ready = self.ready.as_mut().ok_or(Error::NoResult)?;
        ready
            .completion
            .complete(&receipt.0)
            .map_err(|_| Error::ForeignReceipt)?;
        let reply = ready.reply.take().ok_or(Error::AlreadyTaken)?;
        let payload = ready.waiter.try_take().expect("sole owner").expect("ready");
        let prefix = payload.as_ref().as_ref().expect("private byte payload");
        self.destination[..prefix.len()].copy_from_slice(prefix);
        Ok(reply)
    }
}
