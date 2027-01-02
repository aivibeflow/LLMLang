//! Prove disjuncts of a bounded trim/copy failure query separately. Each
//! abstract value denotes an exact symbolic term or an overapproximation.
//! Only a definite false result in every cell discharges a disjunct.
use super::Expr::{self, Atom};
use std::collections::BTreeMap;

const N: usize = 20;
const MAX: i128 = u64::MAX as i128;
const HEADER: &str = "(define-fun max_usize () Int 18446744073709551615)
(declare-const capacity Int)
(declare-const probe Int)
(declare-const old_byte Int)
(assert (<= 0 capacity max_usize))
";

type Id = usize;
#[derive(Clone, Copy)]
enum Op {
    Input(Value),
    Trimmed,
    Probe,
    Read(bool, Id),
    Add(Id, Id, bool),
    Lt(Id, Id, bool),
    Eq(Id, Id),
    Not(Id),
    And(Id, Id),
    If(Id, Id, Id),
}

#[derive(Clone, Copy)]
enum Value {
    Unknown,
    Bool(bool),
    Number(i128),
    Capacity(i128), // capacity plus a signed displacement
    Field(usize),
    Old,
    Prefix,  // probe < capacity - N
    Outside, // probe >= capacity
}
use Value::*;

#[derive(Default)]
struct Job {
    names: BTreeMap<String, Id>,
    ops: Vec<Op>,
    boolean: Vec<bool>,
    arrays: Vec<[usize; N]>,
    failures: Vec<Id>,
}

impl Job {
    fn push(&mut self, op: Op, boolean: bool) -> Option<Id> {
        let id = self.ops.len();
        if id >= 2048 {
            return None;
        }
        self.ops.push(op);
        self.boolean.push(boolean);
        Some(id)
    }

    fn typed(&mut self, x: &Expr, boolean: bool) -> Option<Id> {
        let id = self.term(x)?;
        (self.boolean[id] == boolean).then_some(id)
    }

    fn term(&mut self, x: &Expr) -> Option<Id> {
        if let Some(name) = x.atom() {
            if let Some(id) = self.names.get(name) {
                return Some(*id);
            }
            if name == "true" {
                return self.push(Op::Input(Bool(true)), true);
            }
            let n = name.parse::<u64>().ok()?;
            if n.to_string() != name {
                return None;
            }
            return self.push(Op::Input(Number(n.into())), false);
        }
        let (op, args) = x.list()?.split_first()?;
        let op = op.atom()?;
        match (op, args) {
            ("select", [array, i]) => {
                let expected = match array.atom()? {
                    "actual_digits" => false,
                    "expected_digits" => true,
                    _ => return None,
                };
                let index = self.typed(i, false)?;
                self.push(Op::Read(expected, index), false)
            }
            ("+" | "-", [a, b]) => {
                let a = self.typed(a, false)?;
                let b = self.typed(b, false)?;
                self.push(Op::Add(a, b, op == "-"), false)
            }
            ("<" | "<=", [a, b]) => {
                let a = self.typed(a, false)?;
                let b = self.typed(b, false)?;
                self.push(Op::Lt(a, b, op == "<="), true)
            }
            ("<=", [a, b, c]) => {
                let a = self.typed(a, false)?;
                let b = self.typed(b, false)?;
                let c = self.typed(c, false)?;
                let l = self.push(Op::Lt(a, b, true), true)?;
                let r = self.push(Op::Lt(b, c, true), true)?;
                self.push(Op::And(l, r), true)
            }
            ("=" | "distinct", [a, b]) => {
                let a = self.term(a)?;
                let b = self.typed(b, self.boolean[a])?;
                let eq = self.push(Op::Eq(a, b), true)?;
                if op == "=" {
                    Some(eq)
                } else {
                    self.push(Op::Not(eq), true)
                }
            }
            ("and", [a, b, rest @ ..]) => {
                let mut id = self.typed(a, true)?;
                for arg in std::iter::once(b).chain(rest) {
                    let next = self.typed(arg, true)?;
                    id = self.push(Op::And(id, next), true)?;
                }
                Some(id)
            }
            ("not", [a]) => {
                let a = self.typed(a, true)?;
                self.push(Op::Not(a), true)
            }
            ("ite", [cond, a, b]) => {
                let cond = self.typed(cond, true)?;
                let a = self.typed(a, false)?;
                let b = self.typed(b, false)?;
                self.push(Op::If(cond, a, b), false)
            }
            _ => None,
        }
    }

