//! Replay a finite signed lookup certificate against an immutable resolved SPG.
//! The producer uses syn. The checker below evaluates a smaller grammar directly.
use super::super::{bounded_index, native, proof_receipts::digest, Package};
use serde_json::{json, Value};

const MODEL: &str = "signed-byte-index/1";

fn subject(package: &Package, implementation: &str) -> Option<Value> {
    if package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
        || !package.manifest.dependencies.is_empty()
        || ["functions", "interfaces", "bindings"].iter().any(|t| package.tables[*t].len() != 1)
    {
        return None;
    }
    let function = package.tables["functions"].get(implementation)?;
    if llmlang_spg::is_c_import(function)
        || package.function_signature(function).ok()?.typed != json!({
            "parameters":[{"name":"bytes","type":"ByteSlice"},{"name":"i","type":"I64"}],
            "result":"I64"
        })
    {
        return None;
    }
    let contract = function["provided_contract_hash"].as_str()?;
    let binding = package.tables["bindings"].values().next()?;
    let interface = binding["interface_hash"].as_str()?;
    let public = package.tables["interfaces"].get(interface)?;
    if binding["impl_hash"] != implementation || public["public_contract_hash"] != contract
        || public["name"].as_str()?.ends_with("slice.len")
    {
        return None;
    }
    let rules: Vec<_> = package.tables["contract_rules"].values()
        .filter(|r| r["contract_hash"] == contract).collect();
    if rules.len() != 3 || rules.iter().any(|r| !r["check_boundary"].is_null()) {
        return None;
    }
    let pin = |kind: &str, text: &str| rules.iter()
        .find(|r| r["kind"] == kind && r["predicate"] == text)?["rule_hash"].as_str();
    let cap = (1..=3).find(|n| pin("requires", &format!("slice::len(bytes) <= {n}usize")).is_some())?;
    let pins = [
        pin("requires", &format!("slice::len(bytes) <= {cap}usize"))?,
        pin("requires", "0 <= i and i < (slice::len(bytes) as I64)")?,
        pin("ensures", "result == 256 * i + (bytes[i] as I64)")?,
    ];
    Some(json!({
        "model":MODEL, "implementation":implementation, "interface":interface,
        "contract":contract, "rules":pins, "cap":cap, "binding":binding,
        "manifest":package.manifest, "body":function["canonical_body"],
        "signature":function["function_signature_hash"],
    }))
}

// Split at the rightmost outer operator for left-associative +/-.
// Never normalize syntax by stripping internal spaces or comments.
fn evaluate(input: &str, n: i64, i: i64) -> Option<i64> {
    let s = input.trim_matches(' ');
    if s == "i" { return Some(i); }
    if s == "(length as I64)" { return Some(n); }
    if s.bytes().all(|x| x.is_ascii_digit()) { return s.parse().ok(); }
    let mut depth = 0usize;
    for (at, c) in s.char_indices().rev() {
        match c {
            ')' => depth += 1,
            '(' => depth = depth.checked_sub(1)?,
            '+' | '-' if depth == 0 => {
                let a = evaluate(&s[..at], n, i)?;
                let b = evaluate(&s[at+1..], n, i)?;
                return if c == '+' { a.checked_add(b) } else { a.checked_sub(b) };
            }
            _ => {}
        }
    }
    if depth != 0 { return None; }
    evaluate(s.strip_prefix('(')?.strip_suffix(')')?, n, i)
}

fn replay(statement: &Value, proof: &Value) -> Option<bool> {
    let cap = statement["cap"].as_i64()?;
    if !(1..=3).contains(&cap) || proof["subject"] != digest(statement.clone())? {
        return None;
    }
    let source = statement["body"].as_str()?;
    let lines: Vec<_> = source.split('\n').collect();
    let ["{", "    let length = slice::len(bytes);", guard, compute,
         "    if index < 0 || index >= (length as I64) { return -2; }",
         "    let value = bytes[index as Usize];",
         "    return 256 * index + (value as I64);", "}"] = lines.as_slice() else {
        return None;
    };
    if *guard != format!("    if length > {cap}usize || i < 0 || i >= (length as I64) {{ return -1; }}") {
        return None;
    }
    let term = compute.strip_prefix("    let index = ")?.strip_suffix(';')?;
    if term.len() > 128 || !term.is_ascii() { return None; }
    let mut expected = Vec::new();
    let mut proved = true;
    for n in 0..=cap {
        for i in 0..n {
            let k = evaluate(term, n, i)?;
            let bounded = k >= 0 && k < n;
            let slot = bounded.then_some(k);
            let base = if bounded { k.checked_mul(256)? } else { -2 };
            expected.push(json!([n, i, k, slot, base]));
            // The exact load reads one immutable byte. Equal indices name
            // the same byte. Check the entire byte domain and signed packing.
            proved &= bounded && slot == Some(i) && (0..=255i64).all(|byte| {
                base.checked_add(byte) == Some(256 * i + byte)
            });
        }
    }
    if proof != &json!({"subject":proof["subject"],"rows":expected,"depends_on":"computed_in_range"}) {
        return None;
    }
    Some(proved)
}

