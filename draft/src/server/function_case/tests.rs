//! Source-IR regression cases for the generator. Check coverage separately:
//! an unresolved call is not a counterexample to the requested outcome.

use super::vc::Vc;
use crate::Result;
use serde_json::{json, Value};
use std::collections::BTreeMap;

fn goals(
    function: &Value,
    args: &Value,
    expected: &Value,
    contracts: &Value,
) -> Result<(bool, bool, Vec<Value>)> {
    let tags = BTreeMap::from([
        ("ArithmeticOverflow".into(), 1),
        ("DivisionByZero".into(), 2),
        ("InvalidInput".into(), 3),
    ]);
    let mut vc = Vc::new(contracts, &tags, expected)?;
    let (coverage, goal) = vc.generate(function, args)?;
    Ok((
        vc.terms.check(coverage)?,
        vc.terms.check(goal)?,
        vc.dependencies,
    ))
}

fn closed(expr: &Value, expected: Value) -> Result<(bool, bool)> {
    let f = json!({"params":[],"body":[["return", expr]]});
    let (coverage, proof, _) = goals(&f, &json!([]), &expected, &json!({}))?;
    Ok((coverage, proof))
}

#[test]
fn short_circuit_only_propagates_reachable_errors() -> Result<()> {
    let division = json!(["bin", "/", ["i8", 1], ["i8", 0]]);
    let rhs = json!(["bin", "==", division, ["i8", 0]]);
    for (op, skip) in [("&&", false), ("||", true)] {
        let error = json!({"error":"DivisionByZero"});
        let skipped = json!(["bin", op, ["bool", skip], rhs]);
        let reached = json!(["bin", op, ["bool", !skip], rhs]);
        assert_eq!(closed(&skipped, json!({"ok":skip}))?, (true, true));
        assert_eq!(closed(&skipped, error.clone())?, (true, false));
        assert_eq!(closed(&reached, error)?, (true, true));
        assert_eq!(closed(&reached, json!({"ok":skip}))?, (true, false));
    }
    Ok(())
}

#[test]
fn arithmetic_errors_have_exact_tags_and_source_order() -> Result<()> {
    let overflow = json!({"error":"ArithmeticOverflow"});
    let zero = json!({"error":"DivisionByZero"});
    let div_zero = json!(["bin", "/", ["i8", 1], ["i8", 0]]);
    for expr in [
        json!(["bin", "+", ["i8", 127], ["i8", 1]]),
        json!(["bin", "-", ["u8", 0], ["u8", 1]]),
        json!(["bin", "*", ["u64", u64::MAX], ["u64", 2]]),
        json!(["bin", "/", ["i8", -128], ["i8", -1]]),
    ] {
        assert_eq!(closed(&expr, overflow.clone())?, (true, true));
        assert_eq!(closed(&expr, zero.clone())?, (true, false));
    }
    let add = json!(["bin", "+", ["i8", 127], ["i8", 1]]);
    let left = json!(["bin", "+", add, div_zero]);
    let right = json!(["bin", "+", div_zero, add]);
    assert_eq!(closed(&left, zero.clone())?, (true, false));
    assert_eq!(closed(&right, zero)?, (true, true));
    Ok(())
}

#[test]
fn casts_distinguish_proof_runtime_and_low_bits() -> Result<()> {
    let cast =
        |ty: &str, mode: &str, n: i32| json!(["integer_conversion", ty, mode, 1, 1, ["i32", n]]);
    let overflow = json!({"error":"ArithmeticOverflow"});
    assert_eq!(
        closed(&cast("i8", "proof", 128), overflow.clone())?,
        (false, false)
    );
    assert_eq!(closed(&cast("i8", "runtime", 128), overflow)?, (true, true));
    assert_eq!(
        closed(&cast("i8", "runtime", 128), json!({"ok":-128}))?,
        (true, false)
    );
    for (ty, n, result) in [("i8", 128, -128), ("i8", -129, 127), ("u8", -1, 255)] {
        assert_eq!(
            closed(&cast(ty, "disable", n), json!({"ok":result}))?,
            (true, true)
        );
    }
    Ok(())
}

