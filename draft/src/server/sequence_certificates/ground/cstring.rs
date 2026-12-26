//! Selector 9. Exact symbolic evaluation in the two cases of a
//! singleton search from zero. No unfolding by sequence length.
use super::Expr::{self, Atom as A};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Value {
    Input,
    UnitZero,
    Appended,
    // Nonnegative, otherwise unconstrained first position in the hit case.
    First,
    Length(u32),
    Number(i64),
    Truth(bool),
}
use Value::*;

impl Value {
    fn sort(self) -> &'static str {
        match self {
            Input | UnitZero | Appended => "Seq",
            Truth(_) => "Bool",
            _ => "Int",
        }
    }
    fn truth(self) -> Option<bool> {
        if let Truth(b) = self {
            Some(b)
        } else {
            None
        }
    }
    fn compare(self, rhs: Self) -> Option<std::cmp::Ordering> {
        use std::cmp::Ordering;
        Some(match (self, rhs) {
            // Singleton match at offset zero is strictly inside input.
            (First, Length(_)) => Ordering::Less,
            (Length(_), First) => Ordering::Greater,
            (First, Number(0)) => return None, // equality at zero is possible
            (Length(a), Length(b)) => a.cmp(&b),
            (Number(a), Number(b)) => a.cmp(&b),
            (First, First) => Ordering::Equal,
            _ => return None,
        })
    }
}

struct Case<'a> {
    hit: bool,
    env: BTreeMap<&'a str, Value>,
}
impl Case<'_> {
    fn evaluate(&self, x: &Expr) -> Option<Value> {
        if let Some(name) = x.atom() {
            return match name {
                "0" => Some(Number(0)),
                "1" => Some(Number(1)),
                _ => self.env.get(name).copied(),
            };
        }
        Some(match x.list()? {
            [A("seq.len"), a] if self.evaluate(a)? == Input => Length(0),
            [A("seq.unit"), a] if self.evaluate(a)? == Number(0) => UnitZero,
            [A("seq.++"), a, b] if self.evaluate(a)? == Input && self.evaluate(b)? == UnitZero => {
                Appended
            }
            [A("seq.indexof"), a, b, c]
                if self.evaluate(a)? == Input
                    && self.evaluate(b)? == UnitZero
                    && self.evaluate(c)? == Number(0) =>
            {
                if self.hit {
                    First
                } else {
                    Number(-1)
                }
            }
            [A("-"), A("1")] => Number(-1),
            [A("+"), a, b] => match (self.evaluate(a)?, self.evaluate(b)?) {
                (Length(n), Number(1)) => Length(n.checked_add(1)?),
                (i, Number(0)) if i.sort() == "Int" => i,
                _ => return None,
            },
            [A("ite"), g, a, b] => {
                let (l, r) = (self.evaluate(a)?, self.evaluate(b)?);
                if l.sort() != r.sort() {
                    return None;
                }
                if self.evaluate(g)?.truth()? {
                    l
                } else {
                    r
                }
            }
            [A("="), a, b] => {
                let (l, r) = (self.evaluate(a)?, self.evaluate(b)?);
                // Distinct symbolic terms may coincide. Never infer disequality
                // from their tags alone.
                if l == r {
                    Truth(true)
                } else {
                    Truth(l.compare(r)?.is_eq())
                }
            }
            [A(op @ ("<" | ">=" | ">")), a, b] => {
                let (l, r) = (self.evaluate(a)?, self.evaluate(b)?);
                if (l, r) == (First, Number(0)) {
                    Truth(match *op {
                        "<" => false,
                        ">=" => true,
                        _ => return None,
                    })
                } else {
                    let ord = l.compare(r)?;
                    Truth(match *op {
                        "<" => ord.is_lt(),
                        ">=" => ord.is_ge(),
                        _ => ord.is_gt(),
                    })
                }
            }
            [A("not"), a] => Truth(!self.evaluate(a)?.truth()?),
            [A(op @ ("and" | "or")), xs @ ..] if xs.len() >= 2 => {
                let and = *op == "and";
                let mut result = and;
                for v in xs {
                    let b = self.evaluate(v)?.truth()?;
                    result = if and { result && b } else { result || b };
                }
                Truth(result)
            }
            _ => return None,
        })
    }
}

