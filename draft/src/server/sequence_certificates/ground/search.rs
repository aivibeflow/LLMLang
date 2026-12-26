//! A counterexample to a universal postcondition supplies an arbitrary
//! failing j. Instantiate every positive universal in that disjunct at j.
//! This only weakens the query, so a checked refutation suffices.
use super::super::{cuts, Id, Node, Terms, F, T};
use super::Expr::{self, Atom};

// Closed declaration and length-premise grammar. In particular j is fresh.
const PREFIX: &str = "(define-fun max_usize () Int 18446744073709551615)
        (declare-const len Int)
        (declare-const cursor Int)
        (declare-const calls Int)
        (declare-const bytes (Array Int (_ BitVec 8))) (declare-const needle (_ BitVec 8))
        (declare-const yielded (Array Int Bool))
        (declare-const indices (Array Int Int))
        (assert (and (<= 0 len) (<= len max_usize)))";

struct Clause<'a> {
    pool: &'a mut Terms,
    witness: bool,
    quantified: bool,
}

impl Clause<'_> {
    fn int(&mut self, x: &Expr, bound: bool) -> Option<Id> {
        if let Some(name) = x.atom() {
            return match name {
                "len" | "cursor" | "calls" => self.pool.intern(Node::Symbol(name.into(), false)),
                "j" if bound => self.pool.intern(Node::Symbol("j".into(), false)),
                "max_usize" => self.pool.intern(Node::Number(i128::from(u64::MAX))),
                _ => {
                    let n = name.parse::<u64>().ok()?;
                    if name != n.to_string() {
                        return None;
                    }
                    self.pool.intern(Node::Number(n.into()))
                }
            };
        }
        let [Atom("+"), a, b] = x.list()? else {
            return None;
        };
        let a = self.int(a, bound)?;
        let b = self.int(b, bound)?;
        self.pool.apply("+", &[a, b])
    }

    fn read(&mut self, array: &Expr, index: &Expr, rhs: &Expr, bound: bool) -> Option<Id> {
        let i = self.int(index, bound)?;
        if array.atom() == Some("bytes") {
            if rhs.atom() != Some("needle") {
                return None;
            }
            let here = self
                .pool
                .intern(Node::Symbol("match_cursor".into(), true))?;
            return match index.atom()? {
                "cursor" => Some(here),
                "j" if bound => {
                    let cursor = self.int(&Atom("cursor"), false)?;
                    let same = self.pool.equal(i, cursor)?;
                    let other = self.pool.intern(Node::Symbol("match_other".into(), true))?;
                    self.pool.choice(same, here, other)
                }
                _ => None,
            };
        }
        let expected = self.int(rhs, bound)?;
        // Old observations with identical arguments have identical truth
        // values. Distinct terms need not be separated in an actual model.
        let old = self
            .pool
            .intern(Node::Symbol(format!("index:{i}:{expected}"), true))?;
        if array.atom() == Some("indices") {
            return Some(old);
        }
        let [Atom("store"), Atom("indices"), key, value] = array.list()? else {
            return None;
        };
        let k = self.int(key, bound)?;
        let v = self.int(value, bound)?;
        let same = self.pool.equal(k, i)?;
        let new = self.pool.equal(v, expected)?;
        self.pool.choice(same, new, old)
    }

    // Quantifiers occur only below monotone operators and negation.
    // Flip polarity at not. No nested binders or Boolean equality.
    fn formula(&mut self, e: &Expr, positive: bool, bound: bool) -> Option<Id> {
        match e.atom() {
            Some("true") => return Some(T),
            Some("false") => return Some(F),
            _ => (),
        }
        let (op, args) = e.list()?.split_first()?;
        let op = op.atom()?;
        match (op, args) {
            ("forall", [params, body]) if !bound => {
                let [decl] = params.list()? else { return None };
                if !matches!(decl.list()?, [Atom("j"), Atom("Int")]) {
                    return None;
                }
                self.quantified = true;
                if !positive && std::mem::replace(&mut self.witness, true) {
                    return None;
                }
                self.formula(body, positive, true)
            }
            ("and" | "or", [_, _, ..]) => {
                let ids = args
                    .iter()
                    .map(|x| self.formula(x, positive, bound))
                    .collect::<Option<Vec<_>>>()?;
                self.pool.apply(op, &ids)
            }
            ("not", [x]) => {
                let a = self.formula(x, !positive, bound)?;
                self.pool.not(a)
            }
            ("=>", [x, y]) if bound => {
                let a = self.formula(x, !positive, bound)?;
                let b = self.formula(y, positive, bound)?;
                self.pool.apply(op, &[a, b])
            }
            ("=" | "<" | ">" | "<=" | ">=", [x, y]) => {
                if op == "=" {
                    if let Some([Atom("select"), array, index]) = x.list() {
                        return self.read(array, index, y, bound);
                    }
                }
                let a = self.int(x, bound)?;
                let b = self.int(y, bound)?;
                self.pool.apply(op, &[a, b])
            }
            _ => None,
        }
    }
}

