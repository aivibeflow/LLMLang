//! U018 comparison for the archived framing file reader.

use super::{
    changes,
    framing_projection::{emitted, OWNER},
    native,
    native_projection::shipped,
    obligations,
    stdio_entry_projection::{load_dependencies, STDLIB, SYSCALLS},
    validation, Package, Result, Server,
};
use llmlang_spg::{
    canonical_ast::{
        bootstrap_stdio::Provider,
        framing_read_file::{self, ACCESS, CREATION, ERROR, OPEN, OPTIONS, OUTCOME, READ},
        framing_stdout::CLEANUP,
    },
    semantic_identity::{body_hash, SemanticFunction},
};
use quote::ToTokens;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
use syn::{parse_quote, File, ItemFn};

pub(super) const READ_FILE: &str =
    "1fad70e06a6e9a29ac81e9ebd7e6044105e3c5dd0485672a5e17121d897fdc82";
const SIGNATURE: &str = "5da974e5832cde0c392bfa34835f00907a9cb49008d905a88fad19244a092053";
const CONTRACT: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";
const EXPORT: &str = "bootstrap_spg_framing.archive_read_file";

const C_STRING: &str = "b4199476d83affc7e4b6f99a177496bdb6113947095c888f1331a40bfc42bcba";
const SCAN: &str = "92393a1195a5c28ed2637f49e08fa837a85508c86706fd42ac58521af22d1e4a";
const APPEND: &str = "b23280508fb94aa9e484831ecc5b76f51b1895066df417c0315121ff3dfb327b";
const TRAP: &str = "39c2bac38cc6a404e0448efeb1113004c3089fd70c1ea3a3e3e82f9fae774324";
const OPENAT_SYSCALL: &str = "e72cff0645c9ff149adeb33ddc72038e3613632c52596644c76bbfc0096f4d41";
const STAT_SYSCALL: &str = "69fbc5a1878bb32d9bd16aab579c45d7c5df6ab95a84b9100ac3cdc43f2d912e";
const FSTAT_SYSCALL: &str = "507db3c4e002153baf031401628a6fa66a0e0d43c55492db6bdc7b15111ba93f";
const READ_SYSCALL: &str = "3c031b9d4aeaeabca997a31c3b7210f6c4631d06176e3a1ed3ca1d73007ee04e";
const CLOSE_SYSCALL: &str = "f110cded299a0c02ce07b3155baa9b8967a466786208f8aa0d16841fbf6b1fdd";
const RAW: &str = "19658493cb4c10f2de01323bd32426b74f36e3e869b080e9de3f50b26b3fded7";
const TARGET: native::Target<'_> = native::LINUX_X86_64;