pub(in crate::sequence_certificates) fn derive(wire: &str) -> Option<Vec<u8>> {
    if wire.len() > 2048 || !wire.starts_with("(declare-const input (Seq Int))") {
        return None;
    }
    if !wire
        .bytes()
        .all(|b| b.is_ascii_graphic() || matches!(b, b' ' | b'\n' | b'\t' | b'\r'))
    {
        return None;
    }
    let spaced = wire.replace('(', " ( ").replace(')', " ) ");
    let mut tokens = spaced.split_ascii_whitespace().peekable();
    let mut read = || Expr::read(&mut tokens, 0);
    read()?; // Exact declaration checked above.
    let mut cases = [false, true].map(|hit| Case {
        hit,
        env: BTreeMap::from([("input", Input)]),
    });
    for (name, sort) in [
        ("len", "Int"),
        ("capacity", "Int"),
        ("copied", "Seq"),
        ("expected_index", "Int"),
        ("scan_index", "Int"),
        ("error_index", "Int"),
        ("terminated", "Seq"),
        ("terminated_index", "Int"),
    ] {
        let def = read()?;
        let [A("define-fun"), A(n), args, ty, e] = def.list()? else {
            return None;
        };
        if *n != name || !args.list()?.is_empty() {
            return None;
        }
        match sort {
            "Int" if ty.atom() == Some("Int") => (),
            "Seq" if matches!(ty.list()?, [A("Seq"), A("Int")]) => (),
            _ => return None,
        }
        for case in &mut cases {
            let v = case.evaluate(e)?;
            if v.sort() != sort {
                return None;
            }
            case.env.insert(name, v);
        }
    }
    let premise = read()?;
    let [A("assert"), p] = premise.list()? else {
        return None;
    };
    if !matches!(
        p.list()?,
        [A("<="), A("0"), A("len"), A("9223372036854775807")]
    ) {
        return None;
    }
    let assertion = read()?;
    let [A("assert"), bad] = assertion.list()? else {
        return None;
    };
    let [A("or"), a, b, c, d, e] = bad.list()? else {
        return None;
    };
    if tokens.next().is_some() {
        return None;
    }
    let mut trace = vec![];
    for case in cases {
        let index = if case.hit { First } else { Number(-1) };
        // Check the identities supplying the original guards. The proof
        // itself works even without the signed length upper bound.
        for (name, v) in [
            ("len", Length(0)),
            ("capacity", Length(1)),
            ("copied", Input),
            ("expected_index", index),
            ("scan_index", index),
            ("error_index", index),
            ("terminated", Appended),
            ("terminated_index", if case.hit { First } else { Length(0) }),
        ] {
            if case.env.get(name) != Some(&v) {
                return None;
            }
        }
        trace.push(if case.hit { 2 } else { 1 });
        for (i, arm) in [a, b, c].into_iter().enumerate() {
            if case.evaluate(arm)?.truth()? {
                return None;
            }
            trace.push(10 + i as u8);
        }
        // Record the exact return-path mask, even for an untaken guard.
        for (arm, op, count) in [(d, ">=", 2), (e, "<", 4)] {
            let [A("and"), guard, failures] = arm.list()? else {
                return None;
            };
            let [A(test), A("scan_index"), A("0")] = guard.list()? else {
                return None;
            };
            let [A("or"), reasons @ ..] = failures.list()? else {
                return None;
            };
            if *test != op || reasons.len() != count {
                return None;
            }
            let taken = case.evaluate(guard)?.truth()?;
            let mut mask = 0;
            for (bit, reason) in reasons.iter().enumerate() {
                if case.evaluate(reason)?.truth()? {
                    mask |= 1 << bit;
                }
            }
            if taken && mask != 0 {
                return None;
            }
            trace.push(mask | (u8::from(taken) << 7));
        }
    }
    Some(trace)
}
pub(in crate::sequence_certificates) fn check(wire: &str, trace: &[u8]) -> Option<()> {
    (trace.len() == 12 && derive(wire)? == trace).then_some(())
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::sequence_certificates::{cuts, replay, FRAGMENTS};
    use llmlang_spg::VerificationCertificate;

    const WIRE: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/cstring.smt2"
    ));
    const KEY: &str = "feee615c7a544f31ff3a619368b311c7d8c5f897e670dc01c8887290c8b1d71b";

    #[test]
    fn current_query_requires_both_guard_masks_and_exact_key() {
        let proof = cuts::certificate(WIRE).unwrap();
        assert_eq!(proof, [9, 1, 10, 11, 12, 1, 128, 2, 10, 11, 12, 128, 9]);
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
        assert_eq!(bytes.len(), 77);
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
    fn fail_closed() {
        let proof = derive(WIRE).unwrap();
        for q in [
            WIRE.replace("Seq Int", "Seq Bool"),
            WIRE.replace("copied ()", "input ()"),
            WIRE.replace("seq.indexof", "seq.last_indexof"),
            WIRE.replace("9223372036854775807", "2"),
            WIRE.replace(">= scan_index", "< scan_index"),
            WIRE.replace("(> (+ len 1) capacity)", ""),
            WIRE.replace(
                "(+ len 1)",
                &format!("{}len{}", "(+ ".repeat(52), " 0)".repeat(52)),
            ),
            format!("{WIRE}(assert false)"),
            format!("{WIRE}{}", " ".repeat(2048)),
            WIRE[..WIRE.len() - 1].to_owned(),
        ] {
            assert_ne!(q, WIRE);
            assert!(derive(&q).is_none());
            assert!(check(&q, &proof).is_none());
        }
    }

    #[test]
    #[ignore = "requires independent Z3"]
    fn index_and_return_counterexamples() {
        use crate::z3_solver::{Outcome, Solver};
        use std::time::{Duration, Instant};
        let mut solver = Solver::spawn().unwrap();
        let mut solve = |q: &str| {
            solver
                .check(q, &[], false, Instant::now() + Duration::from_secs(5))
                .unwrap()
        };
        assert!(matches!(solve(WIRE), Outcome::Unsat(_)));
        let original = derive(WIRE).unwrap();
        for (from, to, input) in [
            ("(+ len 1)", "(+ len 0)", "(as seq.empty (Seq Int))"),
            ("(seq.++ copied (seq.unit 0))", "copied", "(seq.unit 7)"),
            (
                "(seq.++ copied (seq.unit 0))",
                "(seq.++ (seq.unit 0) copied)",
                "(seq.unit 7)",
            ),
            ("(ite (= 0 0) len", "(ite (= 0 0) (+ len 1)", "(seq.unit 7)"),
            (
                "(+ scan_index 0)",
                "(+ scan_index 1)",
                "(seq.++ (seq.unit 8) (seq.unit 0))",
            ),
            (
                "scan_index () Int (seq.indexof input (seq.unit 0) 0)",
                "scan_index () Int (seq.indexof input (seq.unit 1) 0)",
                "(seq.++ (seq.unit 8) (seq.unit 0) (seq.unit 9))",
            ),
            (
                "scan_index () Int (seq.indexof input (seq.unit 0) 0)",
                "scan_index () Int (seq.indexof input (seq.unit 0) 1)",
                "(seq.++ (seq.unit 0) (seq.unit 8) (seq.unit 0))",
            ),
            ("(< scan_index 0)", "(>= scan_index 0)", "(seq.unit 0)"),
        ] {
            let bad = WIRE.replacen(from, to, 1);
            assert_ne!(bad, WIRE);
            assert!(check(&bad, &original).is_none());
            assert!(cuts::certificate(&bad).is_none());
            let query = format!("{bad}\n(assert (= input {input}))");
            assert!(matches!(solve(&query), Outcome::Sat(_)), "{from}");
        }
    }
}