    fn parse(wire: &str) -> Option<Self> {
        if wire.len() > 24_576
            || !wire
                .bytes()
                .all(|b| b.is_ascii_graphic() || matches!(b, 9 | 10 | 13 | 32))
        {
            return None;
        }
        let mut rest = wire.strip_prefix(HEADER)?;
        let mut job = Self::default();
        for (name, op) in [
            ("capacity", Op::Input(Capacity(0))),
            ("max_usize", Op::Input(Number(MAX))),
            ("old_byte", Op::Input(Old)),
            ("probe", Op::Probe),
        ] {
            let id = job.push(op, false)?;
            job.names.insert(name.into(), id);
        }
        for i in 0..N {
            rest = rest.strip_prefix(&format!(
                "(declare-const field_{i} Int)\n(assert (<= 0 field_{i} 255))\n"
            ))?;
            let id = job.push(Op::Input(Field(i)), false)?;
            job.names.insert(format!("field_{i}"), id);
        }
        // Parse every store in order. Only canonical in-range indices
        // are accepted. The two arrays need not have the same contents.
        for name in ["actual_digits", "expected_digits"] {
            rest = rest.strip_prefix(&format!("(define-fun {name} () (Array Int Int) "))?;
            for _ in 0..N {
                rest = rest.strip_prefix("(store ")?;
            }
            rest = rest.strip_prefix("((as const (Array Int Int)) 0)")?;
            let mut slots = [0; N];
            for (i, slot) in slots.iter_mut().enumerate() {
                let (field, tail) = rest
                    .strip_prefix(&format!(" {i} field_"))?
                    .split_once(')')?;
                *slot = field.parse().ok()?;
                if *slot >= N || slot.to_string() != field {
                    return None;
                }
                rest = tail;
            }
            job.arrays.push(slots);
            rest = rest.strip_prefix(")\n")?;
        }
        rest = rest.strip_prefix(
            "(declare-const trimmed Int)\n(assert (and (<= 0 trimmed) (< trimmed 20)))\n",
        )?;
        let t = job.push(Op::Trimmed, false)?;
        job.names.insert("trimmed".into(), t);
        let tokens = rest.replace('(', " ( ").replace(')', " ) ");
        let mut input = tokens.split_ascii_whitespace().peekable();
        for name in std::iter::once("expected_start".to_string())
            .chain((0..183).map(|i| format!("suffix_{i}")))
        {
            let def = Expr::read(&mut input, 0)?;
            let [Atom("define-fun"), symbol, args, sort, body] = def.list()? else {
                return None;
            };
            if symbol.atom()? != name || !args.list()?.is_empty() {
                return None;
            }
            let boolean = match sort.atom()? {
                "Bool" => true,
                "Int" => false,
                _ => return None,
            };
            let id = job.typed(body, boolean)?;
            job.names.insert(name, id);
        }
        let assertion = Expr::read(&mut input, 0)?;
        let [Atom("assert"), body] = assertion.list()? else {
            return None;
        };
        let [Atom("or"), arms @ ..] = body.list()? else {
            return None;
        };
        if input.next().is_some() || arms.len() != 130 {
            return None;
        }
        for arm in arms {
            let id = job.typed(arm, true)?;
            job.failures.push(id);
        }
        Some(job)
    }
}

struct Cell {
    sufficient: bool,
    first: Option<usize>,
    trimmed: Value,
    probe: Value,
}

