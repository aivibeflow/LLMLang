//! Compositional safety conditions for a sealed, replayed row program.
//! The generic parser lemma requires a strict extent bound. The caller
//! discharges the excluded endpoint using its bounded LE32 loop. Tail
//! helpers prove only local relations. Never issue a publication verdict.
mod composition;
mod endpoint;
mod lemmas;
use crate::receipt_fields::{PRIMITIVE as PRIMITIVE_KEY, PROVIDER as VECTOR_PROVIDER_KEY};
pub(crate) use lemmas::{preview, Batch};
mod reserve;
pub(crate) use reserve::{prove_reserve, replay_resources};
pub(crate) use composition::certify;
use crate::{hash, validation, verification_runs, z3_solver::Outcome, Result, Server};
use llmlang_spg::hosted_vector::SelectedDispatch;
use super::{vector_operation, VectorOp};
use serde_json::{json, Value};
use std::{
    collections::BTreeSet,
    time::{Duration, Instant},
};

const EXTENT: &str =
    "valid typed slices with input length < USize::MAX (representable rejection sentinel)";
/// Recover the two unique providers from the sealed projection. The
/// publication field in this wire format is a role, independent of the
/// package slot carried by each checked reference.
pub(crate) fn vector_names(selection: &Value) -> Option<[&str; 2]> {
    fn visit<'a>(v: &'a Value, names: &mut [Option<&'a str>; 2]) -> Option<()> {
        match v {
            Value::Object(map) if v["kind"] == "package_call" => {
                let index = match vector_operation(v)? {
                    VectorOp::Clone => 0,
                    VectorOp::Extend => 1,
                    VectorOp::Push => return None,
                };
                let name = v["reference"]["qualified_interface"].as_str()?;
                if names[index].replace(name).is_some_and(|old| old != name) { return None; }
                visit(map.get("arguments")?, names)?;
            }
            Value::Object(map) => for child in map.values() { visit(child, names)?; },
            Value::Array(items) => for child in items { visit(child, names)?; },
            _ => {}
        }
        Some(())
    }
    let mut names = [None, None];
    visit(&selection["projection"], &mut names)?;
    let [Some(copy), Some(extend)] = names else { return None };
    (copy != extend).then_some([copy, extend])
}

/// The clone proof binds precisely one abort provider. Its role follows
/// from the selected clone edge and primitive wrapper, not the spelling.
pub(crate) fn trap_name(selection: &Value) -> Option<&str> {
    let bindings = selection[PRIMITIVE_KEY]["bindings"].as_object()?;
    let mut names = bindings.keys();
    let name = names.next()?;
    names.next().is_none().then_some(name.as_str())
}

/// A direct reader call carries a pin, without a qualified name.
fn reader_name(selection: &Value) -> Option<&str> {
    let pin = selection["calls"][0]["impl_hash"].as_str()?;
    let mut bindings = selection["selected"]["bindings"].as_object()?.iter()
        .filter(|(_, binding)| binding["implementation"] == pin);
    let (name, _) = bindings.next()?;
    bindings.next().is_none().then_some(name.as_str())
}

fn invalid() -> crate::ServerError {
    validation("incomplete or inconsistent dispatcher safety derivation")
}
fn require(ok: bool) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(invalid())
    }
}
fn array(v: &Value) -> Result<&[Value]> {
    v.as_array().map(Vec::as_slice).ok_or_else(invalid)
}
fn number(v: &Value) -> Result<u64> {
    require(v["kind"] == "integer")?;
    v["value"]
        .as_str()
        .ok_or_else(invalid)?
        .parse()
        .map_err(|_| invalid())
}
fn bind(id: u32) -> Value {
    json!({"kind":"binding","id":id})
}
fn literal(v: &Value) -> Result<Vec<u8>> {
    let bytes: Vec<u8> = serde_json::from_value(v["bytes"].clone())?;
    require(v["kind"] == "byte_string" && v["length"] == bytes.len())?;
    Ok(bytes)
}
fn terms<'a>(v: &'a Value, out: &mut Vec<&'a Value>) {
    if v["kind"] == "logical_or" {
        terms(&v["left"], out);
        terms(&v["right"], out);
    } else {
        out.push(v);
    }
}
fn disjunction(v: &Value) -> Vec<&Value> {
    let mut out = vec![];
    terms(v, &mut out);
    out
}
fn step(s: &Value, id: u32) -> Result<u64> {
    let e = &s["value"];
    require(
        s["place"] == json!({"kind":"local","id":id})
            && e["operator"] == "add"
            && e["left"] == bind(id),
    )?;
    number(&e["right"])
}

