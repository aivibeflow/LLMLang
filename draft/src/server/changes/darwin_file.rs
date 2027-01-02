//! Resolve the Darwin descriptor source and its actual foreign declarations.
//! Neither the source nor its ABI classification establishes a resource effect.
use super::{
    exact_layouts, invalid, pinned_native_import, qualified_call_reference, Package, Result,
};
use crate::{native, publication, read_prefix, unified_native, unified_resolution, Program, Server};
use llmlang_spg::{
    canonical_ast::{
        darwin_file_source::{self, Operation},
        PackageCall,
    },
    unified_imports::Import,
    CImportEffect, FunctionSignature,
};
use serde_json::{json, Value};

/// Check the retained caller-side declaration for each unsafe operation.
/// The selected symbol and its lifecycle evidence still need provider proof.
fn check_boundary(
    package: &Package,
    role: &str,
    call: &llmlang_spg::canonical_ast::PackageCall,
) -> Result<()> {
    use llmlang_spg::{CImportCallAbi, CImportEffect::*};
    let (signature, effect, variadic_after, pointer_only): (_, _, _, &[usize]) = match role {
        "close" => ("unsafe (fd: I32) -> I32", Some(CloseDescriptor), None, &[]),
        "duplicate" => (
            "unsafe (fd: I32, command: I32, minimum: I32) -> I32",
            Some(AcquireDescriptor),
            Some(2),
            &[],
        ),
        "errno_location" => ("unsafe () -> CMutPtr<I32>", None, None, &[]),
        "fstat" => (
            "unsafe (fd: I32, result: MutSequence<U64>) -> I32",
            None,
            None,
            &[1],
        ),
        "get_flags" => ("unsafe (fd: I32, command: I32) -> I32", None, Some(2), &[]),
        "lseek" => (
            "unsafe (fd: I32, offset: I64, origin: I32) -> I64",
            None,
            None,
            &[],
        ),
        "open" => (
            "unsafe (path: ByteSlice, flags: I32, mode: I32) -> I32",
            Some(AcquireDescriptor),
            Some(2),
            &[0],
        ),
        "read" => (
            r#"unsafe (fd: I32, dst: "&mut [U8]") -> I64"#,
            Some(ReadPrefix),
            None,
            &[],
        ),
        "stat" => (
            "unsafe (path: ByteSlice, result: MutSequence<U64>) -> I32",
            None,
            None,
            &[0, 1],
        ),
        "write" => (r#"unsafe (fd: I32, src: "&[U8]") -> I64"#, None, None, &[]),
        _ => return Err(invalid("unknown Darwin File operation")),
    };
    let abi = (variadic_after.is_some() || !pointer_only.is_empty()).then(|| CImportCallAbi {
        variadic_after,
        pointer_only: pointer_only.to_vec(),
    });
    let contract = &call.required_contract_hash;
    super::check_exact_function_contract(package, contract)?;
    let expected = llmlang_spg::parse_function_signature(&package.manifest, signature)
        .map_err(crate::validation)?;
    let actual = package
        .function_signature(&json!({"function_signature_hash":call.function_signature_hash}))
        .map_err(crate::validation)?;
    if actual != expected
        || package
            .foreign_effect(contract)
            .map_err(crate::validation)?
            != effect
        || package
            .foreign_call_abi(contract)
            .map_err(crate::validation)?
            != abi
        || package.tables["contract_rules"].values().any(|rule| {
            rule["contract_hash"] == contract.as_str()
                && !matches!(
                    rule["kind"].as_str(),
                    Some("foreign_effect" | "foreign_abi")
                )
        })
    {
        return Err(invalid(
            "Darwin File provider signature or effect contract differs",
        ));
    }
    Ok(())
}

/// Resolve the exact publication and complete target ABI before asking for
/// lifecycle evidence. A locally copied prototype cannot identify an artifact.
fn selected_declarations<'a>(
    providers: Option<(&Server, &Program)>,
    import: &Import,
    calls: &'a [PackageCall],
) -> Result<(Vec<Value>, Vec<DeclaredEffect<'a>>)> {
    let (server, caller) =
        providers.ok_or_else(|| invalid("missing descriptor provider context"))?;
    let mut pins = unified_resolution::RequiredPins::default();
    pins.path.push(caller.name.clone());
    let (_, provider) = pins.select(server, caller, import)?.ok_or_else(|| {
        pins.missing
            .unwrap_or_else(|| invalid("missing descriptor provider publication"))
    })?;
    let package = provider.package();
    let target = native::MACOS_AARCH64;
    let mut declarations = Vec::new();
    let mut effects = Vec::new();
    for call in calls {
        let selected =
            publication::select_package_binding(provider, call, &call.qualified_interface, target)?;
        let row = &package.tables["functions"][selected.implementation_hash];
        if selected.interface_hash != call.required_interface_hash
            || selected.pin.required_contract_hash != call.required_contract_hash
            || row["function_signature_hash"] != call.function_signature_hash
            || row["provided_contract_hash"] != call.required_contract_hash
            || (
                selected.binding_target.0.as_str(),
                selected.binding_target.1.as_str(),
            ) != target
            || llmlang_spg::target_scope(row).map_err(crate::validation)? != target
        {
            return Err(invalid(
                "selected descriptor provider differs from the retained interface",
            ));
        }
        let abi = unified_native::declaration_abi(&package, row, target, None)?;
        if let Some(kind) = abi.check_fixed_macos_signature(&package, row)? {
            super::check_exact_function_contract(&package, &abi.provided)?;
            let rule = super::rule_identity(&json!({"kind":"foreign_effect", "predicate":kind}))?;
            if !package.tables["contract_rules"].contains_key(&format!("{}:{rule}", abi.provided)) {
                return Err(invalid("selected descriptor effect lacks its exact contract rule"));
            }
            effects.push(DeclaredEffect { call, kind, rule });
        }
        declarations.push(json!({
            "interface_hash": selected.interface_hash, "implementation_hash": selected.implementation_hash,
            "declaration": abi.declaration, "import": abi.slot, "effect": abi.effect,
            "contract_hash": abi.provided, "abi": abi.contract,
        }));
    }
    Ok((declarations, effects))
}

