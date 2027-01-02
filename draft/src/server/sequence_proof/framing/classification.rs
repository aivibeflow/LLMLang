//! Complete classification of the length header and the two ASCII languages.
use super::*;
pub(super) fn require(b: bool) -> Result<()> {
    if b {
        Ok(())
    } else {
        Err(unsupported())
    }
}
pub(super) fn guard_exit(s: &Value, output: &str) -> Result<()> {
    require(
        s["kind"] == "if"
            && s["else_branch"] == json!([])
            && s["then_branch"].as_array().is_some_and(|a| a.len() == 1)
            && s["then_branch"][0]["kind"] == "return"
            && expression(&s["then_branch"][0]["value"])? == output,
    )
}

// At the head of iteration i all bytes before i satisfy the class.
// The only rejecting edge in the loop is the current byte check. A
// successful iteration advances by one and touches no other state.
pub(super) fn scan(stmts: &[Value], name: bool) -> Result<String> {
    let (length, body, valid, allowed) = if name {
        let (len, body) = stmts.split_first().ok_or_else(unsupported)?;
        require(len["kind"] == "let" && expression(&len["initializer"])? == "n" && len["id"] == 2)?;
        ("(define-fun x2 () Int n)\n(declare-const x1 Bool)",body,"(<= 1 n 64)",
 "(or (<= 65 byte 90) (and x1 (<= 97 byte 122)) (= byte 95) (and (> i 0) (<= 48 byte 57)))")
    } else {
        (
            "",
            stmts,
            "(= n 64)",
            "(or (<= 48 byte 57) (<= 97 byte 102))",
        )
    };
    let [guard, start, cycle, end] = body else {
        return Err(unsupported());
    };
    guard_exit(guard, "false")?;
    let id = start["id"].as_u64().ok_or_else(unsupported)?;
    require(
        start["kind"] == "let"
            && cycle["kind"] == "while"
            && end["kind"] == "return"
            && expression(&end["value"])? == "true",
    )?;
    let [load, test, step] = cycle["body"].as_array().ok_or_else(unsupported)?.as_slice() else {
        return Err(unsupported());
    };
    let current = load["id"].as_u64().ok_or_else(unsupported)?;
    require(
        load["kind"] == "let"
            && load["initializer"]["kind"] == "index"
            && load["initializer"]["base"] == json!({"kind":"binding","id":0})
            && expression(&load["initializer"]["index"])? == format!("x{id}")
            && step["kind"] == "assign"
            && step["place"] == json!({"kind":"local","id":id}),
    )?;
    guard_exit(test, "false")?;
    let initial = expression(&start["initializer"])?;
    let failure = expression(&guard["condition"])?;
    let enter = expression(&cycle["condition"])?;
    let reject = expression(&test["condition"])?;
    let next = expression(&step["value"])?;
    Ok(format!(
        "(declare-const n Int)
(declare-const i Int)
(declare-const byte Int)
{length}
(define-fun x{id} () Int i)
(define-fun x{current} () Int byte)
(assert (and (>= n 0) (<= 0 i n) (<= 0 byte 255)))
(assert (or (distinct (not {failure}) {valid})
 (and {valid} (or (distinct {initial} 0)
 (distinct {enter} (< i n))
 (and {enter} (or (distinct {next} (+ i 1)) (distinct (not {reject}) {allowed})))))))
"
    ))
}

