//! Replay exact stdlib provider plans for the four active bootstrap stdio forwarding candidates.
use super::{
    changes, hash, native, native_record, native_resource::stdio_shape, obligations, publication,
    read_prefix, validation, write_all, Package, Program, Result, Server,
};
use llmlang_spg::{
    canonical_ast::{
        bootstrap_stdio_forward::{Forward, Operation, EMPTY, IO_ERROR, READ_OUTCOME},
        file_acquisition::FileAcquisition,
        file_transfer::{FileTransfer, Mode},
        file_write_all::FileWriteAll,
    },
    named_function_text::NamedFunctionText,
    semantic_identity::SemanticFunction,
    unified_imports::{Import, ImportType},
    FunctionSignature,
};
use quote::{format_ident, ToTokens};
use serde_json::{json, Value};
use syn::{parse_quote, Expr, ItemFn, Stmt};

pub(super) const OWNER: &str = "bootstrap_scalar_stdio";
pub(super) const CALL_SITE: &str = "/canonical_body/body/call";

pub(super) fn operation(source: &str) -> Option<Operation> {
    let block: syn::Block = syn::parse_str(source).ok()?;
    let (call, explicit) = match block.stmts.as_slice() {
        [Stmt::Expr(Expr::Call(call), None)] => (call, false),
        [Stmt::Expr(Expr::Return(tail), Some(_))] => {
            let Expr::Call(call) = tail.expr.as_deref()? else {
                return None;
            };
            (call, true)
        }
        _ => return None,
    };
    let Expr::Path(path) = call.func.as_ref() else {
        return None;
    };
    let interface = path
        .path
        .segments
        .iter()
        .map(|segment| segment.ident.to_string())
        .collect::<Vec<_>>()
        .join(".");
    let operation = Operation::from_interface(&interface)?;
    (!explicit || operation.public_interface().is_some()).then_some(operation)
}

/// Prepare an ordinary acquisition body. Native and caller-proof checks run on the candidate graph.
pub(super) fn acquisition_source(
    package: &Package,
    signature: &FunctionSignature,
    source: &str,
    provided: &str,
    target: native::Target<'_>,
    operation: Operation,
) -> Result<(NamedFunctionText, Value)> {
    if target != native::LINUX_X86_64 || provided != EMPTY {
        return Err(validation(
            "ordinary bootstrap acquisition requires the Linux target and rule-free contract",
        ));
    }
    changes::check_exact_function_contract(package, provided)?;
    let call = changes::pinned_package_requirement(package, "stdlib", operation.interface())?;
    NamedFunctionText::from_bootstrap_acquisition(source, signature, call).map_err(validation)
}

/// Prepare the exact mutable borrowed read tail for linked caller proof replay.
pub(super) fn borrowed_source(
    package: &Package,
    signature: &FunctionSignature,
    source: &str,
    provided: &str,
    target: native::Target<'_>,
    operation: Operation,
) -> Result<(NamedFunctionText, Value)> {
    if target != native::LINUX_X86_64 || provided != EMPTY {
        return Err(validation(
            "ordinary bootstrap borrowed forwarding requires the Linux target and rule-free contract",
        ));
    }
    changes::check_exact_function_contract(package, provided)?;
    let call = changes::pinned_package_requirement(package, "stdlib", operation.interface())?;
    NamedFunctionText::from_bootstrap_borrowed(source, signature, call).map_err(validation)
}

fn selected_import(caller: &Program) -> Result<Import> {
    let imports = llmlang_spg::unified_imports::from_rows(&caller.tables["imports"], false)
        .map_err(validation)?;
    llmlang_spg::unified_imports::resolve_import(&imports, "stdlib", ImportType::NativePackage)
        .cloned()
        .map_err(validation)
}