struct DeclaredEffect<'a> {
    call: &'a PackageCall,
    kind: CImportEffect,
    rule: String,
}

/// Match the declared relation to the checked local use. Negative C
/// results are ordinary returns. No branch supplies provider authority.
impl DeclaredEffect<'_> {
    fn check(self, package: &Package, calls: &[PackageCall], local: &Value) -> Result<Value> {
        let interface = &self.call.required_interface_hash;
        let (nonnegative, negative, source) = match self.kind {
            CImportEffect::CloseDescriptor => {
                let dispatch = &local["release_dispatch"];
                if dispatch["callback_interface_hash"] != *interface
                    || dispatch["required_return_dispositions"] != json!(["consumed"])
                {
                    return Err(invalid("release callback cannot discharge both declared close outcomes"));
                }
                ("consumed", "consumed", &dispatch["query_hash"])
            }
            CImportEffect::AcquireDescriptor => {
                let acquisition = &local["acquisition_exits"];
                if acquisition["acquisition_interface_hash"] != *interface
                    || acquisition["exits"][0]["action"] != "no_owner"
                {
                    return Err(invalid("descriptor issuance differs from the checked acquisition exits"));
                }
                // The error arm constructs no owner. The declaration only
                // promises a fresh descriptor on nonnegative success.
                ("fresh_descriptor", "unspecified", &acquisition["query_hash"])
            }
            CImportEffect::ReadPrefix => {
                let mut others = calls.iter().filter(|c| c.required_interface_hash != *interface);
                let (Some(accessor), None) = (others.next(), others.next()) else {
                    return Err(invalid("expected a direct prefix operation and its failure accessor"));
                };
                let request = &local["request"];
                let read = self.call.qualified_interface.replace('.', "::");
                let errno = accessor.qualified_interface.replace('.', "::");
                let proof = read_prefix::prove(
                    package, &request["signature"], &json!({"canonical_body":request["named"]}),
                    llmlang_spg::structure::ResourceProfile::DarwinFileDescriptor,
                    Some(read_prefix::DarwinRead { symbol: &read, errno: Some(&errno) }),
                );
                if !matches!(proof, Some(read_prefix::Proof::Proved)) {
                    return Err(invalid("caller does not preserve the declared successful read prefix"));
                }
                ("written_prefix", "unspecified", &local["source_digest"])
            }
        };
        let mut usage = json!({
            "status":"CHECKED_LOCAL_USE", "interface_hash":interface, "rule_hash":self.rule,
            "effect":self.kind, "nonnegative":nonnegative, "negative":negative,
        });
        usage["query_hash"] = json!(crate::hash(&("llmlang-foreign-effect-use/v1", source, &usage))?);
        Ok(usage)
    }
}

fn requirements(op: Operation) -> &'static [&'static str] {
    use Operation::*;
    match op {
        Dispose => &[
            "native_release_correspondence",
            "descriptor_table_exclusivity",
            "close_returns_with_descriptor_consumed",
        ],
        Close => &[
            "native_release_correspondence",
            "descriptor_table_exclusivity",
            "close_returns_with_descriptor_consumed",
            "failure_errno_load",
        ],
        Stdin | Stdout | Stderr => &[
            "owned_duplicate",
            "flags_preserve_descriptor",
            "cleanup_on_error",
            "failure_errno_load",
        ],
        Open => &[
            "path_pointer_extent",
            "open_descriptor_ownership",
            "stat_output_layout_and_initialization",
            "cleanup_on_error",
            "failure_errno_load",
        ],
        Seek => &["lseek_preserves_descriptor", "failure_errno_load"],
        Read => &[
            "read_prefix_bound",
            "exclusive_loan_release",
            "failure_errno_load",
        ],
        Write => &[
            "shared_loan_release",
            "write_count_bound",
            "failure_errno_load",
        ],
        WriteAll => &[
            "selected_local_write",
            "positive_bounded_progress",
            "shared_suffix_release",
        ],
        ReadExact => &[
            "selected_local_read",
            "suffix_confinement",
            "all_return_loan_release",
            "isolation",
        ],
    }
}

