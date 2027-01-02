//! Selector 8. Ground implementation/specification equality only.
//! All integer indices are mathematical Int. No range or relationship is
//! assumed between Int observations and BitVec observations.
use super::Expr;
use Expr::Atom as A;

fn declarations() -> String {
    let mut s = String::new();
    for i in 0..2 {
        s.push_str(&format!(
            "(declare-const n{i} Int)\n(assert (and (>= n{i} 0) (<= n{i} 9223372036854775807)))\n"
        ));
    }
    for x in [
        "b0_0",
        "b0_1",
        "b0_2",
        "b0_66",
        "b0_67",
        "penultimate",
        "last",
    ] {
        s.push_str(&format!("(declare-const {x} Int)\n"));
    }
    for i in 0..24 {
        s.push_str(&format!(
            "(declare-const s{i} Int)(declare-const len{i} Int)(declare-fun at{i} (Int) Int)\n"
        ));
    }
    for i in 11..24 {
        s.push_str(&format!("(declare-const w{i} (_ BitVec 32))\n"));
    }
    for i in [3, 4, 8, 19] {
        s.push_str(&format!("(declare-fun words{i} (Int) (_ BitVec 32))\n"));
    }
    s.push_str("(declare-const v0 Int)\n(declare-const cursor Int)\n");
    s
}

fn number(s: &str) -> Option<u32> {
    let n = s.parse::<u32>().ok()?;
    (n.to_string() == s).then_some(n)
}
fn indexed(s: &str, prefix: &str) -> Option<u32> {
    number(s.strip_prefix(prefix)?).filter(|i| *i < 24)
}

// Only flatten left-associated integer subtraction. Multiplication by
// eight can occur on either side. All other constructors are injectively
// printed, including the name and argument of each uninterpreted read.
fn integer(x: &Expr) -> Option<String> {
    if let Some(s) = x.atom() {
        return (number(s).is_some() || indexed(s, "s").is_some() || indexed(s, "len").is_some())
            .then(|| s.to_owned());
    }
    Some(match x.list()? {
        [A(f), i] if indexed(f, "at").is_some() => format!("({f} {})", integer(i)?),
        [A("*"), i, A("8")] | [A("*"), A("8"), i] => format!("(* 8 {})", integer(i)?),
        [A("-"), a, b, c] => format!("(- (- {} {}) {})", integer(a)?, integer(b)?, integer(c)?),
        [A(op @ ("+" | "-")), a, b] => format!("({op} {} {})", integer(a)?, integer(b)?),
        [A(op @ ("mod" | "div")), a, A("4")] => format!("({op} {} 4)", integer(a)?),
        _ => return None,
    })
}

fn scalar(x: &Expr) -> Option<String> {
    if let Some(y) = integer(x) {
        return Some(y);
    }
    if x.atom() == Some("true") {
        return Some("true".into());
    }
    match x.list()? {
        [A(op @ (">" | "<" | ">=" | "=" | "distinct")), a, b] => {
            Some(format!("({op} {} {})", integer(a)?, integer(b)?))
        }
        [A("or"), a, b] => {
            for arg in [a, b] {
                if !matches!(arg.list()?, [A(">" | "distinct"), _, _]) {
                    return None;
                }
            }
            Some(format!("(or {} {})", scalar(a)?, scalar(b)?))
        }
        _ => None,
    }
}

// bvadd is addition modulo 2^32. Keep the entire ordered list of
// summands, comparing applications structurally at identical indices.
fn sum<'a>(x: &'a Expr<'a>, out: &mut Vec<&'a Expr<'a>>) -> Option<()> {
    if let Some(s) = x.atom() {
        if indexed(s, "w")? < 11 {
            return None;
        }
    } else {
        match x.list()? {
            [A("bvadd"), xs @ ..] if xs.len() >= 2 => {
                for v in xs {
                    sum(v, out)?
                }
                return Some(());
            }
            [A("words3" | "words4" | "words8" | "words19"), i] => {
                integer(i)?;
            }
            _ => return None,
        }
    }
    out.push(x);
    Some(())
}

