//! Complete valuation certificates for the exact propositional sequence query.

use super::proof_receipts::digest;
use llmlang_spg::VerificationCertificate;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::unix::fs::DirBuilderExt;
use std::path::Path;

pub(super) const FORMAT: &str = "llmlang-bool-enumeration/v1";
const MAX_VARIABLES: usize = 8;
const MAX_INPUT: usize = 8192;
#[path = "boolean_rows.rs"]
mod rows;
use rows::KEY_BYTES;
const MAX_PAYLOAD: usize = KEY_BYTES + (1 << MAX_VARIABLES);

enum Term {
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
        rows::check_rows(key.as_bytes(), payload, self.valuations, self.assertions.len(),
            |row, selected| self.assertions[selected].value(row))
    }
}

pub(super) fn replay_rows(wire: &str) -> Option<usize> {
    Query::parse(wire).map(|query| query.valuations)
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
pub(super) fn record(directory: &Path, manifest: &Value, wire: &str, report: &mut Value) {
    let Some(query) = Query::parse(wire) else { return };
    let Some(key) = key(manifest, wire) else { return };
    let directory = directory.join("certificates");
    let file = directory.join(&key);
    let mut cached = Vec::new();
    let replayed = File::open(&file).is_ok_and(|f| {
        f.take((MAX_PAYLOAD + 1) as u64).read_to_end(&mut cached).is_ok()
            && query.check(&key, &cached)
    });
    let payload = if replayed {
        cached
    } else {
        let Some(payload) = query.issue(&key) else { return };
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
        payload
    };
    annotate(report, &key, &payload, if replayed { "replayed" } else { "generated" });
}

fn annotate(report: &mut Value, key: &str, payload: &[u8], source: &str) {
    report["certificate_evidence"] = json!({
        "query_digest": key,
        "source": source,
        "tools": {"format": FORMAT, "checker": "native-complete-valuation/v1"},
    });
    if let Ok(Some(certificate)) = VerificationCertificate::for_local_run(FORMAT, payload) {
        report["checked_certificate"] = json!(certificate);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replay_only_annotates_a_complete_refutation_of_the_parsed_wire() {
        let manifest = json!({"language_version":"test", "language_component_registry_digest":"registry"});
        let wire = "(declare-const a Bool)(declare-const b Bool)(assert (=> a b))(assert a)(assert (not b))";
        let identity = key(&manifest, wire).unwrap();
        // In declaration order, a is bit zero. On row 3 only (not b) is false.
        let payload = |indices: &[u8]| [identity.as_bytes(), indices].concat();
        let good = payload(&[1, 0, 1, 2]);
        let mut report = json!({});
        assert!(replay(wire, &identity, &good, &mut report));
        assert_eq!(report["certificate_evidence"]["source"], "replayed");
        assert_eq!(report["certificate_evidence"]["query_digest"], identity);
        let other = key(&manifest, "(assert false)").unwrap();
        let malformed = "(declare-const a Bool)(declare-const b Bool)(assert (=> a b true))(assert a)(assert (not b))";
        let malformed_key = key(&manifest, malformed).unwrap();
        let malformed_payload = [malformed_key.as_bytes(), &[1, 0, 1, 2]].concat();
        for (input, expected, evidence) in [
            (wire, &identity, payload(&[1, 0, 1])),
            (wire, &identity, payload(&[1, 0, 1, 2, 2])),
            (wire, &identity, payload(&[1, 0, 1, 3])),
            (wire, &identity, payload(&[1, 0, 1, 0])),
            (wire, &other, good),
            (malformed, &malformed_key, malformed_payload),
        ] {
            let mut untouched = json!({"kind":"body_conformance"});
            assert!(!replay(input, expected, &evidence, &mut untouched));
            assert_eq!(untouched, json!({"kind":"body_conformance"}));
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

#[path = "boolean_session.rs"]
pub mod session;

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
