//! Exact Linux File.open source, selection, storage and cleanup replay.
mod scoped_path;
use crate::{
    dependent_syscall, hash, native, native_constant, native_record,
    native_resource::stdio_shape,
    obligations::{self, ResolvedCall},
    owned_c_string, publication, validation, Program, Result, Server,
};
use llmlang_spg::{
    canonical_ast::{file_open_active as open, PackageCall},
    semantic_identity::SemanticFunction,
    unified_imports::{self, ImportType},
};
use quote::{format_ident, ToTokens};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use syn::{parse_quote, Block, Item, ItemFn};

pub(crate) struct Plan {
    implementation: String,
    pub inputs: open::Inputs,
    pub item: ItemFn,
    pub record: String,
    pub field: String,
    pub options: llmlang_spg::structure_layout::ExactLayout,
    pub cleanup: String,
    pub raw: ResolvedCall,
    pub calls: BTreeSet<ResolvedCall>,
    pub providers: Vec<(PackageCall, ResolvedCall)>,
    pub obligations: BTreeMap<String, Value>,
    pub evidence: Value,
    scoped_path: Option<std::ffi::CString>,
    wrappers: Vec<crate::scoped_emission::Projection>,
}

/// Derive all edges in caller order, replaying the provider's stored raw
/// obligation and its conditional status domain before lowering the caller.
pub(crate) fn derive(
    server: &Server,
    owner: &Program,
    id: &str,
    row: &Value,
    staged: bool,
) -> Result<Plan> {
    let local = owner.package();
    let candidate = SemanticFunction::from_row(id, row).map_err(validation)?;
    let refs = open::references(&candidate.canonical_body).map_err(validation)?;
    let signature = local.function_signature(row).map_err(validation)?;
    let named = candidate
        .named_text
        .as_ref()
        .ok_or_else(|| validation("missing named File open"))?;
    let target = native::LINUX_X86_64;
    let record = open::record(&candidate.canonical_body).map_err(validation)?;
    let operands = open::Inputs::from_body(&candidate.canonical_body).map_err(validation)?;
    operands.check(&local, &named.text).map_err(validation)?;
    let declared = crate::native_resource::linux_descriptor(&local, record, &owner.name)?;
    let field = declared
        .resource
        .as_ref()
        .ok_or_else(|| validation("missing descriptor"))?
        .field
        .clone();
    use llmlang_spg::structure::MemberType;
    let access = declared.fields.iter().any(|field| {
        field.name == "access" &&
            matches!(&field.kind, MemberType::Constant { constant_hash } if constant_hash == operands.access.as_str())
    });
    if declared.fields.len() != 2 || !access
        || !owner.unified
        || (candidate.arch.as_str(), candidate.os.as_str()) != target
        || candidate.provided_contract_hash != open::open_contract()
        || open::project(&named.text, &signature, &refs, operands.path.clone()).map_err(validation)?
            != candidate.canonical_body
        || named.package_references != refs
        || !local.tables["structures"].contains_key(operands.options.as_str())
        || !local.tables["constants"].contains_key(operands.creation.as_str())
    {
        return Err(validation(
            "File open differs from its exact Linux declarations or source",
        ));
    }
    use llmlang_spg::structure_layout::{unit_enum_geometry, ExactLayout, TargetAbiProfile};
    let options = ExactLayout::derive_record_with_enums(
        operands.options.as_str(),
        &native_record::declaration(&local, operands.options.as_str())?,
        TargetAbiProfile {
            abi: llmlang_spg::LINUX_X86_64_C_ABI.into(),
            version: 1,
        },
        Default::default(),
        |_| None,
        |pin| {
            local.tables["constants"]
                .get(pin)
                .map(|row| unit_enum_geometry(pin, row))
                .transpose()
        },
    )
    .map_err(validation)?;
    let key = options.type_hash().map_err(validation)?;
    if local.tables["structure_types"]
        .get(&key)
        .and_then(|row| row["layout_hash"].as_str())
        != Some(options.layout_hash())
        || crate::changes::exact_layouts(&local, &[])?.get(options.layout_hash()) != Some(&options)
    {
        return Err(validation(
            "File open requires its exact Linux OpenOptions layout",
        ));
    }
    let catalog = Server::native_catalog(owner)?;
    let select = |name: &str| -> Result<String> {
        let (_, pin) = catalog
            .get(name)
            .ok_or_else(|| validation(format!("missing {name}")))?
            .select(target, &local.tables["functions"])?;
        Ok(pin.to_owned())
    };
    let path = operands.path.impl_hash.clone();
    if !owned_c_string::covers(&local.tables["functions"][&path])
        || owned_c_string::is_join(&local.tables["functions"][&path]) {
        return Err(validation("expected path conversion"));
    }
    owned_c_string::checked_row(&local, &local.tables["functions"][&path])?;
    let cleanup = select(&crate::native_resource::cleanup_name(&local, record)?)?;
    let Some((proof, Some(release))) = stdio_shape::replay_staged(
        server,
        owner,
        &local,
        &cleanup,
        &local.tables["functions"][&cleanup],
    )?
    else {
        return Err(validation("missing File open release"));
    };
    if staged {
        stdio_shape::check_staged_obligation(&local, &cleanup, &proof)?;
    }
    if release.layout.declaration_hash() != record {
        return Err(validation("File open selected a different resource"));
    }
    let imports =
        unified_imports::from_rows(&owner.tables["imports"], false).map_err(validation)?;
    let import = unified_imports::resolve_import(&imports, crate::syscall_contracts::descriptor_owner()?, ImportType::NativePackage)
        .map_err(validation)?;
    let mut pins = crate::unified_resolution::RequiredPins::default();
    pins.path.push(owner.name.clone());
    let (_, provider) = pins
        .select(server, owner, import)?
        .ok_or_else(|| validation("missing File open syscall publication"))?;
    let linked = server.combined_package(provider)?;
    let inputs = provider.publication_inputs()?;
    let mut wrappers = Vec::new();
    let mut providers = Vec::new();
    let mut premises = BTreeMap::new();
    let mut calls = BTreeSet::from([ResolvedCall {
        callee_impl_hash: path,
        required_contract_hash: operands.path.required_contract_hash.clone(),
        binding: None,
    }]);
    for ((site_key, required), reference) in open::SITES.into_iter().zip(refs) {
        let role = required.call_role(&reference).map_err(validation)?;
        crate::syscall_contracts::check_descriptor(provider, &reference, role)?;
        let selected = publication::select_package_binding(
            provider,
            &reference,
            &reference.qualified_interface,
            target,
        )?;
        let pin = selected.implementation_hash;
        let wrapper = &provider.tables["functions"][pin];
        let function = SemanticFunction::from_row(pin, wrapper).map_err(validation)?;
        let binding = selected.resolved_dependent_binding(target, &inputs)?;
        if binding.interface.interface_hash != reference.required_interface_hash
            || binding.interface.required_contract_hash != open::open_contract()
            || function.provided_contract_hash != open::open_contract()
        {
            return Err(validation(
                "changed File open syscall interface or contract",
            ));
        }
        let members =
            publication::verification_members(server, provider, target, &BTreeSet::from([pin]))?;
        let bindings = native::CallBindings {
            package_links: members.links,
            dependent_bindings: members.dependent_bindings,
            ..Default::default()
        };
        let (block, edges) = native::dependent_tail::lower(&linked, wrapper, &bindings, target)?;
        if edges != BTreeSet::from([release.raw.clone()]) {
            return Err(validation(
                "File open and cleanup require one primitive selection",
            ));
        }
        let premise = dependent_syscall::ordinary_review(&linked, &function, &release.raw)?
            .ok_or_else(|| validation("missing File open provider premise"))?;
        let projection = crate::scoped_emission::projection(
            &linked, wrapper, role, &release.raw.callee_impl_hash,
        )?;
        check_premise(projection.number()?, &premise)?;
        projection.check_block(&block)?;
        let (key, expected) = obligations::compatibility_row(
            &provider.manifest,
            pin,
            open::open_contract(),
            &release.raw.required_contract_hash,
            &release.raw,
        )?;
        let mut stored = provider.tables["verification_obligations"]
            .iter()
            .filter(|(_, row)| {
                row["kind"] == "call_compatibility" && row["caller_impl_hash"] == pin
            });
        if stored.next() != Some((&key, &expected)) || stored.next().is_some() {
            return Err(validation(
                "File open provider primitive obligation changed",
            ));
        }
        let call = ResolvedCall {
            callee_impl_hash: pin.into(),
            required_contract_hash: open::open_contract().into(),
            binding: Some(binding),
        };
        calls.insert(call.clone());
        providers.push((reference, call));
        wrappers.push(projection);
        premises.insert(site_key, premise);
    }
    let obligations = calls
        .iter()
        .map(|call| {
            obligations::compatibility_row(
                &owner.manifest,
                id,
                open::open_contract(),
                &call.required_contract_hash,
                call,
            )
        })
        .collect::<Result<BTreeMap<_, _>>>()?;
    if staged {
        let stored = local.tables["verification_obligations"]
            .iter()
            .filter(|(_, row)| {
                row["kind"] == "call_compatibility" && row["caller_impl_hash"] == id
            });
        if !stored.eq(obligations.iter()) {
            return Err(validation(
                "File open differs from its four exact caller obligations",
            ));
        }
    }
    let item = emit(id, &providers, record, &operands)?;
    check_loans(&item, &providers, record, &operands)?;
    let mut evidence = json!({"status": "CHECKED_CONDITIONAL", "caller_impl_hash": id,
        "source": named, "obligations": obligations, "provider_inputs": inputs, "providers": premises,
        "cleanup": cleanup, "release": proof, "rust": item.to_token_stream().to_string()});
    evidence["query_hash"] = json!(hash(&("llmlang-linux-file-open/v1", &evidence))?);
    Ok(Plan {
        implementation: id.to_owned(),
        inputs: operands,
        record: record.to_owned(),
        field,
        item,
        options,
        cleanup,
        raw: release.raw,
        calls,
        providers,
        obligations,
        evidence,
        scoped_path: None,
        wrappers,
    })
}

