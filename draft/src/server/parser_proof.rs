//! Local implementation lemmas for the exact closed bootstrap parser forms.
//! No rule here is an exportable contract or a new source language form.
use super::{
    changes, hash, obligations::ResolvedCall, token_guard, unified_source, validation, Package,
    Result,
};
use llmlang_spg::{
    canonical_ast::BOOTSTRAP_LENGTH_CONTRACT as EMPTY, named_function_text,
    semantic_identity::SemanticFunction,
};
use serde_json::{json, Value};
use std::collections::BTreeSet;

const FIELD_END: &str = "bbfb4499c22449c9ec2f20b8f6e98608aec26163eb2052c6d04403e51f582c74";
const SCAN: &str = "9cad208e72c24b3c3f4f225d6a89d492cfd88b096e3877885673b70c7bcd1e78";
const QUOTED_PIN: &str = "eae53721b60e18058289ae7fb3f1688c64593750f5352b76f70faed67d0e752b";
const READ_DECIMAL: &str = "d9fa7126b614d19e3bf11508cafcb56627b77d4baa24424a0c55d046b42c61ca";
const OPERATOR: &str = "7064c024c63163b5c86c10b4eeeccd130bbc810a374f9ec4287faf3ca07351c1";
const BINARY: &str = "dc03f74b0334f275a80c039cfebaecfec7732d1545208027f98bbd52c3e15e94";
const OPERAND_GUARD: &str = "e6fb8c5f80fdd3bbe7b3a4b25e1d9560cb114816945c9cba0d575349aefd2244";
const CALL_OPERANDS: &str = "4c54dcb67c1a3570d9e6ab35594ce17bebc3ad1375221f96d09d12a2054a1f0c";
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
fn header(v: &Value) -> Result<String> {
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
    if !matches!(
        pin,
        FIELD_END
            | SCAN
            | QUOTED_PIN
            | READ_DECIMAL
            | OPERATOR
            | BINARY
            | OPERAND_GUARD
            | CALL_OPERANDS
    ) {
        return Ok(None);
    }
    let f = SemanticFunction::from_row(pin, row).map_err(validation)?;
    if f.provided_contract_hash != EMPTY
        || f.named_text.is_none()
        || !f.arch.is_empty()
        || !f.os.is_empty()
    {
        return Err(invalid());
    }
    changes::check_exact_function_contract(package, EMPTY)?;
    let body = unified_source::decode_row(package, row)?.body;
    let s = &f.canonical_body["body"]["statements"];
    let (role, providers, query, relation): (&str, Vec<ResolvedCall>, String, &str) = match pin {
        FIELD_END if body == named_function_text::field_end_body() => (
            "field_end",
            vec![],
            include_str!("parser_proof/field_end.smt2")
                .replace("@decoded@", &header(&s[2]["initializer"])?),
            "LE32 prefix and payload fit iff end is valid, else sentinel",
        ),
        SCAN if body == named_function_text::token_scan_body() => {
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
        QUOTED_PIN => {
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
        READ_DECIMAL => {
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
        OPERATOR | BINARY => {
            let providers = token_guard::checked_binary(package, row)?
                .ok_or_else(invalid)?
                .references()
                .collect();
            if pin == OPERATOR {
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
        OPERAND_GUARD => (
            "operand_guard",
            vec![token_guard::row_call(package, row)?],
            include_str!("parser_proof/operand_guard.smt2").into(),
            "four slot transitions and optional close, writes may precede failure",
        ),
        CALL_OPERANDS => (
            "call_operands",
            token_guard::checked_call_operands(package, row)?
                .ok_or_else(invalid)?
                .to_vec(),
            include_str!("parser_proof/call_operands.smt2").into(),
            "ordered pins, argument and operator slots, writes may precede failure",
        ),
        _ => return Err(invalid()),
    };
    let pins: Vec<_> = providers
        .iter()
        .map(|p| p.callee_impl_hash.as_str())
        .collect();
    if pins != required(pin)
        || providers
            .iter()
            .any(|p| p.binding.is_some() || p.required_contract_hash != EMPTY)
    {
        return Err(invalid());
    }
    let conditions = format!("{BASE}{query}");
    let query_digest = hash(&("llmlang-parser-source/v1", role, &conditions))?;
    Ok(Some(json!({
        "kind":"checked_parser_source","role":role,"scope":SCOPE,"relation":relation,
        "implementation_hash":pin,"body_hash":f.body_hash,"function_signature_hash":f.function_signature_hash,
        "contract_hash":EMPTY,"providers":providers,"query_digest":query_digest,"conditions":conditions,
    })))
}

fn required(pin: &str) -> &'static [&'static str] {
    match pin {
        QUOTED_PIN | READ_DECIMAL | OPERATOR | OPERAND_GUARD => &[SCAN],
        BINARY => &[SCAN, OPERATOR],
        CALL_OPERANDS => &[SCAN, QUOTED_PIN, OPERATOR],
        _ => &[],
    }
}

// Resolve in dependency order, independently of hash iteration order and
// even after proof cache hits. A failed scanner invalidates grandchildren.
pub(super) fn reconcile(checks: &mut [Value]) {
    let mut ready = BTreeSet::new();
    for pin in [
        FIELD_END,
        SCAN,
        QUOTED_PIN,
        READ_DECIMAL,
        OPERATOR,
        OPERAND_GUARD,
        BINARY,
        CALL_OPERANDS,
    ] {
        for c in checks
            .iter_mut()
            .filter(|v| v["kind"] == "checked_parser_source" && v["implementation_hash"] == pin)
        {
            if c["status"] != "VERIFIED" {
                continue;
            }
            let ok = c["scope"] == SCOPE
                && c["contract_hash"] == EMPTY
                && c["providers"].as_array().is_some_and(|rows| {
                    rows.len() == required(pin).len()
                        && rows.iter().zip(required(pin)).all(|(r, p)| {
                            ready.contains(p)
                                && r["callee_impl_hash"] == *p
                                && r["required_contract_hash"] == EMPTY
                                && r["binding"] == Value::Null
                        })
                });
            if ok {
                ready.insert(pin);
            } else {
                c["status"] = json!("UNKNOWN");
                c["reason"] = json!("missing verified local parser premise");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::z3_solver::{Outcome, Solver};
    use std::time::{Duration, Instant};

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
                OPERAND_GUARD,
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
        checks.pop();
        reconcile(&mut checks);
        assert!(checks.iter().all(|c| c["status"] == "UNKNOWN"));
    }
}
