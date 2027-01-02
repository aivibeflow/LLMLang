//! ADR-056 diagnostic replay of observed dispatch boundaries.
//!
//! One capture uses one segment ID per interval and a clock identity per
//! worker lifetime. Both boundaries must be present, even when a boundary
//! has no sample. The capture itself defines which execution is observable.

use std::collections::BTreeMap;

use super::interval_accounting::{self, Event, Ledger, Owner, Sample, Work};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Boundary {
    Delegation { invocation: u64, requester: Owner },
    Enter { segment: u64, work: Work, sample: Sample },
    Leave { segment: u64, sample: Sample },
}

#[derive(Debug, Eq, PartialEq)]
pub(super) enum Error {
    ConflictingEnter(u64),
    EnterMissing(u64),
    LeaveMissing(u64),
    Delegation { invocation: u64, cause: interval_accounting::Error },
    Interval { segment: u64, cause: interval_accounting::Error },
}

struct Entry {
    work: Work,
    sample: Sample,
    closed: bool,
}

/// Rebuild one diagnostic ledger. Incomplete captures return an error rather
/// than an apparently complete subtotal. Explicit missing samples are valid
/// and remain unavailable in the observation.
pub(super) fn replay(trace: impl IntoIterator<Item = Boundary>) -> Result<Ledger, Error> {
    let mut ledger = Ledger::default();
    let mut entries = BTreeMap::<u64, Entry>::new();

    for boundary in trace {
        match boundary {
            Boundary::Delegation { invocation, requester } => {
                ledger.delegate(invocation, requester).map_err(|cause| Error::Delegation {
                    invocation,
                    cause,
                })?;
            }
            Boundary::Enter { segment, work, sample } => {
                let entry = entries.entry(segment).or_insert(Entry {
                    work,
                    sample,
                    closed: false,
                });
                if entry.work != work || entry.sample != sample {
                    return Err(Error::ConflictingEnter(segment));
                }
            }
            Boundary::Leave { segment, sample } => {
                let entry = entries.get_mut(&segment).ok_or(Error::EnterMissing(segment))?;
                ledger.record(segment, Event::Interval {
                    work: entry.work,
                    enter: entry.sample,
                    exit: sample,
                }).map_err(|cause| Error::Interval { segment, cause })?;
                entry.closed = true;
            }
        }
    }

    if let Some((&segment, _)) = entries.iter().find(|(_, entry)| !entry.closed) {
        return Err(Error::LeaveMissing(segment));
    }
    Ok(ledger)
}