#[test]
fn branch_join_keeps_assignments_and_rejects_live_fallthrough() -> Result<()> {
    let mut f = json!({"params":[["b","bool"]],"body":[
        ["let","x",["i8",0]],
        ["if",["var","b"],[["assign","x",["i8",1]]],[["assign","x",["i8",2]]]],
        ["return",["var","x"]]
    ]});
    for (b, n) in [(true, 1), (false, 2)] {
        let (coverage, proved, _) = goals(&f, &json!([b]), &json!({"ok":n}), &json!({}))?;
        assert!(coverage && proved);
        assert!(!goals(&f, &json!([!b]), &json!({"ok":n}), &json!({}))?.1);
    }
    f["body"] = json!([["if", ["var", "b"], [["fail", "InvalidInput"]], []]]);
    let expected = json!({"error":"InvalidInput"});
    assert!(goals(&f, &json!([true]), &expected, &json!({}))?.1);
    assert!(!goals(&f, &json!([false]), &expected, &json!({}))?.0);
    Ok(())
}

fn twice() -> Value {
    json!({"params":[["x","i8"]],"body":[["return",
        ["call","inc",[["call","inc",[["var","x"]],"pin"]],"pin"]
    ]]})
}

fn weak() -> Value {
    json!({"inc":{"public":{"ir":{
        "parameters":[{"name":"x","type":"I8"}],"returns":"I8",
        "requires":[],"ensures":[],"errors":{},
        "function_cases":[{"args":[40],"expect":{"ok":41}},{"args":[41],"expect":{"ok":42}}]
    }}}})
}

#[test]
fn callee_case_reuse_requires_each_exact_tuple_and_precondition() -> Result<()> {
    let f = twice();
    let args = json!([40]);
    let expected = json!({"ok":42});
    let mut contracts = weak();
    let (covered, proved, deps) = goals(&f, &args, &expected, &contracts)?;
    assert!(covered && proved);
    assert_eq!(deps.len(), 2);
    assert_eq!(deps[0]["summary"], deps[1]["summary"]);
    assert!(!goals(&f, &args, &json!({"ok":41}), &contracts)?.1);
    contracts["inc"]["public"]["ir"]["function_cases"][1]["args"] = json!([42]);
    assert!(!goals(&f, &args, &expected, &contracts)?.0);
    contracts = weak();
    contracts["inc"]["public"]["ir"]["requires"] = json!([
        {"op":"<","args":[{"op":"variable","name":"x"},{"op":"literal","value":"41"}]}
    ]);
    assert!(!goals(&f, &args, &expected, &contracts)?.0);
    Ok(())
}

#[test]
fn guarded_error_alone_does_not_rule_out_a_success() -> Result<()> {
    let mut contracts = weak();
    let ir = &mut contracts["inc"]["public"]["ir"];
    ir["function_cases"] = json!([]);
    ir["errors"] = json!({"InvalidInput":[{"op":"literal","value":true}]});
    let f = twice();
    let expected = json!({"error":"InvalidInput"});
    let args = json!([40]);
    assert!(!goals(&f, &args, &expected, &contracts)?.0);
    contracts["inc"]["public"]["ir"]["ensures"] = json!([{"op":"literal","value":false}]);
    assert!(goals(&f, &args, &expected, &contracts)?.1);
    contracts["inc"]["public"]["ir"]["errors"]["ArithmeticOverflow"] = json!([]);
    assert!(!goals(&f, &args, &expected, &contracts)?.0);
    Ok(())
}

#[test]
fn neither_input_nor_summary_can_match_just_an_argument_prefix() {
    let f = twice();
    let expected = json!({"ok":42});
    let mut contracts = weak();
    assert!(goals(&f, &json!([40, 1]), &expected, &contracts).is_err());
    contracts["inc"]["public"]["ir"]["function_cases"][0]["args"] = json!([]);
    assert!(goals(&f, &json!([40]), &expected, &contracts).is_err());
}

