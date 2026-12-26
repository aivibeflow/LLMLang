//! Diagnostic obligations for a closed signed-index fragment. Never grants admission.
use super::{native, Package};
use serde_json::{json, Value};
use syn::{BinOp, Expr};

enum Term {
    Request,
    Length,
    Constant(i64),
    Binary(bool, Box<Term>, Box<Term>),
}

impl Term {
    fn lower(expr: &Expr) -> Option<Self> {
        match expr {
            Expr::Paren(e) if e.attrs.is_empty() => Self::lower(&e.expr),
            Expr::Path(_) if super::sequence_proof::path_is(expr, "i") => Some(Self::Request),
            Expr::Cast(c) if c.attrs.is_empty()
                && super::sequence_proof::path_is(&c.expr, "length")
                && matches!(&*c.ty, syn::Type::Path(t) if t.qself.is_none() && t.path.is_ident("I64")) =>
                Some(Self::Length),
            Expr::Lit(e) if e.attrs.is_empty() => {
                let syn::Lit::Int(lit) = &e.lit else { return None };
                if !lit.suffix().is_empty() { return None; }
                Some(Self::Constant(lit.base10_parse().ok()?))
            }
            Expr::Binary(e) if e.attrs.is_empty() => {
                let add = match e.op {
                    BinOp::Add(_) => true,
                    BinOp::Sub(_) => false,
                    _ => return None,
                };
                Some(Self::Binary(add, Box::new(Self::lower(&e.left)?),
                    Box::new(Self::lower(&e.right)?)))
            }
            _ => None,
        }
    }

    fn eval(&self, len: i64, request: i64) -> Option<i64> {
        match self {
            Self::Request => Some(request),
            Self::Length => Some(len),
            Self::Constant(value) => Some(*value),
            Self::Binary(add, left, right) => {
                let a = left.eval(len, request)?;
                let b = right.eval(len, request)?;
                if *add { a.checked_add(b) } else { a.checked_sub(b) }
            }
        }
    }
}

// Match all control flow, names, casts, and the load/return site. Only the
// bound and the pure signed expression are variable. Reject partial matches.
fn recognize(source: &str, cap: i64) -> Option<(&str, Term)> {
    let prefix = format!("{{\n    let length = slice::len(bytes);\n    if length > {cap}usize || i < 0 || i >= (length as I64) {{ return -1; }}\n    let index = ");
    let suffix = ";\n    if index < 0 || index >= (length as I64) { return -2; }\n    let value = bytes[index as Usize];\n    return 256 * index + (value as I64);\n}";
    let expr = source.strip_prefix(&prefix)?.strip_suffix(suffix)?;
    if expr.len() > 128 || !expr.bytes().all(|b| b.is_ascii_alphanumeric() || b" ()+-".contains(&b)) {
        return None;
    }
    Some((expr, Term::lower(&syn::parse_str(expr).ok()?)?))
}

pub(super) fn check(
    package: &Package, hash: &str, role: &Value, rules: &[&Value], catalog: Option<&native::Catalog>,
) -> Option<Value> {
    let row = &package.tables["functions"][hash];
    if role["kind"] != "body_conformance" || role["contract_hash"] != row["provided_contract_hash"]
        || package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
        || llmlang_spg::is_c_import(row) || rules.len() != 3
        || !native::slice_len_is_intrinsic(&package.manifest.language_version, catalog?)
    {
        return None;
    }
    let sig = package.function_signature(row).ok()?.typed;
    let [slice, request] = sig["parameters"].as_array()?.as_slice() else { return None };
    if slice["type"] != "ByteSlice" || slice["name"] != "bytes"
        || request["type"] != "I64" || request["name"] != "i" || sig["result"] != "I64"
        || ["safety", "callable_kind", "type_parameters"].iter().any(|k| sig.get(*k).is_some())
    {
        return None;
    }
    let rule = |kind: &str, expr: &str| {
        rules.iter().find(|r| r["kind"] == kind && r["predicate"] == expr
            && r["check_boundary"].is_null())?["rule_hash"].as_str()
    };
    let cap = (1..=8).find(|n| rule("requires", &format!("slice::len(bytes) <= {n}usize")).is_some())?;
    let length_rule = rule("requires", &format!("slice::len(bytes) <= {cap}usize"))?;
    let request_rule = rule("requires", "0 <= i and i < (slice::len(bytes) as I64)")?;
    let result_rule = rule("ensures", "result == 256 * i + (bytes[i] as I64)")?;
    let (expression, term) = recognize(row["canonical_body"].as_str()?, cap)?;
    let mut cases = Vec::new();
    for len in 1..=cap {
        for i in 0..len {
            // Check the computed signed index *before* the second guard.
            let index = term.eval(len, i)?;
            let bounds = (0..len).contains(&index);
            // Both packed results are in disjoint 256-wide intervals if slots
            // differ. A redirected -2 cannot encode any admitted request.
            let selected = bounds.then_some(index);
            let correct = selected == Some(i);
            cases.push(json!({
                "length":len, "requested":i, "computed":index, "bounds":bounds,
                "loaded_slot":selected, "result_base":if bounds {256 * index} else {-2},
                "requested_base":256 * i, "selection":correct,
            }));
        }
    }
    Some(json!({
        "model":"bounded-signed-byte-index/v1", "admitting":false,
        "implementation_hash":hash, "contract_hash":role["contract_hash"],
        "rules":[length_rule,request_rule,result_rule], "cap":cap, "expression":expression,
        "bounds":{"id":"computed_in_range","stage":"before_redirect",
                  "holds":cases.iter().all(|r| r["bounds"] == true)},
        "selection":{"id":"requested_byte_and_packed_result","requires":["computed_in_range"],
                     "holds":cases.iter().all(|r| r["selection"] == true)},
        "cases":cases,
    }))
}
