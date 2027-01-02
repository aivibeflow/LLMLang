//! Test-only ADR-091 obligations for ordinary scalar predicates and byte regions.
//! The raw query uses the whole typed domain. A contract additionally needs
//! inhabited entry, total outcomes and effect checks, in that order. No claim
//! about source execution, address safety, permissions or alias freedom.
mod allowed;
use super::*;
use crate::sequence_proof::failed_requirements;
use llmlang_spg::{
    canonical_ast::{parse_unified_body_type_annotation_in, BodyType, ScalarType},
    FunctionSignature,
};

#[derive(Default)]
struct Domain {
    declarations: String,
    values: BTreeMap<String, String>,
    lengths: BTreeMap<String, String>,
}

impl Domain {
    fn declare(&mut self, name: &str, kind: &str, scope: &Scope) -> Check<(&'static str, String)> {
        let id = format!("v{}", self.values.len() + self.lengths.len());
        let ty = if scope.entries.slice(name).is_some() {
            self.lengths.insert(name.into(), id.clone());
            ScalarType::Usize
        } else {
            self.values.insert(name.into(), id.clone());
            let BodyType::Scalar(ty) =
                parse_unified_body_type_annotation_in(kind, &[]).map_err(|_| Unsupported)?
            else {
                return Err(Unsupported);
            };
            ty
        };
        let (sort, range) = if ty == ScalarType::Bool {
            ("Bool", "true".into())
        } else {
            let (min, max) = ty.integer_bounds().ok_or(Unsupported)?;
            let min = if min < 0 {
                format!("(- {})", -min)
            } else {
                min.to_string()
            };
            ("Int", format!("(<= {min} {id} {max})"))
        };
        self.declarations
            .push_str(&format!("(declare-const {id} {sort})\n(assert {range})\n"));
        Ok((sort, range))
    }

    // Names never enter solver syntax. The parser has normalized integer literals.
    fn term(&self, term: &Term) -> Check<String> {
        Ok(match term {
            Term::Int(n) => n.clone(),
            Term::Bool(b) => b.to_string(),
            Term::Variable(name, _, _) => self.values.get(name).ok_or(Unsupported)?.clone(),
            Term::EntryLength(name, _) => self.lengths.get(name).ok_or(Unsupported)?.clone(),
            Term::Apply(op, _, args, _) => {
                let op = match *op {
                    "==" => "=",
                    "!=" => "distinct",
                    "negate" => "-",
                    "+" | "-" | "<" | "<=" | ">" | ">=" | "and" | "or" | "not" => *op,
                    _ => return Err(Unsupported),
                };
                let terms = args.iter().map(|t| self.term(t)).collect::<Check<Vec<_>>>()?;
                format!("({op} {})", terms.join(" "))
            }
        })
    }
}

fn inputs(signature: &FunctionSignature) -> Check<(Scope, Domain)> {
    let sig = &signature.typed;
    llmlang_spg::function_signature_text(sig).map_err(|_| Invalid)?;
    signature.check_unified_size_types().map_err(|_| Unsupported)?;
    let scope = Scope::from_signature(sig)?;
    let mut domain = Domain::default();
    for p in sig["parameters"].as_array().ok_or(Invalid)? {
        domain.declare(
            p["name"].as_str().ok_or(Invalid)?,
            p["type"].as_str().ok_or(Unsupported)?,
            &scope,
        )?;
    }
    Ok((scope, domain))
}

fn query(signature: &FunctionSignature, blocks: &[Block]) -> Check<String> {
    let (scope, mut domain) = inputs(signature)?;
    domain.declare(
        "result",
        signature.typed["result"].as_str().ok_or(Unsupported)?,
        &scope,
    )?;
    let failure = failures(&scope, &domain, true, blocks)?;
    Ok(format!(
        "{}(declare-const witness Int)\n(assert {failure})",
        domain.declarations
    ))
}

fn failures(scope: &Scope, domain: &Domain, value: bool, blocks: &[Block]) -> Check<String> {
    if blocks.is_empty() {
        return Err(Invalid);
    }
    let mut symbols = scope.entries.clone();
    if value {
        symbols.bind_result(scope.result.ok_or(Unsupported)?);
    }
    let mut guards = Vec::new();
    let mut failures = Vec::new();
    let mut cases = BTreeSet::new();
    for Block(outcome, source, clauses) in blocks {
        if value != matches!(outcome, Success) || clauses.iter().any(|c| matches!(c, Owner(..))) {
            return Err(Unsupported);
        }
        let condition = scope.expression(&symbols, source, Sort::Bool)?;
        if blocks.len() > 1 && matches!(condition, Term::Bool(true)) {
            return Err(Unsupported);
        }
        let guard = domain.term(&condition)?;
        if !cases.insert(guard.clone()) {
            return Err(Invalid);
        }
        let mut claims = vec![format!("(not (or false {}))", guards.join(" "))];
        // A free byte index witnesses any gap, even inside a disjoint union.
        // Keep each parameter separate. A write on another loan cannot help.
        let mut sets = BTreeMap::<String, (Vec<String>, Vec<String>)>::new();
        for (access, name, lo, hi) in scope.checked_clauses(&symbols, clauses)?.regions {
            let len = domain.lengths.get(&name).ok_or(Unsupported)?;
            let (lo, hi) = (domain.term(&lo)?, domain.term(&hi)?);
            claims.push(format!("(<= 0 {lo} {hi} {len})"));
            let member = format!("(and (<= {lo} witness) (< witness {hi}))");
            match access {
                Reads => (),
                Writes => sets.entry(name).or_default().0.push(member),
                Initializes => sets.entry(name).or_default().1.push(member),
            }
        }
        for (writes, init) in sets.into_values() {
            claims.push(format!(
                "(=> (or false {}) (or false {}))",
                init.join(" "),
                writes.join(" ")
            ));
        }
        failures.push(failed_requirements(vec![guard.clone()], &claims).map_err(|_| Unsupported)?);
        guards.push(guard);
    }
    failures
        .push(failed_requirements(vec![], &[format!("(or {})", guards.join(" "))]).map_err(|_| Unsupported)?);
    Ok(format!("(or {})", failures.join(" ")))
}