#[test]
fn unproved_call_summaries_cannot_certify_or_refute_a_caller() {
    let mut rows = [
        json!({"status":"VERIFIED","dependencies":[{"callee":"a"}]}),
        json!({"status":"REFUTED","dependencies":[{"callee":"b"}]}),
        json!({"status":"REFUTED","dependencies":[]}),
    ];
    super::withhold_conditional(&mut rows);
    assert_eq!(rows[0]["status"], "UNKNOWN");
    assert_eq!(rows[1]["status"], "UNKNOWN");
    assert_eq!(rows[2]["status"], "REFUTED");
}

#[test]
fn local_array_writes_use_the_old_value_and_merge_only_outer_cells() -> Result<()> {
    let f = json!({"params":[["i","usize"],["b","bool"]],"body":[
        ["array","a","i8",[["i8",4],["i8",9]]],
        ["if",["var","b"],[
            ["store","a",["var","i"],["bin","+",["index","a",["var","i"]],["i8",1]]]
        ],[
            ["store","a",["usize",1],["index","a",["usize",0]]]
        ]],
        ["store","a",["usize",0],["bin","-",["index","a",["usize",1]],["index","a",["usize",0]]]],
        ["return",["index","a",["usize",0]]]
    ]});
    for (i, branch, expected) in [(0, true, 4), (1, true, 6), (0, false, 0), (1, false, 0)] {
        let args = json!([i, branch]);
        let (covered, verified, _) = goals(&f, &args, &json!({"ok":expected}), &json!({}))?;
        assert!(covered && verified);
        assert!(!goals(&f, &args, &json!({"ok":expected + 1}), &json!({}))?.1);
    }
    Ok(())
}

#[test]
fn local_array_bounds_are_mandatory_only_on_live_paths() -> Result<()> {
    let mut f = json!({"params":[["i","usize"],["read","bool"]],"body":[
        ["array","flags","bool",[["bool",true]]],
        ["return",["bin","&&",["var","read"],["index","flags",["var","i"]]]]
    ]});
    let yes = json!({"ok":true});
    let no = json!({"ok":false});
    let empty = json!({});
    assert!(goals(&f, &json!([0, true]), &yes, &empty)?.1);
    for i in [1, u64::MAX] {
        assert!(goals(&f, &json!([i, false]), &no, &empty)?.1);
        let (covered, proved, _) = goals(&f, &json!([i, true]), &yes, &empty)?;
        // Even though a one-element selection has a constant value, an
        // invalid index must not certify that value.
        assert!(!covered && !proved);
    }
    f["body"][1] = json!([
        "if",
        ["var", "read"],
        [["store", "flags", ["var", "i"], ["bool", false]]],
        []
    ]);
    f["body"]
        .as_array_mut()
        .unwrap()
        .push(json!(["return", ["index", "flags", ["usize", 0]]]));
    assert!(goals(&f, &json!([0, true]), &no, &empty)?.1);
    assert!(goals(&f, &json!([1, false]), &yes, &empty)?.1);
    assert!(!goals(&f, &json!([1, true]), &yes, &empty)?.0);
    Ok(())
}

#[test]
fn array_initializer_index_and_stored_value_preserve_error_order() -> Result<()> {
    let mut f = json!({"params":[],"body":[
        ["array","a","i8",[["i8",3]]],
        ["store","a",["bin","+",["usize",u64::MAX],["usize",1]],["bin","/",["i8",1],["i8",0]]],
        ["return",["i8",5]]
    ]});
    let args = json!([]);
    let empty = json!({});
    let overflow = json!({"error":"ArithmeticOverflow"});
    let zero = json!({"error":"DivisionByZero"});
    // The failed index expression exits before the bounds check or RHS.
    assert!(goals(&f, &args, &overflow, &empty)?.1);
    assert!(!goals(&f, &args, &zero, &empty)?.1);
    f["body"][1][2] = json!(["usize", 1]);
    assert!(!goals(&f, &args, &zero, &empty)?.0);
    f["body"][1][2] = json!(["usize", 0]);
    assert!(goals(&f, &args, &zero, &empty)?.1);
    f["body"][0][3][0] = json!(["bin", "+", ["i8", 127], ["i8", 1]]);
    assert!(goals(&f, &args, &overflow, &empty)?.1);
    assert!(!goals(&f, &args, &zero, &empty)?.1);
    Ok(())
}

