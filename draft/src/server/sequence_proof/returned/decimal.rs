//! Conditional transfer for the two closed decimal emitter projections.
//! The scanner consumes a token or returns n+1. The decimal reader writes
//! four big-endian bytes only on success. All calls use the same scanner.
use super::*;

fn number(x: &Value) -> Result<usize> {
    require(x["kind"] == "integer")?;
    x["value"]
        .as_str()
        .ok_or_else(invalid)?
        .parse()
        .map_err(|_| invalid())
}
fn literal(x: &Value) -> Result<Vec<u8>> {
    let b: Vec<u8> = serde_json::from_value(x["bytes"].clone())?;
    require(x["kind"] == "byte_string" && x["length"] == b.len())?;
    Ok(b)
}
fn bind(id: usize) -> Value {
    json!({"kind":"binding","id":id})
}
fn array(x: &Value) -> Result<&[Value]> {
    x.as_array().map(Vec::as_slice).ok_or_else(invalid)
}
fn call(expr: &Value, record: &Value, provider: usize, start: &Value) -> Result<()> {
    require(
        expr["kind"] == "direct_call"
            && expr["reference"]["impl_hash"] == record["parsers"][provider][0]
            && expr["arguments"][0] == bind(0)
            && expr["arguments"][1] == *start
            && expr["signature"]["argument_roles"][2]
                == if provider == 1 { "exclusive" } else { "shared" },
    )
}

// Unroll only the typed two-iteration guard. Retain each actual scanner
// operand and destination in execution order, including the final empty scan.
fn offset(s: &[Value], record: &Value) -> Result<Vec<Value>> {
    let lp = &s[5];
    let body = array(&lp["body"])?;
    require(
        body.len() == 9
            && number(&s[4]["initializer"])? == 0
            && lp["condition"]["left"] == bind(5)
            && number(&lp["condition"]["right"])? == 2
            && number(&body[8]["value"]["right"])? == 1
            && number(&body[1]["condition"]["right"])? == 0,
    )?;
    let mut calls = vec![&s[3]["initializer"]];
    for which in ["then_branch", "else_branch"] {
        calls.push(&body[0]["value"]);
        calls.extend(
            array(&body[1][which])?
                .iter()
                .chain(&body[2..8])
                .map(|st| &st["value"]),
        );
    }
    calls.extend(s[6..15].iter().map(|st| &st["value"]));
    let mut dest = vec![];
    let mut steps = vec![];
    for (i, x) in calls.into_iter().enumerate() {
        let start = if i == 0 {
            require(number(&x["arguments"][1])? == 0)?;
            x["arguments"][1].clone()
        } else {
            bind(4)
        };
        let operand = &x["arguments"][2];
        if operand["kind"] == "binding" {
            call(x, record, 1, &start)?;
            dest.push(operand["id"].clone());
            steps.push(json!({"decimal":operand["id"]}));
        } else {
            call(x, record, 0, &start)?;
            steps.push(json!({"scan":literal(operand)?}));
        }
    }
    require(json!(dest) == json!([1, 2, 3]) && steps.last() == Some(&json!({"scan":[]})))?;
    Ok(steps)
}

fn read(s: &[Value], record: &Value) -> Result<Vec<Value>> {
    let table = array(&s[0]["initializer"]["elements"])?;
    let branch = &s[6]["body"][1];
    let at = &branch["then_branch"];
    let marker = literal(&branch["condition"]["right"])?;
    call(&at[0]["initializer"], record, 0, &bind(3))?;
    require(literal(&at[0]["initializer"]["arguments"][2])? == b"-")?;
    call(&at[5]["value"], record, 1, &bind(10))?;
    require(
        at[5]["value"]["arguments"][2] == bind(11)
            && at[8]["value"] == bind(11)
            && at[7]["condition"]["left"] == bind(6)
            && at[7]["condition"]["right"]["operator"] == "not_equal",
    )?;
    call(&branch["else_branch"][0]["value"], record, 0, &bind(3))?;
    let mut steps = vec![];
    let mut seen = 0;
    for entry in table {
        let token = literal(&entry["base"])?;
        steps.push(if token == marker {
            seen += 1;
            json!({"signed":seen})
        } else {
            json!({"scan":token})
        });
    }
    require(seen == 2 && steps.last() == Some(&json!({"scan":[]})))?;
    Ok(steps)
}

