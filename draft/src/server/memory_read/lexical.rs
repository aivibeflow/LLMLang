//! Refusal analysis only. Check a closed source prefix and hand the actual
//! remaining statements to the existing exact loop projector. No row is staged.
use crate::{hash, validation, Package, Result};
use llmlang_spg::{
    canonical_ast::{file_open_active as open, memory_read as ast},
    named_function_text::scoped_read, FunctionSignature,
};
use quote::{format_ident, ToTokens};
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub(crate) fn prototype(signature: &Value) -> bool {
    let Some(transfer) = signature["result"]["result"][1]["struct_impl_hash"].as_str() else { return false };
    llmlang_spg::check_hash(transfer).is_ok() && *signature
        == json!({"safety":"safe","parameters":[{"name":"path","type":"ByteSlice"}],
        "result":{"result":["Unit",{"struct_impl_hash":transfer}]}})
}

fn split(p: &Package, source: &str, transfer: &str) -> Result<(Block, Block, scoped_read::Storage)> {
    let bad = || validation("invalid scoped read acquisition, destination or exclusive loans");
    let mut prefix: Block = syn::parse_str(source).map_err(|_| bad())?;
    let selected = binding(p, open::KIND)?;
    let opener = selected["implementation"].as_str().ok_or_else(bad)?;
    let inputs = open::Inputs::from_body(&p.tables["functions"][opener]["canonical_body"]).map_err(validation)?;
    let path = syn::parse_str::<syn::Path>(&selected["name"].as_str().ok_or_else(bad)?.replace('.', "::"))
        .map_err(|_| bad())?;
    let transfer = format_ident!("Record_{}", transfer);
    let options = format_ident!("Record_{}", inputs.options);
    let access = format_ident!("Constant_{}", inputs.access);
    let creation = format_ident!("Constant_{}", inputs.creation);
    let (buffer, initializer) = scoped_read::source_storage(&prefix).map_err(validation)?;
    let expected: Block = parse_quote!({
        let options = #options {access:#access::ReadOnly,creation:#creation::OpenExisting,truncate:false,append:false,};
        let mut input = match #path(path, options) {
            Ok(opened) => opened,
            Err(cause) => return Err(#transfer {cause, transferred:0u64}),
        };
        let mut storage = #initializer;
        let dst = &mut storage[..];
        let file = &mut input;
    });
    if prefix.stmts.len() < expected.stmts.len() {
        return Err(bad());
    }
    let mut body: Block = parse_quote!({});
    body.stmts = prefix.stmts.split_off(expected.stmts.len());
    if prefix.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(bad());
    }
    Ok((prefix, body, buffer))
}

// Reject a different staged selection even if committed providers replay.
// Check the local interface as well as the target implementation.
fn binding(p: &Package, role: &str) -> Result<Value> {
    let fail = || validation("missing or ambiguous scoped read binding");
    let mut matches = p.tables["bindings"].values().filter_map(|b| {
        let id = b["interface_hash"].as_str()?;
        let api = p.tables["interfaces"].get(id)?;
        let row = p.tables["functions"].get(b["impl_hash"].as_str()?)?;
        let body = &row["canonical_body"];
        let matched = match role {
            open::KIND => body["body"]["kind"] == role,
            "reader" => llmlang_spg::canonical_ast::file_transfer::Mode::from_body(body)
                == Some(llmlang_spg::canonical_ast::file_transfer::Mode::Read),
            _ => api["name"] == role,
        };
        (b["arch"] == "x86_64" && b["os"] == "linux" && matched).then_some((id, api, b))
    });
    let (id, api, b) = matches.next().ok_or_else(fail)?;
    let pin = b["impl_hash"].as_str().ok_or_else(fail)?;
    let row = p.tables["functions"].get(pin).ok_or_else(fail)?;
    let resolved = llmlang_spg::signature_bindings::check_binding(
        p, api, row, b["version_hash"].as_str(), crate::native::LINUX_X86_64,
    ).map_err(validation)?;
    if matches.next().is_some()
        || api["public_contract_hash"] != row["provided_contract_hash"]
        || llmlang_spg::target_scope(row).map_err(validation)? != crate::native::LINUX_X86_64
    {
        return Err(fail());
    }
    Ok(
        json!({"interface":id,"name":api["name"],"signature":api["function_signature_hash"],
            "implementation_signature":row["function_signature_hash"],"resolved_structures":resolved.records,
            "contract":api["public_contract_hash"],"implementation":pin}),
    )
}

fn owner(p: &Package) -> Result<&str> {
    let selected = binding(p, open::KIND)?;
    let row = p.tables["functions"]
        .get(
            selected["implementation"]
                .as_str()
                .ok_or_else(|| validation("missing open binding"))?,
        )
        .ok_or_else(|| validation("missing acquisition"))?;
    open::record(&row["canonical_body"]).map_err(validation)
}

fn bindings(p: &Package) -> Result<Value> {
    Ok(
        json!({"open":binding(p,open::KIND)?,"reader":binding(p,"reader")?,
       "cleanup":binding(p,&crate::native_resource::cleanup_name(p,owner(p)?)?)?}),
    )
}

