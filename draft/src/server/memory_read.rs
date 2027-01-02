//! Source verification for the closed in-memory instance of the ADR-060 loop.
//! A File adapter with the same public prefix rule is insufficient.
use super::{
    hash, native,
    obligations::{self, ResolvedCall},
    validation, Package, Result,
};
use llmlang_spg::canonical_ast::{file_transfer::TransferFields, memory_read as ast, DirectCall};
use llmlang_spg::named_function_text::NamedFunctionText;
use serde_json::{json, Value};

use ast::plain_contract;
use std::collections::BTreeSet;
pub(crate) mod file_progress;
pub(crate) mod file_frame;
pub(super) mod lexical;
mod interval;
pub(super) mod entry;
pub(super) mod lowering;
pub(super) mod native_stream;
pub(super) fn kind(row: &Value) -> Option<bool> {
    match row["canonical_body"]["body"]["kind"].as_str()? {
        ast::EXACT => Some(true),
        ast::READ => Some(false),
        _ => None,
    }
}

// Select by the authored interface or the retained edge before checking
// eligibility. Another implementation of the same signature is not a fallback.
fn selected(
    p: &Package, signature: &Value, target: &ast::ReaderTarget,
) -> Result<(DirectCall, BTreeSet<String>)> {
    let fail = || validation("read_exact requires one exact local prefix reader");
    let matches = p.tables["bindings"].values().filter(|binding| {
        binding["arch"] == "x86_64" && binding["os"] == "linux"
            && match target {
                ast::ReaderTarget::Interface(name) => binding["interface_hash"].as_str()
                    .and_then(|key| p.tables["interfaces"].get(key))
                    .is_some_and(|api| api["name"] == *name),
                ast::ReaderTarget::Pinned(pin) => binding["impl_hash"] == pin.impl_hash,
            }
    });
    // A stored direct call carries no interface name. Validate each alias
    // independently and retain all names for the native catalog check.
    let mut names = BTreeSet::new();
    let mut resolved = None;
    for binding in matches {
        let api = p.tables["interfaces"].get(binding["interface_hash"].as_str().ok_or_else(fail)?)
            .ok_or_else(fail)?;
        let pin = binding["impl_hash"].as_str().ok_or_else(fail)?;
        let row = p.tables["functions"].get(pin).ok_or_else(fail)?;
        let reader = p.function_signature(row).map_err(validation)?.typed;
        use llmlang_spg::canonical_ast::file_transfer::Mode;
        if reader["parameters"][0]["type"] != signature["parameters"][0]["type"]
            || reader["parameters"][1]["type"] != signature["parameters"][1]["type"]
            || (kind(row) != Some(false) && Mode::from_body(&row["canonical_body"]) != Some(Mode::Read))
        {
            return Err(fail());
        }
        llmlang_spg::signature_bindings::check_binding(
            p, api, row, binding["version_hash"].as_str(), native::LINUX_X86_64,
        ).map_err(validation)?;
        let contract = ast::reader_contract(&reader).map_err(validation)?;
        if matches!(target, ast::ReaderTarget::Pinned(edge) if edge.required_contract_hash != contract)
            || api["public_contract_hash"] != contract
            || row["provided_contract_hash"] != contract
            || llmlang_spg::target_scope(row).map_err(validation)? != native::LINUX_X86_64
        {
            return Err(fail());
        }
        if !names.insert(api["name"].as_str().ok_or_else(fail)?.to_owned()) {
            return Err(fail());
        }
        let edge = DirectCall {
            impl_hash: pin.into(),
            required_contract_hash: contract,
        };
        if resolved.as_ref().is_some_and(|previous| previous != &edge) {
            return Err(fail());
        }
        resolved = Some(edge);
    }
    let pin = resolved.ok_or_else(|| match target {
        ast::ReaderTarget::Pinned(_) => validation("stale read_exact reader"),
        ast::ReaderTarget::Interface(_) => fail(),
    })?;
    Ok((pin, names))
}