/// Keep the existing path allocation alive across acquisition and the ENXIO
/// fallback. The File owner drops on every early return after acquisition.
fn emit(id: &str, calls: &[(PackageCall, ResolvedCall)], record: &str, operands: &open::Inputs) -> Result<ItemFn> {
    let words = native::fixed_output_address::StatWords::current().map_err(validation)?;
    let length = words.length();
    let mode_index = words.mode_index();

    let name = native::source_symbol(id);
    let path = native::source_symbol(operands.path.impl_hash.as_str());
    let [openat, stat, fstat] =
        [0, 1, 2].map(|i| native::source_symbol(&calls[i].1.callee_impl_hash));
    let file = native_record::symbol(record);
    let options = native_record::symbol(operands.options.as_str());
    let [access, creation, error] =
        [operands.access.as_str(), operands.creation.as_str(), operands.error.as_str()].map(native_constant::symbol);
    Ok(parse_quote! {
        pub(crate) fn #name(path: &[u8], options: #options) -> Result<Result<#file, #error>, LlmlangError> {
            if options.access == #access::ReadOnly
                && (options.creation != #creation::OpenExisting || options.truncate || options.append)
            { return Ok(Err(#error::InvalidInput)); }
            let native_path = match #path(path)? {
                Ok(value) => value,
                Err(_) => return Ok(Err(#error::InvalidInput)),
            };
            let access_mode = match options.access {
                #access::ReadOnly => 0i32, #access::WriteOnly => 1i32, #access::ReadWrite => 2i32,
            };
            let creation = match options.creation {
                #creation::OpenExisting => 0i32, #creation::OpenOrCreate => 64i32, #creation::CreateNew => 192i32,
            };
            let truncate = if options.truncate { 512i32 } else { 0i32 };
            let append = if options.append { 1024i32 } else { 0i32 };
            let flags = 524288i32 | 2048i32 | 256i32 | access_mode | creation | truncate | append;
            let other = |status: i64| match status {
                -1 | -13 | -30 => #error::PermissionDenied,
                -4 => #error::Interrupted,
                -28 | -122 => #error::StorageFull,
                -38 | -95 => #error::Unsupported,
                _ => #error::Other,
            };
            let opened = #openat(-100i32, &native_path, flags, 438u16)?;
            let file = match #file::__llmlang_resource_acquire(options.access, opened as isize) {
                Ok(file) => file,
                Err(code) => return Ok(Err(match code {
                    -2 => #error::NotFound,
                    -17 if options.creation == #creation::CreateNew => #error::AlreadyExists,
                    -21 => #error::NotRegularFile,
                    -36 => #error::InvalidInput,
                    -6 => {
                        let mut metadata = [0u64; #length];
                        let status = #stat(&native_path, &mut metadata)?;
                        if status == 0 && metadata[#mode_index] & 0o170000u64 != 0o100000u64 {
                            #error::NotRegularFile
                        } else { #error::Other }
                    },
                    _ => other(code),
                })),
            };
            let mut metadata = [0u64; #length];
            let status = #fstat(file.__llmlang_resource_get() as u32, &mut metadata)?;
            if status != 0 { return Ok(Err(other(status))); }
            if metadata[#mode_index] & 0o170000u64 != 0o100000u64 { return Ok(Err(#error::NotRegularFile)); }
            Ok(Ok(file))
        }
    })
}

/// Require a recorded allocation or metadata rule for the actual ABI operation.
/// Binding, proof identity and the exact caller slot are checked separately.
fn check_premise(number: u16, premise: &Value) -> Result<()> {
    use llmlang_spg::canonical_ast::scoped_syscall::{
        declaration, resource_policy, Family, ResourcePolicy,
    };
    let bad = || validation("wrong File open provider role or number");
    let (role, family, _) = declaration(number).map_err(validation)?;
    let rule = match family {
        Family::Descriptor if resource_policy(number, role) == Some(ResourcePolicy::Allocate) => {
            &premise["conditional_descriptor"]
        }
        Family::Metadata => &premise["conditional_metadata"]["rule"],
        _ => return Err(bad()),
    };
    if premise["status"] != "CONDITIONAL" || rule["syscall"] != role || rule["number"] != number {
        return Err(bad());
    }
    Ok(())
}

/// Derivation records providers in canonical operand order. Bind the site
/// and both ends of the edge together before selecting its evidence.
pub(crate) fn checked_provider_key(
    providers: &[(PackageCall, ResolvedCall)],
    path: &str,
    call: &PackageCall,
    resolved: &ResolvedCall,
) -> Result<&'static str> {
    if providers.len() == open::SITES.len() {
        for ((key, _), (reference, selected)) in open::SITES.into_iter().zip(providers) {
            if reference == call && selected == resolved && path == format!("/canonical_body/body/{key}") {
                return Ok(key);
            }
        }
    }
    Err(validation("changed File open site or selection"))
}

impl Plan {
    /// Match the final owner module and all three native syscall bodies.
    pub fn check_assembled(&self, file: &syn::File) -> Result<Value> {
        let resource = format_ident!("llmlang_resource_{}", self.record);
        let mut caller = None;
        let mut found = BTreeSet::new();
        for node in &file.items {
            let items = match node {
                Item::Mod(module) if module.content.is_some() => {
                    module.content.as_ref().unwrap().1.as_slice()
                }
                _ => std::slice::from_ref(node),
            };
            for item in items {
                let Item::Fn(function) = item else { continue };
                if function.sig.ident == self.item.sig.ident {
                    if !items
                        .iter()
                        .any(|i| matches!(i, Item::Mod(m) if m.ident == resource))
                        || caller.replace(function).is_some()
                    {
                        return Err(validation("ambiguous native File open owner"));
                    }
                }
                for ((_, call), expected) in self.providers.iter().zip(&self.wrappers) {
                    if function.sig.ident == native::source_symbol(&call.callee_impl_hash)
                    {
                        if !found.insert(&call.callee_impl_hash) {
                            return Err(validation("duplicate assembled File open syscall"));
                        }
                        expected.check_item(function)?;
                    }
                }
            }
        }
        let mut actual = caller
            .ok_or_else(|| validation("missing assembled File open"))?
            .clone();
        actual.vis = self.item.vis.clone();
        if let Some(path) = &self.scoped_path {
            self.check_scoped_loans(&actual, path)?;
        } else {
            check_loans(&actual, &self.providers, &self.record, &self.inputs)?;
        }
        if found.len() != open::SITES.len()
            || actual.to_token_stream().to_string() != self.item.to_token_stream().to_string()
        {
            return Err(validation("changed assembled File open operation"));
        }
        Ok(self.evidence.clone())
    }
}

/// Decode the emitted acquisition match and both loan sites independently.
/// The exact lexical regions exclude alias creation, early reads and escape.
fn check_loans(
    item: &ItemFn,
    providers: &[(PackageCall, ResolvedCall)],
    record: &str,
    operands: &open::Inputs,
) -> Result<()> {
    use syn::{Expr, Stmt};
    let bad = || validation("File open changed the acquisition, exclusive loans or mode guards");
    let [_, _, _, _, _, _, _, _, opened, Stmt::Local(owner), tail @ ..] =
        item.block.stmts.as_slice()
    else {
        return Err(bad());
    };
    let [openat, stat, fstat] =
        [0, 1, 2].map(|i| native::source_symbol(&providers[i].1.callee_impl_hash));
    let file = native_record::symbol(record);
    let error = native_constant::symbol(operands.error.as_str());
    let expected: Stmt = parse_quote!(let opened = #openat(-100i32, &native_path, flags, 438u16)?;);
    if tokens(opened) != tokens(&expected) {
        return Err(bad());
    }
    let Expr::Match(acquire) = owner.init.as_ref().ok_or_else(bad)?.expr.as_ref() else {
        return Err(bad());
    };
    let [success, failure] = acquire.arms.as_slice() else {
        return Err(bad());
    };
    let expected: Expr =
        parse_quote!(#file::__llmlang_resource_acquire(options.access, opened as isize));
    let moved: syn::Arm = parse_quote!(Ok(file) => file,);
    if tokens(&acquire.expr) != tokens(&expected) || tokens(success) != tokens(&moved) {
        return Err(bad());
    }
    let Expr::Return(ret) = &*failure.body else {
        return Err(bad());
    };
    let Expr::Call(ok) = ret.expr.as_deref().ok_or_else(bad)? else {
        return Err(bad());
    };
    let Some(Expr::Call(err)) = ok.args.first() else {
        return Err(bad());
    };
    let Some(Expr::Match(status)) = err.args.first() else {
        return Err(bad());
    };
    let [_, _, _, _, fallback, _] = status.arms.as_slice() else {
        return Err(bad());
    };
    let words = native::fixed_output_address::StatWords::current().map_err(validation)?;
    let length = words.length();
    let mode_index = words.mode_index();
    let expected: syn::Arm = parse_quote!(-6 => {
        let mut metadata = [0u64; #length];
        let status = #stat(&native_path, &mut metadata)?;
        if status == 0 && metadata[#mode_index] & 0o170000u64 != 0o100000u64 {
            #error::NotRegularFile
        } else { #error::Other }
    },);
    let held: Block = parse_quote!({
        let mut metadata = [0u64; #length];
        let status = #fstat(file.__llmlang_resource_get() as u32, &mut metadata)?;
        if status != 0 { return Ok(Err(other(status))); }
        if metadata[#mode_index] & 0o170000u64 != 0o100000u64 { return Ok(Err(#error::NotRegularFile)); }
        Ok(Ok(file))
    });
    if tokens(fallback) != tokens(&expected)
        || !tail.iter().map(tokens).eq(held.stmts.iter().map(tokens))
    {
        return Err(bad());
    }
    // The failed match arm owns nothing. The checked metadata call
    // borrows synchronously. Its outer error and the following early
    // returns leave the acquired owner in scope for implicit cleanup.
    use crate::native_resource::affine::{check_acquisition_exits, AcquisitionAction::*};
    use llmlang_spg::structure::ReceiverMode::Shared;
    let [_, Stmt::Local(call), exits @ ..] = tail else {
        return Err(bad());
    };
    let mut paths = vec![vec![]];
    let mut live = vec![Acquire, Loan(Shared), EndLoan];
    let mut early = live.clone();
    early.push(ImplicitCleanup);
    if matches!(
        call.init.as_ref().map(|init| &*init.expr),
        Some(Expr::Try(_))
    ) {
        paths.push(early.clone());
    }
    for stmt in exits {
        match stmt {
            Stmt::Expr(Expr::If(branch), _)
                if matches!(
                    branch.then_branch.stmts.as_slice(),
                    [Stmt::Expr(Expr::Return(_), _)]
                ) =>
            {
                paths.push(early.clone())
            }
            Stmt::Expr(Expr::Call(_), None) => live.push(Transfer),
            _ => return Err(bad()),
        }
    }
    paths.push(live);
    check_acquisition_exits(record, &paths.iter().map(Vec::as_slice).collect::<Vec<_>>())
}

fn tokens(node: &impl ToTokens) -> String {
    node.to_token_stream().to_string()
}

#[cfg(test)]
mod provider_tests {
    use super::*;

    #[test]
    fn descriptor_paths_require_actual_calls_for_each_typed_site() -> Result<()> {
        let interface = |role| llmlang_spg::linux_review::interface(role).map(|name| name.replace('.', "::")).map_err(validation);
        let (allocate, path, fd) = (interface("openat")?, interface("stat")?, interface("fstat")?);
        let source = format!(r#"{{ unsafe {{
            {fd}(a, b);
            {allocate}(d, p, f, m);
            {fd}(c, b);
            /* {path}(p, b) */
            let label = "{path}(p, b)";
            other::{path}(p, b)
        }} }}"#);
        let (paths, _) = crate::scalar_source::qualified_calls(&source);
        for ((_, required), expected) in open::SITES.into_iter().zip([Some(allocate), None, Some(fd)]) {
            let selected = crate::changes::descriptor_path(&paths, required)?;
            assert_eq!(selected.map(|name| name.replace('.', "::")), expected);
        }
        Ok(())
    }

    #[test]
    fn open_premises_cannot_swap_sites_or_grant_unrelated_effects() {
        let metadata = json!({"status":"CONDITIONAL",
            "conditional_metadata":{"rule":{"syscall":"stat","number":4}}});
        assert!(check_premise(4, &metadata).is_ok());
        assert!(check_premise(5, &metadata).is_err());
        let mut wrong = metadata;
        wrong["conditional_metadata"]["rule"]["number"] = json!(5);
        assert!(check_premise(4, &wrong).is_err());
        assert!(check_premise(5, &wrong).is_err());
        let mut allocation = json!({"status":"CONDITIONAL",
            "conditional_descriptor":{"syscall":"openat","number":257}});
        assert!(check_premise(257, &allocation).is_ok());
        allocation["conditional_descriptor"] = json!({"syscall":"close","number":3});
        assert!(check_premise(3, &allocation).is_err());
    }

    #[test]
    fn upgrade_binds_the_reviewed_edge_to_its_site_independently_of_provider_spelling() {
        let providers: Vec<_> = open::SITES.iter().enumerate().map(|(i, (role, _))| {
            let name = format!("alternate.{role}");
            let signature = format!("{:064x}", i + 1);
            let call = PackageCall {
                package_slot: "alternate".into(),
                required_interface_hash: llmlang_spg::semantic_identity::interface_hash(
                    &name, open::open_contract(), &signature,
                ).unwrap(),
                qualified_interface: name,
                required_contract_hash: open::open_contract().into(),
                function_signature_hash: signature,
            };
            call.validate().unwrap();
            let resolved = ResolvedCall {
                callee_impl_hash: format!("{:064x}", i + 10),
                required_contract_hash: call.required_contract_hash.clone(),
                binding: Some(obligations::ResolvedBinding {
                    target_arch: "x86_64".into(),
                    target_os: "linux".into(),
                    binding_arch: "x86_64".into(),
                    binding_os: "linux".into(),
                    interface: native::InterfacePin {
                        name: call.qualified_interface.clone(),
                        version_hash: "a".repeat(64),
                        interface_hash: call.required_interface_hash.clone(),
                        required_contract_hash: call.required_contract_hash.clone(),
                    },
                    provider_inputs_hash: Some("b".repeat(64)),
                }),
            };
            (call, resolved)
        }).collect();
        let (call, selected) = &providers[1];
        let path = "/canonical_body/body/stat";
        assert_eq!(checked_provider_key(&providers, path, call, selected).unwrap(), "stat");
        assert!(checked_provider_key(&providers, "/canonical_body/body/fstat", call, selected).is_err());
        assert!(checked_provider_key(&providers, path, &providers[0].0, selected).is_err());
        assert!(checked_provider_key(&providers, path, call, &providers[2].1).is_err());
        let mut stale = selected.clone();
        stale.binding.as_mut().unwrap().interface.version_hash = "c".repeat(64);
        assert!(checked_provider_key(&providers, path, call, &stale).is_err());
        assert!(checked_provider_key(&providers[..2], path, call, selected).is_err());
    }
}