fn lower(package: &Package) -> Result<(native::Output, [Provider; 2])> {
    let program = shipped(OWNER, package)?;
    let directory = super::tests::private_state_directory();
    let mut server = Server::open(directory.path())?;
    load_dependencies(&mut server)?;
    let linked = server.combined_package(&program)?;
    let bindings = server.native_catalogs(&program)?;
    let row = &package.tables["functions"][READ_FILE];
    let signature = package.function_signature(row).map_err(validation)?;
    if llmlang_spg::target_scope(row).map_err(validation)? != ("", "")
        || row["function_signature_hash"] != SIGNATURE
        || row["provided_contract_hash"] != CONTRACT
        || changes::function_identity(&signature.typed, &row["canonical_body"], CONTRACT, ("", ""))?
            != READ_FILE
        || package.tables["bindings"]
            .values()
            .any(|binding| binding["impl_hash"] == READ_FILE)
    {
        return Err(validation("changed private framing file reader identity"));
    }

    let output = native::lower(
        OWNER,
        &linked,
        &BTreeMap::from([(EXPORT.into(), READ_FILE.into())]),
        &bindings,
        &server.native_owners(&program, &linked)?,
        TARGET,
        None,
        None,
        None,
    )?;
    let name = native::source_symbol(READ_FILE).to_string();
    if output.executable
        || !output.imports.is_empty()
        || output.exports != serde_json::json!({(EXPORT): name})
    {
        return Err(validation(
            "changed private framing file reader lowering root",
        ));
    }
    let stdlib = &server.state.snapshots[STDLIB];
    let syscalls = &server.state.snapshots[SYSCALLS];
    let closure: [(&str, &[&str], Option<&str>); 14] = [
        (READ_FILE, &[OPEN, READ], None),
        (
            OPEN,
            &[C_STRING, OPENAT_SYSCALL, STAT_SYSCALL, FSTAT_SYSCALL],
            Some(STDLIB),
        ),
        (READ, &[READ_SYSCALL], Some(STDLIB)),
        (CLEANUP, &[CLOSE_SYSCALL], Some(STDLIB)),
        (C_STRING, &[SCAN, APPEND, TRAP], Some(STDLIB)),
        (SCAN, &[], Some(STDLIB)),
        (APPEND, &[], Some(STDLIB)),
        (TRAP, &[], None),
        (OPENAT_SYSCALL, &[RAW], Some(SYSCALLS)),
        (STAT_SYSCALL, &[RAW], Some(SYSCALLS)),
        (FSTAT_SYSCALL, &[RAW], Some(SYSCALLS)),
        (READ_SYSCALL, &[RAW], Some(SYSCALLS)),
        (CLOSE_SYSCALL, &[RAW], Some(SYSCALLS)),
        (RAW, &[], None),
    ];
    if output.calls.len() != closure.len() {
        return Err(validation(format!(
            "changed framing file reader closure: {:?}",
            output.calls.keys()
        )));
    }
    for (caller, expected, owner) in closure {
        let edges = output
            .calls
            .get(caller)
            .ok_or_else(|| validation("missing framing file reader closure row"))?;
        let actual = edges
            .iter()
            .map(|edge| edge.callee_impl_hash.as_str())
            .collect::<BTreeSet<_>>();
        if actual != expected.iter().copied().collect() || edges.len() != expected.len() {
            return Err(validation(format!(
                "changed framing file reader calls for {caller}: expected {expected:?}, found {actual:?} ({} edges)",
                edges.len()
            )));
        }
        if expected.is_empty() {
            continue;
        }
        let tables = owner
            .map(|id| &server.state.snapshots[id].tables)
            .unwrap_or(&package.tables);
        let stored = tables["verification_obligations"]
            .iter()
            .filter(|(_, row)| {
                row["kind"] == "call_compatibility" && row["caller_impl_hash"] == caller
            })
            .map(|(id, row)| (id.clone(), row.clone()))
            .collect();
        if obligations::rows(&linked, &BTreeMap::from([(caller.into(), edges.clone())]))? != stored
        {
            return Err(validation(format!(
                "changed framing file reader obligations for {caller}"
            )));
        }
    }
    let selected = Server::native_catalog(stdlib)?;
    let calls = &output.calls[READ_FILE];
    let mut providers = Vec::new();
    for (name, implementation) in [("stdlib.io.open", OPEN), ("stdlib.io.read", READ)] {
        let edge = calls
            .iter()
            .find(|edge| edge.callee_impl_hash == implementation)
            .expect("closed edge checked");
        let binding = edge
            .binding
            .as_ref()
            .ok_or_else(|| validation("missing archived stdlib binding"))?;
        let expected = &selected[name];
        if binding.interface != expected.pin
            || (binding.target_arch.as_str(), binding.target_os.as_str()) != TARGET
            || (binding.binding_arch.as_str(), binding.binding_os.as_str()) != TARGET
            || expected.select(TARGET, &stdlib.tables["functions"])? != (TARGET, implementation)
        {
            return Err(validation(
                "changed framing file reader selected provider pin",
            ));
        }
        let signature = stdlib.tables["functions"][implementation]["function_signature_hash"]
            .as_str()
            .ok_or_else(|| validation("missing archived stdlib signature"))?;
        providers.push(Provider {
            version_hash: binding.interface.version_hash.clone(),
            snapshot_id: STDLIB.into(),
            qualified_interface: name.into(),
            interface_hash: binding.interface.interface_hash.clone(),
            required_contract_hash: edge.required_contract_hash.clone(),
            function_signature_hash: signature.into(),
            implementation_hash: implementation.into(),
        });
    }
    // Require the kernel rows to be present at their original archived scope.
    let syscalls = Server::native_catalog(syscalls)?;
    for (name, pin) in [
        ("syscalls.openat", OPENAT_SYSCALL),
        ("syscalls.stat", STAT_SYSCALL),
        ("syscalls.fstat", FSTAT_SYSCALL),
        ("syscalls.read", READ_SYSCALL),
        ("syscalls.close", CLOSE_SYSCALL),
    ] {
        if syscalls[name].select(TARGET, &linked.tables["functions"])? != (TARGET, pin) {
            return Err(validation("changed framing file reader syscall selection"));
        }
    }
    Ok((
        output,
        providers.try_into().expect("two archived providers"),
    ))
}

