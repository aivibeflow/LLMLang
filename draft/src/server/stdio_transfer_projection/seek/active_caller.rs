//! Test-only relocation of the compiler-emitted File.seek caller to the reviewed I64 provider.

use super::*;
use crate::hash;
use quote::quote;
use std::{fs, path::Path, process::Command};
use syn::{visit_mut::VisitMut, Expr, LocalInit, Stmt};

fn scope(workspace: &Value, name: &str, operations: Value) -> Value {
    json!({"workspace_id": workspace["workspace_id"], "expected_revision": workspace["revision"],
           "idempotency_key": name, "operations": operations})
}

fn preflight(server: &mut crate::Server, historical: &Package, packet: &Value) -> Result<Value> {
    let package = server.active_unified("stdlib")?.expect("regenerated stdlib").1.package();
    let file = package.tables["structures"].iter().find(|(_, row)| row["canonical_declaration"]["name"] == "stdlib.File")
        .expect("active File").0.clone();
    let opened = server.call("open_workspace", json!({"package_name": "stdlib"}))?;
    let staged = server.call("apply_change_set", scope(&opened, "active-seek-types", json!([
        {"op": "put_enum", "id": "SeekFrom", "name": "stdlib.SeekFrom", "copy_policy": "copyable",
         "variants": [{"name": "Start", "payload": ["U64"]}, {"name": "Current", "payload": ["I64"]},
                      {"name": "End", "payload": ["I64"]}]},
        {"op": "put_interface", "id": "lseek", "name": "syscalls.lseek",
         "signature": packet["wrapper"]["signature"], "public_contract": CONTRACT},
    ])))?;
    assert_eq!(staged["identities"]["lseek"], packet["wrapper"]["interface_hash"]);
    assert_eq!(staged["identities"]["SeekFrom"], FROM);
    let row = &historical.tables["functions"][IMPLEMENTATION];
    let signature = historical.function_signature(row).map_err(validation)?;
    let signature = llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?.replace(FILE, &file);
    let refusal = server.call("apply_change_set", scope(&staged, "active-seek-comparison", json!([
        {"op": "put_function", "id": "seek", "signature": signature, "canonical_body": row["canonical_body"],
         "provided_contract": CONTRACT, "arch": "x86_64", "os": "linux"},
    ]))).expect_err("caller remains inadmissible");
    let report = refusal.verification.expect("checked caller diagnostic")["file_seek"].clone();
    assert_eq!(report["status"], "REQUIRES_CHECKED_NATIVE_CALLER", "{report}");
    assert_eq!(report["source"]["record_impl_hash"], file);
    assert_eq!(report["provider"]["file"]["declaration_hash"], file);
    assert_eq!(report["provider"]["primitive_obligation"], packet["wrapper"]["ordinary"]["primitive_obligation"]);
    assert_eq!(report["provider"]["lseek"]["callee_impl_hash"], packet["wrapper"]["ordinary"]["impl_hash"]);
    Ok(report)
}

fn position(item: &mut ItemFn) -> Result<&mut Box<Expr>> {
    let [Stmt::Local(_), Stmt::Local(local), Stmt::Expr(Expr::If(_), _), Stmt::Expr(_, None)] = item.block.stmts.as_mut_slice() else {
        return Err(validation("unexpected relocated seek statements"));
    };
    let syn::Pat::Ident(name) = &local.pat else { return Err(validation("unexpected seek position binding")) };
    let Some(LocalInit { expr, diverge: None, .. }) = &mut local.init else {
        return Err(validation("missing seek call"));
    };
    if name.ident != "position" { return Err(validation("unexpected seek position binding")); }
    Ok(expr)
}

fn unwrap_result(expression: &Expr, tag: &str) -> Option<Expr> {
    let Expr::Call(call) = expression else { return None };
    let Expr::Path(path) = call.func.as_ref() else { return None };
    (path.path.is_ident(tag) && call.args.len() == 1).then(|| call.args[0].clone())
}

