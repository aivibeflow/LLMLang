//! Conditional postconditions for exact-input table rewrites. The projected
//! program has just one value on its traversal path. Check that value
//! exhaustively and generalize only the early rejection path. This produces
//! no new public contract, host failure semantics or dispatch certificate.
use crate::receipt_fields::PROVIDER as VECTOR_PROVIDER_KEY;
use crate::{
    bootstrap_byte_emitter::{row_calls, Emitter},
    dependency_upgrade, emission_proof, validation,
    z3_solver::Outcome,
    Package, Result, Server,
};
use llmlang_spg::{
    canonical_ast::PackageCall, hosted_vector::SelectedDispatch, named_function_text::SourceRewrite,
};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

mod decimal;
mod links;

fn invalid() -> crate::ServerError {
    validation("unproved returned rewrite sequence")
}
fn require(ok: bool) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(invalid())
    }
}

// Use the actual static sites, including both malformed-literal exits.
// No proof from another caller or another invocation of a provider suffices.
fn sites(
    ctx: &Value,
    pin: &str,
    row: &Value,
    copy: &PackageCall,
    append: &PackageCall,
    quoted: bool,
) -> Result<Vec<String>> {
    selected_sites(
        ctx,
        pin,
        row,
        copy,
        append,
        if quoted { b"ccccaaa" } else { b"ccaaa" },
    )
}

fn selected_sites(
    ctx: &Value,
    pin: &str,
    row: &Value,
    copy: &PackageCall,
    append: &PackageCall,
    layout: &[u8],
) -> Result<Vec<String>> {
    let mut calls = vec![];
    dependency_upgrade::sites(&row["canonical_body"], "/canonical_body", &mut calls)?;
    let sel = &ctx["selection"];
    let deps = ctx["provider_dependencies"]
        .as_array()
        .ok_or_else(invalid)?;
    require(
        calls.len() == layout.len()
            && deps.iter().filter(|d| d["caller_impl_hash"] == pin).count() == calls.len(),
    )?;
    let mut paths = vec![];
    for (i, (path, r)) in calls.iter().enumerate() {
        let extend = layout[i] == b'a';
        require(r == if extend { append } else { copy })?;
        let binding = &sel[VECTOR_PROVIDER_KEY]["bindings"][&r.qualified_interface];
        let id = binding["implementation"].as_str().ok_or_else(invalid)?;
        let d = deps
            .iter()
            .find(|d| d["caller_impl_hash"] == pin && d["call_site"] == *path)
            .ok_or_else(invalid)?;
        require(
            d["target"] == json!({"arch":"","os":sel["member"][1]})
                && d["candidate_version"] == sel[VECTOR_PROVIDER_KEY]["version"]
                && d["impl_hash"] == id
                && d["required_contract_hash"] == binding["contract"]
                && d["provided_contract_hash"] == binding["contract"]
                && d["required_interface_hash"] == binding["interface"]
                && d["function_signature_hash"] == binding["signature"]
                && d["assumptions"] == json!([])
                && d["status"] == "VERIFIED"
                && d["execution"] == "Unsupported",
        )?;
        let predicate = if extend {
            "appends_clones_in_order(output, source)"
        } else {
            "clones_sequence(value)"
        };
        for kind in ["body_conformance", "public_refinement"] {
            require(
                d["implementation_proof"]["checks"]
                    .as_array()
                    .ok_or_else(invalid)?
                    .iter()
                    .any(|p| {
                        p["kind"] == kind
                            && p["implementation_hash"] == id
                            && p["contract_hash"] == binding["contract"]
                            && p["predicate"] == predicate
                            && p["status"] == "VERIFIED"
                    }),
            )?;
        }
        if !extend {
            let trap = &ctx["prospective_features"]["source_requirements"][id];
            require(
                trap.is_string()
                    && deps.iter().any(|t| {
                        t["caller_impl_hash"] == id
                            && t["source_requirement"]["source_requirement_hash"] == *trap
                            && t["source_requirement"]["primitive_contract"]["effects"]
                                == json!(["terminate_process"])
                    }),
            )?;
        }
        paths.push(path.clone());
    }
    Ok(paths)
}

