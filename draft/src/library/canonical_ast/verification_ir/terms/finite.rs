//! Lower finite integer guards to typed verification terms. A point is
//! admitted only when every declared input has exactly one equality to an
//! in-range integer literal. No calls or arithmetic enter this fragment.
use super::{Sort, Term};
use syn::{BinOp, Expr};

fn operand(expr: &Expr) -> Option<Term> {
    match expr {
        Expr::Path(path) if path.attrs.is_empty() && path.qself.is_none() => {
            Some(Term::symbol(&path.path.get_ident()?.to_string(), Sort::Int))
        }
        Expr::Lit(literal) if literal.attrs.is_empty() => {
            let syn::Lit::Int(value) = &literal.lit else {
                return None;
            };
            let number = value.base10_parse::<u64>().ok()?;
            (value.suffix() == "i64" && i64::try_from(number).is_ok())
                .then(|| Term::integer(number))
        }
        _ => None,
    }
}

fn predicate(expr: &Expr, remaining: usize) -> Option<Term> {
    let next = remaining.checked_sub(1)?;
    let Expr::Binary(test) = expr else {
        return None;
    };
    if !test.attrs.is_empty() {
        return None;
    }
    let (op, lhs, rhs) = match test.op {
        BinOp::And(_) => (
            "and",
            predicate(&test.left, next)?,
            predicate(&test.right, next)?,
        ),
        BinOp::Eq(_) => ("eq", operand(&test.left)?, operand(&test.right)?),
        _ => return None,
    };
    Some(Term::apply(op, Sort::Bool, vec![lhs, rhs]))
}

fn bind<const N: usize>(
    term: &Term,
    parameters: &[(&str, u64); N],
    slots: &mut [Option<u64>; N],
) -> Option<()> {
    let [left, right] = term.args.as_slice() else {
        return None;
    };
    if term.op == "and" {
        bind(left, parameters, slots)?;
        return bind(right, parameters, slots);
    }
    let (parameter, literal) = match (left.op.as_str(), right.op.as_str()) {
        ("symbol", "int") => (left, right),
        ("int", "symbol") => (right, left),
        _ => return None,
    };
    let name = parameter.atom.as_str()?;
    let slot = parameters.iter().position(|(key, _)| *key == name)?;
    let value = literal.atom.as_u64()?;
    (term.op == "eq" && value <= parameters[slot].1 && slots[slot].replace(value).is_none())
        .then_some(())
}

/// Resolve the unique integer valuation satisfying this conjunction.
pub fn point<const N: usize>(expr: &Expr, parameters: [(&str, u64); N]) -> Option<[u64; N]> {
    let declarations: std::collections::BTreeMap<_, _> = parameters
        .iter()
        .map(|(name, _)| (*name, Sort::Int))
        .collect();
    if declarations.len() != N {
        return None;
    }
    let mut slots = [None; N];
    // Every conjunction tree over N single-use slots has depth at most N.
    let guard = predicate(expr, N.min(64))?;
    guard.validate_symbols(&declarations).ok()?;
    bind(&guard, &parameters, &mut slots)?;
    slots
        .into_iter()
        .collect::<Option<Vec<_>>>()?
        .try_into()
        .ok()
}

#[test]
fn integer_points_follow_typed_declarations() {
    let domain = [("row", 4), ("column", 7), ("layer", 0)];
    let valid = syn::parse_quote!(7i64 == column && layer == 0i64 && row == 3i64);
    assert_eq!(point(&valid, domain), Some([3, 7, 0]));
    for invalid in [
        syn::parse_quote!(row == 1i64 && column == 1i64),
        syn::parse_quote!(row == 1i64 && column == 1i64 && layer == row),
        syn::parse_quote!(row == 1i64 && column == 1i64 && layer == 1i64),
        syn::parse_quote!(row == 1i64 || column == 1i64 && layer == 0i64),
    ] {
        assert_eq!(point(&invalid, domain), None);
    }
}