pub(super) fn project(
    p: &Package,
    sig: &llmlang_spg::FunctionSignature,
    source: &str,
    contract: &str,
) -> Result<(llmlang_spg::named_function_text::NamedFunctionText, Value)> {
    let looping = ast::loop_signature(&sig.typed);
    if contract != if looping { plain_contract().to_owned() } else { ast::reader_contract(&sig.typed).map_err(validation)? } {
        return Err(validation("wrong read contract"));
    }
    let reader = if looping {
        let target = ast::reader_target(source).map_err(validation)?;
        let (pin, _) = selected(p, &sig.typed, &target)?;
        let path = match target {
            ast::ReaderTarget::Interface(name) => Some((pin.clone(), name)),
            ast::ReaderTarget::Pinned(_) => None,
        };
        Some((pin, path))
    } else { None };
    if let Some((pin, path)) = &reader {
        let row = &p.tables["functions"][&pin.impl_hash];
        if kind(row) != Some(false) {
            let named = NamedFunctionText::project_file_read_exact_candidate(
                &p.manifest,
                source,
                sig,
                path.clone(),
            )
            .map_err(validation)?;
            let (site, progress) = file_site(p, sig, named, pin, row)?;
            return Err(validation(
                "read_exact requires caller provenance, exclusive storage, descriptor applicability and observation isolation",
            )
            .with_verification(json!({"site":site,"conditional_progress":progress})));
        }
        ReadPlan::checked(p, pin.clone())?;
    }
    let projected = ast::project(sig, source, reader.as_ref().and_then(|(_, path)| path.clone()), false).map_err(validation)?;
    ast::check_record(p, &sig.typed, &projected.1).map_err(validation)?;
    if let Some((pin, _)) = reader {
        check_pair(p, &sig.typed, &projected.1, &p.tables["functions"][&pin.impl_hash])?;
    } else {
        check_results(p, &sig.typed)?;
    }
    Ok(projected)
}

/// Build the exact source site and progress witness for both authoring and
/// replay. Recompute the full pair, including the caller's typed prototype.
fn file_site(
    p: &Package,
    sig: &llmlang_spg::FunctionSignature,
    named: NamedFunctionText,
    pin: &DirectCall,
    row: &Value,
) -> Result<(Value, Value)> {
    let transfer = llmlang_spg::canonical_ast::file_transfer::FileTransfer::from_body(
        &row["canonical_body"],
    )
    .map_err(validation)?;
    let candidate = named
        .replay_file_read_exact_candidate(&p.manifest, sig, pin, &transfer)
        .map_err(validation)?;
    use super::changes::foreign_loan::{check_requirement, Role};
    llmlang_spg::semantic_identity::SemanticFunction::from_row(&pin.impl_hash, row)
        .map_err(validation)?;
    let reader_sig = p.function_signature(row).map_err(validation)?;
    let source = row["named_text"]["text"].as_str()
        .ok_or_else(|| validation("missing transfer provider source"))?;
    let (_, projected) = llmlang_spg::canonical_ast::file_transfer::project_source(
        &reader_sig.typed, source, transfer.call.clone(),
    ).map_err(validation)?;
    if projected != transfer {
        return Err(validation("stale Linux File loan provider"));
    }
    super::read_exact_return_layout::check(p, &sig.typed, row)?;
    check_requirement(p, Role::Read, &transfer.call)?;
    let mut site = json!({
        "reader":pin, "source":named, "signature":sig.typed,
        "receiver":{"parameter":0,"role":"exclusive_file"},
        "destination":{"parameter":1,"role":"exclusive_suffix","range":"[base+p,base+n)"},
        "progress":"only positive reported bytes", "errno_suffix":"unspecified",
        "requirement":transfer.call,
        "conditional_bounds":file_suffix_bounds()?,
    });
    site["query_hash"] = json!(hash(&("linux-read-exact-loan/v2", &site))?);
    let progress = file_progress::conditional(&candidate, pin, &transfer, &site["query_hash"])?;
    Ok((site,progress))
}

