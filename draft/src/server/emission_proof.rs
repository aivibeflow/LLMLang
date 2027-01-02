//! Local projection lemmas. These concern decisions or requested writes at
//! specific program points, never a total compiler or successful allocation.
use super::{changes, hash, unified_source, validation, Package, Result};
use llmlang_spg::{
    canonical_ast::empty_length_contract as EMPTY, semantic_identity::SemanticFunction,
};
use serde_json::{json, Value};

fn invalid() -> super::ServerError {
    validation("invalid exact bootstrap projection source")
}
fn number(v: &Value) -> Result<u64> {
    v["value"]
        .as_str()
        .and_then(|s| s.parse().ok())
        .ok_or_else(invalid)
}
fn array(v: &Value) -> Result<&[Value]> {
    v.as_array().map(Vec::as_slice).ok_or_else(invalid)
}
fn bytes(v: &Value) -> Result<Vec<u8>> {
    serde_json::from_value(v["bytes"].clone()).map_err(validation)
}
fn id(v: &Value) -> Result<u64> {
    v["id"].as_u64().ok_or_else(invalid)
}
fn arg(v: &Value) -> &Value {
    &v["value"]["arguments"][1]
}

// Each query asks for one violation. Only locally introduced observations
// are free, e.g. decimal output bytes or equality on an already valid slice.
#[derive(Default)]
struct Query {
    declarations: String,
    bad: Vec<String>,
}
impl Query {
    fn bind(&mut self, name: &str, ty: &str, expr: String) {
        self.declarations += &format!("(define-fun {name} () {ty} {expr})\n");
    }
    fn compare(&mut self, a: impl std::fmt::Display, b: impl std::fmt::Display) {
        self.bad.push(format!("(distinct {a} {b})"));
    }
    fn finish(self) -> String {
        format!(
            "{}\n(assert (or {}))\n",
            self.declarations,
            self.bad.join(" ")
        )
    }
}

// Translate numeric leaves, keeping the typed binding identities separate.
fn expr(x: &Value, vars: &[(u64, &str)]) -> Result<String> {
    match x["kind"].as_str() {
        Some("integer") => Ok(number(x)?.to_string()),
        Some("binding") => Ok(vars
            .iter()
            .find(|(k, _)| Some(*k) == x["id"].as_u64())
            .ok_or_else(invalid)?
            .1
            .into()),
        Some("logical_or" | "logical_and" | "compare" | "checked_arithmetic") => {
            let op = match x["operator"].as_str().or(x["kind"].as_str()) {
                Some("equal") => "=",
                Some("not_equal") => "distinct",
                Some("less") => "<",
                Some("less_or_equal") => "<=",
                Some("greater") => ">",
                Some("add") => "+",
                Some("subtract") => "-",
                Some("multiply") => "*",
                Some("logical_or") => "or",
                Some("logical_and") => "and",
                _ => return Err(invalid()),
            };
            Ok(format!(
                "({op} {} {})",
                expr(&x["left"], vars)?,
                expr(&x["right"], vars)?
            ))
        }
        _ => Err(invalid()),
    }
}

// After the prefix decoder: either n+1, or a complete length-prefixed
// field. The comparison is with the wire format, not another AST copy.
fn field(q: &mut Query, s: &[Value], i: usize, pair: bool) -> Result<()> {
    let b = array(&s[i]["body"])?;
    let slot = id(&s[i - 1])?;
    let vars = [
        (slot, "field"),
        (id(&s[i - 2])?, "cursor"),
        (id(&b[0])?, "end"),
        (id(&s[i - 5])?, "n"),
    ];
    let pins = &b[if pair { 4 } else { 3 }];
    let checks = &pins["then_branch"];
    let ranges = &checks[2]["body"][0]["arms"][0]["pattern"]["ranges"];
    let count = if pair { 14 } else { 8 };
    q.declarations += r#"
(declare-const field Int)(declare-const cursor Int)(declare-const end Int)(declare-const n Int)
(declare-const byte Int)(declare-const hex-ok Bool)
(assert (and (<= 0 cursor n) (< n 18446744073709551615) (<= 0 byte 255)
 (or (= end (+ n 1)) (<= (+ cursor 4) end n))))
"#;
    q.declarations += &format!("(assert (<= 0 field {count}))\n");
    q.bind("step", "Bool", expr(&s[i]["condition"], &vars)?);
    q.bind("pin", "Bool", expr(&pins["condition"], &vars)?);
    q.bind("start", "Int", expr(&b[2]["value"], &vars)?);
    q.bind("reject", "Bool", expr(&b[1]["condition"], &vars)?);
    q.bind(
        "next",
        "Int",
        expr(&b.last().ok_or_else(invalid)?["value"], &vars)?,
    );
    q.bind(
        "valid-byte",
        "Bool",
        format!(
            "(or {})",
            array(ranges)?
                .iter()
                .map(|r| format!("(<= {} byte {})", r["start"], r["end"]))
                .collect::<Vec<_>>()
                .join(" ")
        ),
    );
    let width = number(&checks[0]["condition"]["right"])?;
    q.bind(
        "accepted",
        "Bool",
        format!("(and step (not reject) (or (not pin) (and (= (- end start) {width}) hex-ok)))"),
    );
    let spec = if pair {
        "(or (= field 12) (and (<= field 9) (or (= (mod field 6) 0) (<= 2 (mod field 6) 3))))"
    } else {
        "(or (= field 0) (= field 2) (= field 3) (= field 6))"
    };
    q.compare("valid-byte", "(or (<= 48 byte 57) (<= 97 byte 102))");
    q.compare("pin", spec);
    q.compare("accepted",format!("(and (< field {count}) (<= end n) (or (not {spec}) (and (= end (+ cursor 68)) hex-ok)))"));
    q.bad.push(format!("(and accepted (not (and (<= (+ cursor 4) start end n) (= start (+ cursor 4)) (= next (+ field 1)) (<= next {count}))))"));
    if !pair {
        gate(q, &s[i + 1..], vars[1].0, vars[3].0)?
    }
    Ok(())
}