impl Cell {
    fn bounds(&self, x: Value) -> Option<(i128, i128)> {
        match x {
            Number(n) => Some((n, n)),
            Capacity(d) => {
                let (lo, hi) = if self.sufficient {
                    (N as i128, MAX)
                } else {
                    (0, N as i128 - 1)
                };
                Some((d.checked_add(lo)?, d.checked_add(hi)?))
            }
            _ => None,
        }
    }

    fn compare(&self, a: Value, b: Value, le: bool) -> Value {
        match (a, b) {
            (Capacity(x), Capacity(y)) => Bool(x < y || (le && x == y)),
            (Capacity(x), Prefix) if x >= -(N as i128) => Bool(false),
            (Outside, Capacity(0)) if !le => Bool(false),
            _ => {
                let (Some((l, h)), Some((r, s))) = (self.bounds(a), self.bounds(b)) else {
                    return Unknown;
                };
                if h < r || (le && h == r) {
                    Bool(true)
                } else if l > s || (!le && l == s) {
                    Bool(false)
                } else {
                    Unknown
                }
            }
        }
    }

    fn equal(&self, a: Value, b: Value) -> Value {
        match (a, b) {
            (Number(x), Number(y)) | (Capacity(x), Capacity(y)) => Bool(x == y),
            (Bool(x), Bool(y)) => Bool(x == y),
            (Field(i), Field(j)) if i == j => Bool(true),
            (Old, Old) => Bool(true),
            (Field(i), Number(48)) | (Number(48), Field(i)) => match self.first {
                Some(first) if i < first => Bool(true),
                Some(first) if i == first && first < N - 1 => Bool(false),
                _ => Unknown,
            },
            (Capacity(x), Prefix) | (Prefix, Capacity(x)) if x >= -(N as i128) => Bool(false),
            _ => Unknown,
        }
    }

    fn eval(&self, job: &Job) -> Option<Vec<Value>> {
        let mut v = Vec::with_capacity(job.ops.len());
        for &op in &job.ops {
            let result = match op {
                Op::Input(x) => x,
                Op::Trimmed => self.trimmed,
                Op::Probe => self.probe,
                Op::Read(expected, i) => match v[i] {
                    Number(x) if (0..N as i128).contains(&x) => {
                        Field(job.arrays[expected as usize][x as usize])
                    }
                    Number(_) => Number(0),
                    _ => Unknown,
                },
                Op::Add(a, b, sub) => {
                    let add = |x: i128, y: i128| {
                        if sub {
                            x.checked_sub(y)
                        } else {
                            x.checked_add(y)
                        }
                    };
                    match (v[a], v[b]) {
                        (Number(x), Number(y)) => Number(add(x, y)?),
                        (Capacity(x), Number(y)) => Capacity(add(x, y)?),
                        (Number(x), Capacity(y)) if !sub => Capacity(add(x, y)?),
                        (Capacity(x), Capacity(y)) if sub => Number(add(x, y)?),
                        _ => Unknown,
                    }
                }
                Op::Lt(a, b, le) => self.compare(v[a], v[b], le),
                Op::Eq(a, b) => self.equal(v[a], v[b]),
                Op::Not(i) => match v[i] {
                    Bool(x) => Bool(!x),
                    _ => Unknown,
                },
                Op::And(a, b) => match (v[a], v[b]) {
                    (Bool(false), _) | (_, Bool(false)) => Bool(false),
                    (Bool(true), Bool(true)) => Bool(true),
                    _ => Unknown,
                },
                Op::If(c, a, b) => match v[c] {
                    Bool(true) => v[a],
                    Bool(false) => v[b],
                    _ => Unknown,
                },
            };
            v.push(result);
        }
        Some(v)
    }
}