fn project(wire: &str) -> Option<(Terms, Vec<Id>)> {
    if wire.len() > 8192 || !wire.is_ascii() {
        return None;
    }
    let text = wire
        .strip_prefix(PREFIX)?
        .replace('(', " ( ")
        .replace(')', " ) ");
    let mut t = text.split_ascii_whitespace().peekable();
    let statement = Expr::read(&mut t, 0)?;
    if t.next().is_some() {
        return None;
    }
    let [Atom("assert"), body] = statement.list()? else {
        return None;
    };
    let [Atom("or"), arms @ ..] = body.list()? else {
        return None;
    };
    if !(2..=16).contains(&arms.len()) {
        return None;
    }
    let mut p = Terms {
        fuel: 65536,
        depths: Some(vec![]),
        ..Default::default()
    };
    p.intern(Node::Bool(false))?;
    p.intern(Node::Bool(true))?;
    let n = p.intern(Node::Symbol("len".into(), false))?;
    let zero = p.intern(Node::Number(0))?;
    let max = p.intern(Node::Number(i128::from(u64::MAX)))?;
    let low = p.apply("<=", &[zero, n])?;
    let high = p.apply("<=", &[n, max])?;
    let mut quantified = false;
    let mut claims = vec![];
    for arm in arms {
        let mut clause = Clause {
            pool: &mut p,
            witness: false,
            quantified: false,
        };
        let id = clause.formula(arm, true, false)?;
        quantified |= clause.quantified;
        claims.push(p.and(&[low, high, id])?);
    }
    quantified.then_some((p, claims))
}