/// Checked source, exact selected edge and ordinary typed native item for one forward.
pub(super) struct Plan {
    implementation: String,
    provided: String,
    pub(super) call: obligations::ResolvedCall,
    ownership: Option<crate::native_resource::affine::stdio_forward::StdioReturn>,
    write_tail: Option<crate::bootstrap_write_tail::Proof>,
    provider_call: obligations::ResolvedCall,
    provider_item: ItemFn,
    item: ItemFn,
    evidence: Value,
}

impl Plan {
    /// Derive a candidate's obligation before that caller has a compatibility row.
    pub(super) fn derive(
        server: &Server,
        caller: &Program,
        implementation: &str,
        row: &Value,
    ) -> Result<Self> {
        if caller.tables["functions"].get(implementation) != Some(row) {
            return Err(validation(
                "bootstrap stdio forward is absent from its owning graph",
            ));
        }
        let candidate = SemanticFunction::from_row(implementation, row).map_err(validation)?;
        Self::from_candidate(server, caller, candidate, &selected_import(caller)?)
    }

    /// Replay the exact owning row only after its one compatibility obligation exists.
    pub(super) fn replay_staged(
        server: &Server,
        caller: &Program,
        implementation: &str,
        row: &Value,
    ) -> Result<Self> {
        let plan = Self::derive(server, caller, implementation, row)?;
        plan.check_obligations(&caller.manifest, &caller.tables["verification_obligations"])?;
        if let Some(operation) =
            llmlang_spg::canonical_ast::bootstrap_stdio_forward::ordinary(&row["canonical_body"])
        {
            let name = operation
                .public_interface()
                .ok_or_else(|| validation("missing bootstrap stdio interface"))?;
            let version = Server::unified_version_hash(caller)?;
            let mut bindings = caller.tables["bindings"]
                .values()
                .filter(|binding| binding["impl_hash"] == implementation);
            if !bindings.next().is_some_and(|binding| {
                binding["version_hash"] == version
                    && binding["arch"] == "x86_64"
                    && binding["os"] == "linux"
                    && binding["interface_hash"]
                        .as_str()
                        .and_then(|id| caller.tables["interfaces"].get(id))
                        .is_some_and(|interface| {
                            interface["name"] == name
                                && interface["function_signature_hash"]
                                    == row["function_signature_hash"]
                                && interface["public_contract_hash"] == EMPTY
                        })
            }) || bindings.next().is_some()
            {
                return Err(validation(
                    "ordinary bootstrap stdio requires its one exact Linux public binding",
                ));
            }
        }
        Ok(plan)
    }

    fn check_obligations(
        &self,
        manifest: &llmlang_spg::Manifest,
        rows: &llmlang_spg::Rows,
    ) -> Result<()> {
        let (id, expected) = self.obligation(manifest)?;
        let mut matches = rows.iter().filter(|(_, row)| {
            row["kind"] == "call_compatibility" && row["caller_impl_hash"] == self.implementation
        });
        if matches.next() != Some((&id, &expected)) || matches.next().is_some() {
            return Err(validation(
                "bootstrap stdio forward differs from its exact stored caller obligation",
            ));
        }
        Ok(())
    }

    pub(super) fn obligation(&self, manifest: &llmlang_spg::Manifest) -> Result<(String, Value)> {
        let (_, mut row) = obligations::compatibility_row(
            manifest,
            &self.implementation,
            &self.provided,
            &self.call.required_contract_hash,
            &self.call,
        )?;
        row["verification_context_hash"] = json!(hash(&(
            "llmlang-bootstrap-stdio-forward-obligation/v1",
            CALL_SITE,
            &row["verification_context_hash"],
            &self.evidence["query_hash"],
        ))?);
        row.as_object_mut()
            .expect("compatibility object")
            .remove("obligation_hash");
        let id = hash(&("llmlang-verification-obligation/v1", &row))?;
        row["obligation_hash"] = json!(id);
        Ok((id, row))
    }

    /// The ordinary typed tail is emitted from the selected active provider's exact ABI.
    pub(super) fn item(&self) -> &ItemFn {
        &self.item
    }

