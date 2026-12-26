//! Compare the exact freestanding stdout example and archived writer closure.

use super::{
    changes,
    framing_projection::emitted,
    native, obligations,
    stdio_entry_projection::{load_dependencies, SYSCALLS},
    stdlib_projection::require_item,
    validation, Package, Program, Result, Server,
};
use llmlang_spg::{
    canonical_ast::{
        bootstrap_stdio::Provider,
        raw_hello_archive::{self, MESSAGE, RAW, WRITE},
        BOOTSTRAP_LENGTH_CONTRACT as EMPTY,
    },
    semantic_identity::{body_hash, SemanticFunction},
};
use quote::{format_ident, quote, ToTokens};
use serde_json::Value;
use std::{collections::BTreeMap, path::Path};
use syn::{parse_quote, File, ItemFn};

const EXAMPLE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/0009-syscall-hello-world"
);
const SNAPSHOT: &str = "d3fdb3b7256c739a498c1852915aa9115f7d2435e3f5894dfd252442f648f0d1";
const ENTRY: &str = "de50acaf4cc8402e6f8f147e43c49d919d35a95a7020b5022009beecca274c1f";
const ENTRY_SIGNATURE: &str = "d2b7b1e4cf2da8dd72357b07d33b41a272c5770015e917ac85fdcd25dd83827c";
const BUILTIN: &str = "d0526cf34cc93eb289651b5201d37f7a698bf0cbbdc7f10014e7a1631d66ca1f";
const TARGET: native::Target<'_> = native::LINUX_X86_64;

fn program() -> Result<Program> {
    let (program, snapshot) = Server::load_snapshot(Path::new(EXAMPLE))?;
    if program.unified || snapshot != SNAPSHOT {
        return Err(validation("changed archived raw hello executable"));
    }
    Ok(program)
}

fn lower(package: &Package) -> Result<(native::Output, Provider)> {
    let program = program()?;
    if package != &program.package() {
        return Err(validation("changed archived raw hello package"));
    }
    let directory = super::tests::private_state_directory();
    let mut server = Server::open(directory.path())?;
    load_dependencies(&mut server)?;
    let mut linked = server.validate(&program)?;
    let output = server.native_output(&program, &mut linked, TARGET)?;
    if !output.executable || !output.imports.is_empty() || output.calls.len() != 3 {
        return Err(validation(format!(
            "changed archived raw hello closure: {:?}",
            output.calls.keys()
        )));
    }
    let syscalls = &server.state.snapshots[SYSCALLS];
    let builtin = &server.state.snapshots[BUILTIN];
    let catalog = Server::native_catalog(syscalls)?;
    let binding = &catalog["syscalls.write"];
    let row = &syscalls.tables["functions"][WRITE];
    let signature = syscalls
        .package()
        .function_signature(row)
        .map_err(validation)?;
    if binding.select(TARGET, &syscalls.tables["functions"])? != (TARGET, WRITE)
        || llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?
            != "(fd: U32, buf: ReadBuffer<count>, count: Usize) -> AbiResult"
        || row["provided_contract_hash"] != EMPTY
        || changes::function_identity(&signature.typed, &row["canonical_body"], EMPTY, TARGET)?
            != WRITE
    {
        return Err(validation("changed archived raw hello syscall binding"));
    }
    for (caller, callee, owner) in [(ENTRY, WRITE, &program), (WRITE, RAW, syscalls)] {
        let edges = output
            .calls
            .get(caller)
            .ok_or_else(|| validation("missing archived call"))?;
        let mut resolved = edges.iter();
        let edge = resolved
            .next()
            .ok_or_else(|| validation("missing archived call edge"))?;
        let scope = edge
            .binding
            .as_ref()
            .ok_or_else(|| validation("missing archived binding"))?;
        let expected = if caller == ENTRY {
            binding.pin.clone()
        } else {
            Server::native_catalog(builtin)?["builtin.syscall"]
                .pin
                .clone()
        };
        if resolved.next().is_some()
            || edge.callee_impl_hash != callee
            || edge.required_contract_hash != EMPTY
            || scope.interface != expected
            || (scope.target_arch.as_str(), scope.target_os.as_str()) != TARGET
            || (scope.binding_arch.as_str(), scope.binding_os.as_str()) != TARGET
        {
            return Err(validation(format!(
                "changed archived raw hello binding for {caller}: {edge:?}"
            )));
        }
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
                "changed archived raw hello obligation for {caller}"
            )));
        }
    }
    if output.calls.get(RAW).is_none_or(|edges| !edges.is_empty()) {
        return Err(validation("changed archived raw syscall leaf"));
    }
    let writer = Provider {
        version_hash: binding.pin.version_hash.clone(),
        snapshot_id: SYSCALLS.into(),
        qualified_interface: binding.pin.name.clone(),
        interface_hash: binding.pin.interface_hash.clone(),
        required_contract_hash: binding.pin.required_contract_hash.clone(),
        function_signature_hash: row["function_signature_hash"]
            .as_str()
            .expect("checked signature")
            .into(),
        implementation_hash: WRITE.into(),
    };
    Ok((output, writer))
}

