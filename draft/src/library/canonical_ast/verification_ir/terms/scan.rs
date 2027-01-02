//! Inspect a counted immutable byte scan before solver serialization.
//! The caller selects the first-match contract and resolves its providers.
//! This projection has no authority to establish those facts or issue a verdict.
use super::{Obligation, Sort::*, Term, VERSION};
use crate::canonical_ast::{byte_scan, AstEnvelope};
use crate::{function_signature_text, invalid, CallableKind, FunctionSignature, Result};
use serde_json::json;

/// Phase order is the order of disjuncts in the violation. The digest binds
/// the projection only. A live consumer must also bind its resolved evidence
/// scope, rule, role, dependencies and exact solver transport separately.
pub struct Projection {
    pub obligation: Obligation,
    pub phases: Vec<&'static str>,
    pub digest: String,
}

/// Supported fragment: two immutable inputs, one counted loop, direct
/// equality/inequality at the cursor, optional checked return offset and
/// checked literal stride. Unsupported shapes produce no partial projection.
pub fn project(
    ast: &AstEnvelope,
    signature: &FunctionSignature,
    target: (&str, &str),
) -> Result<Projection> {
    let fail = || invalid("unsupported typed byte scan");
    ast.validate()?;
    let body = &ast.body;
    let text = function_signature_text(&signature.typed)?;
    let params = signature.typed["parameters"].as_array().ok_or_else(fail)?;
    if target != ("x86_64", "linux")
        || signature.callable_kind() != CallableKind::Synchronous
        || params.len() != 2
        || params[0]["type"] != "ByteSlice"
        || params[1]["type"] != "U8"
        || signature.typed["result"] != "Option<USize>"
    {
        return Err(fail());
    }
    let facts = byte_scan::traversal(body)?;
    let (obligation, phases) = lower(facts.start, facts.equal, facts.offset, facts.stride)?;
    let digest = crate::semantic_identity::identity(
        VERSION,
        &json!([
            ast.encoding_version,
            body.body_hash()?,
            text,
            target,
            phases,
            obligation
        ]),
    )?;
    Ok(Projection {
        obligation,
        phases,
        digest,
    })
}

fn op(name: &str, args: &[&Term]) -> Term {
    Term::apply(name, Bool, args.iter().map(|t| (*t).clone()).collect())
}

fn add(a: &Term, b: &Term) -> Term {
    Term::apply("add", Int, vec![a.clone(), b.clone()])
}

fn select(a: &Term, i: &Term) -> Term {
    Term::apply(
        "select",
        a.sort.element().expect("declared array"),
        vec![a.clone(), i.clone()],
    )
}

#[derive(Default)]
struct Claims {
    phases: Vec<&'static str>,
    failures: Vec<Term>,
}

impl Claims {
    fn require(&mut self, phase: &'static str, guards: &[&Term], claim: Term) {
        let mut path = vec![Term {
            atom: true.into(),
            ..Term::apply("bool", Bool, vec![])
        }];
        path.extend(guards.iter().map(|g| (*g).clone()));
        path.push(op("not", &[&claim]));
        self.phases.push(phase);
        self.failures.push(Term::apply("and", Bool, path));
    }

    // Both operands are nonnegative by the head invariant and literal type.
    // A violated upper bound is a failed claim, never an assumption.
    fn offset(&mut self, guards: &[&Term], cursor: &Term, n: u64) -> Term {
        let value = Term::integer(n);
        let sum = add(cursor, &value);
        for t in [&value, &sum] {
            self.require("usize", guards, op("le", &[t, &Term::integer(u64::MAX)]));
        }
        sum
    }
}

fn lower(
    start: u64,
    equal: bool,
    offset: Option<u64>,
    stride: u64,
) -> Result<(Obligation, Vec<&'static str>)> {
    let slots = [
        ("len", Int),
        ("cursor", Int),
        ("calls", Int),
        ("bytes", Bytes),
        ("needle", BV8),
        ("yielded", Bools),
        ("indices", Ints),
    ];
    let [len, cursor, count, tape, needle, _, history] = slots.map(|(n, s)| Term::symbol(n, s));
    let zero = Term::integer(0);
    let one = Term::integer(1);
    let initial = Term::integer(start);
    let matches = |i: &Term| op("eq", &[&select(&tape, i), &needle]);
    let recorded = |a: &Term, i: &Term| op("eq", &[&select(a, i), i]);
    let prefix = |a: &Term, n: &Term| {
        let j = Term::apply("bound", Int, vec![]);
        let present = Term {
            atom: true.into(),
            ..Term::apply("bool", Bool, vec![])
        };
        op(
            "prefix",
            &[
                n,
                &op(
                    "and",
                    &[&present, &recorded(a, &j), &op("not", &[&matches(&j)])],
                ),
            ],
        )
    };
    let invariant = |i: &Term, k: &Term, a: &Term| {
        op(
            "and",
            &[
                &op("le", &[&zero, i]),
                &op("le", &[i, &len]),
                &op("eq", &[k, i]),
                &prefix(a, k),
            ],
        )
    };
    let mut claims = Claims::default();
    claims.require(
        "usize",
        &[],
        op("le", &[&initial, &Term::integer(u64::MAX)]),
    );
    claims.require("init", &[], invariant(&initial, &zero, &history));
    let head = invariant(&cursor, &count, &history);
    let active = op("lt", &[&cursor, &len]);
    claims.require(
        "read",
        &[&head, &active],
        op("and", &[&op("le", &[&zero, &cursor]), &active]),
    );
    let updated = Term::apply(
        "store",
        Ints,
        vec![history.clone(), count.clone(), cursor.clone()],
    );
    let after = add(&count, &one);
    let test = if equal {
        matches(&cursor)
    } else {
        op("not", &[&matches(&cursor)])
    };
    let hit = [&head, &active, &test];
    let pos = offset
        .map(|n| claims.offset(&hit, &cursor, n))
        .unwrap_or_else(|| cursor.clone());
    claims.require(
        "return",
        &hit,
        op(
            "and",
            &[
                &op("le", &[&zero, &pos]),
                &op("lt", &[&pos, &len]),
                &op("eq", &[&after, &add(&pos, &one)]),
                &recorded(&updated, &pos),
                &matches(&pos),
                &prefix(&updated, &pos),
            ],
        ),
    );
    let miss = [&head, &active, &op("not", &[&test])];
    let next = claims.offset(&miss, &cursor, stride);
    claims.require("preserve", &miss, invariant(&next, &after, &updated));
    claims.require("progress", &miss, op("gt", &[&next, &cursor]));
    claims.require(
        "exit",
        &[&head, &op("not", &[&active])],
        op(
            "and",
            &[&op("eq", &[&count, &len]), &prefix(&history, &len)],
        ),
    );
    let domain = op(
        "and",
        &[
            &op("le", &[&zero, &len]),
            &op("le", &[&len, &Term::integer(u64::MAX)]),
        ],
    );
    let declarations = slots
        .into_iter()
        .map(|(name, sort)| (name.into(), sort))
        .collect();
    let q = Obligation::new(
        declarations,
        vec![domain],
        Term::apply("or", Bool, claims.failures),
    )?;
    Ok((q, claims.phases))
}