    pub(super) fn acquisition_proof(
        &self,
    ) -> Result<&crate::native_resource::affine::stdio_forward::StdioReturn> {
        self.ownership.as_ref().ok_or_else(|| {
            validation("missing exact ordinary bootstrap acquisition ownership evidence")
        })
    }

    pub(super) fn read_proof(&self) -> Result<&Value> {
        self.evidence
            .get("read_tail")
            .ok_or_else(|| validation("missing exact ordinary bootstrap read-tail evidence"))
    }

    pub(super) fn check_read_provider(
        &self,
        selected: &read_prefix::NativeFileTransfer,
    ) -> Result<()> {
        let evidence = self.read_proof()?;
        if evidence["provider_source_query_hash"] != selected.evidence["query_hash"]
            || evidence["provider_native_query_hash"] != selected.native["query_hash"]
            || selected.call != self.provider_call
            || evidence["primitive_edge"] != serde_json::to_value(&selected.primitive)?
        {
            return Err(validation(
                "bootstrap read differs from the selected native reader replay",
            ));
        }
        Ok(())
    }

    pub(super) fn write_proof(&self) -> Result<&crate::bootstrap_write_tail::Proof> {
        self.write_tail
            .as_ref()
            .ok_or_else(|| validation("missing exact ordinary bootstrap write-tail evidence"))
    }

    pub(super) fn check_write_provider(&self, selected: &write_all::Plan) -> Result<()> {
        let proof = self.write_proof()?;
        if proof.evidence["provider_source_query_hash"] != selected.evidence["query_hash"]
            || proof.evidence["provider_native_query_hash"] != selected.native["query_hash"]
            || selected.call != self.provider_call
        {
            return Err(validation(
                "bootstrap write_all differs from the selected native write loop replay",
            ));
        }
        Ok(())
    }

    /// Check both assembled items and their exact immediate linked edges.
    pub(super) fn check_assembled(
        &self,
        file: &syn::File,
        calls: &obligations::CallsByCaller,
        public: bool,
    ) -> Result<Value> {
        let caller = find_native_item(file, &self.item.sig.ident)?;
        let provider = find_native_item(file, &native::source_symbol(&self.call.callee_impl_hash))?;
        let exact_edge = |caller: &str, expected: &obligations::ResolvedCall| {
            calls
                .get(caller)
                .is_some_and(|edges| edges.len() == 1 && edges.contains(expected))
        };
        if !exact_edge(&self.implementation, &self.call)
            || !exact_edge(&self.call.callee_impl_hash, &self.provider_call)
            || matches!(&caller.vis, syn::Visibility::Public(_)) != public
            || !same_item(caller, &self.item)
            || !same_item(provider, &self.provider_item)
        {
            return Err(validation(
                "assembled bootstrap stdio forward changed its tail, nested ABI or exact edges",
            ));
        }
        let mut query = json!({"status":"CHECKED_ASSEMBLED_TAIL", "source_query_hash":self.evidence["query_hash"],
            "call_site":CALL_SITE, "caller_item":caller.to_token_stream().to_string(),
            "provider_item":provider.to_token_stream().to_string(), "caller_edge":self.call,
            "provider_edge":self.provider_call});
        query["query_hash"] = json!(hash(&(
            "llmlang-bootstrap-stdio-forward-assembled/v1",
            &query
        ))?);
        Ok(query)
    }