// A segment's witness is the actual borrowed interval. Even a zero-width
// append has a call and an exclusive loan of the one live owner.
#[derive(Default)]
struct Trace {
    bytes: Vec<u8>,
    steps: Vec<Value>,
}
impl Trace {
    fn part(
        &mut self,
        site: usize,
        source: &str,
        data: &[u8],
        start: usize,
        end: usize,
    ) -> Result<()> {
        let before = self.bytes.len();
        let window = data.get(start..end).ok_or_else(invalid)?;
        let after = before.checked_add(window.len()).ok_or_else(invalid)?;
        require(after <= 1 << 20)?;
        self.bytes.extend_from_slice(window);
        self.steps.push(
            json!({"site":site,"source":source,"range":[start,end],"before":before,"after":after}),
        );
        Ok(())
    }
}
fn walk(w: &SourceRewrite, gap: usize) -> Result<Trace> {
    let mut t = Trace::default();
    t.part(1, "prefix", &w.prefix, 0, w.prefix.len())?;
    let mut cursor = 0;
    let mut unchanged = 0;
    while let Some(&b) = w.input.get(cursor) {
        if w.preserve_quotes && matches!(b, 34 | 39) {
            cursor += 1;
            loop {
                let next = *w.input.get(cursor).ok_or_else(invalid)?;
                cursor += 1;
                if next == b {
                    break;
                }
                if next == 92 {
                    require(cursor < w.input.len())?;
                    cursor += 1;
                }
            }
            continue;
        }
        if let Some((slot, key)) = w
            .operands
            .iter()
            .enumerate()
            .find(|(_, k)| w.input[cursor..].starts_with(k))
        {
            require(!key.is_empty())?;
            t.part(gap, "input", &w.input, unchanged, cursor)?;
            let source = w.replacements.get(slot).ok_or_else(invalid)?;
            t.part(
                gap + 1,
                &format!("replacement/{slot}"),
                source,
                0,
                source.len(),
            )?;
            cursor += key.len();
            unchanged = cursor;
        } else {
            cursor += 1;
        }
    }
    t.part(gap + 2, "input", &w.input, unchanged, w.input.len())?;
    Ok(t)
}

// Independent streaming specification. It emits one unmatched byte at a
// time, never carrying the implementation's pending window or owner state.
fn compare(
    w: &SourceRewrite,
    copy: &PackageCall,
    append: &PackageCall,
    bytes: &[u8],
) -> Result<()> {
    let mut rest = Some(bytes);
    let mut emit = |s: &[u8]| rest = rest.and_then(|b| b.strip_prefix(s));
    if w.preserve_quotes {
        require(
            w.quoted_requests(copy, append, &mut emit)
                .map_err(validation)?,
        )?;
    } else {
        emit(&w.prefix);
        let mut src = w.input.as_slice();
        while let Some((first, tail)) = src.split_first() {
            if let Some((slot, suffix)) = w
                .operands
                .iter()
                .enumerate()
                .find_map(|(i, k)| src.strip_prefix(k.as_slice()).map(|s| (i, s)))
            {
                require(suffix.len() < src.len())?;
                emit(&w.replacements[slot]);
                src = suffix;
            } else {
                emit(std::slice::from_ref(first));
                src = tail;
            }
        }
    }
    require(rest == Some(&[]))
}

// Arbitrary index induction. A provider either preserves the old prefix or
// supplies a clone at a relative offset into the current shared loan.
// The streaming checker discharges the two interval premises byte for byte.
const STEP: &str =
    "(declare-const old Int)(declare-const start Int)(declare-const end Int)(declare-const k Int)
(declare-fun prior (Int) Int)(declare-fun source (Int) Int)(declare-fun expected (Int) Int)
(assert (and (<= 0 old) (<= 0 start end) (<= 0 k) (< k (+ old (- end start)))))
(assert (=> (< k old) (= (prior k) (expected k))))
(assert (=> (<= old k) (= (source (+ start (- k old))) (expected k))))
(define-fun relative () Int (+ (- k old) start))
(define-fun result () Int (ite (< k old) (prior k) (source relative)))
(assert (or (distinct result (expected k)) (and (>= k old) (not (<= start relative (- end 1))))))";

// A bridge reporting an ordinary failure must discharge the live owner.
// This is a conditional cleanup schedule only. The selected source operations
// themselves return Vector/Unit, with a nonreturning trap on failed clone push.
fn exits(n: usize) -> String {
    format!(
        "(declare-const at Int)(assert (<= 0 at {n}))
 (define-fun created () Int (ite (> at 0) 1 0))
 (define-fun released () Int (ite (and (< at {n}) (> at 0)) 1 0))
 (define-fun transferred () Int (ite (= at {n}) 1 0))
 (assert (or (distinct created (+ released transferred)) (and (< at {n}) (> transferred 0))))"
    )
}

