//! ADR-057 live handoff for one unit per lease and two scopes sharing a cap.
//! The trusted caller reports terminal acquisition and cleanup. Closing a
//! scope or dropping a token is not evidence that the resource was released.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug)]
pub(super) struct Scope(Arc<usize>);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Error {
    ForeignScope,
    ClosedScope,
    Capacity,
    WrongPhase,
    StaleLease,
    CleanupProviderRequired,
    WrongCleanupProvider,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Phase {
    Held,
    Running,
    Failed,
    Live,
    Cleaning,
    Released,
    Denied(Error),
}

#[derive(Debug)]
pub(super) enum Admission {
    Granted(Reservation),
    Recorded(Phase),
}

#[derive(Clone, Debug)]
struct Request {
    scope: Scope,
    invocation: u64,
}

#[derive(Debug)]
pub(super) struct Reservation(Request);

#[derive(Debug)]
pub(super) struct Acquisition(Request);

#[derive(Debug)]
pub(super) struct Lease {
    request: Request,
    generation: Arc<()>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum CloseOutcome {
    Confirmed,
    Unknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum CleanupSettlement {
    Pending,
    Released,
}

pub(super) struct CleanupReceipt {
    provider: Arc<()>,
    request: Request,
    generation: Arc<()>,
    outcome: CloseOutcome,
}

/// The sole close right for this resource and ownership generation.
pub(super) struct CleanupAttempt<R> {
    provider: Arc<()>,
    request: Request,
    generation: Arc<()>,
    resource: R,
}

impl<R> CleanupAttempt<R> {
    pub(super) fn unknown_receipt(&self) -> CleanupReceipt {
        CleanupReceipt {
            provider: self.provider.clone(),
            request: self.request.clone(),
            generation: self.generation.clone(),
            outcome: CloseOutcome::Unknown,
        }
    }

}

/// The fixture host installs one consuming close callback with the ledger.
/// A holder of an attempt cannot substitute a different provider.
pub(super) struct CleanupProvider<R> {
    identity: Arc<()>,
    close: Box<dyn Fn(R) -> CloseOutcome + Send + Sync>,
}

impl<R> CleanupProvider<R> {
    pub(super) fn close(&self, attempt: CleanupAttempt<R>)
        -> Result<CleanupReceipt, (CleanupAttempt<R>, Error)>
    {
        if !Arc::ptr_eq(&self.identity, &attempt.provider) {
            return Err((attempt, Error::WrongCleanupProvider));
        }
        Ok(CleanupReceipt {
            provider: attempt.provider,
            request: attempt.request,
            generation: attempt.generation,
            outcome: (self.close)(attempt.resource),
        })
    }
}

enum Status {
    Acquisition(Phase),
    Live { owner: usize, generation: Arc<()> },
    Cleaning { owner: usize, generation: Arc<()> },
    Cleaned { generation: Arc<()> },
}

impl Status {
    fn phase(&self) -> Phase {
        match self {
            Self::Acquisition(phase) => *phase,
            Self::Live { .. } => Phase::Live,
            Self::Cleaning { .. } => Phase::Cleaning,
            Self::Cleaned { .. } => Phase::Released,
        }
    }
}

struct Account {
    scope: Scope,
    ceiling: u64,
    claimed: u64,
    closed: bool,
}

struct State {
    shared_ceiling: u64,
    accounts: [Account; 2],
    requests: BTreeMap<(usize, u64), Status>,
}

impl State {
    fn index(&self, scope: &Scope) -> Result<usize, Error> {
        let index = *scope.0;
        if Arc::ptr_eq(&self.accounts[index].scope.0, &scope.0) {
            Ok(index)
        } else {
            Err(Error::ForeignScope)
        }
    }

    fn key(&self, request: &Request) -> Result<(usize, u64), Error> {
        Ok((self.index(&request.scope)?, request.invocation))
    }

    fn acquisition(&self, request: &Request, expected: Phase) -> Result<(usize, u64), Error> {
        let key = self.key(request)?;
        if self.requests.get(&key).is_some_and(|status| status.phase() == expected) {
            Ok(key)
        } else {
            Err(Error::WrongPhase)
        }
    }

    fn current_lease(&self, lease: &Lease) -> Result<((usize, u64), usize), Error> {
        let key = self.key(&lease.request)?;
        match self.requests.get(&key) {
            Some(Status::Live { owner, generation }) if Arc::ptr_eq(generation, &lease.generation) => {
                Ok((key, *owner))
            }
            _ => Err(Error::StaleLease),
        }
    }

    fn check_destination(&self, index: usize) -> Result<(), Error> {
        let account = &self.accounts[index];
        if account.closed {
            return Err(Error::ClosedScope);
        }
        if account.claimed == account.ceiling {
            return Err(Error::Capacity);
        }
        Ok(())
    }
}

pub(super) struct LeaseLedger {
    state: Mutex<State>,
    cleanup_provider: Option<Arc<()>>,
}

impl LeaseLedger {
    pub(super) fn new(shared_ceiling: u64, ceilings: [u64; 2]) -> (Self, [Scope; 2]) {
        let accounts = std::array::from_fn(|index| Account {
            scope: Scope(Arc::new(index)),
            ceiling: ceilings[index].min(shared_ceiling),
            claimed: 0,
            closed: false,
        });
        let scopes = std::array::from_fn(|index| accounts[index].scope.clone());
        let state = Mutex::new(State { shared_ceiling, accounts, requests: BTreeMap::new() });
        (Self { state, cleanup_provider: None }, scopes)
    }

    pub(super) fn with_cleanup_provider<R>(
        shared_ceiling: u64,
        ceilings: [u64; 2],
        close: impl Fn(R) -> CloseOutcome + Send + Sync + 'static,
    ) -> (Self, [Scope; 2], CleanupProvider<R>) {
        let (mut ledger, scopes) = Self::new(shared_ceiling, ceilings);
        let identity = Arc::new(());
        ledger.cleanup_provider = Some(identity.clone());
        (ledger, scopes, CleanupProvider { identity, close: Box::new(close) })
    }

    pub(super) fn claimed(&self, scope: &Scope) -> Result<u64, Error> {
        let state = self.state.lock().unwrap();
        Ok(state.accounts[state.index(scope)?].claimed)
    }

    pub(super) fn close(&self, scope: &Scope) -> Result<(), Error> {
        let mut state = self.state.lock().unwrap();
        let index = state.index(scope)?;
        state.accounts[index].closed = true;
        Ok(())
    }

    pub(super) fn reserve(&self, scope: &Scope, invocation: u64) -> Result<Admission, Error> {
        let mut state = self.state.lock().unwrap();
        let index = state.index(scope)?;
        let key = (index, invocation);
        if let Some(status) = state.requests.get(&key) {
            return Ok(Admission::Recorded(status.phase()));
        }
        let eligibility = state.check_destination(index).and_then(|()| {
            if state.accounts.iter().map(|account| account.claimed).sum::<u64>() == state.shared_ceiling {
                Err(Error::Capacity)
            } else {
                Ok(())
            }
        });
        if let Err(error) = eligibility {
            let phase = Phase::Denied(error);
            state.requests.insert(key, Status::Acquisition(phase));
            return Ok(Admission::Recorded(phase));
        }
        state.accounts[index].claimed += 1;
        state.requests.insert(key, Status::Acquisition(Phase::Held));
        Ok(Admission::Granted(Reservation(Request { scope: scope.clone(), invocation })))
    }

    pub(super) fn start(&self, reservation: &Reservation) -> Result<Acquisition, Error> {
        let mut state = self.state.lock().unwrap();
        let key = state.acquisition(&reservation.0, Phase::Held)?;
        if state.accounts[key.0].closed {
            return Err(Error::ClosedScope);
        }
        state.requests.insert(key, Status::Acquisition(Phase::Running));
        Ok(Acquisition(reservation.0.clone()))
    }

    /// The provider confirms that the exact invocation acquired one resource.
    pub(super) fn acquired(&self, acquisition: &Acquisition) -> Result<Lease, Error> {
        let mut state = self.state.lock().unwrap();
        let request = &acquisition.0;
        let key = state.acquisition(request, Phase::Running)?;
        let generation = Arc::new(());
        state.requests.insert(key, Status::Live { owner: key.0, generation: generation.clone() });
        Ok(Lease { request: request.clone(), generation })
    }

    fn no_resource(&self, request: &Request, expected: Phase) -> Result<(), Error> {
        let mut state = self.state.lock().unwrap();
        let key = state.acquisition(request, expected)?;
        state.requests.insert(key, Status::Acquisition(Phase::Failed));
        state.accounts[key.0].claimed -= 1;
        Ok(())
    }

    pub(super) fn abandon(&self, reservation: &Reservation) -> Result<(), Error> {
        self.no_resource(&reservation.0, Phase::Held)
    }

    pub(super) fn failed(&self, acquisition: &Acquisition) -> Result<(), Error> {
        self.no_resource(&acquisition.0, Phase::Running)
    }

    pub(super) fn transfer(&self, lease: &Lease, destination: &Scope) -> Result<Lease, Error> {
        let mut state = self.state.lock().unwrap();
        let (key, owner) = state.current_lease(lease)?;
        let target = state.index(destination)?;
        if target == owner {
            return Err(Error::WrongPhase);
        }
        state.check_destination(target)?;

        let generation = Arc::new(());
        state.accounts[owner].claimed -= 1;
        state.accounts[target].claimed += 1;
        state.requests.insert(key, Status::Live { owner: target, generation: generation.clone() });
        Ok(Lease { request: lease.request.clone(), generation })
    }

    pub(super) fn begin_cleanup<R>(&self, lease: &Lease, resource: R)
        -> Result<CleanupAttempt<R>, (R, Error)>
    {
        let mut state = self.state.lock().unwrap();
        let (key, owner) = match state.current_lease(lease) {
            Ok(current) => current,
            Err(error) => return Err((resource, error)),
        };
        let Some(provider) = self.cleanup_provider.clone() else {
            return Err((resource, Error::CleanupProviderRequired));
        };
        let generation = lease.generation.clone();
        state.requests.insert(key, Status::Cleaning { owner, generation: generation.clone() });
        Ok(CleanupAttempt { provider, request: lease.request.clone(), generation, resource })
    }

    pub(super) fn settle_cleanup(&self, receipt: &CleanupReceipt) -> Result<CleanupSettlement, Error> {
        let mut state = self.state.lock().unwrap();
        let key = state.key(&receipt.request)?;
        let authorized = self.cleanup_provider.as_ref()
            .is_some_and(|provider| Arc::ptr_eq(provider, &receipt.provider));
        if !authorized {
            return Err(Error::WrongCleanupProvider);
        }
        let owner = match state.requests.get(&key) {
            Some(Status::Cleaning { owner, generation }) if Arc::ptr_eq(generation, &receipt.generation) => *owner,
            Some(Status::Cleaned { generation }) if Arc::ptr_eq(generation, &receipt.generation) => {
                return Ok(CleanupSettlement::Released);
            }
            _ => return Err(Error::StaleLease),
        };

        if receipt.outcome == CloseOutcome::Unknown {
            return Ok(CleanupSettlement::Pending);
        }
        state.accounts[owner].claimed -= 1;
        state.requests.insert(key, Status::Cleaned { generation: receipt.generation.clone() });
        Ok(CleanupSettlement::Released)
    }

    /// Ledger-only control for fixtures without an installed close provider.
    pub(super) fn release(&self, lease: &Lease) -> Result<(), Error> {
        let mut state = self.state.lock().unwrap();
        let (key, owner) = state.current_lease(lease)?;
        if self.cleanup_provider.is_some() {
            return Err(Error::CleanupProviderRequired);
        }
        state.requests.insert(key, Status::Acquisition(Phase::Released));
        state.accounts[owner].claimed -= 1;
        Ok(())
    }
}

#[cfg(all(test, llmlang_managed_read_fixture))]
#[path = "managed_live_lease.rs"]
pub(super) mod managed;