    fn from_candidate(
        server: &Server,
        caller: &Program,
        candidate: SemanticFunction,
        import: &Import,
    ) -> Result<Self> {
        let target = native::LINUX_X86_64;
        candidate.validate().map_err(validation)?;
        let ordinary = llmlang_spg::canonical_ast::bootstrap_stdio_forward::ordinary(
            &candidate.canonical_body,
        );
        let forward = Forward::from_body(&candidate.canonical_body).map_err(validation)?;
        if caller.name != OWNER
            || !caller.unified
            || import.version.is_none()
            || candidate.named_text.is_none()
            || (candidate.arch.as_str(), candidate.os.as_str()) != target
            || candidate.provided_contract_hash != EMPTY
            || candidate.function_signature_hash != forward.call.function_signature_hash
        {
            return Err(validation(
                "bootstrap stdio forward does not match its caller or pinned stdlib import",
            ));
        }
        let caller_package = caller.package();
        changes::check_exact_function_contract(&caller_package, &candidate.provided_contract_hash)?;
        changes::exact_package_requirement_admission(&caller_package)(&forward.call)
            .map_err(validation)?;
        let mut pins = super::unified_resolution::RequiredPins::default();
        pins.path.push(caller.name.clone());
        let (_, provider) = pins.select(server, caller, import)?.ok_or_else(|| {
            pins.missing
                .unwrap_or_else(|| validation("missing selected stdlib publication"))
        })?;
        let binding = publication::select_package_binding(
            provider,
            &forward.call,
            forward.operation.interface(),
            target,
        )?;
        if binding.interface_hash != forward.call.required_interface_hash {
            return Err(validation(
                "bootstrap stdio forward requires the selected stdlib interface revision",
            ));
        }
        let implementation = binding.implementation_hash;
        let row = &provider.tables["functions"][implementation];
        if row["function_signature_hash"] != forward.call.function_signature_hash
            || row["provided_contract_hash"] != forward.call.required_contract_hash
            || llmlang_spg::target_scope(row).map_err(validation)? != target
        {
            return Err(validation(
                "bootstrap stdio provider differs from its exact prototype, contract or target",
            ));
        }
        check_retained_nominals(caller, provider, &forward)?;
        let provider_package = provider.package();
        let body = &row["canonical_body"];
        let mut ownership = None;
        let mut read_tail = None;
        let mut write_tail = None;
        let (proof, provider_item, provider_call) = match forward.operation {
            Operation::Stdin | Operation::Stdout => {
                let acquisition = FileAcquisition::from_body(body).map_err(validation)?;
                let descriptor = forward
                    .operation
                    .acquisition_descriptor()
                    .ok_or_else(|| validation("missing exact bootstrap acquisition descriptor"))?;
                if acquisition.standard_descriptor != descriptor
                    || acquisition.record_impl_hash != forward.file
                {
                    return Err(validation(
                        "bootstrap stdio forward selected a different File acquisition",
                    ));
                }
                let acquired = stdio_shape::replay_acquisition(
                    server,
                    provider,
                    &provider_package,
                    implementation,
                    row,
                )?;
                if let Some(operation) = ordinary {
                    let item = compare_native(
                        &forward,
                        &candidate.impl_hash,
                        implementation,
                        &acquired.item,
                    )?;
                    ownership = Some(crate::native_resource::affine::stdio_forward::check(
                        &item,
                        operation,
                        implementation,
                        &forward.file,
                        &acquired,
                    )?);
                }
                (
                    json!({"owned_file_query_hash":acquired.ownership_query_hash, "fcntl_return_hash":acquired.checked_return_hash,
                "cleanup":acquired.cleanup, "cleanup_evidence":acquired.cleanup_evidence,
                "catalog_digest":acquired.descriptor_catalog, "descriptor":descriptor}),
                    acquired.item,
                    acquired.call,
                )
            }
            Operation::Read => {
                let read = FileTransfer::from_body(body).map_err(validation)?;
                if read.mode() != Mode::Read || read.record_impl_hash != forward.file {
                    return Err(validation(
                        "bootstrap stdio forward selected a different File reader",
                    ));
                }
                let plan = read_prefix::replay_staged(server, provider, implementation, row)?;
                if ordinary == Some(Operation::Read) {
                    let item =
                        compare_native(&forward, &candidate.impl_hash, implementation, &plan.item)?;
                    read_tail = Some(crate::bootstrap_read_tail::check(
                        &forward,
                        implementation,
                        &item,
                        &plan,
                    )?);
                }
                (
                    json!({"source":plan.evidence, "native":plan.native}),
                    plan.item,
                    plan.call,
                )
            }
            Operation::WriteAll => {
                let writer = FileWriteAll::from_body(body).map_err(validation)?;
                if writer.file != forward.file
                    || Some(&writer.error) != forward.transfer_error.as_ref()
                {
                    return Err(validation(
                        "bootstrap stdio forward selected a different File writer",
                    ));
                }
                let plan = write_all::replay(server, provider, implementation, row)?;
                if ordinary == Some(Operation::WriteAll) {
                    let item =
                        compare_native(&forward, &candidate.impl_hash, implementation, &plan.item)?;
                    write_tail = Some(crate::bootstrap_write_tail::check(
                        server,
                        provider,
                        &forward,
                        implementation,
                        &item,
                        &plan,
                    )?);
                }
                (
                    json!({"source":plan.evidence, "native":plan.native}),
                    plan.item,
                    plan.call,
                )
            }
        };
        let inputs = provider.publication_inputs()?;
        let call = obligations::ResolvedCall {
            callee_impl_hash: implementation.into(),
            required_contract_hash: forward.call.required_contract_hash.clone(),
            binding: Some(binding.resolved_dependent_binding(target, &inputs)?),
        };
        let item = compare_native(
            &forward,
            &candidate.impl_hash,
            implementation,
            &provider_item,
        )?;
        let provider_rust_hash = hash(&(
            "llmlang-bootstrap-stdio-provider-rust/v1",
            provider_item.to_token_stream().to_string(),
        ))?;
        let mut query = json!({"status":"CHECKED_PROVIDER_AND_RUST_COMPARISON", "owner":OWNER,
        "target":target, "stdlib":inputs, "candidate":candidate, "call_site": CALL_SITE, "call":call,
        "provider_edge":provider_call, "provider_proof":proof, "provider_rust_hash":provider_rust_hash,
        "comparison_rust":item.to_token_stream().to_string()});
        if let Some(proof) = &ownership {
            let role = if forward.operation == Operation::Stdin {
                "stdin_return"
            } else {
                "stdout_return"
            };
            query[role] = proof.evidence.clone();
        }
        if let Some(proof) = read_tail {
            query["read_tail"] = proof;
        }
        if let Some(proof) = &write_tail {
            query["write_tail"] = proof.evidence.clone();
        }
        query["query_hash"] = json!(hash(&(
            "llmlang-bootstrap-stdio-forward-comparison/v1",
            &query
        ))?);
        Ok(Self {
            implementation: candidate.impl_hash,
            provided: candidate.provided_contract_hash,
            call,
            ownership,
            write_tail,
            provider_call,
            provider_item,
            item,
            evidence: query,
        })
    }
}