// Allocation-relative geometry. The Linux result cap bounds one reported
// transfer, never the input length. Liveness and provenance are separate.
fn file_suffix_bounds() -> Result<Value> {
    use crate::linear_certificate::{implies, Inequality};
    let max = i128::from(i64::MAX);
    let row = |coefficients, upper| Inequality { coefficients, upper };
    let limit = i128::from(i64::MAX);
    let premises = [
        row([-1, 0, 0], 0),  // 0 <= base
        row([0, -1, 0], 0),  // 0 <= progress
        row([0, 1, -1], -1), // loop guard
        row([0, 0, 1], max),
        row([1, 0, 1], limit),
    ];
    let goals = [
        (vec![0, 1], row([-1, -1, 0], 0)),  // nonnegative start
        (vec![2, 4], row([1, 1, 0], limit - 1)), // representable start
        (vec![2], row([0, 1, -1], -1)), // positive count
        (vec![1, 3], row([0, -1, 1], max)), // count within profile
        (vec![0, 4], row([0, 0, 1], limit)),
    ];
    if !goals.iter().all(|(terms, goal)| implies(&premises, terms, *goal)) {
        return Err(validation("invalid conditional File suffix arithmetic"));
    }
    Ok(json!({
        "status":"CONDITIONAL_ARITHMETIC_ONLY", "variables":["base","progress","length"],
        "premises":premises, "consequences":goals,
        "required_entry":[format!("length <= {max}"),"live initialized exclusive destination through observation",
            "receiver, result and errno storage disjoint from destination",
            "stable applicable synchronous buffered Linux descriptor",
            "no alias, signal or external interference through observation"],
        "required_provider":["confine every store including errors","release before retry or exit"],
    }))
}

fn check(p: &Package, row: &Value, looping: bool) -> Result<()> {
    let sig = p.function_signature(row).map_err(validation)?;
    let contract = if looping { plain_contract().to_owned() } else { ast::reader_contract(&sig.typed).map_err(validation)? };
    if !ast::matches_signature(&sig.typed, looping)
        || kind(row) != Some(looping)
        || row["provided_contract_hash"] != contract
        || llmlang_spg::target_scope(row).map_err(validation)? != native::LINUX_X86_64
        || p.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
    {
        return Err(validation("wrong memory stream declaration"));
    }
    super::changes::check_exact_function_contract(p, &contract)?;
    let named = row["named_text"]["text"]
        .as_str()
        .ok_or_else(|| validation("missing stream text"))?;
    let (text, body) = ast::project(&sig, named, None, true).map_err(validation)?;
    if body != row["canonical_body"] || serde_json::to_value(text)? != row["named_text"] {
        return Err(validation("inconsistent stream source"));
    }
    ast::check_record(p, &sig.typed, &body).map_err(validation)?;
    if !looping {
        check_results(p, &sig.typed)?;
    }
    Ok(())
}

fn check_results(p: &Package, sig: &Value) -> Result<()> {
    use llmlang_spg::{constant::Declaration, structure::CopyPolicy};
    let fail = || validation("invalid stream result variants");
    let resolve = |i: usize| {
        let pin = sig["result"]["result"][i]["constant_hash"].as_str().ok_or_else(fail)?;
        let Declaration::Enum { variants, copy_policy: CopyPolicy::Copyable } =
            super::native_constant::declaration(p, pin)? else { return Err(fail()); };
        Ok(variants)
    };
    let errors = resolve(1)?;
    let outcomes = resolve(0)?;
    let [bytes, eof, empty] = outcomes.as_slice() else { return Err(fail()); };
    if bytes.name != "Bytes" || bytes.payload != ["U64"] || eof.name != "Eof" || !eof.payload.is_empty()
        || empty.name != "EmptyRequest" || !empty.payload.is_empty()
        || errors.iter().any(|v| !v.payload.is_empty())
        || !["Interrupted", "InvalidAccess", "UnexpectedEof"].iter().all(|n| errors.iter().any(|v| v.name == *n))
    {
        return Err(fail());
    }
    Ok(())
}

