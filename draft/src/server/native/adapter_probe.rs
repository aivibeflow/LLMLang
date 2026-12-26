//! Compile reviewed Linux transfers from comparison and ordinary workspace ASTs.
//! Neither the transient Rust libraries nor the consumer rows are published.
use super::*;
use crate::{unified_key, Program, Server};
use crate::syscall_contracts::ByteTransferPremise;
use llmlang_spg::{
    canonical_ast::{syscall_adapter::call_sites, PackageCall},
    semantic_identity::SemanticFunction,
};

mod dependent_tail;
mod frame_entry_probe;
mod write_all_probe;
mod stdio_entry_probe;
mod owned_close_probe;

struct IoAdapter {
    symbol: syn::Ident,
    wrapper: String,
    function: SemanticFunction,
    active_signature: Value,
}

type Links = BTreeMap<(String, PackageCall), String>;

fn ordinary(
    function: &SemanticFunction,
    links: &Links,
    binding: &InterfacePin,
    selected: &str,
) -> Result<(u16, usize)> {
    function.validate().map_err(validation)?;
    let node = &function.canonical_body["body"];
    let sites = call_sites(node).map_err(validation)?;
    if node["transfer"]["kind"] != "return" {
        return Err(validation("dedicated continuation has no ordinary wrapper"));
    }
    let call: PackageCall = serde_json::from_value(sites[0].1.clone()).map_err(validation)?;
    if (function.arch.as_str(), function.os.as_str()) != LINUX_X86_64
        || binding.interface_hash != call.required_interface_hash
        || binding.required_contract_hash != call.required_contract_hash
        || links.get(&(function.impl_hash.clone(), call)).map(String::as_str) != Some(selected)
    {
        return Err(validation("missing or substituted syscall link"));
    }
    // The codec requires a contiguous parameter prefix and six slots.
    let arity = node["words"]
        .as_array()
        .unwrap()
        .iter()
        .take_while(|word| word["kind"] != "zero")
        .count();
    Ok((node["number_operand"].as_u64().unwrap() as u16, arity))
}

pub(crate) fn compile_bound(
    source: &Program,
    functions: &BTreeMap<String, SemanticFunction>,
    converted: &Program,
    links: &Links,
    provider_archive: &Path,
    transfer_provider: &Program,
    premises: &BTreeMap<String, ByteTransferPremise>,
) -> Result<()> {
    let catalog = Server::native_catalog(converted)?;
    let binding = catalog
        .get("builtin.syscall")
        .ok_or_else(|| validation("missing syscall export"))?;
    let (scope, selected) = binding.select(LINUX_X86_64, &converted.tables["functions"])?;
    if converted.name != BUILTIN
        || !converted.unified
        || scope != LINUX_X86_64
        || crate::unified_source::primitive_name(&converted.tables["functions"][selected])?
            != Some(builtin::SYSCALL)
    {
        return Err(validation("wrong syscall provider"));
    }
    let directory = crate::tests::private_state_directory();
    let server = Server::open(directory.path())?;
    let provider = converted.package();
    let mut output = lower(
        BUILTIN,
        &provider,
        &BTreeMap::from([("builtin.syscall".into(), selected.into())]),
        &server.native_catalogs(converted)?,
        &server.native_owners(converted, &provider)?,
        LINUX_X86_64,
        None,
        None,
        None,
    )?;
    let target = source_symbol(selected);
    if output.executable
        || !output.imports.is_empty()
        || output.exports != json!({"builtin.syscall": target.to_string()})
        || output.calls != BTreeMap::from([(selected.to_owned(), BTreeSet::new())])
    {
        return Err(validation("unexpected builtin emission closure"));
    }

    let mut emitted = BTreeSet::new();
    let mut io = BTreeMap::new();
    let mut metadata_symbols = BTreeMap::new();
    for (export, entry) in Server::native_catalog(source)? {
        let (_, old) = entry.select(LINUX_X86_64, &source.tables["functions"])?;
        let function = functions
            .get(old)
            .ok_or_else(|| validation("missing canonical adapter"))?;
        let (number, arity) = ordinary(function, links, &binding.pin, selected)?;
        let name = export
            .strip_prefix("syscalls.")
            .filter(|s| identifier(s))
            .ok_or_else(|| validation("unexpected syscall export"))?;
        let metadata = &source.tables["functions"][old];
        let hash = &function.function_signature_hash;
        let text = source.tables["function_signatures"][hash]["function_signature_content"]
            .as_str()
            .ok_or_else(|| validation("missing adapter signature"))?;
        let signature = llmlang_spg::resolve_function_signature(&source.manifest, hash, text)
            .map_err(validation)?
            .typed;
        if metadata["function_signature_hash"] != function.function_signature_hash
            || entry.pin.required_contract_hash != function.provided_contract_hash
            || signature["result"] != "AbiResult"
            || signature["parameters"].as_array().map(Vec::len) != Some(arity)
            || !emitted.insert(&function.impl_hash)
        {
            return Err(validation("inconsistent syscall export"));
        }
        let symbol = format_ident!("llmlang_syscall_{}__{}", name, function.impl_hash);
        let wrapper = emit_syscall_wrapper(&symbol, &target, number, arity, parse_quote!(i64));
        let item: syn::ItemFn = syn::parse_str(&wrapper).map_err(validation)?;
        assert_eq!(item.sig.ident, symbol);
        assert_eq!(item.sig.inputs.len(), arity);
        assert!(matches!(item.vis, syn::Visibility::Public(_)) && item.sig.unsafety.is_some());
        output.source.push_str(&wrapper);
        if matches!(name, "stat" | "fstat") {
            assert_eq!(number, if name == "stat" { 4 } else { 5 });
            assert_eq!(arity, 2);
            metadata_symbols.insert(name.to_owned(), symbol.clone());
        }
        if matches!(name, "read" | "write") {
            assert_eq!(number, u16::from(name == "write"));
            assert_eq!(arity, 3);
            let mut active_signature = signature;
            active_signature["result"] = json!("I64");
            active_signature["parameters"][2]["type"] = json!("USize");
            io.insert(name.to_owned(), IoAdapter {
                symbol: symbol.clone(), wrapper, function: function.clone(), active_signature,
            });
            let key = links.keys().find(|(id, _)| id == &function.impl_hash).unwrap();
            let (_, trap) =
                catalog["builtin.trap"].select(LINUX_X86_64, &converted.tables["functions"])?;
            let swapped = Links::from([(key.clone(), trap.into())]);
            assert!(ordinary(function, &swapped, &binding.pin, selected).is_err());
        }
        if emitted.len() == 1 {
            assert!(ordinary(function, &Links::new(), &binding.pin, selected).is_err());
            let key = links.keys().find(|(id, _)| id == &function.impl_hash).unwrap();
            let (_, trap) =
                catalog["builtin.trap"].select(LINUX_X86_64, &converted.tables["functions"])?;
            let swapped = Links::from([(key.clone(), trap.into())]);
            assert!(ordinary(function, &swapped, &binding.pin, selected).is_err());
        }
    }
    assert_eq!(emitted.len(), 355);
    assert_eq!(links.len(), emitted.len());
    assert_eq!(functions.len(), emitted.len() + 3);
    let mut excluded = BTreeSet::new();
    for function in functions.values().filter(|f| !emitted.contains(&f.impl_hash)) {
        assert_eq!(
            ordinary(function, links, &binding.pin, selected)
                .unwrap_err()
                .message,
            "dedicated continuation has no ordinary wrapper"
        );
        excluded.insert(
            function.canonical_body["body"]["number_operand"]
                .as_u64()
                .unwrap(),
        );
    }
    assert_eq!(excluded, BTreeSet::from([15, 58, 335]));
    for (name, optimize) in [("libadapters_o0.rlib", false), ("libadapters_o3.rlib", true)] {
        let path = directory.path().join(name);
        compile(&output, &path, LINUX_X86_64, false, optimize, None)?;
        assert!(fs::metadata(&path)?.len() > 0);
        let optimization = if optimize { "opt-level=3" } else { "opt-level=0" };
        exercise_metadata(
            directory.path(), &path, &metadata_symbols["stat"], &metadata_symbols["fstat"], optimization,
        )?;
    }
    exercise_io(provider_archive, &binding.pin.version_hash, &target, &io, transfer_provider, premises)
}

