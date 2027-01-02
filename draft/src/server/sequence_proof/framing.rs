//! VCs for scalar byte projections. No source names or implementation
//! identities are used to infer the expected behavior.
use super::*;
mod classification;
mod utf8;
mod render;
use llmlang_spg::named_function_text::{NamedFunctionText, VectorConcatInput};

fn expression(v: &Value) -> Result<String> {
    let left = || expression(&v["left"]);
    let right = || expression(&v["right"]);
    Ok(match v["kind"].as_str().ok_or_else(unsupported)? {
        "binding" => format!("x{}", v["id"].as_u64().ok_or_else(unsupported)?),
        "slice_len" if v["operand"] == json!({"kind":"binding","id":0}) => "n".into(),
        "integer" => v["value"]
            .as_str()
            .and_then(|s| s.parse::<i64>().ok())
            .ok_or_else(unsupported)?
            .to_string(),
        "bool" => v["value"].as_bool().ok_or_else(unsupported)?.to_string(),
        "compare" => {
            let op = match v["operator"].as_str() {
                Some("equal") => "=",
                Some("not_equal") => "distinct",
                Some("less_or_equal") => "<=",
                Some("greater_or_equal") => ">=",
                Some("greater") => ">",
                Some("less") => "<",
                _ => return Err(unsupported()),
            };
            format!("({op} {} {})", left()?, right()?)
        }
        "logical_and" => format!("(and {} {})", left()?, right()?),
        "checked_arithmetic" if v["operator"] == "add" => format!("(+ {} {})", left()?, right()?),
        "checked_arithmetic" if v["operator"] == "subtract" => {
            format!("(- {} {})", left()?, right()?)
        }
        "checked_arithmetic" if v["operator"] == "multiply" => {
            format!("(* {} {})", left()?, right()?)
        }
        "checked_arithmetic" if v["operator"] == "divide" && right()? == "2" => {
            format!("(div {} 2)", left()?)
        }
        "logical_or" => format!("(or {} {})", left()?, right()?),
        "logical_not" => format!("(not {})", expression(&v["operand"])?),
        "checked_arithmetic"
            if v["operator"] == "divide" && v["right"]["kind"] == "integer" && right()? == "64" =>
        {
            format!("(div {} 64)", left()?)
        }
        _ => return Err(unsupported()),
    })
}

// Model just the scalar prefix needed to establish the exit. Entering an
// unmodeled loop or continuing beyond an initial guard is adversarial.
fn guard(stmts: &[Value], invalid: &str, expected: &str) -> Result<String> {
    let mut query = format!("(declare-const n Int)\n(assert (and (>= n 0) {invalid}))\n");
    for (i, s) in stmts.iter().enumerate() {
        let (test, exit) = match s["kind"].as_str() {
            Some("let") if s["ty"] == "usize" => {
                let id = s["id"].as_u64().ok_or_else(unsupported)?;
                query.push_str(&format!(
                    "(define-fun x{id} () Int {})\n",
                    expression(&s["initializer"])?
                ));
                continue;
            }
            Some("if") if s["then_branch"].as_array().is_some_and(|v| v.len() == 1) => {
                (expression(&s["condition"])?, &s["then_branch"][0])
            }
            Some("while") => (
                format!("(not {})", expression(&s["condition"])?),
                stmts.get(i + 1).ok_or_else(unsupported)?,
            ),
            Some("loop") => {
                let first = &s["body"][0];
                if first["kind"] != "if" || first["then_branch"] != json!([{"kind":"break"}]) {
                    return Err(unsupported());
                }
                (
                    expression(&first["condition"])?,
                    stmts.get(i + 1).ok_or_else(unsupported)?,
                )
            }
            _ => return Err(unsupported()),
        };
        if exit["kind"] != "return" {
            return Err(unsupported());
        }
        let value = expression(&exit["value"])?;
        return Ok(format!(
            "{query}(assert (or (not {test}) (distinct {value} {expected})))\n"
        ));
    }
    Err(unsupported())
}

fn visit(v: &Value, check: &mut impl FnMut(&Value) -> Result<()>) -> Result<()> {
    match v {
        Value::Object(fields) => {
            check(v)?;
            for node in fields.values() {
                visit(node, check)?
            }
        }
        Value::Array(items) => {
            for node in items {
                visit(node, check)?
            }
        }
        _ => (),
    }
    Ok(())
}

