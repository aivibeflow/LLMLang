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
        || row["provided_contract_hash"] != open::open_contract()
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

/// Replay the direct helpers' requirements before selecting the Linux
/// I/O profile from the caller's own import.
pub(super) fn catalog(package: &Package, row: &Value, slot: &str) -> Result<frame::Catalog> {
    if covers(row) {
        io::decode(&row["canonical_body"]).map_err(validation)?;
    } else {
        for call in super::stream_dispatch::direct(package, row)? {
            let callee = &package.tables["functions"][&call.callee_impl_hash];
            if covers(callee) {
                io::decode(&callee["canonical_body"]).map_err(validation)?;
            }
        }
    }
    frame::Catalog::selected(&package.tables["imports"], slot).map_err(validation)
}

/// Repeat the same type and literal checks at link, ownership replay
/// and dependency upgrade. The open signature alone does not name the two
/// field types used when constructing its options.
pub(super) fn check_provider(
    package: &Package,
    row: &Value,
    call: &llmlang_spg::canonical_ast::PackageCall,
    provider: &Value,
) -> Result<()> {
    use llmlang_spg::canonical_ast::dispatch;
    if super::stream_dispatch::covers(row) {
        return dispatch::check_provider(package, row, call, provider).map_err(validation);
    }
    io::check_buffer_provider(package, &row["canonical_body"], call, provider)
        .map_err(validation)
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
    let calls: Vec<_> = calls.into_iter().collect();
    let Some(first) = calls.first() else {
        return Ok(BTreeSet::new());
    };
    let mut selection = catalog(package, row, &first.package_slot)?;
    if calls
        .iter()
        .any(|call| call.package_slot != first.package_slot)
    {
        return Err(validation("mixed scoped I/O providers"));
    }
    let mut owner = None;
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
            selection
                .require(&b.interface.version_hash, b.provider_inputs_hash.as_deref())
                .map_err(validation)?;
            check_provider(package, row, &call, callee)?;
            // Dispatch lowers the acquisition and the transfer as one File
            // loan. Neither a shared slot nor a shared error enum establishes
            // that their nominal receiver declarations agree.
            let signature = package.function_signature(callee).map_err(validation)?;
            let record = signature.typed["result"]["result"][0]["struct_impl_hash"]
                .as_str()
                .or_else(|| {
                    llmlang_spg::structure::receiver_type(&signature.typed["parameters"][0]["type"])
                        .map(|(record, _)| record)
                })
                .ok_or_else(|| validation("missing scoped File type"))?;
            if owner
                .as_deref()
                .is_some_and(|selected: &str| selected != record)
            {
                return Err(validation(
                    "acquisition and transfer disagree on the scoped File type",
                ));
            }
            owner.get_or_insert_with(|| record.to_owned());
            if callee["impl_hash"] != pin.as_str()
                || b.interface.name != call.qualified_interface
                || b.interface.interface_hash != call.required_interface_hash
                || b.interface.required_contract_hash != call.required_contract_hash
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
        selected
            .iter()
            .find(|edge| {
                edge.binding.as_ref().is_some_and(|binding| {
                    binding.interface.interface_hash == call.required_interface_hash
                })
            })
            .map(|edge| native::source_symbol(&edge.callee_impl_hash))
            .ok_or_else(|| validation("missing selected File buffer call"))
    });
    let (acquire, transfer) = (acquire?, transfer?);
    let mut body: Block = if sig == io::WRITE {
        parse_quote!({
            let mut output=match #acquire()?{Ok(file)=>file,Err(_)=>return Ok(2)};
            match #transfer(&mut output,bytes)? {Ok(())=>Ok(0),Err(_)=>Ok(2)}
        })
    } else {
        let opts = io::ReadOptions::from_action(&row["canonical_body"]["body"]["action"])
            .map_err(validation)?;
        let body = &row["canonical_body"]["body"];
        let options = native_record::symbol(&opts.options);
        let [access, creation, outcome, error] = [
            opts.access.as_str(),
            opts.creation.as_str(),
            body["action"]["outcome"]
                .as_str()
                .ok_or_else(|| validation("missing read outcome"))?,
            body["error"]
                .as_str()
                .ok_or_else(|| validation("missing read error"))?,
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
    // The native item declares the source parameter names. Bind them
    // simultaneously before introducing any of the lowering's locals.
    let signature = package.function_signature(row).map_err(validation)?;
    if io::prototype(&signature.typed) != Some(sig) {
        return Err(validation(
            "File buffer signature does not match its transfer",
        ));
    }
    let names = signature.typed["parameters"]
        .as_array()
        .ok_or_else(|| validation("missing File buffer arguments"))?;
    let parameter = |p: &Value| {
        syn::parse_str::<syn::Ident>(p["name"].as_str().unwrap_or_default()).map_err(validation)
    };
    match names.as_slice() {
        [src] if src["name"] != "bytes" => {
            let src = parameter(src)?;
            body.stmts.insert(0, parse_quote!(let bytes = #src;));
        }
        [path, dst] if path["name"] != "path" || dst["name"] != "bytes" => {
            let (path, dst) = (parameter(path)?, parameter(dst)?);
            body.stmts
                .insert(0, parse_quote!(let (path, bytes) = (#path, #dst);));
        }
        _ => {}
    }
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
    if program.tables["functions"].contains_key(id) {
        return Ok(false);
    }
    let mut owners = dependencies
        .values()
        .filter(|owner| owner.tables["functions"].contains_key(id));
    let Some(&owner) = owners.next() else {
        return Ok(false);
    };
    if owners.next().is_some() || owner.tables["functions"][id] != *row {
        return Ok(false);
    }
    let mut selection =
        frame::Catalog::selected(&program.tables["imports"], &owner.name).map_err(validation)?;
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
        let mut matched = false;
        for call in calls {
            if call.package_slot != owner.name {
                continue;
            }
            let selected = super::publication::select_package_binding(
                owner,
                &call,
                &call.qualified_interface,
                native::LINUX_X86_64,
            )?;
            if selected.implementation_hash != id {
                continue;
            }
            let binding = selected
                .resolved_dependent_binding(native::LINUX_X86_64, &owner.publication_inputs()?)?;
            selection
                .require(
                    &binding.interface.version_hash,
                    binding.provider_inputs_hash.as_deref(),
                )
                .map_err(validation)?;
            if binding.interface.interface_hash != call.required_interface_hash
                || binding.interface.required_contract_hash != call.required_contract_hash
                || row["provided_contract_hash"] != call.required_contract_hash
            {
                return Ok(false);
            }
            check_provider(&owner.package(), user, &call, row)?;
            matched = true;
        }
        if !matched {
            return Ok(false);
        }
        incoming = true;
    }
    if !incoming {
        return Ok(false);
    }
    let ast = &row["canonical_body"];
    match ast["body"]["kind"].as_str() {
        Some("file_open") => {
            if super::file_open_native::derive(server, owner, id, row, true)?.record != structure {
                return Ok(false);
            }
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
