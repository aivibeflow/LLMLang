use llmlang_native::LlmlangError;
use std::{cell::RefCell, collections::VecDeque, rc::Rc};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Boundary {
    Stdin,
    Read,
    Stdout,
    Write,
}

use Boundary::*;

struct LoanOwner {
    input: bool,
    events: Rc<RefCell<Vec<&'static str>>>,
}
impl Drop for LoanOwner {
    fn drop(&mut self) {
        self.events.borrow_mut().push(if self.input {
            "drop:stdin"
        } else {
            "drop:stdout"
        });
    }
}

enum ReadStep {
    Data(Vec<u8>),
    Interrupted,
    Eof,
}

struct Script {
    outer: Option<Boundary>,
    inner: Option<Boundary>,
    events: Rc<RefCell<Vec<&'static str>>>,
    reads: VecDeque<ReadStep>,
    written: Vec<u8>,
    consumed: usize,
}

impl Script {
    fn new(bytes: &[u8], outer: Option<Boundary>, inner: Option<Boundary>) -> Self {
        Self {
            outer,
            inner,
            events: Rc::new(RefCell::new(Vec::new())),
            written: Vec::new(),
            consumed: 0,
            reads: VecDeque::from([
                ReadStep::Interrupted,
                ReadStep::Data(bytes.to_vec()),
                ReadStep::Eof,
            ]),
        }
    }

    fn event(&self, boundary: Boundary, name: &'static str) -> Result<bool, LlmlangError> {
        self.events.borrow_mut().push(name);
        if self.outer == Some(boundary) {
            return Err(LlmlangError::DivisionByZero);
        }
        Ok(self.inner != Some(boundary))
    }

    fn acquisition(
        &self,
        boundary: Boundary,
        name: &'static str,
    ) -> Result<Result<LoanOwner, IoError>, LlmlangError> {
        Ok(if self.event(boundary, name)? {
            Ok(LoanOwner {
                input: boundary == Stdin,
                events: Rc::clone(&self.events),
            })
        } else {
            Err(IoError::InvalidAccess)
        })
    }
}

impl Stdio for Script {
    type File = LoanOwner;
    fn stdin(&mut self) -> Result<Result<Self::File, IoError>, LlmlangError> {
        self.acquisition(Stdin, "stdin")
    }
    fn stdout(&mut self) -> Result<Result<Self::File, IoError>, LlmlangError> {
        self.acquisition(Stdout, "stdout")
    }
    fn read(
        &mut self,
        owner: &mut Self::File,
        dst: &mut [u8],
    ) -> Result<Result<ReadOutcome, IoError>, LlmlangError> {
        assert!(owner.input);
        if !self.event(Read, "read")? {
            return Ok(Err(IoError::InvalidAccess));
        }
        assert_eq!(dst.len(), 1285 - self.consumed);
        let reply = match self
            .reads
            .pop_front()
            .expect("exactly one call per read event")
        {
            ReadStep::Interrupted => Err(IoError::Interrupted),
            ReadStep::Eof => Ok(ReadOutcome::Eof),
            ReadStep::Data(bytes) => {
                dst[..bytes.len()].copy_from_slice(&bytes);
                self.consumed += bytes.len();
                Ok(ReadOutcome::Bytes(bytes.len() as u64))
            }
        };
        Ok(reply)
    }
    fn write_all(
        &mut self,
        owner: &mut Self::File,
        src: &[u8],
    ) -> Result<Result<(), TransferError>, LlmlangError> {
        assert!(!owner.input);
        Ok(if self.event(Write, "write")? {
            self.written.extend_from_slice(src);
            Ok(())
        } else {
            Err(TransferError {
                transferred: 0,
                cause: IoError::InvalidAccess,
            })
        })
    }
}

fn scenario(bytes: &[u8], validate_result: bool, outer: Option<Boundary>, inner: Option<Boundary>) {
    let mut old = Script::new(bytes, None, inner);
    let mut current = Script::new(bytes, outer, inner);
    let expected_events: &[&str] = match outer.or(inner) {
        Some(Stdin) => &["stdin"],
        Some(Read) => &["stdin", "read", "drop:stdin"],
        Some(Stdout) => &["stdin", "read", "read", "read", "stdout", "drop:stdin"],
        Some(Write) => &[
            "stdin",
            "read",
            "read",
            "read",
            "stdout",
            "write",
            "drop:stdout",
            "drop:stdin",
        ],
        None => &[],
    };
    let projection = |data: &[u8], helper: bool, arity: u8| {
        let mut out = vec![u8::from(helper), arity];
        out.extend_from_slice(data);
        out
    };
    let validate = |_: &[u8], _: u8| validate_result;
    let result = active_frame(&mut current, validate, projection);
    if outer.is_some() {
        assert!(matches!(result, Err(LlmlangError::DivisionByZero)));
        assert_eq!(current.events.borrow().as_slice(), expected_events);
        assert!(current.written.is_empty());
    } else {
        let legacy = archived_frame(&mut old, validate, projection);
        assert_eq!(result.unwrap(), legacy);
        assert_eq!(*current.events.borrow(), *old.events.borrow());
        assert_eq!(current.written, old.written);
        let expected_status = if inner.is_some() {
            2
        } else if !validate_result || bytes == b"LSC\0\0" {
            1
        } else {
            0
        };
        assert_eq!(legacy, expected_status);
        if inner.is_some() {
            assert_eq!(current.events.borrow().as_slice(), expected_events);
            assert!(current.written.is_empty());
        } else if expected_status == 0 {
            let expected = if bytes.starts_with(b"LSC") {
                [&[1, 255][..], &bytes[5..14], &[0, 2], &bytes[14..]].concat()
            } else {
                [&[0, 255][..], bytes].concat()
            };
            assert_eq!(current.written, expected);
            assert_eq!(
                current.events.borrow().as_slice(),
                &[
                    "stdin",
                    "read",
                    "read",
                    "read",
                    "stdout",
                    "write",
                    "drop:stdout",
                    "drop:stdin"
                ]
            );
        } else {
            assert_eq!(
                current.events.borrow().as_slice(),
                &["stdin", "read", "read", "read", "drop:stdin"]
            );
            assert!(current.written.is_empty());
        }
    }
}

fn main() {
    let command = std::env::args().nth(1).unwrap_or_default();
    if command == "native" || command == "wrong-input" || command == "wrong-output" {
        let result = active_frame(
            &mut ActiveStdio,
            |bytes, arity| {
                assert_eq!(arity, 255);
                bytes == b"LS1\x00p\x00\xff\x00\x01"
            },
            |bytes, helper, arity| {
                assert!(!helper);
                assert_eq!(arity, 255);
                let mut out = b"tested:".to_vec();
                out.extend_from_slice(bytes);
                out
            },
        );
        assert_eq!(result.unwrap(), if command == "native" { 0 } else { 2 });
        return;
    }
    assert!(command.is_empty());
    let single = b"LS1\x00p\x00\xff\x00\x01";
    let pair = b"LSC\x00\x09LSW\x02p\x00\xff\x00\x01LSW\x00p\x01\xff\x00\x01";
    for boundary in [Stdin, Read, Stdout, Write] {
        scenario(single, true, None, Some(boundary));
        scenario(single, true, Some(boundary), None);
    }
    for (frame, validate) in [
        (single.as_slice(), true),
        (pair.as_slice(), true),
        (b"LSC\0\0".as_slice(), true),
        (single.as_slice(), false),
    ] {
        scenario(frame, validate, None, None);
    }
}