fn ordering(body: &Value) -> Result<String> {
    let mut bad = vec![];
    visit(body, &mut |s| {
        if s["kind"] == "return" {
            if s["value"]["kind"] != "integer" {
                return Err(unsupported());
            }
            let value = expression(&s["value"])?;
            bad.push(format!("(not (<= -1 {value} 1))"));
        }
        Ok(())
    })?;
    if bad.is_empty() {
        return Err(unsupported());
    }
    Ok(format!("(assert (or {}))\n", bad.join(" ")))
}

fn bytes(data: &[u8]) -> String {
    let mut s = String::from("(as seq.empty (Seq Int))");
    for byte in data {
        s = format!("(seq.++ {s} (seq.unit {byte}))")
    }
    s
}

fn concat(row: &Value, material: bool) -> Result<String> {
    let named: NamedFunctionText =
        serde_json::from_value(row["named_text"].clone()).map_err(super::super::validation)?;
    let (ast, inputs) = named
        .vector_concat()
        .map_err(super::super::validation)?
        .ok_or_else(unsupported)?;
    if serde_json::to_value(ast)? != row["canonical_body"] {
        return Err(unsupported());
    }
    let actual = inputs
        .iter()
        .map(|input| match input {
            VectorConcatInput::Parameter(i) => format!("x{i}"),
            VectorConcatInput::Literal(data) => bytes(data),
        })
        .collect::<Vec<_>>()
        .join(" ");
    let expected = if material {
        format!(
            "(seq.++ {} x1 {} x0 {})",
            bytes(b"llmlang-spg-content/v1\0{\"content\":"),
            bytes(b",\"key\":\""),
            bytes(b"\"}")
        )
    } else {
        "(seq.++ x0 x1)".into()
    };
    Ok(format!("(declare-const x0 (Seq Int))\n(declare-const x1 (Seq Int))\n(assert (distinct (seq.++ {actual}) {expected}))\n"))
}

// Prefix preservation is inductive over both loops and conditional arms.
// The unique owner must be initialized from the specified argument and
// used only by tail extensions, pushes and the final return. Each vector
// operation also carries its own checked provider obligation.
fn prefix(stmts: &[Value], index: u64, empty: bool) -> Result<String> {
    let first = stmts.first().ok_or_else(unsupported)?;
    let owner = first["id"].as_u64().ok_or_else(unsupported)?;
    let init = &first["initializer"];
    if first["kind"] != "let"
        || init["kind"] != "package_call"
        || vector_operation(init) != Some(VectorOp::Clone)
        || init["arguments"] != json!([{"id":index,"kind":"binding"}])
    {
        return Err(unsupported());
    }
    let mut uses = 0;
    let mut legal = 0;
    let mut returned = false;
    for stmt in &stmts[1..] {
        visit(stmt, &mut |s| {
            if s["kind"] == "binding" && s["id"] == owner {
                uses += 1
            }
            if s["kind"] == "return" {
                let v = &s["value"];
                if *v == json!({"kind":"binding","id":owner}) {
                    legal += 1;
                    returned = true
                } else if !(empty
                    && v["kind"] == "package_call"
                    && vector_operation(v) == Some(VectorOp::Clone)
                    && v["arguments"][0]["bytes"] == json!([]))
                {
                    return Err(unsupported());
                }
            }
            if s["kind"] == "package_call"
                && matches!(
                    vector_operation(s),
                    Some(VectorOp::Push | VectorOp::Extend)
                )
                && s["arguments"][0] == json!({"kind":"binding","id":owner})
            {
                legal += 1
            }
            if s["id"] == owner && s["kind"] != "binding" {
                return Err(unsupported());
            }
            Ok(())
        })?;
    }
    if uses != legal || !returned {
        return Err(unsupported());
    }
    Ok("(declare-const prefix (Seq Int))\n(declare-const old (Seq Int))\n(declare-const tail (Seq Int))\n(assert (or (not (seq.prefixof prefix prefix)) (and (seq.prefixof prefix old) (not (seq.prefixof prefix (seq.++ old tail))))))\n".into())
}