// Each [binding, index] is an arbitrary octet of a successful operand.
// Constants and array reads follow the actual canonical call arguments.
// The independently regenerated frame VC checks opcode order and length.
fn frame(s: &[Value], start: usize, record: &Value) -> Result<Value> {
    let owner = bind(s[start]["id"].as_u64().ok_or_else(invalid)? as usize);
    let mut bytes = vec![];
    let mut steps = vec![];
    let paths = array(&record["sites"])?;
    let rejected = if start == 8 { 3 } else { 1 };
    for (i, stmt) in s[start..s.len() - 1].iter().enumerate() {
        let arg = if i == 0 {
            &stmt["initializer"]["arguments"][0]
        } else {
            require(stmt["value"]["arguments"][0] == owner)?;
            &stmt["value"]["arguments"][1]
        };
        let before = bytes.len();
        if arg["kind"] == "byte_string" {
            bytes.extend(literal(arg)?.into_iter().map(Value::from));
        } else {
            for e in array(&arg["elements"])? {
                if e["kind"] == "integer" {
                    bytes.push(json!(number(e)?));
                } else {
                    let index = number(&e["index"])?;
                    require(e["kind"] == "index" && index < 4)?;
                    bytes.push(json!([e["base"]["id"], index]));
                }
            }
        }
        steps.push(json!([i + rejected, before, bytes.len()]));
    }
    require(
        paths.len() == steps.len() + rejected && s.last().ok_or_else(invalid)?["value"] == owner,
    )?;
    Ok(json!({"returned":bytes,"steps":steps,"early_empty_sites":rejected}))
}