impl Job {
    // Every arm must be false on short buffers. On sufficient buffers
    // either partition alone covers all models, leaving the other inputs
    // unrestricted. No dependence between trimmed and the fields is assumed.
    fn cover(&self, tag: u8, mut visit: impl FnMut(&[Value]) -> Option<()>) -> Option<()> {
        let mut cell = Cell {
            sufficient: tag != 0,
            first: None,
            trimmed: Unknown,
            probe: Unknown,
        };
        match tag {
            0 => visit(&cell.eval(self)?)?,
            1 => {
                for first in 0..N {
                    cell.first = Some(first);
                    visit(&cell.eval(self)?)?;
                }
            }
            2 => {
                for t in 0..N {
                    cell.trimmed = Number(t as i128);
                    for probe in [Prefix, Outside]
                        .into_iter()
                        .chain((-(N as i128)..0).map(Capacity))
                    {
                        cell.probe = probe;
                        visit(&cell.eval(self)?)?;
                    }
                }
            }
            _ => return None,
        }
        Some(())
    }
}

pub(in crate::sequence_certificates) fn issue(wire: &str) -> Option<Vec<u8>> {
    let job = Job::parse(wire)?;
    let mut tags = vec![1; job.failures.len()];
    job.cover(1, |values| {
        for (&id, tag) in job.failures.iter().zip(&mut tags) {
            if !matches!(values[id], Bool(false)) {
                *tag = 2;
            }
        }
        Some(())
    })?;
    check(wire, &tags)?;
    Some(tags)
}

