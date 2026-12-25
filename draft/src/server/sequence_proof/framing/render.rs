//! Check the two append transducers on normal return. Each owned vector
//! starts at the caller's prefix. The only writes are the append operations
//! checked here. Allocation and the result of the UTF-8 scan are premises.
use super::{classification::require, *};
fn list(v: &Value) -> Result<&[Value]> {
    Ok(v.as_array().ok_or_else(unsupported)?.as_slice())
}
fn var(i: u32) -> Value {
    json!({"kind":"binding","id":i})
}
fn init(s: &Value, i: u32) -> Result<&Value> {
    require(s["kind"] == "let" && s["id"] == i)?;
    Ok(&s["initializer"])
}
fn assign(s: &Value, i: u32) -> Result<&Value> {
    require(s["kind"] == "assign" && s["place"] == json!({"kind":"local","id":i}))?;
    Ok(&s["value"])
}
fn append<'a>(s: &'a Value, owner: u32, op: &str) -> Result<&'a Value> {
    let v = &s["value"];
    require(
        s["kind"] == "discard"
            && v["kind"] == "package_call"
            && v["reference"]["qualified_interface"] == op
            && list(&v["arguments"])?.len() == 2
            && v["arguments"][0] == var(owner),
    )?;
    Ok(&v["arguments"][1])
}
fn done(s: &Value, i: u32) -> Result<()> {
    require(s["kind"] == "return" && s["value"] == var(i))
}
fn stop(s: &Value) -> Result<String> {
    require(
        s["kind"] == "if"
            && s["else_branch"] == json!([])
            && list(&s["then_branch"])?.len() == 1
            && s["then_branch"][0]["kind"] == "break",
    )?;
    expression(&s["condition"])
}
fn division(v: &Value, op: &str) -> Result<String> {
    require(
        v["kind"] == "checked_arithmetic"
            && v["operator"] == op
            && v["left"] == var(4)
            && v["right"]["kind"] == "integer",
    )?;
    let d = expression(&v["right"])?;
    require(d != "0")?;
    Ok(format!(
        "({} x4 {d})",
        if op == "divide" { "div" } else { "mod" }
    ))
}
// Before digit k, x4 is the magnitude divided by 10^k. Stack slots
// 0..k contain the corresponding low digits in least significant order.
// Pop decrements before reading, so each digit is emitted exactly once.
pub(super) fn decimal(s: &[Value]) -> Result<String> {
    prefix(s, 2, false)?;
    let [copy, choose, magnitude, sign, stack, count, write, read, end] = s else {
        return Err(unsupported());
    };
    init(copy, 3)?;
    done(end, 3)?;
    let [yes] = list(&choose["then_branch"])? else {
        return Err(unsupported());
    };
    let [no] = list(&choose["else_branch"])? else {
        return Err(unsupported());
    };
    let shift = &yes["initializer"];
    require(
        choose["kind"] == "if"
            && choose["condition"] == var(1)
            && yes["kind"] == "temp_let"
            && no["kind"] == "temp_let"
            && yes["id"] == no["id"]
            && no["initializer"] == var(0)
            && shift["kind"] == "word_shift"
            && shift["left_shift"] == false
            && shift["operand"] == var(0)
            && shift["count"] == 1
            && init(magnitude, 4)?
                == &var(yes["id"]
                    .as_u64()
                    .and_then(|i| i.try_into().ok())
                    .ok_or_else(unsupported)?),
    )?;
    let [minus, increment] = list(&sign["then_branch"])? else {
        return Err(unsupported());
    };
    let cond = &sign["condition"];
    let mask = &cond["right"]["left"];
    require(
        sign["kind"] == "if"
            && sign["else_branch"] == json!([])
            && cond["kind"] == "logical_and"
            && cond["left"] == var(1)
            && cond["right"]["kind"] == "compare"
            && cond["right"]["operator"] == "not_equal"
            && mask["kind"] == "bitwise_and"
            && mask["left"] == var(0)
            && expression(&mask["right"])? == "1",
    )?;
    let test = expression(&cond["right"]["right"])?;
    let dash = expression(append(minus, 3, "stdlib.push_value")?)?;
    let plus = expression(assign(increment, 4)?)?;
    let array = init(stack, 5)?;
    require(
        array["kind"] == "array_literal"
            && list(&array["elements"])?.len() == 20
            && list(&array["elements"])?
                .iter()
                .all(|e| e["kind"] == "integer")
            && expression(init(count, 6)?)? == "0"
            && write["kind"] == "loop"
            && read["kind"] == "loop",
    )?;
    let [store, step, quot, exit] = list(&write["body"])? else {
        return Err(unsupported());
    };
    let [empty, pop, emit] = list(&read["body"])? else {
        return Err(unsupported());
    };
    require(
        store["kind"] == "assign"
            && store["place"] == json!({"kind":"element","base":var(5),"index":var(6)})
            && append(emit, 3, "stdlib.push_value")?
                == &json!({"kind":"index","base":var(5),"index":var(6)}),
    )?;
    let add = &store["value"];
    let cast = &add["right"];
    require(
        add["kind"] == "checked_arithmetic"
            && add["operator"] == "add"
            && cast["kind"] == "integer_conversion"
            && cast["source"] == "u64"
            && cast["target"] == "u8"
            && cast["mode"] == "proof",
    )?;
    let ascii = expression(&add["left"])?;
    let remainder = division(&cast["operand"], "remainder")?;
    let quotient = division(assign(quot, 4)?, "divide")?;
    let next = expression(assign(step, 6)?)?;
    let decrement = assign(pop, 6)?;
    require(
        decrement["kind"] == "checked_arithmetic"
            && decrement["operator"] == "subtract"
            && decrement["left"] == var(6),
    )?;
    let dec = expression(&decrement["right"])?;
    let exit = stop(exit)?;
    let empty = stop(empty)?;
    // Instantiate the exact bound at each of the 20 possible write depths.
    let bounds = (0..20)
        .map(|k| format!("(and (= x6 {k}) (<= x4 {}))", u64::MAX / 10u64.pow(k)))
        .collect::<String>();
    Ok(format!(
        "(declare-const x0 Int)(declare-const x1 Bool)
 (declare-const x4 Int)(declare-const x6 Int)
 (assert (<= 0 x0 18446744073709551615))
 (assert (and (>= x4 0) (or {bounds})))
 (define-fun negative () Bool (and x1 (distinct (mod x0 2) {test})))
 (define-fun start ((x4 Int)) Int (ite negative {plus} x4))
 (define-fun finish ((x4 Int)) Bool {exit})
 (assert (or (distinct negative (and x1 (= 1 (mod x0 2))))
 (distinct {dash} 45)
 (distinct (start (ite x1 (div x0 2) x0)) (ite x1 (div (+ x0 1) 2) x0))
 (distinct {remainder} (mod x4 10))
 (distinct (+ {ascii} {remainder}) (+ 48 (mod x4 10)))
 (distinct {quotient} (div x4 10)) (distinct {next} (+ x6 1))
 (distinct (finish {quotient}) (= {quotient} 0))
 (and (= x6 19) (not (finish {quotient})))
 (distinct {empty} (= x6 0)) (distinct {dec} 1)))\n"
    ))
}
fn byte(v: &Value) -> Result<u8> {
    expression(v)?.parse().map_err(|_| unsupported())
}
fn lookup(v: &Value, b: u8, table: &[Value]) -> Result<u8> {
    if v["kind"] == "integer" {
        return byte(v);
    }
    let cast = &v["index"];
    require(
        v["kind"] == "index"
            && v["base"] == var(3)
            && cast["kind"] == "integer_conversion"
            && cast["mode"] == "proof"
            && cast["source"] == "u8"
            && cast["target"] == "usize",
    )?;
    let x = &cast["operand"];
    let i = match x["kind"].as_str() {
        Some("word_shift") if x["operand"] == var(5) && x["left_shift"] == false => b
            .checked_shr(
                x["count"]
                    .as_u64()
                    .and_then(|v| v.try_into().ok())
                    .ok_or_else(unsupported)?,
            )
            .ok_or_else(unsupported)?,
        Some("bitwise_and") if x["left"] == var(5) => b & byte(&x["right"])?,
        _ => return Err(unsupported()),
    };
    byte(table.get(i as usize).ok_or_else(unsupported)?)
}
fn escaped(arms: &[Value], b: u8, table: &[Value]) -> Result<Vec<u8>> {
    for a in arms {
        let p = &a["pattern"];
        match p["kind"].as_str(){
 Some("wildcard")=>{},
 Some("byte_ranges")=>if !list(&p["ranges"])?.iter().any(|r|matches!((r["start"].as_u64(),r["end"].as_u64()),(Some(l),Some(h)) if (l..=h).contains(&(b as u64)))){continue},
 _=>return Err(unsupported())
 }
        return match list(&a["statements"])? {
            [s] if append(s, 2, "stdlib.push_value").is_ok() => {
                let arg = append(s, 2, "stdlib.push_value")?;
                Ok(vec![if arg == &var(5) { b } else { byte(arg)? }])
            }
            [s] => {
                let arg = append(s, 2, "stdlib.extend_from_slice")?;
                require(arg["kind"] == "byte_string")?;
                serde_json::from_value(arg["bytes"].clone()).map_err(|_| unsupported())
            }
            [digits, slice, s] => {
                let array = init(digits, 6)?;
                let range = init(slice, 7)?;
                require(
                    array["kind"] == "array_literal"
                        && range["kind"] == "range_slice"
                        && range["base"] == var(6)
                        && expression(&range["start"])? == "0"
                        && range.get("end").is_none()
                        && append(s, 2, "stdlib.extend_from_slice")? == &var(7),
                )?;
                list(&array["elements"])?
                    .iter()
                    .map(|e| lookup(e, b, table))
                    .collect()
            }
            _ => Err(unsupported()),
        };
    }
    Err(unsupported())
}
fn specification(b: u8) -> Vec<u8> {
    match b {
        8 => br"\b".to_vec(),
        9 => br"\t".to_vec(),
        10 => br"\n".to_vec(),
        12 => br"\f".to_vec(),
        13 => br"\r".to_vec(),
        34 | 92 => vec![92, b],
        0..=31 => format!("\\u{b:04x}").into_bytes(),
        _ => vec![b],
    }
}
// At the loop head the vector is prefix ++ quote ++ escape(input[..i]).
// First-match interpretation checks the exact append for every possible
// current byte, including overlapping control-character ranges.
pub(super) fn string(s: &[Value]) -> Result<String> {
    prefix(s, 1, true)?;
    let [copy, guard, open, hex, start, cycle, close, end] = s else {
        return Err(unsupported());
    };
    init(copy, 2)?;
    let test = &guard["condition"];
    let call = &test["operand"];
    require(
        guard["kind"] == "if"
            && test["kind"] == "logical_not"
            && call["kind"] == "direct_call"
            && call["arguments"] == json!([var(0)])
            && guard["else_branch"] == json!([])
            && list(&guard["then_branch"])?.len() == 1
            && guard["then_branch"][0]["kind"] == "return"
            && guard["then_branch"][0]["value"]["arguments"][0]["bytes"] == json!([]),
    )?;
    let quote = |s| byte(append(s, 2, "stdlib.push_value")?);
    require(
        quote(open)? == 34
            && quote(close)? == 34
            && cycle["kind"] == "while"
            && expression(init(start, 4)?)? == "0",
    )?;
    done(end, 2)?;
    let array = init(hex, 3)?;
    require(array["kind"] == "array_literal")?;
    let table = list(&array["elements"])?;
    let [load, m, step] = list(&cycle["body"])? else {
        return Err(unsupported());
    };
    require(
        init(load, 5)? == &json!({"kind":"index","base":var(0),"index":var(4)})
            && m["kind"] == "match"
            && m["scrutinee"] == var(5),
    )?;
    let arms = list(&m["arms"])?;
    let mut mismatch = String::new();
    for b in 0..=255 {
        let actual = escaped(arms, b, table)?;
        let expected = specification(b);
        if actual != expected {
            // Keep a concrete byte witness in the solver query.
            mismatch.push_str(&format!(
                "(and (= input {b}) (distinct {} {}))",
                bytes(&actual),
                bytes(&expected)
            ));
            break;
        }
    }
    let cond = expression(&cycle["condition"])?;
    let next = expression(assign(step, 4)?)?;
    Ok(format!("(declare-const n Int)(declare-const x4 Int)
 (declare-const input Int)(assert (<= 0 x4 n))
 (assert (or {mismatch} (distinct {cond} (< x4 n)) (and {cond} (or (distinct {next} (+ x4 1)) (> {next} n)))))\n"))
}