fn check_retained_nominals(caller: &Program, provider: &Program, forward: &Forward) -> Result<()> {
    if caller.tables["structure_bindings"].values().any(|row| {
        matches!(
            row["structure_name"].as_str(),
            Some("stdlib.File" | "stdlib.TransferError")
        )
    }) || caller.tables["bindings"].values().any(|row| {
        row["interface_hash"]
            .as_str()
            .and_then(|id| caller.tables["interfaces"].get(id))
            .and_then(|row| row["name"].as_str())
            .is_some_and(|name| name.starts_with("stdlib."))
    }) {
        return Err(validation(
            "bootstrap stdio forward cannot select a local stdlib binding",
        ));
    }
    for pin in std::iter::once(&forward.file).chain(forward.transfer_error.iter()) {
        if !provider.tables["structures"]
            .get(pin)
            .is_some_and(|row| caller.tables["structures"].get(pin) == Some(row))
        {
            return Err(validation(
                "bootstrap stdio forward retained a different nominal declaration",
            ));
        }
    }
    let file = native_record::declaration(&provider.package(), &forward.file)?;
    let Some(access) = file.fields.iter().find_map(|field| match &field.kind {
        llmlang_spg::structure::MemberType::Constant { constant_hash }
            if field.name == "access" =>
        {
            Some(constant_hash)
        }
        _ => None,
    }) else {
        return Err(validation(
            "bootstrap stdio forward has no exact FileAccess declaration",
        ));
    };
    if !provider.tables["constants"]
        .get(access)
        .is_some_and(|row| row["name"] == "stdlib.FileAccess")
    {
        return Err(validation(
            "bootstrap stdio forward has a different provider FileAccess declaration",
        ));
    }
    let constants = [
        Some(access.as_str()),
        Some(IO_ERROR),
        (forward.operation == Operation::Read).then_some(READ_OUTCOME),
    ];
    for pin in constants.into_iter().flatten() {
        if !provider.tables["constants"]
            .get(pin)
            .is_some_and(|row| caller.tables["constants"].get(pin) == Some(row))
        {
            return Err(validation(
                "bootstrap stdio forward retained a different nominal outcome",
            ));
        }
    }
    Ok(())
}