fn wrapper() -> syn::Ident {
    format_ident!("llmlang_syscall_write__{WRITE}")
}

fn historical(item: &ItemFn, writer: &Provider) -> Result<Value> {
    let message = syn::LitByteStr::new(MESSAGE, proc_macro2::Span::call_site());
    let write = wrapper();
    let expected: ItemFn = parse_quote! {
        fn llmlang_main() -> ExitStatus {
            let stdout = 1;
            let message = #message;
            let mut sent = 0;
            while sent < <[_]>::len(&(message)[..]) {
                let remaining = &message[sent..];
                let written = unsafe { unsafe {
                    #write((stdout) as usize, (remaining) as *const _ as *const u8 as usize,
                        (<[_]>::len(&(remaining)[..])) as usize)
                } };
                if written == -EINTR { continue; }
                if written <= 0 { return 1; }
                sent += written as Usize;
            }
            return 0;
        }
    };
    if item.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(format!(
            "changed emitted raw hello body: {}",
            item.to_token_stream()
        )));
    }
    raw_hello_archive::comparison_body(writer).map_err(validation)
}

fn checked_item(file: &File) -> Result<&ItemFn> {
    if !file
        .attrs
        .iter()
        .any(|attribute| attribute.path().is_ident("no_std"))
        || !file
            .attrs
            .iter()
            .any(|attribute| attribute.path().is_ident("no_main"))
    {
        return Err(validation("archived raw hello lost freestanding scope"));
    }
    let raw = native::source_symbol(RAW);
    let write = wrapper();
    for expected in [
        quote!(
            type ExitStatus = i32;
        ),
        quote!(
            type Usize = usize;
        ),
        quote!(
            type AbiResult = isize;
        ),
        quote!(
            const EINTR: isize = 4;
        ),
        quote! {
            pub unsafe fn #write(word_0: usize, word_1: usize, word_2: usize) -> isize {
                unsafe { #raw(1u16 as usize, word_0, word_1, word_2, 0, 0, 0) }
            }
        },
        quote! {
            #[deny(unsafe_op_in_unsafe_fn)]
            unsafe fn #raw(number: Usize, arg0: Usize, arg1: Usize, arg2: Usize,
                arg3: Usize, arg4: Usize, arg5: Usize) -> AbiResult {
                unsafe { invoke_syscall(number, [arg0, arg1, arg2, arg3, arg4, arg5]) }
            }
        },
        quote! {
            #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
            unsafe fn invoke_syscall(number: Usize, words: [Usize; 6]) -> AbiResult {
                if matches!(number, 15 | 58 | 335) { return -38; }
                unsafe { raw_syscall(number, words) }
            }
        },
        quote! {
            #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
            unsafe fn raw_syscall(number: usize, args: [usize; 6]) -> isize {
                let mut result = number as isize;
                unsafe {
                    asm!(
                        "syscall",
                        inlateout("rax") result,
                        in("rdi") args[0], in("rsi") args[1], in("rdx") args[2],
                        in("r10") args[3], in("r8") args[4], in("r9") args[5],
                        lateout("rcx") _, lateout("r11") _, options(nostack),
                    );
                }
                result
            }
        },
        quote! {
            extern "C" fn llmlang_entry() -> ! {
                llmlang_initialize_runtime();
                let ignore_sigpipe = [1usize, 0, 0, 0];
                let result = unsafe { raw_syscall(13, [13, ignore_sigpipe.as_ptr() as usize, 0, 8, 0, 0]) };
                if result < 0 { exit_process(1); }
                exit_process(llmlang_main())
            }
        },
    ] {
        require_item(&file.items, expected)?;
    }
    emitted(file, parse_quote!(llmlang_main))
}