#[test]
fn array_extents_types_and_lexical_scope_match_scalar_lowering() -> Result<()> {
    let entries = (0..256).map(|i| json!(["u8", i])).collect::<Vec<_>>();
    let f = json!({"params":[],"body":[
        ["array","a","u8",entries],
        ["return",["index","a",["usize",255]]]
    ]});
    let check = |subject: &Value| goals(subject, &json!([]), &json!({"ok":255}), &json!({}));
    assert!(check(&f)?.1);
    for entries in [vec![], vec![json!(["u8", 0]); 257], vec![json!(["i8", 0])]] {
        let mut malformed = f.clone();
        malformed["body"][0][3] = json!(entries);
        assert!(check(&malformed).is_err());
    }
    for malformed in [
        json!(["return", ["index", "a", ["u64", 0]]]),
        json!(["store", "a", ["usize", 0], ["i8", 0]]),
        json!(["return", ["index", "unknown", ["usize", 0]]]),
    ] {
        let mut subject = f.clone();
        subject["body"][1] = malformed;
        assert!(check(&subject).is_err());
    }
    let escaped = json!({"params":[],"body":[
        ["if",["bool",true],[["array","a","u8",[["u8",255]]]],[]],
        ["return",["index","a",["usize",0]]]
    ]});
    assert!(check(&escaped).is_err());
    Ok(())
}

#[test]
fn array_certificates_bind_even_an_unselected_store() -> Result<()> {
    let mut f = json!({"params":[["i","usize"]],"body":[
        ["array","a","u8",[["u8",3],["u8",4]]],
        ["if",["bool",false],[["store","a",["var","i"],["u8",5]]],[]],
        ["return",["index","a",["var","i"]]]
    ]});
    let tags = BTreeMap::new();
    let expected = json!({"ok":4});
    let contracts = json!({});
    let proof = |subject: &Value, i: usize| {
        let mut vc = Vc::new(&contracts, &tags, &expected)?;
        let (_, goal) = vc.generate(subject, &json!([i]))?;
        // Hold the outer hash fixed to test the internal query binding.
        vc.terms.certificate(goal, &"a".repeat(64))
    };
    let original = proof(&f, 1)?.unwrap();
    assert_eq!(proof(&f, 1)?.as_ref(), Some(&original));
    assert!(proof(&f, 0)?.is_none());
    assert!(proof(&f, 2)?.is_none());
    f["body"][1][2][0][3][1] = json!(6);
    assert_ne!(proof(&f, 1)?.unwrap(), original);
    Ok(())
}

#[test]
fn mixed_proof_plan_rejects_missing_and_circular_required_evidence() -> Result<()> {
    let mut program = json!({
        "a":{"record_case":{"calls":[["b","pb"]]}},
        "b":{"record_case":{"calls":[["a","pa"]]}}
    });
    let jobs = [
        json!({"role":"required","alias":"a","implementation_hash":"a","contract_hash":"pa",
            "context":{"caller_impl_hash":"b"}}),
        json!({"role":"required","alias":"b","implementation_hash":"b","contract_hash":"pb",
            "context":{"caller_impl_hash":"a"}}),
    ];
    let plan = super::providers::plan;
    assert!(plan(&jobs, program.as_object().unwrap()).is_err());
    assert!(plan(&jobs[..1], program.as_object().unwrap()).is_err());
    program["b"] = json!({});
    assert_eq!(plan(&jobs, program.as_object().unwrap())?.order, [1, 0]);
    Ok(())
}
