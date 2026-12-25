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
        || row["provided_contract_hash"] != open::EMPTY
    {
        return Err(validation("incorrect scoped File target"));
    }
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
                || b.interface.version_hash != frame::OPEN_STDLIB
                || b.provider_inputs_hash.as_deref() != Some(frame::OPEN_INPUTS)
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