fn find_native_item<'a>(file: &'a syn::File, symbol: &syn::Ident) -> Result<&'a ItemFn> {
    let owned = file
        .items
        .iter()
        .filter_map(|item| match item {
            syn::Item::Mod(module) => module.content.as_ref().map(|(_, items)| items),
            _ => None,
        })
        .flatten();
    let mut items = file
        .items
        .iter()
        .chain(owned)
        .filter_map(|item| match item {
            syn::Item::Fn(function) if &function.sig.ident == symbol => Some(function),
            _ => None,
        });
    match (items.next(), items.next()) {
        (Some(item), None) => Ok(item),
        _ => Err(validation(format!(
            "missing or duplicated assembled stdio item {symbol}"
        ))),
    }
}

fn same_item(actual: &ItemFn, expected: &ItemFn) -> bool {
    let mut actual = actual.clone();
    actual.sig.ident = expected.sig.ident.clone();
    actual.vis = expected.vis.clone();
    actual.to_token_stream().to_string() == expected.to_token_stream().to_string()
}

fn compare_native(
    forward: &Forward,
    implementation: &str,
    provider: &str,
    provider_item: &ItemFn,
) -> Result<ItemFn> {
    let symbol = native::source_symbol(implementation);
    let callee = native::source_symbol(provider);
    let file = native_record::symbol(&forward.file);
    let io_error = format_ident!("Constant_{IO_ERROR}");
    let read_outcome = format_ident!("Constant_{READ_OUTCOME}");
    let mut item: ItemFn = match forward.operation {
        Operation::Stdin | Operation::Stdout => parse_quote! {
            fn #symbol() -> core::result::Result<core::result::Result<#file, #io_error>, LlmlangError> { #callee() }
        },
        Operation::Read => parse_quote! {
            fn #symbol(file: &mut #file, dst: &mut [u8]) -> core::result::Result<core::result::Result<#read_outcome, #io_error>, LlmlangError> { #callee(file, dst) }
        },
        Operation::WriteAll => {
            let error = native_record::symbol(
                forward
                    .transfer_error
                    .as_deref()
                    .ok_or_else(|| validation("missing emitted bootstrap TransferError"))?,
            );
            parse_quote! {
                fn #symbol(file: &mut #file, src: &[u8]) -> core::result::Result<core::result::Result<(), #error>, LlmlangError> { #callee(file, src) }
            }
        }
    };
    item.sig.ident = provider_item.sig.ident.clone();
    if item.sig.to_token_stream().to_string() != provider_item.sig.to_token_stream().to_string() {
        return Err(validation(
            "active bootstrap stdio forward changed the selected provider's nested native ABI",
        ));
    }
    item.sig.ident = symbol;
    Ok(item)
}

