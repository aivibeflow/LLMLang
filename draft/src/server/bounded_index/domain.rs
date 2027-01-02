//! Derive the assumptions of the conditional lookup VC from typed comparisons.
//! No disjunction, implicit signed length cast or unchecked arithmetic is an
//! admissible way to establish a finite domain.
use super::{MAX_LENGTH, MAX_SOURCE_BYTES};
use crate::sequence_proof::path_is;
use serde_json::Value;
use syn::{BinOp, Expr, Lit, Type};

fn ungroup(mut e: &Expr) -> Option<&Expr> {
    while let Expr::Paren(p) = e {
        if !p.attrs.is_empty() {
            return None;
        }
        e = &p.expr;
    }
    Some(e)
}

// Bound nesting before invoking the recursive syntax parser, including
// on malformed diagnostic inputs that never reach certificate replay.
pub(crate) fn parse(text: &str) -> Option<Expr> {
    if text.len() > MAX_SOURCE_BYTES
        || !text.is_ascii()
        || text.contains('&')
        || text.bytes().filter(|c| *c == b'(').count() > 48
        || text.bytes().any(|c| {
            !c.is_ascii_alphanumeric() && !c.is_ascii_whitespace() && !b"_():<>=".contains(&c)
        })
    {
        return None;
    }
    let source = text
        .split_ascii_whitespace()
        .map(|word| if word == "and" { "&&" } else { word })
        .collect::<Vec<_>>()
        .join(" ");
    syn::parse_str(&source).ok()
}

pub(crate) fn length_limit(e: &Expr, slice: &str) -> Option<u64> {
    let (lo, hi, strict) = comparison(e)?;
    crate::sequence_proof::slice_length_operation(lo, slice).ok()?;
    let Expr::Lit(l) = hi else { return None };
    let Lit::Int(n) = &l.lit else { return None };
    if !l.attrs.is_empty() || n.suffix() != "usize" {
        return None;
    }
    n.base10_parse::<u64>().ok()?.checked_sub(u64::from(strict))
}

fn comparison(e: &Expr) -> Option<(&Expr, &Expr, bool)> {
    let Expr::Binary(b) = ungroup(e)? else {
        return None;
    };
    if !b.attrs.is_empty() {
        return None;
    }
    let (a, b_rhs) = (ungroup(&b.left)?, ungroup(&b.right)?);
    match b.op {
        BinOp::Le(_) => Some((a, b_rhs, false)),
        BinOp::Lt(_) => Some((a, b_rhs, true)),
        BinOp::Ge(_) => Some((b_rhs, a, false)),
        BinOp::Gt(_) => Some((b_rhs, a, true)),
        _ => None,
    }
}

#[derive(Default)]
struct Bounds {
    cap: Option<u64>,
    nonnegative: bool,
    below: bool,
}

impl Bounds {
    fn require(&mut self, expr: &Expr, slice: &str, index: &str) -> Option<bool> {
        let expr = ungroup(expr)?;
        let Expr::Binary(b) = expr else { return None };
        if !b.attrs.is_empty() {
            return None;
        }
        if matches!(b.op, BinOp::And(_)) {
            let left = self.require(&b.left, slice, index)?;
            let right = self.require(&b.right, slice, index)?;
            return Some(left || right);
        }
        if let Some(cap) = length_limit(expr, slice) {
            self.cap = Some(self.cap.map_or(cap, |old| old.min(cap)));
            return Some(true);
        }
        let (lo, hi, strict) = comparison(expr)?;
        if strict && path_is(lo, index) {
            let Expr::Cast(c) = hi else { return None };
            if !c.attrs.is_empty()
                || !matches!(&*c.ty,Type::Path(t) if t.qself.is_none() && t.path.is_ident("I64"))
            {
                return None;
            }
            crate::sequence_proof::slice_length_operation(ungroup(&c.expr)?, slice).ok()?;
            self.below = true;
        } else if !strict && path_is(hi, index) {
            let Expr::Lit(l) = lo else { return None };
            if !l.attrs.is_empty()
                || !matches!(&l.lit,Lit::Int(n) if n.suffix().is_empty() && n.base10_parse::<u64>().ok()==Some(0))
            {
                return None;
            }
            self.nonnegative = true;
        } else {
            return None;
        }
        Some(false)
    }
}

pub(super) fn derive<'a>(
    rules: &[&'a Value],
    slice: &str,
    index: &str,
) -> Option<(u64, Vec<&'a str>, &'a str)> {
    let mut bounds = Bounds::default();
    let mut pins = Vec::new();
    let mut ensures = None;
    let mut budget = MAX_SOURCE_BYTES;
    for rule in rules {
        if !rule["check_boundary"].is_null() {
            return None;
        }
        let text = rule["predicate"].as_str()?;
        let pin = rule["rule_hash"].as_str()?;
        match rule["kind"].as_str()? {
            "requires" => {
                budget = budget.checked_sub(text.len())?;
                let expr = parse(text)?;
                pins.push((!bounds.require(&expr, slice, index)?, pin));
            }
            "ensures" if ensures.is_none() => ensures = Some((pin, text)),
            _ => return None,
        }
    }
    let cap = bounds.cap?;
    if !bounds.nonnegative || !bounds.below || !(1..=MAX_LENGTH).contains(&cap) {
        return None;
    }
    let (result, predicate) = ensures?;
    // Keep the traditional length-first order for existing diagnostic rows.
    pins.sort_unstable();
    let mut pins: Vec<_> = pins.into_iter().map(|(_, pin)| pin).collect();
    pins.push(result);
    Some((cap, pins, predicate))
}
