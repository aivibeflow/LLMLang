//! Independent record-grammar oracle for the unpublished ordinary validator.
//! This test models visible values and scopes. It uses neither the VIR
//! lowerer and checker nor the ordered source dispatch table.

use std::collections::BTreeSet;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Int,
    Bit,
    Array,
    Word,
    Reader,
}

#[derive(Clone, Copy)]
struct Value {
    kind: Kind,
    writable: bool,
}

#[derive(Clone, Copy)]
struct Scope {
    opener: usize,
    close_at: usize,
    closing_opcode: u8,
    saw_exit: bool,
}

use Kind::{Array, Bit, Int, Reader, Word};

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Snapshot {
    pub(super) count: usize,
    pub(super) visible: Vec<Option<(u8, bool)>>,
    pub(super) scope: Option<(usize, usize, u8, bool)>,
}

fn snapshot(count: usize, visible: &[Option<Value>], scope: Option<Scope>) -> Snapshot {
    Snapshot {
        count,
        visible: visible
            .iter()
            .map(|entry| {
                entry.map(|value| {
                    let tag = match value.kind {
                        Int => b'i',
                        Bit => b'b',
                        Array => b'a',
                        Word => b'u',
                        Reader => b'v',
                    };
                    (tag, value.writable)
                })
            })
            .collect(),
        scope: scope.map(|scope| {
            (
                scope.opener,
                scope.close_at,
                scope.closing_opcode,
                scope.saw_exit,
            )
        }),
    }
}

