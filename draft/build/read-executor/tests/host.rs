//! Development coverage through the ordinary library, without fixture cfg.
use llmlang_read_executor::{run, Balance, Child, Error, Receipt};
use std::fs::File;
use std::io::Write;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

fn receive(child: &mut Child<'_>) -> Receipt {
    let deadline = Instant::now() + Duration::from_secs(4);
    loop {
        if let Some(receipt) = child.receipt().unwrap() {
            return receipt;
        }
        assert!(Instant::now() < deadline);
        std::thread::yield_now();
    }
}

fn channel() -> (File, UnixStream) {
    let (a, b) = UnixStream::pair().unwrap();
    (File::from(OwnedFd::from(a)), b)
}

#[test]
fn late_owner_and_peer() {
    assert_eq!(run(12, |scope| {
        let (input, mut write) = channel();
        let mut a = scope.submit(input, 9).unwrap();
        let deadline = Instant::now() + Duration::from_secs(4);
        while a.dispatch().is_none() || !a.awaiting_offload() {
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        }
        let workers = a.dispatch().unwrap();
        assert_ne!(workers.source, workers.destination);
        assert_ne!(workers.destination, workers.provider);
        assert!(a.cancel());
        assert!(!a.cancel());
        assert!(matches!(scope.submit(File::open("/dev/zero").unwrap(), 4), Err(Error::Capacity)));
        let mut b = scope.submit(File::open("/dev/zero").unwrap(), 3).unwrap();
        let other = receive(&mut b);
        scope.close();
        assert!(matches!(scope.submit(File::open("/dev/null").unwrap(), 0), Err(Error::Closed)));
        write.write_all(b"test").unwrap();
        let receipt = receive(&mut a);
        assert_eq!(a.cancelled(), Some(true));
        assert_eq!(b.cancelled(), Some(false));
        assert_eq!(scope.balance().held, 12);
        assert!(matches!(a.take(&other), Err(Error::ForeignReceipt)));
        assert_eq!(a.take(&receipt).unwrap().unwrap(), b"test");
        assert!(matches!(a.take(&receipt), Err(Error::AlreadyTaken)));
        assert_eq!(b.take(&other).unwrap().unwrap(), [0; 3]);
        assert_eq!(scope.balance(), Balance { held: 0, spent: 7, available: 5, deliveries: 2 });
        19
    }), Some(19));
}

#[test]
fn discard_eof_and_read_error() {
    assert_eq!(run(8, |scope| {
        let mut a = scope.submit(File::open("/dev/zero").unwrap(), 8).unwrap();
        let stale = receive(&mut a);
        drop(a);
        assert_eq!(scope.balance().available, 8);
        let mut empty = scope.submit(File::open("/dev/null").unwrap(), 8).unwrap();
        let result = receive(&mut empty);
        assert!(matches!(empty.take(&stale), Err(Error::ForeignReceipt)));
        assert!(empty.take(&result).unwrap().unwrap().is_empty());
        let mut invalid = scope.submit(File::open(".").unwrap(), 1).unwrap();
        let error = receive(&mut invalid);
        assert!(invalid.take(&error).unwrap().is_err());
        assert_eq!(scope.balance(), Balance { held: 0, spent: 0, available: 8, deliveries: 2 });
        23
    }), Some(23));
}
