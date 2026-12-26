//! U018 comparison for the archived framing stdout adapter.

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
        framing_stdout::{self, CLEANUP, STDOUT, WRITE_ALL},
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

pub(super) const OUTPUT: &str = "0f7252112d269092bf1a4dcbe2b567191ff43bab5187be817003af2d48e00fe8";
const SIGNATURE: &str = "46d0cfe4026a0ed966840c2f21bd2e610b8ad90a28d43a596424a182e5241d94";
const CONTRACT: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";
const EXPORT: &str = "bootstrap_spg_framing.archive_stdout";
const WRITE: &str = "76aa5e88d18e07ff8ca9c2171c27413f339ed6b9533191f5e12bf5d8e8e35b34";
const FCNTL_SYSCALL: &str = "c930fee5b24eff685fac413254799c9a87339c1d349b5158a92ec136194830ed";
const WRITE_SYSCALL: &str = "964206d68d5b014cbed8f8e84a1e256e89f3202e777b22cabbf7836c662edc88";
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
    let row = &package.tables["functions"][OUTPUT];
    let signature = package.function_signature(row).map_err(validation)?;
    if llmlang_spg::target_scope(row).map_err(validation)? != ("", "")
        || row["function_signature_hash"] != SIGNATURE
        || row["provided_contract_hash"] != CONTRACT
        || changes::function_identity(&signature.typed, &row["canonical_body"], CONTRACT, ("", ""))?
            != OUTPUT
        || package.tables["bindings"]
            .values()
            .any(|binding| binding["impl_hash"] == OUTPUT)
    {
        return Err(validation("changed private framing stdout identity"));
    }

    let output = native::lower(
        OWNER,
        &linked,
        &BTreeMap::from([(EXPORT.into(), OUTPUT.into())]),
        &bindings,
        &server.native_owners(&program, &linked)?,
        TARGET,
        None,
        None,
        None,
    )?;
    let name = native::source_symbol(OUTPUT).to_string();
    if output.executable
        || !output.imports.is_empty()
        || output.exports != serde_json::json!({(EXPORT): name})
    {
        return Err(validation("changed private framing stdout lowering root"));
    }
    let stdlib = &server.state.snapshots[STDLIB];
    let syscalls = &server.state.snapshots[SYSCALLS];
    let closure: [(&str, &[&str], Option<&str>); 9] = [
        (OUTPUT, &[STDOUT, WRITE_ALL], None),
        (STDOUT, &[FCNTL_SYSCALL], Some(STDLIB)),
        (WRITE_ALL, &[WRITE], Some(STDLIB)),
        (WRITE, &[WRITE_SYSCALL], Some(STDLIB)),
        (CLEANUP, &[CLOSE_SYSCALL], Some(STDLIB)),
        (FCNTL_SYSCALL, &[RAW], Some(SYSCALLS)),
        (WRITE_SYSCALL, &[RAW], Some(SYSCALLS)),
        (CLOSE_SYSCALL, &[RAW], Some(SYSCALLS)),
        (RAW, &[], None),
    ];
    if output.calls.len() != closure.len() {
        return Err(validation(format!(
            "changed framing stdout closure: {:?}",
            output.calls.keys()
        )));
    }
    for (caller, expected, owner) in closure {
        let edges = output
            .calls
            .get(caller)
            .ok_or_else(|| validation("missing framing stdout closure row"))?;
        if edges
            .iter()
            .map(|edge| edge.callee_impl_hash.as_str())
            .collect::<BTreeSet<_>>()
            != expected.iter().copied().collect()
            || edges.len() != expected.len()
        {
            return Err(validation(format!(
                "changed framing stdout calls for {caller}"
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
                "changed framing stdout obligations for {caller}"
            )));
        }
    }
    let selected = Server::native_catalog(stdlib)?;
    let calls = &output.calls[OUTPUT];
    let mut providers = Vec::new();
    for (name, implementation) in [
        ("stdlib.io.stdout", STDOUT),
        ("stdlib.io.write_all", WRITE_ALL),
    ] {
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
            return Err(validation("changed framing stdout selected provider pin"));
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
        ("syscalls.fcntl", FCNTL_SYSCALL),
        ("syscalls.write", WRITE_SYSCALL),
        ("syscalls.close", CLOSE_SYSCALL),
    ] {
        if syscalls[name].select(TARGET, &linked.tables["functions"])? != (TARGET, pin) {
            return Err(validation("changed framing stdout syscall selection"));
        }
    }
    Ok((
        output,
        providers.try_into().expect("two archived providers"),
    ))
}

fn historical(item: &ItemFn, providers: &[Provider; 2]) -> Result<Value> {
    let [symbol, acquire, write] = [OUTPUT, STDOUT, WRITE_ALL].map(native::source_symbol);
    let expected: ItemFn = parse_quote! {
        pub fn #symbol(bytes: &[u8]) -> I32 {
            let mut stdout = match #acquire() {
                Ok(file) => file,
                Err(_) => return 2,
            };
            match #write(&mut stdout, bytes) {
                Ok(()) => 0,
                Err(_) => 2,
            }
        }
    };
    if item.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(format!(
            "changed emitted framing stdout body: {}",
            item.to_token_stream()
        )));
    }
    framing_stdout::comparison_body(providers).map_err(validation)
}

