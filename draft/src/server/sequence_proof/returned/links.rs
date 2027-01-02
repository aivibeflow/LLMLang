//! Two shared slices, an exact scanner pair, and checked owner construction.
//! Link bytes remain symbolic for the unrestricted join. For the validator
//! both views are fixed by the caller before the first provider operation.
use super::*;
use llmlang_spg::named_function_text::{LinkJoin, LinkValidator, LINK_JOIN_MARKERS};

fn matching(job: &Value, proof: &Value) -> Result<()> {
    require(
        proof["status"] == "VERIFIED"
            && job
                .as_object()
                .ok_or_else(invalid)?
                .iter()
                .all(|(k, v)| k == "conditions" || proof.get(k) == Some(v)),
    )
}

pub(super) fn helper(package: &Package, ctx: &Value, slot: usize) -> Result<(Emitter, Value)> {
    let sel = &ctx["selection"];
    let reference = &sel["calls"][slot];
    let pin = reference["impl_hash"].as_str().ok_or_else(invalid)?;
    let row = package.tables["functions"].get(pin).ok_or_else(invalid)?;
    let job = emission_proof::job(package, pin, row)?.ok_or_else(invalid)?;
    matching(&job, &ctx["provider_checks"][pin])?;
    require(
        job["contract_hash"] == reference["required_contract_hash"]
            && row["arch"] == ""
            && row["os"] == sel["member"][1],
    )?;
    let block = &sel["projection"]["body"]["statements"][10 + slot]["then_branch"];
    let tail = if slot >= 5 { 0 } else { 1 };
    let mut args = vec![json!({"kind":"binding","id":15})];
    if tail == 1 {
        args.push(json!({"kind":"binding","id":5}));
    }
    require(
        block[tail]["kind"] == "return"
            && block[tail]["value"]["reference"] == *reference
            && block[tail]["value"]["arguments"] == json!(args),
    )?;
    let sig = package.function_signature(row).map_err(validation)?;
    let calls = row_calls(package, row, &sig)?.ok_or_else(invalid)?;
    let [copy, append] = calls.vectors.as_slice() else {
        return Err(invalid());
    };
    // In canonical order the validator's two late rejects straddle the
    // spacing operation. The join constructs two names before its output.
    let (direct, layout) = match &calls.emitter {
        Emitter::LinkValidator { direct, .. } if slot == 3 && job["role"] == "emit_validator" => {
            (direct, &b"cccaaaaaaaaaacac"[..])
        }
        Emitter::LinkJoin { direct, .. } if slot == 4 && job["role"] == "emit_join" => {
            (direct, &b"cccccaaacaaacaaaaaa"[..])
        }
        Emitter::Token {
            direct,
            read: false,
        } if slot == 5 && job["role"] == "emit_offset" => (direct, &b"ccaaaaaaaa"[..]),
        Emitter::Token { direct, read: true } if slot == 6 && job["role"] == "emit_read" => {
            (direct, &b"ccccaa"[..])
        }
        _ => return Err(invalid()),
    };
    let paths = selected_sites(ctx, pin, row, copy, append, layout)?;
    let mut parsers = vec![];
    for (call, role) in direct.iter().zip([
        "scan",
        if slot >= 5 {
            "read_decimal"
        } else {
            "quoted_pin"
        },
    ]) {
        let key = &call.callee_impl_hash;
        let provider = package.tables["functions"].get(key).ok_or_else(invalid)?;
        let parser = crate::parser_proof::job(package, key, provider)?.ok_or_else(invalid)?;
        matching(&parser, &ctx["provider_checks"][key])?;
        require(
            parser["role"] == role
                && parser["source_member"] == sel["member"][1]
                && parser["contract_hash"] == call.required_contract_hash,
        )?;
        parsers.push(json!([key, parser["query_digest"]]));
    }
    Ok((
        calls.emitter,
        json!({"helper":pin,"job":job["query_digest"],"parsers":parsers,"sites":paths}),
    ))
}

// Concrete refinement of the selected scanner contract, restricted to
// successful consumption. A sentinel is absorbing for all later scans.
fn scan(input: &[u8], at: &mut usize, token: &[u8]) -> Result<()> {
    while input
        .get(*at)
        .is_some_and(|x| matches!(x, b' ' | b'\t' | b'\r' | b'\n'))
    {
        *at += 1;
    }
    require(input[*at..].starts_with(token))?;
    *at += token.len();
    let word = |x: &u8| x.is_ascii_alphanumeric() || *x == b'_';
    require(
        !token.last().is_some_and(word)
            || !input.get(*at).is_some_and(|x| word(x) || !x.is_ascii()),
    )
}
fn quoted(input: &[u8], at: &mut usize, key: &[u8]) -> Result<()> {
    scan(input, at, b"\"")?;
    require(key.len() == 64 && input[*at..].starts_with(key) && input.get(*at + 64) == Some(&34))?;
    *at += 65;
    Ok(())
}

