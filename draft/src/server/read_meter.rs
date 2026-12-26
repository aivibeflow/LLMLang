//! Optional Linux stream provider. Counters never authorize a read.
use super::{Child, Error, Scope};
use crate::mediated_read::{PartialReadError, ReadResult};
use std::fs::File;
use std::io::{ErrorKind, Read};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub dequeued: u64,
    pub staging: usize,
    pub lifetime: Duration,
    pub spacing: Duration,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    pub active: usize,
    pub high_water: usize,
    pub dequeued: u64,
    pub starts: u64,
    pub revoked: bool,
    pub buffers: BufferUsage,
}

/// Grant-local observations. Cumulative byte samples count each read once,
/// even when the allocator reuses pages. They are not an RSS estimate.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BufferUsage {
    pub live_capacity: usize,
    pub peak_capacity: usize,
    pub initialized_bytes: u128,
    pub sampled_bytes: u128,
    pub resident_bytes: u128,
    /// Includes buffers with no complete interior page.
    pub unsampled_buffers: u64,
}

struct State {
    usage: Usage,
    last: Option<Instant>,
}

struct Authority {
    id: u64,
    limits: Limits,
    issued: Instant,
    state: Mutex<State>,
}

/// A single grant for one borrowed scope. No caller-supplied task IDs.
pub struct Streams<'a, 'scope> {
    scope: &'a Scope<'scope>,
    authority: Arc<Authority>,
}

impl<'scope> Scope<'scope> {
    pub fn streams(&self, limits: Limits) -> Streams<'_, 'scope> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let id = NEXT.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
            .expect("stream generation exhausted");
        Streams { scope: self, authority: Arc::new(Authority {
            id, limits, issued: Instant::now(),
            state: Mutex::new(State { usage: Usage::default(), last: None }),
        }) }
    }
}

impl<'a, 'scope> Streams<'a, 'scope> {
    pub fn usage(&self) -> Usage {
        self.authority.state.lock().unwrap().usage
    }

    /// Idempotent close. Already started operations retain settlement rights.
    pub fn revoke(&self) -> bool {
        let mut state = self.authority.state.lock().unwrap();
        !std::mem::replace(&mut state.usage.revoked, true)
    }