fn historical(item: &ItemFn, providers: &[Provider; 2]) -> Result<Value> {
    let [symbol, open, read] = [READ_FILE, OPEN, READ].map(native::source_symbol);
    let options = quote::format_ident!("Record_{OPTIONS}");
    let access = quote::format_ident!("Constant_{ACCESS}");
    let creation = quote::format_ident!("Constant_{CREATION}");
    let outcome = quote::format_ident!("Constant_{OUTCOME}");
    let error = quote::format_ident!("Constant_{ERROR}");
    let expected: ItemFn = parse_quote! {
        pub fn #symbol(path: &[u8], bytes: &mut [u8]) -> Usize {
            let options = #options {
                access: #access::ReadOnly,
                creation: #creation::OpenExisting,
                truncate: false,
                append: false
            };
            let mut file = match #open(path, options) {
                Ok(file) => file,
                Err(_) => return 0,
            };
            let mut length: Usize = 0;
            loop {
                match #read(&mut file, &mut bytes[length..]) {
                    Ok(#outcome::Bytes(count)) => {
                        length += count as Usize;
                        if length == <[_]>::len(&(bytes)[..]) {
                            return 1;
                        }
                    }
                    Ok(#outcome::Eof) => return length + 2,
                    Err(#error::Interrupted) => continue,
                    _ => return 0,
                }
            }
        }
    };
    if item.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(format!(
            "changed emitted framing file reader body: {}",
            item.to_token_stream()
        )));
    }
    framing_read_file::comparison_body(providers).map_err(validation)
}

fn checked_item(file: &File) -> Result<&ItemFn> {
    let expected: syn::ItemType = parse_quote!(
        type Usize = usize;
    );
    let mut aliases = file.items.iter().filter_map(|item| match item {
        syn::Item::Type(alias) if alias.ident == "Usize" => Some(alias),
        _ => None,
    });
    if aliases
        .next()
        .map(|alias| alias.to_token_stream().to_string())
        != Some(expected.to_token_stream().to_string())
        || aliases.next().is_some()
    {
        return Err(validation("changed native Usize for framing file reader"));
    }
    super::stdio_transfer_projection::check_archived_linux_file_owner(file)?;
    emitted(file, native::source_symbol(READ_FILE))
}

fn comparison_only(body: &Value) -> Result<()> {
    let mut changed = body.clone();
    changed["body"]["cleanup"]["implementation"] = serde_json::json!(OPEN);
    if body_hash(&changed).is_ok() {
        return Err(validation(
            "framing file reader accepted substituted cleanup",
        ));
    }
    let mut package = Package::empty(llmlang_spg::Manifest {
        language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    })
    .as_unified_profile()
    .map_err(validation)?;
    let function =
        SemanticFunction::new(SIGNATURE, body.clone(), CONTRACT, "", "").map_err(validation)?;
    let row = function.to_row().map_err(validation)?;
    let storage = llmlang_spg::unified_record_proto_json(
        &package.manifest,
        "functions",
        &function.impl_hash,
        &row,
    );
    package
        .tables
        .get_mut("functions")
        .expect("unified function table")
        .insert(function.impl_hash, row);
    for result in [
        storage.map(|_| ()),
        llmlang_spg::Graph::from_named_package(&package, Some(OWNER)).map(|_| ()),
        llmlang_spg::Graph::from_linked_package(&package, Some(OWNER)).map(|_| ()),
    ] {
        if !result.is_err_and(|error| {
            error
                .to_string()
                .contains("archived framing file reader is available only for comparison")
        }) {
            return Err(validation(
                "framing file reader comparison reached storage or graph admission",
            ));
        }
    }
    Ok(())
}