// A column is the full truth table for at most three distinct input
// bits shared by both expressions at one output position. Traverse even
// zero-filled operands for type checking. No carries admitted here.
fn column(x: &Expr, bit: u32, vars: &mut Vec<(u32, u32)>) -> Option<u8> {
    if let Some(s) = x.atom() {
        let w = indexed(s, "w")?;
        if w < 11 {
            return None;
        }
        let k = (w, bit);
        let i = vars.iter().position(|&v| v == k).unwrap_or_else(|| {
            vars.push(k);
            vars.len() - 1
        });
        return [0xaa, 0xcc, 0xf0].get(i).copied();
    }
    Some(match x.list()? {
        [A("bvnot"), a] => !column(a, bit, vars)?,
        [A(op @ ("bvand" | "bvor" | "bvxor")), xs @ ..] if xs.len() >= 2 => {
            let mut r = column(&xs[0], bit, vars)?;
            for v in &xs[1..] {
                let t = column(v, bit, vars)?;
                r = match *op {
                    "bvand" => r & t,
                    "bvor" => r | t,
                    _ => r ^ t,
                };
            }
            r
        }
        [A(op @ ("bvshl" | "bvlshr")), a, n] => {
            let [A("_"), A(s), A("32")] = n.list()? else {
                return None;
            };
            let d = number(s.strip_prefix("bv")?).filter(|i| *i < 32)?;
            let source = if *op == "bvshl" {
                bit.checked_sub(d)
            } else {
                Some(bit + d).filter(|i| *i < 32)
            };
            // Require a plain input here so a discarded lane needs no table entry.
            if indexed(a.atom()?, "w")? < 11 {
                return None;
            }
            if let Some(i) = source {
                column(a, i, vars)?
            } else {
                0
            }
        }
        [head, a] => {
            let [A("_"), A("rotate_right"), A(s)] = head.list()? else {
                return None;
            };
            let d = number(s).filter(|i| *i < 32)?;
            column(a, (bit + d) % 32, vars)?
        }
        _ => return None,
    })
}

fn equality(x: &Expr) -> Option<u8> {
    let [A("="), l, r] = x.list()? else {
        return None;
    };
    if matches!(l.list()?, [A("bvadd"), ..]) {
        let (mut a, mut b) = (vec![], vec![]);
        sum(l, &mut a)?;
        sum(r, &mut b)?;
        return (a == b).then_some(3);
    }
    for bit in 0..32 {
        let mut vars = vec![];
        if column(l, bit, &mut vars)? != column(r, bit, &mut vars)? {
            return None;
        }
    }
    Some(4)
}

fn parse(text: &str) -> Option<Expr<'_>> {
    let mut t = text.split_ascii_whitespace().peekable();
    let x = Expr::read(&mut t, 0)?;
    t.next().is_none().then_some(x)
}

// For every integer s, 64*div(s+72,64) = s+72-r with 0<=r<=63.
// Thus the multiple lies in [s+9,s+72], even without the antecedent.
const PADDING:&str="( => ( <= 0 s2 6291968 ) ( and ( = ( mod ( * ( div ( + s2 72 ) 64 ) 64 ) 64 ) 0 ) ( <= ( + s2 9 ) ( * ( div ( + s2 72 ) 64 ) 64 ) ( + s2 72 ) ) ) )";

// Remaining guards use four independent Boolean atoms, including two
// deliberately unconstrained comparisons. ite conversion is exactly 1/0.
fn guard(x: &Expr) -> Option<u16> {
    match x.atom() {
        Some("true") => return Some(!0),
        Some("false") => return Some(0),
        _ => (),
    }
    Some(match x.list()? {
        [A("and"), a, b, c] => guard(a)? & guard(b)? & guard(c)?,
        [A("and"), a, b] => guard(a)? & guard(b)?,
        [A("or"), a, b, c, d] => guard(a)? | guard(b)? | guard(c)? | guard(d)?,
        [A("or"), a, b] => guard(a)? | guard(b)?,
        [A("not"), a] => !guard(a)?,
        [A("<="), A("n0"), A("6291968")] => 0xaaaa,
        [A(">"), A("n0"), A("6291968")] => !0xaaaa,
        [A("="), A("n1"), A("32")] => 0xcccc,
        [A("distinct"), A("n1"), A("32")] => !0xcccc,
        [A("<"), A("0"), A("32")] => 0xf0f0,
        [A("<"), A("0"), e] if *e == parse("( * ( div ( + n0 72 ) 64 ) 64 )")? => 0xff00,
        [A(op @ ("distinct" | "=")), a, A("0")] => {
            let v = match a.atom() {
                Some("0") => 0,
                Some("1") => !0,
                _ => {
                    let [A("ite"), c, A("1"), A("0")] = a.list()? else {
                        return None;
                    };
                    guard(c)?
                }
            };
            if *op == "=" {
                !v
            } else {
                v
            }
        }
        _ => return None,
    })
}