// Refine the actual bounded discriminant to the existing necessary length
// condition. A first-zero scan and independent prefix/terminal specification
// must agree on every possible initialized input of the guarded length. Other lengths
// return false before the intrinsic. No bytes are required on the short path.
fn bounded_c_str(body: &Value, predicate: &str) -> Result<String> {
    use llmlang_spg::named_function_text::bounded_c_str;
    let shape = serde_json::from_value(body.clone())?;
    let width = bounded_c_str::extent(&shape).ok_or_else(unsupported)?;
    if !bounded_c_str::admits(width, predicate) { return Err(unsupported()); }
    let last = width - 1;
    let violation = if predicate == bounded_c_str::RULE { "(distinct n 64)" } else { "(not (<= 1 n 64))" };
    if *body != serde_json::to_value(shape)? { return Err(unsupported()); }
    let mut q = String::from("(declare-const n Int)\n(assert (>= n 0))\n");
    for i in 0..width {
        q.push_str(&format!("(declare-const b{i} Int)\n(assert (<= 0 b{i} 255))\n"));
    }
    let first = (0..width).rev().fold(width.to_string(), |rest, i| {
        format!("(ite (= b{i} 0) {i} {rest})")
    });
    let prefix = (0..last).map(|i| format!("(distinct b{i} 0)")).collect::<Vec<_>>().join(" ");
    q.push_str(&format!("(define-fun hit () Bool (ite (distinct n {width}) false (= {first} {last})))\n\
        (assert (or (and hit {violation}) (xor hit (and (= n {width}) {prefix} (= b{last} 0)))))\n"));
    Ok(q)
}

pub(super) fn conditions(row: &Value, predicate: &str) -> Result<String> {
    let body = &row["canonical_body"]["body"];
    let stmts = body["statements"].as_array().ok_or_else(unsupported)?;
    match predicate {
        "decimal_bytes()" => render::decimal(stmts),
        "json_string_bytes()" => render::string(stmts),
        "frame_header_le()" => classification::header(stmts),
        "lower_hex_key()" => classification::scan(stmts, false),
        "identifier_bytes()" => classification::scan(stmts, true),
        "reject_unless(n0 == 40)" => guard(stmts, "(distinct n 40)", "0"),
        _ if body["statements"][1]["value"]["kind"] == "shared_c_str_match" =>
            bounded_c_str(body, predicate),
        "reject_unless(n0 == 64)" => guard(stmts, "(distinct n 64)", "false"),
        "reject_unless(1 <= n0 <= 64)" => guard(stmts, "(not (<= 1 n 64))", "false"),
        "reject_unless(n0 >= 64)" => guard(stmts, "(< n 64)", "false"),
        "signature_search()" => classification::binary(stmts),
        "accept_empty_input()" => guard(stmts, "(= n 0)", "true"),
        "utf8_bytes()" => utf8::scan(stmts),
        "ordering_trit(result)" => ordering(body),
        "concat_bytes(arg0, arg1)" => concat(row, false),
        "spg_content_bytes(arg0, arg1)" => concat(row, true),
        "extends_prefix(arg2)" => prefix(stmts, 2, false),
        "empty_or_extends_prefix(arg1)" => prefix(stmts, 1, true),
        _ => Err(unsupported()),
    }
}

#[test]
#[ignore = "requires Z3"]
fn bounded_c_str_rejects_changed_extent_and_nul_tests() {
    let mut solver = Solver::spawn().unwrap();
    let mut solve = |wire: &str| {
        solver.check(wire, &[], false, std::time::Instant::now() + std::time::Duration::from_secs(5)).unwrap()
    };
    use llmlang_spg::named_function_text::bounded_c_str::{shape, RULE, RANGE};
    for outside in [0, 65] {
        assert!(bounded_c_str(&json!(shape(outside)), RANGE).is_err());
    }
    for width in 1..=64 {
        let body = json!(shape(width));
        assert_eq!(bounded_c_str(&body, RULE).is_ok(), width == 64);
        let wire = bounded_c_str(&body, RANGE).unwrap();
        assert!(matches!(solve(&wire), Outcome::Unsat(_)));
        let changed = wire.replacen(&format!("(= b{} 0)", width-1), "true", 1);
        assert!(matches!(solve(&changed), Outcome::Sat(_)));
    }
    let mut body = json!(shape(64));
    let query = bounded_c_str(&body, RULE).unwrap();
    assert!(matches!(solve(&query), Outcome::Unsat(_)));
    for (old, new) in [
        ("(distinct n 64)", "(distinct n 63)"),
        ("(distinct n 64)", "(distinct n 65)"),
        ("(= b0 0)", "false"),
        ("(= b31 0)", "false"),
        ("(= b62 0)", "false"),
        ("(= b63 0)", "true"),
        ("(= b63 0)", "false"),
        ("false (= (ite", "true (= (ite"),
    ] {
        let changed = query.replacen(old, new, 1);
        assert_ne!(query, changed);
        assert!(matches!(solve(&changed), Outcome::Sat(_)), "{old} -> {new}");
    }
    body["statements"][1]["value"]["binding"] = json!(1);
    assert!(bounded_c_str(&body, RULE).is_err());
}

