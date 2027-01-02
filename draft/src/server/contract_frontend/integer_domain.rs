//! Exact rectangular domains and result projections for scalar I64 contracts.
//! Every conjunct must contribute a comparison of a parameter with a constant.
//! A partial approximation cannot establish the domain of a finite proof.
use super::{clauses, reserved_parameter, Bindings, Kind, Origin, Sort, Term};
use serde_json::{json, Value};

fn restrict(term: &Term, ranges: &mut [(i64, i64)]) -> Option<u32> {
    let Term::Apply(op, Sort::Bool, args, _) = term else {
        return None;
    };
    if *op == "and" {
        let mut first = u32::MAX;
        for arg in args {
            first = first.min(restrict(arg, ranges)?);
        }
        return (first != u32::MAX).then_some(first);
    }
    let (slot, literal, reverse) = match args.as_slice() {
        [Term::Variable(_, Sort::Int, Origin::Parameter(i)), Term::Int(n)] => (*i, n, false),
        [Term::Int(n), Term::Variable(_, Sort::Int, Origin::Parameter(i))] => (*i, n, true),
        _ => return None,
    };
    let n = literal.parse::<i64>().ok()?;
    let (lo, hi) = ranges.get_mut(slot as usize)?;
    match (*op, reverse) {
        ("<=", false) | (">=", true) => *hi = (*hi).min(n),
        (">=", false) | ("<=", true) => *lo = (*lo).max(n),
        ("<", false) | (">", true) => *hi = (*hi).min(n.checked_sub(1)?),
        (">", false) | ("<", true) => *lo = (*lo).max(n.checked_add(1)?),
        ("==", _) => {
            *lo = (*lo).max(n);
            *hi = (*hi).min(n);
        }
        _ => return None,
    }
    (*lo <= *hi).then_some(slot)
}

pub(crate) struct Projection<'a, const N: usize> {
    pub ranges: [(i64, i64); N],
    pub result_slot: u32,
    pub premises: Vec<&'a str>,
    pub conclusion: &'a str,
}

/// The caller checks the declared input and result types. Resolve names
/// against ordered slots and retain every exact rule pin for replay.
pub(crate) fn projection<'a, const N: usize>(
    names: [&str; N],
    rules: impl Iterator<Item = &'a Value>,
) -> Option<Projection<'a, N>> {
    let mut entry = Bindings::default();
    for name in names {
        if reserved_parameter(name) {
            return None;
        }
        entry.parameter(name, Kind::Scalar(Sort::Int)).ok()?;
    }
    let mut exit = entry.clone();
    exit.bind_result(Sort::Int);
    let mut ranges = [(i64::MIN, i64::MAX); N];
    let mut premises = Vec::new();
    let mut result = None;
    for rule in rules {
        if !rule["check_boundary"].is_null() {
            return None;
        }
        let pin = rule["rule_hash"].as_str()?;
        let kind = rule["kind"].as_str()?;
        let scope = if kind == "requires" { &entry } else { &exit };
        let terms = clauses(&json!([rule["predicate"].as_str()?]), scope, kind).ok()?;
        let [term] = terms.as_slice() else {
            return None;
        };
        match kind {
            "requires" => premises.push((restrict(term, &mut ranges)?, pin)),
            "ensures" if result.is_none() => {
                let Term::Apply("==", Sort::Bool, args, _) = term else {
                    return None;
                };
                let param = match args.as_slice() {
                    [Term::Variable(_, Sort::Int, Origin::Result), other]
                    | [other, Term::Variable(_, Sort::Int, Origin::Result)] => other,
                    _ => return None,
                };
                let Term::Variable(_, Sort::Int, Origin::Parameter(slot)) = param else {
                    return None;
                };
                result = Some((*slot, pin));
            }
            _ => return None,
        }
    }
    premises.sort_unstable();
    let (result_slot, conclusion) = result?;
    Some(Projection {
        ranges,
        result_slot,
        premises: premises.into_iter().map(|(_, pin)| pin).collect(),
        conclusion,
    })
}
