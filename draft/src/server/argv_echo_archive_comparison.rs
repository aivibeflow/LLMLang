//! Compare the exact archived argv echo and hosted byte-preserving entry.

use super::{
    changes,
    framing_projection::emitted,
    native, obligations,
    stdio_entry_projection::{load_dependencies, STDLIB, SYSCALLS},
    stdlib_projection::{module, require_item},
    validation, Package, Program, Result, Server,
};
use llmlang_spg::{
    canonical_ast::{
        argv_echo_archive::{self, JOIN, PUSH},
        bootstrap_stdio::Provider,
        framing_stdout::{CLEANUP, FILE, STDOUT, WRITE_ALL},
        raw_hello_archive::{RAW, WRITE as WRITE_SYSCALL},
        BOOTSTRAP_LENGTH_CONTRACT as EMPTY,
    },
    semantic_identity::{body_hash, SemanticFunction},
};
use quote::{format_ident, quote, ToTokens};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
use syn::{parse_quote, File, ItemFn};

const EXAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/0002-echo");
const SNAPSHOT: &str = "95c6189649409d0a4b3b00ef1e9dca8f9b1ebe7f214fcd254755b5c37b5741f5";
const ENTRY: &str = "272f9d830d9151204ba977a6cb739316bcc57575985265f2b823ee0f167b4e0a";
const SIGNATURE: &str = "db81768e3d6e813f315bc28fb67fa8909a31cbbfdd7f181ddf5d7b968f63159d";
const TARGET: native::Target<'_> = native::LINUX_X86_64;
const TRAP: &str = "39c2bac38cc6a404e0448efeb1113004c3089fd70c1ea3a3e3e82f9fae774324";
const APPEND: &str = "b23280508fb94aa9e484831ecc5b76f51b1895066df417c0315121ff3dfb327b";
const WRITE: &str = "76aa5e88d18e07ff8ca9c2171c27413f339ed6b9533191f5e12bf5d8e8e35b34";
const FCNTL: &str = "c930fee5b24eff685fac413254799c9a87339c1d349b5158a92ec136194830ed";
const CLOSE: &str = "f110cded299a0c02ce07b3155baa9b8967a466786208f8aa0d16841fbf6b1fdd";

fn program() -> Result<Program> {
    let (program, snapshot) = Server::load_snapshot(Path::new(EXAMPLE))?;
    if program.unified || snapshot != SNAPSHOT {
        return Err(validation("changed archived argv echo executable"));
    }
    Ok(program)
}

