#[path = "../../../src/server/interval_accounting.rs"]
mod interval_accounting;

use interval_accounting::{Clock, Coverage, Error, Event, Ledger, Observation, Owner, Sample, Work};

const REQUESTER: Owner = Owner {
    task: 1,
    task_lifetime: 1,
    scope: 2,
    scope_lifetime: 1,
};
const PEER: Owner = Owner { task: 3, ..REQUESTER };
const SOURCE: Clock = Clock(1, 1);
const WORKER: Clock = Clock(2, 1);

fn sample(clock: Clock, cpu_ns: Option<u64>) -> Sample {
    Sample { clock, cpu_ns }
}

fn interval(work: Work, clock: Clock, start: u64, end: u64) -> Event {
    Event::Interval {
        work,
        enter: sample(clock, Some(start)),
        exit: sample(clock, Some(end)),
    }
}

#[test]
fn migration_and_delegation_keep_the_requesters_own_active_time_separate() {
    let mut ledger = Ledger::default();
    ledger.delegate(1, REQUESTER).unwrap();
    ledger.delegate(1, REQUESTER).unwrap();
    assert_eq!(ledger.delegate(1, PEER), Err(Error::ConflictingInvocation));

    let events = [
        interval(Work::Dispatch(REQUESTER), SOURCE, 10, 14),
        interval(Work::Dispatch(PEER), SOURCE, 14, 20),
        interval(Work::Delegated { invocation: 1 }, WORKER, 80, 88),
        interval(Work::Dispatch(REQUESTER), WORKER, 90, 92),
    ];
    // The recorder can receive completed events out of order across workers.
    for (index, event) in events.into_iter().enumerate().rev() {
        ledger.record(index as u64, event).unwrap();
        ledger.record(index as u64, event).unwrap();
    }
    let requester = ledger.observe(REQUESTER);
    assert_eq!(requester.own.exact_cpu_ns(), Some(6));
    assert_eq!(requester.delegated.exact_cpu_ns(), Some(8));
    assert_eq!(requester.total().exact_cpu_ns(), Some(14));
    assert_eq!(requester.total().measured_intervals, 3);
    assert_eq!(ledger.observe(PEER).total().exact_cpu_ns(), Some(6));
}

#[test]
fn a_segment_cannot_be_charged_again_under_another_attribution() {
    let mut ledger = Ledger::default();
    let own = interval(Work::Dispatch(REQUESTER), SOURCE, 10, 16);
    let delegated = interval(Work::Delegated { invocation: 1 }, SOURCE, 12, 14);
    ledger.record(1, own).unwrap();

    assert_eq!(ledger.record(2, delegated), Err(Error::UnknownInvocation));
    ledger.delegate(1, REQUESTER).unwrap();
    assert_eq!(ledger.record(1, delegated), Err(Error::ConflictingEvent));
    assert_eq!(ledger.record(2, delegated), Err(Error::OverlappingIntervals));

    // A rejected completion does not consume its segment ID.
    let valid = interval(Work::Delegated { invocation: 1 }, SOURCE, 16, 18);
    ledger.record(2, valid).unwrap();
    ledger.record(2, valid).unwrap();
    let observation = ledger.observe(REQUESTER);
    assert_eq!(observation.own.exact_cpu_ns(), Some(6));
    assert_eq!(observation.delegated.exact_cpu_ns(), Some(2));
}

#[test]
fn unavailable_samples_preserve_the_known_subtotal_and_are_distinct_from_zero() {
    let mut ledger = Ledger::default();
    assert_eq!(ledger.observe(REQUESTER).total().exact_cpu_ns(), None);
    ledger.record(1, interval(Work::Dispatch(REQUESTER), SOURCE, 10, 10)).unwrap();
    assert_eq!(ledger.observe(REQUESTER).own.exact_cpu_ns(), Some(0));

    ledger.delegate(1, REQUESTER).unwrap();
    let missing = Event::Interval {
        work: Work::Delegated { invocation: 1 },
        enter: sample(WORKER, Some(2)),
        exit: sample(WORKER, None),
    };
    ledger.record(2, missing).unwrap();
    ledger.record(2, missing).unwrap();
    ledger.record(3, interval(Work::Cleanup(REQUESTER), SOURCE, 10, 13)).unwrap();
    let observation = ledger.observe(REQUESTER);
    assert_eq!(observation.own.exact_cpu_ns(), Some(3));
    assert_eq!(observation.delegated.exact_cpu_ns(), None);
    assert_eq!(
        observation.total(),
        Coverage {
            known_cpu_ns: 3,
            measured_intervals: 2,
            unavailable_intervals: 1,
        }
    );
    assert_eq!(observation.total().exact_cpu_ns(), None);
}

#[test]
fn failed_dispatch_and_later_cleanup_keep_the_original_task_lifetime() {
    let mut ledger = Ledger::default();
    let failed = Event::AbortedDispatch(REQUESTER);
    ledger.record(1, failed).unwrap();
    ledger.record(1, failed).unwrap();
    assert_eq!(ledger.observe(REQUESTER), Observation::default());

    let cleanup = interval(Work::Cleanup(REQUESTER), WORKER, 36, 40);
    assert_eq!(ledger.record(1, cleanup), Err(Error::ConflictingEvent));
    ledger.record(2, cleanup).unwrap();

    let replacement = Owner { task_lifetime: 2, scope_lifetime: 2, ..REQUESTER };
    ledger.record(3, interval(Work::Dispatch(replacement), WORKER, 40, 46)).unwrap();
    ledger.record(2, cleanup).unwrap();
    assert_eq!(ledger.observe(REQUESTER).own.exact_cpu_ns(), Some(4));
    assert_eq!(ledger.observe(replacement).own.exact_cpu_ns(), Some(6));
}

#[test]
fn a_delta_requires_the_same_worker_clock_and_monotonic_samples() {
    let mut ledger = Ledger::default();
    let work = Work::Dispatch(REQUESTER);
    let enter = sample(SOURCE, Some(4));
    for different_clock in [WORKER, Clock(1, 2)] {
        let mismatched = Event::Interval {
            work,
            enter,
            exit: sample(different_clock, Some(8)),
        };
        assert_eq!(ledger.record(1, mismatched), Err(Error::ClockMismatch));
    }
    assert_eq!(ledger.record(1, interval(work, SOURCE, 4, 2)), Err(Error::ReversedClock));
    assert_eq!(ledger.observe(REQUESTER), Observation::default());
    ledger.record(1, interval(work, SOURCE, 4, 8)).unwrap();
    assert_eq!(ledger.observe(REQUESTER).own.exact_cpu_ns(), Some(4));
}

#[test]
fn totals_do_not_wrap_at_the_thread_clock_range() {
    let mut ledger = Ledger::default();
    let work = Work::Dispatch(REQUESTER);
    ledger.record(1, interval(work, SOURCE, 0, u64::MAX)).unwrap();
    ledger.record(2, interval(work, WORKER, 0, u64::MAX)).unwrap();
    assert_eq!(
        ledger.observe(REQUESTER).own.exact_cpu_ns(),
        Some(2 * u128::from(u64::MAX))
    );
}