// Interpret the final identity comparisons on already decoded fields.
// Equality observations are arbitrary, including disagreement between
// the two independently supplied signature fields.
fn gate(q: &mut Query, s: &[Value], cursor: u64, length: u64) -> Result<()> {
    let mut cond = &s[2]["condition"];
    let mut tests = vec![];
    for _ in 0..4 {
        let r = &cond["right"];
        let index = number(&r["left"]["start"]["index"])?;
        if index != number(&r["left"]["end"]["index"])? || r["operator"] != "not_equal" {
            return Err(invalid());
        }
        tests.push(format!("(same {index} {})", id(&r["right"])?));
        cond = &cond["left"];
    }
    if id(&cond["right"]["operand"])? != id(&s[1])? {
        return Err(invalid());
    }
    q.declarations += "(declare-fun same (Int Int) Bool)(declare-const consumed Int)(declare-const mode Int)(declare-fun empty-field (Int) Bool)(declare-fun target (Int) Bool)\n";
    let tail = expr(&cond["left"], &[(cursor, "consumed"), (length, "n")])?;
    let mut linux = vec![];
    let mut portable = vec![];
    for (side, expected) in [("left", &b"x86_64"[..]), ("right", &b"linux"[..])] {
        let native = &s[0]["then_branch"][0]["initializer"][side];
        let empty = &s[0]["else_branch"][0]["initializer"][side];
        if bytes(&native["right"])? != expected
            || native["operator"] != "equal"
            || empty["operator"] != "equal"
        {
            return Err(invalid());
        }
        linux.push(format!(
            "(target {})",
            number(&native["left"]["start"]["index"])?
        ));
        portable.push(format!(
            "(empty-field {})",
            number(&empty["left"]["index"])?
        ));
    }
    let mode = number(&s[0]["condition"]["right"])?;
    q.bind(
        "platform",
        "Bool",
        format!(
            "(ite (= mode {mode}) (and {}) (and {}))",
            linux.join(" "),
            portable.join(" ")
        ),
    );
    q.compare(
        format!("(and (not {tail}) platform {})", tests.join(" ")),
        "(and (= n consumed) (ite (= mode 4) (and (target 4) (target 5)) (and (empty-field 4) (empty-field 5))) (same 0 1) (same 2 2) (same 3 3) (same 6 3))",
    );
    q.compare(number(&s[3]["initializer"]["start"]["index"])?, 7);
    q.compare(number(&s[4]["initializer"]["start"]["index"])?, 1);
    Ok(())
}

