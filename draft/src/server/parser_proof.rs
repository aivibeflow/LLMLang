//! Local implementation lemmas for the exact closed bootstrap parser forms.
//! No rule here is an exportable contract or a new source language form.
use super::{
    changes, hash, obligations::ResolvedCall, token_guard, unified_source, validation, Package,
    Result,
};
use llmlang_spg::{
    canonical_ast::empty_length_contract as EMPTY, named_function_text,
    semantic_identity::SemanticFunction,
};
use serde_json::{json, Value};
use std::collections::BTreeSet;

const SCOPE: &str =
    "valid typed slices with input length < USize::MAX (representable rejection sentinel)";
const BASE: &str = r#"
(define-fun max-size () Int 18446744073709551615)
(declare-const n Int)
(assert (and (<= 0 n) (< n max-size)))
(define-fun fail () Int (+ n 1))
"#;

fn invalid() -> super::ServerError {
    validation("bootstrap parser proof needs the exact checked source and local providers")
}

fn scale(shift: &Value) -> Result<u64> {
    let bits = u32::try_from(shift["count"].as_u64().ok_or_else(invalid)?).map_err(validation)?;
    1u64.checked_shl(bits).ok_or_else(invalid)
}

// The named form check below fixes the start binding, checked additions,
// base slice and widening. Translate the actual header expression.
#[cfg(any(test, any()))]
pub(super) fn field_conditions(s: &Value) -> Result<String> {
    Ok(format!("{BASE}{}", include_str!("parser_proof/field_end.smt2")
        .replace("@decoded@", &header(&s[2]["initializer"])?)))
}

pub(super) fn header(v: &Value) -> Result<String> {
    match v["kind"].as_str() {
        Some("checked_arithmetic") if v["operator"] == "add" => Ok(format!(
            "(+ {} {})",
            header(&v["left"])?,
            header(&v["right"])?
        )),
        Some("word_shift") if v["left_shift"] == true => {
            Ok(format!("(* {} {})", header(&v["operand"])?, scale(v)?))
        }
        Some("integer_conversion") => {
            let index = &v["operand"]["index"];
            let name = match (index["id"].as_u64(), index["right"]["value"].as_str()) {
                (Some(1), None) => "a",
                (None, Some("1")) => "b",
                (None, Some("2")) => "c",
                (None, Some("3")) => "d",
                _ => return Err(invalid()),
            };
            Ok(name.into())
        }
        _ => Err(invalid()),
    }
}

fn ranges(node: &Value, var: &str) -> Result<String> {
    let mut expr = String::from("(or");
    for r in node["arms"][0]["pattern"]["ranges"]
        .as_array()
        .ok_or_else(invalid)?
    {
        let lo = r["start"].as_u64().ok_or_else(invalid)?;
        let hi = r["end"].as_u64().ok_or_else(invalid)?;
        expr.push_str(&format!(" (<= {lo} {var} {hi})"));
    }
    Ok(expr + ")")
}

fn opcode(v: &Value) -> Result<String> {
    if v["kind"] == "return" && v["value"]["value"] == "0" {
        return Ok("0".into());
    }
    let byte = v["condition"]["left"]["arguments"][2]["bytes"][0]
        .as_u64()
        .ok_or_else(invalid)?;
    let result = v["then_branch"][0]["value"]["value"]
        .as_str()
        .ok_or_else(invalid)?
        .parse::<u8>()
        .map_err(validation)?;
    Ok(format!(
        "(ite (= next {byte}) {result} {})",
        opcode(&v["else_branch"][0])?
    ))
}

