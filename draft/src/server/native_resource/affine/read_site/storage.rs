//! Translate the precise exclusive slice call into the selected WriteBuffer
//! obligation. All allocation and stability facts are conditional on entry.
use crate::{
    dependency_upgrade::loans, hash, memory_read::file_frame::STEP,
    read_prefix::NativeFileTransfer, validation, z3_solver::Outcome, Result, Server,
};
use llmlang_spg::canonical_ast::{file_transfer::Mode, memory_read};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

pub(super) fn check(
    server: &Server,
    site: &Value,
    read: &NativeFileTransfer,
    reader: &Value,
    record: &str,
) -> Result<Value> {
    let fail =
        || validation("read site requires exact slice origin and selected WriteBuffer extent");
    let transfer = site["signature"]["result"]["result"][1]["struct_impl_hash"].as_str().ok_or_else(fail)?;
    let expected = memory_read::exact_signature(record, transfer);
    let body = &reader["canonical_body"]["body"];
    if site["signature"] != expected
        || body["kind"] != "file_read"
        || body["record"]["struct_impl_hash"] != record
        || body["read"]["reference"] != site["requirement"]
        || body["operands"]
            != json!([{"descriptor_parameter":0},{"exclusive_parameter":1},{"length_parameter":1}])
        || read.evidence["substitution"]
            != json!({"destination_parameter":1,"count":"slice_length_of_destination"})
    {
        return Err(fail());
    }
    let requirement: llmlang_spg::canonical_ast::PackageCall =
        serde_json::from_value(site["requirement"].clone())?;
    let (_, provider) = server.active_unified(&requirement.package_slot)?.ok_or_else(fail)?;
    let role = Mode::Read.descriptor_use().call_role(&requirement).map_err(validation)?;
    crate::syscall_contracts::check_descriptor(provider, &requirement, role)?;
    let package = provider.package();
    let wrapper = package.tables["functions"]
        .get(&read.call.callee_impl_hash)
        .ok_or_else(fail)?;
    let signature = package.function_signature(wrapper).map_err(validation)?;
    let loan = loans::check(&signature, &read.evidence["provider_correspondence"])?;
    let transfer = &loan["transfer"];
    if transfer["requires_writable_buffer"] != true
        || transfer["buffer_parameter"] != 1
        || transfer["count_parameter"] != 2
        || wrapper["function_signature_hash"] != site["requirement"]["function_signature_hash"]
    {
        return Err(fail());
    }
    let checks=server.with_z3_solver(|solver|{
        let mut rows=BTreeMap::new();
        for (name,premises,violation,sat) in [
            ("extent","entry","bad",false),
            ("different_allocation","(and geometry (distinct child root) alive exclusive initialized)","bad",true),
            ("expired","(and geometry (= child root) (not alive) exclusive initialized)","bad",true),
            ("aliased","(and geometry (= child root) alive (not exclusive) initialized)","bad",true),
            ("uninitialized","(and geometry (= child root) alive exclusive (not initialized))","bad",true),
            ("off_by_one","(and (= child root) alive exclusive initialized (= start lo) (= length (+ 1 (- n p))))","bad",true),
            ("retry","(and entry released (= r (- 4)))","(or (distinct (+ base progress) start) (distinct (- n progress) length))",false),
            ("reborrow","(and entry released (< progress n))","(or (< (+ base progress) start) (<= (- n progress) 0) (> (- n progress) length) (distinct (+ base progress (- n progress)) hi) deferred)",false),
            ("retained","(and entry retained)","(not released)",true),
            ("exit","(and entry released)","(or (< progress 0) (> progress n) deferred)",false),
        ]{
            let query=format!("{STEP}
(declare-const root Int)
(declare-const child Int)
(declare-const start Int)
(declare-const length Int)
(declare-const initialized Bool)
(declare-const exclusive Bool)
(declare-const alive Bool)
(define-fun geometry () Bool (and (= start lo) (= length (- n p))))
(define-fun entry () Bool (and geometry (= child root) alive exclusive initialized))
(define-fun released () Bool (not retained))
(define-fun bad () Bool (or (distinct child root) (not alive) (not exclusive) (not initialized)
  (< start base) (<= length 0) (> (+ start length) size) (distinct (+ start length) hi)))
(assert (and {premises} {violation}))");
            let answer=solver.check(&query,&[],false,Instant::now()+Duration::from_secs(5))?;
            if !matches!((answer,sat),(Outcome::Sat(_),true)|(Outcome::Unsat(_),false)){
                return Err(validation(format!("read caller storage check failed: {name}")));
            }
            rows.insert(name,json!({"query":hash(&query)?,"result":if sat {"sat"}else{"unsat"}}));
        }
        if solver.fingerprint.is_none() || solver.toolchain_changed(){return Err(validation("missing stable read storage solver"));}
        Ok(json!({"queries":rows,"solver":solver.version,"fingerprint":hash(&solver.fingerprint)?}))
    })?;
    Ok(
        json!({"source":body["operands"],"site":site["query_hash"],"loan":loan,
       "geometry":checks,"origin":"exclusive dst parameter 1, same allocation by slice projection",
       "preconditions":["valid initialized live exclusive parent","stable disjoint storage through observation"],
       "discharged_at_concrete_entry":false}),
    )
}