fn checked_item(file: &File) -> Result<&ItemFn> {
    let expected: syn::ItemType = parse_quote!(
        type I32 = i32;
    );
    let mut aliases = file.items.iter().filter_map(|item| match item {
        syn::Item::Type(alias) if alias.ident == "I32" => Some(alias),
        _ => None,
    });
    if aliases
        .next()
        .map(|alias| alias.to_token_stream().to_string())
        != Some(expected.to_token_stream().to_string())
        || aliases.next().is_some()
    {
        return Err(validation("changed native I32 type for framing stdout"));
    }
    super::stdio_transfer_projection::check_archived_linux_file_owner(file)?;
    emitted(file, native::source_symbol(OUTPUT))
}

fn comparison_only(body: &Value) -> Result<()> {
    let mut changed = body.clone();
    changed["body"]["cleanup"]["implementation"] = serde_json::json!(STDOUT);
    if body_hash(&changed).is_ok() {
        return Err(validation("framing stdout accepted substituted cleanup"));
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
                .contains("archived framing stdout is available only for comparison")
        }) {
            return Err(validation(
                "framing stdout comparison reached storage or graph admission",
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
    let source = package.tables["functions"][OUTPUT]["canonical_body"]
        .as_str()
        .expect("pinned stdout source");
    for (original, replacement) in [
        ("return 2", "return 0"),
        ("&mut stdout", "&stdout"),
        ("Ok(()) => 0", "Ok(()) => 2"),
        ("bytes)", "&bytes[1..])"),
    ] {
        let changed = source.replace(original, replacement);
        if changed == source || framing_stdout::project(&changed, &providers).is_ok() {
            return Err(validation(format!(
                "archived framing stdout accepted a changed operation: {original}"
            )));
        }
    }
    let named = framing_stdout::project(source, &providers).map_err(validation)?;
    let native = historical(item, &providers)?;
    comparison_only(&named)?;
    if native != named {
        return Err(validation("changed framing stdout comparison identity"));
    }
    Ok((
        body_hash(&native).map_err(validation)?,
        body_hash(&named).map_err(validation)?,
    ))
}

/// Observe the exact emitted adapter on regular, full and read-only descriptors.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn archived_framing_stdout_preserves_results_and_descriptor_lifetimes() -> Result<()> {
    use super::native_projection::PACKAGES;
    use quote::quote;
    use std::{
        fs,
        process::{Command, Stdio},
    };

    let package = Server::load_snapshot(&Path::new(PACKAGES).join(crate::framing_projection::ARCHIVE))?
        .0
        .package();
    let (output, providers) = lower(&package)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    let symbol = native::source_symbol(OUTPUT);
    let item = checked_item(&file)?;
    historical(item, &providers)?;
    let mut changed = item.clone();
    let Some(syn::Stmt::Expr(syn::Expr::Match(result), None)) = changed.block.stmts.last_mut()
    else {
        return Err(validation("missing emitted framing stdout result"));
    };
    result.arms[1].body = Box::new(parse_quote!(0));
    assert!(historical(&changed, &providers).is_err());

    let driver = quote! {
        fn main() {
            let expected: i32 = std::env::args().nth(1).unwrap().parse().unwrap();
            let descriptors = || std::fs::read_dir("/proc/self/fd").unwrap().count();
            let before = descriptors();
            for _ in 0..16 {
                assert_eq!(#symbol(b"archived\0bytes\n"), expected);
                assert_eq!(descriptors(), before);
                assert!(std::fs::metadata("/proc/self/fd/1").is_ok());
            }
        }
    };
    let directory = super::tests::private_state_directory();
    let source = directory.path().join("framing_stdout.rs");
    let binary = directory.path().join("framing_stdout");
    let sink = directory.path().join("stdout");
    let read_only = directory.path().join("read_only");
    fs::write(&read_only, b"unchanged")?;
    fs::write(&source, format!("{}\n{driver}", output.source))?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for level in ["opt-level=0", "opt-level=3"] {
        let compiled = Command::new(&rustc)
            .args(["--edition=2021", "-C", level])
            .arg(&source)
            .arg("-o")
            .arg(&binary)
            .output()?;
        assert!(
            compiled.status.success(),
            "{level}: {}",
            String::from_utf8_lossy(&compiled.stderr)
        );
        for (status, stdout) in [
            ("0", fs::File::create(&sink)?),
            ("2", fs::File::options().write(true).open("/dev/full")?),
            ("2", fs::File::open(&read_only)?),
        ] {
            let run = Command::new(&binary)
                .arg(status)
                .stdout(Stdio::from(stdout))
                .output()?;
            assert!(
                run.status.success(),
                "{level} {status}: {}",
                String::from_utf8_lossy(&run.stderr)
            );
        }
        assert_eq!(fs::read(&sink)?, b"archived\0bytes\n".repeat(16));
        assert_eq!(fs::read(&read_only)?, b"unchanged");
    }
    Ok(())
}
