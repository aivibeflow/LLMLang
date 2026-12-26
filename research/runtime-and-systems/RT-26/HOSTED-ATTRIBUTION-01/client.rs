use llmlang_read_executor::{run, Child, Error};
use llmlang_read_executor::read_meter::{Limits, Trace, Event};
use std::io::{self, Write};
use std::os::fd::FromRawFd;
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

#[cfg(probe)]
extern "C" { fn watch(a: i32, c: i32, b: i32); fn dump(); }

fn wait(condition: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(12);
    while !condition() {
        assert!(Instant::now() < deadline);
        std::thread::yield_now();
    }
}
fn barrier(name: &str) {
    println!("barrier {name}");
    io::stdout().flush().unwrap();
    let mut line = String::new();
    io::stdin().read_line(&mut line).unwrap();
    assert_eq!(line, "next\n");
}
fn finish(mut child: Child<'_>, discard: bool) {
    let deadline = Instant::now() + Duration::from_secs(12);
    let receipt = loop {
        if let Some(r) = child.receipt().unwrap() { break r; }
        assert!(Instant::now() < deadline);
        std::thread::yield_now();
    };
    let (slot, id) = child.identity();
    let cancelled = child.cancelled().unwrap();
    let result = if discard { "drop".to_string() } else {
        let result = child.take(&receipt).unwrap();
        assert!(matches!(child.take(&receipt), Err(Error::AlreadyTaken)));
        match result {
            Ok(bytes) => bytes.iter().map(|b| format!("{b:02x}")).collect(),
            Err(e) => format!("{:?}", e.kind()),
        }
    };
    println!("finish {slot} {id} {cancelled} {result}");
}
fn emit(t: Trace) {
    let (g, i) = t.identity();
    for e in t.snapshot() {
        let line = match e {
            Event::Interval { phase, tid, start, end } =>
                format!("{phase:?} {tid} {} {}", start.unwrap(), end.unwrap()),
            Event::Check { decision, maximum, age_ns } =>
                format!("Check {decision:?} {maximum} {age_ns}"),
            Event::Buffer { logical, virtual_span, sampled_span, resident } =>
                format!("Buffer {logical} {virtual_span} {sampled_span} {}", resident.unwrap()),
            Event::Release { staging, dequeued } => format!("Release {staging} {}", dequeued.unwrap()),
        };
        println!("trace {g} {i} {line}");
    }
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let fd = |i: usize| args[i].parse::<i32>().unwrap();
    #[cfg(probe)]
    unsafe { watch(fd(1), fd(2), fd(3)); }
    let socket = |i| unsafe { UnixStream::from_raw_fd(fd(i)) };
    let arm = args[4].as_str();
    let limits = Limits {
        staging: if arm == "memory" { 49152 } else { 73728 },
        dequeued: if arm == "transport" { 49152 } else { 73728 },
        lifetime: Duration::from_secs(if arm == "expiry" { 5 } else { 90 }),
        spacing: Duration::from_secs(if arm == "rate" { 60 } else { 0 }),
    };
    assert_eq!(run(73728, |scope| {
        let gate = scope.streams(limits);
        let spare = scope.streams(limits);
        let (a, ta) = gate.submit(socket(1), 32768).unwrap();
        wait(|| a.awaiting_offload() && gate.usage().buffers.live_capacity == 32768);
        let other = if arm == "rate" { &spare } else { &gate };
        let (c, tc) = other.submit(socket(2), 16384).unwrap();
        wait(|| c.awaiting_offload() && other.usage().buffers.live_capacity == (if arm == "rate" { 16384 } else { 49152 }) && tc.snapshot().iter()
             .any(|e| matches!(e, Event::Check { .. })));
        let (b, tb) = gate.submit(socket(3), 24576).unwrap();
        wait(|| b.awaiting_offload());
        assert!(b.dispatch().is_none());
        assert_eq!(scope.balance().held, 73728);
        if arm != "normal" { assert!(a.cancel()); assert!(!a.cancel()); }
        if arm == "revoke" { assert!(gate.revoke()); assert!(!gate.revoke()); }
        if arm == "expiry" { std::thread::sleep(Duration::from_millis(5200)); }
        println!("queued {} {} {} {} {}", scope.balance().held, gate.usage().active, gate.usage().revoked, gate.usage().buffers.live_capacity, spare.usage().buffers.live_capacity);
        barrier("C");
        finish(c, false);
        finish(b, false);
        let u = gate.usage();
        println!("pending {} {} {} {} {}", scope.balance().held, scope.balance().spent, u.active, u.dequeued, u.buffers.live_capacity);
        barrier("A");
        finish(a, arm == "discard");
        let s = scope.balance();
        println!("ledger {} {} {} {}", s.held, s.spent, s.available, s.deliveries);
        for bank in [&gate, &spare] {
            let u = bank.usage();
            println!("bank {} {} {} {} {}", u.active,u.high_water,u.dequeued,u.starts,u.revoked);
        }
        for bank in [&gate, &spare] {
            let b = bank.usage().buffers;
            println!("buffers {} {} {} {} {} {}", b.live_capacity, b.peak_capacity,
                     b.initialized_bytes, b.sampled_bytes, b.resident_bytes, b.unsampled_buffers);
        }
        for trace in [ta, tc, tb] { emit(trace); }
        0
    }), Some(0));
    #[cfg(probe)]
    unsafe { dump(); }
}
