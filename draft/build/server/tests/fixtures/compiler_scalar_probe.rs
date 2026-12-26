// Instrumentation for the pinned internal callable branch only. No entry to
// the installed compiler. Inputs are the three checked, embedded fixtures.
#![allow(dead_code, unused_assignments, unused_variables, unused_parens)]
type USize = usize;
type U8 = u8;
type Allocation<T> = Vec<T>;
type Result<T> = std::result::Result<T, ()>;
fn refused() {}
fn validation(_: impl std::fmt::Display) {}

mod slice {
    pub fn len<T>(a: &[T]) -> usize {
        a.len()
    }
}
use std::cell::RefCell;
#[derive(Default)]
struct Trace {
    limit: usize,
    denied: bool,
    fail_io: bool,
    private: Vec<u8>,
    tokens: Vec<Vec<u8>>,
    chunks: Vec<Vec<u8>>,
    tickets: Vec<usize>,
}
thread_local!(static STATE: RefCell<Trace> = RefCell::new(Trace::default()));
mod allocation {
    use super::*;
    pub fn try_values(n: usize) -> Option<Vec<u8>> {
        STATE.with_borrow(|s| (!s.denied).then(|| Vec::with_capacity(n)))
    }
    pub fn push(v: &mut Vec<u8>, b: u8) -> Result<()> {
        assert!(v.len() < v.capacity());
        if STATE.with_borrow(|s| s.limit == v.len()) {
            return Err(());
        }
        v.push(b);
        Ok(())
    }
    pub fn into_values(v: Vec<u8>) -> Vec<u8> {
        v
    }
}
mod stdlib {
    pub mod io {
        use super::super::*;
        pub fn stdout() -> Result<()> {
            Ok(())
        }
        pub fn write_all(_: &mut (), data: &[u8]) -> Result<()> {
            STATE.with_borrow_mut(|s| {
                assert!(s.private.is_empty());
                if s.fail_io {
                    s.private.extend_from_slice(&data[..data.len() / 2]);
                    return Err(());
                }
                s.private.extend_from_slice(data);
                Ok(())
            })
        }
    }
}

include!("branch.rs");
include!("mutants.rs");
include!("checker.rs");

fn probe(packet: &[u8], expected: &[u8], lexical: &[u8], negatives: &[u8]) {
    let members = unit::parse(packet).unwrap();
    for end in 0..packet.len() {
        assert!(unit::parse(&packet[..end]).is_none());
    }
    {
        let mut data = negatives;
        while !data.is_empty() {
            let n = u16::from_le_bytes(data[..2].try_into().unwrap()) as usize;
            assert!(unit::parse(&data[2..2 + n]).is_none());
            data = &data[2 + n..];
        }
    }
    let mut args = vec![b"--internal-bootstrap-callable-v1".to_vec()];
    for m in &members {
        args.extend(
            [
                m.implementation.as_bytes(),
                m.signature.as_bytes(),
                m.body.as_bytes(),
                m.authority,
            ]
            .map(Vec::from),
        );
    }
    let execute = |args: &[Vec<u8>], limit, denied, fail_io| {
        STATE.replace(Trace {
            limit,
            denied,
            fail_io,
            ..Trace::default()
        });
        let status = branch(args);
        (status, STATE.take())
    };
    let n = expected.len();
    let (status, t) = execute(&args, n, false, false);
    assert_eq!(status, 0);
    assert_eq!(t.private, expected);
    assert_eq!(t.tokens.join(&0), lexical);
    assert_eq!(t.tickets, [0]);
    assert_eq!(t.chunks.concat(), expected);
    for chunk in &t.chunks {
        if !chunk.is_empty() {
            for b in chunk {
                print!("{b:02x}");
            }
            print!(" ");
        }
    }
    println!();
    assert!(check_output(&members, std::str::from_utf8(expected).unwrap()).is_ok());
    let mut damaged = expected.to_vec();
    for end in 0..n {
        assert!(check_output(&members, std::str::from_utf8(&expected[..end]).unwrap()).is_err());
        damaged[end] ^= 1;
        assert!(check_output(&members, std::str::from_utf8(&damaged).unwrap()).is_err());
        damaged[end] ^= 1;
        let (status, t) = execute(&args, end, false, false);
        assert_eq!(status, 2);
        assert!(t.private.is_empty());
    }
    damaged.push(b' ');
    assert!(check_output(&members, std::str::from_utf8(&damaged).unwrap()).is_err());
    let (status, t) = execute(&args, n, true, false);
    assert_eq!(status, 2);
    assert!(t.private.is_empty());
    let (status, t) = execute(&args, n, false, true);
    assert_eq!(status, 2);
    assert_eq!(t.private, &expected[..n / 2]);
    for (i, mutant) in MUTANTS.into_iter().enumerate() {
        STATE.replace(Trace {
            limit: 65536,
            ..Trace::default()
        });
        let status = mutant(&args);
        let partial = STATE.take().private;
        if i < 4 {
            assert_eq!(status, 0);
            assert_ne!(partial, expected);
            assert!(check_output(&members, std::str::from_utf8(&partial).unwrap()).is_err());
        } else {
            assert_eq!(status, 1);
            assert!(partial.is_empty());
        }
    }
    let last = args.len() - 2;
    args[last].pop();
    let (status, t) = execute(&args, n, false, false);
    assert_eq!(status, 1);
    assert!(t.private.is_empty());
}
include!("fixtures.rs");
