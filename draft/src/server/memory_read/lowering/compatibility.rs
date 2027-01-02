//! Reflexivity on rederived, exact contracts only. These are interface
//! implications, never evidence of either body's implementation.
use crate::{
    changes, hash,
    obligations::{self, CallsByCaller, ResolvedCall},
    validation, Package, Result,
};
use llmlang_spg::canonical_ast::{
    memory_read::plain_contract, PackageCall,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// Match an emitted edge to the exact requirement and implementation selected
/// for one typed operand. Equal contracts alone do not identify a call site.
fn matches_operand(call: &ResolvedCall, (operand, selected): (&PackageCall, &str)) -> Result<bool> {
    let Some(binding) = &call.binding else {
        return Ok(false);
    };
    operand.validate().map_err(validation)?;
    let api = &binding.interface;
    Ok(call.callee_impl_hash == selected
        && call.required_contract_hash == operand.required_contract_hash
        && api.required_contract_hash == operand.required_contract_hash
        && api.name == operand.qualified_interface
        && api.interface_hash == operand.required_interface_hash
        && api.interface_hash
            == llmlang_spg::semantic_identity::interface_hash(
                &api.name,
                &api.required_contract_hash,
                &operand.function_signature_hash,
            )
            .map_err(validation)?)
}

pub(super) fn replay(
    p: &Package,
    emitted: &CallsByCaller,
    staged: &BTreeMap<String, Value>,
    site: &str,
    helper: &str,
    [acquire, read]: [(&PackageCall, &str); 2],
) -> Result<Value> {
    let fail = || validation("stale scoped compatibility obligation");
    if acquire.0.package_slot != read.0.package_slot
        || emitted.len() != 2
        || staged.len() != 3
        || obligations::rows(p, emitted)? != *staged
    {
        return Err(fail());
    }
    let mut results = BTreeMap::new();
    for (caller, calls) in emitted {
        let source = p.tables["functions"].get(caller).ok_or_else(fail)?;
        if source["provided_contract_hash"] != plain_contract() {
            return Err(fail());
        }
        for call in calls {
            let target = p.tables["functions"]
                .get(&call.callee_impl_hash)
                .ok_or_else(fail)?;
            let (role, contract) = match (&call.binding, caller.as_str()) {
                (None, id) if id == site && call.callee_impl_hash == helper => ("local", plain_contract()),
                (Some(_), id) if id == helper && matches_operand(call, acquire)? => ("open", plain_contract()),
                (Some(_), id) if id == helper && matches_operand(call, read)? => {
                    let contract = read.0.required_contract_hash.as_str();
                    let signature = p.function_signature(target).map_err(validation)?;
                    crate::read_prefix::file_rule(p, contract, &signature.typed)?;
                    ("read", contract)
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
                ("read", [_]) => {} // Exact rule checked against the target above.
                ("open" | "local", []) => {}
                _ => return Err(fail()),
            }
            let (pin, row) =
                obligations::compatibility_row(&p.manifest, caller, plain_contract(), contract, call)?;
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

#[test]
fn operand_selection_binds_the_interface_signature_contract_and_target() {
    use crate::{native::InterfacePin, obligations::ResolvedBinding};
    let selected = "1".repeat(64);
    for (slot, path) in [("ports", "fetch"), ("vendor.storage", "stream.consume")] {
        let name = format!("{slot}.{path}");
        let sig = "2".repeat(64);
        let hash = llmlang_spg::semantic_identity::interface_hash(&name, plain_contract(), &sig).unwrap();
        let mut operand = PackageCall {
            package_slot: slot.into(),
            qualified_interface: name.clone(),
            required_interface_hash: hash.clone(),
            required_contract_hash: plain_contract().into(),
            function_signature_hash: sig,
        };
        let mut edge = ResolvedCall {
            callee_impl_hash: selected.clone(),
            required_contract_hash: plain_contract().into(),
            binding: Some(ResolvedBinding {
                target_arch: "x86_64".into(),
                target_os: "linux".into(),
                binding_arch: "x86_64".into(),
                binding_os: "linux".into(),
                interface: InterfacePin {
                    name,
                    version_hash: "3".repeat(64),
                    interface_hash: hash,
                    required_contract_hash: plain_contract().into(),
                },
                provider_inputs_hash: Some("4".repeat(64)),
            }),
        };
        assert!(matches_operand(&edge, (&operand, &selected)).unwrap());
        assert!(!matches_operand(&edge, (&operand, &"5".repeat(64))).unwrap());
        let valid = edge.clone();
        edge.required_contract_hash = llmlang_spg::canonical_ast::file_transfer::read_prefix().into();
        assert!(!matches_operand(&edge, (&operand, &selected)).unwrap());
        edge = valid.clone();
        edge.binding.as_mut().unwrap().interface.interface_hash = "6".repeat(64);
        assert!(!matches_operand(&edge, (&operand, &selected)).unwrap());
        edge.binding = None;
        assert!(!matches_operand(&edge, (&operand, &selected)).unwrap());
        operand.function_signature_hash = "7".repeat(64);
        assert!(!matches_operand(&valid, (&operand, &selected)).unwrap());
    }
}