#[test]
fn active_stdio_tail_checks_exact_edges_nested_result_and_contextual_row() -> Result<()> {
    use quote::quote;
    use std::collections::{BTreeMap, BTreeSet};

    let implementation = "12".repeat(32);
    let provider = "23".repeat(32);
    let provided = EMPTY.to_owned();
    let required = "e32822e53a58d3fae394ba8e70159de7ad5dd5e7cc205fb912f73776a0a5c907".to_owned();
    let forward = Forward {
        operation: Operation::Read,
        file: "34".repeat(32),
        transfer_error: None,
        call: llmlang_spg::canonical_ast::PackageCall {
            package_slot: "stdlib".into(),
            qualified_interface: Operation::Read.interface().into(),
            required_contract_hash: required.clone(),
            required_interface_hash: "45".repeat(32),
            function_signature_hash: "56".repeat(32),
        },
    };
    let record = native_record::symbol(&forward.file);
    let outcome = format_ident!("Constant_{READ_OUTCOME}");
    let error = format_ident!("Constant_{IO_ERROR}");
    let provider_symbol = native::source_symbol(&provider);
    // A typed placeholder exercises the assembled checker without pretending to replay a provider proof.
    let provider_item: ItemFn = parse_quote! {
        pub(crate) fn #provider_symbol(file: &mut #record, dst: &mut [u8])
            -> core::result::Result<core::result::Result<#outcome, #error>, LlmlangError> { unreachable!() }
    };
    let item = compare_native(&forward, &implementation, &provider, &provider_item)?;
    let call = obligations::ResolvedCall {
        callee_impl_hash: provider.clone(),
        required_contract_hash: required.clone(),
        binding: Some(obligations::ResolvedBinding {
            target_arch: "x86_64".into(),
            target_os: "linux".into(),
            binding_arch: "x86_64".into(),
            binding_os: "linux".into(),
            interface: native::InterfacePin {
                name: Operation::Read.interface().into(),
                version_hash: "67".repeat(32),
                interface_hash: "45".repeat(32),
                required_contract_hash: required,
            },
            provider_inputs_hash: Some("78".repeat(32)),
        }),
    };
    let provider_call = obligations::ResolvedCall {
        callee_impl_hash: "89".repeat(32),
        required_contract_hash: provided.clone(),
        binding: None,
    };
    let plan = Plan {
        implementation: implementation.clone(),
        provided,
        ownership: None,
        write_tail: None,
        call: call.clone(),
        provider_call: provider_call.clone(),
        provider_item: provider_item.clone(),
        item,
        evidence: json!({"query_hash": "9a".repeat(32)}),
    };
    let mut caller = plan.item().clone();
    caller.vis = parse_quote!(pub);
    let file =
        syn::parse2(quote!(#caller mod provider_scope { #provider_item })).map_err(validation)?;
    let edges = BTreeMap::from([
        (implementation.clone(), BTreeSet::from([call.clone()])),
        (provider, BTreeSet::from([provider_call])),
    ]);
    assert_eq!(
        plan.check_assembled(&file, &edges, true)?["status"],
        "CHECKED_ASSEMBLED_TAIL"
    );
    assert!(plan.check_assembled(&file, &edges, false).is_err());
    let mut wrong = edges.clone();
    let mut changed = call;
    changed.binding.as_mut().unwrap().provider_inputs_hash = Some("a0".repeat(32));
    wrong.insert(implementation, BTreeSet::from([changed]));
    assert!(plan.check_assembled(&file, &wrong, true).is_err());
    caller.block = Box::new(parse_quote!({ Ok(#provider_symbol(file, dst)?) }));
    let file = syn::parse2(quote!(#caller #provider_item)).map_err(validation)?;
    assert!(plan.check_assembled(&file, &edges, true).is_err());
    let manifest = llmlang_spg::Manifest {
        language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: BTreeMap::new(),
    };
    let (id, row) = plan.obligation(&manifest)?;
    let mut obligations = BTreeMap::from([(id.clone(), row.clone())]);
    plan.check_obligations(&manifest, &obligations)?;
    obligations.insert("ba".repeat(32), row);
    assert!(plan.check_obligations(&manifest, &obligations).is_err());
    obligations.remove(&id);
    assert!(plan.check_obligations(&manifest, &obligations).is_err());
    Ok(())
}
