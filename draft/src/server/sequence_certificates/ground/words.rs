//! Fixed-width unsigned words. Bit lanes are exact (LSB first). At a
//! comparison, identical zero-padded lanes denote the same natural number.
//! Each residual predicate is otherwise free, so a satisfying SMT model
//! always gives a satisfying Boolean assignment.
use super::super::{Id, Node, Terms, F, T};
use super::Expr::{self, Atom};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sort {
    Bool,
    Word(usize),
}
use Sort::*;
type Value = (Sort, Id);

fn numeral(s: &str) -> Option<u64> {
    let n = s.parse::<u64>().ok()?;
    (s == n.to_string()).then_some(n)
}
fn width(s: &str) -> Option<usize> {
    let n = numeral(s)?;
    (1..=64).contains(&n).then_some(n as usize)
}
fn sort(e: &Expr) -> Option<Sort> {
    if e.atom() == Some("Bool") {
        return Some(Bool);
    }
    let [Atom("_"), Atom("BitVec"), Atom(w)] = e.list()? else {
        return None;
    };
    Some(Word(width(w)?))
}

#[derive(Default)]
struct Model {
    pool: Terms,
    env: BTreeMap<String, Value>,
    length: bool,
}

impl Model {
    fn word(&mut self, mut bits: Vec<Id>) -> Option<Value> {
        let w = bits.len();
        if !(1..=64).contains(&w) {
            return None;
        }
        while bits.last() == Some(&F) {
            bits.pop();
        }
        Some((
            Word(w),
            self.pool.intern(Node::Call("unsigned".into(), bits))?,
        ))
    }

    // Choices remain opaque to lane operations. Equality on choices
    // uses the existing exact case split in Terms::equal.
    fn bits(&self, (sort, id): Value) -> Option<Vec<Id>> {
        let Word(w) = sort else { return None };
        let Node::Call(_, bits) = &self.pool.nodes[id] else {
            return None;
        };
        let mut out = bits.clone();
        out.resize(w, F);
        Some(out)
    }

    fn term(&mut self, e: &Expr) -> Option<Value> {
        if let Some(n) = e.atom() {
            return self.env.get(n).copied();
        }
        let (op, args) = e.list()?.split_first()?;
        if let Some([Atom("_"), Atom("zero_extend"), Atom(count)]) = op.list() {
            let [arg] = args else { return None };
            let v = self.term(arg)?;
            let mut bits = self.bits(v)?;
            let n = numeral(count)?;
            if n > 64 - bits.len() as u64 {
                return None;
            }
            bits.resize(bits.len() + n as usize, F);
            return self.word(bits);
        }
        let op = op.atom()?;
        match (op, args) {
            ("_", [Atom(lit), Atom(w)]) => {
                let x = numeral(lit.strip_prefix("bv")?)?;
                let w = width(w)?;
                if w < 64 && x >> w != 0 {
                    return None;
                }
                return self.word((0..w).map(|i| ((x >> i) & 1) as usize).collect());
            }
            ("=" | "distinct" | ">=", [Atom("n"), Atom(k)]) if self.length => {
                let k = numeral(k)?;
                let p = if op == ">=" { ">=" } else { "=" };
                let id = self.pool.intern(Node::Symbol(format!("n{p}{k}"), true))?;
                return Some((
                    Bool,
                    if op == "distinct" {
                        self.pool.not(id)?
                    } else {
                        id
                    },
                ));
            }
            _ => (),
        }
        let vs = args
            .iter()
            .map(|a| self.term(a))
            .collect::<Option<Vec<_>>>()?;
        let result = match (op, vs.as_slice()) {
            ("concat", [_, _, ..]) => {
                let mut bits = vec![];
                for &v in vs.iter().rev() {
                    bits.extend(self.bits(v)?);
                    if bits.len() > 64 {
                        return None;
                    }
                }
                return self.word(bits);
            }
            ("bvor" | "bvshl", [a, b]) if a.0 == b.0 => {
                let mut x = self.bits(*a)?;
                let y = self.bits(*b)?;
                if op == "bvor" {
                    for (bit, v) in x.iter_mut().zip(y) {
                        *bit = self.pool.or(&[*bit, v])?;
                    }
                } else {
                    let mut shift = 0u64;
                    for (i, v) in y.into_iter().enumerate() {
                        if v != F && v != T {
                            return None;
                        }
                        shift |= (v as u64) << i;
                    }
                    let n = shift.min(x.len() as u64) as usize;
                    x.rotate_right(n);
                    x[..n].fill(F);
                }
                return self.word(x);
            }
            ("ite", [(Bool, c), (s, a), (t, b)]) if s == t => {
                return Some((*s, self.pool.choice(*c, *a, *b)?))
            }
            ("and" | "or", [_, _, ..]) if vs.iter().all(|v| v.0 == Bool) => {
                let ids = vs.iter().map(|v| v.1).collect::<Vec<_>>();
                if op == "and" {
                    self.pool.and(&ids)?
                } else {
                    self.pool.or(&ids)?
                }
            }
            ("not", [(Bool, id)]) => self.pool.not(*id)?,
            ("bvugt" | "bvule", [(Word(w), a), (Word(v), b)]) if w == v => {
                let gt = if a == b {
                    F
                } else {
                    self.pool.intern(Node::Less(*b, *a))?
                };
                if op == "bvule" {
                    self.pool.not(gt)?
                } else {
                    gt
                }
            }
            ("=" | "distinct", [(s, a), (t, b)]) if s == t => {
                let zero =
                    |id: Id| matches!(&self.pool.nodes[id],Node::Call(_,bits) if bits.is_empty());
                let eq = if a != b && (zero(*a) || zero(*b)) {
                    let (lo, hi) = if zero(*a) { (*a, *b) } else { (*b, *a) };
                    let gt = self.pool.intern(Node::Less(lo, hi))?;
                    self.pool.not(gt)?
                } else {
                    self.pool.equal(*a, *b)?
                };
                if op == "distinct" {
                    self.pool.not(eq)?
                } else {
                    eq
                }
            }
            _ => return None,
        };
        Some((Bool, result))
    }
}