/// Require complete and independently projected exact bodies and reject active staging.
pub(super) fn compare(package: &Package) -> Result<BTreeMap<String, (String, String)>> {
    let (output, writer) = lower(package)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    let old = historical(checked_item(&file)?, &writer)?;
    let row = &package.tables["functions"][ENTRY];
    let source = row["canonical_body"]
        .as_str()
        .ok_or_else(|| validation("missing raw hello source"))?;
    if row["function_signature_hash"] != ENTRY_SIGNATURE
        || row["provided_contract_hash"] != EMPTY
        || llmlang_spg::target_scope(row).map_err(validation)? != ("", "")
        || changes::function_identity(
            &package.function_signature(row).map_err(validation)?.typed,
            &row["canonical_body"],
            EMPTY,
            ("", ""),
        )? != ENTRY
    {
        return Err(validation("changed archived raw hello identity"));
    }
    let canonical = raw_hello_archive::project(source, &writer).map_err(validation)?;
    for (before, after) in [
        ("written <= 0", "written < 0"),
        ("while sent <", "while sent <="),
        ("message[sent..]", "message[..sent]"),
        ("continue;", "return 1;"),
        ("sent += written", "sent = written"),
    ] {
        let changed = source.replacen(before, after, 1);
        if changed == source || raw_hello_archive::project(&changed, &writer).is_ok() {
            return Err(validation(format!(
                "changed raw hello source control was not rejected: {before}"
            )));
        }
    }
    let function = SemanticFunction::new(
        ENTRY_SIGNATURE,
        canonical.clone(),
        EMPTY,
        TARGET.0,
        TARGET.1,
    )
    .map_err(validation)?;
    let stage = llmlang_spg::unified_record_proto_json(
        &package.manifest,
        "functions",
        &function.impl_hash,
        &function.to_row().map_err(validation)?,
    );
    if !stage.is_err_and(|error| {
        error.to_string() == "functions: archived raw hello is available only for comparison"
    }) {
        return Err(validation("archived raw hello reached active staging"));
    }
    if old != canonical {
        return Err(validation(
            "archived raw hello canonical correspondence differs",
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

/// Execute the original emitted program on real descriptors and separately
/// inject raw replies into the unchanged emitted entry item.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn archived_raw_hello_preserves_native_writes_and_short_reply_order() -> Result<()> {
    use std::{
        fs,
        process::{Command, Stdio},
    };

    let (output, writer) = lower(&program()?.package())?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    let item = checked_item(&file)?;
    historical(item, &writer)?;
    let mut wrong = item.clone();
    let body = wrong.block.to_token_stream().to_string();
    let changed = body.replacen("written <= 0", "written < 0", 1);
    assert_ne!(body, changed);
    wrong.block = Box::new(syn::parse_str(&changed).map_err(validation)?);
    assert!(historical(&wrong, &writer).is_err());

    let write = wrapper();
    let harness = quote! {
        #![allow(unused_unsafe, unused_parens)]
        type ExitStatus = i32;
        type Usize = usize;
        const EINTR: isize = 4;
        type Trace = (Vec<isize>, Vec<Vec<u8>>);
        thread_local! {
            static TRACE: std::cell::RefCell<Trace> = Default::default();
        }
        unsafe fn #write(fd: usize, address: usize, length: usize) -> isize {
            assert_eq!(fd, 1);
            let suffix = unsafe { std::slice::from_raw_parts(address as *const u8, length) };
            TRACE.with(|trace| {
                let mut trace = trace.borrow_mut();
                trace.1.push(suffix.to_owned());
                trace.0.remove(0)
            })
        }
        #item
        fn check(replies: &[isize], expected_suffixes: &[&[u8]], status: i32) {
            TRACE.with(|trace| *trace.borrow_mut() = (replies.to_owned(), Vec::new()));
            assert_eq!(llmlang_main(), status);
            TRACE.with(|trace| {
                let trace = trace.borrow();
                assert!(trace.0.is_empty());
                assert_eq!(trace.1, expected_suffixes);
            });
        }
        fn main() {
            let all = b"Hello, world!\n";
            let tail = b", world!\n";
            check(&[14], &[all], 0);
            check(&[-4, 5, -4, 9], &[all, all, tail, tail], 0);
            check(&[5, 0], &[all, tail], 1);
            check(&[5, -5], &[all, tail], 1);
            check(&[-32], &[all], 1);
        }
    };
    let directory = super::tests::private_state_directory();
    let artifact = directory.path().join("archived_raw_hello");
    let witness = directory.path().join("archived_raw_hello_trace");
    let source = directory.path().join("archived_raw_hello_trace.rs");
    fs::write(&source, harness.to_string())?;
    let read_only = directory.path().join("read_only");
    fs::write(&read_only, b"unchanged")?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for optimize in [false, true] {
        native::compile(&output, &artifact, TARGET, false, optimize, None)?;
        let good = Command::new(&artifact).output()?;
        assert!(good.status.success());
        assert_eq!(good.stdout, MESSAGE);
        assert!(good.stderr.is_empty());
        let sinks = [
            fs::OpenOptions::new().write(true).open("/dev/full")?,
            fs::File::open(&read_only)?,
        ];
        for sink in sinks {
            let failure = Command::new(&artifact).stdout(Stdio::from(sink)).output()?;
            assert_eq!(failure.status.code(), Some(1));
            assert!(failure.stderr.is_empty());
        }
        assert_eq!(fs::read(&read_only)?, b"unchanged");

        let level = if optimize {
            "opt-level=3"
        } else {
            "opt-level=0"
        };
        let compiled = Command::new(&rustc)
            .args(["--edition=2021", "-C", "overflow-checks=yes", "-C", level])
            .arg(&source)
            .arg("-o")
            .arg(&witness)
            .output()?;
        assert!(
            compiled.status.success(),
            "{}",
            String::from_utf8_lossy(&compiled.stderr)
        );
        let observed = Command::new(&witness).output()?;
        assert!(
            observed.status.success(),
            "{}",
            String::from_utf8_lossy(&observed.stderr)
        );
    }
    Ok(())
}