fn adapt_domain_exits(item: &mut ItemFn, wrap: bool) -> Result<()> {
    struct Returns { wrap: bool, count: usize, valid: bool }
    impl VisitMut for Returns {
        fn visit_expr_return_mut(&mut self, node: &mut syn::ExprReturn) {
            self.count += 1;
            let Some(value) = &mut node.expr else { self.valid = false; return };
            let domain = if self.wrap { Some(value.as_ref().clone()) } else { unwrap_result(value, "Ok") };
            let Some(domain) = domain.filter(|expr| unwrap_result(expr, "Err").is_some()) else {
                self.valid = false;
                return;
            };
            **value = if self.wrap { parse_quote!(Ok(#domain)) } else { domain };
        }
    }
    let mut returns = Returns { wrap, count: 0, valid: true };
    returns.visit_block_mut(&mut item.block);
    if returns.count != 2 || !returns.valid { return Err(validation("seek requires its two original domain error exits")); }
    let Some(Stmt::Expr(tail, None)) = item.block.stmts.last_mut() else {
        return Err(validation("missing seek success expression"));
    };
    let domain = if wrap { Some(tail.clone()) } else { unwrap_result(tail, "Ok") };
    let Some(domain) = domain.filter(|expr| unwrap_result(expr, "Ok").is_some()) else {
        return Err(validation("seek requires its original success conversion"));
    };
    *tail = if wrap { parse_quote!(Ok(#domain)) } else { domain };
    Ok(())
}

fn check_relocation(archive: &ItemFn, current: &ItemFn, owner: &syn::Ident, lseek: &syn::Ident) -> Result<()> {
    let error = format_ident!("Constant_{ERROR}");
    let from = format_ident!("Constant_{FROM}");
    let expected: syn::Signature = parse_quote! {
        fn active_seek(file: &mut #owner, from: #from) -> Result<Result<u64, #error>, LlmlangError>
    };
    let mut recovered = current.clone();
    let call: Expr = parse_quote!(#lseek(file.__llmlang_resource_get() as u32, offset, origin)?);
    if current.sig.to_token_stream().to_string() != expected.to_token_stream().to_string()
        || position(&mut recovered)?.to_token_stream().to_string() != call.to_token_stream().to_string()
    {
        return Err(validation("seek relocation changed receiver identity or selected provider arguments"));
    }
    *position(&mut recovered)? = position(&mut archive.clone())?.clone();
    adapt_domain_exits(&mut recovered, false)?;
    recovered.sig = archive.sig.clone();
    recovered.vis = archive.vis.clone();
    if recovered.to_token_stream().to_string() != archive.to_token_stream().to_string() {
        return Err(validation("seek relocation differs from the checked archived caller beyond its ABI adaptation"));
    }
    Ok(())
}

fn executable(work: &Path, driver: proc_macro2::TokenStream, level: u8, library: Option<&Path>) -> Result<std::path::PathBuf> {
    let name = if library.is_some() { "linux" } else { "scripted" };
    let source = work.join(format!("{name}-{level}.rs"));
    let binary = source.with_extension("");
    fs::write(&source, driver.to_string())?;
    let mut rustc = Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()));
    rustc.args(["--edition=2021", "-C", &format!("opt-level={level}")]).arg(&source).arg("-o").arg(&binary);
    if let Some(library) = library {
        let retained = work.join(format!("libactive_seek_{level}.rlib"));
        fs::copy(library, &retained)?;
        rustc.arg("--extern").arg(format!("active_syscalls={}", retained.display()));
    }
    let compiled = rustc.output()?;
    assert!(compiled.status.success(), "{name} O{level}: {}", String::from_utf8_lossy(&compiled.stderr));
    Ok(binary)
}

#[test]
#[ignore = "requires LLMLANG_ACTIVE_FILE_SEEK_PACKAGES from regenerate_linux_io.py"]
fn independently_checks_the_active_file_seek_caller_relocation() -> Result<()> {
    let packages = std::path::PathBuf::from(std::env::var_os("LLMLANG_ACTIVE_FILE_SEEK_PACKAGES")
        .expect("set LLMLANG_ACTIVE_FILE_SEEK_PACKAGES to the regenerated packages directory"));
    let receipt: Value = serde_json::from_slice(&fs::read(packages.join("../replay.json"))?)?;
    let packet: Value = serde_json::from_str(include_str!("../../../../reports/implementation-073-075-linux-lseek-review.json"))?;
    let work = crate::tests::private_state_directory();
    let mut server = crate::Server::open(&work.path().join("active"))?;
    let mut archive = crate::Server::open(&work.path().join("archive"))?;
    super::super::load_dependencies(&mut archive)?;
    for library in ["builtin", "syscalls", "stdlib"] {
        let imported = server.call("import_package", json!({"path": packages.join(library)}))?;
        assert_eq!(imported["version_hash"], receipt["publications"][library]["version_hash"]);
        assert_eq!(imported["imports"], receipt["publications"][library]["imports"]);
    }
    let stdlib = &archive.state.snapshots[super::super::STDLIB];
    let historical = stdlib.package();
    let request = preflight(&mut server, &historical, &packet)?;
    let provider = &request["provider"];
    let linked = archive.validate(stdlib)?;
    let old = native::lower("stdlib", &linked, &BTreeMap::from([(NAME.into(), IMPLEMENTATION.into())]),
        &archive.native_catalogs(stdlib)?, &archive.native_owners(stdlib, &linked)?,
        native::LINUX_X86_64, None, None, None)?;
    let old = syn::parse_file(&old.source).map_err(validation)?;
    let old_call = DirectCall { impl_hash: LSEEK.into(), required_contract_hash: CONTRACT.into() };
    let archived = project_emitted(&old, &old_call)?;
    assert_eq!(request["source"]["archive_body_hash"], body_hash(&archived).map_err(validation)?);
    let archived = owner_function(&old, &native::source_symbol(IMPLEMENTATION))?;

    let selected = server.active_unified("syscalls")?.expect("active syscalls").1.clone();
    let implementation = provider["lseek"]["callee_impl_hash"].as_str().unwrap();
    let members = crate::publication::verification_members(&server, &selected, native::LINUX_X86_64,
        &std::collections::BTreeSet::from([implementation]))?;
    let bindings = native::CallBindings { package_links: members.links, dependent_bindings: members.dependent_bindings, ..Default::default() };
    let (wrapper, calls) = native::dependent_tail::lower(&server.combined_package(&selected)?,
        &selected.tables["functions"][implementation], &bindings, native::LINUX_X86_64)?;
    let [raw]: [obligations::ResolvedCall; 1] = calls.into_iter().collect::<Vec<_>>().try_into()
        .map_err(|_| validation("expected one active raw syscall"))?;
    assert_eq!(serde_json::to_value(&raw)?, provider["primitive"]);
    assert_eq!(provider["provider_lowering_hash"], hash(&("llmlang-file-seek-checked-provider-emission/v1", &raw,
        &wrapper.to_token_stream().to_string()))?);
    let raw = native::source_symbol(&raw.callee_impl_hash);
    let lseek = native::source_symbol(implementation);
    let owner = format_ident!("Record_{}", request["source"]["record_impl_hash"].as_str().unwrap());
    let from = format_ident!("Constant_{FROM}");
    let error = format_ident!("Constant_{ERROR}");
    let mut caller = archived.clone();
    caller.sig = parse_quote!(fn active_seek(file: &mut #owner, from: #from) -> Result<Result<u64, #error>, LlmlangError>);
    caller.vis = syn::Visibility::Inherited;
    *position(&mut caller)? = Box::new(parse_quote!(#lseek(file.__llmlang_resource_get() as u32, offset, origin)?));
    adapt_domain_exits(&mut caller, true)?;
    check_relocation(archived, &caller, &owner, &lseek)?;
    let mut changed = caller.clone();
    *position(&mut changed)? = Box::new(parse_quote!(#lseek(0u32, offset, origin)?));
    assert!(check_relocation(archived, &changed, &owner, &lseek).is_err());

    let witness_types = quote! {
        struct #owner(i32, u8);
        impl #owner { fn __llmlang_resource_get(&self) -> i32 { self.0 } }
        enum #from { Start(u64), Current(i64), End(i64) }
        #[derive(Debug, PartialEq, Eq)]
        enum #error { InvalidInput, Unsupported, PermissionDenied, Interrupted, StorageFull, Other }
        #caller
    };
    let scripted = quote! {
        #witness_types
        #[derive(Debug)] struct LlmlangError;
        static OBSERVATIONS: std::sync::Mutex<(i64, Vec<[usize; 7]>)> = std::sync::Mutex::new((0, Vec::new()));
        unsafe fn #raw(number: usize, a: usize, b: usize, c: usize, d: usize, e: usize, f: usize) -> i64 {
            let mut record = OBSERVATIONS.lock().unwrap();
            record.1.push([number, a, b, c, d, e, f]);
            record.0
        }
        fn #lseek(fd: u32, offset: i64, whence: u32) -> Result<i64, LlmlangError> #wrapper
        fn check(from: #from, result: i64, expected: Result<u64, #error>, words: Option<(i64, usize)>) {
            let mut file = #owner(27, 93);
            OBSERVATIONS.lock().unwrap().0 = result;
            assert_eq!(active_seek(&mut file, from).unwrap(), expected);
            assert_eq!((file.0, file.1), (27, 93));
            let calls = std::mem::take(&mut OBSERVATIONS.lock().unwrap().1);
            assert_eq!(calls, words.map(|(offset, origin)| [8, 27, offset as usize, origin, 0, 0, 0])
                .into_iter().collect::<Vec<_>>());
        }
        fn main() {
            use #from::*;
            use #error::*;
            check(Start(0), 0, Ok(0), Some((0, 0)));
            check(Start(i64::MAX as u64), i64::MAX, Ok(i64::MAX as u64), Some((i64::MAX, 0)));
            check(Start(i64::MAX as u64 + 1), 7, Err(InvalidInput), None);
            check(Start(u64::MAX), 7, Err(InvalidInput), None);
            check(Current(i64::MIN), 9, Ok(9), Some((i64::MIN, 1)));
            check(End(-2), 4, Ok(4), Some((-2, 2)));
            for (status, cause) in [(-22, InvalidInput), (-75, InvalidInput), (-29, Unsupported),
                (-1, PermissionDenied), (-13, PermissionDenied), (-30, PermissionDenied), (-4, Interrupted),
                (-28, StorageFull), (-122, StorageFull), (-38, Unsupported), (-95, Unsupported),
                (-4095, Other), (i64::MIN, Other)] {
                check(Current(-7), status, Err(cause), Some((-7, 1)));
            }
        }
    };
    let real = quote! {
        #witness_types
        use active_syscalls::{#lseek, LlmlangError};
        use std::{fs::OpenOptions, io::{Seek, Write}, os::fd::AsRawFd};
        fn main() {
            let path = std::env::args_os().nth(1).unwrap();
            let mut original = OpenOptions::new().create_new(true).read(true).write(true).open(path).unwrap();
            original.write_all(b"12345678").unwrap();
            let mut alias = original.try_clone().unwrap();
            let mut file = #owner(original.as_raw_fd(), 93);
            assert_eq!(active_seek(&mut file, #from::Start(3)).unwrap(), Ok(3));
            assert_eq!(alias.stream_position().unwrap(), 3);
            assert_eq!(active_seek(&mut file, #from::Current(-2)).unwrap(), Ok(1));
            assert_eq!(alias.stream_position().unwrap(), 1);
            assert_eq!(active_seek(&mut file, #from::Start(u64::MAX)).unwrap(), Err(#error::InvalidInput));
            assert_eq!(alias.stream_position().unwrap(), 1);
            assert_eq!(active_seek(&mut file, #from::End(-1)).unwrap(), Ok(7));
            assert_eq!(active_seek(&mut file, #from::Start(64)).unwrap(), Ok(64));
            assert_eq!(alias.stream_position().unwrap(), 64);
            assert_eq!(original.metadata().unwrap().len(), 8);
            assert_eq!((file.0, file.1), (original.as_raw_fd(), 93));
        }
    };
    for level in [0, 3] {
        let compiled = executable(work.path(), scripted.clone(), level, None)?;
        let observed = Command::new(compiled).output()?;
        assert!(observed.status.success(), "{:?}", observed);
        let inputs = &receipt["publications"]["syscalls"]["build_inputs"][format!("O{level}")];
        let built = server.call("build_package", json!({"package_name": "syscalls", "target": "linux-x86_64",
            "expected_version_hash": provider["publication_inputs"]["version_hash"], "expected_build_inputs": inputs,
            "optimize": level == 3}))?;
        assert_eq!(&built["build_inputs"], inputs);
        assert_eq!(built["exports"]["syscalls.lseek"], lseek.to_string());
        let compiled = executable(work.path(), real.clone(), level, Some(Path::new(built["artifact"].as_str().unwrap())))?;
        let observed = Command::new(compiled).arg(work.path().join(format!("file-{level}"))).output()?;
        assert!(observed.status.success(), "{:?}", observed);
    }
    println!("Comparison-only seek caller query {}", hash(&("llmlang-active-seek-caller-comparison/v1",
        &provider["caller_compatibility"]["query_hash"], caller.to_token_stream().to_string(),
        &provider["provider_lowering_hash"]))?);
    Ok(())
}