// The source's unsigned operations are evaluated as bit vectors. The
// independent specification concatenates the bytes in little-endian order.
fn word(e: &Value) -> Result<String> {
    let x = || word(&e["left"]);
    let y = || word(&e["right"]);
    Ok(match e["kind"].as_str() {
        Some("binding") => expression(e)?,
        Some("integer") => format!("(_ bv{} 64)", expression(e)?),
        Some("word_cast") if e["source"] == "u8" && e["target"] == "u64" => {
            let v = &e["operand"];
            require(
                v["kind"] == "index"
                    && v["base"] == json!({"kind":"binding","id":0})
                    && v["index"]["kind"] == "integer",
            )?;
            let n = expression(&v["index"])?
                .parse::<u8>()
                .map_err(|_| unsupported())?;
            require(n < 40)?;
            format!("((_ zero_extend 56) b{n})")
        }
        Some("word_shift") if e["left_shift"] == true => format!(
            "(bvshl {} (_ bv{} 64))",
            word(&e["operand"])?,
            e["count"].as_u64().ok_or_else(unsupported)?
        ),
        Some("bitwise_or") => format!("(bvor {} {})", x()?, y()?),
        Some("logical_or") => format!("(or {} {})", x()?, y()?),
        Some("compare") => {
            let cmp = match e["operator"].as_str() {
                Some("greater") => "bvugt",
                Some("equal") => "=",
                _ => return Err(unsupported()),
            };
            format!("({cmp} {} {})", x()?, y()?)
        }
        _ => return Err(unsupported()),
    })
}

pub(super) fn header(stmts: &[Value]) -> Result<String> {
    let [len, a, b, guard, ret] = stmts else {
        return Err(unsupported());
    };
    guard_exit(len, "0")?;
    guard_exit(guard, "0")?;
    require(
        a["kind"] == "let"
            && b["kind"] == "let"
            && ret["kind"] == "return"
            && a["id"] == 1
            && b["id"] == 2,
    )?;
    let vars = (0..40)
        .map(|i| format!("(declare-const b{i} (_ BitVec 8))\n"))
        .collect::<String>();
    let invalid = expression(&len["condition"])?;
    let x = word(&a["initializer"])?;
    let y = word(&b["initializer"])?;
    let refused = word(&guard["condition"])?;
    let result = word(&ret["value"])?;
    Ok(format!(
        "{vars}(declare-const n Int)
(define-fun x1 () (_ BitVec 64) {x})
(define-fun x2 () (_ BitVec 64) {y})
(define-fun compressed () (_ BitVec 32) (concat b3 b2 b1 b0))
(define-fun raw () (_ BitVec 32) (concat b7 b6 b5 b4))
(define-fun valid () Bool (and (= n 40) (bvugt compressed (_ bv0 32))
 (bvule compressed (_ bv1052704 32)) (bvugt raw (_ bv0 32)) (bvule raw (_ bv1048576 32))))
(assert (>= n 0))
(assert (or (distinct {invalid} (distinct n 40))
 (distinct (ite (or {invalid} {refused}) (_ bv0 64) {result})
           (ite valid (concat raw compressed) (_ bv0 64)))))
"
    ))
}