// Exact byte requests on the accepted path. Actual octets are projected
// from the typed constructor and append arguments. Reference records use
// opcode/operand order from the bootstrap wire format.
fn frame(q: &mut Query, role: &str, s: &[Value], start: usize) -> Result<()> {
    let mut wire = Vec::new();
    let output = id(&s[start])?;
    let mut parameters = None;
    for statement in &s[start..] {
        let x = match statement["kind"].as_str() {
            Some("let")
                if statement["initializer"]["kind"] == "range_slice"
                    && number(&statement["initializer"]["start"])? == 0
                    && statement["initializer"].get("end").is_none() =>
            {
                parameters = Some((id(statement)?, &statement["initializer"]["base"]));
                continue;
            }
            Some("let") => &statement["initializer"]["arguments"][0],
            Some("discard") if id(&statement["value"]["arguments"][0])? == output => arg(statement),
            Some("return") if id(&statement["value"])? == output => break,
            _ => return Err(invalid()),
        };
        let x = if x["kind"] == "binding" {
            parameters
                .filter(|(n, _)| x["id"] == *n)
                .ok_or_else(invalid)?
                .1
        } else {
            x
        };
        if x["kind"] == "byte_string" {
            wire.extend(bytes(x)?.into_iter().map(|v| v.to_string()));
            continue;
        }
        for byte in array(&x["elements"])? {
            wire.push(match byte["kind"].as_str() {
                Some("integer") => number(byte)?.to_string(),
                Some("binding") if id(byte)? == 15 => "op".into(),
                Some("index") => {
                    format!("(octet {} {})", id(&byte["base"])?, number(&byte["index"])?)
                }
                _ => return Err(invalid()),
            });
        }
    }
    q.declarations += "(declare-fun octet (Int Int) Int)(declare-const op Int)\n";
    // '#' names a byte of the indicated live array. Equality even for
    // arbitrary integers implies equality on the restricted byte domain.
    // Keep the wire specification independent of append boundaries.
    let mut expected = Vec::new();
    let literal = |dst: &mut Vec<String>, data: &[u8]| dst.extend(data.iter().map(u8::to_string));
    let constant = |dst: &mut Vec<String>, array: u8| {
        dst.push(b'c'.to_string());
        dst.extend((0..4).map(|i| format!("(octet {array} {i})")));
    };
    match role {
        "emit_offset" => {
            literal(
                &mut expected,
                b"LSX\x01p\0\0\0\0c\0\0\0\0<\0\x01\0\0b\x02\x06\0\0c\xff\xff\xff\xffr\x04\0\0\0",
            );
            constant(&mut expected, 1);
            literal(
                &mut expected,
                b"<\x06\0\0\0b\x07\x0b\0\0c\xff\xff\xff\xffr\x09\0\0\0",
            );
            constant(&mut expected, 2);
            constant(&mut expected, 3);
            literal(&mut expected, b"*\0\x0c\0\0+\x0b\x0d\0\0");
        }
        "emit_read" => {
            literal(&mut expected, b"LSR\x02p\0\0\0\0p\x01\0\0\0");
            constant(&mut expected, 5);
            literal(&mut expected, b"G\0\x01\x02\0");
        }
        "row_projector" => {
            literal(&mut expected, b"LSX\x02p\0\0\0\0p\x01\0\0\0<");
            expected.extend(["(octet 16 0)".into(), "(octet 16 1)".into()]);
            literal(&mut expected, b"\0\0b\x02\x06\0\0c\0\0\0");
            expected.push("(octet 16 2)".into());
            literal(&mut expected, b"r\x04\0\0\0c\0\0\0");
            expected.push("(octet 16 3)".into());
        }
        "project_call" => {
            let args = b"LSW\x02p\0\0\0\0p\x01\0\0\0";
            literal(&mut expected, b"LSC\0\x13");
            literal(&mut expected, args);
            expected.push("op".into());
            literal(&mut expected, b"\0\x01\0\0");
            literal(&mut expected, args);
            literal(&mut expected, b"C\0");
            expected.extend(["(octet 16 0)".into(), "(octet 16 1)".into()]);
            literal(&mut expected, b"\0c\0\0\0\x01");
            expected.push("(octet 16 2)".into());
            literal(&mut expected, b"\x02\x03\0\0");
        }
        _ => return Err(invalid()),
    }
    q.compare(wire.len(), expected.len());
    for (i, (actual, want)) in wire.iter().zip(expected).enumerate() {
        q.bind(&format!("byte{i}"), "Int", actual.clone());
        q.compare(format!("byte{i}"), want);
    }
    Ok(())
}

// At the non-quoted replacement decision, the splice target (if any)
// has already been selected. The two command bodies lower while to loop.
fn rewrite(q: &mut Query, s: &[Value], outer: usize, tables: &[usize], source: bool) -> Result<()> {
    let body = array(&s[outer]["body"])?;
    let find = array(&body[body.len() - 2]["body"])?;
    let test = &find[find.len() - 2];
    let hit = array(&test["then_branch"])?;
    let fit = &test["condition"]["left"];
    let vars = [
        (id(&fit["left"])?, "width"),
        (id(&fit["right"]["left"])?, "limit"),
        (id(&fit["right"]["right"])?, "at"),
    ];
    let step = &hit[hit.len() - 3];
    let reset = &hit[hit.len() - 2];
    let miss = &body.last().ok_or_else(invalid)?["then_branch"][0];
    if step["place"]["id"] != vars[2].0
        || reset["value"]["id"] != vars[2].0
        || miss["place"]["id"] != vars[2].0
    {
        return Err(invalid());
    }
    q.declarations += r#"
(declare-const at Int)(declare-const limit Int)(declare-const unchanged Int)
(declare-const width Int)(declare-const equal-window Bool)
(assert (<= 0 unchanged at))(assert (< at limit))"#;
    if !source {
        q.declarations += "(assert (<= limit 18446744073709551615))";
    }
    q.declarations += "\n";
    let mut sizes = std::collections::BTreeSet::new();
    for &i in tables {
        let patterns = array(&s[i]["initializer"]["elements"])?;
        q.compare(
            patterns.len(),
            array(&s[i + 1]["initializer"]["elements"])?.len(),
        );
        for text in patterns {
            sizes.insert(bytes(&text["base"])?.len());
        }
    }
    q.declarations += &format!(
        "(assert (or {}))\n",
        sizes
            .iter()
            .map(|w| format!("(= width {w})"))
            .collect::<Vec<_>>()
            .join(" ")
    );
    q.bind("fits", "Bool", expr(fit, &vars)?);
    q.bind(
        "stop",
        "Int",
        expr(&test["condition"]["right"]["left"]["end"], &vars)?,
    );
    q.bind("advanced", "Int", expr(&step["value"], &vars)?);
    q.bind("skip", "Int", expr(&miss["value"], &vars)?);
    q.compare("fits", "(<= (+ at width) limit)");
    q.bad
        .push("(and fits (not (and (< at stop) (<= stop limit) (= stop (+ at width)))))".into());
    q.bad.push("(and fits equal-window (not (and (= advanced stop) (= (+ (- at unchanged) width (- limit advanced)) (- limit unchanged)))))".into());
    // Miss applies only after exhausting the table, not after one mismatch.
    q.bad
        .push("(not (and (= skip (+ at 1)) (<= skip limit)))".into());
    Ok(())
}

