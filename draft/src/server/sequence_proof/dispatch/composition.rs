//! Replayable implications from a fresh private dispatch derivation. The
//! arithmetic checker knows nothing about packages. Reconstruct every wire
//! here from the sealed selection, never from submitted proof metadata.
use super::*;
use crate::sequence_certificates as cert;
use llmlang_spg::VerificationCertificate;

// Replay the ownership automaton on every prefix of the selected successful
// trace. A failed operation has not created a new owner. An ordinary bridge
// error releases the initialized prefix in reverse. A termination event has
// no successor, so neither a release nor a transfer is inferred on that edge.
fn tail(out: &mut Vec<(String, String)>, report: &Value, slot: usize, fact: &Value) -> Result<()> {
    let plan = match slot {
        0 | 1 => &fact["match"],
        2 => &fact["accepted"],
        3 => &fact["formula"],
        _ => &fact["frame"],
    };
    let steps = array(&plan["steps"])?;
    let n = steps.len();
    let sites = array(&fact["sites"])?;
    let mut clones = vec![];
    let [copy, extend] = vector_names(&report["selection"]).ok_or_else(invalid)?;
    for path in sites {
        let mut matching = array(&report["provider_dependencies"])?
            .iter()
            .filter(|dep| dep["caller_impl_hash"] == fact["helper"] && dep["call_site"] == *path);
        let dep = matching.next().ok_or_else(invalid)?;
        let clone = match dep["qualified_interface"].as_str() {
            Some(name) if name == copy => true,
            Some(name) if name == extend => false,
            _ => return Err(invalid()),
        };
        require(
            array(&report["staged_dependencies"])?.iter().any(|caller| {
                caller["impl_hash"] == dep["impl_hash"]
                    && caller["required_contract_hash"] == dep["required_contract_hash"]
                    && caller["candidate_version"] == dep["candidate_version"]
                    && caller["qualified_interface"] == dep["qualified_interface"]
            }) && matching.next().is_none()
                && dep["status"] == "VERIFIED"
                && dep["assumptions"] == json!([])
                && dep["binding_scope"] == report["selection"]["member"],
        )?;
        clones.push(clone);
    }
    let mut owners = Vec::new();
    let mut lengths = Vec::new();
    let ordinal =
        |v: &Value| usize::try_from(v.as_u64().ok_or_else(invalid)?).map_err(|_| invalid());
    for at in 0..=n {
        if slot == 3 {
            // Recompute reverse destruction from initialization order,
            // independently of the reported join cleanup schedule.
            let record = &plan["cleanup"][at];
            let moved = (at == n).then(|| owners.len().checked_sub(1)).flatten();
            let release = (0..owners.len())
                .rev()
                .filter(|i| Some(*i) != moved)
                .collect::<Vec<_>>();
            require(record == &json!({"release":release,"transfer":moved}))?;
        }
        let Some(step) = steps.get(at) else { break };
        let (site, owner, old, new) = match slot {
            0 | 1 => (ordinal(&step["site"])?, 0, &step["before"], &step["after"]),
            3 => (ordinal(&step[0])?, ordinal(&step[1])?, &step[2], &step[3]),
            _ => (ordinal(&step[0])?, 0, &step[1], &step[2]),
        };
        if *clones.get(site).ok_or_else(invalid)? {
            require(owner == owners.len())?;
            owners.push(at);
            lengths.push(0usize);
        }
        let len = lengths.get_mut(owner).ok_or_else(invalid)?;
        require(ordinal(old)? == *len && ordinal(new)? >= *len)?;
        *len = ordinal(new)?;
    }
    require(
        lengths.last() == Some(&array(&plan["returned"])?.len())
            && (slot == 3 || owners.len() == 1),
    )?;
    // at counts completed requests. A returning result reaches all n
    // postconditions. Rejection clones have their own empty return.
    for (id, start) in owners.iter().enumerate() {
        let last = id + 1 == owners.len();
        let release = if last {
            format!("(and (< {start} at) (< at {n}))")
        } else {
            format!("(< {start} at)")
        };
        let transfer = if last {
            format!("(= at {n})")
        } else {
            "false".to_owned()
        };
        out.push((format!("tail/{slot}/{id}"),format!("(declare-const at Int)(assert (<= 0 at {n}))
(define-fun created () Bool (< {start} at))
(define-fun released () Bool {release})
(define-fun moved () Bool {transfer})
(assert (not (and (= created (or released moved)) (not (and released moved)) (=> moved (= at {n})))))")));
    }
    Ok(())
}

pub(super) fn claims(report: &Value) -> Result<Vec<(String, String)>> {
    let mut input = report.clone();
    let digest = input.as_object_mut().and_then(|v| v.remove("digest")).ok_or_else(invalid)?;
    require(digest == requirements_digest(&input)?)?;
    let sel = &report["selection"];
    let body = array(&sel["projection"]["body"]["statements"])?;
    let calls = array(&sel["calls"])?;
    let safety = &report["conditional_safety"];
    let exits = array(&safety["normal_exits"])?;
    let queries = array(&safety["queries"])?;
    let tails = &report["returned_sequences"];
    require(body.len() == 27 && calls.len() == 8 && exits.len() == 17 && queries.len() == 30)?;
    let mut out = Vec::new();
    let max = u64::MAX;
    let limit = u32::MAX as u64;
    let scan = &body[5];
    let slots = number(&scan["condition"]["right"])?;
    let header = step(&scan["body"][2], 9)?;
    let reader = serde_json::to_value(llmlang_spg::named_function_text::field_end_body())?;
    let size = crate::parser_proof::header(&reader["statements"][2]["initializer"])?;
    require(
        slots == 8
            && header == 4
            && step(&scan["body"][7], 10)? == 1
            && queries[1]["inputs"]["size"] == size
            && queries[1]["inputs"]["reader"] == calls[0]["impl_hash"],
    )?;
    let cap = slots * (limit + header);
    require(queries[1]["inputs"]["max_consumed"] == cap)?;
    // LE32's actual selected expression, including the USize endpoint.
    let bytes = ["a", "b", "c", "d"]
        .map(|x| format!("(declare-const {x} Int)(assert (<= 0 {x} 255))"))
        .concat();
    for (label, goal) in [
        ("lower", format!("(<= 0 {size})")),
        ("upper", format!("(<= {size} {limit})")),
    ] {
        out.push((
            format!("le32/{label}"),
            format!("{bytes}(assert (not {goal}))"),
        ));
    }
    // Unroll the exact fixed trip count. Entry cursor zero, success
    // cursor = start+size, failed scans return before either loan.
    for i in 0..slots {
        let prior = i * (limit + header);
        let next = prior + limit + header;
        out.push((format!("scan/{i}"),format!("(declare-const pos Int)(declare-const size Int)
(assert (<= 0 pos {prior}))(assert (<= 0 size {limit}))
(define-fun start () Int (+ pos {header}))(define-fun end () Int (+ start size))
(assert (not (and (< pos start) (<= start end) (<= end {next}) (< end {max}) (<= 0 (- end start) {limit}))))")));
    }
    // Reconstruct the dominating return guard and the two exact borrowed
    // fields. This tightens initialized_window's loose bound for parsers.
    let stop = disjunction(&body[8]["condition"])[0];
    require(
        stop["operator"] == "not_equal"
            && stop["left"] == bind(9)
            && stop["right"] == bind(6)
            && body[8]["then_branch"][0]["kind"] == "return",
    )?;
    for (stmt, id) in [(&body[9], 14), (&body[10], 15)] {
        let v = &stmt["initializer"];
        let i = number(&v["start"]["index"])?;
        require(
            stmt["id"] == id
                && v["kind"] == "range_slice"
                && v["base"] == bind(0)
                && v["start"]["base"] == bind(7)
                && v["end"]["base"] == bind(8)
                && v["start"]["index"] == v["end"]["index"]
                && i < slots,
        )?;
        out.push((format!("loan/{id}/{i}"),format!("(declare-const pos Int)(declare-const n Int)(declare-const lo Int)(declare-const hi Int)
(assert (= n pos))(assert (<= pos {cap}))(assert (<= 0 lo hi pos))(assert (<= (- hi lo) {limit}))
(assert (not (and (<= hi n) (< n {max}) (<= (+ (- hi lo) 1) {max}))))")));
    }
    let guard = &body[19]["condition"]["operand"];
    require(guard["reference"] == calls[7] && guard["arguments"] == json!([bind(15), bind(16)]))?;
    // Pair each *occurrence*, including each selected contract, with the
    // established returned-content relation and its actual caller loans.
    let facts = [
        &tails["helpers"][0],
        &tails["helpers"][1],
        &tails["links"]["validator"],
        &tails["links"]["join"],
        &tails["decimal"]["offset"],
        &tails["decimal"]["read"],
    ];
    for (i, fact) in facts.iter().enumerate() {
        let branch = array(&body[11 + i]["then_branch"])?;
        let ret = branch.last().ok_or_else(invalid)?;
        let call = &ret["value"];
        let path = format!(
            "/body/statements/{}/then_branch/{}",
            11 + i,
            branch.len() - 1
        );
        let exit = exits
            .iter()
            .find(|e| e["path"] == path)
            .ok_or_else(invalid)?;
        let args = if matches!(i, 2 | 3) {
            json!([bind(15), bind(5)])
        } else {
            json!([bind(15)])
        };
        require(
            ret["kind"] == "return"
                && call["reference"] == calls[i + 1]
                && call["arguments"] == args
                && calls[i + 1]["impl_hash"] == fact["helper"]
                && exit["transfer"]["tail"] == fact["helper"]
                && exit["transfer"]["on_ordinary_error"] == "no initialized owner"
                && exit["remaining_owners"] == 0,
        )?;
        tail(&mut out, report, i, fact)?;
        if i >= 4 {
            continue;
        }
        let terms = disjunction(&branch[0]["condition"]);
        require(branch[0]["then_branch"][0]["kind"] == "return")?;
        let n = if i < 3 {
            require(
                terms.len() == 7
                    && terms[6]["left"] == bind(15)
                    && terms[6]["operator"] == "not_equal",
            )?;
            if i < 2 {
                require(terms[6]["right"]["bytes"] == fact["input"])?;
            } else {
                require(fact["subject"] == sel["inputs"][2]["validator"])?;
            }
            literal(&terms[6]["right"])?.len() as u64
        } else {
            require(
                terms.len() == 4
                    && terms[1]["operator"] == "not_equal"
                    && terms[1]["left"] == json!({"kind":"slice_len","operand":bind(5)}),
            )?;
            number(&terms[1]["right"])?
        };
        if i >= 2 {
            let links = if i == 2 {
                literal(&terms[4]["right"])?.len() as u64
            } else {
                n
            };
            out.push((
                format!("links/{i}"),
                format!("(declare-const n Int)(assert (= n {links}))(assert (not (< n {max})))"),
            ));
        }
        if i < 3 {
            require(n > 0 && n <= limit)?;
        }
    }
    // Each vector postcondition is conditional on return. Check unique
    // indexing for the actual prefix and appended lengths. Do not derive
    // availability, an ordinary error return, or unwinding from it.
    let mut live = None;
    for q in &queries[14..] {
        let site = &q["inputs"];
        let after = site["after"].as_u64().ok_or_else(invalid)?;
        let path = site["path"].as_str().ok_or_else(invalid)?;
        require(
            q["rule"] == "vector_site"
                && site["on_abort"] == "no successor"
                && site["before"] == json!(live),
        )?;
        let before = live.unwrap_or(0);
        let len = after.checked_sub(before).ok_or_else(invalid)?;
        if live.is_none() {
            require(
                site["predicate"] == "clones_sequence(value)"
                    && site["on_ordinary_error"] == "no initialized owner",
            )?;
        } else {
            require(
                site["predicate"] == "appends_clones_in_order(output, source)"
                    && site["on_ordinary_error"] == "release frame once",
            )?;
        }
        if after == 0 {
            require(exits.iter().any(|e| {
                e["path"] == path.strip_suffix("/value").unwrap_or("")
                    && e["transfer"] == "empty owner"
                    && e["remaining_owners"] == 0
            }))?;
            // There are no valid indices on this path. Check the
            // empty return's acquisition/transfer against its exact clone
            // argument, including the no-owner ordinary-error branch.
            let arg = &sel["projection"].pointer(path).ok_or_else(invalid)?["arguments"][0];
            let size = literal(arg)?.len();
            let held = usize::from(site["before"].is_number());
            let moved = usize::from(site["predicate"] == "clones_sequence(value)");
            out.push((
                format!("owner{path}"),
                format!(
                    "(declare-const returned Bool)
(assert (not (and (= {size} 0) (= (ite returned (+ {held} 1) {held}) (ite returned {moved} 0)))))"
                ),
            ));
            continue;
        } else {
            live = Some(after);
        }
        out.push((format!("owner{path}"),format!("(declare-const k Int)(assert (<= 0 k))(assert (< k {after}))
(assert (not (ite (< k {before}) (< (- k {before}) 0) (and (<= 0 (- k {before})) (< (- k {before}) {len}) (= (+ {before} (- k {before})) k)))))")));
    }
    require(
        live.is_some()
            && exits[16]["transfer"]["length"] == json!(live)
            && exits[16]["remaining_owners"] == 0,
    )?;
    // Use the exact typed decimal query already bound to the selected
    // providers. Recompute it from live inputs on both issuance and replay.
    let sign = tails["decimal"]["queries"][0]
        .as_str()
        .ok_or_else(invalid)?;
    out.push(("decimal/sign".into(), sign.to_owned()));
    // Preserve the original obligations verbatim, including repeated
    // rejection queries. The ordinal is part of the premise key.
    let links = array(&tails["links"]["queries"])?;
    let decimal = array(&tails["decimal"]["queries"])?;
    require(links.len() == 4 && decimal.len() == 11)?;
    let mut add = |name: String, query: &Value| -> Result<()> {
        out.push((name, query.as_str().ok_or_else(invalid)?.to_owned()));
        Ok(())
    };
    add("rewrite/0".into(), &tails["induction"])?;
    for (i, helper) in array(&tails["helpers"])?.iter().enumerate() {
        for (j, arm) in ["match", "mismatch"].iter().enumerate() {
            add(
                format!("rewrite/{}", 1 + i * 2 + j),
                &helper[*arm]["cleanup_vc"],
            )?;
        }
    }
    for (i, query) in links.iter().enumerate() {
        add(format!("links/semantic/{i}"), query)?;
    }
    for (i, query) in decimal.iter().enumerate().skip(1) {
        // Append the two shared parser obligations after the existing
        // emitter checks, preserving the previous proof order.
        if matches!(i, 6 | 7) {
            continue;
        }
        if matches!(i, 3 | 8) {
            // Tie both projections to the independent walk over the typed
            // clone/append arguments, including each operand binding.
            let role = if i == 3 { "offset" } else { "read" };
            let frame = &tails["decimal"][role]["frame"]["returned"];
            let (actual, spec) =
                cert::frame_words(query.as_str().ok_or_else(invalid)?).ok_or_else(invalid)?;
            require(actual == spec && actual.len() == array(frame)?.len())?;
            for (term, byte) in actual.iter().zip(array(frame)?) {
                require(match term {
                    cert::FrameByte::Literal(n) => byte == *n,
                    cert::FrameByte::Lane(binding, index) => *byte == json!([binding, index]),
                })?;
            }
        }
        add(format!("decimal/{i}"), query)?;
    }
    let parsers = array(&tails["decimal"]["offset"]["parsers"])?;
    require(
        parsers.len() == 2
            && tails["decimal"]["read"]["parsers"] == tails["decimal"]["offset"]["parsers"],
    )?;
    for (index, role) in ["scan", "read_decimal"].iter().enumerate() {
        let binding = &parsers[index];
        let pin = binding[0].as_str().ok_or_else(invalid)?;
        let check = &report["provider_checks"][pin];
        let i = 6 + index;
        let wire = decimal[i].as_str().ok_or_else(invalid)?;
        require(
            check["kind"] == "checked_parser_source"
                && check["status"] == "VERIFIED"
                && check["source_member"] == sel["member"][1]
                && check["scope"] == EXTENT
                && check["role"] == *role
                && check["implementation_hash"] == pin
                && check["query_digest"] == binding[1]
                && binding[1] == hash(&("llmlang-parser-source/v1", role, wire))?,
        )?;
        add(format!("decimal/{i}"), &decimal[i])?;
    }
    Ok(out)
}

pub(super) fn key(report: &Value, name: &str, wire: &str) -> Result<String> {
    hash(&("dispatch-premise/v2", &report["digest"], name, wire))
}

fn replay(report: &Value, proofs: &[Value]) -> Result<Vec<Value>> {
    let expected = claims(report)?;
    require(expected.len() == proofs.len())?;
    expected
        .into_iter()
        .zip(proofs)
        .map(|((name, wire), proof)| {
            let k = key(report, &name, &wire)?;
            let fragments = match proof["format"].as_str() {
                Some(cert::FRAGMENTS) => true,
                Some(cert::FORMAT) => false,
                _ => return Err(invalid()),
            };
            let certificate: VerificationCertificate = serde_json::from_value(proof.clone())?;
            let mut checked = json!({});
            require(
                certificate.fits_local_run()
                    && cert::replay(&wire, &k, &certificate, fragments, &mut checked),
            )?;
            Ok(json!({"name":name,"wire":wire,"replay":checked}))
        })
        .collect()
}

pub(crate) fn certify(report: &Value) -> Result<Vec<Value>> {
    let mut proofs = vec![];
    for (name, wire) in claims(report)? {
        let mut check = json!({});
        cert::record(&wire, &key(report, &name, &wire)?, &mut check, true);
        proofs.push(
            check
                .get("checked_certificate")
                .ok_or_else(|| {
                    validation(format!("missing dispatcher premise certificate for {name}"))
                })?
                .clone(),
        );
    }
    replay(report, &proofs)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires the actual selected private dispatcher report"]
    fn selected_semantic_certificates() {
        let report: Value = serde_json::from_slice(
            &std::fs::read(std::env::var_os("LLMLANG_DISPATCH_REPORT").unwrap()).unwrap(),
        )
        .unwrap();
        let checked = certify(&report).unwrap();
        let mut proofs: Vec<_> = checked
            .iter()
            .map(|c| c["replay"]["checked_certificate"].clone())
            .collect();
        let ordinal = |label: &str| checked.iter().position(|c| c["name"] == label).unwrap();
        assert_eq!(proofs.len(), 58);
        for (label, from, to) in [
            ("decimal/6", "(<= 0 next 255)", "(<= 0 next 256)"),
            ("decimal/6", "(<= 65 x 90)", "(<= 66 x 90)"),
            ("decimal/6", "(= next 32)", "(= next 33)"),
            ("decimal/6", "(< next 128)", "(< next 129)"),
            ("decimal/6", "(> width (- n at))", "(>= width (- n at))"),
            (
                "decimal/6",
                "(ite blocked fail end)",
                "(ite blocked end fail)",
            ),
            ("decimal/7", "(- byte 48)", "(- byte 47)"),
            ("decimal/7", "(* value 10)", "(* value 11)"),
            ("decimal/7", "(> digit 7)", "(> digit 8)"),
            ("decimal/7", "(> (- at first) 1)", "(> (- at first) 2)"),
            ("decimal/7", "(octet 65536)", "(octet 65535)"),
            (
                "decimal/7",
                "(div value scale) 256",
                "(div value scale) 255",
            ),
            ("decimal/7", "(* 16777216", "(* 16777215"),
            (
                "decimal/7",
                "(<= 0 value 2147483647)",
                "(<= 0 value 4294967296)",
            ),
            ("decimal/6", "((x Int))", "((x Bool))"),
            ("decimal/7", "(octet 1)", "(octet 0)"),
            ("decimal/7", "(div value scale)", "(div value foo)"),
            ("decimal/3", "(octet 1 0)", "(octet 2 0)"),
            ("decimal/3", "(octet 1 0)", "(octet 1 1)"),
            ("decimal/3", "(octet 1 3)", "(octet 1 4)"),
            ("decimal/3", "byte34 () Int 99", "byte34 () Int 98"),
            ("decimal/8", "(distinct 24 24)", "(distinct 24 23)"),
            ("decimal/8", "(distinct byte15", "(distinct byte16"),
            ("decimal/8", "(Int Int) Int", "(Int Int) Bool"),
            ("decimal/8", "(octet 5 0)", "(octet 5)"),
            (
                "decimal/1",
                "(+ n 1))\n(define-fun digit",
                "(+ n 2))\n(define-fun digit",
            ),
            ("decimal/9", "(>= first_bad 28)", "(> first_bad 41)"),
            (
                "links/semantic/2",
                "(distinct size 256)",
                "(distinct size 255)",
            ),
            (
                "rewrite/0",
                "(prior k) (source relative)",
                "(prior k) (source k)",
            ),
            ("rewrite/1", "(and (< at 28) (> at 0))", "false"),
        ] {
            let i = ordinal(label);
            let original = checked[i]["wire"].as_str().unwrap();
            let changed = original.replacen(from, to, 1);
            assert_ne!(original, changed);
            let key = key(&report, label, &changed).unwrap();
            let mut check = json!({});
            cert::record(&changed, &key, &mut check, true);
            assert!(check["checked_certificate"].is_null(), "{label}: {changed}");
            let cert: VerificationCertificate = serde_json::from_value(proofs[i].clone()).unwrap();
            // Even an intact trace transplanted behind the new key fails.
            let mut payload = key.into_bytes();
            payload.extend_from_slice(&cert.payload()[64..]);
            let bad = VerificationCertificate::for_local_run(cert::FRAGMENTS, &payload)
                .unwrap()
                .unwrap();
            assert!(!cert::replay(
                &changed,
                std::str::from_utf8(&payload[..64]).unwrap(),
                &bad,
                true,
                &mut check
            ));
        }
        for label in [
            "decimal/6",
            "decimal/7",
            "decimal/3",
            "decimal/8",
            "rewrite/1",
            "links/semantic/2",
        ] {
            let i = ordinal(label);
            let proof: VerificationCertificate = serde_json::from_value(proofs[i].clone()).unwrap();
            let bytes = proof.payload();
            for n in [64, 65, bytes.len() - 1] {
                let short = VerificationCertificate::for_local_run(cert::FRAGMENTS, &bytes[..n])
                    .unwrap()
                    .unwrap();
                assert!(!cert::replay(
                    checked[i]["wire"].as_str().unwrap(),
                    std::str::from_utf8(&bytes[..64]).unwrap(),
                    &short,
                    true,
                    &mut json!({})
                ));
            }
        }
        let mut changed = report.clone();
        changed["returned_sequences"]["decimal"]["offset"]["frame"]["returned"][35] = json!([2, 0]);
        assert!(claims(&changed).is_err());
        for i in 6..=7 {
            let mut changed = report.clone();
            let id = report["returned_sequences"]["decimal"]["offset"]["parsers"][i - 6][0]
                .as_str()
                .unwrap();
            changed["provider_checks"][id]["source_member"] = json!("linux");
            assert!(claims(&changed).is_err());
            let mut stale = report.clone();
            let wire = &mut stale["returned_sequences"]["decimal"]["queries"][i];
            *wire = json!(format!("{} ", wire.as_str().unwrap()));
            assert!(claims(&stale).is_err());
        }
        proofs.swap(ordinal("decimal/3"), ordinal("decimal/8"));
        assert!(replay(&report, &proofs).is_err());
    }
}
