//! Complete valuation certificates for the exact propositional sequence query.

use super::proof_receipts::digest;
use crate::proof_metrics::Metrics;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::unix::fs::DirBuilderExt;
use std::path::Path;

pub(super) const FORMAT: &str = "llmlang-bool-enumeration/v1";
const MAX_VARIABLES: usize = 8;
const MAX_INPUT: usize = 8192;
const KEY_BYTES: usize = 64;
const MAX_PAYLOAD: usize = KEY_BYTES + (1 << MAX_VARIABLES);

// The only variables in a certificate remain Boolean. A sequence exit
// code can be a literal or a choice between two literals on one of those
// variables. No integer assignment, arithmetic or solver model is assumed.
enum ExitCode {
    Literal(i64),
    Choice { flag: usize, yes: i64, no: i64 },
}

fn literal(token: &str) -> Option<i64> {
    // Accept the sequence emitter's canonical decimal spelling only.
    let number = token.parse::<i64>().ok()?;
    (number.to_string() == token).then_some(number)
}

impl ExitCode {
    fn parse<'a>(
        tokens: &mut impl Iterator<Item = &'a str>,
        symbols: &BTreeMap<&str, usize>,
    ) -> Option<Self> {
        let token = tokens.next()?;
        if token != "(" {
            return Some(Self::Literal(literal(token)?));
        }
        if tokens.next()? != "ite" {
            return None;
        }
        let flag = *symbols.get(tokens.next()?)?;
        let yes = literal(tokens.next()?)?;
        let no = literal(tokens.next()?)?;
        (tokens.next()? == ")").then_some(Self::Choice { flag, yes, no })
    }

    fn value(&self, valuation: usize) -> i64 {
        match *self {
            Self::Literal(n) => n,
            Self::Choice { flag, yes, no } => if valuation & (1 << flag) != 0 { yes } else { no },
        }
    }
}

enum Term {
    Different(ExitCode, ExitCode),
    Constant(bool),
    Variable(usize),
    Not(Box<Term>),
    And(Vec<Term>),
    Or(Vec<Term>),
    Equal(Box<Term>, Box<Term>),
    Implies(Box<Term>, Box<Term>),
}

impl Term {
    fn value(&self, valuation: usize) -> bool {
        match self {
            Self::Different(a, b) => a.value(valuation) != b.value(valuation),
            Self::Constant(value) => *value,
            Self::Variable(index) => valuation & (1 << index) != 0,
            Self::Not(term) => !term.value(valuation),
            Self::And(terms) => terms.iter().all(|term| term.value(valuation)),
            Self::Or(terms) => terms.iter().any(|term| term.value(valuation)),
            Self::Equal(left, right) => left.value(valuation) == right.value(valuation),
            Self::Implies(left, right) => !left.value(valuation) || right.value(valuation),
        }
    }

    fn parse<'a>(
        tokens: &mut std::iter::Peekable<impl Iterator<Item = &'a str>>,
        symbols: &BTreeMap<&str, usize>,
        depth: usize,
    ) -> Option<Self> {
        if depth > 64 {
            return None;
        }
        let head = tokens.next()?;
        if head != "(" {
            return Some(match head {
                "true" => Self::Constant(true),
                "false" => Self::Constant(false),
                name => Self::Variable(*symbols.get(name)?),
            });
        }
        let op = tokens.next()?;
        // Compare closed literal atoms in the exact generated wire.
        // Keep Boolean equality below separate from literal equality.
        let atom = match op {
            "distinct" => Some(Self::Different(
                ExitCode::parse(tokens, symbols)?,
                ExitCode::parse(tokens, symbols)?,
            )),
            "<=" => {
                let low = literal(tokens.next()?)?;
                let n = literal(tokens.next()?)?;
                let high = literal(tokens.next()?)?;
                Some(Self::Constant(low <= n && n <= high))
            }
            ">" => Some(Self::Constant(literal(tokens.next()?)? > literal(tokens.next()?)?)),
            "=" if literal(tokens.peek()?).is_some() => {
                Some(Self::Constant(literal(tokens.next()?)? == literal(tokens.next()?)?))
            }
            _ => None,
        };
        if let Some(term) = atom {
            return (tokens.next()? == ")").then_some(term);
        }
        let mut args = Vec::new();
        while tokens.peek().copied()? != ")" {
            args.push(Self::parse(tokens, symbols, depth + 1)?);
        }
        tokens.next()?;
        match (op, args.len()) {
            ("not", 1) => Some(Self::Not(Box::new(args.pop()?))),
            ("and", 2..) => Some(Self::And(args)),
            ("or", 2..) => Some(Self::Or(args)),
            ("=" | "=>", 2) => {
                let right = Box::new(args.pop()?);
                let left = Box::new(args.pop()?);
                Some(if op == "=" { Self::Equal(left, right) } else { Self::Implies(left, right) })
            }
            _ => None,
        }
    }
}