// The canonical projection has an exact short-circuit walk. Check all
// branches on an arbitrary byte of a pending literal, independently of
// whether the pinned guard happens to exercise a trailing escape.
fn literal_steps(q: &mut Query, s: &[Value]) -> Result<()> {
    let [_, _, _, _, length, cursor, _, walk, _, _] = s else {
        return Err(invalid());
    };
    let [delimiter, dispatch, _, _, _] = array(&walk["body"])? else {
        return Err(invalid());
    };
    let [open, scan, missing, close, resume] = array(&dispatch["then_branch"])? else {
        return Err(invalid());
    };
    let [escape, consume] = array(&scan["body"])? else {
        return Err(invalid());
    };
    let [slash, truncated] = array(&escape["then_branch"])? else {
        return Err(invalid());
    };
    let at = id(cursor)?;
    let source = id(&length["initializer"]["operand"])?;
    for index in [
        &delimiter["initializer"],
        &scan["condition"]["right"]["left"],
        &escape["condition"]["left"],
    ] {
        if id(&index["base"])? != source || id(&index["index"])? != at {
            return Err(invalid());
        }
    }
    if resume["kind"] != "continue"
        || id(&scan["condition"]["right"]["right"])? != id(delimiter)?
        || scan["condition"]["right"]["operator"] != "not_equal"
        || escape["condition"]["operator"] != "equal"
    {
        return Err(invalid());
    }
    q.declarations += "(declare-const ch Int)\n(declare-const delim Int)\n";
    q.compare(
        expr(&dispatch["condition"], &[(id(delimiter)?, "ch")])?,
        "(or (= ch 34) (= ch 39))",
    );
    q.compare(number(&escape["condition"]["right"])?, 92);
    let step = |stmt: &Value, pos| {
        if id(&stmt["place"])? != at {
            return Err(invalid());
        }
        expr(&stmt["value"], &[(at, pos)])
    };
    for (name, stmt) in [
        ("opened", open),
        ("escaped", slash),
        ("closed", close),
        ("consumed", consume),
    ] {
        q.bind(name, "Int", step(stmt, "at")?);
        q.compare(name, "(+ at 1)");
        q.bad.push(format!(
            "(not (and (<= unchanged at) (< at {name}) (<= {name} limit)))"
        ));
    }
    q.bind("after_pair", "Int", step(consume, "escaped")?);
    // At an inner-loop head the cursor may also equal limit. In that
    // case neither the delimiter lookup nor a second increment is valid.
    q.declarations += "(declare-const head Int)\n(assert (<= unchanged head limit))\n";
    let vars = [(at, "head"), (id(length)?, "limit")];
    q.compare(expr(&scan["condition"]["left"], &vars)?, "(< head limit)");
    for reject in [missing, truncated] {
        let [early] = array(&reject["then_branch"])? else {
            return Err(invalid());
        };
        if early["kind"] != "return" || !bytes(&early["value"]["arguments"][0])?.is_empty() {
            return Err(invalid());
        }
        q.compare(expr(&reject["condition"], &vars)?, "(= head limit)");
    }
    q.bind(
        "reject_escape",
        "Bool",
        expr(
            &truncated["condition"],
            &[(at, "escaped"), (id(length)?, "limit")],
        )?,
    );
    q.bad.push("(and (or (= delim 34) (= delim 39)) (= ch 92) (not (and (distinct ch delim) (= reject_escape (= (+ at 1) limit)) (or reject_escape (and (= after_pair (+ at 2)) (< at after_pair) (<= after_pair limit))))))".into());
    Ok(())
}

