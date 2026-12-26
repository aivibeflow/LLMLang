//! Proposed application edge checks. Never manufacture an implementation
//! identity or a verification result for a rejected source edit.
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

use crate::{changes, hash, native, publication, validation, Server, ServerError};
use llmlang_spg::canonical_ast::{file_open_active as open, memory_read as ast};
use quote::ToTokens;
use serde_json::Value;
use std::collections::BTreeSet;
use syn::{parse_quote, Block};

pub(crate) fn diagnose(
    server: &Server,
    owner: &Program,
    ops: &Value,
    error: ServerError,
) -> ServerError {
    // Diagnostics may only refine an already refused, otherwise unreported edit.
    if error.verification.is_some()
        || !owner.unified
        || ops[0]["id"] != "lexical_read"
        || ops[3]["id"] != "main"
        || ops[6]["op"] != "set_entry_point"
    {
        return error;
    }
    match stage(server, owner, ops) {
        Ok(report) => {
            validation("scoped entry requires ordinary caller storage and checked runtime startup")
                .with_verification(report)
        }
        Err(e) => error.with_verification(json!({"status":"REJECTED","message":e.message})),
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
    let refusal = super::lexical::refusal(
        &provider.package(),
        &functions[0].0,
        functions[0].1,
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
    let root = json!({"owner":owner.name,"target":native::LINUX_X86_64,"selection":"main","entry":main,"signature":functions[1].0.typed,
   "local_call":{"argument":"input","name":"lexical_read","named_body":syn::parse_str::<Block>(functions[0].1).map_err(validation)?.to_token_stream().to_string(),"signature":functions[0].0.typed,"contract":ast::PLAIN,"typed_site":report["lexical_check"]["query_hash"]},
   "requirements":refs,"interval":interval["query_hash"],"candidate_inputs":owner.publication_inputs()?});
    let site = format!("proposed:{}", hash(&("adr060/proposed-entry/v1", &root))?);
    let helper = format!(
        "proposed:{}",
        hash(&(
            "adr060/proposed-helper/v1",
            &root["local_call"],
            &root["requirements"]
        ))?
    );
    let graph = publication::proposed_entry_calls(server, owner, &helper, &refs)?;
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
    if selected != &nodes
        || links != actual
        || actual.len() != graph.links.len()
        || graph.requirements.len() != actual.len()
    {
        return Err(validation("unreviewed participant in staged entry closure"));
    }
    let mut result = json!({"status":"STAGED_ENTRY_REFUSED","prospective_call":[site,helper],"graph":capability["digest"],"root":root,"site":site,"participants":selected,
   "links":links,"bindings":graph.selected_bindings(),"dependencies":graph.receipt(),
   "environment":interval["environment_hash"],"environment_applied":false,
   "startup":{"static_initializers":0,"hosted_wrapper":wrapper,
      "wrapper_source_digest":hash(&include_str!("../native/hosted_main.rs"))?,"runtime_digest":crate::primitive_contracts::runtime_digest()?,
   "emitted_entry_checked":false,"runtime_participants_checked":false},
   "stored":false,"admitted":false});
    result["query_hash"] = json!(hash(&("adr060/staged-application/v1", &result))?);
    Ok(result)
}