fn lower(package: &Package) -> Result<(native::Output, [Provider; 4])> {
    let program = program()?;
    if package != &program.package() {
        return Err(validation("changed archived argv echo package"));
    }
    let directory = super::tests::private_state_directory();
    let mut server = Server::open(directory.path())?;
    load_dependencies(&mut server)?;
    let mut linked = server.validate(&program)?;
    let output = server.native_output(&program, &mut linked, TARGET)?;
    let stdlib = &server.state.snapshots[STDLIB];
    let syscalls = &server.state.snapshots[SYSCALLS];
    let closure: [(&str, &[&str], &Program); 13] = [
        (ENTRY, &[JOIN, PUSH, STDOUT, WRITE_ALL], &program),
        (JOIN, &[APPEND, TRAP], stdlib),
        (APPEND, &[], stdlib),
        (PUSH, &[], stdlib),
        (STDOUT, &[FCNTL], stdlib),
        (WRITE_ALL, &[WRITE], stdlib),
        (WRITE, &[WRITE_SYSCALL], stdlib),
        (CLEANUP, &[CLOSE], stdlib),
        (FCNTL, &[RAW], syscalls),
        (WRITE_SYSCALL, &[RAW], syscalls),
        (CLOSE, &[RAW], syscalls),
        (RAW, &[], syscalls),
        (TRAP, &[], syscalls),
    ];
    if !output.executable || !output.imports.is_empty() || output.calls.len() != closure.len() {
        return Err(validation(format!(
            "changed argv echo closure: {:?}",
            output.calls.keys()
        )));
    }
    for (caller, expected, owner) in closure {
        let edges = output
            .calls
            .get(caller)
            .ok_or_else(|| validation(format!("missing argv echo closure row {caller}")))?;
        if edges.len() != expected.len()
            || edges
                .iter()
                .map(|edge| edge.callee_impl_hash.as_str())
                .collect::<BTreeSet<_>>()
                != expected.iter().copied().collect()
        {
            return Err(validation(format!(
                "changed argv echo calls for {caller}: {edges:?}"
            )));
        }
        if !expected.is_empty() {
            let stored = owner.tables["verification_obligations"]
                .iter()
                .filter(|(_, row)| {
                    row["kind"] == "call_compatibility" && row["caller_impl_hash"] == caller
                })
                .map(|(id, row)| (id.clone(), row.clone()))
                .collect();
            if obligations::rows(
                &linked,
                &BTreeMap::from([(caller.to_owned(), edges.clone())]),
            )? != stored
            {
                return Err(validation(format!(
                    "changed archived argv echo obligations for {caller}"
                )));
            }
        }
    }
    let catalog = Server::native_catalog(stdlib)?;
    let selected = &output.calls[ENTRY];
    let mut providers = Vec::new();
    for (name, implementation, binding_scope) in [
        ("stdlib.join", JOIN, ("", "")),
        ("stdlib.push_value", PUSH, ("", "")),
        ("stdlib.io.stdout", STDOUT, TARGET),
        ("stdlib.io.write_all", WRITE_ALL, TARGET),
    ] {
        let edge = selected
            .iter()
            .find(|edge| edge.callee_impl_hash == implementation)
            .expect("checked edge");
        let actual = edge
            .binding
            .as_ref()
            .ok_or_else(|| validation("missing archived echo binding"))?;
        let expected = &catalog[name];
        if actual.interface != expected.pin
            || (actual.target_arch.as_str(), actual.target_os.as_str()) != TARGET
            || (actual.binding_arch.as_str(), actual.binding_os.as_str()) != binding_scope
            || expected.select(TARGET, &stdlib.tables["functions"])?
                != (binding_scope, implementation)
        {
            return Err(validation(format!(
                "changed argv echo selected provider {name}"
            )));
        }
        providers.push(Provider {
            version_hash: actual.interface.version_hash.clone(),
            snapshot_id: STDLIB.into(),
            qualified_interface: name.into(),
            interface_hash: actual.interface.interface_hash.clone(),
            required_contract_hash: edge.required_contract_hash.clone(),
            function_signature_hash: stdlib.tables["functions"][implementation]
                ["function_signature_hash"]
                .as_str()
                .ok_or_else(|| validation("missing echo provider signature"))?
                .into(),
            implementation_hash: implementation.into(),
        });
    }
    Ok((
        output,
        providers.try_into().expect("four exact archived providers"),
    ))
}

fn historical(item: &ItemFn, providers: &[Provider; 4]) -> Result<Value> {
    let [join, push, stdout, write] = [JOIN, PUSH, STDOUT, WRITE_ALL].map(native::source_symbol);
    let expected: ItemFn = parse_quote! {
        fn llmlang_main(args: LaunchArgs) -> ExitStatus {
            let mut output = #join(&(args)[..], b' ');
            #push(&mut (output), b'\n');
            let mut stream = match #stdout() {
                Ok(file) => file,
                Err(_) => return 1,
            };
            match #write(&mut stream, &output[..]) {
                Ok(()) => 0,
                Err(_) => 1,
            }
        }
    };
    if item.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(format!(
            "changed emitted argv echo entry: {}",
            item.to_token_stream()
        )));
    }
    argv_echo_archive::comparison_body(providers).map_err(validation)
}

fn checked_item(file: &File) -> Result<&ItemFn> {
    let record = format_ident!("Record_{FILE}");
    let cleanup = native::source_symbol(CLEANUP);
    let close = format_ident!("llmlang_syscall_close__{CLOSE}");
    let launch_args: syn::ItemType = parse_quote!(
        type LaunchArgs = Vec<Vec<u8>>;
    );
    for item in [
        quote!(
            type ExitStatus = i32;
        ),
        launch_args.to_token_stream(),
        quote! {
            fn main() {
                std::process::exit(llmlang_main(
                    std::env::args_os().skip(1)
                        .map(std::os::unix::ffi::OsStringExt::into_vec).collect()
                ));
            }
        },
    ] {
        require_item(&file.items, item)?;
    }
    let owner = module(&file.items, "llmlang_record_owner_0")?;
    let resource = module(owner, &format!("llmlang_resource_{FILE}"))?;
    require_item(
        resource,
        quote! {
            impl core::ops::Drop for #record {
                fn drop(&mut self) { #cleanup(self); }
            }
        },
    )?;
    require_item(
        owner,
        quote! {
            pub(crate) fn #cleanup(__llmlang_self: &mut #record) -> () {
                let _ = (__llmlang_self).__llmlang_resource_release(|fd| unsafe {
                    unsafe { #close((fd) as usize) }
                });
            }
        },
    )?;
    emitted(file, parse_quote!(llmlang_main))
}