#[test]
fn equation_replay_cannot_replace_either_provider() {
    use serde_json::json;
    let mut providers = vec![];
    for name in ["scan", "append"] {
        providers.push(json!({"implementation_hash":name,"rule_hash":format!("{name}-rule")}));
    }
    for lost in [None, Some(0), Some(1)] {
        let mut checks = vec![json!({
            "kind":"body_conformance","status":"VERIFIED","c_string_providers":providers,
            "checked_certificate":{},"certificate_evidence":{},"verification_run_reuse":{}
        })];
        for (i, p) in providers.iter().enumerate() {
            let mut receipt = p.clone();
            receipt["kind"] = json!("body_conformance");
            receipt["status"] = json!("VERIFIED");
            if Some(i) == lost {
                receipt["rule_hash"] = json!("stale")
            }
            checks.push(receipt);
        }
        let mut reply = json!({"ok":true,"report":{}});
        crate::sequence_proof::attach(&mut reply, checks);
        assert_eq!(reply["ok"], lost.is_none());
        let row = &reply["report"]["sequence_checks"][0];
        assert_eq!(
            row["status"],
            if lost.is_some() {
                "UNKNOWN"
            } else {
                "VERIFIED"
            }
        );
        for field in [
            "checked_certificate",
            "certificate_evidence",
            "verification_run_reuse",
        ] {
            assert_eq!(row.get(field).is_some(), lost.is_none());
        }
    }
}
