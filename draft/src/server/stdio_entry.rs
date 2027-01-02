//! Check the hosted stdio entry and resolve its exact structured providers.

mod reserved_echo;

// Field names in historical, hashed receipts. They carry the selected provider
// inputs even if its package slot has another spelling. Never resolve a slot
// from a receipt field name.
pub(crate) const VERSION_FIELD: &str = "stdlib_version";

use super::{
    changes, hash, native,
    native_resource::stdio_shape,
    obligations::{self, ResolvedCall},
    publication,
    unified_resolution::RequiredPins,
    validation, write_all, Package, Program, Result, Server,
};
use llmlang_spg::{
    canonical_ast::{
        file_acquisition::FileAcquisition,
        file_write_all::FileWriteAll,
        stdio_entry::StdioEntry,
    },
    semantic_identity::SemanticFunction,
    unified_imports::{self, ImportType},
};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block, ItemFn, LitByteStr};

/// Allow only immutable stdio declarations reproduced by the exact selected owner.
pub(super) fn retains_declaration(
    server: &Server,
    owner: &Program,
    table: &str,
    id: &str,
    name: &str,
    row: &Value,
) -> Result<bool> {
    use llmlang_spg::canonical_ast::{
        file_transfer::FileTransfer,
        file_open_active as open,
    };

    let Some((slot, _)) = name.rsplit_once('.') else { return Ok(false) };
    if !owner.unified || slot == owner.name {
        return Ok(false);
    }
    let imports =
        unified_imports::from_rows(&owner.tables["imports"], false).map_err(validation)?;
    let Ok(import) = unified_imports::resolve_import(&imports, slot, ImportType::NativePackage)
    else {
        return Ok(false);
    };
    if import.version.is_none() {
        return Ok(false);
    }
    let mut pins = RequiredPins::default();
    pins.path.push(owner.name.clone());
    let Some((_, provider)) = pins.select(server, owner, import)? else { return Ok(false) };
    if provider.name != slot || provider.tables[table].get(id) != Some(row) {
        return Ok(false);
    }
    // Non-owner operands remain confined to the closed operation prototypes.
    for binding in provider.tables["bindings"].values().filter(|b|b["arch"]=="x86_64"&&b["os"]=="linux") {
        let Some(operation)=binding["impl_hash"].as_str().and_then(|pin|provider.tables["functions"].get(pin)) else {continue};
        let body=&operation["canonical_body"];
        let retained=match (table,body["body"]["kind"].as_str()) {
            ("constants",Some("file_acquisition")) => FileAcquisition::from_body(body).map_err(validation)?.error_constant_hash==id,
            ("constants",Some("file_read"|"file_write")) =>{
                let transfer=FileTransfer::from_body(body).map_err(validation)?;
                transfer.error_constant_hash==id || transfer.outcome_constant_hash.as_deref()==Some(id)
            }
            ("constants",Some("file_write_all")) => FileWriteAll::from_body(body).map_err(validation)?.cause==id,
            ("structures",Some("file_write_all")) => FileWriteAll::from_body(body).map_err(validation)?.error==id,
            (_,Some(open::KIND))=>{
                let inputs = open::Inputs::from_body(body).map_err(validation)?;
                if table=="structures"&&id==inputs.options || table=="constants"&&id==inputs.creation{
                    return crate::memory_read::entry::current(provider);
                }
                table=="constants"&&id==inputs.error
            }
            _=>false
        };
        if retained {return Ok(true)}
    }
    match (table,id) {
        ("constants", _) => {
            // Access enums may be staged before the owning declaration.
            let package = provider.package();
            for (pin, row) in &provider.tables["structures"] {
                let declaration = &row["canonical_declaration"];
                if declaration["resource"]["profile"] != "linux_file_descriptor"
                    || !declaration["fields"].as_array().is_some_and(|fields| {
                        fields
                            .iter()
                            .any(|field| field["type"]["constant_hash"] == id)
                    })
                {
                    continue;
                }
                let record = crate::native_resource::linux_descriptor(&package, pin, slot)?;
                let layout = stdio_shape::selected_file_layout(
                    &package,
                    Server::unified_version_hash(provider)?,
                    &record.name,
                    native::LINUX_X86_64,
                )?;
                if layout.declaration_hash() == pin {
                    return Ok(true);
                }
            }
            return Ok(false);
        }
        ("structures", _) if !row["canonical_declaration"]["resource"].is_null() => {}
        _ => return Ok(false),
    }
    let operation = retained_descriptor_operation(
        owner,
        &provider.package(),
        id,
        slot,
        native::LINUX_X86_64,
    )?;
    Ok(publication::retained_cleanup(
        server,
        owner,
        &mut pins,
        None,
        native::LINUX_X86_64,
        id,
        name,
        &operation,
    )?
    .is_some())
}