/// Compare the complete named and emitted adapter against the original resource closure.
pub(super) fn compare(package: &Package) -> Result<(String, String)> {
    let (output, providers) = lower(package)?;
    let file: File = syn::parse_file(&output.source).map_err(validation)?;
    let item = checked_item(&file)?;
    let source = package.tables["functions"][READ_FILE]["canonical_body"]
        .as_str()
        .expect("pinned file reader source");
    for (original, replacement) in [
        ("ReadOnly", "ReadWrite"),
        ("length ..", "0 .."),
        ("length += count", "length = count"),
        ("length + 2", "length + 3"),
        ("Interrupted) => continue", "Interrupted) => return 0"),
        ("_ => return 0", "_ => return 1"),
    ] {
        let changed = source.replace(original, replacement);
        if changed == source || framing_read_file::project(&changed, &providers).is_ok() {
            return Err(validation(format!(
                "archived framing file reader accepted a changed operation: {original}"
            )));
        }
    }
    let named = framing_read_file::project(source, &providers).map_err(validation)?;
    let native = historical(item, &providers)?;
    comparison_only(&named)?;
    if native != named {
        return Err(validation(
            "changed framing file reader comparison identity",
        ));
    }
    Ok((
        body_hash(&native).map_err(validation)?,
        body_hash(&named).map_err(validation)?,
    ))
}

/// Observe the exact Linux artifact and refuse a changed native EINTR arm.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn archived_framing_file_reader_preserves_prefix_status_and_cleanup() -> Result<()> {
    use super::native_projection::PACKAGES;
    use quote::{format_ident, quote};
    use std::{fs, process::Command};

    let package = Server::load_snapshot(&Path::new(PACKAGES).join(crate::framing_projection::ARCHIVE))?
        .0
        .package();
    let (output, providers) = lower(&package)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    let item = checked_item(&file)?;
    historical(item, &providers)?;
    let mut changed = item.clone();
    let error = format_ident!("Constant_{ERROR}");
    let original = changed.block.to_token_stream().to_string();
    let altered = original.replacen(
        &quote!(Err(#error::Interrupted) => continue).to_string(),
        &quote!(Err(#error::Interrupted) => return 0).to_string(),
        1,
    );
    assert_ne!(original, altered);
    changed.block = Box::new(syn::parse_str(&altered).map_err(validation)?);
    assert!(historical(&changed, &providers).is_err());

    let symbol = native::source_symbol(READ_FILE);
    let driver = quote! {
        fn main() {
            let descriptors = || std::fs::read_dir("/proc/self/fd").unwrap().count();
            let before = descriptors();
            let visit = |path: &[u8], capacity: usize, status: usize, prefix: &[u8]| {
                let mut bytes = [165u8; 10];
                assert_eq!(#symbol(path, &mut bytes[1..1 + capacity]), status);
                assert_eq!(&bytes[1..1 + prefix.len()], prefix);
                assert_eq!(bytes[0], 165);
                assert!(bytes[1 + prefix.len()..].iter().all(|&byte| byte == 165));
                assert_eq!(descriptors(), before);
            };
            for _ in 0..8 {
                visit(b"regular", 0, 0, b"");
                visit(b"regular", 2, 1, b"a\0");
                visit(b"regular", 3, 1, b"a\0b");
                visit(b"regular", 8, 5, b"a\0b");
                visit(b"empty", 8, 2, b"");
                visit(b"absent", 8, 0, b"");
                visit(b"regular\0ignored", 8, 0, b"");
                visit(b"directory", 8, 0, b"");
            }
        }
    };
    let directory = super::tests::private_state_directory();
    let source = directory.path().join("framing_read_file.rs");
    let binary = directory.path().join("framing_read_file");
    fs::write(directory.path().join("regular"), b"a\0b")?;
    fs::write(directory.path().join("empty"), b"")?;
    fs::create_dir(directory.path().join("directory"))?;
    fs::write(&source, format!("{}\n{driver}", output.source))?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for level in ["opt-level=0", "opt-level=3"] {
        let build = Command::new(&rustc)
            .args(["--edition=2021", "-C", level])
            .arg(&source)
            .arg("-o")
            .arg(&binary)
            .output()?;
        assert!(
            build.status.success(),
            "{level}: {}",
            String::from_utf8_lossy(&build.stderr)
        );
        let run = Command::new(&binary)
            .current_dir(directory.path())
            .output()?;
        assert!(
            run.status.success(),
            "{level}: {}",
            String::from_utf8_lossy(&run.stderr)
        );
    }
    Ok(())
}
