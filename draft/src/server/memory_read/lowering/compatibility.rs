//! Reflexivity on rederived, exact contracts only. These are interface
//! implications, never evidence of either body's implementation.
use crate::{
    changes, hash,
    obligations::{self, CallsByCaller},
    validation, Package, Result,
};
use llmlang_spg::canonical_ast::{bootstrap_stdio_forward::READ_PREFIX, memory_read::PLAIN};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub(super) fn replay(
    p: &Package,
    emitted: &CallsByCaller,
    staged: &BTreeMap<String, Value>,
    site: &str,
    helper: &str,
) -> Result<Value> {
    let fail = || validation("stale scoped compatibility obligation");
    if emitted.len() != 2 || staged.len() != 3 || obligations::rows(p, emitted)? != *staged {
        return Err(fail());
    }
    let mut results = BTreeMap::new();
    for (caller, calls) in emitted {
        let source = p.tables["functions"].get(caller).ok_or_else(fail)?;
        if source["provided_contract_hash"] != PLAIN {
            return Err(fail());
        }
        for call in calls {
            let target = p.tables["functions"]
                .get(&call.callee_impl_hash)
                .ok_or_else(fail)?;
            let (role, contract) = match (&call.binding, caller.as_str()) {
                (None, id) if id == site && call.callee_impl_hash == helper => ("local", PLAIN),
                (Some(binding), id)
                    if id == helper
                        && binding.interface.required_contract_hash
                            == call.required_contract_hash =>
                {
                    match binding.interface.name.as_str() {
                        "stdlib.io.open" => ("open", PLAIN),
                        "stdlib.io.read" => ("read", READ_PREFIX),
                        _ => return Err(fail()),
                    }
                }
                _ => return Err(fail()),
            };
            if call.required_contract_hash != contract
                || target["provided_contract_hash"] != contract
            {
                return Err(fail());
            }
            changes::check_exact_function_contract(p, contract)?;
            let rules = p.tables["contract_rules"]
                .values()
                .filter(|r| r["contract_hash"] == contract)
                .collect::<Vec<_>>();
            // No requires. The only nonempty postcondition occurs identically
            // on both sides of read. Do not infer frame, release or FD rights.
            match (role, rules.as_slice()) {
                ("read", [rule])
                    if rule["kind"] == "ensures"
                        && rule["predicate"] == crate::syscall_contracts::READ_PREFIX => {}
                ("open" | "local", []) => {}
                _ => return Err(fail()),
            }
            let (pin, row) =
                obligations::compatibility_row(&p.manifest, caller, PLAIN, contract, call)?;
            if staged.get(&pin) != Some(&row) {
                return Err(fail());
            }
            let evidence = json!({"role":role,"obligation":pin,"context":row["verification_context_hash"],"provided":contract,
         "required":call.required_contract_hash,"rules":rules,"precondition":"empty","refinement":"identical_exact_contract"});
            if results.insert(role, evidence).is_some() {
                return Err(fail());
            }
        }
    }
    if results.len() != 3 {
        return Err(fail());
    }
    Ok(
        json!({"edges":results,"digest":hash(&("adr060/private-reflexivity/v1",&results))?,"verification_runs":0}),
    )
}
