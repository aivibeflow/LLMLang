//! Discharge the reader endpoint separately without widening its contract.
use llmlang_spg::canonical_ast::empty_length_contract as EMPTY;

use super::*;
const MAX: u64 = u64::MAX;
fn eq(c: &Value, b: u32, op: &str, val: u64) -> Result<()> {
    require(
        c["kind"] == "compare"
            && c["left"] == bind(b)
            && c["operator"] == op
            && number(&c["right"])? == val,
    )
}
fn window(v: &Value, i: u64) -> Result<()> {
    require(v["kind"] == "range_slice" && v["base"] == bind(0))?;
    for (side, base) in [("start", 7), ("end", 8)] {
        let e = &v[side];
        require(
            e["kind"] == "index" && e["base"] == bind(base) && number(&e["index"])? == i && i < 8,
        )?;
    }
    Ok(())
}
fn empty(p: &Value, stmt: &Value, path: &str) -> Result<()> {
    let c = &stmt["value"];
    let r = &c["reference"];
    let name = r["qualified_interface"].as_str().ok_or_else(invalid)?;
    let v = &p["selection"][VECTOR_PROVIDER_KEY]["bindings"][name];
    require(
        stmt["kind"] == "return"
            && c["kind"] == "package_call"
            && c["arguments"] == json!([{"kind":"byte_string","bytes":[],"length":0}])
            && vector_operation(c) == Some(VectorOp::Clone)
            && r["required_interface_hash"] == v["interface"]
            && r["required_contract_hash"] == v["contract"]
            && r["function_signature_hash"] == v["signature"]
            && c["signature"]["result"] == "Vector<U8>",
    )?;
    let site = format!("/canonical_body{path}/value");
    require(
        array(&p["staged_dependencies"])?
            .iter()
            .filter(|d| {
                d["call_site"] == site
                    && d["impl_hash"] == v["implementation"]
                    && d["binding_scope"] == p["selection"]["member"]
            })
            .count()
            == 1,
    )?;
    require(
        array(&p["conditional_safety"]["normal_exits"])?
            .iter()
            .filter(|e| {
                e["path"] == path && e["transfer"] == "empty owner" && e["remaining_owners"] == 0
            })
            .count()
            == 1,
    )
}
// Exact AST matching controls where expressions can be evaluated. The two
// sentinel expressions are both branch-local and are never hoisted.
pub(super) fn derive(
    p: &Value,
    reader: &Value,
    selection: &Value,
) -> Result<Vec<(String, String)>> {
    let sel = &p["selection"];
    let q = &p["conditional_safety"]["queries"];
    let pin = sel["calls"][0]["impl_hash"].as_str().ok_or_else(invalid)?;
    let f = &sel["selected"]["bindings"][reader_name(sel).ok_or_else(invalid)?];
    let c = &p["provider_checks"][pin];
    require(
        f["implementation"] == pin
            && f["binding"] == sel["member"]
            && f["scope"] == sel["member"]
            && f["contract"] == EMPTY()
            && sel["calls"][0]["required_contract_hash"] == EMPTY()
            && c["implementation_hash"] == pin
            && c["body_hash"] == f["body"]
            && c["function_signature_hash"] == f["signature"]
            && c["contract_hash"] == EMPTY()
            && c["source_member"] == sel["member"][1]
            && c["scope"] == EXTENT
            && c["role"] == "field_end"
            && c["providers"] == json!([]),
    )?;
    require(reader == &json!(llmlang_spg::named_function_text::field_end_body()))?;
    let rr = &reader["statements"];
    let generic = crate::parser_proof::field_conditions(rr)?;
    require(
        c["query_digest"] == hash(&("llmlang-parser-source/v1", "field_end", &generic))?
            && q[1]["inputs"]["reader"] == pin
            && q[1]["inputs"]["size"] == crate::parser_proof::header(&rr[2]["initializer"])?,
    )?;
    let s = &sel["projection"]["body"]["statements"];
    let a = &s[5]["body"];
    for i in 0..5 {
        require(s[i]["kind"] == "let" && s[i]["id"] == 6 + i)?;
    }
    require(
        s[0]["initializer"] == json!({"kind":"slice_len","operand":bind(0)})
            && number(&s[3]["initializer"])? == 0
            && number(&s[4]["initializer"])? == 0,
    )?;
    let call = &a[0]["initializer"];
    let count = number(&s[5]["condition"]["right"])?;
    eq(&s[5]["condition"], 10, "less", 8)?;
    require(
        s[5]["kind"] == "while"
            && array(a)?.len() == 8
            && a[0]["id"] == 11
            && a[0]["kind"] == "let"
            && call["kind"] == "direct_call"
            && call["reference"] == sel["calls"][0]
            && call["arguments"] == json!([bind(0), bind(9)])
            && call["signature"]
                == json!({"argument_roles":["shared","value"],"parameters":["Sequence<U8>","usize"],"result":"usize"})
            && a[1]["condition"]
                == json!({"kind":"compare","left":bind(11),"operator":"greater","right":bind(6)})
            && a[1]["else_branch"] == json!([])
            && step(&a[2], 9)? == 4
            && step(&a[7], 10)? == 1
            && a[6]["place"] == json!({"kind":"local","id":9})
            && a[6]["value"] == bind(11),
    )?;
    // scan and windows regenerate the ordered-field, digit and array VCs.
    let mut plan = Plan::default();
    plan.scan(array(s)?, sel)?;
    require(array(q)?.get(..3) == Some(plan.queries.as_slice()))?;
    let checks = &a[3]["then_branch"];
    let digit = &checks[2];
    let arms = &digit["body"][0]["arms"];
    let ord = disjunction(&a[3]["condition"]);
    require(ord.len() == 4)?;
    for (x, i) in ord.iter().zip([0, 2, 3, 6]) {
        eq(x, 10, "equal", i)?;
    }
    require(
        a[3]["else_branch"] == json!([])
            && array(checks)?.len() == 3
            && checks[0]["condition"]["operator"] == "not_equal"
            && checks[0]["condition"]["left"]
                == json!({"kind":"checked_arithmetic","operator":"subtract","left":bind(11),"right":bind(9)})
            && number(&checks[0]["condition"]["right"])? == 64
            && checks[0]["else_branch"] == json!([])
            && checks[1]["id"] == 12
            && digit["condition"]
                == json!({"kind":"compare","operator":"less","left":bind(12),"right":bind(11)})
            && array(&digit["body"])?.len() == 2
            && step(&digit["body"][1], 12)? == 1
            && array(arms)?.len() == 2
            && arms[0]["statements"] == json!([])
            && arms[1]["pattern"]["kind"] == "wildcard",
    )?;
    // Earlier returns have identical owner semantics. Header failure is
    // unreachable at MAX. Malformed fixed-length or hex fields can still exit.
    for (b, path) in [
        (&a[1]["then_branch"], "5/body/1/then_branch"),
        (
            &checks[0]["then_branch"],
            "5/body/3/then_branch/0/then_branch",
        ),
        (
            &arms[1]["statements"],
            "5/body/3/then_branch/2/body/0/arms/1/statements",
        ),
        (&s[8]["then_branch"], "8/then_branch"),
    ] {
        require(array(b)?.len() == 1)?;
        empty(p, &b[0], &format!("/body/statements/{path}/0"))?;
    }
    // Platform comparisons precede cursor mismatch. Both arms only read
    // initialized offsets or proven subranges and cannot change the cursor.
    let modes = disjunction(&s[6]["condition"]);
    require(modes.len() == 3)?;
    for (term, m) in modes.iter().zip([4, 3, 2]) {
        eq(term, 4, "equal", m)?;
    }
    for branch in ["then_branch", "else_branch"] {
        let arm = &s[6][branch];
        let v = &arm[0]["initializer"];
        require(
            array(arm)?.len() == 1
                && arm[0]["kind"] == "temp_let"
                && arm[0]["id"] == 2147483648u32
                && v["kind"] == "logical_and",
        )?;
        for (side, i) in [("left", 4), ("right", 5)] {
            let pred = &v[side];
            require(pred["kind"] == "compare" && pred["operator"] == "equal")?;
            if branch == "then_branch" {
                window(&pred["left"], i)?;
                literal(&pred["right"])?;
            } else {
                for (operand, id) in [("left", 7), ("right", 8)] {
                    let e = &pred[operand];
                    require(
                        e["kind"] == "index" && e["base"] == bind(id) && number(&e["index"])? == i,
                    )?;
                }
            }
        }
    }
    require(
        s[7]["kind"] == "let"
            && s[7]["id"] == 13
            && s[7]["initializer"] == bind(2147483648)
            && disjunction(&s[8]["condition"])[0]
                == &json!({"kind":"compare","operator":"not_equal","left":bind(9),"right":bind(6)}),
    )?;
    require(sel == selection)?;
    let mut out = vec![];
    let stride = u64::from(u32::MAX) + 4;
    // All byte values are covered by the existing replayed LE32 and
    // caller_extent VCs. The next step only needs their common size range.
    let mut upper = 0u64;
    for i in 0..count {
        let next = upper.checked_add(stride).ok_or_else(invalid)?;
        out.push((format!("guard/{i}"),format!("(declare-const pos Int)(declare-const size Int)(assert (and (<= 0 pos {upper}) (<= 0 size 4294967295)))(define-fun start () Int (+ pos 4))(define-fun end () Int (+ start size))(assert (not (and (not (> pos {MAX})) (not (< (- {MAX} pos) 4)) (not (> size (- (- {MAX} pos) 4))) (<= start end {next}) (< end {MAX}))))")));
        upper = next;
    }
    require(q[1]["inputs"]["max_consumed"] == upper && upper < MAX)?;
    out.push((
        "mismatch".into(),
        format!(
            "(declare-const pos Int)(assert (<= 0 pos {upper}))(assert (not (distinct pos {MAX})))"
        ),
    ));
    Ok(out)
}

