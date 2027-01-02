//! Lower the original-slot access checks of a refused application into a
//! separate, closed Linux executable. Its results never authorize a caller.
use super::*;
use crate::{native_resource::affine::stdio_rust::STATUS_DOMAIN, syscall_contracts};
use llmlang_spg::semantic_identity::SemanticFunction;
use std::collections::BTreeSet;
use syn::{Item, ItemFn};

fn unique<'a>(file: &'a syn::File, symbol: &syn::Ident) -> Result<&'a ItemFn> {
    let mut items = file.items.iter().filter_map(|item| match item {
        Item::Fn(f) if f.sig.ident == *symbol => Some(f),
        _ => None,
    });
    match (items.next(), items.next()) {
        (Some(f), None) => Ok(f),
        _ => Err(validation("missing or ambiguous selected access function")),
    }
}

pub(super) fn lower(server: &Server, owner: &Program, launch: &Value, transfer: &Value) -> Result<Value> {
    let target = native::LINUX_X86_64;
    let bad = || validation("inherited access requires the selected synchronous Linux closure");
    if launch["status"] != "BLOCKED" || launch["target"] != json!(target)
        || launch["transfer_query"] != transfer["providers"]["query_hash"]
    { return Err(bad()) }
    let package = owner.package();
    let name = descriptor_owner()?;
    let slot = pinned_native_import(&package, name)?;
    let operation = DescriptorUse::COMMAND.role().map_err(validation)?;
    let fcntl = llmlang_spg::linux_review::interface(operation).map_err(validation)?;
    let transfers = transfer["providers"]["calls"].as_object().ok_or_else(bad)?;
    if transfers.len() != 2 { return Err(bad()) }
    let direction = |writable: bool| {
        let mut roles = transfers.iter().filter(|(_, call)|
            call["correspondence"]["conditional_transfer"]["requires_writable_buffer"] == writable);
        let (role, _) = roles.next().ok_or_else(bad)?;
        if roles.next().is_some() { return Err(bad()) }
        Ok(role)
    };
    let read = direction(true)?;
    let write_role = direction(false)?;
    let reference = pinned_package_requirement(&package, name, &fcntl)?;
    let mut pins = RequiredPins::default();
    pins.path.push(owner.name.clone());
    let (_, provider) = pins.select(server, owner, &slot)?.ok_or_else(bad)?;
    syscall_contracts::check_descriptor(provider, &reference, operation)?;
    let selected = publication::select_package_binding(provider, &reference, &fcntl, target)?;
    let id = selected.implementation_hash;
    let binding = selected.resolved_dependent_binding(target, &provider.publication_inputs()?)?;
    let row = &provider.tables["functions"][id];
    if binding.interface.interface_hash != reference.required_interface_hash
        || reference.required_contract_hash != open_contract() || binding.interface.required_contract_hash != open_contract()
        || row["provided_contract_hash"] != open_contract()
        || transfer["syscalls_version"] != json!(Server::unified_version_hash(provider)?)
    { return Err(bad()) }
    DescriptorUse::COMMAND.check_signature(&package, &reference.function_signature_hash).map_err(validation)?;

    let mut linked = server.validate(provider)?;
    let output = server.native_output(provider, &mut linked, target)?;
    let calls = output.calls.get(id).ok_or_else(bad)?;
    let raw = calls.iter().next().ok_or_else(bad)?;
    let raw_id = &raw.callee_impl_hash;
    let symbol = native::source_symbol(id);
    if calls.len() != 1 || output.executable || !output.imports.is_empty()
        || output.exports[&fcntl] != symbol.to_string()
        || !output.calls.get(raw_id).is_some_and(BTreeSet::is_empty)
        || [read.as_str(), write_role.as_str()].into_iter().any(|r| transfer["providers"]["calls"][r]["primitive"] != json!(raw))
    { return Err(bad()) }
    let function = SemanticFunction::from_row(id, row).map_err(validation)?;
    let correspondence = dependent_syscall::ordinary_review(&linked, &function, raw)?.ok_or_else(bad)?;
    if !syscall_contracts::has_stdio_fcntl_cases(&correspondence["conditional_descriptor"])? {
        return Err(bad());
    }
    let (obligation, expected) = crate::obligations::compatibility_row(&provider.manifest, id,
        &function.provided_contract_hash, &raw.required_contract_hash, raw)?;
    if provider.tables["verification_obligations"].get(&obligation) != Some(&expected) {
        return Err(bad());
    }

    let file = syn::parse_file(&output.source).map_err(validation)?;
    let wrapper = unique(&file, &symbol)?;
    let projection = crate::scoped_emission::projection(&linked, row, operation, raw_id)?;
    projection.check_item(wrapper)?;
    let checked = projection.checked_result_hash(STATUS_DOMAIN, raw_id, &wrapper.block)?;
    let raw_symbol = native::source_symbol(raw_id);
    let entry = unique(&file, &raw_symbol)?;
    let expected_entry: ItemFn = parse_quote! {
        unsafe fn #raw_symbol(number: Usize,arg0: Usize,arg1: Usize,arg2: Usize,arg3: Usize,
            arg4: Usize,arg5: Usize)->i64 {
            (unsafe{invoke_syscall(number,[arg0,arg1,arg2,arg3,arg4,arg5])}) as i64
        }
    };
    if entry.to_token_stream().to_string() != expected_entry.to_token_stream().to_string() {
        return Err(bad());
    }
    // The wrapper's body was checked above. Do not splice attributes or
    // signatures from the provider into the private startup unit.
    let parameters = projection.parameters()?;
    let body = &wrapper.block;
    let mut checks = Vec::new();
    let mut sites = Vec::new();
    for site in launch["missing_launch_loans"].as_array().ok_or_else(bad)? {
        let fd = u32::try_from(site["descriptor"].as_u64().ok_or_else(bad)?).map_err(validation)?;
        let write = match site["access"].as_str() {
            Some("read") => false,
            Some("write") => true,
            _ => return Err(bad()),
        };
        if fd > 2 || site["role"] != if write { write_role.as_str() } else { read.as_str() } { return Err(bad()) }
        let failure = 64i32 + fd as i32;
        checks.push(quote! {
            if !allows(#fd, #write) { return #failure; }
        });
        sites.push(json!({"site":site,"command":[fd,3,0],"refusal_exit":failure}));
    }
    if checks.is_empty() { return Err(bad()) }
    // Exec installs a private table. No constructors, callbacks, threads,
    // close, dup, flag changes or user code run between _start and exit.
    let guard = quote! {
        #expected_entry
        enum LlmlangError {}
        fn #symbol(#(#parameters),*) -> Result<i64,LlmlangError> #body
        fn allows(fd: u32, write: bool) -> bool {
            let Ok(flags) = #symbol(fd, 3, 0);
            if flags < 0 || flags & 0o10000000 != 0 { return false; }
            match flags & 3 {
                0 => !write,
                1 => write,
                2 => true,
                _ => false,
            }
        }
        fn llmlang_initialize_runtime() {}
        fn llmlang_main() -> ExitStatus {
            #(#checks)*
            0
        }
    };
    let unit = format!("#![no_std]\n#![no_main]\n{}\n{}\n{}",
        include_str!("../native_runtime.rs"), include_str!("../native_start.rs"), guard);
    let mut facts = json!({"status":"PRIVATE_ACCESS_CHECK","application_admitted":false,
        "launch_query":launch["query_hash"],"target":target,"binding":binding,"implementation":id,
        "primitive":raw,"obligation":obligation,"correspondence":correspondence,
        "checked_return":checked,"sites":sites,"scope":"this static exec only",
        "assumptions":["native Linux x86-64 LP64 without interposition",
                       "no external table or mode interference"],
        "unit_hash":hash(&("llmlang-original-slot-unit/v1",&unit))?});
    facts["query_hash"] = json!(hash(&("llmlang-original-slot/v1",&facts))?);
    Ok(json!({"facts":facts,"rust_source":unit}))
}