fn check_pair(p: &Package, sig: &Value, body: &Value, reader: &Value) -> Result<()> {
    ast::check_pair(body, &reader["canonical_body"]).map_err(validation)?;
    let fields = TransferFields::decode(&body["body"]).map_err(validation)?;
    super::read_exact_return_layout::check_fields(p, sig, reader, &fields)?;
    Ok(())
}

fn provider(p: &Package, row: &Value) -> Result<ReadPlan> {
    bound_provider(p, row).map(|(plan, _)| plan)
}

fn bound_provider(p: &Package, row: &Value) -> Result<(ReadPlan, BTreeSet<String>)> {
    check(p, row, true)?;
    let signature = p.function_signature(row).map_err(validation)?.typed;
    let body = &row["canonical_body"];
    let edge = serde_json::from_value(body["body"]["reader"]["reference"].clone()).map_err(validation)?;
    let (pin, names) = selected(p, &signature, &ast::ReaderTarget::Pinned(edge))?;
    check_pair(p, &signature, body, &p.tables["functions"][&pin.impl_hash])?;
    Ok((ReadPlan::checked(p, pin)?, names))
}

// The checked scalar declaration and selected field are part of the plan.
#[derive(serde::Serialize)]
enum Transition {
    EmptyRequest,
    UnexpectedEofAtCursor,
    ClearInterruptAndRetry,
    InvalidAccessAtCursor,
    StoreAndAdvanceOne(String),
}

#[derive(serde::Serialize)]
struct ReadPlan {
    predicate: String,
    counters: ast::Counters,
    receiver: String,
    reader: DirectCall,
    branches: [Transition; 5],
}

impl ReadPlan {
    // No caller-supplied branch flags or provider summaries. Reconstruct the
    // whole closed source before extracting a store for a proof or cache hit.
    fn checked(p: &Package, reader: DirectCall) -> Result<Self> {
        let row = p.tables["functions"]
            .get(&reader.impl_hash)
            .filter(|row| row["provided_contract_hash"] == reader.required_contract_hash)
            .ok_or_else(|| validation("missing exact loan provider"))?;
        llmlang_spg::semantic_identity::SemanticFunction::from_row(&reader.impl_hash, row)
            .map_err(validation)?;
        check(p, row, false)?;
        let body = &row["canonical_body"]["body"];
        let receiver = ast::receiver(&body["signature"])
            .ok_or_else(|| validation("missing memory receiver"))?.to_owned();
        let fields = ast::Fields::decode(body).map_err(validation)?;
        use Transition::*;
        Ok(Self {
            predicate: ast::read_predicate(&body["signature"])
                .ok_or_else(|| validation("missing stream prefix"))?,
            counters: fields.counters,
            receiver,
            reader,
            branches: [
                EmptyRequest,
                UnexpectedEofAtCursor,
                ClearInterruptAndRetry,
                InvalidAccessAtCursor,
                StoreAndAdvanceOne(fields.byte),
            ],
        })
    }

    // All selected U8 fields range over all bytes. Keep their identity in the plan and
    // cache keys even though renaming the quantified byte preserves validity.
    fn conditions(&self, looping: bool) -> Result<String> {
        use Transition::*;
        match &self.branches {
            [EmptyRequest, UnexpectedEofAtCursor, ClearInterruptAndRetry, InvalidAccessAtCursor, StoreAndAdvanceOne(_)] => {
                Ok(format!("{STEP}{}", if looping { LOOP } else { POST }))
            }
            _ => Err(validation("unsupported memory stream transition order")),
        }
    }
}

pub(super) fn provider_conditions(p: &Package, id: &str) -> Result<String> {
    ReadPlan::checked(
        p,
        DirectCall {
            impl_hash: id.into(),
            required_contract_hash: p.tables["functions"].get(id)
                .and_then(|row| row["provided_contract_hash"].as_str())
                .ok_or_else(|| validation("missing stream contract"))?.to_owned(),
        },
    )?
    .conditions(false)
}

