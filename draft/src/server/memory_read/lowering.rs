//! Source-only replay. Never produce a build or accept an environment premise here.
mod assembled;
mod compatibility;
use crate::{
    native, native_constant, native_record,
    obligations::{CallsByCaller, ResolvedCall},
    publication, validation, Package, Program, Result, Server,
};
use llmlang_spg::{
    canonical_ast::{file_open_active as open, memory_read as ast, ordinary_run_frame as frame},
    named_function_text::scoped_read,
};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use syn::{parse_quote, Block};

/// A transient pair, constructed only here after the typed root and
/// selected provider walk. It carries no verdict or resolved calls.
pub(crate) struct Plan {
    site: String,
    helper: String,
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
        || f.provided_contract_hash != ast::PLAIN
    {
        return Err(fail());
    }
    let plan = bindings.scoped_read.as_ref().ok_or_else(fail)?;
    let mut calls = BTreeSet::new();
    let b = &f.canonical_body["body"];
    let body = if b["kind"] == scoped_read::ENTRY {
        let direct: llmlang_spg::canonical_ast::DirectCall =
            serde_json::from_value(b["scrutinee"]["reference"].clone())?;
        if id != plan.site
            || direct.impl_hash != plan.helper
            || direct.required_contract_hash != ast::PLAIN
        {
            return Err(fail());
        }
        let helper = native::source_symbol(&direct.impl_hash);
        calls.insert(ResolvedCall {
            callee_impl_hash: direct.impl_hash,
            required_contract_hash: direct.required_contract_hash,
            binding: None,
        });
        parse_quote!({match #helper(b"input").unwrap(){Ok(())=>0,Err(_)=>1}})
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
        let acquire = symbol(&b["acquire"]["reference"])?;
        let read = symbol(&b["while"]["scrutinee"]["reference"])?;
        let options = native_record::symbol(open::OPTIONS);
        let transfer = native_record::symbol(ast::TRANSFER);
        let [access, creation, outcome, error] = [
            open::ACCESS,
            open::CREATION,
            frame::READ_OUTCOME,
            open::ERROR,
        ]
        .map(native_constant::symbol);
        parse_quote!({
        let options=#options{access:#access::ReadOnly,creation:#creation::OpenExisting,truncate:false,append:false};
        let mut input=match #acquire(path,options)?{Ok(opened)=>opened,Err(cause)=>return Ok(Err(#transfer{cause,transferred:0u64}))};
        let mut storage=[0u8;6];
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
    let provider = deps
        .values()
        .find(|p| p.name == "stdlib")
        .ok_or_else(|| validation("missing scoped provider"))?
        .package();
    catalog.scoped_read = Some(Plan {
        site: site.into(),
        helper: helper.into(),
        layout: crate::write_all::transfer_layout(&provider, ast::TRANSFER, open::ERROR)?,
    });
    catalog
        .file_opens
        .get_mut(llmlang_spg::canonical_ast::file_buffer::OPEN_PIN)
        .ok_or_else(|| validation("missing scoped open"))?
        .prepare_scoped_path(&p.tables["functions"][site])?;
    let exports = BTreeMap::from([(format!("{}.main", owner.name), site.to_owned())]);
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
        || output.record_cleanups.get(open::FILE).map(String::as_str) != Some(cleanup)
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
    let acquire = catalog
        .file_opens
        .keys()
        .next()
        .ok_or_else(|| validation("missing lowered open"))?;
    let path = provider.tables["functions"]
        .get(open::PATH)
        .ok_or_else(|| validation("missing scoped path constructor"))?;
    let (path_calls, _) = crate::owned_c_string::checked_row(&provider, path)?;
    links.extend(
        path_calls
            .into_iter()
            .map(|edge| (open::PATH.to_owned(), edge.callee_impl_hash)),
    );
    links.insert((acquire.clone(), open::PATH.into()));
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
        || !output.file_opens.contains_key(acquire)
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
    let abi = crate::read_exact_return_layout::check(
        &provider,
        &p.function_signature(&p.tables["functions"][helper])
            .map_err(validation)?
            .typed,
        &provider.tables["functions"][llmlang_spg::canonical_ast::file_buffer::provider(
            "stdlib.io.read",
        )
        .ok_or_else(|| validation("missing read"))?],
    )?;
    let proof = compatibility::replay(p, &emitted, staged, site, helper)?;
    let source = assembled::check(
        &output.source,
        site,
        helper,
        cleanup,
        wrapper,
        &output.calls,
    )?;
    Ok(json!({"abi":abi,"compatibility":proof,"source":source,"path":output.file_opens[acquire]}))
}