fn validator(v: &LinkValidator, input: &[u8], links: &[u8]) -> Result<Value> {
    require(
        links.len() == 512
            && links
                .iter()
                .all(|x| x.is_ascii_digit() || matches!(x, b'a'..=b'f'))
            && v.heads.len() == 4
            && v.tails.len() == 4,
    )?;
    let mut out = Vec::new();
    let mut steps = vec![];
    let mut emit = |site: usize, b: &[u8]| {
        let start = out.len();
        out.extend_from_slice(b);
        steps.push((site, start, out.len()));
    };
    emit(
        2,
        b"mod slice { pub fn len(input: &[u8]) -> usize { input.len() } }\n",
    );
    for (slot, pair) in links.chunks_exact(128).enumerate() {
        emit(3, &v.heads[slot]);
        emit(4, b"pinned_");
        emit(5, &pair[..64]);
        emit(6, b"_");
        emit(7, &pair[64..]);
        emit(8, &v.tails[slot]);
    }
    emit(
        9,
        b"pub fn validate(input: &[u8], callee_arity: u8) -> bool ",
    );
    let mut at = 0;
    let mut ends = vec![];
    let markers: [&[u8]; 4] = [b"@capacity", b"@span", b"@offset", b"@read"];
    for token in v.shape.split(|b| *b == 32) {
        require(!token.is_empty())?;
        if let Some(i) = markers.iter().position(|&m| token == m) {
            let pair = &links[128 * i..128 * i + 128];
            scan(input, &mut at, b"call")?;
            scan(input, &mut at, b"(")?;
            quoted(input, &mut at, &pair[..64])?;
            scan(input, &mut at, b",")?;
            quoted(input, &mut at, &pair[64..])?;
            scan(input, &mut at, b",")?;
            emit(11, &token[1..]);
            emit(12, b"(");
        } else {
            scan(input, &mut at, token)?;
            emit(
                10,
                match token {
                    b"USize" => b"usize",
                    b"U8" => b"u8",
                    b"I32" => b"i32",
                    _ => token,
                },
            );
        }
        ends.push(at);
        emit(
            14,
            if matches!(token, b";" | b"{" | b"}" | b",") {
                b"\n"
            } else {
                b" "
            },
        );
    }
    scan(input, &mut at, b"")?;
    require(at == input.len())?;
    Ok(json!({"returned":out,"steps":steps,"token_ends":ends,"cleanup":exits(steps.len())}))
}