pub(super) fn obligation(p: &Package, id: &str, row: &Value) -> Result<(String, Value)> {
    let mut plan = provider(p, row)?;
    // Preserve the ordered v1 context used in archived call obligations.
    // The reader implementation and caller body already bind both nominal
    // receivers. The live proof plan additionally carries the resolved pin.
    #[derive(serde::Serialize)]
    struct Context<'a> {
        reader: &'a DirectCall,
        branches: &'a [Transition; 5],
    }
    // v1 used variant labels with an upper-case initial. Escape all other
    // initials so distinct member spellings never share a label.
    for branch in &mut plan.branches {
        if let Transition::StoreAndAdvanceOne(field) = branch {
            if field.as_bytes().first().is_some_and(u8::is_ascii_lowercase) {
                field[..1].make_ascii_uppercase();
            } else {
                field.insert(0, ':');
            }
        }
    }
    let pin = &plan.reader;
    let call = ResolvedCall {
        callee_impl_hash: pin.impl_hash.clone(),
        required_contract_hash: pin.required_contract_hash.clone(),
        binding: None,
    };
    let (_, mut edge) = obligations::compatibility_row(&p.manifest, id, plain_contract(), &pin.required_contract_hash, &call)?;
    edge["verification_context_hash"] = json!(hash(&(
        "llmlang-memory-read-exact/v1",
        &edge["verification_context_hash"],
        Context { reader: pin, branches: &plan.branches },
        &row["body_hash"]
    ))?);
    edge.as_object_mut().unwrap().remove("obligation_hash");
    let key = hash(&("llmlang-verification-obligation/v1", &edge))?;
    edge["obligation_hash"] = json!(key);
    Ok((key, edge))
}

pub(super) fn validate(
    _owner: &str,
    p: &Package,
    row: &Value,
    catalog: &native::Catalog,
) -> Result<()> {
    if let Some(looping) = kind(row) {
        if !native::slice_len_is_intrinsic(&p.manifest.language_version, catalog)
        {
            return Err(validation("stream requires intrinsic length"));
        }
        check(p, row, looping)?;
    }
    Ok(())
}

pub(super) fn loop_job(p: &Package, id: &str, row: &Value) -> Result<Value> {
    let plan = provider(p, row)?;
    let pin = &plan.reader;
    let (key, edge) = obligation(p, id, row)?;
    if p.tables["verification_obligations"].get(&key) != Some(&edge) {
        return Err(validation("missing exact memory stream obligation"));
    }
    let provider = &p.tables["functions"][&pin.impl_hash];
    let rule = super::read_prefix::file_rule(p, &pin.required_contract_hash,
        &provider["canonical_body"]["body"]["signature"])?;
    let conditions = plan.conditions(true)?;
    let mut job = json!({
        "kind":"read_exact_induction", "implementation_hash":id, "contract_hash":plain_contract(),
        "obligation_hash":key, "plan":plan,
        "read_providers":[{"implementation_hash":pin.impl_hash,"rule_hash":rule["rule_hash"]}],
        "arithmetic_certificate":super::write_all::check_induction()?,
        "query_digest":hash(&conditions)?, "conditions":conditions
    });
    job["plan"]["transfer_fields"] = json!(TransferFields::decode(&row["canonical_body"]["body"]).map_err(validation)?);
    job["plan"]["entry"] = p.function_signature(row).map_err(validation)?.typed["parameters"].clone();
    job["loan"] = loan(&job)?;
    Ok(job)
}

