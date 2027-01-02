//! Check ordinary unpublished rows before the edited workspace can escape.
use crate::{Program, Result};
use serde_json::json;

pub(crate) fn current(provider: &Program) -> Result<bool> {
    Ok(provider.unified
        && provider.publication_inputs()?["imports"] == crate::syscall_contracts::file_imports()?)
}

use crate::{changes, hash, native, obligations, publication, validation, Server, ServerError};
use llmlang_spg::canonical_ast::{file_buffer as io, file_open_active as open, memory_read as ast};
use serde_json::Value;
use std::collections::BTreeSet;

use llmlang_spg::{named_function_text::scoped_read, semantic_identity::SemanticFunction};

pub(crate) fn transient(owner: &Program) -> bool {
    owner.unified
        && owner.tables["functions"]
            .values()
            .any(|row| scoped_read::covers(&row["canonical_body"]))
}

pub(crate) fn gate(server: &Server, owner: &Program, ops: &Value) -> ServerError {
    match stage(server, owner, ops) {
        Ok(report) => validation("scoped entry lacks verified hosted process participation")
            .with_verification(report),
        Err(e) => e,
    }
}

fn stage(server: &Server, owner: &Program, ops: &Value) -> Result<Value> {
    let fail = || validation("invalid scoped application entry or binding");
    let batch = ops.as_array().ok_or_else(fail)?;
    if batch.len() != 7
        || owner.tables["imports"].len() != 1
        || !owner.tables["exports"].is_empty()
        || !owner.tables["static_variables"].is_empty()
        || !owner.tables["structure_bindings"].is_empty()
    {
        return Err(fail());
    }
    // Recover the graph through declared local references. Every operation
    // is checked below and the resulting pins are checked against selection.
    let selected = batch.iter().find(|op| op["op"] == "set_entry_point").ok_or_else(fail)?;
    let root = selected["implementation"]["local"].as_str().ok_or_else(fail)?;
    if *selected != json!({"op":"set_entry_point","implementation":{"local":root},"expected_implementation":null}) {
        return Err(fail());
    }
    let function = |id: &str| batch.iter()
        .find(|op| op["op"] == "put_function" && op["id"] == id).ok_or_else(fail);
    let source = function(root)?["canonical_body"].as_str().ok_or_else(fail)?;
    let (_, member) = scoped_read::entry_callee(source)
        .filter(|(package, name)| package == &owner.name && name != "main")
        .ok_or_else(|| validation("unexpected call or effect in scoped main"))?;
    let mut functions = Vec::new();
    let mut ids = BTreeSet::new();
    for name in [member.as_str(), "main"] {
        // Resolve the source segments once. The declaration and its binding
        // must still carry the exact original spelling and interface hash.
        let selected = llmlang_spg::unified_imports::local_interface(
            &owner.tables["interfaces"], &format!("{}.{name}", owner.name),
        ).map_err(validation)?.ok_or_else(fail)?;
        let qualified = selected.1["name"].as_str().ok_or_else(fail)?;
        let declaration = batch.iter().find(|op| op["op"] == "put_interface"
            && op["name"] == qualified).ok_or_else(fail)?;
        let api = declaration["id"].as_str().ok_or_else(fail)?;
        let binding = batch.iter().find(|op| op["op"] == "bind"
            && op["interface"]["local"] == api).ok_or_else(fail)?;
        let id = binding["implementation"]["local"].as_str().ok_or_else(fail)?;
        let is_entry = id == root;
        if !ids.insert(api) || !ids.insert(id) || is_entry != (name == "main") {
            return Err(fail());
        }
        let implementation = function(id)?;
        let source = implementation["canonical_body"].as_str().ok_or_else(fail)?;
        let text = implementation["signature"].as_str().ok_or_else(fail)?;
        let signature =
            llmlang_spg::parse_function_signature(&owner.manifest, text).map_err(validation)?;
        if *implementation
            != json!({"op":"put_function","id":id,"signature":text,"canonical_body":source,"arch":"x86_64","os":"linux","provided_contract":ast::plain_contract()})
            || *declaration
                != json!({"op":"put_interface","id":api,"name":qualified,"signature":text,"public_contract":ast::plain_contract()})
            || *binding
                != json!({"op":"bind","interface":{"local":api},"implementation":{"local":id},"expected_implementation":null,"arch":"x86_64","os":"linux"})
            || (is_entry && text != scoped_read::ENTRY_SIGNATURE)
            || (!is_entry && !super::lexical::prototype(&signature.typed))
        {
            return Err(fail());
        }
        functions.push((signature, source, text, selected));
    }
    let p = owner.package();
    let paths = llmlang_spg::named_function_text::scoped_callees(functions[0].1).ok_or_else(fail)?;
    let [acquire, read] = paths.map(|name| changes::io_requirement(&p, &name));
    let (acquire, read) = (acquire?, read?);
    let slot = acquire.package_slot.clone();
    if read.package_slot != slot {
        return Err(validation("mixed scoped application providers"));
    }
    let (_, provider) = server.active_unified(&slot)?.ok_or_else(fail)?;
    if !current(provider)?
        || changes::pinned_native_import(&p, &slot)?.version.as_deref()
            != Some(Server::unified_version_hash(provider)?)
    {
        return Err(validation("stale scoped application provider"));
    }
    let transfer = functions[0].0.typed["result"]["result"][1]["struct_impl_hash"]
        .as_str()
        .ok_or_else(fail)?;
    let projection = scoped_read::helper(
        functions[0].1,
        vec![acquire, read],
        llmlang_spg::canonical_ast::ordinary_run_frame::Acquisition::Signatures(
            &p.tables["function_signatures"],
        ),
        transfer,
    )
    .map_err(validation)?;
    let types = scoped_read::types(&projection.1).map_err(validation)?;
    let receiver = &projection.1["body"]["owner"];
    let package = provider.package();
    let selected_function = |requirement: &llmlang_spg::canonical_ast::PackageCall| -> Result<&Value> {
        let selected = publication::select_package_binding(
            provider,
            requirement,
            &requirement.qualified_interface,
            native::LINUX_X86_64,
        )?;
        let function = provider.tables["functions"]
            .get(selected.implementation_hash)
            .ok_or_else(fail)?;
        Ok(function)
    };
    let [acquire, read] = projection.0.package_references.as_slice() else {
        return Err(fail());
    };
    // Carry the validated operand order across the ownership and graph replays.
    let requirements = [(acquire.clone(), "open"), (read.clone(), "reader")];
    let opener = selected_function(acquire)?;
    io::check_read_providers(
        &package,
        &projection.0.package_references,
        [opener, selected_function(read)?],
        &types.outcome,
        &types.error,
        receiver,
    )
    .map_err(validation)?;
    let acquire = &opener["canonical_body"];
    crate::write_all::transfer_layout(&provider.package(), transfer, &types.error)?;
    let record = open::record(acquire).map_err(validation)?;
    let inputs = open::Inputs::from_body(acquire).map_err(validation)?;
    let block = syn::parse_str(functions[0].1).map_err(validation)?;
    io::ReadOptions::from_block(&block)
        .and_then(|opts| opts.check(acquire))
        .map_err(validation)?;
    // Both selected bodies already matched the same public receiver in
    // the pinned provider. Only exact owners require a local declaration.
    // If the caller also retains that declaration, check it as before.
    let exact_owner = receiver.get("structure_name").is_none();
    let mut structures = vec![inputs.options.as_str(), transfer];
    if exact_owner || p.tables["structures"].contains_key(record) {
        structures.push(record);
    }
    for (table, pins) in [
        ("structures", structures),
        (
            "constants",
            vec![
                inputs.access.as_str(),
                inputs.creation.as_str(),
                inputs.error.as_str(),
                types.outcome.as_str(),
            ],
        ),
    ] {
        for id in pins {
            if p.tables[table].get(id).ok_or_else(fail)?
                != provider.tables[table].get(id).ok_or_else(fail)?
            {
                return Err(validation("different retained declaration"));
            }
        }
    }
    let combined = server.combined_package(owner)?;
    server.authorize_call_membership(owner, &combined)?;
    changes::check_identities(&owner.name, &p, &owner.selection)?;
    let site = owner.selection.entry_point.clone().ok_or_else(fail)?;
    let rows = &owner.tables["functions"];
    if rows.len() != 2 || owner.tables["bindings"].len() != 2 {
        return Err(fail());
    }
    let helper = rows.get(&site).ok_or_else(fail)?["canonical_body"]["body"]["scrutinee"]
        ["reference"]["impl_hash"]
        .as_str()
        .ok_or_else(fail)?
        .to_owned();
    for (idx, id, (named, body)) in [
        (0, &helper, projection),
        (
            1,
            &site,
            scoped_read::entry(functions[1].1, &owner.name, &helper, transfer)
                .map_err(validation)?,
        ),
    ] {
        let f =
            SemanticFunction::from_row(id, rows.get(id).ok_or_else(fail)?).map_err(validation)?;
        let (interface, declaration) = functions[idx].3;
        if f.named_text != Some(named)
            || f.canonical_body != body
            || f.provided_contract_hash != ast::plain_contract()
            || (f.arch.as_str(), f.os.as_str()) != native::LINUX_X86_64
            || llmlang_spg::resolve_function_signature(
                &owner.manifest,
                &f.function_signature_hash,
                functions[idx].2,
            )
            .map_err(validation)?
            .typed
                != functions[idx].0.typed
            || declaration["function_signature_hash"] != f.function_signature_hash
            || declaration["public_contract_hash"] != ast::plain_contract()
            || !owner.tables["bindings"].values().any(|b| {
                b["impl_hash"] == *id
                    && b["interface_hash"] == *interface
                    && b["arch"] == "x86_64"
                    && b["os"] == "linux"
            })
        {
            return Err(fail());
        }
    }
    let refusal = super::lexical::refusal(
        &provider.package(),
        &functions[0].0,
        &scoped_read::loan_source(
            SemanticFunction::from_row(&helper, &rows[&helper])
                .map_err(validation)?
                .named_text
                .as_ref()
                .ok_or_else(fail)?,
            llmlang_spg::canonical_ast::ordinary_run_frame::Acquisition::Signatures(
                &p.tables["function_signatures"],
            ),
        )
        .map_err(validation)?,
        ast::plain_contract(),
    )
    .err()
    .ok_or_else(fail)?;
    let report = super::file_frame::with_selection(server, provider, refusal)
        .verification
        .ok_or_else(|| validation("invalid scoped ownership or suffix"))?;
    let interval = &report["interval"];
    if interval["status"] != "PROVIDER_SLICES_ONLY" {
        return Err(validation("incomplete scoped provider replay"));
    }
    let mut refs = BTreeSet::new();
    for (call, role) in &requirements {
        let binding = &report["lexical_check"]["source"]["bindings"][*role];
        if call.required_interface_hash != binding["interface"]
            || call.required_contract_hash != binding["contract"]
            || call.function_signature_hash != binding["signature"]
        {
            return Err(validation("wrong scoped public requirement"));
        }
        if !refs.insert(call.clone()) {
            return Err(validation("duplicate scoped requirement"));
        }
    }
    let root = json!({"owner":owner.name,"target":native::LINUX_X86_64,"entry_point":site,"functions":rows,"bindings":owner.tables["bindings"],
        "typed_site":report["lexical_check"]["query_hash"],"requirements":refs,"interval":interval["query_hash"],"candidate_inputs":owner.publication_inputs()?});
    let graph = publication::target_members(server, owner, native::LINUX_X86_64, false)?;
    let verified_walk = publication::verification_members(
        server,
        owner,
        native::LINUX_X86_64,
        &BTreeSet::from([site.as_str()]),
    )?;
    let wrapper = graph.static_plan()?.scoped_startup(&functions[1].0.typed)?;
    let capability = graph.capability_graph(server, owner, native::LINUX_X86_64, false)?;
    if capability["inventory"]["initialization"] != json!([]) {
        return Err(validation("unverified scoped initializer"));
    }
    let selected = graph.closed_functions()?;
    let mut nodes = BTreeSet::new();
    let mut links = BTreeSet::new();
    for slice in interval["slices"].as_object().ok_or_else(fail)?.values() {
        nodes.extend(serde_json::from_value::<BTreeSet<(String, String)>>(
            slice["members"].clone(),
        )?);
        links.extend(
            serde_json::from_value::<BTreeSet<(String, String, String)>>(slice["links"].clone())?,
        );
    }
    for (call, pin) in requirements {
        let id = interval["slices"][pin]["root"].as_str().ok_or_else(fail)?;
        if !graph.selects_binding(&slot, &call.required_interface_hash, id) {
            return Err(validation("wrong application target pin"));
        }
        links.insert((
            helper.clone(),
            call.qualified_interface.clone(),
            id.to_owned(),
        ));
    }
    let actual: BTreeSet<_> = graph
        .links
        .iter()
        .map(|((from, call), id)| (from.clone(), call.qualified_interface.clone(), id.clone()))
        .collect();
    nodes.insert((owner.name.clone(), helper.clone()));
    nodes.insert((owner.name.clone(), site.clone()));
    // A retained declaration adds a semantic requirement to the caller.
    // A named owner reaches the same binding through the provider's own
    // declaration. Neither form introduces an executable package call.
    let cleanup = &report["lexical_check"]["source"]["bindings"]["cleanup"];
    let (call, to) = publication::cleanup_reference(provider, record, native::LINUX_X86_64)?;
    let helper_walk = publication::verification_members(
        server,
        owner,
        native::LINUX_X86_64,
        &BTreeSet::from([helper.as_str()]),
    )?;
    let indirect = graph
        .requirements
        .iter()
        .filter(|(_, from, call, to)| {
            from.as_ref()
                .and_then(|id| graph.links.get(&(id.clone(), call.clone())))
                != Some(to)
        });
    let requirement = (owner.name.clone(), None, call.clone(), to.clone());
    if !indirect.eq(exact_owner.then_some(&requirement))
        || helper_walk.requirements.contains(&requirement) != exact_owner
    {
        return Err(validation("missing or ambiguous scoped cleanup"));
    }
    if call.package_slot != slot
        || call.qualified_interface != cleanup["name"]
        || call.required_interface_hash != cleanup["interface"]
        || call.required_contract_hash != cleanup["contract"]
        || call.function_signature_hash != cleanup["signature"]
        || to != cleanup["implementation"]
        || [&graph, &verified_walk, &helper_walk].iter().any(|walk| {
            !walk.has_lifecycle() || !walk.selects_binding(&slot, &call.required_interface_hash, &to)
        })
    {
        return Err(validation("wrong scoped cleanup"));
    }
    if verified_walk.closed_functions()? != selected
        || verified_walk.links != graph.links
        || verified_walk.requirements != graph.requirements
        || selected != &nodes
        || links != actual
        || actual.len() != graph.links.len()
        || graph.requirements.len() != actual.len() + usize::from(exact_owner)
    {
        return Err(validation("unreviewed participant in staged entry closure"));
    }
    // Reconstruct the normal unchecked call obligations from the actual
    // caller IR. Never run a generic portable resolver on this target pin.
    let (mut calls, packages) = obligations::from_ir(&p)?;
    if calls.len() != 1
        || calls.get(&site)
            != Some(&BTreeSet::from([obligations::ResolvedCall {
                callee_impl_hash: helper.clone(),
                required_contract_hash: ast::plain_contract().into(),
                binding: None,
            }]))
        || packages.len() != 1
        || packages.get(&helper) != Some(&refs)
        || verified_walk.dependent_bindings != graph.dependent_bindings
        || !server
            .native_catalogs(owner)?
            .interfaces
            .get(&helper)
            .is_some_and(|c| native::slice_len_is_intrinsic(&owner.manifest.language_version, c))
    {
        return Err(validation("inexact scoped caller references"));
    }
    let inputs = provider.publication_inputs()?;
    let context = obligations::dependent_provider_inputs(
        Server::unified_version_hash(provider)?,
        &inputs["imports"],
    )?;
    for reference in &refs {
        let key = (helper.clone(), reference.clone());
        let binding = graph.dependent_bindings.get(&key).ok_or_else(fail)?;
        let api = &binding.interface;
        if api.name != reference.qualified_interface
            || api.interface_hash != reference.required_interface_hash
            || api.required_contract_hash != reference.required_contract_hash
            || api.version_hash != Server::unified_version_hash(provider)?
            || binding.provider_inputs_hash.as_ref() != Some(&context)
            || (binding.target_arch.as_str(), binding.target_os.as_str()) != native::LINUX_X86_64
            || (binding.binding_arch.as_str(), binding.binding_os.as_str()) != native::LINUX_X86_64
        {
            return Err(validation("wrong scoped dependent binding"));
        }
        calls
            .entry(helper.clone())
            .or_default()
            .insert(obligations::ResolvedCall {
                callee_impl_hash: graph.links.get(&key).ok_or_else(fail)?.clone(),
                required_contract_hash: reference.required_contract_hash.clone(),
                binding: Some(binding.clone()),
            });
    }
    let unchecked = obligations::rows(&combined, &calls)?;
    if unchecked.len() != 3 || !owner.tables["verification_runs"].is_empty() {
        return Err(fail());
    }
    let emission = super::lowering::check(
        server,
        owner,
        &combined,
        verified_walk,
        &calls,
        &unchecked,
        &site,
        &helper,
        &report["site"]["signature"],
        &to,
        &wrapper,
    )?;
    // The staged report names the independently checked lexical root.
    // This witness does not add an executable edge to the selected graph.
    let cleanup_witness = (&owner.name, &helper, call, to);
    let mut result = json!({"status":"STAGED_ENTRY_REFUSED","direct_call":[site,helper],"graph":capability["digest"],"root":root,"site":site,"participants":selected,
   "unchecked_obligations":unchecked,"resolved_calls":calls,"cleanup":cleanup_witness,"links":links,"bindings":graph.selected_bindings(),"dependencies":graph.receipt(),
   "environment":interval["environment_hash"],"environment_applied":false,
   "startup":{"static_initializers":0,"hosted_wrapper":wrapper,
      "wrapper_source_digest":hash(&include_str!("../native/hosted_main.rs"))?,"runtime_digest":crate::primitive_contracts::runtime_digest()?,
   "lowering":emission,"emitted_entry_checked":true,"runtime_participants_checked":false},
   "stored":false,"admitted":false});
    result["query_hash"] = json!(hash(&("adr060/staged-application/v4", &result))?);
    Ok(result)
}