pub(in crate::sequence_certificates) fn issue(wire: &str) -> Option<Vec<u8>> {
    let (pool, claims) = project(wire)?;
    let mut proof = Vec::new();
    for claim in claims {
        let branch = cuts::issue(&pool, &[claim])?;
        proof.extend(u16::try_from(branch.len()).ok()?.to_le_bytes());
        proof.extend(branch);
    }
    Some(proof)
}
pub(in crate::sequence_certificates) fn check(wire: &str, mut proof: &[u8]) -> Option<()> {
    let (pool, claims) = project(wire)?;
    for claim in claims {
        let (size, rest) = proof.split_at_checked(2)?;
        let len = u16::from_le_bytes(size.try_into().ok()?) as usize;
        let (branch, rest) = rest.split_at_checked(len)?;
        cuts::check(&pool, &[claim], branch)?;
        proof = rest;
    }
    proof.is_empty().then_some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sequence_certificates::{replay, FRAGMENTS};
    use llmlang_spg::VerificationCertificate;

    const WIRE: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/first_byte.smt2"
    ));

    fn mutations() -> Vec<String> {
        [
            (
                "(store indices calls cursor)",
                "(store indices (+ calls 1) cursor)",
            ),
            (
                "(store indices calls cursor)",
                "(store indices calls (+ cursor 1))",
            ),
            ("(< j 0)", "(< j 1)"),
            ("(< j cursor)", "(<= j cursor)"),
            ("(+ calls 1) (+ cursor 1)", "(+ calls 2) (+ cursor 1)"),
            ("(< j (+ calls 1))", "(<= j (+ calls 1))"),
            ("(not (> (+ cursor 1) cursor))", "(not (> cursor cursor))"),
            ("(= calls len)", "(= calls (+ len 1))"),
        ]
        .map(|(a, b)| WIRE.replacen(a, b, 1))
        .to_vec()
    }

    #[test]
    fn scan_proof_covers_every_arm_and_is_bound_to_the_query() {
        let (pool, claims) = project(WIRE).unwrap();
        assert_eq!(claims.len(), 9);
        let mut proof = cuts::certificate(WIRE).unwrap();
        assert_eq!((proof[0], proof.len()), (6, 1098));
        cuts::verify(WIRE, &proof).unwrap();
        let mut at = 1;
        for arm in claims {
            let n = u16::from_le_bytes(proof[at..at + 2].try_into().unwrap()) as usize;
            let end = at + 2 + n;
            cuts::check(&pool, &[arm], &proof[at + 2..end]).unwrap();
            let mut missing = proof.clone();
            missing.drain(at..end);
            assert!(cuts::verify(WIRE, &missing).is_none());
            for byte in [at, at + 1, at + 2, end - 1] {
                let mut changed = proof.clone();
                changed[byte] = 255;
                assert!(cuts::verify(WIRE, &changed).is_none());
            }
            at = end;
        }
        assert_eq!(at, proof.len());
        let m: serde_json::Value = serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/ground_cases.json"
        )))
        .unwrap();
        let key = crate::boolean_certificates::key(&m["manifest"], WIRE).unwrap();
        assert_eq!(
            key,
            "abad8e8ae90819bf22af437d84d115cb6833c01f31a774b14b63079e84c0a48e"
        );
        let mut bytes = key.as_bytes().to_vec();
        bytes.extend(&proof);
        let cert = VerificationCertificate::for_local_run(FRAGMENTS, &bytes)
            .unwrap()
            .unwrap();
        let mut report = serde_json::json!({});
        let other = crate::boolean_certificates::key(&m["manifest"], &format!("{WIRE}\n")).unwrap();
        assert!(!replay(WIRE, &other, &cert, true, &mut report));
        assert!(!replay(WIRE, &key, &cert, false, &mut report));
        assert_eq!(report, serde_json::json!({}));
        assert!(replay(WIRE, &key, &cert, true, &mut report));
        for q in mutations() {
            assert_ne!(q, WIRE);
            assert!(cuts::verify(&q, &proof).is_none());
            assert!(cuts::certificate(&q).is_none());
        }
        proof.push(0);
        assert!(cuts::verify(WIRE, &proof).is_none());
    }

    #[test]
    fn binder_scope_size_and_witness_limits() {
        let proof = issue(WIRE).unwrap();
        let two =
            "(and (not (forall ((j Int)) (not (= j 0)))) (not (forall ((j Int)) (not (= j 1)))))";
        for q in [
            WIRE.replace("(j Int)", "(j Bool)"),
            WIRE.replace("(j Int)", "(k Int)"),
            WIRE.replace("(< cursor len)", "(< j len)"),
            WIRE.replace("18446744073709551615", "1"),
            WIRE.replace("indices calls cursor", "bytes calls cursor"),
            WIRE.replace("forall", "exists"),
            WIRE.replace("(select bytes j)", "(select bytes calls)"),
            WIRE.replace("(<= 0 j)", "(forall ((j Int)) true)"),
            WIRE.replace("needle)", "cursor)"),
            format!("{PREFIX}(assert (or {two} false))"),
            format!("{WIRE}(assert false)"),
            format!("{WIRE}{}", " ".repeat(8192)),
            format!("{PREFIX}(assert (or {}))", "true ".repeat(17)),
            format!("{PREFIX}{}", "(".repeat(50)),
        ] {
            assert!(issue(&q).is_none(), "{q}");
            assert!(check(&q, &proof).is_none());
        }
        // A last valid index can advance once, never twice in general.
        let overflow = WIRE.replace(
            "(not (<= (+ cursor 1) max_usize))",
            "(not (<= (+ cursor 2) max_usize))",
        );
        assert!(issue(&overflow).is_none());
        assert!(check(&overflow, &proof).is_none());
    }

    #[test]
    fn different_quantified_arms_may_use_different_witnesses() {
        for n in [0, 1, 42, 65535] {
            let wire = format!(
                "{PREFIX}(assert (or
                (and (forall ((j Int)) (=> (< j {n}) (= (select indices j) j)))
                     (not (forall ((j Int)) (=> (< j {n}) (= (select indices j) j)))))
                (not (forall ((j Int)) (= (select (store indices j {n}) j) {n})))))"
            );
            check(&wire, &issue(&wire).unwrap()).unwrap();
        }
    }

    #[test]
    #[ignore = "requires independent Z3"]
    fn scan_counterexamples() {
        use crate::z3_solver::{Outcome, Solver};
        use std::time::{Duration, Instant};
        let mut solver = Solver::spawn().unwrap();
        let mut solve = |wire: &str| {
            solver
                .check(wire, &[], false, Instant::now() + Duration::from_secs(5))
                .unwrap()
        };
        assert!(matches!(solve(WIRE), Outcome::Unsat(_)));
        for mutant in mutations() {
            assert!(matches!(solve(&mutant), Outcome::Sat(_)));
        }
    }
}
