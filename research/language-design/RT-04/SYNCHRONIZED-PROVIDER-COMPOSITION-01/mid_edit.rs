include!("../../../../draft/src/server/native_region_runtime.rs");

use __llmlang_region::{admit, read, update};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Barrier;
use std::thread;

#[derive(Clone, Copy)]
struct Account {
    balance: i64,
}

#[derive(Clone, Copy)]
struct Ledger {
    left: Account,
    right: Account,
    journal: i64,
}

fn ledger(left: i64, right: i64, journal: i64) -> Ledger {
    Ledger { left: Account { balance: left }, right: Account { balance: right }, journal }
}

fn value(ledger: &Ledger) -> [i64; 3] {
    [ledger.left.balance, ledger.right.balance, ledger.journal]
}

fn valid(candidate: &Ledger) -> bool {
    candidate.left.balance + candidate.right.balance == 13
}

fn main() {
    for accept in [true, false] {
        let region = admit::<_, 0, 0>(ledger(9, 4, 0), valid, |_, candidate| valid(candidate)).unwrap();
        let staged = Barrier::new(2);
        let release = Barrier::new(2);
        let competing_entered = AtomicBool::new(false);
        let (during, competing_accepted, accepted) = thread::scope(|scope| {
            let primary = scope.spawn(|| update(&region, 3, |candidate, amount| {
                candidate.left.balance -= amount;
                staged.wait();
                release.wait();
                candidate.right.balance += if accept { amount } else { amount - 1 };
                candidate.journal = 1;
                Some(true)
            }));
            staged.wait();
            let visible = read(&region, value);
            let competitor = scope.spawn(|| update(&region, 1, |candidate, amount| {
                competing_entered.store(true, Ordering::SeqCst);
                candidate.left.balance -= amount;
                candidate.right.balance += amount;
                Some(true)
            }));
            let competing_accepted = competitor.join().unwrap();
            release.wait();
            (visible, competing_accepted, primary.join().unwrap())
        });
        let after = read(&region, value);
        let retry = if accept { "null".to_owned() } else {
            assert!(update(&region, 3, |candidate, _| {
                *candidate = ledger(6, 7, 1);
                Some(true)
            }));
            format!("{:?}", read(&region, value))
        };
        println!(concat!("{{\"accepted\": {}, \"during\": {:?}, \"competing_writer_entered\": {}, ",
                         "\"competing_writer_accepted\": {}, \"after\": {:?}, \"retry\": {}}}"),
                 accepted, during, competing_entered.load(Ordering::SeqCst), competing_accepted, after, retry);
    }
}
