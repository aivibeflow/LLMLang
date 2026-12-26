//! Resolve acquisition and transfer together with the exact Linux provider.
use super::{
    native, native_constant, native_record, obligations::ResolvedCall, validation, Package, Result,
};
use llmlang_spg::canonical_ast::{
    file_buffer as io, file_open_active as open, ordinary_run_frame as frame,
};
use serde_json::Value;
use std::collections::BTreeSet;
use syn::{parse_quote, Block};
pub(super) fn covers(row: &Value) -> bool {
    row["canonical_body"]["body"]["kind"] == io::KIND
}

pub(super) fn selected_calls(
    package: &Package,
    row: &Value,
    bindings: &native::CallBindings,
    target: native::Target<'_>,
) -> Result<BTreeSet<ResolvedCall>> {
    let id = row["impl_hash"]
        .as_str()
        .ok_or_else(|| validation("missing File buffer identity"))?;
    let (sig, calls) = io::decode(&row["canonical_body"]).map_err(validation)?;
    if target != native::LINUX_X86_64
        || llmlang_spg::target_scope(row).map_err(validation)? != target
        || row["provided_contract_hash"] != open::EMPTY
        || sig == io::READ
            && !bindings.interfaces.get(id).is_some_and(|c| {
                native::slice_len_is_intrinsic(&package.manifest.language_version, c)
            })
    {
        return Err(validation(
            "incorrect File buffer target or length operation",
        ));
    }
    select_io(package, row, bindings, target, calls)
}

/// Dispatch carries exact direct calls. Recover its I/O selection from
/// those scoped helpers, independently of the proposed dependency.
pub(super) fn catalog(package: &Package, row: &Value) -> Result<frame::Catalog> {
    fn scoped(row: &Value) -> Result<frame::Catalog> {
        let body = &row["canonical_body"]["body"];
        io::decode(&row["canonical_body"]).map_err(validation)?;
        frame::Catalog::for_inputs(
            body["provider_version"].as_str().unwrap_or_default(),
            body["provider_inputs"].as_str().unwrap_or_default(),
        ).map_err(validation)
    }
    if covers(row) {
        return scoped(row);
    }
    let mut selection = None;
    for call in super::stream_dispatch::direct(package, row)? {
        let callee = &package.tables["functions"][&call.callee_impl_hash];
        if covers(callee) {
            let candidate = scoped(callee)?;
            if selection.replace(candidate).is_some_and(|old| old != candidate) {
                return Err(validation("mixed scoped File selections"));
            }
        }
    }
    Ok(selection.unwrap_or(frame::Catalog::FileOpen))
}

pub(super) fn select_io(
    package: &Package,
    row: &Value,
    bindings: &native::CallBindings,
    target: native::Target<'_>,
    calls: impl IntoIterator<Item = llmlang_spg::canonical_ast::PackageCall>,
) -> Result<BTreeSet<ResolvedCall>> {
    let id = row["impl_hash"]
        .as_str()
        .ok_or_else(|| validation("missing File caller"))?;
    if target != native::LINUX_X86_64
        || llmlang_spg::target_scope(row).map_err(validation)? != target
    {
        return Err(validation("incorrect scoped File target"));
    }
    let (version, inputs) = catalog(package, row)?.provider();
    calls
        .into_iter()
        .map(|call| {
            let key = (id.to_owned(), call.clone());
            let pin = bindings
                .package_links
                .get(&key)
                .ok_or_else(|| validation("missing File buffer provider"))?;
            let b = bindings
                .dependent_bindings
                .get(&key)
                .ok_or_else(|| validation("missing File buffer binding"))?;
            let callee = package.tables["functions"]
                .get(pin)
                .ok_or_else(|| validation("missing File buffer callee"))?;
            if Some(pin.as_str()) != io::provider(&call.qualified_interface)
                || b.interface.version_hash != version
                || b.provider_inputs_hash.as_deref() != Some(inputs)
                || b.interface.name != call.qualified_interface
                || b.interface.interface_hash != call.required_interface_hash
                || b.interface.required_contract_hash != call.required_contract_hash
                || callee["function_signature_hash"] != call.function_signature_hash
                || callee["provided_contract_hash"] != call.required_contract_hash
                || (b.target_arch.as_str(), b.target_os.as_str()) != target
            {
                return Err(validation("incorrect File buffer selection"));
            }
            Ok(ResolvedCall {
                callee_impl_hash: pin.clone(),
                required_contract_hash: call.required_contract_hash,
                binding: Some(b.clone()),
            })
        })
        .collect()
}