// Under the selected decimal postcondition the old bytes either stay
// zero on failure or represent a magnitude <= I32::MAX. I64 subtraction
// and narrowing to the low 32 bits implement two's complement, including -0.
const SIGN: &str = r#"
(declare-const a (_ BitVec 32))(declare-const b (_ BitVec 32))
(declare-const negA Bool)(declare-const negB Bool)
(assert (and (bvule a #x7fffffff) (bvule b #x7fffffff)))
(define-fun widen ((x (_ BitVec 8))) (_ BitVec 64) ((_ zero_extend 56) x))
(define-fun packed ((x (_ BitVec 32))) (_ BitVec 64)
 (bvor (bvshl (widen ((_ extract 31 24) x)) (_ bv24 64))
       (bvshl (widen ((_ extract 23 16) x)) (_ bv16 64))
       (bvshl (widen ((_ extract 15 8) x)) (_ bv8 64))
       (widen ((_ extract 7 0) x))))
(define-fun actual ((x (_ BitVec 32)) (neg Bool)) (_ BitVec 32)
 (ite neg ((_ extract 31 0) (bvsub (_ bv0 64) (packed x))) x))
(define-fun signed64 ((x (_ BitVec 32)) (neg Bool)) (_ BitVec 64)
 (ite neg (bvneg ((_ zero_extend 32) x)) ((_ zero_extend 32) x)))
(define-fun split ((x (_ BitVec 32))) (_ BitVec 32)
 (concat ((_ extract 31 24) x) ((_ extract 23 16) x) ((_ extract 15 8) x) ((_ extract 7 0) x)))
(assert (not (and (= (packed a) ((_ zero_extend 32) a))
 (= ((_ sign_extend 32) (split (actual b negB))) (signed64 b negB))
 (= (= (split (actual a negA)) (split (actual b negB))) (= (signed64 a negA) (signed64 b negB))))))
"#;

// In the offset chain a failed scan poisons subsequent calls. A decimal
// from that sentinel has first=n+1, takes no digit and rejects. The read
// loop exits on each failed request (a minus probe is optional).
const CURSOR: &str = r#"
(declare-const n Int)(declare-const at Int)(declare-const minus Int)
(assert (and (<= 0 n) (< n 18446744073709551615) (<= 0 at n)
 (or (< at minus (+ n 1)) (= minus (+ n 1)))))
(define-fun start () Int (ite (<= minus n) minus at))
(define-fun first () Int (+ n 1))
(define-fun digit () Bool (< first n))
(define-fun stop () Int (ite digit (+ first 1) first))
(assert (or (> first 18446744073709551615) (distinct stop first)
 (not (<= at start n)) (distinct (= start at) (> minus n))))
"#;

// Quantify over the first failed mandatory request. Read may compare a
// fallback before checking the sentinel, but both rejecting edges return
// a new empty vector. No frame is live at any such exit.
fn acceptance(tokens: &[Value], length: usize) -> Result<String> {
    let count = tokens.len();
    let compare = tokens
        .iter()
        .position(|t| t["signed"] == 2)
        .unwrap_or(count);
    let same = if compare == count {
        "true"
    } else {
        "equal_bits"
    };
    Ok(format!("(declare-const n Int)(declare-const tail Int)(declare-const first_bad Int)(declare-const equal_bits Bool)
 (assert (and (<= 0 n) (< n 18446744073709551615) (<= 0 tail n) (<= 0 first_bad {count})))
 (define-fun cursor () Int (ite (< first_bad {count}) (+ n 1) tail))
 (define-fun mismatch () Bool (and (< {compare} {count}) (>= first_bad {compare}) (not equal_bits)))
 (define-fun returned () Int (ite mismatch 0 (ite (distinct cursor n) 0 {length})))
 (assert (distinct returned (ite (and (= first_bad {count}) (= tail n) {same}) {length} 0)))"))
}

pub(super) fn derive(package: &Package, ctx: &Value) -> Result<Value> {
    let mut queries = vec![json!(SIGN), json!(CURSOR), json!(exits(1))];
    let mut result = json!({"extent":"valid shared input shorter than USize::MAX, successful resources on returning calls",
 "decimal":"nonempty canonical digits through 2147483647 and adjacent _i32, four big-endian bytes",
 "rejection":"one empty clone before frame construction, no live temporaries",
 "success":"all mandatory requests succeed, signed fallbacks agree, final empty scan exhausts input"});
    for (slot, name, start) in [(5, "offset", 16), (6, "read", 8)] {
        let (_, mut record) = links::helper(package, ctx, slot)?;
        let pin = record["helper"].as_str().ok_or_else(invalid)?;
        let row = &package.tables["functions"][pin];
        let s = array(&row["canonical_body"]["body"]["statements"])?;
        require(s.len() == if slot == 5 { 26 } else { 12 })?;
        let tokens = if slot == 5 {
            offset(s, &record)?
        } else {
            read(s, &record)?
        };
        let output = frame(s, start, &record)?;
        let rejects = output["early_empty_sites"].as_u64().ok_or_else(invalid)? as usize;
        for site in &array(&record["sites"])?[..rejects] {
            let node = row
                .pointer(site.as_str().ok_or_else(invalid)?)
                .ok_or_else(invalid)?;
            require(literal(&node["arguments"][0])?.is_empty())?;
        }
        let job = emission_proof::job(package, pin, row)?.ok_or_else(invalid)?;
        queries.push(job["conditions"].clone());
        queries.push(json!(acceptance(
            &tokens,
            array(&output["returned"])?.len()
        )?));
        queries.push(json!(exits(array(&output["steps"])?.len())));
        if slot == 5 {
            for provider in array(&record["parsers"])? {
                let key = provider[0].as_str().ok_or_else(invalid)?;
                let parser =
                    crate::parser_proof::job(package, key, &package.tables["functions"][key])?
                        .ok_or_else(invalid)?;
                queries.push(parser["conditions"].clone());
            }
        } else {
            require(result["offset"]["parsers"] == record["parsers"])?;
        }
        #[cfg(test)]
        {
            let mut changed = s.to_vec();
            changed[start + 1]["value"]["arguments"][0] = bind(0);
            assert!(frame(&changed, start, &record).is_err());
            let mut bad = ctx.clone();
            bad["provider_checks"][record["parsers"][1][0].as_str().unwrap()]["query_digest"] =
                Value::Null;
            assert!(links::helper(package, &bad, slot).is_err());
            eprintln!("checked {name} symbolic frame, rejected changed append owner and missing selected decimal evidence");
        }
        record["tokens"] = json!(tokens);
        record["frame"] = output;
        result[name] = record;
    }
    result["queries"] = json!(queries);
    Ok(result)
}