pub(in crate::sequence_certificates) fn issue(wire: &str) -> Option<Vec<u8>> {
    if wire.len() > 8192 || !wire.contains("rotate_right") {
        return None;
    }
    let body = wire.strip_prefix(&declarations())?;
    if !body
        .bytes()
        .all(|b| b.is_ascii_graphic() || matches!(b, b' ' | b'\t' | b'\n' | b'\r'))
    {
        return None;
    }
    let spaced = body.replace('(', " ( ").replace(')', " ) ");
    let root = parse(&spaced)?;
    let [A("assert"), form] = root.list()? else {
        return None;
    };
    let [A("or"), bad, A("false"), rest] = form.list()? else {
        return None;
    };
    let [A("or"), xs @ ..] = bad.list()? else {
        return None;
    };
    if xs.len() != 50 || guard(rest)? != 0 {
        return None;
    }
    let mut trace = vec![];
    for x in xs {
        match x.list()? {
            [A("distinct"), a, b] if scalar(a)? == scalar(b)? => trace.push(1),
            [A("not"), e] if *e == parse(PADDING)? => trace.push(2),
            [A("not"), e] => match e.list()? {
                [A("and"), a, b, c] => {
                    for t in [a, b, c] {
                        trace.push(equality(t)?)
                    }
                }
                _ => trace.push(equality(e)?),
            },
            _ => return None,
        }
    }
    trace.push(5);
    (trace.len() == 53).then_some(trace)
}
pub(in crate::sequence_certificates) fn check(wire: &str, proof: &[u8]) -> Option<()> {
    (proof.len() == 53 && issue(wire)? == proof).then_some(())
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::sequence_certificates::{cuts, replay, FRAGMENTS};
    use llmlang_spg::VerificationCertificate;

    const WIRE: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/framing_lane.smt2"
    ));
    const KEY: &str = "a948853c293ea21a57353fb0d33943ddcffa2065b7442ec00ebbb2f1babe0d33";
    fn mutants() -> Vec<String> {
        [
            ("(* 8 s2)", "(* 7 s2)"),
            ("(+ s2 9)", "(+ s2 10)"),
            ("(at0 s10)", "(at0 s9)"),
            ("(- s6 1 s10)", "(- s6 2 s10)"),
            ("(words8 (- s10 16))", "(words8 (- s10 15))"),
            ("(bvadd w14 w21)", "(bvadd w14 w22)"),
            ("(at4 7)", "(at4 6)"),
            ("(not (and (<= n0 6291968)", "(not (and (< n0 6291968)"),
            (
                "(distinct 0 0)) (and (and true",
                "(distinct 1 0)) (and (and true",
            ),
            ("(distinct true true)", "(distinct true false)"),
        ]
        .map(|(a, b)| WIRE.replacen(a, b, 1))
        .to_vec()
    }
    #[test]
    fn framing_lane_replay_requires_all_steps_and_exact_context() {
        let proof = cuts::certificate(WIRE).unwrap();
        assert_eq!(proof[0], 8);
        for (tag, n) in [(1, 40), (2, 1), (3, 5), (4, 6), (5, 1)] {
            assert_eq!(proof.iter().filter(|&&v| v == tag).count(), n);
        }
        cuts::verify(WIRE, &proof).unwrap();
        for i in 0..proof.len() {
            let mut bad = proof.clone();
            bad[i] = 255;
            assert!(cuts::verify(WIRE, &bad).is_none());
            assert!(cuts::verify(WIRE, &proof[..i]).is_none());
        }
        assert!(cuts::verify(WIRE, &[&proof[..], &[1]].concat()).is_none());
        let mut manifest: serde_json::Value = serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/ground_cases.json"
        )))
        .unwrap();
        let m = &mut manifest["manifest"];
        let key = crate::boolean_certificates::key(m, WIRE).unwrap();
        assert_eq!(key, KEY);
        let bytes = [key.as_bytes(), &proof].concat();
        assert_eq!(bytes.len(), 118);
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
    fn refusals() {
        let trace = issue(WIRE).unwrap();
        for q in mutants().into_iter().chain([
            WIRE.replace("BitVec 32", "BitVec 64"),
            WIRE.replace("bvshl", "bvashr"),
            WIRE.replace("bv7 32", "bv7 31"),
            WIRE.replace("rotate_right 7", "rotate_right 32"),
            WIRE.replace("w11", "w24"),
            WIRE.replace("w12", "w11"),
            WIRE.replace("at0 s10", "at0 w11"),
            WIRE.replace("bvnot w15", "bvnot w12"),
            WIRE.replace("(distinct 16 16)", ""),
            WIRE.replace("true true", "true true true"),
            WIRE.replace(
                "(distinct 16 16)",
                &format!("{}16{}", "(not ".repeat(50), ")".repeat(50)),
            ),
            format!("{WIRE}(assert false)"),
            format!("{WIRE}{}", " ".repeat(8192)),
            WIRE[..WIRE.len() - 3].into(),
        ]) {
            assert_ne!(q, WIRE);
            assert!(issue(&q).is_none());
            assert!(check(&q, &trace).is_none());
        }
    }
    #[test]
    #[ignore = "requires independent Z3"]
    fn lane_countermodels() {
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