// Bytes 0..255 are constants. 256+j denotes the jth arbitrary link byte.
// This free sequence representation proves concatenation for all substitutions,
// even when the same temporary name is borrowed twice.
fn join(j: &LinkJoin) -> Result<Value> {
    let lit = |b: &[u8]| b.iter().copied().map(u16::from).collect::<Vec<_>>();
    let mut requests = vec![];
    require(j.tokens.last().is_some_and(Vec::is_empty))?;
    for token in &j.tokens {
        requests.push(
            if let Some(i) = LINK_JOIN_MARKERS.iter().position(|x| *x == token) {
                json!({"quoted":[64*i,64*i+64]})
            } else {
                json!({"scan":token})
            },
        );
    }
    let mut steps = vec![];
    let mut build = |owner: usize, parts: Vec<Vec<u16>>| {
        let mut name = vec![];
        for part in parts {
            let before = name.len();
            name.extend(part);
            steps.push(json!([steps.len() + 4, owner, before, name.len()]));
        }
        name
    };
    let parts = |base: u16| {
        vec![
            lit(b"pinned_"),
            (base..base + 64).collect(),
            lit(b"_"),
            (base + 64..base + 128).collect(),
        ]
    };
    let offset = build(0, parts(256));
    let read = build(1, parts(384));
    let [a, b, c, d] = j.chunks.each_ref().map(|x| lit(x));
    let result = build(2, vec![a, offset, b, read.clone(), c, read, d]);
    require(steps.len() == 15 && result.iter().all(|x| *x < 512))?;
    let cleanup = (0..=steps.len())
        .map(|at| {
            let mut stack = vec![];
            for op in &steps[..at] {
                let id = op[1].as_u64().ok_or_else(invalid)?;
                if matches!(op[0].as_u64(), Some(4 | 8 | 12)) {
                    require(id == stack.len() as u64)?;
                    stack.push(id);
                } else {
                    require(stack.last() == Some(&id))?;
                }
            }
            let transfer = if at == steps.len() { stack.pop() } else { None };
            stack.reverse();
            Ok(json!({"transfer":transfer,"release":stack}))
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(
        json!({"tokens":requests,"steps":steps,"returned":result,"cleanup":cleanup,
 "rejection_sites":["length or same implementation","nonhex link","sentinel","trailing bytes"],
 "rejected":[],"extent":"input length below USize::MAX so a parser sentinel is representable"}),
    )
}

// Given each verified parser step, the first failure returns empty before
// allocation of either name. Otherwise the final empty scan checks exhaustion.
// 'bad' indexes the first rejecting step, or count for no rejection.
fn acceptance(count: usize, len: usize) -> String {
    format!("(declare-const size Int)(declare-const same Bool)(declare-const hex Bool)
 (declare-const bad Int)(declare-const n Int)(declare-const end Int)
 (assert (and (<= 0 n) (< n 18446744073709551615) (<= 0 end n) (<= 0 bad {count}) (<= 0 size)))
 (define-fun first () Bool (or (distinct size 256) same))
 (define-fun cursor () Int (ite (< bad {count}) (+ n 1) end))
 (define-fun actual () Int (ite first 0 (ite hex (ite (> cursor n) 0 (ite (distinct cursor n) 0 {len})) 0)))
 (define-fun valid () Bool (and (= size 256) (not same) hex (= bad {count}) (= end n)))
 (assert (or (distinct actual (ite valid {len} 0)) (> cursor 18446744073709551615)))")
}
fn ownership(plan: &Value) -> Result<String> {
    let mut cases = vec![];
    for (at, exit) in plan["cleanup"]
        .as_array()
        .ok_or_else(invalid)?
        .iter()
        .enumerate()
    {
        let mut order = 0;
        for id in exit["release"].as_array().ok_or_else(invalid)? {
            order = 10 * order + id.as_u64().ok_or_else(invalid)? + 1;
        }
        let moved = exit["transfer"].as_u64().map_or(0, |x| x + 1);
        cases.push(format!(
            "(and (= at {at}) (or (distinct {order} releases) (distinct {moved} transfer)))"
        ));
    }
    Ok(format!("(declare-const at Int)
 (define-fun releases () Int (ite (= at 0) 0 (ite (<= at 4) 1 (ite (or (<= at 8) (= at 15)) 21 321))))
 (define-fun transfer () Int (ite (= at 15) 3 0))
 (assert (or {}))",cases.join(" ")))
}

pub(super) fn derive(package: &Package, dispatch: &SelectedDispatch, ctx: &Value) -> Result<Value> {
    let sel = dispatch.selection();
    require(sel == &ctx["selection"])?;
    let (Emitter::LinkValidator { validator: v, .. }, mut a) = helper(package, ctx, 3)? else {
        return Err(invalid());
    };
    let (Emitter::LinkJoin { join: j, .. }, mut b) = helper(package, ctx, 4)? else {
        return Err(invalid());
    };
    let gate = &sel["projection"]["body"]["statements"][13]["then_branch"][0]["condition"];
    let field = |predicate: &Value, id: usize| -> Result<Vec<u8>> {
        let rhs = &predicate["right"];
        let bytes: Vec<u8> = serde_json::from_value(rhs["bytes"].clone())?;
        require(
            predicate["operator"] == "not_equal"
                && predicate["left"] == json!({"kind":"binding","id":id})
                && rhs["kind"] == "byte_string"
                && rhs["length"] == bytes.len(),
        )?;
        Ok(bytes)
    };
    let input = field(&gate["right"], 15)?;
    let signature = field(&gate["left"]["right"], 14)?;
    let pins = field(&gate["left"]["left"]["right"], 5)?;
    let current = &sel["inputs"][2];
    require(
        current["rewrite"] == a["helper"]
            && current["member"] == sel["member"]
            && current["validator"]["links"].as_str().map(str::as_bytes) == Some(pins.as_slice())
            && !signature.is_empty(),
    )?;
    a["accepted"] = validator(&v, &input, &pins)?;
    a["subject"] = current["validator"].clone();
    b["formula"] = join(&j)?;
    let plan = &b["formula"];
    let count = j.tokens.len();
    let len = plan["returned"].as_array().ok_or_else(invalid)?.len();
    let queries = json!([
        a["accepted"]["cleanup"],
        exits(1),
        acceptance(count, len),
        ownership(plan)?
    ]);
    #[cfg(test)]
    {
        let mut changed = pins.clone();
        changed[0] = if changed[0] == 48 { 49 } else { 48 };
        assert!(validator(&v, &input, &changed).is_err());
        assert!(validator(&v, &input[..input.len() / 2], &pins).is_err());
        let mut wrong = ctx.clone();
        let key = a["parsers"][1][0].as_str().unwrap();
        wrong["provider_checks"][key]["query_digest"] = Value::Null;
        assert!(helper(package, &wrong, 3).is_err());
        eprintln!("verified guarded validator and symbolic join, refused altered link, truncated source and missing parser proof");
    }
    Ok(json!({"validator":a,"join":b,"queries":queries}))
}