// Join the independent resource and return derivations by exact typed site.
use crate::native;
fn checked(ok: bool, why: &str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(validation(why))
    }
}
fn strv(v: &Value) -> Result<&str> {
    v.as_str().ok_or_else(invalid)
}
fn records(t: &Value) -> [&Value; 6] {
    [
        &t["helpers"][0],
        &t["helpers"][1],
        &t["links"]["validator"],
        &t["links"]["join"],
        &t["decimal"]["offset"],
        &t["decimal"]["read"],
    ]
}
fn exits_and_sites(d: &SelectedDispatch, p: &Value, resource: &Value, plan: &Plan) -> Result<()> {
    let sel = d.selection();
    let trap = trap_name(sel).ok_or_else(invalid)?;
    let owner = &d.function().impl_hash;
    let sites = array(&resource["sites"])?;
    let exits = array(&resource["ordinary_exits"])?;
    checked(
        resource["fatal"] == "no successor"
            && sites.len() == 79
            && exits.len() == 39
            && plan.exits.len() == 17
            && plan.queries.len() == 30,
        "flow totals",
    )?;
    let mut tails = BTreeSet::new();
    for (e, r) in plan.exits.iter().zip(exits) {
        require(
            r["return"] == format!("{owner}{}", strv(&e["path"])?)
                && r["release"] == json!([])
                && e["remaining_owners"] == 0,
        )?;
        let t = &e["transfer"];
        if t == "empty owner" {
            require(r["transfer"] == json!({"fresh_empty":true}))?;
        } else if let Some(pin) = t["tail"].as_str() {
            require(
                tails.insert(pin)
                    && r["transfer"] == json!({"tail":pin})
                    && t["on_ordinary_error"] == "no initialized owner",
            )?;
        } else {
            require(
                r["transfer"] == json!({"move":t["move"]})
                    && t["length"] == plan.queries[29]["inputs"]["after"],
            )?;
        }
    }
    let deps = array(&p["staged_dependencies"])?;
    require(deps.len() == 16 && tails.len() == 6)?;
    for (i, q) in plan.queries[14..].iter().enumerate() {
        let x = &q["inputs"];
        let a = &sites[i];
        let path = strv(&x["path"])?;
        let op = &deps[i];
        checked(
            q["rule"] == "vector_site"
                && x["on_abort"] == "no successor"
                && a["site"] == format!("{owner}{path}")
                && op["call_site"] == format!("/canonical_body{path}")
                && op["impl_hash"] == x["provider"]
                && op["provided_contract_hash"] == x["contract"],
            "caller resource site",
        )?;
        if x["before"].is_null() {
            require(a["live"] == json!([]) && x["on_ordinary_error"] == "no initialized owner")?;
            if x["after"] == 0 {
                require(a["empty_copy"] == true && a["reserve"] == false)?;
            } else {
                require(
                    a["copy_into"] == plan.exits[16]["transfer"]["move"]
                        && a["on_push_error"] == trap,
                )?;
            }
        } else {
            require(
                a["append_to"] == plan.exits[16]["transfer"]["move"]
                    && a["live"] == json!([a["append_to"]])
                    && x["on_ordinary_error"] == "release frame once",
            )?;
        }
    }
    let mut used_sites = 16;
    let mut used_exits = 17;
    for (slot, record) in records(&p["returned_sequences"]).iter().enumerate() {
        let pin = strv(&record["helper"])?;
        require(sel["calls"][slot + 1]["impl_hash"] == pin && tails.remove(pin))?;
        let paths = array(&record["sites"])?;
        // Dependency order is canonical object order, whereas flow uses source
        // execution order. Join by caller and exact path, including both arms.
        let mut by_path = std::collections::BTreeMap::new();
        for site in sites {
            let key = strv(&site["site"])?;
            if key.starts_with(pin) {
                require(by_path.insert(key, site).is_none())?;
            }
        }
        let mut local = vec![];
        for path in paths {
            let key = format!(
                "{pin}{}",
                strv(path)?
                    .strip_prefix("/canonical_body")
                    .ok_or_else(invalid)?
            );
            local.push(by_path.remove(key.as_str()).ok_or_else(invalid)?);
        }
        require(by_path.is_empty())?;
        require(local.len() == paths.len())?;
        used_sites += local.len();
        let mut returns = std::collections::BTreeMap::new();
        for (site, path) in local.iter().zip(paths) {
            let at = format!(
                "{pin}{}",
                strv(path)?
                    .strip_prefix("/canonical_body")
                    .ok_or_else(invalid)?
            );
            require(site["site"] == at)?;
            if site["empty_copy"] == true {
                let release = array(&site["live"])?.iter().rev().collect::<Vec<_>>();
                require(
                    returns
                        .insert(
                            at.strip_suffix("/value").ok_or_else(invalid)?.to_owned(),
                            json!(release),
                        )
                        .is_none(),
                )?;
            }
        }
        let trace = &record[["match", "match", "accepted", "formula", "frame", "frame"][slot]];
        let mut owners = Vec::<u64>::new();
        // Every successful step, including repeated visits to the same loop
        // site, starts with precisely the initialized prefix. Only successful
        // copy extends it. No step is taken past an abort.
        for step in array(&trace["steps"])? {
            let idx = if slot < 2 { &step["site"] } else { &step[0] };
            let site = local
                .get(usize::try_from(idx.as_u64().ok_or_else(invalid)?).map_err(|_| invalid())?)
                .ok_or_else(invalid)?;
            require(site["live"] == json!(owners))?;
            if let Some(id) = site["copy_into"].as_u64() {
                require(!owners.contains(&id) && site["on_push_error"] == trap)?;
                owners.push(id);
            } else {
                require(
                    site["append_to"].as_u64() == Some(*owners.last().ok_or_else(invalid)?)
                        && site["reserve"] == native::VECTOR_RESERVE,
                )?;
            }
            if slot == 3 {
                require(step[1] == owners.len() - 1)?;
            }
        }
        let moved = owners.pop().ok_or_else(invalid)?;
        owners.reverse();
        let mut success = false;
        for e in &exits[17..] {
            let path = strv(&e["return"])?;
            if !path.starts_with(pin) {
                continue;
            }
            used_exits += 1;
            if e["transfer"]["fresh_empty"] == true {
                require(returns.remove(path).as_ref() == Some(&e["release"]))?;
            } else {
                require(
                    !success
                        && e["transfer"] == json!({"move":moved})
                        && e["release"] == json!(owners),
                )?;
                success = true;
            }
        }
        require(success && returns.is_empty())?;
    }
    require(tails.is_empty() && used_exits == exits.len() && used_sites == sites.len())
}

