//! ADR-056 accounting for one trusted stream of completed dispatcher events.
//! The test target supplies synthetic thread CPU-clock samples.

use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Owner {
    pub(super) task: u64,
    pub(super) task_lifetime: u64,
    pub(super) scope: u64,
    pub(super) scope_lifetime: u64,
}

/// A CPU clock domain includes the worker lifetime, so a reused worker ID
/// cannot accidentally pair samples from two threads.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) struct Clock(pub(super) u64, pub(super) u64);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Sample {
    pub(super) clock: Clock,
    pub(super) cpu_ns: Option<u64>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Work {
    Dispatch(Owner),
    Cleanup(Owner),
    Delegated { invocation: u64 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Event {
    /// A failed attempt that never installed the active task context.
    AbortedDispatch(Owner),
    Interval { work: Work, enter: Sample, exit: Sample },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Error {
    ConflictingInvocation,
    ConflictingEvent,
    UnknownInvocation,
    ClockMismatch,
    ReversedClock,
    OverlappingIntervals,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct Coverage {
    pub(super) known_cpu_ns: u128,
    pub(super) measured_intervals: u128,
    pub(super) unavailable_intervals: u128,
}

impl Coverage {
    pub(super) fn exact_cpu_ns(self) -> Option<u128> {
        (self.measured_intervals > 0 && self.unavailable_intervals == 0)
            .then_some(self.known_cpu_ns)
    }

    fn add(&mut self, cpu_ns: Option<u64>) {
        match cpu_ns {
            Some(cpu_ns) => {
                self.known_cpu_ns += u128::from(cpu_ns);
                self.measured_intervals += 1;
            }
            None => self.unavailable_intervals += 1,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct Observation {
    pub(super) own: Coverage,
    pub(super) delegated: Coverage,
}

impl Observation {
    pub(super) fn total(self) -> Coverage {
        Coverage {
            known_cpu_ns: self.own.known_cpu_ns + self.delegated.known_cpu_ns,
            measured_intervals: self.own.measured_intervals + self.delegated.measured_intervals,
            unavailable_intervals: self.own.unavailable_intervals
                + self.delegated.unavailable_intervals,
        }
    }
}

struct Charge {
    owner: Owner,
    delegated: bool,
    cpu_ns: Option<u64>,
}

#[derive(Default)]
pub(super) struct Ledger {
    invocations: BTreeMap<u64, Owner>,
    events: BTreeMap<u64, (Event, Option<Charge>)>,
    ranges: BTreeMap<Clock, BTreeMap<u64, u64>>,
}

impl Ledger {
    pub(super) fn delegate(&mut self, invocation: u64, owner: Owner) -> Result<(), Error> {
        if let Some(previous) = self.invocations.get(&invocation) {
            return if *previous == owner { Ok(()) } else { Err(Error::ConflictingInvocation) };
        }
        self.invocations.insert(invocation, owner);
        Ok(())
    }

    /// Segment IDs are unique within the stream. Retries must preserve the
    /// whole original event. Known positive ranges must be disjoint per clock.
    pub(super) fn record(&mut self, segment: u64, event: Event) -> Result<(), Error> {
        if let Some((previous, _)) = self.events.get(&segment) {
            return if *previous == event { Ok(()) } else { Err(Error::ConflictingEvent) };
        }
        let charge = match event {
            Event::AbortedDispatch(_) => None,
            Event::Interval { work, enter, exit } => Some(self.interval(work, enter, exit)?),
        };
        self.events.insert(segment, (event, charge));
        Ok(())
    }

    fn interval(&mut self, work: Work, enter: Sample, exit: Sample) -> Result<Charge, Error> {
        let (owner, delegated) = match work {
            Work::Dispatch(owner) | Work::Cleanup(owner) => (owner, false),
            Work::Delegated { invocation } => (
                *self.invocations.get(&invocation).ok_or(Error::UnknownInvocation)?,
                true,
            ),
        };
        if enter.clock != exit.clock {
            return Err(Error::ClockMismatch);
        }
        let cpu_ns = match (enter.cpu_ns, exit.cpu_ns) {
            (Some(start), Some(end)) => {
                let delta = end.checked_sub(start).ok_or(Error::ReversedClock)?;
                if delta > 0 {
                    let ranges = self.ranges.entry(enter.clock).or_default();
                    if ranges.range(..end).next_back().is_some_and(|(_, &stop)| stop > start) {
                        return Err(Error::OverlappingIntervals);
                    }
                    ranges.insert(start, end);
                }
                Some(delta)
            }
            _ => None,
        };
        Ok(Charge { owner, delegated, cpu_ns })
    }

    /// Counts only recorded intervals for this task and scope lifetime. The
    /// caller must supply explicit missing samples for known active intervals.
    pub(super) fn observe(&self, owner: Owner) -> Observation {
        let mut observation = Observation::default();
        for (_, charge) in self.events.values() {
            let Some(charge) = charge else { continue };
            if charge.owner == owner {
                let coverage = if charge.delegated {
                    &mut observation.delegated
                } else {
                    &mut observation.own
                };
                coverage.add(charge.cpu_ns);
            }
        }
        observation
    }
}