/// An imported descriptor has one owner even when it is a field of a
/// locally bound record. This part of admission needs only the local rows.
pub(super) fn retained_descriptor_operation(
    owner: &Program,
    package: &Package,
    id: &str,
    slot: &str,
    target: native::Target<'_>,
) -> Result<String> {
    if target != native::LINUX_X86_64 {
        return Err(validation("retained Linux descriptor requires its native ABI"));
    }
    let record = crate::native_resource::linux_descriptor(package, id, slot)?;
    let operation = record
        .cleanup
        .ok_or_else(|| validation("missing resource cleanup"))?;
    let name = record.name.as_str();
    let qualified = format!("{name}.{operation}");
    if owner.tables["structure_bindings"]
        .values()
        .any(|row| row["structure_name"] == name)
        || owner.tables["bindings"].values().any(|row| {
            row["interface_hash"]
                .as_str()
                .and_then(|id| owner.tables["interfaces"].get(id))
                .is_some_and(|api| api["name"] == qualified)
        })
    {
        return Err(validation(
            "retained resource cannot select a local layout or cleanup",
        ));
    }
    Ok(operation)
}

/// Verify that the retained interfaces describe compatible File ownership and borrows.
pub(super) fn check_requirements(package: &Package, entry: &StdioEntry) -> Result<()> {
    for call in [&entry.stdout, &entry.write] {
        changes::exact_package_requirement_admission(package)(call).map_err(validation)?;
        if package.tables["contract_rules"]
            .values()
            .any(|rule| rule["contract_hash"] == call.required_contract_hash)
        {
            return Err(validation(
                "hosted stdio entry requires the rule-free provider contracts",
            ));
        }
    }
    entry.check_output_prototypes(package).map_err(validation)
}

/// Checked hosted caller and its exact package edges.
pub(super) struct Plan {
    pub entry: StdioEntry,
    pub calls: Vec<ResolvedCall>,
    pub evidence: Value,
    item: ItemFn,
    numeric_source: Option<String>,
}

impl Plan {
    /// Derive caller obligations bound to the provider and translation queries.
    pub(super) fn obligations(
        &self,
        package: &Package,
        caller: &str,
        contract: &str,
    ) -> Result<Vec<(String, Value)>> {
        self.calls
            .iter()
            .map(|call| {
                let (_, mut row) = obligations::compatibility_row(
                    &package.manifest,
                    caller,
                    contract,
                    &call.required_contract_hash,
                    call,
                )?;
                row["verification_context_hash"] = json!(hash(&(
                    "llmlang-hosted-stdio-call-context/v1",
                    &row["verification_context_hash"],
                    &self.evidence["query_hash"],
                    &self.evidence["native"]["query_hash"],
                ))?);
                row.as_object_mut()
                    .expect("call obligation object")
                    .remove("obligation_hash");
                let id = hash(&("llmlang-verification-obligation/v1", &row))?;
                row["obligation_hash"] = json!(id);
                Ok((id, row))
            })
            .collect()
    }