fn derive(package: &Package, dispatch: &SelectedDispatch, ctx: &Value, i: usize) -> Result<Value> {
    let sel = dispatch.selection();
    require(*sel == ctx["selection"])?;
    let reference = &sel["calls"][i + 1];
    let pin = reference["impl_hash"].as_str().ok_or_else(invalid)?;
    let row = package.tables["functions"].get(pin).ok_or_else(invalid)?;
    let proof = &ctx["provider_checks"][pin];
    let job = emission_proof::job(package, pin, row)?.ok_or_else(invalid)?;
    for key in [
        "implementation_hash",
        "body_hash",
        "contract_hash",
        "function_signature_hash",
        "role",
        "query_digest",
        "kind",
    ] {
        require(proof[key] == job[key])?;
    }
    require(
        proof["status"] == "VERIFIED"
            && proof["contract_hash"] == reference["required_contract_hash"]
            && sel["inputs"][i]["rewrite"] == pin
            && sel["inputs"][i]["member"] == sel["member"]
            && row["arch"] == ""
            && row["os"] == sel["member"][1],
    )?;
    let sig = package.function_signature(row).map_err(validation)?;
    let calls = row_calls(package, row, &sig)?.ok_or_else(invalid)?;
    let (Emitter::Rewrite(w), [copy, append]) = (calls.emitter, calls.vectors.as_slice()) else {
        return Err(invalid());
    };
    require(
        proof["role"]
            == if w.preserve_quotes {
                "quoted_windows"
            } else {
                "replacement_windows"
            },
    )?;
    require(
        w.project(copy, append).map_err(validation)?
            == crate::unified_source::decode_row(package, row)?.body,
    )?;
    let block = &dispatch.function().canonical_body["body"]["statements"][11 + i]["then_branch"];
    let guard = &block[0]["condition"]["right"];
    let arg = json!({"kind":"binding","id":15});
    require(
        guard["operator"] == "not_equal"
            && guard["left"] == arg
            && guard["right"]
                == json!({"kind":"byte_string","length":w.input.len(),"bytes":w.input})
            && block[1]["kind"] == "return"
            && block[1]["value"]["reference"] == *reference
            && block[1]["value"]["arguments"] == json!([arg]),
    )?;
    let paths = sites(ctx, pin, row, copy, append, w.preserve_quotes)?;
    let trace = walk(&w, paths.len() - 3)?;
    compare(&w, copy, append, &trace.bytes)?;
    #[cfg(test)]
    {
        let mut wrong = trace.bytes.clone();
        wrong[0] ^= 1;
        assert!(compare(&w, copy, append, &wrong).is_err());
        let mut bad = ctx.clone();
        for d in bad["provider_dependencies"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .filter(|d| d["caller_impl_hash"] == pin)
        {
            d["call_site"] = json!(paths[0]);
        }
        assert!(sites(&bad, pin, row, copy, append, w.preserve_quotes).is_err());
    }
    Ok(
        json!({"helper":pin,"query_digest":proof["query_digest"],"input":w.input,"sites":paths,
 "match":{"steps":trace.steps,"returned":trace.bytes,"cleanup_vc":exits(trace.steps.len())},
 "mismatch":{"site":0,"returned":[],"cleanup_vc":exits(1)}}),
    )
}

pub(crate) fn prove(
    server: &Server,
    package: &Package,
    dispatch: &SelectedDispatch,
    ctx: &Value,
) -> Result<Value> {
    let results = [
        derive(package, dispatch, ctx, 0)?,
        derive(package, dispatch, ctx, 1)?,
    ];
    let links = links::derive(package, dispatch, ctx)?;
    let decimal = decimal::derive(package, ctx)?;
    let solver=server.with_z3_solver(|z3|{
 let mut check=|s:&str|z3.check(s,&[],false,Instant::now()+Duration::from_secs(5));
 require(matches!(check(STEP)?,Outcome::Unsat(_)))?;
 for wire in links["queries"].as_array().ok_or_else(invalid)?.iter().chain(decimal["queries"].as_array().ok_or_else(invalid)?) {require(matches!(check(wire.as_str().ok_or_else(invalid)?)?,Outcome::Unsat(_)))?;}
 for result in &results{
 for branch in ["match","mismatch"]{
 let query=result[branch]["cleanup_vc"].as_str().ok_or_else(invalid)?;
 require(matches!(check(query)?,Outcome::Unsat(_)))?;
 }
 }
 #[cfg(test)]{
 require(matches!(check(&STEP.replace("(+ (- k old) start)","(+ (- k old) start 1)"))?,Outcome::Sat(_)))?;
 let n=results[0]["match"]["steps"].as_array().unwrap().len();
 require(matches!(check(&exits(n).replace(&format!("(and (< at {n}) (> at 0))"),"false"))?,Outcome::Sat(_)))?;
 eprintln!("checked exact rewrite returns, rejected wrong content, duplicate site, shifted read and omitted ordinary cleanup");
 }
 z3.fingerprint.clone().ok_or_else(invalid)
 })?;
    Ok(
        json!({"kind":"conditional_rewrite_postconditions","solver":solver,"induction":STEP,"helpers":results,"links":links,"decimal":decimal,
 "premise":"valid shared input and successful resources for each returning operation",
 "source_exits":"one owner transferred on normal return, no ordinary error variant, failed clone push terminates without unwind",
 "bridge":"if ordinary failure is reported, release the initialized owner once and transfer none, host correspondence unproved",
 "publication":"Unsupported"}),
    )
}

/// Replay the six derivations from the selected typed bodies without reading
/// a previous verdict or asking the solver to decide the parent inference.
pub(super) fn check_traces(package: &Package, dispatch: &SelectedDispatch, ctx: &Value) -> Result<()> {
    let t = &ctx["returned_sequences"];
    require(t["induction"] == STEP
        && t["helpers"] == json!([derive(package,dispatch,ctx,0)?,derive(package,dispatch,ctx,1)?])
        && t["links"] == links::derive(package,dispatch,ctx)?
        && t["decimal"] == decimal::derive(package,ctx)?
        && t["solver"].is_object()
        && t["solver"] == ctx["conditional_safety"]["solver"])
}