use crate::z3_solver::{Outcome as Answer, Solver};
use std::time::{Duration, Instant};

fn counterexample(solver: &mut Solver, sig: &FunctionSignature, blocks: &[Block]) -> bool {
    let q = query(sig, blocks).unwrap();
    match solver
        .check_record_result(&q, &[], Instant::now() + Duration::from_secs(5))
        .unwrap()
    {
        Answer::Sat(_) => true,
        Answer::Unsat(_) => false,
        Answer::Unknown(reason) => panic!("unresolved interval query: {reason}"),
    }
}

#[test]
fn guarded_subinterval_and_empty_sets() {
    let (typed, _) = append_declaration();
    let sig = FunctionSignature { typed };
    let mut solver = Solver::spawn().unwrap();
    let room = "prefix < len(dst)";
    let full = "prefix >= len(dst)";
    let valid = [
        Region(Writes, "dst", "0", "len(dst)"),
        Region(Initializes, "dst", "prefix", "prefix+1"),
    ];
    let blocks = [Block(Success, room, &valid), Block(Success, full, &[])];
    assert_eq!(
        inspect_signature(&sig, &[], &blocks).unwrap_err().code,
        "UnsupportedProfile"
    );
    assert!(!counterexample(&mut solver, &sig, &blocks));
    let mut fails = |guard: &str, other: &str, effects: &[Clause]| {
        counterexample(
            &mut solver,
            &sig,
            &[Block(Success, guard, effects), Block(Success, other, &[])],
        )
    };
    // ADR-091's original interval and a strict one-byte omission.
    assert!(!fails(
        room,
        full,
        &[Region(Writes, "dst", "prefix", "prefix+1"), valid[1]]
    ));
    assert!(fails(
        room,
        full,
        &[Region(Writes, "dst", "0", "prefix"), valid[1]]
    ));
    assert!(fails("prefix <= len(dst)", "prefix > len(dst)", &valid)); // one past end
    assert!(fails(room, "prefix+1 >= len(dst)", &valid)); // overlapping guards
    assert!(fails(room, "prefix > len(dst)", &valid)); // missing equality
    assert!(!fails(
        room,
        full,
        &[Region(Initializes, "dst", "prefix", "prefix")]
    ));
    assert!(fails(
        room,
        full,
        &[Region(Initializes, "dst", "len(dst)+1", "len(dst)+1")]
    ));
    assert!(fails(room, full, &[Region(Writes, "dst", "prefix+1", "prefix")]));
    assert!(fails(room, full, &[Region(Reads, "dst", "prefix", "prefix+2")]));
}

#[test]
fn typed_union_across_renamed_positions() {
    let sig = llmlang_spg::parse_function_signature(
        &manifest(),
        r#"(n: USize, other: "&mut [U8]", data: "&mut [U8]", flag: Bool) -> USize"#,
    )
    .unwrap();
    let mut solver = Solver::spawn().unwrap();
    let mut fails = |start: &str, base: &str| {
        let clauses = [
            Region(Writes, "data", "0", "n"),
            Region(Writes, base, start, "result"),
            Region(Initializes, "data", "0", "result"),
        ];
        counterexample(
            &mut solver,
            &sig,
            &[
                Block(
                    Success,
                    "flag and n < result and result <= len(data) and result <= len(other)",
                    &clauses,
                ),
                Block(
                    Success,
                    "not flag or n >= result or result > len(data) or result > len(other)",
                    &[],
                ),
            ],
        )
    };
    assert!(!fails("n", "data"));
    assert!(fails("n+1", "data")); // one-byte hole, both writes in bounds
    assert!(fails("n", "other")); // second half is on another binding
}

#[test]
fn missing_context_never_yields_an_interval_query() {
    let (typed, _) = append_declaration();
    let sig = FunctionSignature { typed };
    assert_eq!(
        query(&sig, &[Block(Success, "True", &[Owner(Consume, &["byte"])])]),
        Err(Unsupported)
    );
    assert_eq!(
        query(
            &sig,
            &[Block(Success, "False", &[Region(Writes, "unknown", "0", "0")])]
        ),
        Err(Invalid)
    );
    assert_eq!(
        query(&sig, &[Block(Success, "quotient(prefix,2) == 0", &[])]),
        Err(Unsupported)
    );
    let (typed, _, _) = crate::sequence_proof::outcome_trace::stdlib_byte("stdlib.first_byte");
    let sig = FunctionSignature { typed };
    assert_eq!(
        query(
            &sig,
            &[Block(
                Success,
                "True",
                &[Region(Reads, "bytes", "0", "len(bytes)")]
            )]
        ),
        Err(Unsupported)
    );
}