    /// The stream grant is checked on the blocking worker. A refusal there
    /// produces an explicit PermissionDenied result with no socket access.
    pub fn submit(&self, stream: UnixStream, maximum: usize) -> Result<(Child<'a>, Trace), Error> {
        let trace = Trace {
            grant: self.authority.id,
            invocation: self.scope.next.get(),
            events: Arc::default(),
        };
        let meter = Meter { authority: self.authority.clone(), trace: trace.clone() };
        let task = self.scope.enqueue(File::from(OwnedFd::from(stream)), maximum, Some(meter))?;
        Ok((task, trace))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision { Granted, Revoked, Expired, Rate, Staging, Transport }

#[derive(Clone, Copy, Debug)]
pub enum Event {
    Interval { phase: Phase, tid: i32, start: Option<u64>, end: Option<u64> },
    Check { decision: Decision, maximum: usize, age_ns: u128 },
    Buffer { logical: usize, virtual_span: usize, sampled_span: usize, resident: Option<usize> },
    Release { staging: usize, dequeued: Option<usize> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase { Suspend(usize), Cleanup(usize), Provider }

#[derive(Clone)]
pub struct Trace {
    grant: u64,
    invocation: u64,
    events: Arc<Mutex<Vec<Event>>>,
}

impl Trace {
    pub fn identity(&self) -> (u64, u64) { (self.grant, self.invocation) }
    pub fn snapshot(&self) -> Vec<Event> { self.events.lock().unwrap().clone() }
    fn record(&self, event: Event) { self.events.lock().unwrap().push(event); }
}

#[repr(C)]
struct Timespec { sec: i64, nsec: i64 }

extern "C" {
    fn clock_gettime(clock: i32, value: *mut Timespec) -> i32;
    fn gettid() -> i32;
    fn mincore(addr: *const u8, length: usize, vector: *mut u8) -> i32;
}

fn cpu() -> Option<u64> {
    let mut t = Timespec { sec: 0, nsec: 0 };
    // Linux x86-64 CLOCK_THREAD_CPUTIME_ID and writable native timespec.
    if unsafe { clock_gettime(3, &mut t) } != 0 { return None; }
    u64::try_from(t.sec).ok()?.checked_mul(1_000_000_000)?.checked_add(t.nsec.try_into().ok()?)
}

pub(super) struct Bracket(Trace, Phase, i32, Option<u64>);
impl Bracket {
    pub(super) fn new(trace: &Trace, phase: Phase) -> Self {
        Self(trace.clone(), phase, unsafe { gettid() }, cpu())
    }
}

impl Drop for Bracket {
    fn drop(&mut self) {
        self.0.record(Event::Interval { phase: self.1, tid: self.2, start: self.3, end: cpu() });
    }
}

pub(super) fn observer(trace: Trace) -> Box<dyn FnMut(usize, super::runtime::Boundary) + Send> {
    use super::runtime::Boundary;
    let mut active = None;
    Box::new(move |slot, edge| match edge {
        Boundary::Enter => {
            active = Some(Bracket::new(&trace, Phase::Suspend(slot)));
        }
        Boundary::Suspend => drop(active.take()),
        Boundary::Cleanup => {
            if let Some(mut span) = active.take() {
                span.1 = Phase::Cleanup(slot);
            }
        }
    })
}

pub(super) struct Meter {
    authority: Arc<Authority>,
    pub(super) trace: Trace,
}

impl Meter {
    fn start(&self, n: usize) -> bool {
        let a = &self.authority;
        let mut state = a.state.lock().unwrap();
        let u = state.usage;
        let now = Instant::now();
        let age = now.duration_since(a.issued);
        let decision = if u.revoked { Decision::Revoked }
        else if age >= a.limits.lifetime { Decision::Expired }
        else if state.last.is_some_and(|t| now.duration_since(t) < a.limits.spacing) { Decision::Rate }
        else if n > a.limits.staging - u.active { Decision::Staging }
        else if n as u64 > a.limits.dequeued - u.dequeued - u.active as u64 { Decision::Transport }
        else {
            state.last = Some(now);
            state.usage.active += n;
            state.usage.high_water = u.high_water.max(u.active + n);
            state.usage.starts += 1;
            Decision::Granted
        };
        self.trace.record(Event::Check { decision, maximum: n, age_ns: age.as_nanos() });
        decision == Decision::Granted
    }

    pub(super) fn read(&self, file: &mut File, n: usize) -> ReadResult {
        let error = |cause| PartialReadError { cause, prefix: Vec::new() };
        if !self.start(n) { return Err(error(ErrorKind::PermissionDenied)); }
        let result = self.buffered(file, n);
        // One File::read on a Unix stream. Errors expose no prefix.
        let consumed = result.as_ref().ok().map(Vec::len);
        let mut state = self.authority.state.lock().unwrap();
        state.usage.active -= n;
        state.usage.dequeued += consumed.unwrap_or(0) as u64;
        self.trace.record(Event::Release { staging: n, dequeued: consumed });
        result
    }

    fn buffered(&self, file: &mut File, n: usize) -> ReadResult {
        let error = |cause| PartialReadError { cause, prefix: Vec::new() };
        let mut buf = Vec::new();
        buf.try_reserve_exact(n).map_err(|_| error(ErrorKind::OutOfMemory))?;
        buf.resize(n, 0u8);
        let capacity = buf.capacity();
        {
            let mut state = self.authority.state.lock().unwrap();
            let usage = &mut state.usage.buffers;
            usage.live_capacity += capacity;
            usage.peak_capacity = usage.peak_capacity.max(usage.live_capacity);
        }
        let result = file.read(&mut buf);
        // Only full, live interior pages. No addresses escape the observation.
        const PAGE: usize = 4096;
        let skip = buf.as_ptr().align_offset(PAGE);
        let pages = n.saturating_sub(skip) / PAGE;
        let resident = if pages == 0 { None } else {
            let mut bits = vec![0u8; pages];
            // The buffer remains alive throughout mincore and bits has one
            // output byte per aligned Linux base page.
            let ok = unsafe { mincore(buf.as_ptr().add(skip), pages * PAGE, bits.as_mut_ptr()) };
            (ok == 0).then(|| bits.iter().filter(|b| **b & 1 != 0).count() * PAGE)
        };
        self.trace.record(Event::Buffer { logical: n, virtual_span: buf.capacity(),
            sampled_span: pages * PAGE, resident });
        // Copy only the actual payload. Release the staging allocation
        // before returning capacity. The result Vec is a separate owner.
        let payload = result.map(|count| buf[..count].to_vec()).map_err(|e| error(e.kind()));
        // Serialize deallocation with new registrations so a recycled range
        // cannot be counted twice. No blocking read runs under this lock.
        let mut state = self.authority.state.lock().unwrap();
        drop(buf);
        let usage = &mut state.usage.buffers;
        usage.live_capacity -= capacity;
        usage.initialized_bytes += n as u128;
        if let Some(bytes) = resident {
            usage.sampled_bytes += (pages * PAGE) as u128;
            usage.resident_bytes += bytes as u128;
        } else {
            usage.unsampled_buffers += 1;
        }
        payload
    }
}