// The exact SourceRewrite projection fixes first-match order, short circuit
// evaluation and the two selected vector operations. Prove the cursor and
// append obligations for every table width and every valid loop entry. There
// is no machine word bound or assumption of successful reservation here.
fn replacement_windows(q: &mut Query, s: &[Value], quoted: bool) -> Result<()> {
    let [guard, patterns, replacements, owner, length, cursor, pending, walk, suffix, result] = s else {
        return Err(invalid());
    };
    let body = array(&walk["body"])?;
    let [slot, search, exhausted] = (match (body, quoted) {
        ([_, _, _, _, _], true) => &body[2..],
        ([_, _, _], false) => body,
        _ => return Err(invalid()),
    }) else { return Err(invalid()) };
    let [operand, width, test, next] = array(&search["body"])? else { return Err(invalid()) };
    let [gap, replacement, advance, reset, done] = array(&test["then_branch"])? else {
        return Err(invalid());
    };
    let count = array(&patterns["initializer"]["elements"])?.len();
    let at = id(cursor)?;
    let unflushed = id(pending)?;
    let pos = id(slot)?;
    let input = id(&length["initializer"]["operand"])?;
    let output = id(owner)?;
    let window = &test["condition"]["right"]["left"];
    if count == 0 || bytes(&guard["condition"]["right"])?.is_empty()
        || id(&guard["condition"]["left"])? != input
        || guard["condition"]["operator"] != "not_equal"
        || id(&operand["initializer"]["base"])? != id(patterns)?
        || id(&operand["initializer"]["index"])? != pos
        || id(&width["initializer"]["operand"])? != id(operand)?
        || id(&test["condition"]["right"]["right"])? != id(operand)?
        || test["condition"]["right"]["operator"] != "equal"
        || id(&window["base"])? != input || id(&window["start"])? != at
        || id(&arg(gap)["base"])? != input
        || id(&arg(replacement)["base"])? != id(replacements)?
        || id(&arg(suffix)["base"])? != input || !arg(suffix)["end"].is_null()
        || id(&result["value"])? != output
        || id(&next["place"])? != pos || id(&advance["place"])? != at
        || id(&reset["place"])? != unflushed || done["kind"] != "break"
    {
        return Err(invalid());
    }
    for request in [gap, replacement, suffix] {
        if id(&request["value"]["arguments"][0])? != output {
            return Err(invalid());
        }
    }
    rewrite(q, s, 7, &[1], true)?;
    if body.len() == 5 {
        literal_steps(q, s)?;
    }
    let vars = [(at,"at"), (unflushed,"unchanged"), (pos,"slot"),
                (id(length)?,"limit"), (id(width)?,"width")];
    for initial in [cursor, pending, slot] {
        q.compare(number(&initial["initializer"])?, 0);
    }
    q.declarations += "(declare-const slot Int)\n";
    q.bind("count", "Int", count.to_string());
    q.bind("scan", "Bool", expr(&search["condition"], &vars)?);
    q.bind("exhausted", "Bool", expr(&exhausted["condition"], &vars)?);
    q.bind("next", "Int", expr(&next["value"], &vars)?);
    q.compare("scan", "(< slot count)");
    q.compare("exhausted", "(= slot count)");
    q.compare(expr(&walk["condition"], &vars)?, "(< at limit)");
    q.compare(expr(&arg(gap)["start"], &vars)?, "unchanged");
    q.compare(expr(&arg(gap)["end"], &vars)?, "at");
    q.compare(expr(&arg(replacement)["index"], &vars)?, "slot");
    q.compare(expr(&arg(suffix)["start"], &vars)?, "unchanged");
    // A missed operand advances only the slot. A hit flushes [unchanged,at)
    // and replaces [at,stop) before restarting exactly at stop. Exhaustion
    // retains the pending gap. At exit it is flushed once through limit.
    q.bad.push("(and (<= 0 slot) scan (not (and (< slot next) (<= next count))))".into());
    q.bad.push("(and (<= 0 slot) scan fits equal-window (not (and (<= unchanged at) (< at advanced) (= advanced stop) (<= advanced limit) (< (- limit advanced) (- limit at)))))".into());
    q.bad.push("(and exhausted (not (and (<= unchanged at) (< at skip) (<= skip limit))))".into());
    Ok(())
}

fn pins(q: &mut Query, s: &[Value], join: bool) -> Result<()> {
    if join {
        for (j, i) in [8, 10, 12, 14].into_iter().enumerate() {
            q.compare(number(&arg(&s[i])["start"])?, 64 * j);
            q.compare(number(&arg(&s[i])["end"])?, 64 * (j + 1));
        }
        for (i, v) in [(16, 7), (18, 8), (20, 8)] {
            q.compare(id(&arg(&s[i])["base"])?, v);
        }
    } else {
        let b = &s[6]["body"];
        q.declarations += "(declare-const slot Int)(assert (<= 0 slot 3))\n";
        q.bind("base", "Int", expr(&b[0]["initializer"], &[(6, "slot")])?);
        q.compare(expr(&s[6]["condition"], &[(6, "slot")])?, "true");
        for (i, offset) in [(3, 0), (5, 64)] {
            let slice = arg(&b[i]);
            for (key, n) in [("start", offset), ("end", offset + 64)] {
                q.compare(
                    expr(&slice[key], &[(7, "base")])?,
                    format!("(+ (* slot 128) {n})"),
                );
            }
        }
        q.bad.push("(not (<= 0 base (+ base 128) 512))".into());
    }
    Ok(())
}
fn prefix(q: &mut Query, s: &[Value], source: bool) -> Result<()> {
    let head = bytes(&s[0]["initializer"])?;
    if head != b"pub fn scalar"
        || bytes(&s[3]["initializer"]["arguments"][0])? != b"fn pinned_"
        || bytes(arg(&s[5]))? != b"_"
    {
        return Err(invalid());
    }
    q.declarations += if source {
        "(declare-const n Int)(declare-const matches Bool)(assert (<= 0 n))\n"
    } else {
        "(declare-const n Int)(declare-const matches Bool)(assert (<= 0 n 18446744073709551615))\n"
    };
    let guard = &s[2]["condition"];
    if guard["left"]["operator"] != "less_or_equal" || guard["right"]["operator"] != "not_equal" {
        return Err(invalid());
    }
    q.bind("width", "Int", head.len().to_string());
    q.compare(
        "(not (or (<= n width) (not matches)))",
        "(and matches (> n 13))",
    );
    q.compare(id(arg(&s[4]))?, 1);
    q.compare(id(arg(&s[6]))?, 2);
    q.compare(id(&arg(&s[7])["start"])?, 4);
    q.bad
        .push("(and (> n width) (not (<= 1 (- n width) n)))".into());
    Ok(())
}

