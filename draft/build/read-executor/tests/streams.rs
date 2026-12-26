use llmlang_read_executor::{run, Child, Error};
use llmlang_read_executor::read_meter::{Decision, Event, Limits, Phase};
use std::io::{ErrorKind, Write};
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

fn take(child: &mut Child<'_>) -> std::io::Result<Vec<u8>> {
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        if let Some(r) = child.receipt().unwrap() {
            let result = child.take(&r).unwrap();
            assert!(matches!(child.take(&r), Err(Error::AlreadyTaken)));
            return result;
        }
        assert!(Instant::now() < deadline);
        std::thread::yield_now();
    }
}

fn limits() -> Limits {
    Limits { lifetime: Duration::from_secs(90), spacing: Duration::ZERO,
             staging: 32768, dequeued: 32768 }
}

#[test]
fn live_close_and_partial_coverage() {
    assert_eq!(run(50000, |scope| {
        let gate = scope.streams(limits());
        let (a, mut peer) = UnixStream::pair().unwrap();
        let (mut child, trace) = gate.submit(a, 32768).unwrap();
        let until = Instant::now() + Duration::from_secs(8);
        while gate.usage().active == 0 || !child.awaiting_offload() {
            assert!(Instant::now() < until);
            std::thread::yield_now();
        }
        assert!(gate.revoke());
        assert!(!gate.revoke());
        assert!(child.cancel());
        peer.write_all(b"credit").unwrap();
        assert_eq!(take(&mut child).unwrap(), b"credit");
        assert_eq!(child.cancelled(), Some(true));
        let (b, _other) = UnixStream::pair().unwrap();
        let (mut denied, later) = gate.submit(b, 9).unwrap();
        assert_eq!(take(&mut denied).unwrap_err().kind(), ErrorKind::PermissionDenied);
        assert_eq!(later.identity().0, trace.identity().0);
        assert_ne!(later.identity().1, trace.identity().1);
        assert!(later.snapshot().iter().any(|e| matches!(e, Event::Check { decision: Decision::Revoked, .. })));
        assert_eq!(gate.usage().active, 0);
        assert_eq!(gate.usage().dequeued, 6);
        assert_eq!(scope.balance().spent, 6);
        assert_eq!(trace.snapshot().iter().filter(|e| matches!(e, Event::Interval {
            phase: Phase::Cleanup(0), start: Some(_), end: Some(_), .. })).count(), 1);
        assert!(trace.snapshot().iter().any(|e| matches!(e, Event::Buffer {
            resident: Some(_), sampled_span: 28672.., .. })));
        0
    }), Some(0));
}

#[test]
fn no_implicit_fallback() {
    assert_eq!(run(44, |scope| {
        for (policy, reason) in [
            (Limits { lifetime: Duration::ZERO, ..limits() }, Decision::Expired),
            (Limits { staging: 2, ..limits() }, Decision::Staging),
            (Limits { dequeued: 2, ..limits() }, Decision::Transport),
            (Limits { spacing: Duration::from_secs(90), ..limits() }, Decision::Rate),
        ] {
            let gate = scope.streams(policy);
            if reason == Decision::Rate {
                let (a, mut p) = UnixStream::pair().unwrap();
                p.write_all(b"x").unwrap();
                let (mut first, _) = gate.submit(a, 1).unwrap();
                assert_eq!(take(&mut first).unwrap(), b"x");
            }
            let (b, mut p) = UnixStream::pair().unwrap();
            p.write_all(b"xyz").unwrap();
            let (mut next, trace) = gate.submit(b, 3).unwrap();
            assert_eq!(take(&mut next).unwrap_err().kind(), ErrorKind::PermissionDenied);
            assert!(trace.snapshot().iter().any(|e| matches!(e, Event::Check { decision, .. } if *decision == reason)));
            assert!(!trace.snapshot().iter().any(|e| matches!(e, Event::Buffer { .. })));
        }
        0
    }), Some(0));
}

#[test]
fn concurrent_capacity_and_uncovered_tail() {
    assert_eq!(run(20000, |scope| {
        let grant = scope.streams(limits());
        let (a, mut left) = UnixStream::pair().unwrap();
        let (b, mut right) = UnixStream::pair().unwrap();
        let (mut first, trace) = grant.submit(a, 12289).unwrap();
        let (mut second, _) = grant.submit(b, 39).unwrap();
        let deadline = Instant::now() + Duration::from_secs(8);
        while grant.usage().buffers.live_capacity != 12328 {
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        }
        right.write_all(b"short").unwrap();
        assert_eq!(take(&mut second).unwrap(), b"short");
        let partial = grant.usage().buffers;
        assert_eq!(partial.live_capacity, 12289);
        assert_eq!(partial.unsampled_buffers, 1);
        assert_eq!(partial.initialized_bytes, 39);
        assert_eq!(partial.sampled_bytes, 0);
        left.write_all(b"data").unwrap();
        assert_eq!(take(&mut first).unwrap(), b"data");
        let usage = grant.usage().buffers;
        assert_eq!(usage.live_capacity, 0);
        assert_eq!(usage.peak_capacity, 12328);
        assert_eq!(usage.initialized_bytes, 12328);
        assert_eq!(usage.unsampled_buffers, 1);
        assert_eq!(scope.balance().spent, 9);
        assert!(trace.snapshot().iter().any(|e| matches!(e, Event::Buffer {
            sampled_span, resident: Some(bytes), ..
        } if usage.sampled_bytes == *sampled_span as u128
            && usage.resident_bytes == *bytes as u128 && *sampled_span >= 8192)));
        0
    }), Some(0));
}