    /// Return the verified body through the ordinary hosted Toolchain error channel.
    pub(super) fn body(&self) -> Block {
        let body = &self.item.block;
        if self.entry.numeric.is_some() {
            return *body.clone();
        }
        if self.entry.join.is_some() {
            return parse_quote!({ (|| -> core::result::Result<i32, LlmlangError> #body)().unwrap_or(1) });
        }
        parse_quote!({ (|| -> core::result::Result<i32, LlmlangError> #body)().unwrap() })
    }

    /// Recheck the assembled main item and ordinary runtime wrapper.
    pub(super) fn check_assembled(
        &self,
        source: &syn::File,
        wrapper: &proc_macro2::TokenStream,
    ) -> Result<()> {
        if let Some(profile) = &self.entry.numeric {
            let authored = self.numeric_source.as_deref()
                .ok_or_else(|| validation("missing numeric read types"))?;
            let expected = super::numeric_entry::lower(&self.entry, profile, authored, &self.calls)?;
            return check_hosted_main(
                source,
                wrapper,
                *expected.block,
                false,
            );
        }
        if self.entry.join.is_none() {
            return check_main(source, wrapper, self.body());
        }
        // Reconstruct from the selected calls independently of echo_item.
        // Compare after assembly so dropped error arms, changed ownership,
        // capacity reads or an early stdout acquisition cannot pass.
        let [acquire, write, join] = self.calls.as_slice() else {
            return Err(validation("missing reserved echo call"));
        };
        reserved_echo::check_provider(source, &join.callee_impl_hash)?;
        let expected = syn::parse_str::<Block>(&format!(
            r#"{{
                (|| -> core::result::Result<i32, LlmlangError> {{
                    let mut output = match llmlang_source_{join}(&args, b' ', 1u64)? {{
                        Ok(owner) => owner,
                        Err(_) => return Ok(1),
                    }};
                    if crate::llmlang_allocation_push(&mut output, b'\n').is_err() {{ return Ok(1); }}
                    let mut stream = match llmlang_source_{acquire}()? {{
                        Ok(file) => file,
                        Err(_) => return Ok(1),
                    }};
                    match llmlang_source_{write}(&mut stream, crate::llmlang_allocation_prefix(&output))? {{
                        Ok(()) => Ok(0),
                        Err(_) => Ok(1),
                    }}
                }})().unwrap_or(1)
            }}"#,
            join = join.callee_impl_hash,
            acquire = acquire.callee_impl_hash,
            write = write.callee_impl_hash,
        )).map_err(validation)?;
        check_hosted_main(source, wrapper, expected, true)
    }
}

pub(super) fn check_main(
    source: &syn::File,
    wrapper: &proc_macro2::TokenStream,
    body: Block,
) -> Result<()> {
    check_hosted_main(source, wrapper, body, false)
}

fn check_hosted_main(
    source: &syn::File,
    wrapper: &proc_macro2::TokenStream,
    body: Block,
    argv: bool,
) -> Result<()> {
    let owned_items = source
        .items
        .iter()
        .filter_map(|item| match item {
            syn::Item::Mod(module) => module.content.as_ref().map(|(_, items)| items),
            _ => None,
        })
        .flatten();
    let mut mains = source
        .items
        .iter()
        .chain(owned_items)
        .filter_map(|item| match item {
            syn::Item::Fn(function) if function.sig.ident == "llmlang_main" => Some(function),
            _ => None,
        });

    let expected: [ItemFn; 2] = if argv {
        [
            parse_quote!(fn llmlang_main(args: LaunchArgs) -> ExitStatus #body),
            parse_quote!(pub(crate) fn llmlang_main(args: LaunchArgs) -> ExitStatus #body),
        ]
    } else {
        [
            parse_quote!(fn llmlang_main() -> ExitStatus #body),
            parse_quote!(pub(crate) fn llmlang_main() -> ExitStatus #body),
        ]
    };
    let expected_wrapper: ItemFn = if argv {
        let args: syn::Expr = parse_quote!(std::env::args_os()
            .skip(1)
            .map(std::os::unix::ffi::OsStringExt::into_vec)
            .collect());
        parse_quote!(
            fn main() {
                std::process::exit(llmlang_main(#args));
            }
        )
    } else {
        parse_quote!(
            fn main() {
                std::process::exit(llmlang_main());
            }
        )
    };
    if !mains.next().is_some_and(|main| {
        let actual = main.to_token_stream().to_string();
        expected
            .iter()
            .any(|candidate| actual == candidate.to_token_stream().to_string())
    }) || mains.next().is_some()
        || wrapper.to_string() != expected_wrapper.to_token_stream().to_string()
    {
        return Err(validation(
            "assembled hosted stdio entry differs from the checked output",
        ));
    }
    Ok(())
}

/// Derive exact provider evidence for a named hosted entry.
pub(super) fn derive(
    server: &Server,
    owner: &Program,
    implementation: &str,
    row: &Value,
) -> Result<Plan> {
    let candidate = SemanticFunction::from_row(implementation, row).map_err(validation)?;
    check(server, owner, &candidate)
}

/// Recheck stored edges against the selected owner and emitted caller query.
pub(super) fn replay(
    server: &Server,
    owner: &Program,
    implementation: &str,
    row: &Value,
) -> Result<Plan> {
    let mut plan = derive(server, owner, implementation, row)?;
    let package = owner.package();
    let contract = row["provided_contract_hash"]
        .as_str()
        .ok_or_else(|| validation("missing hosted stdio contract"))?;
    let expected: std::collections::BTreeMap<_, _> = plan
        .obligations(&package, implementation, contract)?
        .into_iter()
        .collect();
    let stored = package.tables["verification_obligations"]
        .iter()
        .filter(|(_, edge)| {
            edge["kind"] == "call_compatibility" && edge["caller_impl_hash"] == implementation
        });
    if !stored.eq(expected.iter()) {
        return Err(validation(
            "hosted stdio entry differs from its exact stored obligations",
        ));
    }
    if plan.entry.join.is_some() {
        // Keep stored source and call proofs immutable. This additional
        // composition is required on each workspace and native replay.
        plan.evidence["reservation"] = reserved_echo::prove(
            server, &plan, implementation, row, &json!(package.manifest),
        )?;
    }
    Ok(plan)
}

/// Replay the candidate against its selected provider publication.
fn check(server: &Server, owner: &Program, candidate: &SemanticFunction) -> Result<Plan> {
    candidate.validate().map_err(validation)?;
    let entry = StdioEntry::from_body(&candidate.canonical_body).map_err(validation)?;
    if (candidate.arch.as_str(), candidate.os.as_str()) != native::LINUX_X86_64 {
        return Err(validation(
            "hosted stdio entry requires exact Linux x86-64 scope",
        ));
    }
    let package = owner.package();
    llmlang_spg::resolve_function_signature(
        &package.manifest,
        &candidate.function_signature_hash,
        entry.prototype(),
    )
    .map_err(validation)?;
    check_requirements(&package, &entry)?;
    changes::check_exact_function_contract(&package, &candidate.provided_contract_hash)?;
    if package.tables["contract_rules"].values().any(|rule| {
        rule["contract_hash"] == candidate.provided_contract_hash
            && rule["kind"] != super::process_contract::KIND
    }) {
        return Err(validation(
            "hosted stdio entry supports only the process cases on its contract",
        ));
    }
    let imports =
        unified_imports::from_rows(&package.tables["imports"], false).map_err(validation)?;
    let import = unified_imports::resolve_import(&imports, &entry.stdout.package_slot, ImportType::NativePackage)
        .map_err(validation)?;
    if import.version.is_none() {
        return Err(validation(
            "hosted stdio entry requires an exact provider version pin",
        ));
    }
    let mut pins = RequiredPins::default();
    pins.path.push(owner.name.clone());
    let (_, provider) = pins
        .select(server, owner, import)?
        .ok_or_else(|| pins.missing.expect("unresolved output provider pin"))?;
    let target = native::LINUX_X86_64;
    let stdout =
        publication::select_package_binding(provider, &entry.stdout, &entry.stdout.qualified_interface, target)?;
    let write =
        publication::select_package_binding(provider, &entry.write, &entry.write.qualified_interface, target)?;
    let [stdout_row, write_row] = [stdout.implementation_hash, write.implementation_hash]
        .map(|id| &provider.tables["functions"][id]);
    if stdout.interface_hash != entry.stdout.required_interface_hash
        || write.interface_hash != entry.write.required_interface_hash
        || stdout_row["provided_contract_hash"] != entry.stdout.required_contract_hash
        || write_row["provided_contract_hash"] != entry.write.required_contract_hash
    {
        return Err(validation(
            "hosted stdio entry requires exact provider interfaces and contracts",
        ));
    }
    let acquisition =
        FileAcquisition::from_body(&stdout_row["canonical_body"]).map_err(validation)?;
    let write_all = FileWriteAll::from_body(&write_row["canonical_body"]).map_err(validation)?;
    if acquisition.standard_descriptor != 1 {
        return Err(validation(
            "hosted stdio entry requires the stdout descriptor",
        ));
    }
    if acquisition.record_impl_hash != write_all.file {
        return Err(validation(
            "hosted stdio entry acquisition and writer use different Files",
        ));
    }
    let selected_package = provider.package();
    let acquired = stdio_shape::replay_acquisition(
        server,
        provider,
        &selected_package,
        stdout.implementation_hash,
        stdout_row,
    )?;
    let written = write_all::replay(server, provider, write.implementation_hash, write_row)?;
    let inputs = provider.publication_inputs()?;
    let [acquire_id, write_id] = [stdout.implementation_hash, write.implementation_hash];
    let mut calls = vec![
        ResolvedCall {
            callee_impl_hash: acquire_id.into(),
            required_contract_hash: entry.stdout.required_contract_hash.clone(),
            binding: Some(stdout.resolved_dependent_binding(target, &inputs)?),
        },
        ResolvedCall {
            callee_impl_hash: write_id.into(),
            required_contract_hash: entry.write.required_contract_hash.clone(),
            binding: Some(write.resolved_dependent_binding(target, &inputs)?),
        },
    ];
    let mut evidence = json!({
        "status": "CHECKED_CONDITIONAL", "target": target,
        (crate::receipt_fields::PROVIDER): inputs, "file": acquisition.record_impl_hash, "bytes": entry.bytes,
        "stdout": {"binding": &calls[0].binding,
            "implementation": stdout.implementation_hash, "ownership_query_hash": acquired.ownership_query_hash,
            "cleanup": acquired.cleanup, "catalog_digest": acquired.descriptor_catalog},
        "write_all": {"binding": &calls[1].binding,
            "implementation": write.implementation_hash, "source_query_hash": written.evidence["query_hash"],
            "native_query_hash": written.native["query_hash"],
            "catalog_digest": written.evidence["writer_premise"]["catalog_digest"]},
    });
    let mut numeric_source = None;
    let item = if let Some(profile) = &entry.numeric {
        if candidate.canonical_body["body"]["process_contract"] != candidate.provided_contract_hash
        {
            return Err(validation(
                "numeric entry requires the complete process contract",
            ));
        }
        let source = candidate.named_text.as_ref()
            .ok_or_else(|| validation("missing numeric source"))?;
        profile.check_contract(&package).map_err(validation)?;
        let results = profile.read_result(&package.tables["function_signatures"], &source.text)
            .map_err(validation)?;
        if acquisition.error_constant_hash != results[1] || write_all.cause != results[1] {
            return Err(validation("numeric input and output use different error types"));
        }
        super::numeric_entry::link(
            server,
            owner,
            provider,
            &entry,
            profile,
            &results,
            numeric_source.insert(source.text.clone()),
            &mut calls,
            &mut evidence,
        )?
    } else if let Some(join) = &entry.join {
        changes::exact_package_requirement_admission(&package)(join).map_err(validation)?;
        let selected = publication::select_package_binding(provider, join, &join.qualified_interface, target)?;
        let id = selected.implementation_hash;
        let row = &provider.tables["functions"][id];
        let op = super::byte_output::Operation::Join;
        if selected.interface_hash != join.required_interface_hash
            || row["provided_contract_hash"] != join.required_contract_hash
        {
            return Err(validation(
                "echo requires exact reserved join interface and contract",
            ));
        }
        super::byte_output::check(&selected_package, row, op)?;
        super::byte_output::intrinsics(&selected_package, &Server::native_catalog(provider)?, op)?;
        let catalog = Server::native_catalog(owner)?;
        if !["allocation::prefix", "allocation::push"]
            .iter()
            .all(|name| {
                native::collection_operation_is_intrinsic(
                    name,
                    &owner.manifest.language_version,
                    &catalog,
                )
            })
        {
            return Err(validation(
                "echo requires intrinsic push and initialized prefix",
            ));
        }
        calls.push(ResolvedCall {
            callee_impl_hash: id.into(),
            required_contract_hash: join.required_contract_hash.clone(),
            binding: Some(selected.resolved_dependent_binding(target, &inputs)?),
        });
        evidence["join"] = json!({"implementation":id,"binding":calls[2].binding,"spare":1,
            "rule":op.predicate(),"conditions_hash":hash(&super::byte_output::conditions(op))?});
        echo_item(acquire_id, write_id, id)?
    } else {
        native_comparison(&entry, acquire_id, write_id)?
    };
    evidence["query_hash"] = json!(hash(&(
        "llmlang-hosted-stdio-source/v1",
        &owner.manifest.language_version,
        &owner.manifest.language_component_registry_digest,
        candidate,
        &evidence
    ))?);
    let mut native = json!({"status": "CHECKED_RUST_COMPARISON", "source_query_hash": evidence["query_hash"],
        "stdout": acquire_id, "write_all": write_id, "rust_source": item.to_token_stream().to_string()});
    native["query_hash"] = json!(hash(&("llmlang-hosted-stdio-rust/v1", target, &native))?);
    evidence["native"] = native;
    Ok(Plan {
        entry,
        calls,
        evidence,
        numeric_source,
        item,
    })
}

/// Borrow the launch data for one preflight and fill. Both error channels leave
/// before stdout acquisition. Only the initialized prefix crosses write_all.
fn echo_item(stdout: &str, write: &str, join: &str) -> Result<ItemFn> {
    for pin in [stdout, write, join] {
        llmlang_spg::check_hash(pin).map_err(validation)?;
    }
    let acquire = native::source_symbol(stdout);
    let write = native::source_symbol(write);
    let join = native::source_symbol(join);
    Ok(parse_quote! {
        pub(crate) fn checked_echo(args: LaunchArgs) -> core::result::Result<i32, LlmlangError> {
            let mut output = match #join(&args, b' ', 1u64)? {
                Ok(owner) => owner,
                Err(_) => return Ok(1),
            };
            if crate::llmlang_allocation_push(&mut output, b'\n').is_err() { return Ok(1); }
            let mut stream = match #acquire()? {
                Ok(file) => file,
                Err(_) => return Ok(1),
            };
            match #write(&mut stream, crate::llmlang_allocation_prefix(&output))? {
                Ok(()) => Ok(0),
                Err(_) => Ok(1),
            }
        }
    })
}

/// Emit the checked hosted caller with an owned File and a scoped write borrow.
fn native_comparison(entry: &StdioEntry, stdout: &str, write: &str) -> Result<ItemFn> {
    let acquire = native::source_symbol(stdout);
    let write_symbol = native::source_symbol(write);
    let bytes = LitByteStr::new(&entry.bytes, proc_macro2::Span::call_site());
    let item = parse_quote! {
        pub(crate) fn checked_stdio_entry() -> core::result::Result<i32, LlmlangError> {
            let mut output = match #acquire()? {
                Ok(file) => file,
                Err(_) => return Ok(1),
            };
            match #write_symbol(&mut output, &#bytes[..])? {
                Ok(()) => Ok(0),
                Err(_) => Ok(1),
            }
        }
    };
    check_item(entry, stdout, write, &item)?;
    Ok(item)
}

/// Check the emitted calls, error channels, branches and exact literal against the entry.
pub(crate) fn check_item(
    entry: &StdioEntry,
    stdout: &str,
    write: &str,
    item: &ItemFn,
) -> Result<()> {
    let bytes = LitByteStr::new(&entry.bytes, proc_macro2::Span::call_site()).to_token_stream();
    let expected: ItemFn = syn::parse_str(&format!(
        r#"
        pub(crate) fn checked_stdio_entry() -> core::result::Result<i32, LlmlangError> {{
            let mut output = match llmlang_source_{stdout}()? {{
                Ok(file) => file,
                Err(_) => return Ok(1),
            }};
            match llmlang_source_{write}(&mut output, &{bytes}[..])? {{
                Ok(()) => Ok(0),
                Err(_) => Ok(1),
            }}
        }}
    "#
    ))
    .map_err(validation)?;
    if item.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(
            "emitted hosted stdio entry differs from its checked Rust translation",
        ));
    }
    Ok(())
}
