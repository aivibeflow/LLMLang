//! RFC 3629. The outer cursor splits a valid prefix from unread bytes.
//! The inner loop is bounded by the lead width and consumes exactly
//! the continuation bytes. All code point restrictions are determined
//! by the first two bytes. Unread suffixes are arbitrary.
use super::*;
use classification::require;
fn read(s: &Value, id: u64) -> Result<()> {
    require(
        s["kind"] == "let"
            && s["id"] == id
            && s["initializer"]
                == json!({
 "kind":"index","base":{"kind":"binding","id":0},"index":{"kind":"binding","id":2}}),
    )
}
fn action(s: &Value, op: &str) -> Result<String> {
    require(
        s["kind"] == "if"
            && s["else_branch"] == json!([])
            && s["then_branch"] == json!([{"kind":op}]),
    )?;
    expression(&s["condition"])
}
fn assign(s: &Value, id: u64) -> Result<String> {
    require(s["kind"] == "assign" && s["place"] == json!({"kind":"local","id":id}))?;
    expression(&s["value"])
}
fn init(s: &Value, id: u64) -> Result<String> {
    require(s["kind"] == "let" && s["id"] == id)?;
    expression(&s["initializer"])
}
pub(super) fn scan(stmts: &[Value]) -> Result<String> {
    let [len, start, outer, ok] = stmts else {
        return Err(unsupported());
    };
    require(outer["kind"] == "loop" && ok["kind"] == "return")?;
    let [stop, lead, advance, ascii, init_width, select, short, first, scalar, end, inner] =
        outer["body"].as_array().ok_or_else(unsupported)?.as_slice()
    else {
        return Err(unsupported());
    };
    require(
        select["kind"] == "match"
            && expression(&select["scrutinee"])? == "x3"
            && inner["kind"] == "while",
    )?;
    let [byte, bad, step] = inner["body"].as_array().ok_or_else(unsupported)?.as_slice() else {
        return Err(unsupported());
    };
    read(lead, 3)?;
    read(first, 5)?;
    read(byte, 7)?;
    let (fallback, arms) = select["arms"]
        .as_array()
        .ok_or_else(unsupported)?
        .split_last()
        .ok_or_else(unsupported)?;
    require(
        fallback["pattern"]["kind"] == "wildcard"
            && fallback["statements"]
                == json!([{"kind":"return","value":{"kind":"bool","value":false}}]),
    )?;
    let mut width = "0".to_owned();
    for arm in arms.iter().rev() {
        let [range] = arm["pattern"]["ranges"]
            .as_array()
            .ok_or_else(unsupported)?
            .as_slice()
        else {
            return Err(unsupported());
        };
        let [set] = arm["statements"]
            .as_array()
            .ok_or_else(unsupported)?
            .as_slice()
        else {
            return Err(unsupported());
        };
        require(arm["pattern"]["kind"] == "byte_ranges")?;
        let a = range["start"].as_u64().ok_or_else(unsupported)?;
        let b = range["end"].as_u64().ok_or_else(unsupported)?;
        // Zero in the width expression denotes the rejecting wildcard.
        // A matched invalid lead assigning zero would continue instead.
        require(194 <= a && a <= b && b <= 244)?;
        width = format!("(ite (<= {a} x3 {b}) {} {width})", assign(set, 4)?);
    }
    for guard in [short, scalar, bad] {
        classification::guard_exit(guard, "false")?
    }
    let n = init(len, 1)?;
    let zero = init(start, 2)?;
    let done = action(stop, "break")?;
    let next = assign(advance, 2)?;
    let single = action(ascii, "continue")?;
    let clear = init(init_width, 4)?;
    let enough = expression(&short["condition"])?;
    let excluded = expression(&scalar["condition"])?;
    let bound = init(end, 6)?;
    let more = expression(&inner["condition"])?;
    let reject = expression(&bad["condition"])?;
    let inc = assign(step, 2)?;
    let success = expression(&ok["value"])?;
    Ok(format!(
        "(declare-const n Int)(declare-const x1 Int)(declare-const x2 Int)
(declare-const x3 Int)(declare-const x4 Int)(declare-const x5 Int)
(declare-const x6 Int)(declare-const x7 Int)
(assert (and (<= 0 x2 x1) (<= 0 x3 255) (<= 0 x4 3) (<= 0 x5 255) (<= 0 x7 255)))
(define-fun tail () Int (ite (<= 194 x3 223) 1 (ite (<= 224 x3 239) 2 (ite (<= 240 x3 244) 3 0))))
(define-fun canonical () Bool (and (=> (= x3 224) (>= x5 160)) (=> (= x3 237) (< x5 160))
 (=> (= x3 240) (>= x5 144)) (=> (= x3 244) (< x5 144))))
(assert (or (distinct {n} n) (distinct {zero} 0) (distinct {done} (= x1 x2))
 (distinct {next} (+ x2 1)) (distinct {single} (< x3 128)) (distinct {clear} 0)
 (distinct {width} tail) (distinct {enough} (> (+ x2 x4) x1))
 (distinct {excluded} (not canonical)) (distinct {bound} (+ x2 x4))
 (distinct {more} (< x2 x6)) (distinct {reject} (not (<= 128 x7 191)))
 (distinct {inc} (+ x2 1)) (not {success})
 (and (< x2 x6) (<= x6 x1) (not (<= 1 (- {inc} x2) (- x6 x2))))))\n"
    ))
}