pub(super) fn branch_paths(p: &Value, d: &SelectedDispatch) -> Result<()> {
    let sel = d.selection();
    let s = &sel["projection"]["body"]["statements"];
    let plan = generate(d, p)?;
    let res = &p["source_reserve"];
    exits_and_sites(d, p, &res["subject"], &plan)?;
    require(
        plan.exits.len() == 17
            && res["subject"]["fatal"] == "no successor"
            && res["checks"][12]["name"] == "terminal",
    )?;
    for e in &plan.exits {
        let path = strv(&e["path"])?;
        let stmt = sel["projection"].pointer(path).ok_or_else(invalid)?;
        require(stmt["kind"] == "return")?;
        if e["transfer"] == "empty owner" {
            empty(p, stmt, path)?;
        }
    }
    // Successful windows dominate all tails. Modes 4..1 exit in the
    // selected arm on either guard outcome. Other modes fall through.
    window(&s[9]["initializer"], 7)?;
    window(&s[10]["initializer"], 1)?;
    for i in 0..6 {
        let stmt = &s[11 + i];
        let branch = array(&stmt["then_branch"])?;
        require(stmt["kind"] == "if" && stmt["else_branch"] == json!([]))?;
        if i < 4 {
            eq(&stmt["condition"], 4, "equal", (4 - i) as u64)?;
            require(
                branch.len() == 2
                    && branch[0]["kind"] == "if"
                    && branch[0]["else_branch"] == json!([])
                    && array(&branch[0]["then_branch"])?.len() == 1,
            )?;
            let terms = disjunction(&branch[0]["condition"]);
            if i < 3 {
                require(
                    terms.len() == 7
                        && terms
                            .iter()
                            .all(|x| x["kind"] == "compare" && x["operator"] == "not_equal"),
                )?;
            } else {
                require(
                    terms.len() == 4
                        && terms[0]["left"] == bind(14)
                        && terms[0]["operator"] == "not_equal"
                        && terms[2..].iter().all(|x| x["left"] == bind(1)),
                )?;
            }
        } else {
            require(
                branch.len() == 1
                    && stmt["condition"]["left"] == bind(14)
                    && stmt["condition"]["operator"] == "equal",
            )?;
            literal(&stmt["condition"]["right"])?;
        }
        let call = &branch.last().ok_or_else(invalid)?["value"];
        require(
            call["kind"] == "direct_call"
                && call["reference"] == sel["calls"][1 + i]
                && call["reference"]["required_contract_hash"] == EMPTY(),
        )?;
    }
    require(
        s[17]["condition"]["left"] == bind(14)
            && s[17]["condition"]["operator"] == "not_equal"
            && s[19]["condition"]["kind"] == "logical_not",
    )?;
    Ok(())
}