// A derived call-site fact, never an entry capability supplied by the client.
// Both typed declarations and the entire five-arm provider have already been
// reprojected. The receiver contains only scalars. The result contains no
// borrow and the sole store on progress targets byte zero of this reborrow.
fn loan(job: &Value) -> Result<Value> {
    let receiver = job["plan"]["receiver"].as_str().ok_or_else(|| validation("missing reader type"))?;
    llmlang_spg::check_hash(receiver).map_err(validation)?;
    if job["plan"].get("transfer_fields").is_none() {
        return Err(validation("missing transfer projections"));
    }
    TransferFields::decode(&job["plan"]).map_err(validation)?;
    let entry = &job["plan"]["entry"];
    if !ast::valid_entry(receiver, entry) {
        return Err(validation("invalid stream loan arguments"));
    }
    let buffer = entry[1]["name"].as_str().ok_or_else(|| validation("missing destination"))?;
    let mut proof = json!({
        "target":native::LINUX_X86_64,
        "entry":entry,
        "receiver":0, "destination":1, "range":"[transferred,length)",
        "entry_requires":"initialized disjoint exclusive arguments",
        "progress_store":format!("{buffer}[transferred]"), "other_returns":"no destination store",
        "release":"before match, including retry",
        "reader_query":hash(&format!("{STEP}{POST}"))?
    });
    proof["site_hash"] = json!(hash(&(
        "llmlang-memory-read-loan/v1",
        &job["implementation_hash"],
        &job["obligation_hash"],
        &job["plan"],
        &job["read_providers"],
        &job["arithmetic_certificate"],
        &job["query_digest"],
        &proof
    ))?);
    Ok(proof)
}

// Called after solving (including receipt reuse). Never use a matching
// refinement, an assumed contract or a second conflicting row as a body proof.
pub(super) fn dependencies_verified(job: &Value, checks: &[Value]) -> bool {
    let Some([required]) = job["read_providers"].as_array().map(Vec::as_slice) else {
        return false;
    };
    let Some(predicate) = job["plan"]["predicate"].as_str() else { return false };
    let Some(contract) = ast::prefix_contract(predicate) else { return false };
    let id = &required["implementation_hash"];
    let mut bodies = checks
        .iter()
        .filter(|c| c["kind"] == "body_conformance" && c["implementation_hash"] == *id);
    let Some(body) = bodies.next() else {
        return false;
    };
    bodies.next().is_none()
        && job["kind"] == "read_exact_induction"
        && job["contract_hash"] == plain_contract()
        && job.get("primitive_assumptions").is_none()
        && job["plan"]["reader"] == json!({"impl_hash":id,"required_contract_hash":contract})
        && [
            &job["implementation_hash"],
            &job["obligation_hash"],
            id,
            &required["rule_hash"],
        ]
        .iter()
        .all(|v| {
            v.as_str()
                .is_some_and(|s| llmlang_spg::check_hash(s).is_ok())
        })
        && hash(&format!("{STEP}{LOOP}")).is_ok_and(|h| job["query_digest"] == h)
        && loan(job).is_ok_and(|expected| job["loan"] == expected)
        && body["status"] == "VERIFIED"
        && body["contract_hash"] == contract
        && body["predicate"] == predicate
        && body["rule_hash"] == required["rule_hash"]
        && body["query_digest"] == job["loan"]["reader_query"]
        && body.get("primitive_assumptions").is_none()
        && body["solver"].is_object()
        && body["solver"] == job["solver"]
}

// A scalar-only exclusive receiver and a single exclusive suffix are the only
// operands. The closed provider has no calls except intrinsic length, no escapes,
// no suspension and no way to form another alias. Model its *actual* single store
// at the caller's origin in the enclosing allocation, including every error arm.
const STEP: &str = r#"
(declare-const n Int)
(declare-const t Int)
(declare-const remaining Int)
(declare-const interrupt_at Int)
(declare-const fail_at Int)
(declare-const byte Int)
(declare-const i Int)
(declare-const before (Array Int Int))
(assert (and (<= 0 t n 18446744073709551615) (<= 0 remaining 18446744073709551615) (<= 0 byte 255)))
(define-fun empty () Bool (= t n))
(define-fun eof () Bool (and (not empty) (= remaining 0)))
(define-fun active () Bool (and (not empty) (> remaining 0)))
(define-fun retry () Bool (and active (= remaining interrupt_at)))
(define-fun error () Bool (and active (not retry) (= remaining fail_at)))
(define-fun progress () Bool (and active (not retry) (not error)))
(define-fun after () (Array Int Int) (ite progress (store before t byte) before))
(define-fun count () Int (ite progress 1 0))
(define-fun next () Int (+ t count))
"#;