struct Query {
    valuations: usize,
    assertions: Vec<Term>,
}

impl Query {
    fn parse(wire: &str) -> Option<Self> {
        if wire.len() > MAX_INPUT || !wire.is_ascii() {
            return None;
        }
        let spaced = wire.replace('(', " ( ").replace(')', " ) ");
        let mut tokens = spaced.split_ascii_whitespace().peekable();
        let mut symbols = BTreeMap::new();
        let mut assertions = Vec::new();
        while tokens.peek().is_some() {
            if tokens.next()? != "(" {
                return None;
            }
            match tokens.next()? {
                "declare-const" if assertions.is_empty() => {
                    let name = tokens.next()?;
                    if symbols.len() == MAX_VARIABLES
                        || name == "true" || name == "false"
                        || !name.as_bytes().first()?.is_ascii_alphabetic()
                        || !name.bytes().all(|ch| ch.is_ascii_alphanumeric() || ch == b'_')
                        || tokens.next()? != "Bool"
                        || symbols.insert(name, symbols.len()).is_some()
                    {
                        return None;
                    }
                }
                "assert" if assertions.len() < 256 => {
                    assertions.push(Term::parse(&mut tokens, &symbols, 0)?);
                }
                _ => return None,
            }
            if tokens.next()? != ")" {
                return None;
            }
        }
        (!assertions.is_empty()).then_some(Self { valuations: 1 << symbols.len(), assertions })
    }

    fn issue(&self, key: &str) -> Option<Vec<u8>> {
        let mut payload = key.as_bytes().to_vec();
        for valuation in 0..self.valuations {
            let refuted = self.assertions.iter().position(|term| !term.value(valuation))?;
            payload.push(u8::try_from(refuted).ok()?);
        }
        Some(payload)
    }

    fn check(&self, key: &str, payload: &[u8]) -> bool {
        let Some(witnesses) = payload.strip_prefix(key.as_bytes()) else { return false };
        witnesses.len() == self.valuations && witnesses.iter().enumerate().all(|(valuation, selected)| {
            self.assertions.get(usize::from(*selected)).is_some_and(|term| !term.value(valuation))
        })
    }
}

pub(super) fn key(manifest: &Value, wire: &str) -> Option<String> {
    digest(json!([FORMAT, manifest["language_version"],
        manifest["language_component_registry_digest"], wire]))
}

pub(super) fn replay(wire: &str, key: &str, payload: &[u8], report: &mut Value) -> bool {
    if !Query::parse(wire).is_some_and(|query| query.check(key, payload)) {
        return false;
    }
    annotate(report, key, payload, "replayed");
    true
}

/// The query must be freshly lowered by the trusted sequence verifier. A
/// witness byte selects a false assertion for each valuation, in declaration
/// order. Complete enumeration rules out every Boolean counterexample.
pub(super) fn record(
    directory: &Path, manifest: &Value, wire: &str, report: &mut Value,
    allow_replay: bool, report_history: bool,
) {
    let Some(query) = Query::parse(wire) else { return };
    let Some(key) = key(manifest, wire) else { return };
    let directory = directory.join("certificates");
    let file = directory.join(&key);
    let mut cached = Vec::new();
    let replayed = allow_replay && File::open(&file).is_ok_and(|f| {
        f.take((MAX_PAYLOAD + 1) as u64).read_to_end(&mut cached).is_ok()
            && query.check(&key, &cached)
    });
    let (payload, cpu_ns) = if replayed {
        (cached, None)
    } else {
        let start = crate::proof_metrics::thread_cpu_ns();
        let Some(payload) = query.issue(&key) else { return };
        let cpu_ns = crate::proof_metrics::elapsed(start);
        if !query.check(&key, &payload) {
            return;
        }
        let write = || -> std::io::Result<()> {
            fs::DirBuilder::new().mode(0o700).recursive(true).create(&directory)?;
            let mut staged = tempfile::NamedTempFile::new_in(&directory)?;
            staged.write_all(&payload)?;
            staged.flush()?;
            staged.persist(&file)?;
            Ok(())
        };
        let _ = write();
        (payload, cpu_ns)
    };
    if report_history {
        crate::proof_metrics::certificate(report, payload.len(), cpu_ns);
    }
    annotate(report, &key, &payload, if replayed { "replayed" } else { "generated" });
}

