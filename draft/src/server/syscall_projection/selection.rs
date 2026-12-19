//! Test vector for the full selected content. The graph still refuses
//! admission, so construct a claimed manifest from the audited facts and
//! test it separately from the graph-derived production stamp.
use super::*;
use llmlang_spg::selected_manifest::{
    ContractRequest, FunctionBinding, SelectedManifest, SemanticRoot,
};

pub(super) fn project(
    local: &mut Package,
    source: &Program,
    functions: &BTreeMap<String, SemanticFunction>,
) -> Result<()> {
    let mut bindings = Vec::new();
    for old in source.tables["bindings"].values() {
        let f = &functions[field(old, "impl_hash")?];
        let public = &source.tables["interfaces"][field(old, "interface_hash")?];
        let name = field(public, "name")?;
        let contract = field(public, "public_contract_hash")?;
        let signature = &f.function_signature_hash;
        let key = interface_hash(name, contract, signature).map_err(validation)?;
        if f.canonical_body["body"]["transfer"]["kind"] != "return"
            || f.provided_contract_hash != contract
            || old["arch"] != f.arch
            || old["os"] != f.os
        {
            return Err(validation("invalid projected syscall binding"));
        }
        let interface = json!({
            "interface_hash":key, "name":name, "public_contract_hash":contract,
            "function_signature_hash":signature,
        });
        if local
            .tables
            .get_mut("interfaces")
            .unwrap()
            .insert(key.clone(), interface)
            .is_some()
        {
            return Err(validation("duplicate projected syscall interface"));
        }
        bindings.push(FunctionBinding {
            interface_hash: key,
            impl_hash: f.impl_hash.clone(),
            arch: f.arch.clone(),
            os: f.os.clone(),
        });
    }
    changes::check_definition_identities(local)?;
    // A boundary contract owns a rule that points to its wrapper. Traversing
    // outward from bindings alone cannot recover the contracts or unbound
    // implementations. Use the existing contract root role for each fact.
    let mut roots = vec![];
    let mut implementations = BTreeSet::new();
    for rule in local.tables["contract_rules"].values() {
        let id = field(
            &rule["predicate"]["syscall_boundary"],
            "implementation_hash",
        )?;
        if !local.tables["functions"].contains_key(id) || !implementations.insert(id.to_owned()) {
            return Err(validation("invalid boundary root implementation"));
        }
        roots.push(SemanticRoot::ContractRequest {
            contract_hash: field(rule, "contract_hash")?.into(),
        });
    }
    if implementations.len() != 358
        || implementations.len() != local.tables["functions"].len()
        || bindings.len() != 355
        || local.tables["interfaces"].len() != 357
        || local.tables["contracts"].len() != 359
    {
        return Err(validation("incomplete syscall publication vector"));
    }
    let mut contract_requests = vec![];
    for (key, row) in &local.tables["contracts"] {
        contract_requests.push(ContractRequest {
            contract_hash: key.clone(),
            user_request_texts: serde_json::from_value(row["user_request_texts"].clone())?,
        });
    }
    let manifest = SelectedManifest {
        profile: local.manifest.language_version.clone(),
        implementations: implementations.into_iter().collect(),
        interfaces: local.tables["interfaces"].keys().cloned().collect(),
        imports: llmlang_spg::unified_imports::from_rows(&local.tables["imports"], true)
            .map_err(validation)?,
        bindings,
        contract_requests,
        roots,
        structure_bindings: vec![],
        exports: vec![],
        constants: vec![],
        structures: vec![],
        static_variables: vec![],
    };
    stamp(local, manifest)
}

/// Stamp the explicit comparison vector without calling the publication gate.
pub(crate) fn stamp(local: &mut Package, manifest: SelectedManifest) -> Result<()> {
    let version = manifest.version_hash().map_err(validation)?;
    let document = manifest.projection().map_err(validation)?;
    local.tables.get_mut("versions").unwrap().insert(
        version.clone(),
        json!({
            "version_hash":version, "selected_manifest":document,
        }),
    );
    for binding in manifest.bindings {
        let mut row = serde_json::to_value(&binding)?;
        row["version_hash"] = json!(version);
        let key = format!(
            "{version}:{}:{}:{}",
            binding.interface_hash, binding.arch, binding.os
        );
        if local
            .tables
            .get_mut("bindings")
            .unwrap()
            .insert(key, row)
            .is_some()
        {
            return Err(validation("duplicate target binding in the syscall vector"));
        }
    }
    Ok(())
}