// Reconstruct the source through the same closed recognizers as authoring.
// These compare the full typed bodies including all branches and writes.
// SMT treats exact slice equality and token matches as observations. No
// solver assumption about an unverified callee can survive result assembly.
pub(super) fn job(package: &Package, pin: &str, row: &Value) -> Result<Option<Value>> {
    let (arch, os) = llmlang_spg::target_scope(row).map_err(validation)?;
    let member = llmlang_spg::source_member(arch, os);
    // A portable parser has the same checked grammar and slice input as
    // its source counterpart. Leave unrelated programs to their own rules.
    if !member
        && ((arch, os) != ("", "")
            || row["provided_contract_hash"] != EMPTY()
            || row["canonical_body"]["body"]["parameters"][0] != "Sequence<U8>"
            || row["named_text"].is_null()
            || !unified_source::is_unified_row(package, row))
    {
        return Ok(None);
    }
    let signature = package.function_signature(row).map_err(validation)?;
    let typed = &signature.typed;
    let field = super::guarded_byte_read::is_field_end(typed);
    let scan = super::guarded_byte_read::is_token_scan(typed);
    let binary = !member && token_guard::is_binary_helper(typed);
    let operands = !member && token_guard::is_call_operands(typed);
    if !field && !scan && !binary && !operands && !token_guard::covers(typed) {
        return Ok(None);
    }
    let f = SemanticFunction::from_row(pin, row).map_err(validation)?;
    let text = f.named_text.as_ref().ok_or_else(invalid)?;
    if !text.is_parser_operation() {
        return Ok(None);
    }
    if f.provided_contract_hash != EMPTY()
        || ["safety", "callable_kind", "type_parameters"].iter().any(|key| typed.get(*key).is_some())
    {
        return Err(invalid());
    }
    changes::check_exact_function_contract(package, EMPTY())?;
    let body = unified_source::decode_row(package, row)?.body;
    let s = &f.canonical_body["body"]["statements"];
    let (role, providers, query, relation): (&str, Vec<ResolvedCall>, String, &str) = match () {
        _ if field && body == named_function_text::field_end_body() => (
            "field_end",
            vec![],
            include_str!("parser_proof/field_end.smt2")
                .replace("@decoded@", &header(&s[2]["initializer"])?),
            "LE32 prefix and payload fit iff end is valid, else sentinel",
        ),
        _ if scan && body == named_function_text::token_scan_body() => {
            let arms = &s[6]["then_branch"];
            let query = include_str!("parser_proof/scan.smt2")
                .replace("@tail@", &ranges(&arms[0], "tail")?)
                .replace("@next@", &ranges(&arms[2]["then_branch"][0], "next")?);
            (
                "scan",
                vec![],
                query,
                "whitespace step, token bounds, word boundary and rejection",
            )
        }
        // The mutable form is reconstructed by row_call, including both
        // loops, delimiter joins, scanner identity and every indexed write.
        _ if text.is_stored_token_guard() => (
            "operand_guard",
            vec![token_guard::row_call(package, row)?],
            include_str!("parser_proof/operand_guard.smt2").into(),
            "four slot transitions and optional close, writes may precede failure",
        ),
        _ if scan && text.is_quoted_pin() => {
            let call = token_guard::quoted_call(package, row)?.ok_or_else(invalid)?;
            let guard = &s[2]["condition"]["left"]["left"]["right"]["right"]["value"];
            let required_bytes = guard
                .as_str()
                .ok_or_else(invalid)?
                .parse::<u64>()
                .map_err(validation)?;
            let query = include_str!("parser_proof/quoted_pin.smt2")
                .replace("@required@", &required_bytes.to_string());
            (
                "quoted_pin",
                vec![call],
                query,
                "64 matching bytes and closing quote after opener, else sentinel",
            )
        }
        _ if text.is_token_decimal() => {
            let mut query = include_str!("parser_proof/read_decimal.smt2").to_owned();
            for i in 0..4 {
                let write = &s[9 + i];
                let input = &write["value"]["operand"];
                let divisor = if input["kind"] == "binding" && input["id"] == 6 {
                    1
                } else if input["left_shift"] == false && input["operand"]["id"] == 6 {
                    scale(input)?
                } else {
                    return Err(invalid());
                };
                if write["place"]["index"]["value"] != i.to_string() {
                    return Err(invalid());
                }
                query = query.replace(&format!("@byte{i}@"), &divisor.to_string());
            }
            (
                "read_decimal",
                vec![token_guard::row_call(package, row)?],
                query,
                "digit step, I32 limit, leading zero, adjacent _i32 and BE32 success writes",
            )
        }
        _ if binary => {
            let providers: Vec<_> = token_guard::checked_binary(package, row)?
                .ok_or_else(invalid)?
                .references()
                .collect();
            if providers.len() == 1 {
                (
                    "operator",
                    providers,
                    include_str!("parser_proof/operator.smt2")
                        .replace("@operator@", &opcode(&s[1])?),
                    "first non-space +, - or * byte, otherwise zero",
                )
            } else {
                ("binary",providers,include_str!("parser_proof/binary.smt2").into(),
                 "nonzero operator iff complete left/operator/right token chain and end of input")
            }
        }
        _ if operands => (
            "call_operands",
            token_guard::checked_call_operands(package, row)?
                .ok_or_else(invalid)?
                .to_vec(),
            include_str!("parser_proof/call_operands.smt2").into(),
            "ordered pins, argument and operator slots, writes may precede failure",
        ),
        _ => return Err(invalid()),
    };
    if providers.iter().any(|p| p.binding.is_some() || p.required_contract_hash != EMPTY()) {
        return Err(invalid());
    }
    let conditions = format!("{BASE}{query}");
    let query_digest = hash(&("llmlang-parser-source/v1", role, &conditions))?;
    let mut job = json!({
        "kind":"checked_parser_source","role":role,"scope":SCOPE,"relation":relation,
        "implementation_hash":pin,"body_hash":f.body_hash,"function_signature_hash":f.function_signature_hash,
        "contract_hash":EMPTY(),"providers":providers,"query_digest":query_digest,"conditions":conditions,
    });
    if member {
        job["source_member"] = json!(os);
    }
    Ok(Some(job))
}