#[derive(Default)]
struct Plan {
    queries: Vec<Value>,
    exits: Vec<Value>,
    sites: BTreeSet<String>,
}

impl Plan {
    fn vc(&mut self, rule: &str, inputs: Value, assertions: String) -> Result<()> {
        let digest = hash(&("dispatch-vc/v1", rule, &inputs, &assertions))?;
        self.queries
            .push(json!({"rule":rule,"inputs":inputs,"conditions":assertions,"digest":digest}));
        Ok(())
    }

    // The induction hypothesis covers every prior slot, not just the latest
    // pair. An arbitrary j either retains its window or receives this pair.
    fn scan(&mut self, s: &[Value], selection: &Value) -> Result<()> {
        let outer = &s[5];
        let a = array(&outer["body"])?;
        require(
            a.len() == 8
                && a[0]["initializer"]["reference"] == selection["calls"][0]
                && a[0]["initializer"]["arguments"] == json!([bind(0), bind(9)])
                && a[1]["condition"]["operator"] == "greater"
                && a[1]["condition"]["left"] == bind(11)
                && a[1]["condition"]["right"] == bind(6)
                && a[6]["value"] == bind(11)
                && a[6]["place"]["id"] == 9,
        )?;
        let slots = number(&outer["condition"]["right"])?;
        require(
            outer["condition"]["left"] == bind(10)
                && outer["condition"]["operator"] == "less"
                && s[0]["initializer"] == json!({"kind":"slice_len","operand":bind(0)})
                && disjunction(&s[8]["condition"]).first().is_some_and(|e| {
                    e["operator"] == "not_equal" && e["left"] == bind(9) && e["right"] == bind(6)
                })
                && s[8]["then_branch"][0]["kind"] == "return",
        )?;
        let h = step(&a[2], 9)?;
        let stride = step(&a[7], 10)?;
        require(
            slots == 8
                && outer["measure"]["counter"] == 10
                && outer["measure"]["bound"] == outer["condition"]["right"]
                && number(&s[3]["initializer"])? == 0
                && number(&s[4]["initializer"])? == 0,
        )?;
        for i in 0..2 {
            require(
                s[1 + i]["initializer"]["length"] == slots
                    && a[4 + i]["place"]["base"] == bind(7 + i as u32)
                    && a[4 + i]["place"]["index"] == bind(10)
                    && a[4 + i]["value"] == bind(9 + 2 * i as u32),
            )?;
        }
        self.vc(
            "ordered_fields",
            json!([h, stride, slots]),
            format!(
                r#"
(define-fun max () Int 18446744073709551615)
(declare-const n Int)(declare-const pos Int)(declare-const size Int)
(declare-const i Int)(declare-const j Int)(declare-const lo Int)(declare-const hi Int)
(assert (and (<= 0 pos n max) (<= pos (* i 4294967299)) (<= 0 size 4294967295) (<= 0 i) (< i {slots})))
(assert (=> (and (<= 0 j) (< j i)) (<= 0 lo hi pos)))
(define-fun e () Int (ite (<= (+ pos 4 size) n) (+ pos 4 size) (+ n 1)))
(define-fun start () Int (+ pos {h}))
(define-fun next () Int (+ i {stride}))
(assert (not (and (<= 0 e max) (= (> e n) (> (+ pos 4 size) n))
 (=> (<= e n) (and (<= 0 pos start e n) (= (- e start) size) (< pos e)
  (<= e (* next 4294967299)) (= next (+ i 1)) (<= next {slots}) (< (- {slots} next) (- {slots} i))
  (=> (and (<= 0 j) (< j next))
   (<= 0 (ite (= j i) start lo) (ite (= j i) e hi) e)))))))"#
            ),
        )?;
        // The parser's generic sentinel lemma excludes n == USize::MAX.
        // For this caller derive a stronger invariant from the exact LE32
        // expression and the loop measure. On the excluded endpoint all
        // headers and payloads fit, so the sentinel is never evaluated.
        let capacity = slots.checked_mul(4 + u32::MAX as u64).ok_or_else(invalid)?;
        let max = u64::MAX;
        let field = &selection["calls"][0]["impl_hash"];
        let reader = serde_json::to_value(llmlang_spg::named_function_text::field_end_body())?;
        let size = crate::parser_proof::header(&reader["statements"][2]["initializer"])?;
        self.vc(
            "caller_extent",
            json!({"reader":field,"slots":slots,"max_consumed":capacity,"size":size}),
            format!(
                r#"
(declare-const a Int)(declare-const b Int)(declare-const c Int)(declare-const d Int)
(declare-const i Int)(declare-const pos Int)
(assert (and (<= 0 a 255) (<= 0 b 255) (<= 0 c 255) (<= 0 d 255)))
(assert (and (<= 0 i) (< i {slots}) (<= 0 pos (* i 4294967299))))
(define-fun len () Int {size})
(define-fun end () Int (+ pos 4 len))
(assert (not (and (<= 0 len 4294967295) (< (+ pos 3) {max})
 (<= 4 (- {max} pos)) (<= len (- {max} pos 4))
 (<= end (* (+ i 1) 4294967299) {capacity}) (< {capacity} {max}))))"#
            ),
        )?;
        let checks = array(&a[3]["then_branch"])?;
        let digit = &checks[2];
        let inc = step(&digit["body"][1], 12)?;
        let test = &digit["body"][0];
        let ranges = array(&test["arms"][0]["pattern"]["ranges"])?;
        require(
            ranges.len() == 2
                && checks[1]["initializer"] == bind(9)
                && digit["measure"]["bound"] == bind(11)
                && digit["measure"]["counter"] == 12
                && test["scrutinee"]["base"] == bind(0)
                && test["scrutinee"]["index"] == bind(12),
        )?;
        let mut alternatives = vec![];
        for r in ranges {
            alternatives.push(format!(
                "(<= {} byte {})",
                r["start"].as_u64().ok_or_else(invalid)?,
                r["end"].as_u64().ok_or_else(invalid)?
            ));
        }
        let accepted = alternatives.join(" ");
        self.vc(
            "digit_induction",
            json!([inc, ranges]),
            format!(
                r#"
(declare-const n Int)(declare-const end Int)(declare-const d Int)(declare-const byte Int)
(assert (and (<= 0 d) (< d end) (<= end n) (<= n 18446744073709551615) (<= 0 byte 255)))
(assert (not (and (< d n) (= (+ d {inc}) (+ d 1)) (<= (+ d {inc}) end)
 (< (- end (+ d {inc})) (- end d))
 (= (or {accepted}) (or (<= 48 byte 57) (<= 97 byte 102))))))"#
            ),
        )?;
        Ok(())
    }

