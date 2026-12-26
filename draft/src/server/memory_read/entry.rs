//! Check ordinary unpublished rows before the edited workspace can escape.
use crate::{Program, Result};
use serde_json::json;

pub(crate) fn current(provider: &Program) -> Result<bool> {
    Ok(provider.unified
        && provider.name == "stdlib"
        && provider.publication_inputs()?
            == json!({
  "version_hash":"7bbedcb422bac0b005a549133916fd2369bf7778b1efdeec80e34120adf05314",
  "imports":{"builtin:native_package":"6938aa721b85c7d28a5e7a09fea7a98f5081b1408ee8bae421b02128010878dc",
  "syscalls:native_package":"e827c23eea2c12aad0b060fb77ce0e52331ef04db0886ba8633af48b8f4dfe7d"}}))
}

use crate::{changes, hash, native, obligations, publication, validation, Server, ServerError};
use llmlang_spg::canonical_ast::{file_open_active as open, memory_read as ast};
use quote::ToTokens;
use serde_json::Value;
use std::collections::BTreeSet;
use syn::{parse_quote, Block};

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
        || batch[6]
            != json!({"op":"set_entry_point","implementation":{"local":"main"},"expected_implementation":null})
        || owner.tables["imports"].len() != 1
        || !owner.tables["exports"].is_empty()
        || !owner.tables["static_variables"].is_empty()
        || !owner.tables["structure_bindings"].is_empty()
    {
        return Err(fail());
    }
    let mut functions = Vec::new();
    for (idx, id, api) in [
        (0, "lexical_read", "lexical_read_api"),
        (3, "main", "entry"),
    ] {
        let source = batch[idx]["canonical_body"].as_str().ok_or_else(fail)?;
        let text = batch[idx]["signature"].as_str().ok_or_else(fail)?;
        let signature =
            llmlang_spg::parse_function_signature(&owner.manifest, text).map_err(validation)?;
        if batch[idx]
            != json!({"op":"put_function","id":id,"signature":text,"canonical_body":source,"arch":"x86_64","os":"linux","provided_contract":ast::PLAIN})
            || batch[idx + 1]
                != json!({"op":"put_interface","id":api,"name":format!("{}.{id}",owner.name),"signature":text,"public_contract":ast::PLAIN})
            || batch[idx + 2]
                != json!({"op":"bind","interface":{"local":api},"implementation":{"local":id},"expected_implementation":null,"arch":"x86_64","os":"linux"})
            || (idx == 0 && !super::lexical::prototype(&signature.typed))
            || (idx == 3 && text != "() -> ExitStatus")
        {
            return Err(fail());
        }
        functions.push((signature, source));
    }
    let package = syn::parse_str::<syn::Ident>(&owner.name).map_err(|_| fail())?;
    let expected: Block =
        parse_quote!({ match #package::lexical_read(b"input") { Ok(()) => 0, Err(_) => 1, } });
    let main = syn::parse_str::<Block>(functions[1].1)
        .map_err(|_| fail())?
        .to_token_stream()
        .to_string();
    if main != expected.to_token_stream().to_string() {
        return Err(validation("unexpected call or effect in scoped main"));
    }
    let p = owner.package();
    let (_, provider) = server.active_unified("stdlib")?.ok_or_else(fail)?;
    if !current(provider)?
        || changes::pinned_native_import(&p, "stdlib")?
            .version
            .as_deref()
            != Some(Server::unified_version_hash(provider)?)
    {
        return Err(validation("stale scoped application provider"));
    }
    for (table, pins) in [
        ("structures", vec![open::FILE, open::OPTIONS, ast::TRANSFER]),
        (
            "constants",
            vec![
                open::ACCESS,
                open::CREATION,
                open::ERROR,
                llmlang_spg::canonical_ast::ordinary_run_frame::READ_OUTCOME,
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
    for (idx, id, name, (named, body)) in [
        (
            0,
            &helper,
            "lexical_read",
            scoped_read::helper(
                functions[0].1,
                ["stdlib.io.open", "stdlib.io.read"]
                    .map(|n| changes::pinned_package_requirement(&p, "stdlib", n))
                    .into_iter()
                    .collect::<Result<Vec<_>>>()?,
            )
            .map_err(validation)?,
        ),
        (
            1,
            &site,
            "main",
            scoped_read::entry(functions[1].1, &owner.name, &helper).map_err(validation)?,
        ),
    ] {
        let f =
            SemanticFunction::from_row(id, rows.get(id).ok_or_else(fail)?).map_err(validation)?;
        if f.named_text != Some(named)
            || f.canonical_body != body
            || f.provided_contract_hash != ast::PLAIN
            || (f.arch.as_str(), f.os.as_str()) != native::LINUX_X86_64
            || llmlang_spg::resolve_function_signature(
                &owner.manifest,
                &f.function_signature_hash,
                batch[idx * 3]["signature"].as_str().ok_or_else(fail)?,
            )
            .map_err(validation)?
            .typed
                != functions[idx].0.typed
            || !owner.tables["bindings"].values().any(|b| {
                b["impl_hash"] == *id
                    && b["arch"] == "x86_64"
                    && b["os"] == "linux"
                    && b["interface_hash"]
                        .as_str()
                        .and_then(|h| owner.tables["interfaces"].get(h))
                        .is_some_and(|a| {
                            a["name"] == format!("{}.{name}", owner.name)
                                && a["function_signature_hash"] == f.function_signature_hash
                                && a["public_contract_hash"] == ast::PLAIN
                        })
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
        )
        .map_err(validation)?,
        ast::PLAIN,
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
    for (name, role) in [("stdlib.io.open", "open"), ("stdlib.io.read", "reader")] {
        let call = changes::pinned_package_requirement(&p, "stdlib", name)?;
        let binding = &report["lexical_check"]["source"]["bindings"][role];
        if call.required_interface_hash != binding["interface"]
            || call.required_contract_hash != binding["contract"]
            || call.function_signature_hash != binding["signature"]
        {
            return Err(validation("wrong scoped public requirement"));
        }
        refs.insert(call);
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
    for call in &refs {
        let pin = if call.qualified_interface == "stdlib.io.open" {
            "open"
        } else {
            "reader"
        };
        let id = interval["slices"][pin]["root"].as_str().ok_or_else(fail)?;
        if !graph.selects_binding("stdlib", &call.required_interface_hash, id) {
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
    // The retained nominal cleanup is a semantic requirement. It is
    // deliberately absent from the explicit package-call links.
    let cleanup = &report["lexical_check"]["source"]["bindings"]["cleanup"];
    // Semantic requirements have no executable caller. Require the same
    // exact cleanup in the helper's own closure, independent of walk order.
    let helper_walk = publication::verification_members(
        server,
        owner,
        native::LINUX_X86_64,
        &BTreeSet::from([helper.as_str()]),
    )?;
    let indirect: Vec<_> = graph
        .requirements
        .iter()
        .filter(|(_, from, call, to)| {
            from.as_ref().and_then(|id| graph.links.get(&(id.clone(), call.clone()))) != Some(to)
        })
        .collect();
    let [(package, from, call, to)] = indirect.as_slice() else {
        return Err(validation("missing or ambiguous scoped cleanup"));
    };
    if package != &owner.name
        || from.is_some()
        || !helper_walk.requirements.contains(indirect[0])
        || call.package_slot != "stdlib"
        || call.qualified_interface != "stdlib.File.dispose"
        || call.required_interface_hash != cleanup["interface"]
        || call.required_contract_hash != cleanup["contract"]
        || call.function_signature_hash != cleanup["signature"]
        || *to != cleanup["implementation"]
        || !graph.selects_binding("stdlib", &call.required_interface_hash, to)
    {
        return Err(validation("wrong scoped cleanup"));
    }
    if verified_walk.closed_functions()? != selected
        || verified_walk.links != graph.links
        || verified_walk.requirements != graph.requirements
        || selected != &nodes
        || links != actual
        || actual.len() != graph.links.len()
        || graph.requirements.len() != actual.len() + 1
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
                required_contract_hash: ast::PLAIN.into(),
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
        to,
        &wrapper,
    )?;
    // The staged report names the independently checked lexical root.
    // This witness does not add an executable edge to the selected graph.
    let cleanup_witness = (package, &helper, call, to);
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
