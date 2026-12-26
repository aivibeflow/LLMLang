//! Refusal analysis only. Check a closed source prefix and hand the actual
//! remaining statements to the existing exact loop projector. No row is staged.
use crate::{hash, validation, Package, Result};
use llmlang_spg::{
    canonical_ast::{file_open_active as open, memory_read as ast},
    FunctionSignature,
};
use quote::{format_ident, ToTokens};
use serde_json::{json, Value};
use syn::{parse_quote, Block};

pub(crate) fn prototype(signature: &Value) -> bool {
    *signature
        == json!({"safety":"safe","parameters":[{"name":"path","type":"ByteSlice"}],
        "result":{"result":["Unit",{"struct_impl_hash":ast::TRANSFER}]}})
}

fn split(source: &str) -> Result<(Block, Block)> {
    let bad = || validation("invalid scoped read acquisition, destination or exclusive loans");
    let mut prefix: Block = syn::parse_str(source).map_err(|_| bad())?;
    let transfer = format_ident!("Record_{}", ast::TRANSFER);
    let options = format_ident!("Record_{}", open::OPTIONS);
    let access = format_ident!("Constant_{}", open::ACCESS);
    let creation = format_ident!("Constant_{}", open::CREATION);
    let expected: Block = parse_quote!({
        let options = #options {access:#access::ReadOnly,creation:#creation::OpenExisting,truncate:false,append:false,};
        let mut input = match stdlib::io::open(path, options) {
            Ok(opened) => opened,
            Err(cause) => return Err(#transfer {cause, transferred:0u64}),
        };
        let mut storage = [0u8; 6];
        let dst = &mut storage[..];
        let file = &mut input;
    });
    if prefix.stmts.len() <= expected.stmts.len() {
        return Err(bad());
    }
    let mut body: Block = parse_quote!({});
    body.stmts = prefix.stmts.split_off(expected.stmts.len());
    if prefix.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(bad());
    }
    Ok((prefix, body))
}

// Reject a different staged selection even if committed providers replay.
// Check the local interface as well as the target implementation.
fn binding(p: &Package, name: &str) -> Result<Value> {
    let fail = || validation("missing or ambiguous scoped read binding");
    let mut matches = p.tables["bindings"].values().filter_map(|b| {
        let id = b["interface_hash"].as_str()?;
        let api = p.tables["interfaces"].get(id)?;
        (b["arch"] == "x86_64" && b["os"] == "linux" && api["name"] == name).then_some((id, api, b))
    });
    let (id, api, b) = matches.next().ok_or_else(fail)?;
    let pin = b["impl_hash"].as_str().ok_or_else(fail)?;
    let row = p.tables["functions"].get(pin).ok_or_else(fail)?;
    if matches.next().is_some()
        || api["public_contract_hash"] != row["provided_contract_hash"]
        || api["function_signature_hash"] != row["function_signature_hash"]
        || llmlang_spg::target_scope(row).map_err(validation)? != crate::native::LINUX_X86_64
    {
        return Err(fail());
    }
    Ok(
        json!({"interface":id,"name":name,"signature":row["function_signature_hash"],
      "contract":api["public_contract_hash"],"implementation":pin}),
    )
}

fn bindings(p: &Package) -> Result<Value> {
    Ok(
        json!({"open":binding(p,"stdlib.io.open")?,"reader":binding(p,"stdlib.io.read")?,
       "cleanup":binding(p,"stdlib.File.dispose")?}),
    )
}

pub(crate) fn refusal(
    p: &Package,
    sig: &FunctionSignature,
    source: &str,
    provided: &str,
) -> Result<String> {
    if !prototype(&sig.typed) || provided != ast::PLAIN {
        return Err(validation("wrong scoped read signature or contract"));
    }
    let (prefix, body) = split(source)?;
    // These two locals are determined by the typed success binding and
    // whole initialized byte array. There is no external File or dst argument.
    let mut inner = ast::signature(true);
    inner["parameters"][0]["type"]["type"]["struct_impl_hash"] = json!(open::FILE);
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
            "local_types":scope.typed["parameters"],"initialized_array":{"element":"U8","length":6,"value":0}});
        error.message =
            "scoped read lacks proof of stable applicable descriptor through cleanup".into();
    }
    Err(error)
}

// Only attach local facts after normal provider, layout and affine replay.
pub(super) fn attach(server: &crate::Server, p: &Package, report: &Value) -> Result<Value> {
    let source = &report["lexical_source"];
    let caller = &report["caller_composition"];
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
        "checks":checks(server)?,"source":source,"acquisition":"open success only, Err returns zero progress",
        "local_owner":"input","receiver":"file","destination":"dst","allocation":"storage",
        "release":"end child loan on each normal return, drop input on scope exit",
        "missing":"descriptor table and status stability from acquisition through disposal",
        "kernel":"ASSUMED only for applicable synchronous read"});
    check["query_hash"] = json!(hash(&("adr060/scoped-read-refusal/v1", &check))?);
    Ok(check)
}

// The checked source has no local mutation of the handle. Separate that
// fact from environment transitions on the same table or description.
// SAT is a missing implication, never an assertion of real interference.
fn checks(server: &crate::Server) -> Result<Value> {
    use crate::z3_solver::Outcome;
    use std::time::{Duration, Instant};
    server.with_z3_solver(|solver| {
        let mut rows = json!({});
        for (name, goal, sat) in [
            (
                "local_extent",
                "(or (< lo 0) (>= lo 6) (distinct hi 6) (> progress 6))",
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
(assert (and (= size 6) (= base 0) (= n 6)))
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
