//! Local projection lemmas. These concern decisions or requested writes at
//! specific program points, never a total compiler or successful allocation.
use super::{changes, hash, unified_source, validation, Package, Result};
use llmlang_spg::{
    canonical_ast::BOOTSTRAP_LENGTH_CONTRACT as EMPTY, semantic_identity::SemanticFunction,
};
use serde_json::{json, Value};

const SUBJECTS: &[(&str, &str)] = &[
    (
        "9e3bda55b8cc4ad06520defef84599816c1bcd51b3622fa97458c59a9a5d57b8",
        "authenticated_source",
    ),
    (
        "7310bf498ca3c3220e4cfceb4887d46d3cb95d862882ee43ba807fbe04a3de80",
        "command_dispatch",
    ),
    (
        "d01660d614b66ac5fbd6a93ae1e8f09f77b27495760d9441e40c34a1168f625d",
        "command_full",
    ),
    (
        "0ea0704368fa71580dd3fe5792d62f094b1b0342776f96fa4ff1725bbacdf2d8",
        "command_leaf",
    ),
    (
        "583fb6b62bdb2a08f414b8dcc8e7a397ace6eddd5ac0d4e8ed1e259382e8ef12",
        "command_multi",
    ),
    (
        "c9ec9c114f15bd126f6f3c26505c4fe2a40e74d66cd80076d24849786930e0cd",
        "emit_join",
    ),
    (
        "b8d905f95054bcf29a792d9da102d58adc68d169420cb6652079ab3569d4e40b",
        "emit_offset",
    ),
    (
        "d370426b1d98930bc2d4e84bb99aae5c367c7298674741f313bd4cf1e2a70a49",
        "emit_read",
    ),
    (
        "e28257f3eeada1617ddee15adef2759b5f7ae3a7e3cfa300d44d895094132099",
        "emit_validator",
    ),
    (
        "eea2a76ee385419bdaee9b5cf323bb28d4f7f1905cf3308d14e5c98b5d0f982e",
        "guard_dispatch",
    ),
    (
        "ec0d99834857565424b66d5e641c61fb7f6d14d00c758c70b409defbee524aba",
        "guard_rewrite",
    ),
    (
        "463cd47a290b3f657aa697aee265e5895444e0c08e374afdc8bf074c36e9843f",
        "project_call",
    ),
    (
        "6a552ca6326529ed858430b7839e7cf0db2989ddd57dfc3e4a2848538a390221",
        "rewrite_launcher",
    ),
    (
        "53603c8b3b5586b354dfd49bed9b9080e03f4d3daff7bbdaa3c42390abaf8a1d",
        "rewrite_prefix",
    ),
    (
        "2e0a55ca3459297643da6f10f0829492e1579b436d9077e7a55ec340cb261efc",
        "rewrite_renderer",
    ),
    (
        "669373e90a6dd347f26b2743e13a9bc6de1debb750de885422d7fad1888abcbf",
        "row_projector",
    ),
];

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
fn rewrite(q: &mut Query, s: &[Value], outer: usize, tables: &[usize]) -> Result<()> {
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
(assert (<= 0 unchanged at))(assert (< at limit))(assert (<= limit 18446744073709551615))
"#;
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
fn prefix(q: &mut Query, s: &[Value]) -> Result<()> {
    let head = bytes(&s[0]["initializer"])?;
    if head != b"pub fn scalar"
        || bytes(&s[3]["initializer"]["arguments"][0])? != b"fn pinned_"
        || bytes(arg(&s[5]))? != b"_"
    {
        return Err(invalid());
    }
    q.declarations +=
        "(declare-const n Int)(declare-const matches Bool)(assert (<= 0 n 18446744073709551615))\n";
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
    let &(provider, _) = SUBJECTS
        .iter()
        .find(|(_, role)| *role == "command_full")
        .ok_or_else(invalid)?;
    let row = package.tables["functions"]
        .get(provider)
        .ok_or_else(invalid)?;
    let callee = SemanticFunction::from_row(provider, row).map_err(validation)?;
    let cases = array(&callee.canonical_body["body"]["statements"])?;
    let key = |v: &Value| bytes(&v["condition"]["right"]);
    let keys = cases[13..33].iter().map(key).collect::<Result<Vec<_>>>()?;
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
                || call["reference"]["impl_hash"] != provider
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
    let Some(&(_, role)) = SUBJECTS.iter().find(|(p, _)| *p == pin) else {
        return Ok(None);
    };
    let f = SemanticFunction::from_row(pin, row).map_err(validation)?;
    if f.provided_contract_hash != EMPTY
        || f.named_text.is_none()
        || f.arch != "x86_64"
        || f.os != "linux"
    {
        return Err(invalid());
    }
    changes::check_exact_function_contract(package, EMPTY)?;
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
        "rewrite_prefix" => {
            prefix(&mut q, s)?;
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
            rewrite(&mut q, s, outer, tables)?;
            "nonquoted prefix fit, replacement span and exhausted-table cursor advance"
        }
    };
    let conditions = q.finish();
    let query_digest = hash(&("llmlang-emission-step/v1", pin, &conditions))?;
    Ok(Some(
        json!({"kind":"checked_emission_step","role":role,"scope":"local typed decision or requested append trace only; observations at entry to the selected block","relation":relation,"implementation_hash":pin,"contract_hash":EMPTY,"body_hash":f.body_hash,"function_signature_hash":f.function_signature_hash,"query_digest":query_digest,"conditions":conditions}),
    ))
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