#[test]
#[ignore = "requires Z3"]
fn successful_classification_counterexamples() {
    use llmlang_spg::named_function_text::{framing_header_body, framing_scan_body};
    use std::time::{Duration, Instant};
    fn change(v: &mut Value, old: &str, new: &str) -> bool {
        if v["kind"] == "integer" && v["value"] == old {
            v["value"] = json!(new);
            return true;
        }
        match v {
            Value::Object(o) => o.values_mut().any(|v| change(v, old, new)),
            Value::Array(a) => a.iter_mut().any(|v| change(v, old, new)),
            _ => false,
        }
    }
    let mut solver = Solver::spawn().unwrap();
    let mut scanner = json!(llmlang_spg::canonical_ast::framing_utf8::scan());
    let arms = scanner["statements"][2]["body"][5]["arms"]
        .as_array_mut()
        .unwrap();
    let mut invalid = arms[0].clone();
    invalid["pattern"]["ranges"][0] = json!({"start": 193, "end": 193});
    assert!(change(&mut invalid, "1", "0"));
    arms.insert(0, invalid);
    let wrong = json!({"canonical_body":{"body":scanner}});
    assert!(conditions(&wrong, "utf8_bytes()").is_err());
    for (body, rule, before, after) in [
        (
            framing_header_body(),
            "frame_header_le()",
            "1052704",
            "1052703",
        ),
        (framing_scan_body(false), "lower_hex_key()", "102", "101"),
        (framing_scan_body(true), "identifier_bytes()", "90", "89"),
        (
            llmlang_spg::canonical_ast::framing_utf8::scan(),
            "utf8_bytes()",
            "160",
            "159",
        ),
        (
            llmlang_spg::canonical_ast::framing_utf8::scan(),
            "utf8_bytes()",
            "143",
            "144",
        ),
        (
            llmlang_spg::canonical_ast::framing_utf8::scan(),
            "utf8_bytes()",
            "191",
            "192",
        ),
    ] {
        let mut row = json!({"canonical_body":{"body":body}});
        for wrong in [false, true] {
            if wrong {
                assert!(change(&mut row, before, after))
            }
            let script = conditions(&row, rule).unwrap();
            let result = solver
                .check(&script, &[], false, Instant::now() + Duration::from_secs(5))
                .unwrap();
            assert!(
                matches!(
                    (wrong, result),
                    (true, Outcome::Sat(_)) | (false, Outcome::Unsat(_))
                ),
                "{rule}"
            );
        }
    }
}

// shared_byte_order::checked_row verifies the comparator, call and exact
// loop structure. In a sorted table any matching index survives every
// interval update. The equal edge returns a witness even without sorting.
pub(super) fn binary(stmts: &[Value]) -> Result<String> {
    let [low, high, cycle, end] = stmts else {
        return Err(unsupported());
    };
    let [middle, start, cmp, split] = cycle["body"].as_array().ok_or_else(unsupported)?.as_slice()
    else {
        return Err(unsupported());
    };
    let args = &cmp["initializer"]["arguments"];
    let pos = &split["else_branch"][0];
    let a = &split["then_branch"][0];
    let b = &pos["then_branch"][0];
    require(
        args[0]["kind"] == "range_slice"
            && expression(&args[0]["base"])? == "x0"
            && expression(&args[1])? == "x1"
            && a["place"]["id"] == 2
            && b["place"]["id"] == 3
            && end["kind"] == "return"
            && pos["else_branch"][0]["kind"] == "return",
    )?;
    let initial = expression(&low["initializer"])?;
    let bound = expression(&high["initializer"])?;
    let more = expression(&cycle["condition"])?;
    let mid = expression(&middle["initializer"])?;
    let offset = expression(&start["initializer"])?;
    let left = expression(&args[0]["start"])?;
    let right = expression(&args[0]["end"])?;
    let lt = expression(&split["condition"])?;
    let gt = expression(&pos["condition"])?;
    let advance = expression(&a["value"])?;
    let shrink = expression(&b["value"])?;
    let found = expression(&pos["else_branch"][0]["value"])?;
    let miss = expression(&end["value"])?;
    Ok(format!("(declare-const n Int)(declare-const x2 Int)(declare-const x3 Int)
(declare-const x6 Int)(declare-const hit Int)
(define-fun x4 () Int {mid})(define-fun x5 () Int {offset})
(assert (<= 0 x2 x3 (div n 64)))
(assert (or (distinct {initial} 0) (distinct {bound} (div n 64)) {miss}
(distinct {more} (< x2 x3))
(and {more} (or (not (and (<= x2 x4) (< x4 x3) (= {left} (* 64 x4)) (= {right} (+ {left} 64)) (<= {right} n)))
(distinct {lt} (< x6 0)) (distinct {gt} (> x6 0)) (not {found})
(and {lt} (or (not (< x2 {advance} (+ x3 1))) (and (< x4 hit x3) (< hit {advance}))))
(and {gt} (or (not (and (<= x2 {shrink}) (< {shrink} x3))) (and (<= x2 hit) (< hit x4) (>= hit {shrink}))))))))\n"))
}