pub(in crate::sequence_certificates) fn check(wire: &str, tags: &[u8]) -> Option<()> {
    let job = Job::parse(wire)?;
    if tags.len() != job.failures.len() || !tags.iter().all(|t| matches!(t, 1 | 2)) {
        return None;
    }
    for tag in 0..=2 {
        job.cover(tag, |values| {
            job.failures
                .iter()
                .zip(tags)
                .all(|(&id, &t)| (tag != 0 && t != tag) || matches!(values[id], Bool(false)))
                .then_some(())
        })?;
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sequence_certificates::{cuts, replay, FRAGMENTS};
    use llmlang_spg::VerificationCertificate;

    const WIRE: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/trim_copy.smt2"
    ));
    const KEY: &str = "13051dc7861f3479c10c875ddf7a0255326e43962e32c086340d4bc33ec026eb";

    fn mutants() -> Vec<String> {
        [
            ("(< capacity 20)", "(<= capacity 20)"),
            ("0 field_0)", "0 field_1)"),
            ("(< suffix_57 19)", "(< suffix_57 20)"),
            ("(+ suffix_54 1)", "(+ suffix_54 2)"),
            ("(distinct field_18 48)", "(distinct field_18 49)"),
            ("(- 20 trimmed)", "(- 19 trimmed)"),
            ("(+ suffix_62 1)", "(+ suffix_62 2)"),
            ("(< suffix_174 20)", "(< suffix_174 19)"),
            ("(select actual_digits suffix_174)", "old_byte"),
            ("(= suffix_176 probe)", "(= suffix_170 probe)"),
            (
                "(select actual_digits trimmed) old_byte",
                "(select actual_digits trimmed) 0",
            ),
            ("(<= expected_start probe)", "(< expected_start probe)"),
            ("(+ (- probe capacity) 20)", "(+ (- probe capacity) 19)"),
            ("(<= 0 suffix_181 max_usize)", "(<= 0 suffix_181 100)"),
        ]
        .map(|(a, b)| WIRE.replacen(a, b, 1))
        .to_vec()
    }

    #[test]
    fn all_arms_need_a_valid_partition_and_the_original_key() {
        let job = Job::parse(WIRE).unwrap();
        assert_eq!(job.failures.len(), 130);
        for (tag, expected) in [(0, 1), (1, 20), (2, 440)] {
            let mut count = 0;
            job.cover(tag, |_| {
                count += 1;
                Some(())
            })
            .unwrap();
            assert_eq!(count, expected);
        }
        let proof = cuts::certificate(WIRE).unwrap();
        assert_eq!(proof[0], 7);
        assert_eq!(&proof[1..46], &[1; 45]);
        assert_eq!(&proof[46..], &[2; 85]);
        cuts::verify(WIRE, &proof).unwrap();
        for i in 1..proof.len() {
            let mut damaged = proof.clone();
            damaged[i] = 255;
            assert!(cuts::verify(WIRE, &damaged).is_none());
            assert!(cuts::verify(WIRE, &proof[..i]).is_none());
        }
        for i in [44, 130] {
            let mut wrong = proof.clone();
            wrong[i] = 3 - wrong[i];
            assert!(cuts::verify(WIRE, &wrong).is_none());
        }
        assert!(cuts::verify(WIRE, &[proof.as_slice(), &[1]].concat()).is_none());
        let mut manifest: serde_json::Value = serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/ground_cases.json"
        )))
        .unwrap();
        let m = &mut manifest["manifest"];
        let key = crate::boolean_certificates::key(m, WIRE).unwrap();
        assert_eq!(key, KEY);
        let bytes = [key.as_bytes(), &proof].concat();
        assert_eq!(bytes.len(), 195);
        let c = VerificationCertificate::for_local_run(FRAGMENTS, &bytes)
            .unwrap()
            .unwrap();
        let mut report = serde_json::json!({});
        m["language_component_registry_digest"] = serde_json::json!("other");
        assert!(!replay(
            WIRE,
            &crate::boolean_certificates::key(m, WIRE).unwrap(),
            &c,
            true,
            &mut report
        ));
        assert!(!replay(WIRE, KEY, &c, false, &mut report));
        assert_eq!(report, serde_json::json!({}));
        assert!(replay(WIRE, KEY, &c, true, &mut report));
    }

    #[test]
    fn malformed_or_unsupported_inputs_cannot_consume_the_trace() {
        let tags = issue(WIRE).unwrap();
        for q in [
            WIRE.replace("(< trimmed 20)", "(<= trimmed 20)"),
            WIRE.replace("field_0 Int", "field_0 Bool"),
            WIRE.replace("0 field_0)", "0 field_20)"),
            WIRE.replace(" 1 field_1)", " 0 field_1)"),
            WIRE.replace("suffix_60 () Int", "suffix_60 () Bool"),
            WIRE.replace("suffix_0 () Bool", "suffix_1 () Bool"),
            WIRE.replace("(+ 0 1)", "(+ suffix_60 1)"),
            WIRE.replace("(+ 0 1)", "(div 0 1)"),
            WIRE.replace(
                "(+ 0 1)",
                &format!("{}0{}", "(+ 0 ".repeat(50), ")".repeat(50)),
            ),
            WIRE.replace("(and suffix_0 (not (= capacity capacity)))", ""),
            format!("{WIRE} (assert false)"),
            format!("{WIRE}{}", " ".repeat(1024)),
        ] {
            assert_ne!(q, WIRE);
            assert!(issue(&q).is_none());
            assert!(check(&q, &tags).is_none());
        }
        let mut job = Job::default();
        let mut i = job.push(Op::Input(Number(MAX)), false).unwrap();
        for _ in 0..64 {
            i = job.push(Op::Add(i, i, false), false).unwrap();
        }
        assert!(job.cover(0, |_| Some(())).is_none());
        while job.ops.len() < 2048 {
            job.push(Op::Input(Old), false).unwrap();
        }
        assert!(job.push(Op::Probe, false).is_none());
    }

    #[test]
    fn changed_guards_indices_stores_and_frame_have_no_proof() {
        let tags = issue(WIRE).unwrap();
        for q in mutants() {
            assert_ne!(q, WIRE);
            assert!(Job::parse(&q).is_some());
            assert!(issue(&q).is_none());
            assert!(check(&q, &tags).is_none());
        }
    }

    #[test]
    #[ignore = "requires independent Z3"]
    fn trim_copy_countermodels() {
        use crate::z3_solver::{Outcome, Solver};
        use std::time::{Duration, Instant};
        let mut solver = Solver::spawn().unwrap();
        let mut solve = |q: &str| {
            solver
                .check(q, &[], false, Instant::now() + Duration::from_secs(10))
                .unwrap()
        };
        assert!(matches!(solve(WIRE), Outcome::Unsat(_)));
        for q in mutants() {
            assert!(matches!(solve(&q), Outcome::Sat(_)));
        }
    }
}