const POST: &str = r#"
(assert (or
 (not (or empty eof retry error progress))
 (and progress (or (not (<= 1 count (- n t))) (< (- remaining 1) 0)
                   (distinct (select after t) byte)))
 (and (not progress) (distinct after before))
 (and (or (< i t) (>= i next)) (distinct (select after i) (select before i)))))
"#;

const LOOP: &str = r#"
(declare-const history (Array Int Int))
(define-fun recorded () (Array Int Int) (ite progress (store history t byte) history))
; Encode the matched Result as either continuation, success, or
; TransferError(cause,transferred). EOF and InvalidAccess are distinct.
(define-fun exit () Bool (or empty eof error))
(define-fun cause () Int (ite eof 1 (ite error 2 0)))
(define-fun reported () Int t)
(define-fun prefix ((k Int)) Bool (and (<= 0 i) (< i k)))
(assert (=> (prefix t) (= (select before i) (select history i))))
(assert (or
 (prefix 0)
 (and (not (< t n)) (or (distinct t n) (not exit) (distinct cause 0)))
 (and eof (or (not exit) (distinct cause 1) (distinct reported t)))
 (and error (or (not exit) (distinct cause 2) (distinct reported t)))
 (and (or progress retry) exit)
 (and (< t n)
  (or empty (not (or progress eof retry error))
      (not (<= t next n))
      (and progress (or (<= next t) (distinct (- next t) 1)))
      (and (or eof retry error) (distinct next t))
      (and (prefix next) (distinct (select after i) (select recorded i)))
      (and (prefix t) (distinct (select after i) (select history i)))))))
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::z3_solver::{Outcome, Solver};
    use std::time::{Duration, Instant};

    #[test]
    fn countermodels_for_bad_steps() -> Result<()> {
        let mut solver = Solver::spawn()?;
        for (query, before, after) in [
            (LOOP, "(ite eof 1", "(ite eof 2"),
            (LOOP, "reported () Int t", "reported () Int 0"),
            (LOOP, "(store before t byte)", "(store before 0 byte)"),
            (LOOP, "(ite progress 1 0)", "(ite progress 2 0)"),
            (
                LOOP,
                "(ite progress 1 0)",
                "(ite retry 1 (ite progress 1 0))",
            ),
            (LOOP, "(store history t byte)", "(store history t 0)"),
            (POST, "(store before t byte)", "(store before (+ t 1) byte)"),
            (
                POST,
                "(store before t byte) before",
                "(store before t byte) (store before 0 byte)",
            ),
        ] {
            let correct = format!("{STEP}{query}");
            let changed = correct.replace(before, after);
            assert_ne!(correct, changed);
            for (wire, sat) in [(&correct, false), (&changed, true)] {
                let verdict =
                    solver.check(wire, &[], false, Instant::now() + Duration::from_secs(5))?;
                assert!(
                    matches!(
                        (verdict, sat),
                        (Outcome::Sat(_), true) | (Outcome::Unsat(_), false)
                    ),
                    "{before}"
                );
            }
        }
        Ok(())
    }

    #[test]
    fn empty_reader_roster_cannot_discharge_a_cached_loop() {
        for providers in [Value::Null, json!([]), json!({})] {
            let job = json!({"kind":"read_exact_induction","status":"VERIFIED","read_providers":providers});
            let mut reply = json!({"ok":true,"report":{}});
            super::super::sequence_proof::attach(&mut reply, vec![job]);
            assert_eq!(reply["ok"], false);
            assert_eq!(reply["report"]["sequence_checks"][0]["status"], "UNKNOWN");
        }
    }
}