/// Only intercept operations on a declared Darwin descriptor. A caller
/// can inspect the unmet requirements without staging a function.
pub(super) fn check(
    owner: &str,
    package: &Package,
    signature: &FunctionSignature,
    source: &str,
    provided: &str,
    providers: Option<(&Server, &Program)>,
) -> Result<()> {
    let typed = &signature.typed;
    let Some(id) = darwin_file_source::descriptor(typed) else {
        return Ok(());
    };
    let Some(row) = package.tables["structures"].get(id) else {
        return Ok(());
    };
    if row["canonical_declaration"]["resource"]["profile"] != "darwin_file_descriptor" {
        return Ok(());
    }
    let abi = llmlang_spg::structure_layout::TargetAbiProfile::for_native_target(native::MACOS_AARCH64)
        .map_err(crate::validation)?;
    let layouts = exact_layouts(package, &[])?;
    let Some(darwin_file_source::Projection {
        operation: op,
        named,
        records,
        provider,
        local_transfer_interface,
    }) = darwin_file_source::project(owner, package, signature, source, &layouts, &abi)
        .map_err(crate::validation)?
    else {
        return Ok(());
    };
    crate::native_resource::descriptor(
        package,
        id,
        llmlang_spg::structure::ResourceProfile::DarwinFileDescriptor,
    )?;
    if matches!(op, Operation::Open | Operation::Read | Operation::Write | Operation::WriteAll | Operation::ReadExact) {
        super::check_intrinsic_path(package, native::SLICE_LEN)?;
        let (_, caller) = providers.ok_or_else(|| invalid("missing descriptor provider context"))?;
        if !native::slice_len_is_intrinsic(&package.manifest.language_version, &Server::native_catalog(caller)?) {
            return Err(invalid("descriptor operation requires the intrinsic slice length operation"));
        }
    }
    if op == Operation::Read {
        read_prefix::file_rule(package, provided, typed)?;
    } else {
        super::check_exact_function_contract(package, provided)?;
        let empty = super::contract_identity(
            &package.manifest, "function", &Value::Null, std::iter::empty(),
        )?;
        if provided != empty {
            return Err(invalid("Darwin File operation has a different provided contract"));
        }
    }
    let mut types = Vec::new();
    for record in records {
        let layout = package
            .select_declaration_layout(&layouts, &record, &abi)
            .map_err(crate::validation)?;
        let ty = layout.type_hash().map_err(crate::validation)?;
        if !package.tables["structure_types"].contains_key(&ty) {
            return Err(invalid("Darwin File requires the exact local record type"));
        }
        types.push(json!({"record":record, "layout":layout.layout_hash(), "type":ty}));
    }
    let mut calls = Vec::new();
    let mut import = None;
    let mut declarations = Vec::new();
    let mut effects = Vec::new();
    if let Some(slot) = provider {
        for role in op.providers() {
            let name = format!("{slot}.{role}");
            let reference = qualified_call_reference(package, owner, &name)?
                .ok_or_else(|| invalid(format!("missing Darwin descriptor provider for {name}")))?;
            if reference.package_slot != slot {
                return Err(invalid(
                    "Darwin descriptor operation requires one exact provider slot",
                ));
            }
            check_boundary(package, role, &reference)?;
            calls.push(reference);
        }
        let selected = pinned_native_import(package, &slot)?;
        (declarations, effects) = selected_declarations(providers, &selected, &calls)?;
        import = Some(selected);
    }
    let mut request = json!({"operation":op, "signature":signature.typed, "named":named,
        "contract":provided, "profile":abi, "records":types, "import":import,
        "providers":calls, "declarations":declarations, "requirements":requirements(op)});
    if let Some(key) = local_transfer_interface {
        request["local_transfer_interface"] = json!(key);
    }
    let digest = crate::hash(&(
        "llmlang-darwin-file-source/v2",
        &package.manifest.language_version,
        &package.manifest.language_component_registry_digest,
        &request,
    ))?;
    let mut evidence =
        json!({"status":"REQUIRES_PROOF", "request":request, "source_digest":digest});
    if matches!(op, Operation::Dispose | Operation::Close) {
        let (helper, dispatch) = crate::native_resource::affine::release::check_direct(
            package, typed, &named,
            llmlang_spg::structure::ResourceProfile::DarwinFileDescriptor,
            &calls, &digest,
        )?;
        evidence["release_helper"] = helper;
        evidence["release_dispatch"] = dispatch;
    } else if let Some(record) = typed["result"]["result"][0]["struct_impl_hash"].as_str() {
        evidence["acquisition_exits"] = crate::native_resource::affine::check_direct_acquisition(
            package, record, &named, &calls, &digest,
        )?;
    }
    let uses = effects.into_iter().map(|effect| effect.check(package, &calls, &evidence))
        .collect::<Result<Vec<_>>>()?;
    evidence["effect_checks"] = json!(uses);
    Err(
        invalid("Darwin File requires checked provider and lifecycle evidence")
            .with_verification(json!({"darwin_file": evidence})),
    )
}