// Compare the ordered two-tier dispatch list with the exact selected
// command_full implementation. Index the distinct byte strings in its
// case order, allowing a symbolic key outside the table as well.
fn routes(q: &mut Query, package: &Package, s: &[Value]) -> Result<()> {
    let edge = &s[0]["then_branch"][0]["then_branch"][0]["value"]["reference"];
    let provider = edge["impl_hash"].as_str().ok_or_else(invalid)?;
    let row = package.tables["functions"]
        .get(provider)
        .ok_or_else(invalid)?;
    let callee = SemanticFunction::from_row(provider, row).map_err(validation)?;
    if edge["required_contract_hash"] != EMPTY() || callee.provided_contract_hash != EMPTY()
        || (callee.arch.as_str(), callee.os.as_str()) != super::native::LINUX_X86_64
        || callee.named_text.as_ref().and_then(|t| t.emission_role()) != Some("command_full")
    {
        return Err(invalid());
    }
    unified_source::decode_row(package, row)?;
    let cases = array(&callee.canonical_body["body"]["statements"])?;
    let key = |v: &Value| bytes(&v["condition"]["right"]);
    let keys = cases.get(13..33).ok_or_else(invalid)?.iter().map(key).collect::<Result<Vec<_>>>()?;
    if keys.iter().collect::<std::collections::BTreeSet<_>>().len() != 20
        || s[0]["condition"]["id"] != 5
    {
        return Err(invalid());
    }
    q.declarations += "(declare-const full Bool)(declare-const selected Int)\n";
    let mut routes = vec![];
    for (conditional, branches) in [(true, array(&s[0]["then_branch"])?), (false, &s[1..11])] {
        for branch in branches {
            let pin = key(branch)?;
            let index = keys.iter().position(|p| p == &pin).ok_or_else(invalid)?;
            let call = &branch["then_branch"][0]["value"];
            if branch["condition"]["operator"] != "equal"
                || call["reference"] != *edge
            {
                return Err(invalid());
            }
            routes.push(format!(
                "(and {} (= selected {index}))",
                if conditional { "full" } else { "true" }
            ));
        }
    }
    q.compare(
        format!("(or {})", routes.join(" ")),
        "(and (<= 0 selected 19) (or full (<= 3 selected 5) (<= 8 selected 14)))",
    );
    Ok(())
}