pub(super) fn lower(
    package: &Package,
    row: &Value,
    bindings: &native::CallBindings,
    target: native::Target<'_>,
) -> Result<(Block, BTreeSet<ResolvedCall>)> {
    let selected = selected_calls(package, row, bindings, target)?;
    let (sig, calls) = io::decode(&row["canonical_body"]).map_err(validation)?;
    let [acquire, transfer] = calls.map(|call| {
        io::provider(&call.qualified_interface)
            .map(native::source_symbol)
            .ok_or_else(|| validation("unknown scoped File provider"))
    });
    let (acquire, transfer) = (acquire?, transfer?);
    let body = if sig == io::WRITE {
        parse_quote!({
            let mut output=match #acquire()?{Ok(file)=>file,Err(_)=>return Ok(2)};
            match #transfer(&mut output,bytes)? {Ok(())=>Ok(0),Err(_)=>Ok(2)}
        })
    } else {
        let options = native_record::symbol(open::OPTIONS);
        let [access, creation, outcome, error] = [
            open::ACCESS,
            open::CREATION,
            frame::READ_OUTCOME,
            frame::IO_ERROR,
        ]
        .map(native_constant::symbol);
        parse_quote!({
            let options=#options{access:#access::ReadOnly,creation:#creation::OpenExisting,truncate:false,append:false};
            let mut input=match #acquire(path,options)? {Ok(file)=>file,Err(_)=>return Ok(0)};
            let mut cursor=0usize;
            loop {
                match #transfer(&mut input,&mut bytes[cursor..])?{
                    Ok(#outcome::Bytes(count))=>{
                        cursor+=count as usize;
                        if cursor==bytes.len(){return Ok(1)}
                    }
                    Ok(#outcome::Eof)=>return Ok(cursor as u64+2),
                    Err(#error::Interrupted)=>continue,
                    _=>return Ok(0)
                }
            }
        })
    };
    Ok((body, selected))
}

/// Separate disposal in a provider's frame from the caller's ownership.
/// On success the open and descriptor operations move a fresh owner into
/// their result. On error there is no live File. write_all never takes
/// ownership. Require the same stored premises as the native link, for
/// every incoming edge, before discharging this provider-local question.
/// Caller cleanup and resource output validation remain independent.
pub(super) fn transferred_or_borrowed(
    server: &super::Server,
    program: &super::Program,
    dependencies: &std::collections::BTreeMap<String, &super::Program>,
    edges: &std::collections::BTreeMap<&str, Vec<&str>>,
    id: &str,
    structure: &str,
    row: &Value,
) -> Result<bool> {
    use llmlang_spg::canonical_ast::{
        dispatch, file_acquisition::FileAcquisition, file_write_all::FileWriteAll,
    };
    if structure != open::FILE || program.tables["functions"].contains_key(id) {
        return Ok(false);
    }
    let mut incoming = false;
    for (&caller, targets) in edges {
        if !targets.contains(&id) {
            continue;
        }
        let Some(user) = program.tables["functions"].get(caller) else {
            return Ok(false);
        };
        let calls = if covers(user) {
            io::decode(&user["canonical_body"])
                .map_err(validation)?
                .1
                .into_iter()
                .collect::<Vec<_>>()
        } else if super::stream_dispatch::covers(user) {
            dispatch::decode(&user["canonical_body"])
                .map_err(validation)?
                .1
                .into_iter()
                .collect()
        } else {
            return Ok(false);
        };
        if !calls
            .iter()
            .any(|call| io::provider(&call.qualified_interface) == Some(id))
        {
            return Ok(false);
        }
        incoming = true;
    }
    if !incoming {
        return Ok(false);
    }
    let mut owners = dependencies
        .values()
        .filter(|owner| owner.tables["functions"].contains_key(id));
    let Some(&owner) = owners.next() else {
        return Ok(false);
    };
    if owners.next().is_some() || owner.name != "stdlib" || owner.tables["functions"][id] != *row {
        return Ok(false);
    }
    let ast = &row["canonical_body"];
    match ast["body"]["kind"].as_str() {
        Some("file_open") => {
            super::file_open_native::derive(server, owner, id, row, true)?;
        }
        Some("file_acquisition") => {
            if FileAcquisition::from_body(ast)
                .map_err(validation)?
                .record_impl_hash
                != structure
            {
                return Ok(false);
            }
            super::native_resource::stdio_shape::replay_acquisition(
                server,
                owner,
                &owner.package(),
                id,
                row,
            )?;
        }
        Some("file_write_all") => {
            if FileWriteAll::from_body(ast).map_err(validation)?.file != structure {
                return Ok(false);
            }
            super::write_all::replay(server, owner, id, row)?;
        }
        _ => return Ok(false),
    }
    Ok(true)
}