    // Instantiate the completed scan invariant at each actual slice. Index
    // values for platform checks may also be read without constructing a slice.
    fn windows(&mut self, v: &Value, slots: u64) -> Result<()> {
        match v {
            Value::Array(xs) => {
                for x in xs {
                    self.windows(x, slots)?;
                }
            }
            Value::Object(map) => {
                if v["kind"] == "index" && (v["base"] == bind(7) || v["base"] == bind(8)) {
                    require(number(&v["index"])? < slots)?;
                }
                if v["kind"] == "range_slice" && v["base"] == bind(0) {
                    let start = &v["start"];
                    let end = &v["end"];
                    require(
                        start["kind"] == "index"
                            && end["kind"] == "index"
                            && start["base"] == bind(7)
                            && end["base"] == bind(8)
                            && start["index"] == end["index"],
                    )?;
                    let i = number(&start["index"])?;
                    self.vc("initialized_window",json!([i,slots]),format!(
                        "(declare-const n Int)(declare-const lo Int)(declare-const hi Int)(assert (and (<= 0 lo hi n) (<= hi 34359738392) (<= n 18446744073709551615)))(assert (not (and (< {i} {slots}) (<= 0 (- hi lo)) (< (- hi lo) 18446744073709551615))))"))?;
                }
                for x in map.values() {
                    self.windows(x, slots)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn guards(&mut self, s: &[Value], sel: &Value) -> Result<()> {
        let mut modes = vec![];
        for (i, stmt) in s[11..15].iter().enumerate() {
            let mode = number(&stmt["condition"]["right"])?;
            require(
                stmt["condition"]["left"] == bind(4)
                    && stmt["condition"]["operator"] == "equal"
                    && mode == 4 - i as u64
                    && stmt["then_branch"][1]["value"]["reference"] == sel["calls"][i + 1],
            )?;
            modes.push(mode);
            let terms = disjunction(&stmt["then_branch"][0]["condition"]);
            if i < 3 {
                let input = &sel["inputs"][i];
                let links = match i {
                    0 => &input["provider"],
                    1 => &input["reserved"]["links"],
                    _ => &input["validator"]["links"],
                };
                require(
                    terms.len() == 7
                        && number(&terms[0]["right"])? == mode
                        && terms[0]["left"] == bind(4)
                        && terms.iter().all(|t| t["operator"] == "not_equal")
                        && input["rewrite"] == sel["calls"][i + 1]["impl_hash"],
                )?;
                for ((term, id), v) in terms[1..5].iter().zip([1, 2, 3, 5]).zip([
                    &input["entry"],
                    &input["contract"],
                    &input["signature"],
                    links,
                ]) {
                    require(
                        term["left"] == bind(id)
                            && literal(&term["right"])?
                                == v.as_str().ok_or_else(invalid)?.as_bytes(),
                    )?;
                }
                require(
                    terms[5]["left"] == bind(14)
                        && terms[6]["left"] == bind(15)
                        && !literal(&terms[5]["right"])?.is_empty()
                        && !literal(&terms[6]["right"])?.is_empty(),
                )?;
            } else {
                require(
                    terms.len() == 4
                        && terms[1]["left"] == json!({"kind":"slice_len","operand":bind(5)})
                        && terms[1]["operator"] == "not_equal",
                )?;
                let n = number(&terms[1]["right"])?;
                for term in &terms[2..] {
                    let window = &term["right"];
                    require(window["base"] == bind(5) && term["operator"] == "equal")?;
                    let lo = number(&window["start"])?;
                    let hi = number(&window["end"])?;
                    self.vc("short_circuit_window",json!([n,lo,hi]),format!(
                        "(declare-const links Int)(assert (= links {n}))(assert (not (and (<= 0 {lo} {hi} links) (= (- {hi} {lo}) 64))))"))?;
                }
            }
        }
        require(
            s[15]["then_branch"][0]["value"]["reference"] == sel["calls"][5]
                && s[16]["then_branch"][0]["value"]["reference"] == sel["calls"][6]
                && s[17]["condition"]["operator"] == "not_equal",
        )?;
        let platform = disjunction(&s[6]["condition"])
            .iter()
            .map(|e| number(&e["right"]))
            .collect::<Result<Vec<_>>>()?;
        require(platform == modes[..3])?;
        let predicate = platform
            .iter()
            .map(|m| format!("(= mode {m})"))
            .collect::<Vec<_>>()
            .join(" ");
        let route = modes.iter().rev().fold("0".to_owned(), |rest, m| {
            format!("(ite (= mode {m}) {m} {rest})")
        });
        self.vc("mode_partition",json!(modes),format!("(declare-const mode Int)(assert (<= 0 mode 255))(assert (not (and (= {route} (ite (<= mode 4) mode 0)) (= (or {predicate}) (<= 2 mode 4)))))"))?;
        Ok(())
    }

    // A call site consumes exactly the selected specialization's local
    // contract. No provider verification entry is copied to a new caller.
    fn vector(&mut self, ctx: &Value, path: &str, call: &Value, live: Option<u64>) -> Result<u64> {
        let r = &call["reference"];
        let sel = &ctx["selection"];
        let append = live.is_some();
        let name = r["qualified_interface"].as_str().ok_or_else(invalid)?;
        let (operation, predicate) = if append {
            (VectorOp::Extend, "appends_clones_in_order(output, source)")
        } else {
            (VectorOp::Clone, "clones_sequence(value)")
        };
        let binding = &sel[VECTOR_PROVIDER_KEY]["bindings"][name];
        let id = binding["implementation"].as_str().ok_or_else(invalid)?;
        let contract = &r["required_contract_hash"];
        let reference = &ctx["prospective_features"]["pending_vector_sites"];
        require(
            call["kind"] == "package_call"
                && sel["projection"].pointer(path) == Some(call)
                && vector_operation(call) == Some(operation)
                && self.sites.insert(path.into())
                && array(reference)?.iter().any(|x| x[0] == path && x[1] == *r)
                && binding["contract"] == *contract
                && binding["signature"] == r["function_signature_hash"]
                && binding["interface"] == r["required_interface_hash"],
        )?;
        let mut matching = array(&ctx["staged_dependencies"])?.iter().filter(|p|
            p["caller_impl_hash"] == sel["candidate"]["implementation"]
            && p["call_site"] == format!("/canonical_body{path}"));
        let dep = matching.next().ok_or_else(invalid)?;
        require(matching.next().is_none()
            && dep["impl_hash"] == id && dep["status"] == "VERIFIED"
            && dep["binding_scope"] == sel["member"]
            && dep["required_contract_hash"] == *contract
            && dep["candidate_version"] == sel[VECTOR_PROVIDER_KEY]["version"]
            && dep["assumptions"] == json!([])
            && dep["execution"] == "Unsupported")?;
        let checks = array(&dep["implementation_proof"]["checks"])?;
        for role in ["body_conformance", "public_refinement"] {
            require(checks.iter().any(|p| {
                p["kind"] == role
                    && p["implementation_hash"] == id
                    && p["contract_hash"] == *contract
                    && p["predicate"] == predicate
                    && p["status"] == "VERIFIED"
            }))?;
        }
        if !append {
            let trap = &ctx["prospective_features"]["source_requirements"][id];
            require(
                trap.is_string()
                    && array(&ctx["provider_dependencies"])?.iter().any(|p| {
                        p["caller_impl_hash"] == id
                            && p["source_requirement"]["source_requirement_hash"] == *trap
                            && p["source_requirement"]["primitive_contract"]["effects"]
                                == json!(["terminate_process"])
                    }),
            )?;
        }
        let args = array(&call["arguments"])?;
        require(args.len() == 1 + usize::from(append) && (!append || args[0] == bind(17)))?;
        let src = args.last().ok_or_else(invalid)?;
        let mut reads = vec![];
        let len = if src["kind"] == "byte_string" {
            literal(src)?.len()
        } else {
            let items = array(&src["elements"])?;
            require(append && src["kind"] == "array_literal" && src["length"] == items.len())?;
            for e in items {
                if e["kind"] == "index" {
                    require(e["base"] == bind(16))?;
                    reads.push(number(&e["index"])?);
                } else {
                    require(number(e)? <= 255)?;
                }
            }
            items.len()
        };
        let old = live.unwrap_or(0);
        let initialized = u8::from(live.is_some());
        let acquire = u8::from(!append);
        let cleanup = u8::from(append);
        let end = old.checked_add(len as u64).ok_or_else(invalid)?;
        let mut bounds = "true".to_owned();
        for i in &reads {
            bounds.push_str(&format!(" (< {i} 4)"));
        }
        // The clone/append postcondition partitions an arbitrary output
        // index into its unique initialized prefix or incoming segment.
        self.vc(
            "vector_site",
            json!({"path":path,"provider":id,"contract":contract,
            "predicate":predicate,"before":live,"after":end,"reads":reads,
            "on_ordinary_error":if append {"release frame once"}else{"no initialized owner"},
            "on_abort":"no successor"}),
            format!(
                r#"
(declare-const k Int)
(declare-fun prefix (Int) Int)(declare-fun incoming (Int) Int)
(define-fun output ((i Int)) Int (ite (< i {old}) (prefix i) (incoming (- i {old}))))
(assert (not (and {bounds} (= {end} (+ {old} {len})) (<= {old} {end} 18446744073709551615)
 (= (+ {initialized} {acquire}) 1) (= (- {initialized} {cleanup}) 0)
 (=> (and (<= 0 k) (< k {end}))
  (xor (and (<= 0 k) (< k {old})) (and (<= 0 (- k {old})) (< (- k {old}) {len}))))
 (=> (and (<= 0 k) (< k {old})) (= (output k) (prefix k)))
 (=> (and (<= 0 k) (< k {len})) (and (< (+ {old} k) {end}) (= (output (+ {old} k)) (incoming k)))))))"#
            ),
        )?;
        Ok(end)
    }

    // Follow ordered blocks. A branch may fall through only with exactly
    // the incoming ownership state. Returning or aborting has no successor.
    fn block(
        &mut self,
        ctx: &Value,
        list: &[Value],
        path: &str,
        mut live: Option<u64>,
    ) -> Result<bool> {
        let entry = live;
        for (i, stmt) in list.iter().enumerate() {
            let p = format!("{path}/{i}");
            let last = i + 1 == list.len();
            match stmt["kind"].as_str() {
                Some("while") => {
                    require(
                        live.is_none()
                            && !self.block(
                                ctx,
                                array(&stmt["body"])?,
                                &format!("{p}/body"),
                                live,
                            )?,
                    )?;
                }
                Some("match") => {
                    for (k, arm) in array(&stmt["arms"])?.iter().enumerate() {
                        self.block(
                            ctx,
                            array(&arm["statements"])?,
                            &format!("{p}/arms/{k}/statements"),
                            live,
                        )?;
                    }
                }
                Some("if") => {
                    require(live.is_none())?;
                    let t = self.block(
                        ctx,
                        array(&stmt["then_branch"])?,
                        &format!("{p}/then_branch"),
                        live,
                    )?;
                    let f = self.block(
                        ctx,
                        array(&stmt["else_branch"])?,
                        &format!("{p}/else_branch"),
                        live,
                    )?;
                    if t && f {
                        require(last)?;
                        return Ok(true);
                    }
                }
                Some("let") if stmt["initializer"]["kind"] == "package_call" => {
                    require(live.is_none() && stmt["id"] == 17)?;
                    live = Some(self.vector(
                        ctx,
                        &format!("{p}/initializer"),
                        &stmt["initializer"],
                        None,
                    )?);
                }
                Some("discard") => {
                    require(live.is_some())?;
                    live = Some(self.vector(ctx, &format!("{p}/value"), &stmt["value"], live)?);
                }
                Some("return") => {
                    require(last)?;
                    let result = &stmt["value"];
                    let transfer = match result["kind"].as_str() {
                        Some("package_call") => {
                            require(
                                live.is_none()
                                    && self.vector(ctx, &format!("{p}/value"), result, None)? == 0,
                            )?;
                            json!("empty owner")
                        }
                        Some("direct_call") => {
                            let id = result["reference"]["impl_hash"]
                                .as_str()
                                .ok_or_else(invalid)?;
                            require(
                                live.is_none()
                                    && ctx["provider_checks"][id]["kind"]
                                        == "checked_emission_step"
                                    && result["signature"]["result"] == "Vector<U8>"
                                    && (result["arguments"] == json!([bind(15)])
                                        || result["arguments"] == json!([bind(15), bind(5)])),
                            )?;
                            json!({"tail":id,"on_ordinary_error":"no initialized owner"})
                        }
                        Some("binding") if result == &bind(17) && live.is_some() => {
                            json!({"move":17,"length":live})
                        }
                        _ => return Err(invalid()),
                    };
                    self.exits
                        .push(json!({"path":p,"transfer":transfer,"remaining_owners":0}));
                    return Ok(true);
                }
                Some("let" | "temp_let" | "assign") => require(live.is_none())?,
                _ => return Err(invalid()),
            }
        }
        require(live == entry)?;
        Ok(false)
    }
}

fn generate(dispatch: &SelectedDispatch, ctx: &Value) -> Result<Plan> {
    let sel = dispatch.selection();
    require(sel == &ctx["selection"] && sel["projection"] == dispatch.function().canonical_body)?;
    let s = array(&sel["projection"]["body"]["statements"])?;
    require(s.len() == 27)?;
    for (slot, role) in [(0, "field_end"), (7, "operand_guard")] {
        let id = sel["calls"][slot]["impl_hash"]
            .as_str()
            .ok_or_else(invalid)?;
        let proof = &ctx["provider_checks"][id];
        require(
            proof["status"] == "VERIFIED"
                && proof["role"] == role
                && proof["scope"] == EXTENT
                && proof["source_member"] == dispatch.function().os,
        )?;
    }
    let mut plan = Plan::default();
    plan.scan(s, sel)?;
    plan.windows(&json!(&s[6..11]), number(&s[5]["condition"]["right"])?)?;
    plan.guards(s, sel)?;
    let slots = &s[18]["initializer"];
    let guard = &s[19]["condition"]["operand"];
    require(
        slots["length"] == 4
            && array(&slots["elements"])?.len() == 4
            && array(&slots["elements"])?
                .iter()
                .all(|e| number(e).ok() == Some(0))
            && s[19]["condition"]["kind"] == "logical_not"
            && guard["reference"] == sel["calls"][7]
            && guard["arguments"] == json!([bind(15), bind(16)])
            && guard["signature"]["argument_roles"] == json!(["shared", "exclusive"])
            && array(&s[19]["then_branch"])?.len() == 1
            && s[19]["then_branch"][0]["kind"] == "return",
    )?;
    // Failure may leave any prefix changed. Its only successor returns
    // an independent empty owner. All success reads are checked per site.
    require(
        plan.block(ctx, s, "/body/statements", None)?
            && plan.sites.len()
                == array(&ctx["prospective_features"]["pending_vector_sites"])?.len(),
    )?;
    Ok(plan)
}

const IDENTITY: &str = "llmlang-dispatch-semantic/v2";

fn verified_provider(job: &Value) -> bool {
    job["status"] == "VERIFIED"
        && job["query_digest"].is_string()
        && crate::proof_metrics::valid_job(job)
}

/// Only the direct job records solver execution and CPU time. Keep the
/// certificate size and every nested evidence field verbatim.
/// This is a one-way construction on fresh inputs, never a report decoder.
pub(crate) fn project_jobs(pending: &mut Value) -> Result<()> {
    require(pending.get("dispatch_identity").is_none())?;
    let jobs = pending["provider_checks"].as_object_mut().ok_or_else(invalid)?;
    require(jobs.len() == 11)?;
    for job in jobs.values_mut() {
        require(verified_provider(job) && job["solver_check"].is_boolean())?;
        let fields = job.as_object_mut().ok_or_else(invalid)?;
        crate::proof_metrics::discard_cpu(fields);
        fields.remove("solver_check");
    }
    pending["dispatch_identity"] = json!(IDENTITY);
    Ok(())
}

pub(crate) fn requirements_digest(inputs: &Value) -> Result<String> {
    require(inputs["dispatch_identity"] == IDENTITY && inputs.get("digest").is_none())?;
    let jobs = inputs["provider_checks"].as_object().ok_or_else(invalid)?;
    require(jobs.len() == 11 && jobs.values().all(|j| {
        j.get("solver_check").is_none() && verified_provider(j)
    }))?;
    hash(&("internal-dispatch-requirements/v2", inputs))
}

#[test]
fn only_direct_attempt_metrics_are_outside_dispatch_identity() {
    let jobs: serde_json::Map<_, _> = (0..11).map(|index| (index.to_string(), json!({
        "status": "VERIFIED", "query_digest": format!("{index:064x}"), "solver_check": false,
        "certificate_size_bytes": "47", "premise": {"solver_cpu_ns": "31"}
    }))).collect();
    let mut cached = json!({"provider_checks": jobs});
    cached["provider_checks"]["3"]["solver_check"] = json!(true);
    cached["provider_checks"]["3"]["certificate_evidence"] = json!({"source": "generated"});
    let mut invalid = cached.clone();
    invalid["provider_checks"]["2"]["solver_cpu_ns"] = json!("12");
    assert!(project_jobs(&mut invalid).is_err());
    let mut measured = cached.clone();
    measured["provider_checks"]["2"]["solver_check"] = json!(true);
    measured["provider_checks"]["2"]["solver_cpu_ns"] = json!("12");
    measured["provider_checks"]["3"]["certificate_cpu_ns"] = json!("21");
    project_jobs(&mut measured).unwrap();
    project_jobs(&mut cached).unwrap();
    assert_eq!(measured, cached);
    let digest = requirements_digest(&cached).unwrap();
    for field in ["solver_cpu_ns", "certificate_cpu_ns"] {
        let mut changed = cached.clone();
        changed["provider_checks"]["2"][field] = json!("12");
        assert!(requirements_digest(&changed).is_err());
    }
    for path in ["/certificate_size_bytes", "/premise/solver_cpu_ns"] {
        let mut changed = cached.clone();
        *changed["provider_checks"]["2"].pointer_mut(path).unwrap() = json!("48");
        assert_ne!(requirements_digest(&changed).unwrap(), digest);
    }
}

pub(crate) fn prove(server: &Server, dispatch: &SelectedDispatch, ctx: &Value) -> Result<Value> {
    let plan = generate(dispatch, ctx)?;
    let context = hash(&(
        "scoped-dispatch-conditions/v1",
        ctx,
        verification_runs::server_digest()?,
        EXTENT,
        &plan.queries,
        &plan.exits,
    ))?;
    let solver = server.with_z3_solver(|z3| {
        let fingerprint = z3.fingerprint.clone().ok_or_else(invalid)?;
        for vc in &plan.queries {
            let query = vc["conditions"].as_str().ok_or_else(invalid)?;
            if !matches!(
                z3.check(query, &[], false, Instant::now() + Duration::from_secs(5))?,
                Outcome::Unsat(_)
            ) {
                return Err(validation(format!(
                    "unproved dispatcher condition {}",
                    vc["rule"]
                )));
            }
        }
        #[cfg(test)]
        {
            // A changed typed header step still generates a well-formed VC.
            // Require the solver to find the bad transition.
            let mut body=array(&dispatch.function().canonical_body["body"]["statements"])?.to_vec();
            body[5]["body"][2]["value"]["right"]["value"]=json!("5");
            let mut altered=Plan::default();
            altered.scan(&body,dispatch.selection())?;
            let query=altered.queries[0]["conditions"].as_str().ok_or_else(invalid)?;
            require(matches!(z3.check(query,&[],false,Instant::now()+Duration::from_secs(5))?,Outcome::Sat(_)))?;
            let mut changed=array(&dispatch.function().canonical_body["body"]["statements"])?.to_vec();
            changed[21]["value"]["arguments"][0]=bind(16);
            assert!(Plan::default().block(ctx,&changed,"/body/statements",None).is_err());
            changed=array(&dispatch.function().canonical_body["body"]["statements"])?.to_vec();
            changed[26]["value"]=bind(16);
            assert!(Plan::default().block(ctx,&changed,"/body/statements",None).is_err());
            changed=array(&dispatch.function().canonical_body["body"]["statements"])?.to_vec();
            changed[14]["then_branch"][0]["condition"]["left"]["left"]["right"]["right"]["value"]=json!("32");
            let mut altered=Plan::default();
            altered.guards(&changed,dispatch.selection())?;
            let wire=altered.queries[0]["conditions"].as_str().ok_or_else(invalid)?;
            require(matches!(z3.check(wire,&[],false,Instant::now()+Duration::from_secs(5))?,Outcome::Sat(_)))?;
            // Test the generic reader lemma at its excluded endpoint.
            // This is not a counterexample to the eight-field caller.
            let boundary="(declare-const n Int)(assert (= n 18446744073709551615))(assert (> (+ n 1) 18446744073709551615))";
            require(matches!(z3.check(boundary,&[],false,Instant::now()+Duration::from_secs(5))?,Outcome::Sat(_)))?;
            for change in ["loan","transfer","guard","site","contract","premise"] {
                let mut changed=ctx.clone();
                match change {
                    "loan"=>changed["selection"]["projection"]["body"]["statements"][19]["condition"]["operand"]["arguments"][1]=bind(15),
                    "transfer"=>changed["selection"]["projection"]["body"]["statements"][26]["value"]=bind(16),
                    "guard"=>changed["selection"]["projection"]["body"]["statements"][14]["then_branch"][0]["condition"]["left"]["left"]["right"]["right"]["value"]=json!("32"),
                    "site"=>{changed["prospective_features"]["pending_vector_sites"].as_array_mut().unwrap().pop();},
                    "contract"=>changed["staged_dependencies"][0]["implementation_proof"]["checks"][0]["predicate"]=json!("unknown"),
                    "premise"=>changed["prospective_features"]["source_requirements"]=json!({}),
                    _=>unreachable!()
                }
                assert!(generate(dispatch,&changed).is_err(),"{change}");
            }
            eprintln!("{} counterexamples for changed header step, short link guard and sentinel extent, rejected loan/transfer/guard/site/contract/premise changes",dispatch.function().os);
        }
        Ok(fingerprint)
    })?;
    Ok(
        json!({"kind":"conditional_dispatch_safety","reader_lemma_extent":EXTENT,"context":context,
        "root_extent":"full source USize, maximal input covered by bounded LE32 cursor",
        "checker":verification_runs::server_digest()? ,
        "solver":solver,"queries":plan.queries,"normal_exits":plan.exits,
        "tail_calls":"conditional rewrite returns and remaining local emission lemmas, result transferred on success",
        "publication":"Unsupported"}),
    )
}

#[test]
fn dispatch_provider_roles_require_unique_selected_bindings() {
    let mut selection = json!({
        "calls":[{"impl_hash":"reader"}],
        "selected":{"bindings":{
            "parser.boundary":{"implementation":"reader"},
            "parser.field_end":{"implementation":"other"}
        }},
        (PRIMITIVE_KEY):{"bindings":{"runtime.stop":{"implementation":"abort"}}}
    });
    assert_eq!(reader_name(&selection), Some("parser.boundary"));
    assert_eq!(trap_name(&selection), Some("runtime.stop"));
    selection["selected"]["bindings"]["parser.field_end"]["implementation"] = json!("reader");
    selection[PRIMITIVE_KEY]["bindings"]["runtime.alias"] = json!({"implementation":"abort"});
    assert_eq!(reader_name(&selection), None);
    assert_eq!(trap_name(&selection), None);
    selection["calls"][0]["impl_hash"] = json!("missing");
    selection[PRIMITIVE_KEY]["bindings"] = json!({});
    assert_eq!(reader_name(&selection), None);
    assert_eq!(trap_name(&selection), None);
}
