#![allow(dead_code, unexpected_cfgs)]
#[path = "../../../../draft/src/server/mediated_read.rs"]
mod mediated_read;
#[path = "../../../../draft/src/server/read_quota.rs"]
mod read_quota;
mod managed_executor {
    include!("../../../../draft/src/server/native_local_tasks.rs");
    pub(super) use self::__llmlang_local_tasks::*;
}
use managed_executor::*;
use mediated_read::{
    Error, ManagedDelegatedRead, ManagedReadBinding, PartialReadError, SyncReadIssuer,
};
use read_quota::{Denial, ReadState};
use std::{
    future::{poll_fn, Future},
    net::UdpSocket,
    sync::{mpsc, Mutex},
    thread,
    time::Duration,
};
const LIMIT: Duration = Duration::from_secs(5);
extern "C" {
    fn clock_gettime(id: i32, t: *mut i64) -> i32;
    fn mmap(addr: *mut u8, len: usize, prot: i32, flags: i32, fd: i32, offset: i64) -> *mut u8;
    fn mincore(addr: *mut u8, len: usize, out: *mut u8) -> i32;
    fn munmap(addr: *mut u8, len: usize) -> i32;
    fn getpagesize() -> i32;
}
fn cpu() -> i64 {
    let mut t = [0i64; 2];
    // Linux x86-64 timespec, CLOCK_THREAD_CPUTIME_ID.
    assert_eq!(unsafe { clock_gettime(3, t.as_mut_ptr()) }, 0);
    t[0] * 1_000_000_000 + t[1]
}
fn mapping() -> (u8, u8) {
    // Private anonymous RW mapping, one vector byte per page.
    unsafe {
        assert_eq!(getpagesize(), 4096);
        let p = mmap(std::ptr::null_mut(), 8192, 3, 0x22, -1, 0);
        assert_ne!(p as isize, -1);
        assert!(!p.is_null());
        let sample = || {
            let mut v = [0u8; 2];
            assert_eq!(mincore(p, 8192, v.as_mut_ptr()), 0);
            (v[0] & 1) | ((v[1] & 1) << 1)
        };
        let before = sample();
        p.write_volatile(1);
        let after = sample();
        assert_eq!(munmap(p, 8192), 0);
        (before, after)
    }
}
async fn traced(task: &TaskCancel, label: &str, f: impl Future<Output = i64>) -> i64 {
    let mut f = std::pin::pin!(f);
    let mut first = None;
    poll_fn(|cx| {
        let id = first.get_or_insert_with(|| task_completion(task).unwrap());
        assert_eq!(id.matches_current_task(), Some(true));
        let start = cpu();
        let result = f.as_mut().poll(cx);
        let end = cpu();
        assert_eq!(id.matches_current_task(), Some(true));
        println!(
            "P {label} {:?} {start} {end} {}",
            thread::current().id(),
            result.is_ready()
        );
        result
    })
    .await
}
fn row(root: &SyncReadIssuer, event: &str) {
    let u = root.usage();
    let d = root.observe_deliveries().subtree;
    println!(
        "E {event} {} {} {} {}",
        u.held, u.spent, d.bytes, d.operations
    )
}
fn acknowledge(task: &TaskCancel, root: &SyncReadIssuer) {
    assert!(task_cancel(task));
    row(root, "ack");
    assert!(!task_cancel(task));
    row(root, "repeat");
}
#[test]
fn resumed() {
    for arm in ["early", "late", "partial", "after", "after_partial"] {
        println!("BEGIN {arm}");
        let early = arm == "early";
        let (entered, started) = mpsc::channel();
        let (release, gate) = mpsc::channel();
        let gate = Mutex::new(gate);
        let calls = Mutex::new(0);
        let (root, profile) = ManagedDelegatedRead::new(5, move |max| {
            let start = cpu();
            assert!(TaskCompletion::current_for_read_fixture().is_none());
            assert_eq!(max, 3);
            let mut count = calls.lock().unwrap();
            *count += 1;
            let (key, data, n) = match *count {
                1 => {
                    entered.send(()).unwrap();
                    gate.lock().unwrap().recv_timeout(LIMIT).unwrap();
                    ("A:1", b"AZxy", 2)
                }
                2 => ("B:3", b"BCDz", 3),
                _ => panic!("extra delegate"),
            };
            let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
            socket.set_read_timeout(Some(LIMIT)).unwrap();
            socket.connect(socket.local_addr().unwrap()).unwrap();
            assert_eq!(socket.send(data).unwrap(), 4);
            let mut buf = [0; 16];
            let len = socket.recv(&mut buf).unwrap();
            assert_eq!(&buf[..len], data);
            let (before, after) = mapping();
            let prefix = buf[..n].to_vec();
            let result = if arm.ends_with("partial") && n == 2 {
                Err(PartialReadError {
                    cause: std::io::ErrorKind::UnexpectedEof,
                    prefix,
                })
            } else {
                Ok(prefix)
            };
            println!(
                "D {key} {:?} {start} {} {} {n} 8192 {before} {after}",
                thread::current().id(),
                cpu(),
                std::str::from_utf8(&buf[..len]).unwrap()
            );
            result
        });
        let a = task_cancel_new();
        let b = task_cancel_new();
        let ac = root.shared_child(5).unwrap();
        let bc = root.shared_child(5).unwrap();
        let ao = ac.delivery_observer();
        let bo = bc.delivery_observer();
        let pair = task_run_cancellable_pair_i64(
            &a,
            traced(&a, "A", async {
                let binding = ManagedReadBinding::bind(task_completion(&a).unwrap(), ac).unwrap();
                let mut read = std::pin::pin!(profile.read(&binding, 1, 3));
                let mut resumed = false;
                let result = poll_fn(|cx| {
                    if resumed && !arm.starts_with("after") {
                        assert!(!early);
                        acknowledge(&a, &root);
                    }
                    resumed = true;
                    read.as_mut().poll(cx)
                })
                .await;
                assert!(!early);
                if !arm.starts_with("after") {
                    assert_eq!(result, Err(Error::OffloadUnavailable));
                    row(&root, "unavailable");
                    assert_eq!(
                        profile.read(&binding, 1, 3).await,
                        Err(Error::Recorded(ReadState::Discarded))
                    );
                    row(&root, "discarded");
                    return 12;
                }
                let result = result.unwrap();
                match &*result {
                    Ok(v) => {
                        assert_eq!(arm, "after");
                        assert_eq!(v, b"AZ");
                        row(&root, "AZ")
                    }
                    Err(e) => {
                        assert_eq!(arm, "after_partial");
                        assert_eq!(e.prefix, b"AZ");
                        assert_eq!(e.cause, std::io::ErrorKind::UnexpectedEof);
                        row(&root, "errorAZ")
                    }
                }
                acknowledge(&a, &root);
                assert_eq!(
                    profile.read(&binding, 1, 3).await,
                    Err(Error::Recorded(ReadState::Delivered(2)))
                );
                row(&root, "duplicate");
                11
            }),
            &b,
            traced(&b, "B", async {
                let owner = task_completion(&a).unwrap();
                assert!(matches!(
                    ManagedReadBinding::bind(owner.clone(), root.shared_child(5).unwrap()),
                    Err(Error::ScopeMismatch)
                ));
                let binding = ManagedReadBinding::bind(task_completion(&b).unwrap(), bc).unwrap();
                started.recv_timeout(LIMIT).unwrap();
                row(&root, "entered");
                let denied = Err(Error::Recorded(ReadState::Denied(Denial::Capacity)));
                assert_eq!(profile.read(&binding, 1, 3).await, denied);
                row(&root, "denied");
                if early {
                    acknowledge(&a, &root);
                    assert_eq!(profile.read(&binding, 2, 3).await, denied);
                    row(&root, "denied2");
                }
                release.send(()).unwrap();
                task_completion_wait(&owner).await;
                row(&root, "settled");
                assert_eq!(profile.read(&binding, 1, 3).await, denied);
                row(&root, "old");
                assert_eq!(
                    *profile.read(&binding, 3, 3).await.unwrap(),
                    Ok(b"BCD".to_vec())
                );
                row(&root, "BCD");
                22
            }),
        )
        .unwrap();
        assert_eq!(
            pair.first,
            if early {
                None
            } else if arm.starts_with("after") {
                Some(11)
            } else {
                Some(12)
            }
        );
        assert_eq!(pair.second, Some(22));
        let x = ao.observe().own;
        let y = bo.observe().own;
        println!(
            "END {} {} {} {}",
            x.bytes, x.operations, y.bytes, y.operations
        );
    }
}