/// Observe restamped metadata wrappers linked to the exact resolved builtin.
fn exercise_metadata(
    directory: &Path,
    archive: &Path,
    stat: &syn::Ident,
    fstat: &syn::Ident,
    optimization: &str,
) -> Result<()> {
    let sandbox = tempfile::tempdir_in(directory)?;
    fs::write(sandbox.path().join("regular"), b"metadata")?;
    fs::create_dir(sandbox.path().join("directory"))?;
    let source = sandbox.path().join("metadata.rs");
    let executable = sandbox.path().join("metadata");
    let witness = crate::stdio_open_probe::metadata_witness(
        parse_quote!(llmlang_native::#stat),
        parse_quote!(llmlang_native::#fstat),
    );
    fs::write(source.as_path(), format!("{witness}\nfn main() {{ check_metadata_writes(); }}"))?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    run_build_tool(Command::new(rustc)
        .args(["--edition=2021", "--target", "x86_64-unknown-linux-gnu", "-C", optimization])
        .arg("--extern")
        .arg(format!("llmlang_native={}", archive.display()))
        .arg(source)
        .arg("-o")
        .arg(&executable))?;
    let observed = Command::new(executable).current_dir(sandbox.path()).output()?;
    assert!(observed.status.success(), "{optimization}: {}", String::from_utf8_lossy(&observed.stderr));
    Ok(())
}

/// Restore the raw provider, publish the ordinary transfers and observe both native forms.
fn exercise_io(
    archive: &Path,
    version: &str,
    target: &syn::Ident,
    io: &BTreeMap<String, IoAdapter>,
    transfer_provider: &Program,
    premises: &BTreeMap<String, ByteTransferPremise>,
) -> Result<()> {
    let directory = crate::tests::private_state_directory();
    let mut server = Server::open_with_store(directory.path(), crate::StateStore::File)?;
    assert!(server.state.snapshots.is_empty());
    let restored = server.call("import_package", json!({"path": archive}))?;
    assert_eq!(restored["package_name"], BUILTIN);
    assert_eq!(restored["version_hash"], version);
    assert_eq!(restored["imports"], json!({}));
    let restored_rows = &server.state.snapshots[&unified_key(BUILTIN)].tables["functions"];
    let (builtin_impl, syscall) = restored_rows.iter()
        .find(|(_, row)| row["canonical_body"]["body"]["result"] == "i64")
        .ok_or_else(|| validation("missing restored raw I64 wrapper"))?;
    let builtin_impl = builtin_impl.clone();
    let comparison_directory = crate::tests::private_state_directory();
    let mut comparison_server = Server::open_with_store(comparison_directory.path(), crate::StateStore::File)?;
    comparison_server.call("import_package", json!({"path": archive}))?;
    let dependent = dependent_tail::comparison(
        &mut comparison_server, transfer_provider, version, &builtin_impl, io, premises,
    )?;
    let named = &syscall["named_text"];
    assert_eq!(named["version"], 1);
    assert_eq!(named["text"], "{ builtin__syscall(number, arg0, arg1, arg2, arg3, arg4, arg5) }");
    assert_eq!(
        named["primitive_reference"],
        syscall["canonical_body"]["body"]["statements"][0]["value"]["reference"],
    );


    for stale in [
        // Previous AbiResult and first I64 conformance publications.
        "9f1f194d19b5acc849bc022326bd5ff6210c6e05c0633f99658793235d217264",
        "4b12494b9878ad77abb56989314b1537063173777c535650a682b319d376eeb9",
    ] {
        let wrong = server.call("build_package", json!({
            "package_name": BUILTIN, "target": "linux-x86_64",
            "expected_version_hash": stale, "expected_imports": {},
        })).unwrap_err();
        assert_eq!(wrong.code, "MissingDependency", "{wrong}");
    }
    let built = server.call("build_package", json!({
        "package_name": BUILTIN, "target": "linux-x86_64",
        "expected_version_hash": version, "expected_imports": {},
    }))?;
    assert_eq!(built["exports"]["builtin.syscall"], target.to_string());
    assert_eq!(built["build_inputs"]["version_hash"], version);
    let replay = json!({
        "package_name": BUILTIN, "target": "linux-x86_64",
        "expected_build_inputs": built["build_inputs"],
    });
    let rebuilt = server.call("build_package", replay.clone())?;
    assert_eq!(rebuilt["build_inputs"], built["build_inputs"]);
    let mut stale_receipt = replay;
    stale_receipt["expected_build_inputs"]["version_hash"] =
        json!("4b12494b9878ad77abb56989314b1537063173777c535650a682b319d376eeb9");
    let refused = server.call("build_package", stale_receipt).unwrap_err();
    assert_eq!(refused.code, "MissingDependency", "{refused}");
    assert!(refused.message.contains("recorded build inputs differ"), "{refused}");
    let artifact = built["artifact"].as_str().ok_or_else(|| validation("missing builtin artifact"))?;
    let (workspace, revision) = stage_reviewed_transfers(&mut server, version)?;
    drop(server);
    let mut server = Server::open_with_store(directory.path(), crate::StateStore::File)?;
    let staged = server.workspace(&workspace)?;
    assert_eq!(staged.revision, revision);
    let linked = server.combined_package(&staged.program)?;
    server.validate_sources(&staged.program, &linked)?;
    let functions = staged.program.tables["functions"].keys().cloned().collect::<BTreeSet<_>>();
    let reachable = functions.iter().map(String::as_str).collect();
    let missing = server.review_scoped_transfers(&staged.program, &linked, &reachable, &[])
        .expect_err("verification must require a primitive premise");
    assert!(missing.message.contains("requires the resolved syscall primitive premise"));
    let verified = server.call("verify_workspace", json!({"workspace_id": workspace, "expected_revision": revision}))?;
    assert_eq!(verified["report"]["ok"], true, "{verified}");
    let report = &verified["report"]["report"];
    assert_eq!(report["status"], "ASSUMPTIONS_RECORDED", "{verified}");
    let ordinary = report["ordinary_transfers"].as_object().expect("ordinary transfer evidence");
    let dependencies = verified["dependency_upgrade"]["checks"].as_array().expect("dependency checks");
    assert_eq!(ordinary.keys().cloned().collect::<BTreeSet<_>>(), functions);
    for evidence in ordinary.values() {
        assert_eq!(evidence["status"], "CONDITIONAL");
        let obligation = evidence["obligation_hash"].as_str().expect("primitive obligation identity");
        assert_eq!(linked.tables["verification_obligations"][obligation]["caller_impl_hash"], evidence["implementation_hash"]);
        assert_eq!(linked.tables["verification_obligations"][obligation]["callee_impl_hash"], builtin_impl);
        let dependency = dependencies.iter().find(|row| row["caller_impl_hash"] == evidence["implementation_hash"])
            .expect("dependency check for ordinary transfer");
        assert_eq!(dependency["assumptions"], json!([evidence["primitive_contract_hash"]]));
        if let Some(transfer) = evidence["correspondence"].get("conditional_transfer") {
            let checked = &dependency["loan_frame"];
            assert_eq!(checked["transfer"], *transfer);
            assert_eq!(checked["catalog_digest"], evidence["correspondence"]["catalog_digest"]);
            assert_eq!(checked["entry_loan"]["buffer_parameter"], transfer["buffer_parameter"]);
            assert_eq!(checked["entry_loan"]["extent_parameter"], transfer["count_parameter"]);
            assert_eq!(checked["transfer"]["successful_read_frame"].is_object(), transfer["requires_writable_buffer"]);
        }
        assert_eq!(dependency["implementation_proof"]["correspondence_query_hash"], evidence["correspondence"]["query_hash"]);
        assert!(!report["no_behavioral_obligations"].as_array().expect("unproved implementations")
            .contains(&evidence["implementation_hash"]));
    }
    let staged = server.workspace(&workspace)?;
    let selected = crate::publication::verification_members(&server, &staged.program, LINUX_X86_64, &reachable)?;
    let bindings = CallBindings {
        package_links: selected.links,
        dependent_bindings: selected.dependent_bindings,
        ..Default::default()
    };
    let exports = staged.program.tables["bindings"].values().map(|binding| {
        let interface = binding["interface_hash"].as_str().expect("selected interface");
        let name = staged.program.tables["interfaces"][interface]["name"].as_str().expect("interface name");
        let implementation = binding["impl_hash"].as_str().expect("selected implementation");
        (name.to_owned(), implementation.to_owned())
    }).collect::<BTreeMap<_, _>>();
    let emit = |bindings: &CallBindings| super::lower("syscalls", &linked, &exports, bindings, &BTreeMap::new(),
        LINUX_X86_64, None, None, None);
    let native = emit(&bindings)?;
    for implementation in &functions {
        let calls = &native.calls[implementation];
        assert_eq!(calls.len(), 1);
        let edge = calls.first().expect("ordinary transfer primitive edge");
        assert_eq!(edge.callee_impl_hash, builtin_impl);
    }
    let mut without_pins = bindings;
    for binding in without_pins.dependent_bindings.values_mut() {
        binding.provider_inputs_hash = None;
    }
    let refused = emit(&without_pins).err().expect("native lowering accepted a missing provider pin");
    assert!(refused.message.contains("requires the reviewed primitive publication"), "{refused}");
    let native_read = syn::parse_str::<syn::Ident>(native.exports["syscalls.read"].as_str().expect("read symbol"))
        .map_err(validation)?;
    let native_write = syn::parse_str::<syn::Ident>(native.exports["syscalls.write"].as_str().expect("write symbol"))
        .map_err(validation)?;
    let native_close = syn::parse_str::<syn::Ident>(native.exports["syscalls.close"].as_str().expect("close symbol"))
        .map_err(validation)?;
    let native_fcntl = syn::parse_str::<syn::Ident>(native.exports["syscalls.fcntl"].as_str().expect("fcntl symbol"))
        .map_err(validation)?;
    let native_open = syn::parse_str::<syn::Ident>(native.exports["syscalls.open"].as_str().expect("open symbol"))
        .map_err(validation)?;
    let native_openat = syn::parse_str::<syn::Ident>(native.exports["syscalls.openat"].as_str().expect("openat symbol"))
        .map_err(validation)?;
    for name in ["close", "fcntl", "open", "openat"] {
        assert_eq!(ordinary[&exports[&format!("syscalls.{name}")]]["correspondence"]["conditional_descriptor"]["syscall"], name);
    }
    let mut invalid_address = linked.tables["functions"][&exports["syscalls.open"]]["canonical_body"].clone();
    invalid_address["body"]["statements"][0]["value"]["signature"]["abi_operands"][1] = json!({"kind": "word"});
    let refused = llmlang_spg::canonical_ast::encode_body(&invalid_address).unwrap_err();
    assert!(refused.to_string().contains("descriptor call differs from the exact prototype or operands"), "{refused}");
    invalid_address["body"]["result"] = json!("ScopedCString");
    invalid_address["body"]["statements"] = json!([{"kind": "return", "value": {"kind": "binding", "id": 0}}]);
    let refused = llmlang_spg::canonical_ast::encode_body(&invalid_address).unwrap_err();
    assert!(refused.to_string().contains("scoped CString requires an exact returning ABI call"), "{refused}");
    let native_source = native.source;
    let published = server.call("commit_workspace", json!({
        "workspace_id": workspace, "expected_revision": revision,
    }))?;
    let published_path = published["package_path"].as_str().expect("published syscall archive");
    let (published_program, _) = Server::load_snapshot(Path::new(published_path))?;
    assert_eq!(published_program.tables["functions"].keys().cloned().collect::<BTreeSet<_>>(), functions);
    let mut incomplete = published_program.package();
    incomplete.tables.get_mut("verification_obligations").expect("call obligations").clear();
    let refused = llmlang_spg::save(&directory.path().join("incomplete-transfers"), &incomplete,
        llmlang_spg::SaveOptions { write_text_dump: false }).unwrap_err();
    assert!(refused.to_string().contains("requires a pinned import and one primitive call obligation"), "{refused}");
    let mut substituted = published_program.clone();
    let implementation = &exports["syscalls.read"];
    let mut edge = native.calls[implementation].first().expect("published read primitive").clone();
    edge.binding.as_mut().expect("published primitive binding").provider_inputs_hash = Some("ff".repeat(32));
    let contract = substituted.tables["functions"][implementation]["provided_contract_hash"]
        .as_str().expect("published read contract");
    let (key, row) = crate::obligations::compatibility_row(
        &substituted.manifest, implementation, contract, &edge.required_contract_hash, &edge,
    )?;
    let obligations = substituted.tables.get_mut("verification_obligations").expect("call obligations");
    obligations.retain(|_, row| row["caller_impl_hash"] != implementation.as_str());
    obligations.insert(key, row);
    let substituted_path = directory.path().join("substituted-transfers");
    llmlang_spg::save(&substituted_path, &substituted.package(), llmlang_spg::SaveOptions { write_text_dump: false })
        .map_err(validation)?;
    crate::publication_storage::write_package_metadata(&substituted_path, &substituted)?;
    let cold_directory = crate::tests::private_state_directory();
    let mut cold = Server::open_with_store(cold_directory.path(), crate::StateStore::File)?;
    let import = json!({"path": published_path});
    let missing = cold.call("import_package", import.clone()).unwrap_err();
    assert_eq!(missing.code, "MissingDependency", "{missing}");
    cold.call("import_package", json!({"path": archive}))?;
    let refused = cold.call("import_package", json!({"path": substituted_path})).unwrap_err();
    assert!(refused.message.contains("call obligations disagree with the resolved source"), "{refused}");
    let loaded = cold.call("import_package", import)?;
    assert_eq!(loaded["version_hash"], published["version_hash"]);
    let expected_imports = json!({"builtin:native_package": version});
    assert_eq!(loaded["imports"], expected_imports);
    let built = cold.call("build_package", json!({
        "package_name": "syscalls", "target": "linux-x86_64",
        "expected_version_hash": loaded["version_hash"], "expected_imports": expected_imports,
    }))?;
    assert_eq!(built["exports"]["syscalls.read"], native_read.to_string());
    assert_eq!(built["exports"]["syscalls.write"], native_write.to_string());
    assert_eq!(built["exports"]["syscalls.close"], native_close.to_string());
    assert_eq!(built["exports"]["syscalls.fcntl"], native_fcntl.to_string());
    assert_eq!(built["exports"]["syscalls.open"], native_open.to_string());
    assert_eq!(built["exports"]["syscalls.openat"], native_openat.to_string());
    let close = &exports["syscalls.close"];
    let close_return = check_native_close_return(&native_source, &native_close, &builtin_impl)?;
    let (cleanup_source, caller_symbol, native_file_source) = check_file_cleanup_provider(&mut cold,
        loaded["version_hash"].as_str().expect("syscalls version"),
        close, &builtin_impl, &ordinary[close], &close_return, [archive, Path::new(published_path)], &native_source)?;
    let close_symbol = super::source_symbol(close);
    let IoAdapter { symbol: read, wrapper: read_wrapper, .. } = &io["read"];
    let IoAdapter { symbol: write, wrapper: write_wrapper, .. } = &io["write"];
    let dependent_source = &dependent.source;
    let [read_site, write_site] = dependent.sites.each_ref().map(|site| &site.query_hash);
    let source = directory.path().join("io-probe.rs");
    let output = directory.path().join("io-probe");
    let release = crate::native_record::resource_release_method(&syn::parse_quote!(fd));
    let driver = quote! {
        use std::io::{Read, Write};
        use std::net::Shutdown;
        use std::os::{fd::{AsRawFd, IntoRawFd}, unix::net::UnixStream};
        use llmlang_native::#target;

        mod resource_probe {
            pub(super) struct ResourceSlot { pub(super) fd: i32 }
            impl ResourceSlot { #release }
        }
        use resource_probe::ResourceSlot;

        fn main() {
            let (adapter, mut peer) = UnixStream::pair().unwrap();
            let deadline = Some(std::time::Duration::from_secs(2));
            adapter.set_read_timeout(deadline).unwrap();
            peer.set_read_timeout(deadline).unwrap();
            let fd = adapter.as_raw_fd() as usize;
            let sent = b"\x00LLMLang\xff";
            assert_eq!(unsafe { #write(fd, sent.as_ptr() as usize, sent.len()) }, sent.len() as i64);
            let mut received = [0; 9];
            peer.read_exact(&mut received).unwrap();
            assert_eq!(&received, sent);

            peer.write_all(b"\xffread\x00").unwrap();
            peer.shutdown(Shutdown::Write).unwrap();
            let mut buffer = [0xcc; 8];
            assert_eq!(unsafe { #read(fd, buffer.as_mut_ptr() as usize, buffer.len()) }, 6);
            assert_eq!(&buffer, b"\xffread\x00\xcc\xcc");
            assert_eq!(unsafe { #read(fd, buffer.as_mut_ptr() as usize, buffer.len()) }, 0);
            assert_eq!(&buffer, b"\xffread\x00\xcc\xcc");
            assert_eq!(unsafe { #write(u32::MAX as usize, sent.as_ptr() as usize, sent.len()) }, -9);
            assert_eq!(unsafe { #read(u32::MAX as usize, buffer.as_mut_ptr() as usize, buffer.len()) }, -9);
            assert_eq!(&buffer, b"\xffread\x00\xcc\xcc");

            let (workspace, mut peer) = UnixStream::pair().unwrap();
            workspace.set_read_timeout(deadline).unwrap();
            peer.set_read_timeout(deadline).unwrap();
            let fd = workspace.as_raw_fd() as u32;
            assert_eq!(ordinary_workspace::#native_write(fd, b"write", 3).unwrap(), 3);
            let mut received = [0; 3];
            peer.read_exact(&mut received).unwrap();
            assert_eq!(&received, b"wri");
            peer.write_all(b"ok").unwrap();
            peer.shutdown(Shutdown::Write).unwrap();
            let mut buffer = [0xcc; 4];
            assert_eq!(ordinary_workspace::#native_read(fd, &mut buffer, 3).unwrap(), 2);
            assert_eq!(&buffer, b"ok\xcc\xcc");
            assert_eq!(ordinary_workspace::#native_read(fd, &mut buffer, 3).unwrap(), 0);
            assert_eq!(ordinary_workspace::#native_write(u32::MAX, b"write", 3).unwrap(), -9);
            assert_eq!(ordinary_workspace::#native_read(u32::MAX, &mut buffer, 3).unwrap(), -9);
            assert_eq!(&buffer, b"ok\xcc\xcc");
            assert!(std::panic::catch_unwind(|| ordinary_workspace::#native_write(fd, b"w", 2)).is_err());

            let (descriptor, mut peer) = UnixStream::pair().unwrap();
            peer.set_read_timeout(deadline).unwrap();
            let descriptor = descriptor.into_raw_fd() as u32;
            let flags = ordinary_workspace::#native_fcntl(descriptor, 3, 0).unwrap();
            assert!(flags >= 0);
            assert_eq!(flags & 3, 2);
            assert_eq!(ordinary_workspace::#native_close(descriptor).unwrap(), 0);
            assert_eq!(peer.read(&mut [0; 1]).unwrap(), 0);
            assert_eq!(ordinary_workspace::#native_fcntl(descriptor, 3, 0).unwrap(), -9);
            assert_eq!(ordinary_workspace::#native_close(u32::MAX).unwrap(), -9);

            let (descriptor, mut peer) = UnixStream::pair().unwrap();
            peer.set_read_timeout(deadline).unwrap();
            let mut resource = ResourceSlot { fd: descriptor.into_raw_fd() };
            let fd = resource.fd;
            assert_eq!(resource.__llmlang_resource_release(|value| {
                assert_eq!(value, fd);
                ordinary_workspace::#native_close(value as u32).unwrap() as isize
            }), 0);
            assert_eq!(resource.fd, -1);
            assert_eq!(peer.read(&mut [0; 1]).unwrap(), 0);
            assert_eq!(resource.__llmlang_resource_release(|_| panic!("vacant descriptor was released")), 0);
            let mut simulated = ResourceSlot { fd: 7 };
            assert_eq!(simulated.__llmlang_resource_release(|value| { assert_eq!(value, 7); -4 }), -4);
            assert_eq!(simulated.fd, -1);
            assert_eq!(simulated.__llmlang_resource_release(|_| panic!("failed release was retried")), 0);

            let (descriptor, mut peer) = UnixStream::pair().unwrap();
            peer.set_read_timeout(deadline).unwrap();
            let descriptor = descriptor.into_raw_fd();
            let mut resource = checked_cleanup::acquire(descriptor).unwrap();
            assert_eq!(resource.__llmlang_resource_get(), descriptor);
            assert_eq!(checked_cleanup::#caller_symbol(&mut resource), Ok(()));
            assert_eq!(resource.__llmlang_resource_get(), -1);
            assert_eq!(peer.read(&mut [0; 1]).unwrap(), 0);
            assert_eq!(checked_cleanup::#caller_symbol(&mut resource), Ok(()));
            // A real EBADF in the raw result is discarded by the checked cleanup.
            assert_eq!(ordinary_workspace::#native_fcntl(descriptor as u32, 3, 0).unwrap(), -9);
            let mut already_closed = checked_cleanup::acquire(descriptor).unwrap();
            assert_eq!(checked_cleanup::#caller_symbol(&mut already_closed), Ok(()));
            assert_eq!(already_closed.__llmlang_resource_get(), -1);

            checked_cleanup::check_language_failure();

            let (descriptor, mut peer) = UnixStream::pair().unwrap();
            peer.set_read_timeout(deadline).unwrap();
            let fd = descriptor.into_raw_fd();
            {
                let file = native_file::acquire(fd).unwrap();
                assert_eq!(file.__llmlang_resource_get(), fd);
                assert!(ordinary_workspace::#native_fcntl(fd as u32, 3, 0).unwrap() >= 0);
            }
            assert_eq!(peer.read(&mut [0; 1]).unwrap(), 0);
            assert_eq!(ordinary_workspace::#native_fcntl(fd as u32, 3, 0).unwrap(), -9);
            // Automatic cleanup discards a returned EBADF just as explicit cleanup does.
            drop(native_file::acquire(fd).unwrap());
            native_file::check_stdio();
            native_file::check_file_read();
            native_file::check_owned_close();

            let root = c"fixture";
            let leaf = c"payload";
            let path = c"fixture/payload";
            let directory = ordinary_workspace::#native_open(root, 0o200000, 0).unwrap();
            assert!(directory >= 0);
            let local = ordinary_workspace::#native_openat(directory as i32, leaf, 0, 0).unwrap();
            let cwd = ordinary_workspace::#native_openat(-100, path, 0, 0).unwrap();
            let direct = ordinary_workspace::#native_open(path, 0, 0).unwrap();
            for descriptor in [local, cwd, direct] {
                assert!(descriptor >= 0);
                let mut bytes = [0; 5];
                assert_eq!(ordinary_workspace::#native_read(descriptor as u32, &mut bytes, 5).unwrap(), 5);
                assert_eq!(&bytes, b"exact");
                assert_eq!(ordinary_workspace::#native_close(descriptor as u32).unwrap(), 0);
            }
            assert_eq!(ordinary_workspace::#native_open(c"fixture/missing", 0, 0).unwrap(), -2);
            assert_eq!(ordinary_workspace::#native_openat(-1, leaf, 0, 0).unwrap(), -9);
            assert_eq!(ordinary_workspace::#native_close(directory as u32).unwrap(), 0);

            let (selected, mut peer) = UnixStream::pair().unwrap();
            selected.set_read_timeout(deadline).unwrap();
            peer.set_read_timeout(deadline).unwrap();
            let fd = selected.as_raw_fd() as u32;
            let outgoing = b"\x00data\xff!!";
            let mut buffer = [0xcc; 8];
            let mut observations = Vec::new();
            let mut observe = |buffer: &mut [u8; 8], requested, pick_read, fd| {
                let before = if pick_read { *buffer } else { *outgoing };
                let result = transfer(buffer, outgoing, requested, pick_read, fd).unwrap();
                let after = if pick_read { *buffer } else { *outgoing };
                let query_hash = if pick_read { #read_site } else { #write_site };
                observations.push(format!(
                    "{{\"query_hash\":{query_hash:?},\"requested\":{requested},\"result\":{result},\"before\":{before:?},\"after\":{after:?}}}"
                ));
            };
            observe(&mut buffer, 6, false, fd);
            let mut received = [0; 6];
            peer.read_exact(&mut received).unwrap();
            assert_eq!(&received, &outgoing[..6]);
            assert_eq!(buffer, [0xcc; 8]);
            peer.write_all(b"short!").unwrap();
            peer.shutdown(Shutdown::Write).unwrap();
            observe(&mut buffer, 8, true, fd);
            assert_eq!(&buffer, b"short!\xcc\xcc");
            observe(&mut buffer, 8, true, fd);
            observe(&mut buffer, 8, true, u32::MAX);
            observe(&mut buffer, 8, false, u32::MAX);
            assert_eq!(&buffer, b"short!\xcc\xcc");
            println!("[{}]", observations.join(","));
        }
    };
    let close_import = quote! { use super::{#native_close as #close_symbol, I32, LlmlangError}; };
    fs::write(&source, format!(
        "{read_wrapper}\n{write_wrapper}\n{dependent_source}\nmod ordinary_workspace {{\n{native_source}\n\
         pub(super) mod checked_cleanup {{\n{close_import}\n{cleanup_source}\n}}\n}}\n\
         use ordinary_workspace::checked_cleanup;\nmod native_file {{\n{native_file_source}\n}}\n{driver}"
    ))?;
    fs::create_dir(directory.path().join("fixture"))?;
    fs::write(directory.path().join("fixture/payload"), b"exact")?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for opt in ["opt-level=0", "opt-level=3"] {
        run_build_tool(Command::new(&rustc).args([
            "--edition=2021", "--target", "x86_64-unknown-linux-gnu", "-C", opt,
            "--extern", &format!("llmlang_native={artifact}"),
        ]).arg(&source).arg("-o").arg(&output))?;
        let observed = Command::new(&output).current_dir(directory.path()).output()?;
        assert!(observed.status.success(), "{opt}: {}", String::from_utf8_lossy(&observed.stderr));
        dependent.check_trace(&observed.stdout)?;
    }
    Ok(())
}

/// Check that the exact emitted close body can return only through the I64 status channel.
fn check_native_close_return(source: &str, close: &syn::Ident, builtin: &str) -> Result<String> {
    use crate::native_resource::affine::checked_release::check_close_status;
    let file = syn::parse_file(source).map_err(validation)?;
    let mut selected = file.items.iter().filter_map(|item| match item {
        syn::Item::Fn(function) if function.sig.ident == *close => Some(function),
        _ => None,
    });
    let function = selected.next().ok_or_else(|| validation("missing emitted close provider"))?;
    if selected.next().is_some() {
        return Err(validation("multiple emitted close providers"));
    }
    let body = &function.block;
    let checked = check_close_status(body, builtin)?;
    let checked_failure = syn::parse_quote!({
        if fd == 0 { return core::result::Result::Err(LlmlangError::InvalidInput); }
        #body
    });
    assert!(check_close_status(&checked_failure, builtin).is_err());
    assert!(check_close_status(body, &"ff".repeat(32)).is_err());
    Ok(checked)
}

/// Replay the shipped cleanup shape against the cold ordinary close provider.
fn check_file_cleanup_provider(
    server: &mut Server, version: &str, close: &str, builtin: &str, expected: &Value, close_return: &str,
    dependencies: [&Path; 2], ordinary_source: &str,
) -> Result<(String, syn::Ident, String)> {
    let workspace = server.call("create_package", json!({
        "name": "stdlib", "unified": true, "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
    }))?;
    let id = &workspace["workspace_id"];
    let import = |version: &str| json!({"op": "put_import", "library": "syscalls", "type": "native_package", "version": version});
    let variants = ["ReadOnly", "WriteOnly", "ReadWrite"].map(|name| json!({"name": name, "payload": []}));
    let prepared = server.call("apply_change_set", json!({
        "workspace_id": id, "expected_revision": workspace["revision"], "idempotency_key": "cleanup-enum",
        "operations": [
            import(version),
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "put_interface", "id": "close", "name": "syscalls.close", "signature": "(fd: U32) -> I64",
                "public_contract": {"local": "plain"}},
            {"op": "put_enum", "id": "access", "name": "stdlib.FileAccess", "copy_policy": "copyable",
                "variants": variants},
        ],
    }))?;
    let file = server.call("apply_change_set", json!({
        "workspace_id": id, "expected_revision": prepared["revision"], "idempotency_key": "cleanup-record",
        "operations": [{"op": "put_structure", "id": "File", "name": "stdlib.File", "parents": [],
            "copy_policy": "forbidden", "cleanup": "dispose", "resource": {"field": "fd", "profile": "linux_file_descriptor"},
            "fields": [{"name": "fd", "type": "I32"}, {"name": "access", "type": {
                "constant_hash": prepared["identities"]["access"]
            }}]}],
    }))?;
    let pin = file["identities"]["File"].as_str().expect("File declaration identity");
    let layout = server.call("apply_change_set", json!({
        "workspace_id": id, "expected_revision": file["revision"], "idempotency_key": "cleanup-layout",
        "operations": [
            {"op": "put_structure_layout", "id": "layout", "structure": pin,
                "target_abi_profile": {"abi": "linux-x86_64-sysv", "version": 1}, "fields": []},
            {"op": "put_structure_type", "id": "record_type", "layout": {"local": "layout"}},
        ],
    }))?;
    let signature = format!(r#"safe (self: {{"borrow":"exclusive","type":{{"struct_impl_hash":"{pin}"}}}}) -> Unit"#);
    let body = "{ let _ = resource::release(self, |fd| unsafe { syscalls::close(fd) }); }";
    let proposal = |source: &str| json!({"op": "put_function", "id": "dispose", "signature": signature,
        "canonical_body": source, "provided_contract": prepared["identities"]["plain"], "arch": "x86_64", "os": "linux"});
    let request = |revision: &Value, key: &str, operations: Vec<Value>| json!({
        "workspace_id": id, "expected_revision": revision, "idempotency_key": key, "operations": operations,
    });
    let unbound = server.call("apply_change_set", request(&layout["revision"], "cleanup-unbound", vec![proposal(body)]))?;
    let pending = server.call("verify_workspace", json!({"workspace_id": id, "expected_revision": unbound["revision"]}))?;
    assert_eq!(pending["report"]["ok"], false, "{pending}");
    assert_eq!(pending["report"]["message"], "File release publication requires its checked associated binding");
    let staged = server.call("apply_change_set", request(&unbound["revision"], "cleanup-exact", vec![
        json!({"op": "bind_structure_type", "name": "stdlib.File",
            "target_abi_profile": {"abi": "linux-x86_64-sysv", "version": 1},
            "chosen_type": layout["identities"]["record_type"], "expected_type": null}),
        json!({"op": "put_interface", "id": "dispose_interface", "name": "stdlib.File.dispose",
            "signature": signature, "public_contract": prepared["identities"]["plain"]}),
        json!({"op": "bind", "interface": {"local": "dispose_interface"}, "implementation": unbound["identities"]["dispose"],
            "expected_implementation": null, "arch": "x86_64", "os": "linux"}),
    ]))?;
    let revision = &staged["revision"];
    let cleanup = unbound["identities"]["dispose"].as_str().expect("cleanup identity");
    let verify = server.call("verify_workspace", json!({"workspace_id": id, "expected_revision": revision}))?;
    assert_eq!(verify["report"]["ok"], true, "{verify}");
    assert_eq!(verify["report"]["report"]["file_cleanup_native_source"], "CHECKED");
    let report = &verify["report"]["report"]["file_cleanup"][cleanup];
    assert_eq!(report["status"], "STAGED", "{report}");
    let selection = &report["selected_cleanup"];
    assert_eq!(selection["interface_hash"], staged["identities"]["dispose_interface"]);
    assert_eq!(selection["impl_hash"], cleanup);
    assert_eq!(selection["type_hash"], layout["identities"]["record_type"]);
    assert_eq!(selection["layout_hash"], layout["identities"]["layout"]);
    assert_eq!(report["ownership"]["status"], "CHECKED_HELPER");
    assert_eq!(report["ownership"]["record_impl_hash"], pin);
    let candidate = &report["canonical_candidate"];
    assert_eq!(candidate["canonical_body"]["body"], json!({
        "kind": "file_release",
        "receiver": {"parameter": 0, "mode": "exclusive", "record_impl_hash": pin},
        "field": "fd",
        "close": report["required_release"],
        "close_result": "discard",
    }));
    assert_eq!(report["ownership"]["consumes_before_callback"], true);
    assert_eq!(report["ownership"]["transitions"], json!([
        {"entry": "vacant", "exit": "vacant", "close_attempts": 0, "result": "zero"},
        {"entry": "owned", "exit": "vacant", "close_attempts": 1, "result": "callback_result"},
    ]));
    let provider = &report["provider"];
    assert_eq!(provider["status"], "CONDITIONAL", "{report}");
    assert_eq!(provider["caller_body_hash"], candidate["body_hash"]);
    assert_eq!(provider["caller_impl_hash"], candidate["impl_hash"]);
    assert_eq!(provider["release"]["callee_impl_hash"], close);
    assert_eq!(provider["primitive_call"]["callee_impl_hash"], builtin);
    let call = &provider["call_compatibility"];
    assert_eq!(call["status"], "CHECKED_CONDITIONAL");
    let row = &call["row"];
    assert_eq!(row["kind"], "call_compatibility");
    assert_eq!(row["caller_impl_hash"], candidate["impl_hash"]);
    assert_eq!(row["callee_impl_hash"], close);
    assert_eq!(row["caller_required_contract_hash"], prepared["identities"]["plain"]);
    assert_eq!(row["obligation_hash"], call["obligation_hash"]);
    let query = &call["query"];
    assert_eq!(query["obligation"], *row);
    assert_eq!(query["close_rust_return_check"], close_return);
    assert_eq!(query["paths"], json!([
        {"entry": "vacant", "exit": "vacant", "descriptor_argument": null,
            "close_attempts": 0, "raw_status": null, "checked_result": "Ok(Unit)"},
        {"entry": "owned", "exit": "vacant", "descriptor_argument": [0, 2147483647],
            "close_attempts": 1, "raw_status": "success", "checked_result": "Ok(Unit)"},
        {"entry": "owned", "exit": "vacant", "descriptor_argument": [0, 2147483647],
            "close_attempts": 1, "raw_status": "errno", "checked_result": "Ok(Unit)"},
    ]));
    let binding = &provider["release"]["binding"];
    assert_eq!(binding["interface"]["version_hash"], version);
    assert_eq!(provider["checked_close_return"], json!({
        "if_raw_returns": "Ok(I64)", "body_check_hash": close_return,
    }));
    let rust = &provider["rust_comparison"];
    assert_eq!(rust["status"], "CHECKED_RUST_COMPARISON");
    assert_eq!(rust["caller_impl_hash"], candidate["impl_hash"]);
    assert_eq!(rust["record_impl_hash"], pin);
    assert_eq!(rust["ownership_query_hash"], report["ownership"]["query_hash"]);
    assert_eq!(rust["release"], provider["release"]);
    let evidence = &provider["provider_evidence"];
    assert_eq!(query["close_query"], evidence["query_hash"]);
    assert_eq!(query["close_catalog"], evidence["correspondence"]["catalog_digest"]);
    assert_eq!(query["primitive_contract"], evidence["primitive_contract_hash"]);
    for field in ["obligation_hash", "primitive_contract_hash", "correspondence"] {
        assert_eq!(evidence[field], expected[field]);
    }
    let renamed = server.call("apply_change_set", request(revision, "cleanup-renamed", vec![
        proposal(&body.replace("|fd|", "|handle|").replace("close(fd)", "close(handle)")),
    ]))?;
    assert_eq!(renamed["identities"]["dispose"], cleanup);
    assert_eq!(renamed["diagnostics"][0]["candidates"][0]["exact_identity"], true);
    let revision = &renamed["revision"];
    let replay = server.call("verify_workspace", json!({"workspace_id": id, "expected_revision": revision}))?;
    assert_eq!(replay["report"]["ok"], true);
    assert_eq!(replay["report"]["report"]["file_cleanup"][cleanup]["canonical_candidate"], *candidate);
    assert!(candidate["named_text"]["text"].as_str().unwrap().contains("| fd |"));
    let stale = server.call("apply_change_set", request(revision, "cleanup-unavailable", vec![
        import(&"ff".repeat(32)),
    ])).unwrap_err();
    assert_eq!(stale.code, "MissingDependency", "{stale}");
    let replacement = |fields: Value| vec![
        json!({"op": "put_structure", "id": "replacement", "name": "stdlib.File", "parents": [],
            "copy_policy": "forbidden", "cleanup": "dispose", "resource": {"field": "fd", "profile": "linux_file_descriptor"},
            "fields": [{"name": "fd", "type": "I32"}, {"name": "access", "type": {
                "constant_hash": prepared["identities"]["access"]
            }}, {"name": "tag", "type": "U32"}]}),
        json!({"op": "put_structure_layout", "id": "replacement_layout", "structure": {"local": "replacement"},
            "target_abi_profile": {"abi": "linux-x86_64-sysv", "version": 1}, "fields": fields}),
        json!({"op": "put_structure_type", "id": "replacement_type", "layout": {"local": "replacement_layout"}}),
        json!({"op": "bind_structure_type", "name": "stdlib.File",
            "target_abi_profile": {"abi": "linux-x86_64-sysv", "version": 1},
            "chosen_type": {"local": "replacement_type"}, "expected_type": layout["identities"]["record_type"]}),
    ];
    let different_layout = server.call("apply_change_set", request(revision, "cleanup-replace-selected-type",
        replacement(json!([])))).unwrap_err();
    assert!(different_layout.message.contains("requires its selected structure revision"), "{different_layout}");
    let network_layout = server.call("apply_change_set", request(revision, "cleanup-replace-byte-order",
        replacement(json!([{"name": "tag", "options": [{"byte_order": "be"}]}])))).unwrap_err();
    assert!(network_layout.message.contains("requires a flat host-order layout"), "{network_layout}");
    let strengthened = server.call("apply_change_set", request(revision, "cleanup-strengthened-contract", vec![
        json!({"op": "put_contract", "id": "stronger", "rules": [{"kind": "ensures", "predicate": "false"}]}),
        {
            let mut operation = proposal(body);
            operation["provided_contract"] = json!({"local": "stronger"});
            operation
        },
    ])).unwrap_err();
    let stronger = &strengthened.verification.expect("strengthened cleanup diagnostic")["file_cleanup"]["provider"]["call_compatibility"];
    assert_eq!(stronger["status"], "UNCHECKED");
    assert_ne!(stronger["obligation_hash"], call["obligation_hash"]);
    assert!(stronger.get("query_hash").is_none());
    let wrong = server.call("apply_change_set", request(revision, "cleanup-wrong-operation", vec![
        proposal(&body.replace("syscalls::close", "syscalls::fcntl")),
    ])).unwrap_err();
    assert!(wrong.message.contains("single exact syscalls.close call"), "{wrong}");
    assert!(wrong.verification.is_none());
    let async_callback = server.call("apply_change_set", request(revision, "cleanup-async", vec![
        proposal(&body.replace("|fd|", "async |fd|")),
    ])).unwrap_err();
    assert!(async_callback.message.contains("exact unmodified release callback"), "{async_callback}");
    assert!(async_callback.verification.is_none());
    assert!(server.active_unified("stdlib")?.is_none());
    let workspace = server.workspace(id.as_str().expect("workspace id"))?;
    assert_eq!(workspace.revision, revision.as_u64().expect("cleanup revision"));
    let obligation_id = row["obligation_hash"].as_str().expect("cleanup obligation identity");
    assert_eq!(workspace.program.tables["verification_obligations"][obligation_id], *row);
    let mut tampered = workspace.program.clone();
    let rows = tampered.tables.get_mut("verification_obligations").expect("verification table");
    let mut changed = rows.remove(obligation_id).expect("staged cleanup obligation");
    changed.as_object_mut().expect("obligation row").remove("obligation_hash");
    changed["verification_context_hash"] = json!("ff".repeat(32));
    let changed_id = crate::hash(&("llmlang-verification-obligation/v1", &changed))?;
    changed["obligation_hash"] = json!(changed_id);
    rows.insert(changed_id, changed);
    let rejected = server.validate(&tampered).err().expect("re-keyed obligation must be rejected");
    assert!(rejected.message.contains("call obligations disagree with the resolved source"), "{rejected}");
    let mut linked_tampered = server.combined_package(&tampered)?;
    let rejected = server.native_output_for(&tampered, &mut linked_tampered, LINUX_X86_64, false,
        crate::RuntimeProfile::Auto, None, None).err().expect("native File cleanup must reject stale evidence");
    assert!(rejected.message.contains("differs from its exact stored obligation"), "{rejected}");
    let package = workspace.program.package();
    let file_layout = crate::native_resource::stdio_shape::selected_file_layout(&package,
        Server::unified_version_hash(&workspace.program)?, "stdlib.File", LINUX_X86_64)?;
    assert_eq!(file_layout.declaration_hash(), pin);
    assert_eq!(file_layout.type_hash().map_err(validation)?, layout["identities"]["record_type"]);
    assert_eq!(file_layout.geometry().field_offsets, [0, 4]);
    assert_eq!(file_layout.geometry().size, 8);
    assert_eq!(file_layout.geometry().alignment, 4);
    let access = prepared["identities"]["access"].as_str().expect("File access enum identity");
    assert_eq!(rust["caller_impl_hash"], cleanup);
    let (source, symbol) = emit_file_cleanup_probe(&package, access, &file_layout, rust)?;
    let mut linked = server.combined_package(&workspace.program)?;
    let (native, _) = server.native_output_for(&workspace.program, &mut linked, LINUX_X86_64, false,
        crate::RuntimeProfile::Auto, None, None)?;
    assert_eq!(native.calls[cleanup].len(), 1);
    assert_eq!(native.calls[cleanup].first().expect("native File release call").callee_impl_hash, close);
    assert!(native.exports.get("stdlib.File.dispose").is_none());
    let operation = llmlang_spg::canonical_ast::file_release::FileRelease::from_body(&candidate["canonical_body"])
        .map_err(validation)?;
    let edge = native.calls[cleanup].first().expect("emitted close edge");
    for (original, replacement) in [
        (format!("llmlang_source_{cleanup} (self) ;"), "() ;".to_owned()),
        (format!("llmlang_source_{close} (fd as u32)"), format!("llmlang_source_{close} (0u32)")),
        ("std :: process :: abort () ;".to_owned(), "return ;".to_owned()),
        ("let _ = release (acquired) ? ;".to_owned(), "let _ = release (acquired) ;".to_owned()),
    ] {
        let changed = native.source.replacen(&original, &replacement, 1);
        assert_ne!(native.source, changed, "missing emitted mutation subject {original}");
        let changed = syn::parse_file(&changed).map_err(validation)?;
        let rejected = crate::native_resource::affine::checked_release::check_native(&changed, cleanup, &operation, edge)
            .expect_err("the emitted File cleanup mutation must be rejected");
        assert!(rejected.message.contains("differs from the checked owner, take and close path"), "{rejected}");
    }
    let published = server.call("commit_workspace", json!({"workspace_id": id, "expected_revision": revision}))?;
    let cold_root = crate::tests::private_state_directory();
    let mut cold = Server::open_with_store(cold_root.path(), crate::StateStore::File)?;
    let archive = json!({"path": published["package_path"]});
    let missing = cold.call("import_package", archive.clone()).unwrap_err();
    assert_eq!(missing.code, "MissingDependency", "{missing}");
    for path in dependencies {
        cold.call("import_package", json!({"path": path}))?;
    }
    let mut incomplete = tampered.package();
    incomplete.tables.get_mut("verification_obligations").expect("verification table")
        .retain(|_, row| row["caller_impl_hash"] != cleanup);
    let options = llmlang_spg::SaveOptions { write_text_dump: false };
    let missing = llmlang_spg::save(&cold_root.path().join("incomplete-file-release"), &incomplete, options).unwrap_err();
    assert!(missing.to_string().contains("requires its associated binding, pinned close import and one call obligation"), "{missing}");
    let substituted = cold_root.path().join("substituted-file-release");
    llmlang_spg::save(&substituted, &tampered.package(), options).map_err(validation)?;
    crate::publication_storage::write_package_metadata(&substituted, &tampered)?;
    let refused = cold.call("import_package", json!({"path": substituted})).unwrap_err();
    assert!(refused.message.contains("call obligations disagree with the resolved source"), "{refused}");
    assert!(cold.active_unified("stdlib")?.is_none());
    let restored = cold.call("import_package", archive)?;
    assert_eq!(restored["version_hash"], published["version_hash"]);
    assert_eq!(restored["imports"], json!({"syscalls:native_package": version}));
    let built = cold.call("build_package", json!({"package_name": "stdlib", "target": "linux-x86_64",
        "expected_version_hash": restored["version_hash"], "expected_imports": restored["imports"]}))?;
    assert!(Path::new(built["artifact"].as_str().expect("cold native artifact")).is_file());
    assert!(built["exports"].get("stdlib.File.dispose").is_none());
    let (_, program) = cold.active_unified("stdlib")?.expect("cold File cleanup publication");
    assert_eq!(program.tables["verification_obligations"][obligation_id], *row);
    let (restored_native, _) = cold.native_output_for(program, &mut cold.combined_package(program)?, LINUX_X86_64,
        false, crate::RuntimeProfile::Auto, None, None)?;
    assert_eq!(restored_native.source, native.source);
    assert_eq!(restored_native.calls, native.calls);
    let reopened = cold.call("open_workspace", json!({"package_name": "stdlib"}))?;
    let preview = cold.call("apply_change_set", json!({"workspace_id": reopened["workspace_id"],
        "expected_revision": reopened["revision"], "idempotency_key": "cleanup-reachability", "operations": [
        json!({"op": "put_import", "library": "file_probe", "type": "static_library_only"}),
        json!({"op": "put_function", "id": "with_file", "arch": "x86_64", "os": "linux",
            "signature": format!(r#"unsafe (file: {{"struct_impl_hash":"{pin}"}}) -> I32"#),
            "provided_contract": prepared["identities"]["plain"],
            "canonical_body": {"foreign": {"library": "file_probe", "type": "static_library_only",
                "symbol": "inspect_file", "callingConvention": "C"}}}),
        json!({"op": "put_function", "id": "scalar", "arch": "x86_64", "os": "linux",
            "signature": "() -> I32", "provided_contract": prepared["identities"]["plain"],
            "canonical_body": "{ return 0i32; }"}),
    ]}))?;
    let program = &cold.workspace(reopened["workspace_id"].as_str().expect("workspace id"))?.program;
    let walk = |name: &str| crate::publication::verification_members(&cold, program, LINUX_X86_64,
        &BTreeSet::from([preview["identities"][name].as_str().expect("reachability root")]));
    let reached = walk("with_file")?;
    let requirement: PackageCall = serde_json::from_value(report["required_release"].clone())?;
    let edge = (cleanup.to_owned(), requirement);
    assert_eq!(reached.links.get(&edge).map(String::as_str), Some(close));
    assert_eq!(reached.dependent_bindings[&edge].interface.version_hash, version);
    let unused = walk("scalar")?;
    assert!(!unused.links.contains_key(&edge));
    assert!(unused.providers.is_empty());
    let stdio = check_stdio_acquisition_cases(&mut cold, &reopened["workspace_id"], &preview["revision"], pin, access,
        &prepared["identities"]["plain"], version, dependencies)?;
    let (_, close_provider) = cold.active_unified("syscalls")?.expect("restored close publication");
    let publication_inputs = close_provider.publication_inputs()?;
    let linked_provider = cold.combined_package(close_provider)?;
    let reachable = BTreeSet::from([close, builtin]);
    let calls = BTreeMap::from([(close, vec![builtin])]);
    let boundaries = crate::primitive_contracts::resolve(&linked_provider, &reachable, &calls, LINUX_X86_64)?;
    let replayed = cold.review_scoped_transfers(close_provider, &linked_provider, &reachable, &boundaries.rows)?;
    let replayed = replayed.get(close).expect("replayed owned close provider");
    let close_probe = owned_close_probe::Inputs {
        reference: serde_json::from_value(report["required_release"].clone())?,
        selected: restored_native.calls[cleanup].first().expect("restored File release edge"),
        raw: restored_native.calls[close].first().expect("restored close primitive edge"),
        provider,
        replayed,
        publication_inputs: &publication_inputs,
        layout: &file_layout,
        selection,
        cleanup,
        cleanup_body: &operation,
    };
    let compiled = expose_file_acquire(&restored_native.source, pin, access, stdio, ordinary_source, close_probe)?;
    Ok((source, symbol, compiled))
}

struct StdioFixture {
    fcntl: String,
    return_hash: String,
    error: syn::Ident,
    error_definition: proc_macro2::TokenStream,
    acquisitions: Vec<syn::ItemFn>,
}

struct FileReadFixture {
    provider: syn::Ident,
    wrapper_hash: String,
    item: syn::ItemFn,
    outcome: syn::Ident,
    outcome_definition: proc_macro2::TokenStream,
}

/// Replay both historical standard-stream proposals against the cold exact fcntl publication.
fn check_stdio_acquisition_cases(
    server: &mut Server, workspace: &Value, revision: &Value, file: &str, access: &str,
    contract: &Value, version: &str, dependencies: [&Path; 2],
) -> Result<(StdioFixture, FileReadFixture)> {
    let (_, provider) = server.active_unified("syscalls")?.expect("cold descriptor publication");
    let catalog = Server::native_catalog(provider)?;
    let (_, fcntl) = catalog["syscalls.fcntl"].select(LINUX_X86_64, &provider.tables["functions"])?;
    let fcntl = fcntl.to_owned();
    let typed = provider.package().function_signature(&provider.tables["functions"][&fcntl]).map_err(validation)?.typed;
    let prototype = llmlang_spg::function_signature_text(&typed).map_err(validation)?;
    let variants = ["InvalidAccess", "PermissionDenied", "Interrupted", "StorageFull", "Unsupported", "Other", "WriteZero"]
        .map(|name| json!({"name": name, "payload": []}));
    let staged = server.call("apply_change_set", json!({"workspace_id": workspace, "expected_revision": revision,
        "idempotency_key": "acquisition-prototype", "operations": [
            {"op": "put_interface", "id": "fcntl", "name": "syscalls.fcntl", "signature": prototype,
                "public_contract": contract},
            {"op": "put_enum", "id": "io_error", "name": "stdlib.IoError", "copy_policy": "copyable", "variants": variants},
            {"op": "put_contract", "id": "unverified_acquisition", "rules": [{"kind": "ensures", "predicate": "false"}]},
        ]}))?;
    let diagnostic_contract = &staged["identities"]["unverified_acquisition"];
    let error = staged["identities"]["io_error"].as_str().expect("active IoError pin");
    let package = server.workspace(workspace.as_str().expect("workspace id"))?.program.package();
    let mut fixture = StdioFixture { fcntl, return_hash: String::new(), error: crate::native_constant::symbol(error),
        error_definition: crate::native_constant::emit(&package, error)?, acquisitions: Vec::new() };
    let archive = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/stdlib");
    let historical = llmlang_spg::load(&archive, crate::VERSIONS, llmlang_spg::LoadOptions::default()).map_err(validation)?;
    let mut operations = vec![
        json!({"op": "put_interface", "id": "fcntl", "name": "syscalls.fcntl", "signature": prototype, "public_contract": contract}),
        json!({"op": "put_enum", "id": "io_error", "name": "stdlib.IoError", "copy_policy": "copyable", "variants": variants}),
    ];
    for (fd, implementation) in [
        (0, "ec321dcc12dcdf629e856354e2145c2ecde1e96db20d6be3b00e836f736581a1"),
        (1, "4716a49894069082456fea7cfebe68a87fcb1781996dc5f88aae2b87011c48cb"),
    ] {
        let row = &historical.tables["functions"][implementation];
        let signature = historical.function_signature(row).map_err(validation)?.typed;
        let repin = |source: &str| source
            .replace("b696c03cf5606543546a390abcc5e9ae1c8aff95d2b5482c293ae75ba6c437ae", file)
            .replace("04b5a3a9134a00dd5838b21caa93d8ef8129f2d276a89344b0f35e4b0db2771b", access)
            .replace("1388b92c579697fab97647513904002f7b4e2e13f70940381f8bf22e67f228c7", error);
        let signature = repin(&llmlang_spg::function_signature_text(&signature).map_err(validation)?);
        let source = repin(row["canonical_body"].as_str().expect("historical stdio source"));
        let proposal = |source: &str| json!({"workspace_id": workspace, "expected_revision": staged["revision"],
            "idempotency_key": format!("acquire-{fd}"), "operations": [{"op": "put_function", "id": "acquire",
                "signature": signature, "canonical_body": source, "provided_contract": diagnostic_contract, "arch": "x86_64", "os": "linux"}]
        });
        let refused = server.call("apply_change_set", proposal(&source)).unwrap_err();
        let diagnostic = &refused.verification.expect("acquisition diagnostic")["file_acquisition"];
        assert_eq!(diagnostic["source"]["duplicate_operands"], json!([fd, 1030, 3]));
        let candidate: SemanticFunction = serde_json::from_value(diagnostic["canonical_candidate"].clone())?;
        candidate.validate().map_err(validation)?;
        let operation = llmlang_spg::canonical_ast::file_acquisition::FileAcquisition::from_body(&candidate.canonical_body)
            .map_err(validation)?;
        assert_eq!(operation.standard_descriptor, fd);
        assert_eq!(operation.record_impl_hash, file);
        assert_eq!(operation.access_constant_hash, access);
        assert_eq!(operation.error_constant_hash, error);
        assert_eq!(serde_json::to_value(operation.fcntl)?, diagnostic["required_fcntl"]);
        assert_eq!(diagnostic["provider"]["caller_impl_hash"], candidate.impl_hash);
        assert_eq!(diagnostic["provider"]["status"], "CONDITIONAL", "{diagnostic}");
        assert_eq!(diagnostic["provider"]["fcntl"]["callee_impl_hash"], fixture.fcntl);
        assert_eq!(diagnostic["provider"]["fcntl"]["binding"]["interface"]["version_hash"], version);
        assert_eq!(diagnostic["status"], "REQUIRES_EXECUTABLE_ADMISSION", "{diagnostic}");
        let ownership = &diagnostic["ownership"];
        assert_eq!(ownership["status"], "CHECKED_CONDITIONAL", "{diagnostic}");
        assert_eq!(ownership["record_impl_hash"], file);
        assert_eq!(ownership["fcntl_query_hash"], diagnostic["provider"]["query_hash"]);
        assert_eq!(ownership["cleanup"]["close"]["binding"]["interface"]["version_hash"], version);
        let mut query = ownership.clone();
        let query_hash = query.as_object_mut().expect("ownership evidence").remove("query_hash").expect("ownership query hash");
        assert_eq!(query_hash, crate::hash(&("llmlang-stdio-ownership-exits/v1", &diagnostic["source"], diagnostic_contract, &query))?);
        let paths = &ownership["paths"];
        assert_eq!(paths["duplicate_errno"], json!({
            "acquired": false, "flag_queries": 0, "dispose_attempts": 0, "returned_owner": false,
        }));
        for failure in ["flags_errno", "incompatible_access"] {
            assert_eq!(paths[failure], json!({
                "acquired": true, "flag_queries": 1, "dispose_attempts": 1, "returned_owner": false,
            }));
        }
        assert_eq!(paths["success"], json!({
            "acquired": true, "flag_queries": 1, "dispose_attempts": 0, "returned_owner": true,
        }));
        let native = &diagnostic["native"];
        assert_eq!(native["status"], "CHECKED_RUST_COMPARISON", "{diagnostic}");
        assert_eq!(native["ownership_query_hash"], ownership["query_hash"]);
        let return_hash = native["fcntl_return_hash"].as_str().expect("checked fcntl return");
        if fd == 0 {
            fixture.return_hash = return_hash.into();
        }
        assert_eq!(fixture.return_hash, return_hash);
        let rust_source = native["rust_source"].as_str().expect("checked stdio Rust source");
        fixture.acquisitions.push(syn::parse_str(rust_source).map_err(validation)?);
        for (from, to) in [
            ("duplicate as isize", "0 as isize".into()),
            ("__llmlang_resource_get () as u32 , 3u32", "__llmlang_resource_get () as u32 , 4u32".into()),
            ("Ok (Ok (stream))", format!("Ok (Err ({} :: InvalidAccess))", fixture.error)),
        ] {
            let altered = rust_source.replacen(from, &to, 1);
            assert_ne!(altered, rust_source, "missing mutation subject {from}");
            let altered = syn::parse_str(&altered).map_err(validation)?;
            assert!(crate::native_resource::affine::stdio_rust::check_item(&diagnostic["source"], &fixture.fcntl, &altered).is_err());
        }
        let mut stale = server.workspace(workspace.as_str().expect("workspace id"))?.program.clone();
        let obligation = ownership["cleanup"]["obligation_hash"].as_str().expect("checked File obligation");
        assert!(stale.tables.get_mut("verification_obligations").expect("obligation table").remove(obligation).is_some());
        let mut request = diagnostic.clone();
        request.as_object_mut().expect("acquisition request").remove("provider");
        request.as_object_mut().expect("acquisition request").remove("ownership");
        request.as_object_mut().expect("acquisition request").remove("native");
        request["status"] = json!("REQUIRES_OWNERSHIP_AND_LOWERING");
        let rejected = crate::native_resource::stdio_shape::with_acquisition_selection(server, &stale,
            crate::invalid("File acquisition requires checked ownership and native lowering")
                .with_verification(json!({"file_acquisition": request})));
        let rejected = &rejected.verification.expect("stale acquisition diagnostic")["file_acquisition"];
        assert_eq!(rejected["provider"]["status"], "CONDITIONAL", "{rejected}");
        assert_eq!(rejected["ownership"]["status"], "REJECTED", "{rejected}");
        assert!(rejected["ownership"]["message"].as_str().unwrap().contains("exact stored obligation"), "{rejected}");
        let changed = source.replacen(":: InvalidAccess", ":: Other", 1);
        assert_ne!(source, changed);
        let refused = server.call("apply_change_set", proposal(&changed)).unwrap_err();
        assert!(refused.message.contains("exact access initializer and error outcomes"), "{refused}");
        assert!(refused.verification.is_none());
        let name = if fd == 0 { "stdin" } else { "stdout" };
        let interface = format!("{name}_interface");
        operations.extend([
            json!({"op": "put_function", "id": name, "signature": signature, "canonical_body": source,
                "provided_contract": contract, "arch": "x86_64", "os": "linux"}),
            json!({"op": "put_interface", "id": interface, "name": format!("stdlib.io.{name}"),
                "signature": signature, "public_contract": contract}),
            json!({"op": "bind", "interface": {"local": interface}, "implementation": {"local": name},
                "expected_implementation": null, "arch": "x86_64", "os": "linux"}),
        ]);
    }
    let (read, read_prototypes, read_operations) = check_file_read_prefix(server, workspace, &staged["revision"], file, access, error, version, &historical)?;
    operations.extend(read_operations);
    check_cold_stdio_acquisition(server, read_prototypes, operations, dependencies, version, &historical)?;
    Ok((fixture, read))
}

/// Compare the source-level read claim with the exact cold transfer and reject a stale provider input.
fn check_file_read_prefix(server: &mut Server, workspace: &Value, revision: &Value, file: &str,
    access: &str, error: &str, version: &str, historical: &llmlang_spg::Package,
) -> Result<(FileReadFixture, Vec<Value>, Vec<Value>)> {
    let (_, provider) = server.active_unified("syscalls")?.expect("cold read publication");
    let catalog = Server::native_catalog(provider)?;
    let (_, read) = catalog["syscalls.read"].select(LINUX_X86_64, &provider.tables["functions"])?;
    let read = read.to_owned();
    let row = &provider.tables["functions"][&read];
    let prototype = provider.package().function_signature(row).map_err(validation)?;
    let prototype = llmlang_spg::function_signature_text(&prototype.typed).map_err(validation)?;
    let contract = row["provided_contract_hash"].clone();
    let (_, write) = catalog["syscalls.write"].select(LINUX_X86_64, &provider.tables["functions"])?;
    let write_row = &provider.tables["functions"][write];
    let write_prototype = provider.package().function_signature(write_row).map_err(validation)?;
    let write_prototype = llmlang_spg::function_signature_text(&write_prototype.typed).map_err(validation)?;
    let write_contract = write_row["provided_contract_hash"].clone();
    let archived_read = &historical.tables["functions"]["b128be45aa0496db2f3997e016f6f233849db009edcfa47c3a380fe94b7bcfcc"];
    let archived_signature = historical.function_signature(archived_read).map_err(validation)?;
    let archived_outcome = archived_signature.typed["result"]["result"][0]["constant_hash"].as_str().expect("archived ReadOutcome");
    let prototypes = vec![
        json!({"op": "put_enum", "id": "outcome", "name": "stdlib.ReadOutcome", "copy_policy": "copyable", "variants": [
            {"name": "Bytes", "payload": ["U64"]}, {"name": "Eof", "payload": []}, {"name": "EmptyRequest", "payload": []}
        ]}),
        json!({"op": "put_interface", "id": "read_interface", "name": "syscalls.read", "signature": prototype, "public_contract": contract}),
        json!({"op": "put_interface", "id": "write_interface", "name": "syscalls.write", "signature": write_prototype, "public_contract": write_contract}),
        json!({"op": "put_contract", "id": "prefix", "rules": [{"kind": "ensures", "predicate": "read_writes_prefix(dst)"}]}),
    ];
    let prepared = server.call("apply_change_set", json!({"workspace_id": workspace, "expected_revision": revision,
        "idempotency_key": "file-read-prefix-prototype", "operations": prototypes}))?;
    let outcome = prepared["identities"]["outcome"].as_str().expect("active ReadOutcome");
    let repin = |text: &str| text.replace("b696c03cf5606543546a390abcc5e9ae1c8aff95d2b5482c293ae75ba6c437ae", file)
        .replace("04b5a3a9134a00dd5838b21caa93d8ef8129f2d276a89344b0f35e4b0db2771b", access)
        .replace("1388b92c579697fab97647513904002f7b4e2e13f70940381f8bf22e67f228c7", error)
        .replace(archived_outcome, outcome);
    let signature = repin(&llmlang_spg::function_signature_text(&archived_signature.typed).map_err(validation)?);
    let source = repin(archived_read["canonical_body"].as_str().expect("archived File read"));
    let proposal = |source: &str, key: &str| json!({"workspace_id": workspace, "expected_revision": prepared["revision"],
        "idempotency_key": key, "operations": [{"op": "put_function", "id": "read", "signature": signature,
            "canonical_body": source, "provided_contract": prepared["identities"]["prefix"], "arch": "x86_64", "os": "linux"}]
    });
    let wrong_extent = source.replace("as U32 , dst , count", "as U32 , dst , 0");
    assert_ne!(wrong_extent, source);
    let rejected = server.call("apply_change_set", proposal(&wrong_extent, "file-read-wrong-extent")).unwrap_err();
    assert!(rejected.message.contains("exact resource and outcome branches"), "{rejected}");
    let staged = server.call("apply_change_set", proposal(&source, "file-read-checked-source"))?;
    let owner = &server.workspace(workspace.as_str().expect("read workspace"))?.program;
    let id = staged["identities"]["read"].as_str().expect("ordinary File read identity");
    let row = &owner.tables["functions"][id];
    let replay = crate::read_prefix::replay_staged(server, owner, id, row)?;
    let evidence = &replay.evidence;
    assert_eq!(evidence["status"], "CHECKED_CONDITIONAL", "{evidence}");
    let candidate = SemanticFunction::from_row(id, row).map_err(validation)?;
    let operation = llmlang_spg::canonical_ast::file_transfer::FileTransfer::from_body(&candidate.canonical_body).map_err(validation)?;
    assert_eq!(operation.record_impl_hash, file);
    assert_eq!(operation.outcome_constant_hash.as_deref(), Some(outcome));
    assert_eq!(operation.call.qualified_interface, "syscalls.read");
    assert_eq!(candidate.impl_hash, evidence["caller_impl_hash"]);
    assert_eq!(evidence["call"]["callee_impl_hash"], read);
    assert_eq!(evidence["call"]["binding"]["interface"]["version_hash"], version);
    assert_eq!(evidence["outcomes"]["errno"], "no_success_frame");
    let domain: crate::syscall_contracts::ByteCountResult = serde_json::from_value(
        evidence["provider_correspondence"]["conditional_transfer"]["result"].clone())?;
    assert_eq!(domain.read_prefix(8, 6), Some(0..6));
    assert_eq!(domain.read_prefix(8, 0), Some(0..0));
    assert_eq!(domain.read_prefix(8, 9), None);
    assert_eq!(domain.read_prefix(8, -9), None);
    let native = &replay.native;
    assert_eq!(native["status"], "CHECKED_RUST_COMPARISON", "{native}");
    assert_eq!(native["source_query_hash"], evidence["query_hash"]);
    assert_eq!(native["caller_impl_hash"], candidate.impl_hash);
    let rust = native["rust_source"].as_str().expect("checked File read Rust");
    let item = syn::parse_str(rust).map_err(validation)?;
    for (from, to) in [("dst , count", "dst , 0u64"), ("result as u64", "count"), (":: PermissionDenied", ":: Other")] {
        let changed = rust.replacen(from, to, 1);
        assert_ne!(rust, changed, "missing native mutation subject {from}");
        let changed = syn::parse_str(&changed).map_err(validation)?;
        assert!(crate::read_prefix::native_transfer::check_item(&operation, &read, &changed).is_err());
    }

    let outcome_definition = crate::native_constant::emit(&owner.package(), outcome)?;
    let archived_write = &historical.tables["functions"]["76aa5e88d18e07ff8ca9c2171c27413f339ed6b9533191f5e12bf5d8e8e35b34"];
    let write_signature = historical.function_signature(archived_write).map_err(validation)?;
    let write_signature = repin(&llmlang_spg::function_signature_text(&write_signature.typed).map_err(validation)?);
    let write_source = repin(archived_write["canonical_body"].as_str().expect("archived File write"));
    for (label, from, to) in [("extent", "as U32 , src , count", "as U32 , src , 0"),
        ("zero", ":: WriteZero", ":: Other")]
    {
        let changed = write_source.replace(from, to);
        assert_ne!(changed, write_source);
        let rejected = server.call("apply_change_set", json!({"workspace_id": workspace, "expected_revision": staged["revision"],
            "idempotency_key": format!("file-write-wrong-{label}"), "operations": [{"op": "put_function", "id": "write",
                "signature": write_signature, "canonical_body": changed, "provided_contract": write_contract,
                "arch": "x86_64", "os": "linux"}]})).unwrap_err();
        assert!(rejected.message.contains("changed its dependent operands or exit branches"), "{rejected}");
    }
    let operations = vec![
        json!({"op": "put_function", "id": "write", "signature": write_signature, "canonical_body": write_source,
            "provided_contract": write_contract, "arch": "x86_64", "os": "linux"}),
        json!({"op": "put_interface", "id": "file_write_interface", "name": "stdlib.io.write",
            "signature": write_signature, "public_contract": write_contract}),
        json!({"op": "bind", "interface": {"local": "file_write_interface"}, "implementation": {"local": "write"},
            "expected_implementation": null, "arch": "x86_64", "os": "linux"}),
        json!({"op": "put_function", "id": "read", "signature": signature, "canonical_body": source,
            "provided_contract": prepared["identities"]["prefix"], "arch": "x86_64", "os": "linux"}),
        json!({"op": "put_interface", "id": "file_read_interface", "name": "stdlib.io.read",
            "signature": signature, "public_contract": prepared["identities"]["prefix"]}),
        json!({"op": "bind", "interface": {"local": "file_read_interface"}, "implementation": {"local": "read"},
            "expected_implementation": null, "arch": "x86_64", "os": "linux"}),
    ];
    Ok((FileReadFixture { provider: super::source_symbol(&read), item,
        wrapper_hash: native["wrapper_hash"].as_str().expect("checked ordinary read wrapper").into(),
        outcome: crate::native_constant::symbol(outcome),
        outcome_definition }, prototypes, operations))
}

/// Publish ordinary stdio bindings and build them after restoring only exact archives.
fn check_cold_stdio_acquisition(server: &mut Server, prototypes: Vec<Value>, operations: Vec<Value>, dependencies: [&Path; 2],
    version: &str, historical: &llmlang_spg::Package,
) -> Result<()> {
    let workspace = server.call("open_workspace", json!({"package_name": "stdlib"}))?;
    let prepared = server.call("apply_change_set", json!({"workspace_id": workspace["workspace_id"],
        "expected_revision": workspace["revision"], "idempotency_key": "ordinary-file-read-prototypes", "operations": prototypes}))?;
    let staged = server.call("apply_change_set", json!({"workspace_id": workspace["workspace_id"],
        "expected_revision": prepared["revision"], "idempotency_key": "ordinary-stdio-acquisition", "operations": operations}))?;
    let stdin = staged["identities"]["stdin"].as_str().expect("ordinary stdin identity");
    let stdout = staged["identities"]["stdout"].as_str().expect("ordinary stdout identity");
    let program = &server.workspace(workspace["workspace_id"].as_str().expect("workspace id"))?.program;
    let signature = program.package().function_signature(&program.tables["functions"][stdin]).map_err(validation)?;
    let prototype = llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?;
    let refused = server.call("apply_change_set", json!({"workspace_id": workspace["workspace_id"],
        "expected_revision": staged["revision"], "idempotency_key": "stdio-strengthened-public-contract", "operations": [
            {"op": "put_contract", "id": "stronger", "rules": [{"kind": "ensures", "predicate": "false"}]},
            {"op": "put_interface", "id": "stronger_interface", "name": "stdlib.io.stdin_stronger", "signature": prototype,
                "public_contract": {"local": "stronger"}},
            {"op": "bind", "interface": {"local": "stronger_interface"}, "implementation": stdin,
                "expected_implementation": null, "arch": "x86_64", "os": "linux"},
        ]})).unwrap_err();
    assert!(refused.message.contains("requires its exact Linux contract and ordinary binding"), "{refused}");
    let scope = json!({"workspace_id": workspace["workspace_id"], "expected_revision": staged["revision"]});
    let verified = server.call("verify_workspace", scope.clone())?;
    assert_eq!(verified["report"]["ok"], true, "{verified}");
    assert_eq!(verified["report"]["report"]["file_acquisition_native_source"], "CHECKED_CONDITIONAL", "{verified}");
    assert_eq!(verified["report"]["report"]["file_read_native_source"], "CHECKED_CONDITIONAL", "{verified}");
    let read = staged["identities"]["read"].as_str().expect("ordinary File read identity");
    let write = staged["identities"]["write"].as_str().expect("ordinary File write identity");
    assert_eq!(verified["report"]["report"]["file_write_native_source"], "CHECKED_CONDITIONAL", "{verified}");
    assert!(verified["dependency_upgrade"]["checks"].as_array().unwrap().iter().any(|check| {
        check["caller_impl_hash"] == write && check["implementation_proof"]["backend"] == "checked_file_write"
    }), "{verified}");
    assert!(verified["report"]["report"]["syscall_checks"].as_array().unwrap().iter().any(|check| {
        check["implementation_hash"] == read && check["status"] == "PROVED_UNDER_ASSUMPTION"
    }), "{verified}");
    let published = server.call("commit_workspace", scope)?;
    let directory = crate::tests::private_state_directory();
    let mut cold = Server::open_with_store(directory.path(), crate::StateStore::File)?;
    let archive = json!({"path": published["package_path"]});
    assert_eq!(cold.call("import_package", archive.clone()).unwrap_err().code, "MissingDependency");
    for path in dependencies {
        cold.call("import_package", json!({"path": path}))?;
    }
    let (_, active) = server.active_unified("stdlib")?.expect("published stdio acquisition");
    for implementation in [stdin, read, write] {
        let mut stale = active.clone();
        let rows = stale.tables.get_mut("verification_obligations").expect("obligation table");
        let (key, _) = rows.iter().find(|(_, row)| row["kind"] == "call_compatibility" && row["caller_impl_hash"] == implementation)
            .expect("ordinary File compatibility row");
        let mut changed = rows.remove(&key.clone()).expect("stored File obligation");
        changed.as_object_mut().expect("obligation row").remove("obligation_hash");
        changed["verification_context_hash"] = json!("ff".repeat(32));
        let changed_id = crate::hash(&("llmlang-verification-obligation/v1", &changed))?;
        changed["obligation_hash"] = json!(changed_id);
        rows.insert(changed_id, changed);
        let substitute = directory.path().join(format!("changed-{implementation}"));
        llmlang_spg::save(&substitute, &stale.package(), llmlang_spg::SaveOptions { write_text_dump: false }).map_err(validation)?;
        crate::publication_storage::write_package_metadata(&substitute, &stale)?;
        let refused = cold.call("import_package", json!({"path": substitute})).unwrap_err();
        assert!(refused.message.contains("call obligations disagree with the resolved source"), "{refused}");
        assert!(cold.active_unified("stdlib")?.is_none());
    }
    let restored = cold.call("import_package", archive)?;
    assert_eq!(restored["version_hash"], published["version_hash"]);
    let built = cold.call("build_package", json!({"package_name": "stdlib", "target": "linux-x86_64",
        "expected_version_hash": published["version_hash"], "expected_imports": {"syscalls:native_package": version}}))?;
    for name in ["stdin", "stdout", "read", "write"] {
        let implementation = staged["identities"][name].as_str().expect("ordinary stdio identity");
        assert_eq!(built["exports"][format!("stdlib.io.{name}")], super::source_symbol(implementation).to_string(), "{built}");
    }
    assert!(built["exports"].get("stdlib.File.dispose").is_none());
    run_cold_stdio_consumer(directory.path(), &built, stdin, stdout, read, write)?;
    check_cold_write_all(&mut cold, historical, write, stdout, dependencies, version)?;
    Ok(())
}

/// Replay the historical loop against the restored exact File writer and reject changed inputs.
fn check_cold_write_all(server: &mut Server, historical: &llmlang_spg::Package, writer: &str,
    stdout: &str, dependencies: [&Path; 2], version: &str,
) -> Result<()> {
    use llmlang_spg::canonical_ast::{file_transfer::FileTransfer, file_write_all::FileWriteAll};
    let archived = &historical.tables["functions"]["c3b81edff18abd50f7afe0b2351a5b8a975c51ba86597dba0ecbe72120d52504"];
    let signature = historical.function_signature(archived).map_err(validation)?;
    let (file, error) = llmlang_spg::canonical_ast::file_write_all::prototype(&signature.typed).expect("archived write_all prototype");
    let (_, active) = server.active_unified("stdlib")?.expect("restored stdlib");
    let row = &active.tables["functions"][writer];
    let transfer = FileTransfer::from_body(&row["canonical_body"]).map_err(validation)?;
    let contract = row["provided_contract_hash"].clone();
    let workspace = server.call("open_workspace", json!({"package_name": "stdlib"}))?;
    let prepared = server.call("apply_change_set", json!({"workspace_id": workspace["workspace_id"],
        "expected_revision": workspace["revision"], "idempotency_key": "file-write-all-error",
        "operations": [{"op": "put_structure", "id": "transfer_error", "name": "stdlib.TransferError",
            "parents": [], "copy_policy": "copyable", "fields": [
                {"name": "cause", "type": {"constant_hash": transfer.error_constant_hash}},
                {"name": "transferred", "type": "U64"}
            ]}]}))?;
    let active_error = prepared["identities"]["transfer_error"].as_str().expect("active TransferError");
    let repin = |source: &str| source.replace(file, &transfer.record_impl_hash).replace(error, active_error)
        .replace("1388b92c579697fab97647513904002f7b4e2e13f70940381f8bf22e67f228c7", &transfer.error_constant_hash)
        .replace("Usize", "USize");
    let prototype = repin(&llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?);
    let source = repin(archived["canonical_body"].as_str().expect("archived File write_all"));
    let proposal = |key: &str, body: &str| json!({"workspace_id": workspace["workspace_id"],
        "expected_revision": prepared["revision"], "idempotency_key": key, "operations": [
            {"op": "put_structure_layout", "id": "error_layout", "structure": active_error,
                "target_abi_profile": {"abi": "linux-x86_64-sysv", "version": 1}, "fields": []},
            {"op": "put_structure_type", "id": "error_type", "layout": {"local": "error_layout"}},
            {"op": "put_function", "id": "write_all", "signature": prototype, "canonical_body": body,
                "provided_contract": contract, "arch": "x86_64", "os": "linux"},
            {"op": "put_interface", "id": "loop_interface", "name": "stdlib.io.write_all",
                "signature": prototype, "public_contract": contract},
            {"op": "bind", "interface": {"local": "loop_interface"}, "implementation": {"local": "write_all"},
                "expected_implementation": null, "arch": "x86_64", "os": "linux"}
        ]});
    let changed = source.replace("transferred as USize", "0u64 as USize");
    assert_ne!(changed, source);
    let refused = server.call("apply_change_set", proposal("file-write-all-changed-suffix", &changed)).unwrap_err();
    assert_eq!(refused.code, "ValidationFailed");
    assert_eq!(
        refused.message,
        "File write_all changed its writer, shared suffix, progress update or error branches",
    );

    let staged = server.call("apply_change_set", proposal("file-write-all", &source))
        .expect("stage the exact write_all binding");
    let id = staged["identities"]["write_all"].as_str().expect("staged write_all");
    let scope = json!({"workspace_id": workspace["workspace_id"], "expected_revision": staged["revision"]});
    let verified = server.call("verify_workspace", scope.clone()).expect("verify the exact write_all binding");
    assert_eq!(verified["report"]["ok"], true, "{verified}");
    assert_eq!(verified["report"]["report"]["file_write_all_native_source"], "CHECKED_CONDITIONAL", "{verified}");
    let diagnostic = &verified["report"]["report"]["file_write_all"][id];
    assert_eq!(diagnostic["source"]["status"], "CHECKED_CONDITIONAL", "{diagnostic}");
    assert_eq!(diagnostic["source"]["termination"], "unproved", "{diagnostic}");
    assert_eq!(diagnostic["source"]["writer"]["required_contract_hash"], contract);
    let program = &server.workspace(workspace["workspace_id"].as_str().expect("workspace id"))?.program;
    let operation = FileWriteAll::from_body(&program.tables["functions"][id]["canonical_body"]).map_err(validation)?;
    assert_eq!(operation.writer.impl_hash, writer);
    let comparison = &diagnostic["native"];
    assert_eq!(comparison["status"], "CHECKED_RUST_COMPARISON");
    assert_eq!(comparison["source_query_hash"], diagnostic["source"]["query_hash"]);
    assert_eq!(comparison["writer_native_hash"], diagnostic["source"]["writer_native_hash"]);
    let rust = comparison["rust_source"].as_str().expect("checked Rust loop");
    for (from, to) in [
        ("transferred as usize", "0usize"),
        ("count > length", "count >= length"),
        ("=> continue", "=> break"),
        ("{ cause , transferred }", "{ cause, transferred: 0 }"),
    ] {
        let altered = rust.replacen(from, to, 1);
        assert_ne!(altered, rust, "missing mutation subject {from}");
        let item = syn::parse_str(&altered).map_err(validation)?;
        assert!(crate::write_all::native_loop::check_item(&operation, &item).is_err());
    }
    let altered = rust.replace(writer, &"ff".repeat(32));
    assert_ne!(altered, rust);
    assert!(crate::write_all::native_loop::check_item(&operation, &syn::parse_str(&altered).map_err(validation)?).is_err());
    let published = server.call("commit_workspace", scope).expect("publish write_all");
    let (_, active) = server.active_unified("stdlib")?.expect("published write_all");
    let directory = crate::tests::private_state_directory();
    let mut cold = Server::open_with_store(directory.path(), crate::StateStore::File)?;
    let archive = json!({"path": published["package_path"]});
    assert_eq!(cold.call("import_package", archive.clone()).unwrap_err().code, "MissingDependency");
    for dependency in dependencies {
        cold.call("import_package", json!({"path": dependency}))?;
    }

    let mut stale = active.clone();
    let rows = stale.tables.get_mut("verification_obligations").expect("obligation table");
    let key = rows.iter().find(|(_, row)| row["caller_impl_hash"] == id).expect("stored write_all edge").0.clone();
    let mut changed = rows.remove(&key).expect("stored local call obligation");
    assert_eq!(changed["callee_impl_hash"], writer);
    changed.as_object_mut().expect("obligation object").remove("obligation_hash");
    changed["verification_context_hash"] = json!("ff".repeat(32));
    let forged = crate::hash(&("llmlang-verification-obligation/v1", &changed))?;
    changed["obligation_hash"] = json!(forged);
    rows.insert(forged, changed);
    let substitute = directory.path().join("stale-write-all");
    llmlang_spg::save(&substitute, &stale.package(), llmlang_spg::SaveOptions { write_text_dump: false }).map_err(validation)?;
    crate::publication_storage::write_package_metadata(&substitute, &stale)?;
    let refused = cold.call("import_package", json!({"path": substitute})).unwrap_err();
    assert!(refused.message.contains("call obligations disagree with the resolved source"), "{refused}");
    assert!(cold.active_unified("stdlib")?.is_none());

    let restored = cold.call("import_package", archive).expect("restore write_all");
    assert_eq!(restored["version_hash"], published["version_hash"]);
    let built = cold.call("build_package", json!({"package_name": "stdlib", "target": "linux-x86_64",
        "expected_version_hash": published["version_hash"], "expected_imports": {"syscalls:native_package": version}}))
        .expect("build restored write_all");
    write_all_probe::run(directory.path(), &built, stdout, id, &operation, &syn::parse_str(rust).map_err(validation)?)?;
    frame_entry_probe::check(historical, &published, dependencies)?;
    stdio_entry_probe::run(&mut cold, directory.path(), &built, &published, dependencies)?;
    owned_close_probe::check_mcp(&mut cold, &transfer.record_impl_hash, &transfer.error_constant_hash, dependencies)?;
    Ok(())
}

/// Link an independent Rust consumer to the restored package and check the lifetime on a real socket.
fn run_cold_stdio_consumer(directory: &Path, built: &Value, stdin: &str, stdout: &str, read: &str, write: &str) -> Result<()> {
    use std::io::{Read, Write};
    use std::os::fd::OwnedFd;
    use std::os::unix::net::UnixStream;
    use std::process::Stdio;

    let library = directory.join("librestored_stdio.rlib");
    let source = directory.join("stdio-consumer.rs");
    let output = directory.join("stdio-consumer");
    fs::copy(built["artifact"].as_str().expect("cold stdio artifact"), &library)?;
    let stdin = super::source_symbol(stdin);
    let stdout = super::source_symbol(stdout);
    let read = super::source_symbol(read);
    let write = super::source_symbol(write);
    fs::write(&source, quote! {
        extern "C" { fn fcntl(fd: i32, command: i32, ...) -> i32; }
        fn main() {
            let mut file = restored_stdio::#stdin().unwrap().unwrap();
            let mut buf = [0xcc; 8];
            let outcome = restored_stdio::#read(&mut file, &mut buf).unwrap().unwrap();
            assert_eq!(format!("{outcome:?}"), "Bytes(6)");
            assert_eq!(&buf, b"short!\xcc\xcc");
            let outcome = restored_stdio::#read(&mut file, &mut buf).unwrap().unwrap();
            assert_eq!(format!("{outcome:?}"), "Eof");
            assert_eq!(&buf, b"short!\xcc\xcc");
            assert_eq!(restored_stdio::#write(&mut file, b"").unwrap().unwrap(), 0);
            let denied = restored_stdio::#write(&mut file, b"reply!").unwrap().unwrap_err();
            assert_eq!(format!("{denied:?}"), "InvalidAccess");
            let mut writer = restored_stdio::#stdout().unwrap().unwrap();
            assert_eq!(restored_stdio::#write(&mut writer, b"reply!").unwrap().unwrap(), 6);
            let duplicate = file.__llmlang_resource_get();
            assert!(duplicate >= 3);
            assert_eq!(unsafe { fcntl(duplicate, 3, 0) } & 3, 2);
            drop(file);
            assert_eq!(unsafe { fcntl(duplicate, 3, 0) }, -1);
            assert_eq!(std::io::Error::last_os_error().raw_os_error(), Some(9));
            assert!(unsafe { fcntl(0, 3, 0) } >= 0);
        }
    }.to_string())?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    run_build_tool(Command::new(rustc).args(["--edition=2021", "--target", "x86_64-unknown-linux-gnu", "--extern"])
        .arg(format!("restored_stdio={}", library.display())).arg(&source).arg("-o").arg(&output))?;
    let (stream, mut peer) = UnixStream::pair()?;
    let (sink, mut output_peer) = UnixStream::pair()?;
    stream.set_read_timeout(Some(std::time::Duration::from_secs(5)))?;
    peer.write_all(b"short!")?;
    peer.shutdown(std::net::Shutdown::Write)?;
    output_peer.set_read_timeout(Some(std::time::Duration::from_secs(5)))?;
    let child = Command::new(output).stdin(Stdio::from(OwnedFd::from(stream)))
        .stdout(Stdio::from(OwnedFd::from(sink))).output()?;
    assert!(child.status.success(), "{}", String::from_utf8_lossy(&child.stderr));
    let mut received = [0; 6];
    output_peer.read_exact(&mut received)?;
    assert_eq!(&received, b"reply!");
    Ok(())
}

/// Test the real acquisition and use a separate fault-injected copy for difficult kernel outcomes.
fn emit_stdio_probe(fixture: &StdioFixture, fcntl: &syn::Ident) -> Result<Vec<syn::Item>> {
    use syn::visit_mut::{self, VisitMut};

    struct InjectFcntl<'a>(&'a syn::Ident);
    impl VisitMut for InjectFcntl<'_> {
        fn visit_expr_path_mut(&mut self, path: &mut syn::ExprPath) {
            if path.path.is_ident(self.0) {
                path.path = syn::parse_quote!(scripted_fcntl);
            }
            visit_mut::visit_expr_path_mut(self, path);
        }
    }
    let mut injected = fixture.acquisitions[1].clone();
    injected.sig.ident = syn::parse_quote!(probe_stdout);
    injected.sig.inputs.push(syn::parse_quote!(mut scripted_fcntl: impl FnMut(u32, u32, u64) -> Result<i64, LlmlangError>));
    InjectFcntl(fcntl).visit_block_mut(&mut injected.block);
    let error = &fixture.error;
    let mut items = syn::parse2::<syn::File>(fixture.error_definition.clone()).map_err(validation)?.items;
    items.extend(fixture.acquisitions.iter().cloned().map(syn::Item::Fn));
    items.push(syn::Item::Fn(injected));
    items.push(syn::parse_quote! {
        pub(crate) fn check_stdio() {
            use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
            use std::os::unix::net::UnixStream;
            extern "C" { fn dup2(oldfd: i32, newfd: i32) -> i32; }

            let (original, _peer) = UnixStream::pair().unwrap();
            let original_fd = original.as_raw_fd() as u32;
            let backup = #fcntl(0, 1030, 3).unwrap();
            assert!(backup >= 3);
            let backup = unsafe { OwnedFd::from_raw_fd(backup as i32) };
            assert_eq!(unsafe { dup2(original_fd as i32, 0) }, 0);
            let acquired = checked_stdio_0();
            assert_eq!(unsafe { dup2(backup.as_raw_fd(), 0) }, 0);
            let file = acquired.unwrap().unwrap();
            let duplicate = file.__llmlang_resource_get() as u32;
            assert!(duplicate >= 3 && duplicate != original_fd);
            assert_eq!(#fcntl(duplicate, 3, 0).unwrap() & 3, 2);
            drop(file);
            assert_eq!(#fcntl(duplicate, 3, 0).unwrap(), -9);
            assert!(#fcntl(original_fd, 3, 0).unwrap() >= 0);

            let mut calls = 0;
            let rejected = probe_stdout(|fd, command, argument| {
                calls += 1;
                assert_eq!((fd, command, argument), (1, 1030, 3));
                Ok(-9)
            });
            assert!(matches!(rejected, Ok(Err(#error::InvalidAccess))));
            assert_eq!(calls, 1);

            for (flags, expected) in [(Ok(-4), Some(#error::Interrupted)), (Ok(0), Some(#error::InvalidAccess)),
                (Err(LlmlangError::InvalidInput), None)] {
                let mut calls = 0;
                let mut duplicate = 0;
                let mut flags = Some(flags);
                let rejected = probe_stdout(|fd, command, argument| {
                    calls += 1;
                    if calls == 1 {
                        assert_eq!((fd, command, argument), (1, 1030, 3));
                        let raw = #fcntl(original_fd, command, argument).unwrap();
                        assert!(raw >= 3);
                        duplicate = raw as u32;
                        Ok(raw)
                    } else {
                        assert_eq!((fd, command, argument), (duplicate, 3, 0));
                        flags.take().expect("one flag query")
                    }
                });
                match expected {
                    Some(expected) => assert!(matches!(rejected, Ok(Err(actual)) if actual == expected)),
                    None => assert!(matches!(rejected, Err(LlmlangError::InvalidInput))),
                }
                assert_eq!(calls, 2);
                assert_eq!(#fcntl(duplicate, 3, 0).unwrap(), -9);
                assert!(#fcntl(original_fd, 3, 0).unwrap() >= 0);
            }
        }
    });
    Ok(items)
}

/// Add a test entry into the ordinary emitter's owning record module.
fn expose_file_acquire(source: &str, pin: &str, access: &str, fixtures: (StdioFixture, FileReadFixture),
    ordinary_source: &str, close: owned_close_probe::Inputs<'_>,
) -> Result<String> {
    use quote::ToTokens;
    let (fixture, read) = fixtures;
    let mut file = syn::parse_file(source).map_err(validation)?;
    let builtin = close.raw.callee_impl_hash.as_str();
    let fcntl = super::source_symbol(&fixture.fcntl);
    let close_items = owned_close_probe::items(&mut file, pin, &fixture.error, &fcntl, close)?;
    let resource = quote::format_ident!("llmlang_resource_{pin}");
    let (owner, items) = file.items.iter_mut().find_map(|item| {
        let syn::Item::Mod(module) = item else { return None };
        let (_, items) = module.content.as_mut()?;
        items.iter().any(|item| matches!(item, syn::Item::Mod(inner) if inner.ident == resource))
            .then_some((module.ident.clone(), items))
    }).ok_or_else(|| validation("missing native File record module"))?;
    let record = native_record::symbol(pin);
    let access = crate::native_constant::symbol(access);
    items.push(syn::parse_quote! {
        pub(crate) fn acquire(fd: i32) -> core::result::Result<#record, i64> {
            #record::__llmlang_resource_acquire(#access::ReadOnly, fd as isize)
        }
    });
    items.extend(emit_stdio_probe(&fixture, &fcntl)?);
    items.extend(close_items);
    items.extend(syn::parse2::<syn::File>(read.outcome_definition).map_err(validation)?.items);
    items.push(syn::Item::Fn(read.item));
    items.push(file_read_probe(&record, &access, &read.outcome, &fixture.error));
    let ordinary = syn::parse_file(ordinary_source).map_err(validation)?;
    let wrapper = |identifier: &syn::Ident| ordinary.items.iter().find_map(|item| match item {
        syn::Item::Fn(function) if function.sig.ident == *identifier => Some(function.clone()), _ => None,
    }).ok_or_else(|| validation("missing ordinary emitted descriptor wrapper"));
    let fcntl = wrapper(&fcntl)?;
    let provider = wrapper(&read.provider)?;
    assert_eq!(crate::native_resource::affine::stdio_rust::check_fcntl_status(&fcntl.block, builtin)?, fixture.return_hash);
    assert!(crate::native_resource::affine::stdio_rust::check_fcntl_status(&syn::parse_quote!({ Ok(0) }), builtin).is_err());
    assert_eq!(crate::read_prefix::native_transfer::check_wrapper(llmlang_spg::canonical_ast::file_transfer::Mode::Read, &provider.block, builtin)?, read.wrapper_hash);
    let changed = provider.block.to_token_stream().to_string().replace("buf . as_mut_ptr", "buf . as_ptr");
    assert_ne!(changed, provider.block.to_token_stream().to_string());
    let changed = syn::parse_str(&changed).map_err(validation)?;
    assert!(crate::read_prefix::native_transfer::check_wrapper(llmlang_spg::canonical_ast::file_transfer::Mode::Read, &changed, builtin).is_err());
    file.items.push(syn::Item::Fn(fcntl));
    file.items.push(syn::Item::Fn(provider));
    file.items.push(syn::parse_quote!(pub(crate) use #owner::{acquire, check_stdio, check_file_read, check_owned_close};));
    Ok(file.into_token_stream().to_string())
}

/// Exercise the independently expected outcomes against two actual Linux socket pairs.
fn file_read_probe(record: &syn::Ident, access: &syn::Ident, outcome: &syn::Ident, error: &syn::Ident) -> syn::Item {
    syn::parse_quote! {
        pub(crate) fn check_file_read() {
            use std::io::Write;
            use std::net::Shutdown;
            use std::os::{fd::IntoRawFd, unix::net::UnixStream};

            let (socket, mut peer) = UnixStream::pair().unwrap();
            socket.set_nonblocking(true).unwrap();
            let mut file = acquire(socket.into_raw_fd()).unwrap();
            let mut buffer = [0xcc; 8];
            assert_eq!(checked_file_read(&mut file, &mut buffer[..0]).unwrap(), Ok(#outcome::EmptyRequest));
            assert_eq!(checked_file_read(&mut file, &mut buffer).unwrap(), Err(#error::Other));
            assert_eq!(buffer, [0xcc; 8]);
            peer.write_all(b"short!").unwrap();
            peer.shutdown(Shutdown::Write).unwrap();
            assert_eq!(checked_file_read(&mut file, &mut buffer).unwrap(), Ok(#outcome::Bytes(6)));
            assert_eq!(&buffer, b"short!\xcc\xcc");
            assert_eq!(checked_file_read(&mut file, &mut buffer).unwrap(), Ok(#outcome::Eof));
            assert_eq!(&buffer, b"short!\xcc\xcc");

            let (socket, mut peer) = UnixStream::pair().unwrap();
            socket.set_nonblocking(true).unwrap();
            peer.write_all(b"x").unwrap();
            let mut file = #record::__llmlang_resource_acquire(#access::WriteOnly, socket.into_raw_fd() as isize).unwrap();
            assert_eq!(checked_file_read(&mut file, &mut buffer[..0]).unwrap(), Ok(#outcome::EmptyRequest));
            assert_eq!(checked_file_read(&mut file, &mut buffer).unwrap(), Err(#error::InvalidAccess));
            assert_eq!(&buffer, b"short!\xcc\xcc");
        }
    }
}

/// Assemble the diagnostic caller with the emitted exact record and private release helper.
fn emit_file_cleanup_probe(
    package: &Package, access: &str, layout: &llmlang_spg::structure_layout::ExactLayout, rust: &Value,
) -> Result<(String, syn::Ident)> {
    let pin = layout.declaration_hash();
    let record = native_record::symbol(pin);
    let access = crate::native_constant::symbol(access);
    let caller: syn::ItemFn = syn::parse_str(rust["rust_source"]["caller"].as_str()
        .expect("checked cleanup source")).map_err(validation)?;
    let caller_symbol = caller.sig.ident.clone();
    let mut reachable = native_record::Reachable::default();
    reachable.add_checked_release(layout)?;
    let acquire = syn::parse_quote! {
        fn acquire(fd: i32) -> core::result::Result<#record, i64> {
            #record::__llmlang_resource_acquire(#access::ReadOnly, fd as isize)
        }
    };
    let check_language_failure = syn::parse_quote! {
        fn check_language_failure() {
            let mut file = acquire(7).unwrap();
            assert_eq!(file.__llmlang_resource_release_checked(|value| {
                assert_eq!(value, 7);
                Err("checked failure")
            }), Err("checked failure"));
            assert_eq!(file.__llmlang_resource_get(), -1);
            assert_eq!(file.__llmlang_resource_release_checked::<&str>(|_| {
                panic!("failed release was retried")
            }), Ok(()));
        }
    };
    let functions = [caller, acquire, check_language_failure].map(|item: syn::ItemFn| native_record::Function {
        owner: Some("stdlib".into()), name: item.sig.ident.clone(), public: false, item,
    }).into();
    let cleanup = rust["caller_impl_hash"].as_str().ok_or_else(|| validation("missing checked cleanup identity"))?;
    if rust["record_impl_hash"] != pin || caller_symbol != source_symbol(cleanup) {
        return Err(validation("probe cleanup differs from the checked File owner"));
    }
    let cleanups = BTreeMap::from([(pin.to_owned(), cleanup.to_owned())]);
    let (source, requires_state_verification) = native_record::emit(package, reachable, functions, &cleanups)?;
    assert!(!requires_state_verification);
    assert!(source.contains(rust["rust_source"]["helper"].as_str().expect("checked helper source")));
    Ok((source, caller_symbol))
}

/// Stage the reviewed transfer and descriptor bodies through routine authoring.
fn stage_reviewed_transfers(server: &mut Server, builtin_version: &str) -> Result<(String, u64)> {
    let workspace = server.call("create_package", json!({
        "name": "syscalls", "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION, "unified": true,
    }))?;
    let id = workspace["workspace_id"].as_str().expect("workspace identity").to_owned();
    let prepared = server.call("apply_change_set", json!({
        "workspace_id": id, "expected_revision": workspace["revision"], "idempotency_key": "retain-reviewed-builtin",
        "operations": [
            {"op": "put_import", "library": BUILTIN, "type": "native_package", "version": builtin_version},
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "put_interface", "id": "syscall", "name": "builtin.syscall",
                "signature": llmlang_spg::primitive::SYSCALL_I64_SIGNATURE, "public_contract": {"local": "plain"}},
        ],
    }))?;
    let contract = &prepared["identities"]["plain"];
    let mut operations = Vec::new();
    for (name, number, signature, args) in [
        ("read", 0, "(fd: U32, buf: WriteBuffer<count>, count: USize) -> I64", "fd, buf, count"),
        ("write", 1, "(fd: U32, buf: ReadBuffer<count>, count: USize) -> I64", "fd, buf, count"),
        ("close", 3, "(fd: U32) -> I64", "fd"),
        ("fcntl", 72, "(fd: U32, cmd: U32, arg: U64) -> I64", "fd, cmd, arg"),
        ("open", 2, "(path: CString, flags: I32, mode: U16) -> I64", "path, flags, mode"),
        ("openat", 257, "(dfd: I32, path: CString, flags: I32, mode: U16) -> I64", "dfd, path, flags, mode"),
    ] {
        let interface = format!("{name}_interface");
        operations.extend([
            json!({"op": "put_function", "id": name, "signature": signature,
                "canonical_body": format!("{{ builtin::syscall({number}, {args}) }}"),
                "provided_contract": contract, "arch": "x86_64", "os": "linux"}),
            json!({"op": "put_interface", "id": interface, "name": format!("syscalls.{name}"),
                "signature": signature, "public_contract": contract}),
            json!({"op": "bind", "interface": {"local": interface}, "implementation": {"local": name},
                "expected_implementation": null, "arch": "x86_64", "os": "linux"}),
        ]);
    }
    let staged = server.call("apply_change_set", json!({
        "workspace_id": id, "expected_revision": prepared["revision"], "idempotency_key": "reviewed-transfer-candidates",
        "operations": operations,
    }))?;
    let revision = staged["revision"].as_u64().expect("staged revision");
    assert_ne!(staged["identities"]["read"], staged["identities"]["write"]);
    let refused = server.call("apply_change_set", json!({
        "workspace_id": id, "expected_revision": revision, "idempotency_key": "swap-fcntl-operands",
        "operations": [{
            "op": "put_function", "id": "swapped", "signature": "(fd: U32, cmd: U32, arg: U64) -> I64",
            "canonical_body": "{ builtin::syscall(72, cmd, fd, arg) }",
            "provided_contract": contract, "arch": "x86_64", "os": "linux",
        }],
    })).unwrap_err();
    assert!(refused.message.contains("descriptor call differs from the exact prototype or operands"), "{refused}");
    let inspected = server.call("inspect_spg", json!({"workspace_id": id, "mode": "raw"}))?;
    assert_eq!(inspected["tables"]["functions"].as_object().expect("function table").len(), 6);
    assert!(!server.state.snapshots.contains_key(&unified_key("syscalls")));
    Ok((id, revision))
}
