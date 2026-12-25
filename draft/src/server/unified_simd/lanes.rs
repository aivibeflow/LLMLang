//! Closed ADR-049 lane semantics. The caller replays the canonical tree
//! before generating any VC. No asm or feature-dispatch nodes are modeled.
use super::*;
use llmlang_spg::canonical_ast::{Expression as E, ScalarBody, Statement as S};
use serde_json::json;

fn form(body: &ScalarBody) -> Option<(&'static str, u64)> {
    if let Some((_, n)) = body.unit_simd_store() {
        return Some(("store", n));
    }
    let (_, n) = body.result.simd_vector()?;
    let S::Return { value } = body.statements.last()? else {
        return None;
    };
    let operation = match value {
        E::SimdLoad { operand, .. }
            if matches!(operand.as_ref(), E::Binding { id: 0 }) && body.statements.len() == 1 =>
        {
            "load"
        }
        E::VectorFromArray { operand } if matches!(operand.as_ref(), E::ArrayLiteral { .. }) => {
            match (body.statements.len(), body.parameters.len()) {
                (1, 1) => "splat",
                (2, 2) => "shuffle",
                (3, 3) => "shufps",
                _ => return None,
            }
        }
        _ => return None,
    };
    Some((operation, n))
}

pub(crate) fn covers(predicate: &str) -> bool {
    matches!(
        predicate.split_once('(').map(|(name, _)| name),
        Some(
            "simd_store_lanes"
                | "simd_load_lanes"
                | "simd_splat_lanes"
                | "simd_shuffle_lanes"
                | "simd_shufps_lanes"
        )
    )
}

fn predicate(typed: &Value, body: &ScalarBody) -> Option<String> {
    let (op, _) = form(body)?;
    let args = typed["parameters"]
        .as_array()?
        .iter()
        .map(|p| p["name"].as_str())
        .collect::<Option<Vec<_>>>()?;
    Some(format!("simd_{op}_lanes({})", args.join(", ")))
}

pub(crate) fn matches_contract(
    package: &Package,
    typed: &Value,
    body: &ScalarBody,
    provided: &str,
) -> Result<bool> {
    let Some(text) = predicate(typed, body) else {
        return Ok(false);
    };
    let id = changes::rule_identity(&json!({"kind":"ensures","predicate":text}))?;
    Ok(changes::contract_identity(
        &package.manifest,
        "function",
        &Value::Null,
        std::iter::once(&id),
    )? == provided)
}

fn extract(v: &str, i: u64, w: u64) -> String {
    format!("((_ extract {} {}) {v})", (i + 1) * w - 1, i * w)
}
fn concat(parts: impl DoubleEndedIterator<Item = String>) -> String {
    parts
        .rev()
        .reduce(|a, b| format!("(concat {a} {b})"))
        .unwrap()
}

fn block(store: bool, n: u64) -> String {
    let mut query = String::from(
        "(declare-const before (Array Int (_ BitVec 8)))
    (declare-const base Int) (declare-const probe Int)
    (declare-const input (_ BitVec 128))\n",
    );
    let mut state = "before".to_string();
    let mut footprint = vec![];
    let mut properties = vec![];
    let mut lanes = vec![];
    let size = 16 / n;
    for i in 0..n {
        let mut bytes = vec![];
        let lane = extract("input", i, size * 8);
        for j in 0..size {
            let k = i * size + j;
            let addr = format!("(+ base {k})");
            footprint.push(format!("(= probe {addr})"));
            if store {
                state = format!("(store {state} {addr} {})", extract(&lane, j, 8));
            } else {
                bytes.push(format!("(select before {addr})"));
            }
        }
        if !store {
            lanes.push(concat(bytes.into_iter()));
        }
    }
    let range = "(and (<= base probe) (< probe (+ base 16)))";
    properties.push(format!("(= (or {}) {range})", footprint.join(" ")));
    query += &format!("(define-fun after () (Array Int (_ BitVec 8)) {state})\n");
    properties.push(format!(
        "(=> {} (= (select after probe) (select before probe)))",
        if store {
            format!("(not {range})")
        } else {
            "true".into()
        }
    ));
    if store {
        for i in 0..16 {
            properties.push(format!(
                "(= (select after (+ base {i})) {})",
                extract("input", i, 8)
            ));
        }
    } else {
        let result = concat(lanes.into_iter());
        let expected = concat((0..16).map(|i| format!("(select before (+ base {i}))")));
        properties.push(format!("(= {result} {expected})"));
    }
    query + &format!("(assert (not (and {})))", properties.join(" "))
}