/// Return the successful opcode trace. Rejection at any record discards it.
fn accepted(frame: &[u8], callee: u8, mut observe: impl FnMut(Snapshot)) -> Option<BTreeSet<u8>> {
    let (header, body) = frame.split_at_checked(4)?;
    let [b'L', b'S', profile, arity] = *header else {
        return None;
    };
    let records = body.chunks_exact(5);
    let count = records.len();
    if !(1..=256).contains(&count) || !records.remainder().is_empty() || arity > 2 {
        return None;
    }
    let (guards, loops, storage, wide, reads) = match (profile, arity) {
        (b'1', _) => (false, false, false, false, false),
        (b'X', _) => (true, false, false, false, false),
        (b'L', _) => (true, true, false, false, false),
        (b'B', _) => (true, true, true, false, false),
        (b'W', _) => (true, true, true, true, false),
        (b'R', 2) => (true, false, false, false, true),
        _ => return None,
    };
    let mut visible = Vec::<Option<Value>>::with_capacity(count);
    let mut scope: Option<Scope> = None;
    let mut opcodes = BTreeSet::new();
    observe(snapshot(count, &visible, scope));
    for (ordinal, bytes) in records.enumerate() {
        let [op, a, b, c, d] = <[u8; 5]>::try_from(bytes).ok()?;
        let [first, second, third] = [a, b, c].map(usize::from);
        let get = |index: usize| visible.get(index).copied().flatten();
        let kind = |index| get(index).map(|value| value.kind);
        let (left, right) = (kind(first), kind(second));
        let closes = scope.filter(|block| block.close_at == ordinal);
        if closes.map(|block| block.closing_opcode)
            != Some(op).filter(|op| matches!(op, b'r' | b'e'))
        {
            return None;
        }
        let first_ref = |expected| left == Some(expected);
        let two_refs = |a, b| first_ref(a) && right == Some(b);
        let unary = [b, c, d] == [0; 3];
        let binary = [c, d] == [0; 2];
        let mut writable = false;
        let result = match op {
            b'c' => Some(Int),
            b'p' if a < arity && unary => Some(if reads && a == 0 { Reader } else { Int }),
            b'+' | b'-' | b'*' if binary && two_refs(Int, Int) => Some(Int),
            b't' if guards && a <= 1 && unary => Some(Bit),
            b'i' if guards && unary && first_ref(Int) => Some(Int),
            b'q' if guards && unary && first_ref(Bit) => Some(Bit),
            b'<' | b'=' if guards && binary && two_refs(Int, Int) => Some(Bit),
            b'b' if guards
                && scope.is_none()
                && first_ref(Bit)
                && binary
                && (ordinal + 2..count).contains(&second) =>
            {
                scope = Some(Scope {
                    opener: ordinal,
                    close_at: second - 1,
                    closing_opcode: b'r',
                    saw_exit: false,
                });
                None
            }
            b'r' if guards && unary && first_ref(Int) => None,
            b'm' | b'n'
                if loops
                    && scope.is_none()
                    && unary
                    && first_ref(if op == b'm' { Int } else { Bit }) =>
            {
                writable = true;
                left
            }
            b's' if loops
                && binary
                && left == right
                && get(first).is_some_and(|value| value.writable) =>
            {
                None
            }
            b'w' if loops && scope.is_none() && unary && (ordinal + 3..count).contains(&first) => {
                scope = Some(Scope {
                    opener: ordinal,
                    close_at: first - 1,
                    closing_opcode: b'e',
                    saw_exit: false,
                });
                None
            }
            b'x' if loops && binary && first_ref(Bit) => {
                let block = scope
                    .as_mut()
                    .filter(|block| block.closing_opcode == b'e' && block.close_at + 1 == second)?;
                block.saw_exit = true;
                None
            }
            b'e' if loops
                && unary
                && closes.is_some_and(|block| block.saw_exit && first == block.opener) =>
            {
                None
            }
            b'a' if storage && scope.is_none() && unary => Some(Array),
            b'A' if wide
                && scope.is_none()
                && binary
                && (1..=1285).contains(&u16::from_be_bytes([a, b])) =>
            {
                Some(Array)
            }
            b'l' if wide && unary && first_ref(Array) => Some(Int),
            b'd' if wide && d == 0 && two_refs(Array, Int) && kind(third) == Some(Int) => Some(Int),
            b'u' if storage && unary => Some(Word),
            b'j' if storage && unary && first_ref(Int) => Some(Word),
            b'k' if storage && unary && first_ref(Word) => Some(Int),
            b'R' if storage && binary && two_refs(Array, Int) => Some(Word),
            b'G' if reads && d == 0 && two_refs(Reader, Int) && kind(third) == Some(Int) => {
                Some(Int)
            }
            b'W' if storage && d == 0 && two_refs(Array, Int) && kind(third) == Some(Word) => None,
            b'C' if wide
                && a == 0
                && d == 0
                && match callee {
                    0 => b == 0 && c == 0,
                    1 => right == Some(Int) && c == 0,
                    2 => right == Some(Int) && kind(third) == Some(Int),
                    _ => false,
                } =>
            {
                Some(Int)
            }
            _ => return None,
        };
        if let Some(block) = closes {
            visible[block.opener + 1..].fill(None);
            scope = None;
        }
        visible.push(result.map(|kind| Value { kind, writable }));
        opcodes.insert(op);
        observe(snapshot(count, &visible, scope));
    }
    if scope.is_none() && visible.last()?.is_some_and(|value| value.kind == Int) {
        Some(opcodes)
    } else {
        None
    }
}

fn frame(profile: u8, arity: u8, records: &[[u8; 5]]) -> Vec<u8> {
    [b'L', b'S', profile, arity]
        .into_iter()
        .chain(records.iter().flatten().copied())
        .collect()
}