// Resolve only the exact calls recovered above. Multiple implementations
// of the same role can be present, even with identical solver queries.
const PREMISES: &[(&str, &[&str])] = &[
    ("field_end", &[]),
    ("scan", &[]),
    ("quoted_pin", &["scan"]),
    ("operand_guard", &["scan"]),
    ("read_decimal", &["scan"]),
    ("operator", &["scan"]),
    ("binary", &["scan", "operator"]),
    ("call_operands", &["scan", "quoted_pin", "operator"]),
];

pub(super) fn reconcile(checks: &mut [Value]) {
    let mut ready = BTreeSet::new();
    for &(role, required) in PREMISES {
        for c in checks.iter_mut().filter(|c| {
            c["kind"] == "checked_parser_source" && c["role"] == role && c["status"] == "VERIFIED"
        }) {
            let member = c.get("source_member");
            let os = member.and_then(Value::as_str).unwrap_or_default();
            let pin = c["implementation_hash"].as_str().unwrap_or_default();
            let ok = (member.is_none()
                || (llmlang_spg::source_member("", os)
                    && !matches!(role, "operator" | "binary" | "call_operands")))
                && c["scope"] == SCOPE && c["contract_hash"] == EMPTY()
                && llmlang_spg::check_hash(pin).is_ok()
                && c["providers"].as_array().is_some_and(|rows| {
                    rows.len() == required.len() && rows.iter().zip(required).all(|(r, &expected)| {
                        r["required_contract_hash"] == EMPTY()
                            && r["binding"] == Value::Null
                            && r["callee_impl_hash"].as_str().is_some_and(|callee| {
                                ready.contains(&(os.to_owned(), expected, callee.to_owned()))
                            })
                    })
                });
            if ok {
                ready.insert((os.to_owned(), role, pin.to_owned()));
            } else {
                let reason = if member.is_some() {
                    "missing verified source parser premise"
                } else {
                    "missing verified local parser premise"
                };
                c["status"] = json!("UNKNOWN");
                c["reason"] = json!(reason);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::z3_solver::{Outcome, Solver};
    use std::time::{Duration, Instant};

    const FIELD_END: &str = "4f8745d30855c73ba8cead47c56d433763b0902ac1ecf1565b32b8877a36a888";
    const SCAN: &str = "12b9ed5477de5c0675aaa59f4b14964f995aba27197cdcd96f4ca27584bfc7e4";
    const QUOTED_PIN: &str = "7b25cb06e0ef7b3b1636df4cee1783cc94997e1e966ef04630016c6cead5c180";
    const READ_DECIMAL: &str = "80b126fd9ae2503c9cb0ae873805834d8e4afc14b03d341403f203d454ae01e3";
    const OPERATOR: &str = "c8e016e181fa52ea3e9f272a08d5d8bb083a37990547637c9d1172bbf98f96bb";
    const BINARY: &str = "8d56a119eac5fabef968d14d9a2918ef828fb954325d9a703a935ddef28d41a6";
    const CALL_OPERANDS: &str = "5cf91701dc14ebcafa39dd3a96e0595fdbbf3138ba1aa73932751c29e97713bd";

    fn current() -> Package {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../packages/bootstrap_rust_compiller");
        llmlang_spg::load(&root, crate::VERSIONS, Default::default()).unwrap()
    }

    #[test]
    #[ignore = "requires Z3"]
    fn exact_parser_query_mutations() {
        let package = current();
        let mut solver = Solver::spawn().unwrap();
        let mut solve = |q: &str| {
            solver
                .check(q, &[], false, Instant::now() + Duration::from_secs(5))
                .unwrap()
        };
        for (pin, old, new) in [
            (FIELD_END, "(* b 256)", "(* b 128)"),
            (SCAN, "(<= 128 next 255)", "(<= 129 next 255)"),
            (QUOTED_PIN, "(< (- n at) 65)", "(< (- n at) 64)"),
            (READ_DECIMAL, "(octet 65536)", "(octet 256)"),
            (
                READ_DECIMAL,
                "(> updated 2147483647)",
                "(>= updated 2147483647)",
            ),
            (OPERATOR, "(= next 43) 43", "(= next 43) 45"),
            (BINARY, "prefix symbol rhs", "prefix symbol true"),
            (
                llmlang_spg::canonical_ast::portable_operand_guard(),
                "(and (= slot 1) stored)",
                "(and (= slot 0) stored)",
            ),
            (
                CALL_OPERANDS,
                "head-ok impl-ok contract-ok",
                "head-ok impl-ok true",
            ),
        ] {
            let check = job(&package, pin, &package.tables["functions"][pin])
                .unwrap()
                .unwrap();
            let q = check["conditions"].as_str().unwrap();
            assert!(matches!(solve(q), Outcome::Unsat(_)), "{pin}");
            let mutant = q.replacen(old, new, 1);
            assert_ne!(q, mutant);
            assert!(matches!(solve(&mutant), Outcome::Sat(_)), "{pin}");
        }
    }

    #[test]
    fn parser_chain_rechecks_providers_after_cache_hits() {
        let package = current();
        let mut checks = vec![];
        for pin in [CALL_OPERANDS, BINARY, OPERATOR, QUOTED_PIN, SCAN] {
            let mut c = job(&package, pin, &package.tables["functions"][pin])
                .unwrap()
                .unwrap();
            c["status"] = json!("VERIFIED");
            c["solver_check"] = json!(false);
            checks.push(c);
        }
        let mut good = checks.clone();
        reconcile(&mut good);
        assert_eq!(good, checks);
        for key in ["callee_impl_hash", "required_contract_hash", "binding"] {
            let mut stale = checks.clone();
            stale[2]["providers"][0][key] = json!("other");
            reconcile(&mut stale);
            assert!(stale[..3].iter().all(|c| c["status"] == "UNKNOWN"));
            assert!(stale[3..].iter().all(|c| c["status"] == "VERIFIED"));
        }
        // An equivalent query for a different implementation cannot
        // satisfy any call site that names the original scanner.
        let f = SemanticFunction::from_row(SCAN, &package.tables["functions"][SCAN]).unwrap();
        let mut named = f.named_text.unwrap();
        named.text = named.text.replace("length", "limit");
        let other = SemanticFunction::from_projection(
            &f.function_signature_hash, f.canonical_body, EMPTY(), "", "", Some(named),
        ).unwrap();
        assert_ne!(other.impl_hash, SCAN);
        let mut leaf = job(&package, &other.impl_hash, &other.to_row().unwrap()).unwrap().unwrap();
        assert_eq!(leaf["query_digest"], checks.last().unwrap()["query_digest"]);
        leaf["status"] = json!("VERIFIED");
        leaf["solver_check"] = json!(false);
        checks.pop();
        let mut missing = checks.clone();
        reconcile(&mut missing);
        assert!(missing.iter().all(|c| c["status"] == "UNKNOWN"));
        checks.push(leaf);
        reconcile(&mut checks);
        assert_eq!(checks.last().unwrap()["status"], "VERIFIED");
        assert!(checks[..4].iter().all(|c| c["status"] == "UNKNOWN"));
    }
}