fn selector(index: &E, control: u32) -> Option<String> {
    match index {
        E::Binding { id } if *id == control => Some("control".into()),
        E::IntegerConversion { operand, .. } => selector(operand, control),
        E::WordShift {
            left_shift: false,
            operand,
            count,
        } => Some(format!(
            "(bvlshr {} (_ bv{count} 8))",
            selector(operand, control)?
        )),
        E::BitwiseAnd { left, right } => Some(format!(
            "(bvand {} {})",
            selector(left, control)?,
            selector(right, control)?
        )),
        E::Integer { value, .. } => Some(format!("(_ bv{value} 8)")),
        _ => None,
    }
}
fn register(body: &ScalarBody, op: &str, n: u64) -> Option<String> {
    let S::Return {
        value: E::VectorFromArray { operand },
    } = body.statements.last()?
    else {
        return None;
    };
    let E::ArrayLiteral { elements, .. } = operand.as_ref() else {
        return None;
    };
    if op == "splat" {
        if !elements.iter().all(|e| matches!(e, E::Binding { id: 0 })) {
            return None;
        }
        let packed = concat(elements.iter().map(|_| "scalar".into()));
        return Some(format!("(declare-const scalar (_ BitVec {})) (assert (distinct {packed} ((_ repeat {n}) scalar)))",128/n));
    }
    let mut props = vec![];
    let control = body.parameters.len() as u32 - 1;
    for (i, e) in elements.iter().enumerate() {
        let E::Index { base, index } = e else {
            return None;
        };
        let E::Binding { id: slot } = base.as_ref() else {
            return None;
        };
        let S::Let {
            initializer: E::VectorToArray { operand },
            ..
        } = body
            .statements
            .iter()
            .find(|s| matches!(s,S::Let{id,..} if id==slot))?
        else {
            return None;
        };
        let E::Binding { id: input } = operand.as_ref() else {
            return None;
        };
        let idx = selector(index, control)?;
        props.push(format!("(bvult {idx} #x04)"));
        let actual = format!(
            "((_ extract 31 0) (bvlshr x{input} (bvmul ((_ zero_extend 120) {idx}) (_ bv32 128))))"
        );
        let expected = if op == "shufps" && i >= 2 { "x1" } else { "x0" };
        for j in 0..4 {
            props.push(format!(
                "(=> (= {} (_ bv{j} 2)) (= {actual} {}))",
                extract("control", i as u64, 2),
                extract(expected, j, 32)
            ));
        }
    }
    Some(format!("(declare-const x0 (_ BitVec 128)) (declare-const x1 (_ BitVec 128)) (declare-const control (_ BitVec 8)) (assert (not (and {})))",props.join(" ")))
}

pub(crate) fn query(
    package: &Package,
    row: &Value,
    typed: &Value,
    rule: &Value,
) -> Result<Option<String>> {
    if source(row).is_some() {
        check(package, row)?;
    } else if crate::unit_simd_store::checked_row(package, row)?.is_none() {
        return Ok(None);
    }
    let body = crate::unified_source::decode_row(package, row)?.body;
    let Some((op, n)) = form(&body) else {
        return Ok(None);
    };
    if rule["kind"] != "ensures" || predicate(typed, &body).as_deref() != rule["predicate"].as_str()
    {
        return Ok(None);
    }
    Ok(match op {
        "load" | "store" => Some(block(op == "store", n)),
        _ => register(&body, op, n),
    })
}

#[test]
fn corrupt_block_effects_have_counterexamples() -> Result<()> {
    use crate::z3_solver::{Outcome, Solver};
    use std::time::{Duration, Instant};
    let mut solver = Solver::spawn()?;
    let store = block(true, 4);
    let load = block(false, 4);
    for (original, from, to) in [
        (
            &store,
            "(store before (+ base 0)",
            "(store before (+ base 16)",
        ),
        (&store, "extract 31 0", "extract 63 32"),
        (
            &load,
            "(select before (+ base 15))",
            "(select before (+ base 14))",
        ),
        (&load, "(= probe (+ base 0))", "(= probe (+ base 16))"),
    ] {
        let corrupt = original.replacen(from, to, 1);
        assert_ne!(original, &corrupt);
        assert!(matches!(
            solver.check(
                &corrupt,
                &[],
                false,
                Instant::now() + Duration::from_secs(5)
            )?,
            Outcome::Sat(_)
        ));
    }
    Ok(())
}