pub(crate) fn refusal(
    p: &Package,
    sig: &FunctionSignature,
    source: &str,
    provided: &str,
) -> Result<String> {
    if !prototype(&sig.typed) || provided != ast::plain_contract() {
        return Err(validation("wrong scoped read signature or contract"));
    }
    let transfer = sig.typed["result"]["result"][1]["struct_impl_hash"].as_str().unwrap();
    let (prefix, body, buffer) = split(p, source, transfer)?;
    if body.stmts.is_empty() {
        return Err(validation("missing scoped read loop"));
    }
    // These two locals are determined by the typed success binding and
    // whole initialized byte array. There is no external File or dst argument.
    let inner = ast::exact_signature(&owner(p)?, transfer);
    let text = llmlang_spg::function_signature_text(&inner).map_err(validation)?;
    let scope = llmlang_spg::parse_function_signature(&p.manifest, &text).map_err(validation)?;
    let mut error = match super::project(p, &scope, &body.to_token_stream().to_string(), provided) {
        Ok(_) => return Err(validation("scoped read requires the exact File loop")),
        Err(e) => e,
    };
    if let Some(report) = error
        .verification
        .as_deref_mut()
        .filter(|r| r.get("conditional_progress").is_some())
    {
        report["lexical_source"] = json!({"signature":sig.typed,"contract":provided,
            "bindings":bindings(p)?,"prefix":prefix.to_token_stream().to_string(),"loop_site":report["site"]["query_hash"],
            "local_types":scope.typed["parameters"],"initialized_array":{"element":"U8","length":buffer.extent,"value":buffer.byte}});
        error.message = "scoped read lacks a verified closed process entry through disposal".into();
    }
    Err(error)
}

// Only attach local facts after normal provider, layout and affine replay.
pub(super) fn attach(server: &crate::Server, p: &Package, report: &Value) -> Result<Value> {
    let source = &report["lexical_source"];
    let caller = &report["caller_composition"];
    let bad = || validation("changed scoped read allocation");
    let transfer = source["signature"]["result"]["result"][1]["struct_impl_hash"]
        .as_str().ok_or_else(bad)?;
    llmlang_spg::check_hash(transfer).map_err(validation)?;
    let (_, rest, buffer) = split(p, source["prefix"].as_str().ok_or_else(bad)?, transfer)?;
    if !rest.stmts.is_empty()
        || source["initialized_array"] != json!({"element":"U8","length":buffer.extent,"value":buffer.byte})
    {
        return Err(bad());
    }
    if source["bindings"] != bindings(p)?
        || ["open", "reader", "cleanup"]
            .iter()
            .any(|role| source["bindings"][*role]["implementation"] != caller[*role])
        || caller["status"] != "CONDITIONAL_COMPOSITION"
        || caller["admitted"] != false
        || source["loop_site"] != caller["buffer"]["site"]
        || source["local_types"] != report["site"]["signature"]["parameters"]
        || caller["frame_query"] != report["returning_frame"]["query_hash"]
    {
        return Err(validation(
            "scoped read requires exact selected provider composition",
        ));
    }
    let mut check = json!({"status":"REFUSED","admitted":false,"composition":caller["query_hash"],
        "checks":checks(server, buffer.extent)?,"source":source,"acquisition":"open success only, Err returns zero progress",
        "local_owner":"input","receiver":"file","destination":"dst","allocation":"storage",
        "release":"end child loan on each normal return, drop input on scope exit",
        "missing":"verified closed process entry reaching this scope",
        "kernel":"ASSUMED only for applicable synchronous read"});
    check["query_hash"] = json!(hash(&("adr060/scoped-read-refusal/v1", &check))?);
    Ok(check)
}

// STEP leaves the previous byte unconstrained. In particular the bounds
// and descriptor checks apply to every fill value, including bytes already
// overwritten by earlier reads. The source digest binds the exact initializer.
// The checked source has no local mutation of the handle. Separate that
// fact from environment transitions on the same table or description.
// SAT is a missing implication, never an assertion of real interference.
fn checks(server: &crate::Server, extent: u64) -> Result<Value> {
    use crate::z3_solver::Outcome;
    use std::time::{Duration, Instant};
    server.with_z3_solver(|solver| {
        let mut rows = json!({});
        for (name, goal, sat) in [
            (
                "local_extent",
                "(or (< lo 0) (>= lo size) (distinct hi size) (> progress size))",
                false,
            ),
            ("retry", "(and (= r (- 4)) (distinct progress lo))", false),
            (
                "stable_scope",
                "(and (not close) (not replace) (not change_flags) (not applicable))",
                false,
            ),
            (
                "closed",
                "(and close (not replace) (not change_flags) (not applicable))",
                true,
            ),
            (
                "same_number_rebound",
                "(and (not close) replace (not change_flags) (not applicable))",
                true,
            ),
            (
                "changed_mode",
                "(and (not close) (not replace) change_flags (not applicable))",
                true,
            ),
        ] {
            let query = format!(
                "{}
(assert (and (= size {extent}) (= base 0) (= n {extent})))
(declare-const fd Int)
(assert (and (<= 0 fd) (<= fd 2147483647)))
(declare-const close Bool)
(declare-const replace Bool)
(declare-const change_flags Bool)
; fd remains the number stored in the protected owner. Model 1 as the
; acquired object, 0 as empty, 2 as another object at that same number.
(define-fun slot () Int (ite replace 2 (ite close 0 1)))
(define-fun applicable () Bool (and (= slot 1) (not change_flags)))
(assert {goal})",
                super::file_frame::STEP
            );
            let answer =
                solver.check(&query, &[], false, Instant::now() + Duration::from_secs(5))?;
            if !matches!(
                (answer, sat),
                (Outcome::Sat(_), true) | (Outcome::Unsat(_), false)
            ) {
                return Err(validation("inconclusive scoped read obligation"));
            }
            rows[name] = json!({"query":hash(&query)?,"result":if sat {"sat"}else{"unsat"}});
        }
        if solver.fingerprint.is_none() || solver.toolchain_changed() {
            return Err(validation("unstable scoped read solver"));
        }
        Ok(rows)
    })
}