#[test]
fn bounded_c_str_certificate_boundary() {
    use super::super::{boolean_certificates as boolean, sequence_certificates as sequence};
    use llmlang_spg::{named_function_text::bounded_c_str::{shape, RANGE, RULE}, VerificationCertificate};
    let dir = tempfile::tempdir().unwrap();
    let manifest = json!({
        "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
        "language_component_registry_digest": llmlang_spg::language_component_registry_digest(),
    });
    // A genuine, independently checkable valuation from a supported query.
    let donor = "(declare-const x Int)(declare-const y Int)
        (assert (and (or (< x y) (> x y)) (not (< x y)) (not (> x y))))";
    let key = boolean::key(&manifest, donor).unwrap();
    let mut report = json!({});
    sequence::record(donor, &key, &mut report, true);
    let cert: VerificationCertificate =
        serde_json::from_value(report["checked_certificate"].clone()).unwrap();
    fn accepts(wire: &str, digest: &str, certificate: &VerificationCertificate) -> bool {
        sequence::replay(wire, digest, certificate, false, &mut json!({}))
    }
    assert!(accepts(donor, &key, &cert));
    let wrap = |bytes: &[u8]| VerificationCertificate::for_local_run(sequence::FORMAT, bytes)
        .unwrap().unwrap();
    let mut damaged = cert.payload().to_vec();
    *damaged.last_mut().unwrap() = 255;
    assert!(!accepts(donor, &key, &wrap(&damaged)));

    let mut keys = std::collections::BTreeSet::new();
    for (width, predicate) in [(1, RANGE), (7, RANGE), (8, RANGE), (16, RANGE), (64, RANGE), (64, RULE)] {
        let wire = bounded_c_str(&json!(shape(width)), predicate).unwrap();
        let digest = boolean::key(&manifest, &wire).unwrap();
        assert!(keys.insert(digest.clone()));
        let mut probe = json!({});
        boolean::record(dir.path(), &manifest, &wire, &mut probe, true, true);
        sequence::record(&wire, &digest, &mut probe, true);
        assert_eq!(probe, json!({}));
        assert!(!accepts(&wire, &digest, &cert));
        // Even replacing the query prefix cannot make the donor witness valid.
        let mut swapped = cert.payload().to_vec();
        swapped[..64].copy_from_slice(digest.as_bytes());
        assert!(!accepts(&wire, &digest, &wrap(&swapped)));
    }
}

#[test]
fn prefix_uses_the_selected_vector_specialization() {
    use llmlang_spg::canonical_ast::{PackageCall, PackageCallSignature};
    let mut package = Package::empty(llmlang_spg::Manifest {
        language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    });
    let mut call = |name: &str, prototype: &str, args: Value| {
        let typed = llmlang_spg::parse_function_signature(&package.manifest, prototype).unwrap();
        let signature = package.stage_function_signature(&typed.typed).unwrap();
        let contract = "a".repeat(64);
        let interface = llmlang_spg::semantic_identity::interface_hash(name, &contract, &signature).unwrap();
        let reference = PackageCall {
            package_slot: "buffers".into(),
            qualified_interface: name.into(),
            required_interface_hash: interface,
            required_contract_hash: contract,
            function_signature_hash: signature,
        };
        let ty = PackageCallSignature::byte_vector(&reference).unwrap();
        json!({"kind":"package_call", "reference":reference, "signature":ty, "arguments":args})
    };
    let owner = json!({"kind":"binding","id":1});
    let input = json!({"kind":"binding","id":0});
    let copy = call("buffers.duplicate", "<T>(value: CloneSequence<T>) -> Vector<T>", json!([input]));
    let extend = call("buffers.grow", "<T>(output: MutVector<T>, source: CloneSequence<T>) -> Unit",
        json!([owner, input]));
    let mut steps = vec![
        json!({"kind":"let","id":1,"initializer":copy}),
        json!({"kind":"discard","value":extend}),
        json!({"kind":"return","value":owner}),
    ];
    assert!(prefix(&steps, 0, false).is_ok());
    steps[1]["value"]["signature"] = copy["signature"].clone();
    assert!(prefix(&steps, 0, false).is_err());
}
