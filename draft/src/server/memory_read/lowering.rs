//! Source-only replay. Never produce a build or accept an environment premise here.
mod assembled;
mod compatibility;
use crate::{
    native, native_constant, native_record,
    obligations::{CallsByCaller, ResolvedCall},
    publication, validation, Package, Program, Result, Server,
};
use llmlang_spg::{canonical_ast::memory_read as ast, named_function_text::scoped_read};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use syn::{parse_quote, Block};

/// A transient pair, constructed only here after the typed root and
/// selected provider walk. It carries no verdict or resolved calls.
pub(crate) struct Plan {
    site: String,
    helper: String,
    inputs: llmlang_spg::canonical_ast::file_open_active::Inputs,
    pub(crate) transfer: String,
    outcome: String,
    pub(crate) layout: llmlang_spg::structure_layout::ExactLayout,
}

pub(crate) fn lower(
    row: &Value,
    bindings: &native::CallBindings,
    target: native::Target<'_>,
) -> Result<(Block, BTreeSet<ResolvedCall>)> {
    let fail = || validation("unselected scoped read lowering");
    let id = row["impl_hash"].as_str().ok_or_else(fail)?;
    let f =
        llmlang_spg::semantic_identity::SemanticFunction::from_row(id, row).map_err(validation)?;
    if target != native::LINUX_X86_64
        || (f.arch.as_str(), f.os.as_str()) != target
        || f.provided_contract_hash != ast::plain_contract()
    {
        return Err(fail());
    }
    let plan = bindings.scoped_read.as_ref().ok_or_else(fail)?;
    if scoped_read::transfer_hash(&f.canonical_body).map_err(validation)? != plan.transfer {
        return Err(fail());
    }
    let mut calls = BTreeSet::new();
    let b = &f.canonical_body["body"];
    let body = if b["kind"] == scoped_read::ENTRY {
        let direct: llmlang_spg::canonical_ast::DirectCall =
            serde_json::from_value(b["scrutinee"]["reference"].clone())?;
        if id != plan.site
            || direct.impl_hash != plan.helper
            || direct.required_contract_hash != ast::plain_contract()
        {
            return Err(fail());
        }
        let helper = native::source_symbol(&direct.impl_hash);
        calls.insert(ResolvedCall {
            callee_impl_hash: direct.impl_hash,
            required_contract_hash: direct.required_contract_hash,
            binding: None,
        });
        let path = scoped_read::entry_path(&f.canonical_body).map_err(validation)?;
        let literal = proc_macro2::Literal::byte_string(&path);
        parse_quote!({match #helper(#literal).unwrap(){Ok(())=>0,Err(_)=>1}})
    } else {
        if id != plan.helper || b["kind"] != scoped_read::HELPER {
            return Err(fail());
        }
        let mut symbol = |v: &Value| -> Result<syn::Ident> {
            let reference: llmlang_spg::canonical_ast::PackageCall =
                serde_json::from_value(v.clone())?;
            let key = (id.to_owned(), reference.clone());
            let pin = bindings.package_links.get(&key).ok_or_else(fail)?;
            let binding = bindings.dependent_bindings.get(&key).ok_or_else(fail)?;
            if !calls.insert(ResolvedCall {
                callee_impl_hash: pin.clone(),
                required_contract_hash: reference.required_contract_hash,
                binding: Some(binding.clone()),
            }) {
                return Err(fail());
            }
            Ok(native::source_symbol(pin))
        };
        let buffer = scoped_read::storage(&f.canonical_body).map_err(validation)?;
        let byte = proc_macro2::Literal::u8_suffixed(buffer.byte);
        let count = proc_macro2::Literal::u64_unsuffixed(buffer.extent);
        let acquire = symbol(&b["acquire"]["reference"])?;
        let read = symbol(&b["while"]["scrutinee"]["reference"])?;
        let options = native_record::symbol(&plan.inputs.options);
        let transfer = native_record::symbol(&plan.transfer);
        let [access, creation, outcome, error] = [
            plan.inputs.access.as_str(),
            plan.inputs.creation.as_str(),
            plan.outcome.as_str(),
            plan.inputs.error.as_str(),
        ]
        .map(native_constant::symbol);
        parse_quote!({
        let options=#options{access:#access::ReadOnly,creation:#creation::OpenExisting,truncate:false,append:false};
        let mut input=match #acquire(path,options)?{Ok(opened)=>opened,Err(cause)=>return Ok(Err(#transfer{cause,transferred:0u64}))};
        let mut storage=[#byte;#count];
        let dst=&mut storage[..];
        let file=&mut input;
        let mut transferred=0u64;
        let length=dst.len() as u64;
        while transferred<length{
        match #read(file,&mut dst[transferred as usize..])?{
        Ok(#outcome::Bytes(count))=>transferred+=count,
        Ok(#outcome::Eof|#outcome::EmptyRequest)=>return Ok(Err(#transfer{cause:#error::UnexpectedEof,transferred})),
        Err(#error::Interrupted)=>continue,
        Err(cause)=>return Ok(Err(#transfer{cause,transferred})),
        }
        }
        Ok(Ok(()))
        })
    };
    Ok((body, calls))
}

pub(super) fn check(
    server: &Server,
    owner: &Program,
    p: &Package,
    walk: publication::ClosureMembers,
    calls: &CallsByCaller,
    staged: &BTreeMap<String, Value>,
    site: &str,
    helper: &str,
    loan: &Value,
    cleanup: &str,
    wrapper: &str,
) -> Result<Value> {
    let target = native::LINUX_X86_64;
    let expected: BTreeSet<_> = walk
        .closed_functions()?
        .iter()
        .map(|(_, id)| id.clone())
        .collect();
    let deps = server.selected_providers(&walk)?;
    let owners = Server::selected_owners(owner, p, &deps)?;
    let mut catalog = server.lowering_catalog(owner, p, target, &deps, walk)?;
    let acquire: llmlang_spg::canonical_ast::PackageCall = serde_json::from_value(
        p.tables["functions"][helper]["canonical_body"]["body"]["acquire"]["reference"].clone(),
    )?;
    let open_id = catalog
        .package_links
        .get(&(helper.into(), acquire.clone()))
        .ok_or_else(|| validation("missing scoped acquisition binding"))?;
    let provider = deps
        .values()
        .find(|p| p.name == acquire.package_slot)
        .ok_or_else(|| validation("missing scoped provider"))?
        .package();
    let types =
        scoped_read::types(&p.tables["functions"][helper]["canonical_body"]).map_err(validation)?;
    let inputs = llmlang_spg::canonical_ast::file_open_active::Inputs::from_body(
        &provider.tables["functions"][open_id]["canonical_body"],
    )
    .map_err(validation)?;
    if inputs.error != types.error {
        return Err(validation("inconsistent scoped error type"));
    }
    catalog.scoped_read = Some(Plan {
        site: site.into(),
        helper: helper.into(),
        inputs,
        transfer: types.transfer.clone(),
        outcome: types.outcome.clone(),
        layout: crate::write_all::transfer_layout(&provider, &types.transfer, &types.error)?,
    });
    catalog
        .file_opens
        .get_mut(open_id)
        .ok_or_else(|| validation("missing scoped open"))?
        .prepare_scoped_path(&p.tables["functions"][site])?;
    let exports = BTreeMap::from([(format!("{}.main", owner.name), site.to_owned())]);
    let plan = &catalog.file_opens[open_id];
    let output = native::lower(
        &owner.name,
        p,
        &exports,
        &catalog,
        &owners,
        target,
        None,
        None,
        #[cfg(test)]
        None,
    )?;
    if output.calls.keys().cloned().collect::<BTreeSet<_>>() != expected
        || !output.executable
        || output.stackful
        || output.local_tasks
        || !output.imports.is_empty()
        || !output.native_slots.is_empty()
        || !output.native_resolutions.is_empty()
        || output.record_cleanups.get(&plan.record).map(String::as_str) != Some(cleanup)
        || output.record_cleanups.len() != 1
    {
        return Err(validation("unexpected native scoped participant"));
    }
    // Package requirements plus the four direct edges carried by
    // typed rows. Retained disposal is an implicit Drop, checked below.
    let mut links: BTreeSet<_> = catalog
        .package_links
        .iter()
        .map(|((from, _), to)| (from.clone(), to.clone()))
        .collect();
    let path_id = &plan.inputs.path.impl_hash;
    let path = provider.tables["functions"]
        .get(path_id)
        .ok_or_else(|| validation("missing scoped path constructor"))?;
    let (path_calls, _) = crate::owned_c_string::checked_row(&provider, path)?;
    links.extend(
        path_calls
            .into_iter()
            .map(|edge| (path_id.clone(), edge.callee_impl_hash)),
    );
    links.insert((open_id.clone(), path_id.clone()));
    links.insert((site.into(), helper.into()));
    let actual: BTreeSet<_> = output
        .calls
        .iter()
        .flat_map(|(from, edges)| {
            edges
                .iter()
                .map(move |edge| (from.clone(), edge.callee_impl_hash.clone()))
        })
        .collect();
    if links != actual
        || links.len() != 17
        || catalog.file_opens.len() != 1
        || output.file_opens.len() != 1
        || !output.file_opens.contains_key(open_id)
    {
        return Err(validation(
            "emitted edges differ from selected application and provider calls",
        ));
    }
    let emitted: CallsByCaller = output
        .calls
        .iter()
        .filter(|(id, _)| calls.contains_key(*id))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    if &emitted != calls {
        return Err(validation("emitted caller references changed"));
    }
    let read: llmlang_spg::canonical_ast::PackageCall = serde_json::from_value(
        p.tables["functions"][helper]["canonical_body"]["body"]["while"]["scrutinee"]["reference"]
            .clone(),
    )?;
    let reader = catalog
        .package_links
        .get(&(helper.into(), read.clone()))
        .ok_or_else(|| validation("missing scoped read binding"))?;
    // The helper takes a path. Its checked loop borrows the acquired
    // record and the destination, and returns the helper's result.
    let signature = p.function_signature(&p.tables["functions"][helper]).map_err(validation)?;
    if !ast::loop_signature(loan)
        || loan["parameters"][0]["type"]["type"]["struct_impl_hash"] != plan.record
        || loan["result"] != signature.typed["result"]
    {
        return Err(validation("scoped read loan differs from the selected acquisition or helper result"));
    }
    let abi = crate::read_exact_return_layout::check(
        &provider,
        loan,
        provider.tables["functions"]
            .get(reader)
            .ok_or_else(|| validation("missing scoped reader"))?,
    )?;
    let proof = compatibility::replay(
        p, &emitted, staged, site, helper, [(&acquire, open_id), (&read, reader)],
    )?;
    let source = assembled::check(
        &output.source,
        &provider,
        scoped_read::storage(&p.tables["functions"][helper]["canonical_body"]).map_err(validation)?,
        &scoped_read::entry_path(&p.tables["functions"][site]["canonical_body"]).map_err(validation)?,
        site,
        helper,
        cleanup,
        &plan.record,
        &plan.field,
        wrapper,
        &output.calls,
        [open_id, reader],
        &plan.inputs,
        &types,
    )?;
    Ok(json!({"abi":abi,"compatibility":proof,"source":source,"path":output.file_opens[open_id]}))
}