pub(super) fn job(
    package: &Package, implementation: &str, role: &Value, rules: &[&Value],
    catalog: Option<&native::Catalog>,
) -> Option<Value> {
    let statement = subject(package, implementation)?;
    let contract = &statement["contract"];
    let body = json!({"kind":"body_conformance","contract_hash":contract});
    let public = json!({"kind":"public_refinement","contract_hash":contract,
                        "interface_hash":statement["interface"]});
    if role != &body && role != &public { return None; }
    let witness = bounded_index::check(package, implementation, &body, rules, catalog)?;
    let rows: Vec<_> = witness["cases"].as_array()?.iter().map(|r| {
        json!([r["length"],r["requested"],r["computed"],r["loaded_slot"],r["result_base"]])
    }).collect();
    let proof = json!({"subject":digest(statement.clone())?, "rows":rows,
                       "depends_on":"computed_in_range"});
    if !replay(&statement, &proof)? { return None; }
    let mut job = role.clone();
    job["implementation_hash"] = json!(implementation);
    job["rule_hash"] = statement["rules"][2].clone();
    job["index_proof"] = proof;
    Some(job)
}

// No persistent verdict or solver output is consulted. Require exactly
// one body and one identity refinement on each verification and commit.
pub(super) fn validate(package: &Package, jobs: &[Value]) -> Option<()> {
    if jobs.len() != 2 { return None; }
    let statement = subject(package, jobs[0]["implementation_hash"].as_str()?)?;
    let proof = &jobs[0]["index_proof"];
    if !replay(&statement, proof)? { return None; }
    let body = json!({"kind":"body_conformance","contract_hash":statement["contract"],
        "implementation_hash":statement["implementation"], "rule_hash":statement["rules"][2],
        "index_proof":proof});
    let mut public = body.clone();
    public["kind"] = json!("public_refinement");
    public["interface_hash"] = statement["interface"].clone();
    (jobs.contains(&body) && jobs.contains(&public)).then_some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair(term: &str) -> (Value, Value) {
        let body = format!("{{\n    let length = slice::len(bytes);\n    if length > 2usize || i < 0 || i >= (length as I64) {{ return -1; }}\n    let index = {term};\n    if index < 0 || index >= (length as I64) {{ return -2; }}\n    let value = bytes[index as Usize];\n    return 256 * index + (value as I64);\n}}");
        let query = json!({"cap":2,"body":body,"binding":"original","rules":["a","b","c"]});
        let proof = json!({"subject":digest(query.clone()).unwrap(),"depends_on":"computed_in_range",
            "rows":[[1,0,0,0,0],[2,0,0,0,0],[2,1,1,1,256]]});
        (query, proof)
    }

    #[test]
    fn stale_and_corrupt() {
        let (query, proof) = pair("i + 2 - 2");
        assert_eq!(replay(&query, &proof), Some(true));
        for name in ["binding","body","rules","cap"] {
            let mut bad = query.clone();
            bad[name] = json!("changed");
            assert_eq!(replay(&bad, &proof), None);
        }
        for name in ["subject","depends_on","rows"] {
            let mut bad = proof.clone();
            bad[name] = Value::Null;
            assert_eq!(replay(&query, &bad), None);
        }
        let mut bad = proof.clone();
        bad["rows"][2][3] = json!(0);
        assert_eq!(replay(&query, &bad), None);
    }

    #[test]
    fn reject_false_or_undefined_terms() {
        let (q, mut p) = pair("i - i");
        assert_eq!(replay(&q, &p), None);
        p["rows"][2] = json!([2,1,0,0,0]);
        assert_eq!(replay(&q, &p), Some(false));
        let (q, p) = pair("i + 9223372036854775807");
        assert_eq!(replay(&q, &p), None);
        assert_eq!(evaluate("9223372036854775807 + 1 - 1", 1, 0), None);
        assert_eq!(evaluate("(length as I64) - ((length as I64) - (i + 0))", 2, 1), Some(1));
    }
}