fn annotate(report: &mut Value, key: &str, payload: &[u8], source: &str) {
    report["certificate_evidence"] = json!({
        "query_digest": key,
        "source": source,
        "tools": {"format": FORMAT, "checker": "native-complete-valuation/v1"},
    });
    if let Ok(Some(certificate)) = Metrics::from_check(report).inline(FORMAT, payload) {
        report["checked_certificate"] = json!(certificate);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boolean_replay_has_size_but_no_generation_charge() {
        let wire = "(declare-const x Bool)(assert x)(assert (not x))";
        let directory = tempfile::tempdir().unwrap();
        let mut generated = json!({});
        record(directory.path(), &json!({}), wire, &mut generated, true, true);
        assert_eq!(generated["certificate_evidence"]["source"], "generated");
        assert_eq!(generated["certificate_size_bytes"], (KEY_BYTES + 2).to_string());
        assert!(generated["certificate_cpu_ns"].as_str().unwrap().parse::<u64>().is_ok());
        let mut replayed = json!({});
        record(directory.path(), &json!({}), wire, &mut replayed, true, true);
        assert_eq!(replayed["certificate_evidence"]["source"], "replayed");
        assert_eq!(replayed["certificate_size_bytes"], generated["certificate_size_bytes"]);
        assert_eq!(replayed["checked_certificate"], generated["checked_certificate"]);
        assert!(replayed.get("certificate_cpu_ns").is_none());
        assert!(replayed.get("solver_cpu_ns").is_none());
        let mut embedded = json!({});
        record(directory.path(), &json!({}), wire, &mut embedded, false, false);
        generated.as_object_mut().unwrap().remove("certificate_size_bytes");
        generated.as_object_mut().unwrap().remove("certificate_cpu_ns");
        assert_eq!(embedded, generated);
    }

    #[test]
    fn sequence_exit_atoms_still_require_every_boolean_assignment() {
        let wire = "(declare-const x Bool)(declare-const y Bool)
            (assert (or (not (<= -1 0 1)) (> 1 2) (= 1 0)
                        (distinct (ite x 1 2) (ite x 1 2))))";
        let query = Query::parse(wire).unwrap();
        let key = key(&json!({}), wire).unwrap();
        let proof = query.issue(&key).unwrap();
        assert_eq!(&proof[KEY_BYTES..], &[0; 4]);
        assert!(query.check(&key, &proof));
        for (before, after) in [
            ("-1 0 1", "-1 2 1"), ("-1 0 1", "-1 -2 1"),
            ("> 1 2", "> 3 2"), ("= 1 0", "= 1 1"),
            ("ite x 1 2", "ite x 1 0"), ("ite x 1 2", "ite x 0 2"),
            ("ite x 1 2", "ite y 1 2"),
        ] {
            let changed = Query::parse(&wire.replacen(before, after, 1)).unwrap();
            assert!(changed.issue(&key).is_none());
            assert!(!changed.check(&key, &proof));
        }
        for atom in [
            "(distinct x 1)", "(distinct 1 1 2)", "(distinct (ite x 1 true) 1)",
            "(distinct (ite z 1 2) 2)", "(= 1 true)", "(> (+ 0 1) 2)", "(<= 1 1)",
            "(<= -1 0 1 2)", "(= 01 1)", "(= +1 1)", "(> 9223372036854775808 1)",
        ] {
            let text = format!("(declare-const x Bool)(assert {atom})");
            assert!(Query::parse(&text).is_none(), "{atom}");
        }
    }

    #[test]
    fn checks_the_entire_domain_and_the_exact_query() {
        let query = Query::parse("(declare-const x Bool)(assert x)(assert (not x))").unwrap();
        let key = "a".repeat(KEY_BYTES);
        let valid = query.issue(&key).unwrap();
        assert_eq!(&valid[KEY_BYTES..], &[0, 1]);
        assert!(query.check(&key, &valid));
        assert!(!query.check(&"b".repeat(KEY_BYTES), &valid));
        assert!(!query.check(&key, &valid[..valid.len() - 1]));
        let weaker = Query::parse("(declare-const x Bool)(assert x)(assert x)").unwrap();
        assert!(weaker.issue(&key).is_none());
        assert!(!weaker.check(&key, &valid));
        for unsupported in ["(declare-const x Int)(assert (= x x))", "(assert (forall ((x Bool)) x))",
                            "(assert (or false))", "(declare-const x Bool)(declare-const x Bool)"] {
            assert!(Query::parse(unsupported).is_none(), "{unsupported}");
        }
    }
}


/// Re-evaluate both assignments of a freshly lowered first-event VC.
/// The caller supplies an independent source interpretation. Any mismatch
/// between the source and the asserted counterexample formula is unresolved.
pub(super) fn event_evidence(wire: &str, key: &str, violates: bool) -> Option<Value> {
    let query = Query::parse(wire)?;
    if !wire.starts_with("(declare-const yielded Bool)\n")
        || query.valuations != 2 || query.assertions.len() != 1
        || query.assertions[0].value(0) || query.assertions[0].value(1) != violates
    {
        return None;
    }
    if violates {
        return Some(json!({"model":{"yielded":true}}));
    }
    // One assertion per VC. Its index must be zero on every assignment.
    let mut payload = key.as_bytes().to_vec();
    payload.extend([0, 0]);
    query.check(key, &payload).then(|| json!({"false_indices":[0,0]}))
}