pub(super) fn job(package: &Package, pin: &str, row: &Value) -> Result<Option<Value>> {
    let source = row["arch"] == "" && matches!(row["os"].as_str(), Some("c-lang" | "rust-lang"));
    let role = if source {
        // Derive the relation from the complete checked typed shape and its
        // two provider requirements, independent of implementation identity.
        if unified_source::is_vector_clone(row) {
            return Ok(None);
        }
        let signature = package.function_signature(row).map_err(validation)?;
        if let Some(calls) = super::bootstrap_byte_emitter::row_calls(package, row, &signature)? {
            use super::bootstrap_byte_emitter::Emitter;
            match calls.emitter {
                Emitter::Rewrite(rewrite) if rewrite.preserve_quotes => "quoted_windows",
                Emitter::Rewrite(_) => "replacement_windows",
                Emitter::LinkJoin { .. } => "emit_join",
                Emitter::LinkValidator { .. } => "emit_validator",
                Emitter::Token { read: false, .. } => "emit_offset",
                Emitter::Token { read: true, .. } => "emit_read",
                _ => return Err(invalid()),
            }
        } else {
            unified_source::prefix_rewrite(package, row)?.ok_or_else(invalid)?;
            "rewrite_prefix"
        }
    } else {
        if row["named_text"].is_null() || row["arch"] != "x86_64" || row["os"] != "linux" {
            return Ok(None);
        }
        let named: llmlang_spg::named_function_text::NamedFunctionText =
            serde_json::from_value(row["named_text"].clone())?;
        let Some(role) = named.emission_role() else { return Ok(None) };
        role
    };
    let f = SemanticFunction::from_row(pin, row).map_err(validation)?;
    if f.provided_contract_hash != EMPTY()
        || f.named_text.is_none()
        || (!source && (f.arch != "x86_64" || f.os != "linux"))
    {
        return Err(invalid());
    }
    changes::check_exact_function_contract(package, EMPTY())?;
    unified_source::decode_row(package, row)?;
    let s = array(&f.canonical_body["body"]["statements"])?;
    let mut q = Query::default();
    let relation = match role {
        "guard_dispatch" | "command_dispatch" | "command_full" | "row_projector" => {
            field(
                &mut q,
                s,
                match role {
                    "guard_dispatch" => 6,
                    "command_dispatch" => 17,
                    "command_full" => 7,
                    _ => 5,
                },
                false,
            )?;
            if role == "command_dispatch" {
                routes(&mut q, package, s)?;
                "full-mode routing, eight-field step, identity gate and body/signature selection"
            } else if role == "command_full" {
                let special = bytes(&s[1]["condition"]["right"])?;
                if special != bytes(&s[13]["condition"]["right"])? {
                    return Err(invalid());
                }
                q.declarations += "(declare-const launcher Bool)\n";
                q.compare(
                    format!(
                        "(ite launcher {} {})",
                        number(&s[1]["then_branch"][0]["value"])?,
                        number(&s[0]["initializer"])?
                    ),
                    "(ite launcher 4 3)",
                );
                "launcher mode, eight-field step, identity gate and body/signature selection"
            } else if role == "row_projector" {
                frame(&mut q, role, s, 20)?;
                "eight-field step, identity gate and accepted guard LSX write requests"
            } else {
                "eight-field step, identity gate and body/signature selection"
            }
        }
        "project_call" => {
            field(&mut q, s, 5, true)?;
            frame(&mut q, role, s, 18)?;
            "fourteen-field step and accepted LSC write requests"
        }
        "emit_offset" | "emit_read" => {
            frame(&mut q, role, s, if role == "emit_read" { 8 } else { 16 })?;
            "accepted frame write requests in record order"
        }
        "emit_join" | "emit_validator" => {
            pins(&mut q, s, role == "emit_join")?;
            "ordered implementation and contract byte windows on valid links"
        }
        "quoted_windows" => {
            replacement_windows(&mut q, s, true)?;
            "guarded literal scan, escape and delimiter bounds, progress and ordered gap, replacement and suffix append requests"
        }
        "replacement_windows" => {
            replacement_windows(&mut q, s, false)?;
            "nonquoted first-match scan, cursor progress, disjoint input windows and ordered gap, replacement and suffix append requests"
        }
        "rewrite_prefix" => {
            prefix(&mut q, s, source)?;
            "strict scalar prefix and requested argument order"
        }
        _ => {
            let (outer, tables): (usize, &[usize]) = match role {
                "command_leaf" => (43, &[32, 34]),
                "command_multi" => (27, &[17]),
                "authenticated_source" => (8, &[3]),
                "rewrite_renderer" | "rewrite_launcher" => (7, &[1]),
                "guard_rewrite" => (16, &[11]),
                _ => return Err(invalid()),
            };
            rewrite(&mut q, s, outer, tables, false)?;
            "nonquoted prefix fit, replacement span and exhausted-table cursor advance"
        }
    };
    let conditions = q.finish();
    let query_digest = hash(&("llmlang-emission-step/v1", pin, &conditions))?;
    Ok(Some(
        json!({"kind":"checked_emission_step","role":role,"scope":"local typed decision or requested append trace only; observations at entry to the selected block","relation":relation,"implementation_hash":pin,"contract_hash":EMPTY(),"body_hash":f.body_hash,"function_signature_hash":f.function_signature_hash,"query_digest":query_digest,"conditions":conditions}),
    ))
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::z3_solver::{Outcome, Solver};
    use std::time::{Duration, Instant};

    const SUBJECTS: &[(&str, &str)] = &[
        (
            "2d472ebd172e91889a90f50a06c56e8132e0b0a5bfb53eac2b8caa4e9f92a010",
            "authenticated_source",
        ),
        (
            "11cdf2f4dd63258daad9dece47beaccff707a4d0d0e101ee62e9022daea50661",
            "command_dispatch",
        ),
        (
            "0856acb11d70e1297be18026602b63ba96d50d03af2e04ba610176727328e127",
            "command_full",
        ),
        (
            "1ccc37a0ea55cf8371d22a45c6eb26ae19afd478e9742e97a2bd60290a3ce76a",
            "command_leaf",
        ),
        (
            "797f1b67c6d710f2590789d1440ce665fe9a3fc8d520d0986cd2ea489d71261f",
            "command_multi",
        ),
        (
            "e9ecec255af3464689deae6ac914dcd9ab01f660806a0ee1e9623afe97beb081",
            "emit_join",
        ),
        (
            "8c97a2a4976310db96b4cbe9cd9e4020029045a22e73f5d92a60dd7bd4afae15",
            "emit_offset",
        ),
        (
            "74bcdf8668cc95a6a034d0c5e04f10fe028dc22e05778fe0de28aa7f3d2ea96a",
            "emit_read",
        ),
        (
            "8905e60ac35359b9767249d750545e4000160098084d63d12ca3cc4ebdbbd2a7",
            "emit_validator",
        ),
        (
            "1f2007dc256a0247bb05abbb32637e0bfa20cd4b8cc9b855df6f0993a51532b8",
            "guard_dispatch",
        ),
        (
            "c6de9b7133db79e9cc5319287c8ba4398d07d81532e69a9991c22fe97d6541cf",
            "guard_rewrite",
        ),
        (
            "aa434f943d99f6c1f234f0fb0dee3028a0a94ccc14290f97d7c6c2452cebe0fb",
            "project_call",
        ),
        (
            "7b89111bd4e37dd1b467547da36b7e77a2d93015d5fb2b7e3f35db253fc40dc7",
            "rewrite_launcher",
        ),
        (
            "2fa8dec2440e760c7972ada580effa94ac0a175678d082c955d9d55abbbfb0be",
            "rewrite_prefix",
        ),
        (
            "e1fa1baa2cdce96a6e70b6af921872f869e6547016633cc50797c18d71f1f4ab",
            "rewrite_renderer",
        ),
        (
            "2dff5532f1bb17d4608dc4dcda734f7ef78349cdb7585228cd47a56b89bec7ce",
            "row_projector",
        ),
    ];


    fn current() -> Package {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../packages/bootstrap_rust_compiller");
        llmlang_spg::load(&root, crate::VERSIONS, Default::default()).unwrap()
    }

    #[test]
    #[ignore = "requires Z3"]
    fn quoted_walk_countermodels() {
        let package = current();
        let (pin,_) = SUBJECTS.iter().find(|(_,role)| *role == "rewrite_renderer").unwrap();
        let mut body = package.tables["functions"][*pin]["canonical_body"]["body"]["statements"].clone();
        let mut solver = Solver::spawn().unwrap();
        let mut solve = |body: &Value| {
            let mut query = Query::default();
            replacement_windows(&mut query,array(body).unwrap(), true).unwrap();
            solver.check(&query.finish(), &[], false, Instant::now() + Duration::from_secs(5)).unwrap()
        };
        assert!(matches!(solve(&body), Outcome::Unsat(_)));
        let walk = "/7/body/1/then_branch";
        for path in [
            "/0/value/right/value", "/1/body/0/then_branch/0/value/right/value",
            "/1/body/1/value/right/value", "/3/value/right/value",
            "/1/body/0/condition/right/value",
        ] {
            let path = format!("{walk}{path}");
            let original = body.pointer(&path).unwrap().clone();
            *body.pointer_mut(&path).unwrap() = json!("0");
            assert!(matches!(solve(&body), Outcome::Sat(_)), "{path}");
            *body.pointer_mut(&path).unwrap() = original;
        }
        body[7]["body"][1]["then_branch"][4]["kind"] = json!("break");
        assert!(replacement_windows(&mut Query::default(),array(&body).unwrap(), true).is_err());
    }

    #[test]
    #[ignore = "requires Z3"]
    fn projection_countermodels() {
        let package = current();
        let mut solver = Solver::spawn().unwrap();
        let mut solve = |q: &str| {
            solver
                .check(q, &[], false, Instant::now() + Duration::from_secs(5))
                .unwrap()
        };
        for &(pin, role) in SUBJECTS {
            let check = job(&package, pin, &package.tables["functions"][pin])
                .unwrap_or_else(|e| panic!("{role}: {e:?}"))
                .unwrap();
            let q = check["conditions"].as_str().unwrap();
            assert!(matches!(solve(q), Outcome::Unsat(_)), "{role}: {q}");
            // The normal entry rejects any other retained row at this key.
            let wrong = SUBJECTS.iter().find(|(other, _)| *other != pin).unwrap().0;
            assert!(job(&package, pin, &package.tables["functions"][wrong]).is_err());

            // Change an actual byte request before extraction. The stale
            // subject fails admission; even bypassing identity inside this
            // test, the independently encoded layout rejects the new order.
            if let Some((start, append, slot)) = match role {
                "emit_offset" => Some((16usize, 19usize, 1usize)),
                "emit_read" => Some((8, 9, 1)),
                "project_call" => Some((18, 24, 2)),
                "row_projector" => Some((20, 21, 1)),
                _ => None,
            } {
                let mut changed = package.tables["functions"][pin].clone();
                changed["canonical_body"]["body"]["statements"][append]["value"]["arguments"][1]
                    ["elements"][slot]["index"]["value"] = json!("1");
                assert!(job(&package, pin, &changed).is_err());
                let mut probe = Query::default();
                frame(
                    &mut probe,
                    role,
                    array(&changed["canonical_body"]["body"]["statements"]).unwrap(),
                    start,
                )
                .unwrap();
                assert!(matches!(solve(&probe.finish()), Outcome::Sat(_)), "{role}");
            }
            let (old, new) = match role {
                "emit_offset" | "emit_read" | "project_call" | "row_projector" => {
                    ("byte0 () Int 76", "byte0 () Int 77")
                }
                "guard_dispatch" => ("(same 6 3)", "(same 3 3)"),
                "command_dispatch" => ("(= mode 4)", "(= mode 3)"),
                "command_full" => ("(<= 97 byte 102)", "(<= 97 byte 103)"),
                "emit_validator" => ("(* slot 128)", "(* slot 64)"),
                "emit_join" => ("(distinct 128 128)", "(distinct 127 128)"),
                "rewrite_prefix" => ("width () Int 13", "width () Int 12"),
                _ => ("(<= width (- limit at))", "(< width (- limit at))"),
            };
            let mutated = q.replacen(old, new, 1);
            assert_ne!(mutated, q, "{role}");
            assert!(matches!(solve(&mutated), Outcome::Sat(_)), "{role}");
        }
    }
}