fn parse(wire: &str) -> Option<(Terms, Id)> {
    if wire.len() > 8192 || !wire.is_ascii() || !wire.contains("BitVec") {
        return None;
    }
    let text = wire.replace('(', " ( ").replace(')', " ) ");
    let mut t = text.split_ascii_whitespace().peekable();
    let mut m = Model::default();
    m.pool.fuel = 65536;
    m.pool.depths = Some(vec![]);
    m.pool.intern(Node::Bool(false))?;
    m.pool.intern(Node::Bool(true))?;
    let mut claims = vec![];
    while t.peek().is_some() {
        let cmd = Expr::read(&mut t, 0)?;
        let (name, value) = match cmd.list()? {
            [Atom("assert"), body] => {
                let (Bool, id) = m.term(body)? else {
                    return None;
                };
                claims.push(id);
                continue;
            }
            [Atom("declare-const"), Atom("n"), Atom("Int")] if !m.length => {
                m.length = true;
                continue;
            }
            [Atom("declare-const"), Atom(name), ty] => {
                let key = numeral(name.strip_prefix('b')?)?;
                if key >= 40 {
                    return None;
                }
                let Word(w) = sort(ty)? else { return None };
                let bits = (0..w)
                    .map(|i| m.pool.intern(Node::Symbol(format!("b{key}:{i}"), true)))
                    .collect::<Option<_>>()?;
                (*name, m.word(bits)?)
            }
            [Atom("define-fun"), Atom(name), params, ty, body] if params.list()?.is_empty() => {
                if !matches!(*name, "compressed" | "raw" | "valid")
                    && numeral(name.strip_prefix('x')?)? >= 32
                {
                    return None;
                }
                let v = m.term(body)?;
                if v.0 != sort(ty)? {
                    return None;
                }
                (*name, v)
            }
            _ => return None,
        };
        if m.env.insert(name.into(), value).is_some() {
            return None;
        }
    }
    let root = m.pool.and(&claims)?;
    Some((m.pool, root))
}
pub(in crate::sequence_certificates) fn issue(wire: &str) -> Option<Vec<u8>> {
    let (pool, root) = parse(wire)?;
    pool.issue(&[root])
}
pub(in crate::sequence_certificates) fn check(wire: &str, proof: &[u8]) -> Option<()> {
    let (pool, root) = parse(wire)?;
    pool.check(&[root], proof)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sequence_certificates::{cuts, replay, FRAGMENTS};
    use llmlang_spg::VerificationCertificate;
    const HEADER: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/frame_header_le.smt2"
    ));

    fn pack(w: usize, k: usize) -> String {
        let total = w + k;
        format!(
            "(declare-const b0 (_ BitVec {w}))(declare-const b1 (_ BitVec {k}))
        (assert (distinct (bvor ((_ zero_extend {k}) b0)
              (bvshl ((_ zero_extend {w}) b1) (_ bv{w} {total}))) (concat b1 b0)))"
        )
    }
    #[test]
    fn packed_lanes_preserve_width_and_order() {
        for total in 2..=64 {
            for w in [1, total / 2, total - 1] {
                let wire = pack(w, total - w);
                let p = issue(&wire).unwrap();
                check(&wire, &p).unwrap();
                for changed in [
                    wire.replace("concat b1 b0", "concat b0 b1"),
                    wire.replace(&format!("bv{w} "), &format!("bv{} ", w - 1)),
                ] {
                    assert!(issue(&changed).is_none());
                    assert!(check(&changed, &p).is_none());
                }
            }
        }
        for shift in [8u64, 9, 255] {
            let q=format!("(declare-const b0 (_ BitVec 8))(assert (distinct (bvshl b0 (_ bv{shift} 8)) (_ bv0 8)))");
            check(&q, &issue(&q).unwrap()).unwrap();
        }
    }

    #[test]
    fn unsupported_sorts_terms_and_resource_limits() {
        let ok = pack(4, 4);
        let p = issue(&ok).unwrap();
        for invalid in [
            pack(32, 33),
            pack(0, 8),
            pack(1, 64),
            ok.replace("bvor", "bvadd"),
            ok.replace("bvshl", "bvashr"),
            ok.replace("bv4 8", "bv4 7"),
            ok.replace("bv4 8", "bv256 8"),
            ok.replace("(_ bv4 8)", "(concat b0 b1)"),
            ok.replace("b1", "b0"),
            ok.replace("b1", "b40"),
            ok.replace("b0", "b00"),
            ok.replace("zero_extend 4", "zero_extend 18446744073709551615"),
            ok.clone() + "(check-sat)",
            ok.clone() + &" ".repeat(8192),
            ok.clone() + &"(".repeat(100),
            ok.clone() + "(assert (forall ((x Bool)) x))",
            ok + "(define-fun x1 () Bool b0)",
        ] {
            assert!(issue(&invalid).is_none());
            assert!(check(&invalid, &p).is_none());
        }
        let many = (0..9)
            .map(|i| format!("(declare-const b{i} (_ BitVec 8))(assert (bvugt b{i} (_ bv0 8)))"))
            .collect::<String>();
        let (pool, root) = parse(&many).unwrap();
        assert!(pool.plan(root).is_none());
    }
    fn mutations() -> Vec<String> {
        [
            ("bv8 64", "bv7 64"),
            ("bv32 64", "bv31 64"),
            ("bv1052704 64", "bv1052705 64"),
            ("bv1048576 32", "bv1048575 32"),
            ("concat raw compressed", "concat compressed raw"),
            ("b3 b2 b1 b0", "b3 b2 b0 b1"),
            ("= n 40", "= n 41"),
            ("bvugt compressed", "bvule compressed"),
        ]
        .map(|(from, to)| HEADER.replacen(from, to, 1))
        .to_vec()
    }
    #[test]
    fn exact_header_and_complete_witness() {
        let m: serde_json::Value = serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/ground_cases.json"
        )))
        .unwrap();
        let key = crate::boolean_certificates::key(&m["manifest"], HEADER).unwrap();
        assert_eq!(
            key,
            "640ab87e027b939bcfaae39514e6bd82ca6eb96d5b16154aa2a9e02cd19cfc87"
        );
        let proof = cuts::certificate(HEADER).unwrap();
        assert_eq!((proof[0], proof.len()), (5, 258));
        assert!(cuts::legacy_certificate(HEADER).is_none());
        cuts::verify(HEADER, &proof).unwrap();
        for mutation in mutations() {
            assert_ne!(mutation, HEADER);
            assert!(cuts::verify(&mutation, &proof).is_none());
            assert!(cuts::certificate(&mutation).is_none());
        }
        for i in 0..proof.len() {
            let mut bad = proof.clone();
            bad[i] = 255;
            assert!(cuts::verify(HEADER, &bad).is_none());
        }
        assert!(cuts::verify(HEADER, &proof[..257]).is_none());
        let mut trailing = proof.clone();
        trailing.push(0);
        assert!(cuts::verify(HEADER, &trailing).is_none());
        let mut bytes = key.as_bytes().to_vec();
        bytes.extend(proof);
        let cert = VerificationCertificate::for_local_run(FRAGMENTS, &bytes)
            .unwrap()
            .unwrap();
        let mut report = serde_json::json!({});
        let mut manifest = m["manifest"].clone();
        manifest["language_component_registry_digest"] = serde_json::json!("0".repeat(64));
        let stale = crate::boolean_certificates::key(&manifest, HEADER).unwrap();
        assert!(!replay(HEADER, &stale, &cert, true, &mut report));
        assert!(!replay(HEADER, &key, &cert, false, &mut report));
        assert_eq!(report, serde_json::json!({}));
        assert!(replay(HEADER, &key, &cert, true, &mut report));
    }

    #[test]
    #[ignore = "requires independent Z3"]
    fn header_counterexamples() {
        use crate::z3_solver::{Outcome, Solver};
        use std::time::{Duration, Instant};
        let mut solver = Solver::spawn().unwrap();
        let mut solve = |wire: &str| {
            solver
                .check(wire, &[], false, Instant::now() + Duration::from_secs(5))
                .unwrap()
        };
        assert!(matches!(solve(HEADER), Outcome::Unsat(_)));
        for mutant in mutations() {
            assert!(matches!(solve(&mutant), Outcome::Sat(_)));
        }
    }
}
