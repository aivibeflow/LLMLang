//! Check the hosted stdio entry and resolve its exact structured providers.

mod reserved_echo;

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
        file_write_all::{self, FileWriteAll},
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
    use llmlang_spg::canonical_ast::{file_open_active as open, ordinary_run_frame as frame};
    let open_operand = matches!((table, name, id),
        ("structures", "stdlib.OpenOptions", open::OPTIONS)
        | ("constants", "stdlib.FileCreation", open::CREATION));
    if !owner.unified
        || !open_operand && !matches!(
            (table, name),
            ("structures", "stdlib.File" | "stdlib.TransferError")
                | (
                    "constants",
                    "stdlib.FileAccess" | "stdlib.IoError" | "stdlib.ReadOutcome"
                )
        )
    {
        return Ok(false);
    }
    let imports =
        unified_imports::from_rows(&owner.tables["imports"], false).map_err(validation)?;
    let Ok(import) = unified_imports::resolve_import(&imports, "stdlib", ImportType::NativePackage)
    else {
        return Ok(false);
    };
    if import.version.is_none() {
        return Ok(false);
    }
    let mut pins = RequiredPins::default();
    pins.path.push(owner.name.clone());
    let selected = pins.select(server, owner, import)?;
    let Some((_, provider)) = selected else { return Ok(false) };
    if open_operand && import.version.as_deref() != Some(frame::OPEN_STDLIB)
        && !crate::memory_read::entry::current(provider)? {
        return Ok(false);
    }
    Ok(provider.tables[table].get(id) == Some(row))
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
    let acquired = package
        .function_signature(&package.tables["interfaces"][&entry.stdout.required_interface_hash])
        .map_err(validation)?
        .typed;
    let written = package
        .function_signature(&package.tables["interfaces"][&entry.write.required_interface_hash])
        .map_err(validation)?
        .typed;
    let (file, _) = file_write_all::prototype(&written)
        .ok_or_else(|| validation("hosted stdio entry requires the exact File writer prototype"))?;
    let Some([ok, error]) = acquired["result"]["result"].as_array().map(Vec::as_slice) else {
        return Err(validation(
            "hosted stdio entry requires its owned File result",
        ));
    };
    if acquired["safety"] != "safe"
        || acquired.get("callable_kind").is_some()
        || acquired.get("type_parameters").is_some()
        || !acquired["parameters"].as_array().is_some_and(Vec::is_empty)
        || ok != &json!({"struct_impl_hash": file})
        || !error
            .as_object()
            .is_some_and(|kind| kind.len() == 1 && kind["constant_hash"].is_string())
    {
        return Err(validation(
            "hosted stdout must acquire the exact File and a nominal error",
        ));
    }
    Ok(())
}

/// Checked hosted caller and its exact package edges.
pub(super) struct Plan {
    pub entry: StdioEntry,
    pub calls: Vec<ResolvedCall>,
    pub evidence: Value,
    item: ItemFn,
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
            let expected = super::numeric_entry::lower(&self.entry, profile, &self.calls)?;
            return check_hosted_main(
                source,
                wrapper,
                *expected.block,
                profile.helper == "balance_ops",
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

/// Replay the candidate against its selected stdlib publication.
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
    let import = unified_imports::resolve_import(&imports, "stdlib", ImportType::NativePackage)
        .map_err(validation)?;
    if import.version.is_none() {
        return Err(validation(
            "hosted stdio entry requires an exact stdlib version pin",
        ));
    }
    let mut pins = RequiredPins::default();
    pins.path.push(owner.name.clone());
    let (_, provider) = pins
        .select(server, owner, import)?
        .ok_or_else(|| pins.missing.expect("unresolved stdlib pin"))?;
    let target = native::LINUX_X86_64;
    let stdout =
        publication::select_package_binding(provider, &entry.stdout, "stdlib.io.stdout", target)?;
    let write =
        publication::select_package_binding(provider, &entry.write, "stdlib.io.write_all", target)?;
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
        "stdlib": inputs, "file": acquisition.record_impl_hash, "bytes": entry.bytes,
        "stdout": {"binding": &calls[0].binding,
            "implementation": stdout.implementation_hash, "ownership_query_hash": acquired.ownership_query_hash,
            "cleanup": acquired.cleanup, "catalog_digest": acquired.descriptor_catalog},
        "write_all": {"binding": &calls[1].binding,
            "implementation": write.implementation_hash, "source_query_hash": written.evidence["query_hash"],
            "native_query_hash": written.native["query_hash"],
            "catalog_digest": written.evidence["writer_premise"]["catalog_digest"]},
    });
    let item = if let Some(profile) = &entry.numeric {
        if candidate.canonical_body["body"]["process_contract"] != candidate.provided_contract_hash
        {
            return Err(validation(
                "numeric entry requires the complete process contract",
            ));
        }
        super::numeric_entry::link(
            server,
            owner,
            provider,
            &entry,
            profile,
            &mut calls,
            &mut evidence,
        )?
    } else if let Some(join) = &entry.join {
        changes::exact_package_requirement_admission(&package)(join).map_err(validation)?;
        let selected = publication::select_package_binding(provider, join, "stdlib.join", target)?;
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
