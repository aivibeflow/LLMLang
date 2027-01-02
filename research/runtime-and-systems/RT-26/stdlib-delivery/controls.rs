use provider::{Error, Pending, Receipt, Reply, Request};
use std::io::Write;

fn ready(p: &mut Pending<'_>) -> Receipt {
    loop {
        if let Some(receipt) = p.poll().unwrap() {
            return receipt;
        }
        std::thread::yield_now();
    }
}

fn file(owner: &provider::Owner<'_>) {
    use native::ReadOutcome::*;
    let mut a = [0xa5; 2];
    let mut b = [0xa5; 4];
    assert!(matches!(
        owner.submit(Request::Exact, &mut [0; 7]),
        Err(Error::Capacity)
    ));
    let mut first = owner.submit(Request::Read, &mut a).unwrap();
    assert!(matches!(
        owner.submit(Request::Read, &mut b),
        Err(Error::Busy)
    ));
    let receipt = ready(&mut first);
    assert_eq!(first.cancelled(), Some(false));
    assert_eq!(owner.balance(), (2, 0, 0));
    assert!(matches!(
        first.claim(&receipt),
        Ok(Reply::Read(Ok(Bytes(2))))
    ));
    assert!(matches!(first.claim(&receipt), Err(Error::AlreadyTaken)));
    let old = first.identity();
    drop(first);
    assert_eq!(a, [0, b'q']);
    let mut second = owner.submit(Request::Exact, &mut b).unwrap();
    assert_ne!(old.1, second.identity().1);
    let next = ready(&mut second);
    assert!(matches!(second.claim(&receipt), Err(Error::ForeignReceipt)));
    assert_eq!(owner.balance(), (4, 2, 1));
    match second.claim(&next).unwrap() {
        Reply::Exact(Err(e)) => {
            assert_eq!(e.cause, native::IoError::UnexpectedEof);
            assert_eq!(e.transferred, 3);
        }
        _ => panic!("expected partial transfer"),
    }
    drop(second);
    assert_eq!(b, [255, b'X', b'Y', 0xa5]);
    assert_eq!(owner.balance(), (0, 5, 2));
    let mut eof = owner.submit(Request::Read, &mut b[..1]).unwrap();
    let receipt = ready(&mut eof);
    assert!(matches!(eof.claim(&receipt), Ok(Reply::Read(Ok(Eof)))));
    drop(eof);
    assert_eq!(b[0], 255);
    assert_eq!(owner.balance(), (0, 5, 3));
}

fn pipe(owner: &provider::Owner<'_>, claim: bool) {
    // Linux FIONREAD on the parent's pipe. Wait for two bytes before
    // submission so zero afterwards witnesses consumption, never startup.
    unsafe extern "C" {
        fn ioctl(fd: i32, request: usize, ...) -> i32;
    }
    let available = || {
        let mut n = -1i32;
        // SAFETY: FIONREAD writes one int to this live, aligned output.
        assert_eq!(unsafe { ioctl(0, 0x541b, &mut n as *mut i32) }, 0);
        n
    };
    while available() != 2 {
        std::thread::yield_now();
    }
    let mut dst = [0xa5; 5];
    let mut child = owner.submit(Request::Exact, &mut dst).unwrap();
    while available() != 0 {
        std::thread::yield_now();
    }
    assert!(child.cancel());
    owner.revoke();
    assert!(child.poll().unwrap().is_none());
    assert_eq!(owner.balance(), (5, 0, 0));
    println!("release");
    std::io::stdout().flush().unwrap();
    let receipt = ready(&mut child);
    assert_eq!(child.cancelled(), Some(true));
    assert_eq!(owner.balance(), (5, 0, 0));
    if claim {
        match child.claim(&receipt).unwrap() {
            Reply::Exact(Err(e)) => {
                assert_eq!(e.cause, native::IoError::UnexpectedEof);
                assert_eq!(e.transferred, 2);
            }
            _ => panic!("expected two visible bytes"),
        }
    }
    drop(child);
    if claim {
        assert_eq!(dst, [b'a', b'b', 0xa5, 0xa5, 0xa5]);
        assert_eq!(owner.balance(), (0, 2, 1));
    } else {
        assert_eq!(dst, [0xa5; 5]);
        assert_eq!(owner.balance(), (0, 0, 0));
    }
    assert!(matches!(
        owner.submit(Request::Read, &mut dst[..1]),
        Err(Error::Closed)
    ));
}

fn main() {
    let mode = std::env::args().nth(1).unwrap();
    let (input, status) = provider::run(native::stdin().unwrap(), 6, |owner| {
        match mode.as_str() {
            "file" => file(owner),
            "claim" | "discard" => pipe(owner, mode == "claim"),
            _ => panic!("unknown control"),
        }
        0
    });
    assert_eq!(status, Some(0));
    native::close(input).unwrap();
}