/// Agreement is finite. Even complete opcode coverage leaves operand, state
/// and path combinations absent from the corpus.
pub(super) fn check(mut execute: impl FnMut(&[u8], u8) -> (bool, Vec<Snapshot>)) {
    let seeds = [
        (
            b'1',
            2,
            0,
            vec![
                *b"c\0\0\0\0",
                *b"p\0\0\0\0",
                *b"+\0\x01\0\0",
                *b"-\x01\x02\0\0",
                *b"*\x02\x03\0\0",
            ],
        ),
        (
            b'X',
            0,
            0,
            vec![
                *b"c\0\0\0\0",
                *b"t\x01\0\0\0",
                *b"q\x01\0\0\0",
                *b"<\0\0\0\0",
                *b"=\0\0\0\0",
                *b"i\0\0\0\0",
                *b"b\x02\x09\0\0",
                *b"i\0\0\0\0",
                *b"r\x07\0\0\0",
                *b"c\0\0\0\0",
            ],
        ),
        (
            b'L',
            0,
            0,
            vec![
                *b"c\0\0\0\0",
                *b"t\x01\0\0\0",
                *b"m\0\0\0\0",
                *b"n\x01\0\0\0",
                *b"s\x02\0\0\0",
                *b"w\x09\0\0\0",
                *b"x\x01\x09\0\0",
                *b"c\0\0\0\0",
                *b"e\x05\0\0\0",
                *b"c\0\0\0\0",
            ],
        ),
        (
            b'W',
            0,
            2,
            vec![
                *b"a\0\0\0\0",
                *b"c\0\0\0\0",
                *b"A\x05\x05\0\0",
                *b"l\x02\0\0\0",
                *b"d\x02\x01\x03\0",
                *b"u\0\0\0\0",
                *b"j\x01\0\0\0",
                *b"k\x05\0\0\0",
                *b"R\0\x01\0\0",
                *b"W\0\x01\x05\0",
                *b"C\0\x01\x03\0",
            ],
        ),
        (
            b'R',
            2,
            0,
            vec![*b"p\0\0\0\0", *b"p\x01\0\0\0", *b"G\0\x01\x01\0"],
        ),
        (b'W', 0, 0, vec![*b"C\0\0\0\0"]),
        (b'W', 0, 1, vec![*b"c\0\0\0\0", *b"C\0\0\0\0"]),
    ];
    let mut cases = BTreeSet::new();
    let mut covered = BTreeSet::new();
    for (profile, arity, callee, records) in seeds {
        let frame = frame(profile, arity, &records);
        covered
            .extend(accepted(&frame, callee, |_| {}).expect("independently accepted grammar seed"));
        cases.insert((frame.clone(), callee));
        for i in 0..frame.len() {
            for byte in [0, 1, 2, 127, 255] {
                if frame[i] != byte {
                    let mut changed = frame.clone();
                    changed[i] = byte;
                    cases.insert((changed, callee));
                }
            }
        }
        if profile == b'X' || profile == b'L' {
            let mut escape = frame.clone();
            let escaped_index = 7;
            let last = escape.len() - 5;
            escape[last..].copy_from_slice(&[b'i', escaped_index, 0, 0, 0]);
            assert!(accepted(&escape, callee, |_| {}).is_none());
            cases.insert((escape, callee));
        }
        for callee in [0, 1, 2, 3, 255] {
            cases.insert((frame.clone(), callee));
        }
        cases.insert((frame[..frame.len() - 1].to_vec(), callee));
    }
    assert_eq!(
        covered,
        b"pc+-*tiq<=brmnswxeaAldujkRGWC".iter().copied().collect()
    );
    for count in [0, 1, 255, 256, 257] {
        cases.insert((frame(b'1', 0, &vec![*b"c\0\0\0\0"; count]), 0));
    }
    let mut accepted_count = 0;
    let mut checkpoints = 0;
    for (bytes, callee) in &cases {
        let mut trace = Vec::new();
        let expected = accepted(bytes, *callee, |snapshot| trace.push(snapshot)).is_some();
        checkpoints += trace.len();
        assert_eq!(
            execute(bytes, *callee),
            (expected, trace),
            "frame {bytes:?}, callee arity {callee}"
        );
        accepted_count += usize::from(expected);
    }
    println!(
        "Independent ordinary frame grammar: {accepted_count} accepted and {} rejected, {checkpoints} entry and backedge snapshots",
        cases.len() - accepted_count
    );
}