/// Compare the full archived source and the ordinary hosted native lowering.
pub(super) fn compare(package: &Package) -> Result<BTreeMap<String, (String, String)>> {
    let (output, providers) = lower(package)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    let old = historical(checked_item(&file)?, &providers)?;
    let row = &package.tables["functions"][ENTRY];
    let source = row["canonical_body"]
        .as_str()
        .ok_or_else(|| validation("missing argv echo source"))?;
    if row["function_signature_hash"] != SIGNATURE
        || row["provided_contract_hash"] != EMPTY
        || llmlang_spg::target_scope(row).map_err(validation)? != ("", "")
        || changes::function_identity(
            &package.function_signature(row).map_err(validation)?.typed,
            &row["canonical_body"],
            EMPTY,
            ("", ""),
        )? != ENTRY
    {
        return Err(validation("changed archived argv echo identity"));
    }
    let canonical = argv_echo_archive::project(source, &providers).map_err(validation)?;
    for (before, after) in [
        ("args, b' '", "args, b','"),
        ("b'\\n'", "b' '"),
        ("&output[..]", "&output[1..]"),
        ("Ok(()) => 0", "Ok(()) => 1"),
    ] {
        let changed = source.replacen(before, after, 1);
        if changed == source || argv_echo_archive::project(&changed, &providers).is_ok() {
            return Err(validation(format!(
                "changed argv echo source control was not rejected: {before}"
            )));
        }
    }
    let function = SemanticFunction::new(SIGNATURE, canonical.clone(), EMPTY, TARGET.0, TARGET.1)
        .map_err(validation)?;
    let stage = llmlang_spg::unified_record_proto_json(
        &package.manifest,
        "functions",
        &function.impl_hash,
        &function.to_row().map_err(validation)?,
    );
    if !stage.is_err_and(|error| {
        error.to_string() == "functions: archived argv echo is available only for comparison"
    }) {
        return Err(validation("archived argv echo reached active staging"));
    }
    if old != canonical {
        return Err(validation(
            "archived argv echo canonical correspondence differs",
        ));
    }
    Ok(BTreeMap::from([(
        ENTRY.into(),
        (
            body_hash(&old).map_err(validation)?,
            body_hash(&canonical).map_err(validation)?,
        ),
    )]))
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn archived_argv_echo_preserves_non_utf8_and_owned_stdout_results() -> Result<()> {
    use std::{
        ffi::OsStr,
        fs,
        os::unix::ffi::OsStrExt,
        process::{Command, Stdio},
    };
    let package = program()?.package();
    let (output, providers) = lower(&package)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    let item = checked_item(&file)?;
    historical(item, &providers)?;
    let mut wrong = item.clone();
    let body = wrong.block.to_token_stream().to_string();
    let changed = body.replacen("& output [..]", "& output [1..]", 1);
    assert_ne!(body, changed);
    wrong.block = Box::new(syn::parse_str(&changed).map_err(validation)?);
    assert!(historical(&wrong, &providers).is_err());
    let directory = super::tests::private_state_directory();
    let artifact = directory.path().join("archived_argv_echo");
    for optimize in [false, true] {
        native::compile(&output, &artifact, TARGET, false, optimize, None)?;
        for (args, bytes) in [
            (&[][..], &b"\n"[..]),
            (
                &[&b"\xff"[..], &b""[..], &b"two words"[..]][..],
                &b"\xff  two words\n"[..],
            ),
            (&[&b""[..], &b""[..]][..], &b" \n"[..]),
        ] {
            let run = Command::new(&artifact)
                .args(args.iter().map(|item| OsStr::from_bytes(item)))
                .output()?;
            assert!(run.status.success());
            assert_eq!(run.stdout, bytes);
            assert!(run.stderr.is_empty());
        }
        let sink = fs::OpenOptions::new().write(true).open("/dev/full")?;
        let run = Command::new(&artifact)
            .arg("written")
            .stdout(Stdio::from(sink))
            .output()?;
        assert_eq!(run.status.code(), Some(1));
        assert!(run.stderr.is_empty());
    }
    Ok(())
}
