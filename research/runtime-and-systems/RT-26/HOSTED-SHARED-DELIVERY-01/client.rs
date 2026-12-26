// Public API consumer, linked to the release library. No private module access.
use llmlang_read_executor::{run, Child, Receipt, Scope};
use std::fs::File;
use std::io::{self, Write};
use std::os::fd::FromRawFd;
use std::thread;
use std::time::{Duration, Instant};

#[cfg(observe_calls)]
extern "C" {
    fn watch_pipes(a: i32, b: i32);
    fn observation(which: i32, field: i32) -> i64;
}

fn counters() -> Vec<i64> {
    #[cfg(observe_calls)]
    return (0..10).map(|n| unsafe { observation(n / 5, n % 5) }).collect();
    #[cfg(not(observe_calls))]
    Vec::new()
}

fn event(scope: &Scope<'_>, phase: &str, outcome: impl std::fmt::Debug) {
    let b = scope.balance();
    println!("{}|{}|{}|{}|{}|{:?}|{:?}", phase, b.held, b.spent, b.available,
             b.deliveries, outcome, counters());
    io::stdout().flush().unwrap();
    let mut ack = String::new();
    io::stdin().read_line(&mut ack).unwrap();
    assert_eq!(ack, "next\n");
}

fn wait(mut done: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    while !done() {
        assert!(Instant::now() < end);
        thread::yield_now();
    }
}

fn terminal(child: &mut Child<'_>) -> Receipt {
    wait(|| child.cancelled().is_some());
    child.receipt().unwrap().unwrap()
}

fn competitor(scope: &Scope<'_>, peer: &File, phase: &str) {
    let request = scope.submit(peer.try_clone().unwrap(), 3);
    event(scope, phase, request.as_ref().map(|c| c.identity()));
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let a_fd: i32 = args[1].parse().unwrap();
    let b_fd: i32 = args[2].parse().unwrap();
    let arm = &args[3];
    // Both descriptors are supplied exclusively to this process by pass_fds.
    let (input, peer) = unsafe { (File::from_raw_fd(a_fd), File::from_raw_fd(b_fd)) };
    let mut old = None;
    run(1, |scope| {
        let mut other = scope.submit(File::open("/dev/null").unwrap(), 1).unwrap();
        old = Some((other.identity(), terminal(&mut other)));
        0
    }).unwrap();
    let (old_id, stale) = old.unwrap();
    #[cfg(observe_calls)]
    unsafe { watch_pipes(a_fd, b_fd) };
    run(5, |scope| {
        event(scope, "begin", old_id);
        let mut a = scope.submit(input, 3).unwrap();
        wait(|| a.awaiting_offload() && a.dispatch().is_some()
             && counters().first().map_or(true, |n| *n > 0));
        event(scope, "entered", (a.identity(), a.dispatch().unwrap()));
        competitor(scope, &peer, "early");
        let ack = if arm == "normal" { None } else { Some((a.cancel(), a.cancel())) };
        event(scope, "ack", (ack, a.awaiting_offload(), a.cancelled()));
        competitor(scope, &peer, "release");
        let first = terminal(&mut a);
        event(scope, "terminal", a.cancelled());
        competitor(scope, &peer, "ready");
        event(scope, "foreign", a.take(&stale));
        if arm == "discard" {
            drop(a);
            event(scope, "discard", ());
        } else {
            event(scope, "take", a.take(&first));
            event(scope, "replay", a.take(&first.clone()));
        }
        let mut b = scope.submit(peer, 3).unwrap();
        let second = terminal(&mut b);
        event(scope, "peer", (b.identity(), b.cancelled(), b.dispatch().unwrap()));
        event(scope, "mismatch", b.take(&first));
        event(scope, "final", b.take(&second));
        event(scope, "again", b.take(&second));
        0
    }).unwrap();
}
