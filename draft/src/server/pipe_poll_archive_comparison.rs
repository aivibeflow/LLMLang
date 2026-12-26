//! Compare the shipped freestanding pipe and poll example with its whole native entry.

use super::{
    changes, framing_projection::emitted, native, native_projection::PACKAGES, obligations,
    stdio_entry_projection::SYSCALLS, stdlib_projection::require_item, validation, Package,
    Program, Result, Server,
};
use llmlang_spg::{
    canonical_ast::{
        bootstrap_stdio::Provider,
        pipe_poll_archive::{self, PROVIDERS},
        raw_hello_archive::RAW,
        BOOTSTRAP_LENGTH_CONTRACT as EMPTY,
    },
    semantic_identity::body_hash,
};
use quote::{format_ident, quote, ToTokens};
use serde_json::Value;
use std::{collections::BTreeMap, path::Path};
use syn::{parse_quote, File, ItemFn};

const EXAMPLE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/0006-syscall-pipe-poll"
);
const SNAPSHOT: &str = "dfedd2744d0732e98800a1b6c692814dd7959c6db5b7f23f57a65e9f016048d3";
const ENTRY: &str = "fbb1a22a70c581e9debf8dda57348cc61bbb40b5d216c0fb1b9929ab297c94b0";
const SIGNATURE: &str = "d2b7b1e4cf2da8dd72357b07d33b41a272c5770015e917ac85fdcd25dd83827c";
const BUILTIN: &str = "d0526cf34cc93eb289651b5201d37f7a698bf0cbbdc7f10014e7a1631d66ca1f";
const TARGET: native::Target<'_> = native::LINUX_X86_64;

fn program() -> Result<Program> {
    let (program, snapshot) = Server::load_snapshot(Path::new(EXAMPLE))?;
    if program.unified || snapshot != SNAPSHOT {
        return Err(validation("changed archived pipe and poll executable"));
    }
    Ok(program)
}

fn lower(package: &Package) -> Result<(native::Output, [Provider; 5])> {
    let program = program()?;
    if package != &program.package() {
        return Err(validation("changed archived pipe and poll package"));
    }
    let directory = super::tests::private_state_directory();
    let mut server = Server::open(directory.path())?;
    for (name, expected) in [("builtin", BUILTIN), ("syscalls", SYSCALLS)] {
        let (dependency, snapshot) = Server::load_snapshot(&Path::new(PACKAGES).join(name))?;
        if snapshot != expected {
            return Err(validation(format!(
                "changed archived {name} for pipe and poll"
            )));
        }
        server.state.snapshots.insert(snapshot, dependency);
    }
    let mut linked = server.validate(&program)?;
    let output = server.native_output(&program, &mut linked, TARGET)?;
    let syscalls = &server.state.snapshots[SYSCALLS];
    let builtin = &server.state.snapshots[BUILTIN];
    let sys_catalog = Server::native_catalog(syscalls)?;
    let builtin_catalog = Server::native_catalog(builtin)?;
    let raw = &builtin_catalog["builtin.syscall"];
    if !output.executable
        || !output.imports.is_empty()
        || output.calls.len() != 7
        || output.calls.get(RAW).is_none_or(|edges| !edges.is_empty())
        || raw.select(TARGET, &builtin.tables["functions"])? != (TARGET, RAW)
    {
        return Err(validation("changed archived pipe and poll native closure"));
    }
    let top = output
        .calls
        .get(ENTRY)
        .ok_or_else(|| validation("missing pipe and poll entry calls"))?;
    if top.len() != PROVIDERS.len() {
        return Err(validation("changed pipe and poll entry call count"));
    }
    let mut pinned = Vec::new();
    for (operation, implementation, interface_hash, signature_hash, _, _) in PROVIDERS {
        let name = format!("syscalls.{operation}");
        let binding = sys_catalog
            .get(&name)
            .ok_or_else(|| validation(format!("missing archived {name}")))?;
        let row = &syscalls.tables["functions"][implementation];
        let signature = syscalls
            .package()
            .function_signature(row)
            .map_err(validation)?;
        if binding.select(TARGET, &syscalls.tables["functions"])? != (TARGET, implementation)
            || binding.pin.interface_hash != interface_hash
            || binding.pin.required_contract_hash != EMPTY
            || row["function_signature_hash"] != signature_hash
            || row["provided_contract_hash"] != EMPTY
            || changes::function_identity(&signature.typed, &row["canonical_body"], EMPTY, TARGET)?
                != implementation
        {
            return Err(validation(format!(
                "changed archived {name} signature or binding"
            )));
        }
        let is_pinned = |edge: &obligations::ResolvedCall,
                         implementation,
                         pin: &native::InterfacePin| {
            edge.callee_impl_hash == implementation
                && edge.required_contract_hash == EMPTY
                && edge.binding.as_ref().is_some_and(|receipt| {
                    receipt.interface == *pin
                        && (receipt.target_arch.as_str(), receipt.target_os.as_str()) == TARGET
                        && (receipt.binding_arch.as_str(), receipt.binding_os.as_str()) == TARGET
                })
        };
        let edges = output
            .calls
            .get(implementation)
            .ok_or_else(|| validation(format!("missing raw syscall provider for {name}")))?;
        if !top
            .iter()
            .any(|edge| is_pinned(edge, implementation, &binding.pin))
            || edges.len() != 1
            || !edges.iter().any(|edge| is_pinned(edge, RAW, &raw.pin))
        {
            return Err(validation(format!(
                "changed archived syscall edge for {name}"
            )));
        }
        pinned.push(Provider {
            version_hash: binding.pin.version_hash.clone(),
            snapshot_id: SYSCALLS.into(),
            qualified_interface: name,
            interface_hash: interface_hash.into(),
            required_contract_hash: EMPTY.into(),
            function_signature_hash: signature_hash.into(),
            implementation_hash: implementation.into(),
        });
    }
    for (caller, owner) in [(ENTRY, &program)]
        .into_iter()
        .chain(PROVIDERS.map(|(_, id, _, _, _, _)| (id, syscalls)))
    {
        let stored = owner.tables["verification_obligations"]
            .iter()
            .filter(|(_, row)| {
                row["kind"] == "call_compatibility" && row["caller_impl_hash"] == caller
            })
            .map(|(id, row)| (id.clone(), row.clone()))
            .collect();
        linked.manifest = owner.manifest.clone();
        if obligations::rows(
            &linked,
            &BTreeMap::from([(caller.into(), output.calls[caller].clone())]),
        )? != stored
        {
            return Err(validation(format!(
                "changed original pipe and poll obligations for {caller}"
            )));
        }
    }
    Ok((
        output,
        pinned
            .try_into()
            .map_err(|_| validation("changed pipe and poll provider count"))?,
    ))
}

fn wrappers() -> [syn::Ident; 5] {
    PROVIDERS.map(|(name, implementation, _, _, _, _)| {
        format_ident!("llmlang_syscall_{name}__{implementation}")
    })
}

fn historical(item: &ItemFn, providers: &[Provider; 5]) -> Result<Value> {
    let [pipe, poll, write, read, close] = wrappers();
    let expected: ItemFn = parse_quote! {
        fn llmlang_main() -> ExitStatus {
            let mut fds = [-1_i32; 2];
            if unsafe { unsafe {
                #pipe(((fds).as_mut_ptr()) as *mut _ as *mut u8 as usize, (O_CLOEXEC) as usize)
            } } < 0 { return 1; }
            let mut entry = pollfd { fd: fds[0], events: POLLIN, revents: 0 };
            let mut byte = [0_u8; 1];
            let passed = unsafe { unsafe {
                #poll((&mut entry) as *mut _ as *mut u8 as usize, (1) as usize, (10) as usize)
            } } == 0 && unsafe { unsafe {
                #write((fds[1] as u32) as usize, (b"x") as *const _ as *const u8 as usize, (1) as usize)
            } } == 1 && unsafe { unsafe {
                #poll((&mut entry) as *mut _ as *mut u8 as usize, (1) as usize, (1000) as usize)
            } } == 1 && entry.revents & POLLIN != 0 && unsafe { unsafe {
                #read((fds[0] as u32) as usize, (&mut byte) as *mut _ as *mut u8 as usize, (1) as usize)
            } } == 1 && byte[0] == b'x';
            let output_closed = unsafe { unsafe { #close((fds[1] as u32) as usize) } };
            let input_closed = unsafe { unsafe { #close((fds[0] as u32) as usize) } };
            if passed && output_closed == 0 && input_closed == 0 { return 0; }
            return 1;
        }
    };
    if item.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation("changed whole emitted pipe and poll entry"));
    }
    pipe_poll_archive::comparison_body(providers).map_err(validation)
}

fn checked_item(file: &File) -> Result<&ItemFn> {
    for attribute in ["no_std", "no_main"] {
        if !file
            .attrs
            .iter()
            .any(|item| item.path().is_ident(attribute))
        {
            return Err(validation(
                "changed archived pipe and poll freestanding scope",
            ));
        }
    }
    let raw = native::source_symbol(RAW);
    for (symbol, (_, _, _, _, number, arity)) in wrappers().into_iter().zip(PROVIDERS) {
        let arguments: Vec<_> = (0..arity)
            .map(|index| format_ident!("word_{index}"))
            .collect();
        let padding = vec![quote!(0); 6 - arity];
        require_item(
            &file.items,
            quote! {
                pub unsafe fn #symbol(#(#arguments:usize),*) -> isize {
                    unsafe { #raw(#number as usize, #(#arguments),*, #(#padding),*) }
                }
            },
        )?;
    }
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
            const O_CLOEXEC: i32 = 0o2000000;
        ),
        quote!(
            const POLLIN: i16 = 1;
        ),
        quote!(
            #[repr(C)]
            struct pollfd {
                fd: i32,
                events: i16,
                revents: i16,
            }
        ),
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
                    asm!("syscall", inlateout("rax") result,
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

/// Require both whole-body projections and rejection by unified storage and graph admission.
pub(super) fn compare(package: &Package) -> Result<BTreeMap<String, (String, String)>> {
    let (output, providers) = lower(package)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    let historical = historical(checked_item(&file)?, &providers)?;
    let row = &package.tables["functions"][ENTRY];
    let source = row["canonical_body"]
        .as_str()
        .ok_or_else(|| validation("missing pipe and poll source"))?;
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
        return Err(validation("changed archived pipe and poll identity"));
    }
    let candidate = pipe_poll_archive::project(source, &providers).map_err(validation)?;
    for (before, after) in [
        ("&mut fds[0]", "&mut fds[1]"),
        ("[-1_i32; 2]", "[-1_i32; 1]"),
        ("poll(&mut entry, 1, 1000)", "poll(&mut entry, 2, 1000)"),
        ("fd: fds[0]", "fd: fds[1]"),
        ("poll(&mut entry, 1, 10)", "poll(&mut entry, 1, 1000)"),
        ("entry.revents & POLLIN", "entry.events & POLLIN"),
        ("&& unsafe { read", "|| unsafe { read"),
        (
            "let output_closed = unsafe { close(fds[1]",
            "let output_closed = unsafe { close(fds[0]",
        ),
    ] {
        let altered = source.replacen(before, after, 1);
        if altered == source || pipe_poll_archive::project(&altered, &providers).is_ok() {
            return Err(validation(format!(
                "pipe and poll source edit was not rejected: {before}"
            )));
        }
    }
    super::libc_archive_comparison::require_archive_refusal(
        SIGNATURE,
        &candidate,
        "archived pipe and poll is available only for comparison",
    )?;
    if historical != candidate {
        return Err(validation("archived pipe and poll correspondence differs"));
    }
    Ok(BTreeMap::from([(
        ENTRY.into(),
        (
            body_hash(&historical).map_err(validation)?,
            body_hash(&candidate).map_err(validation)?,
        ),
    )]))
}

/// Exercise the actual emitted entry with private, ordered responses and the original native providers.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn archived_pipe_poll_short_circuits_and_closes_both_descriptors() -> Result<()> {
    use super::float_verification::{self, Reader, Tail};
    use std::{fs, process::Command};

    for (small, lowers) in [
        (
            parse_quote!({
                let fds = 0;
                return fds;
            }),
            true,
        ),
        (
            parse_quote!({
                let mut fds = 0;
                return fds;
            }),
            false,
        ),
        (
            parse_quote!({
                let fds = [-1_i32; 2];
                return 0;
            }),
            false,
        ),
    ] {
        assert_eq!(
            float_verification::block(&small, Tail::Function, Reader::ProofFragment).is_some(),
            lowers
        );
    }

    let package = program()?.package();
    compare(&package)?;
    let (output, providers) = lower(&package)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    let item = checked_item(&file)?;
    let comparison = historical(item, &providers)?;
    crate::native_resource::affine::pipe_pair::check(&comparison["body"]);
    let mut corrupt = item.clone();
    let original = corrupt.block.to_token_stream().to_string();
    let edit = original.replacen("entry . revents & POLLIN", "entry . events & POLLIN", 1);
    assert_ne!(original, edit);
    corrupt.block = Box::new(syn::parse_str(&edit).map_err(validation)?);
    assert!(historical(&corrupt, &providers).is_err());
    let mut stale = providers;
    stale[1].snapshot_id = BUILTIN.into();
    assert!(pipe_poll_archive::comparison_body(&stale).is_err());

    let [pipe, poll, write, read, close] = wrappers();
    let scripted = quote! {
        #![allow(unused_parens, unused_unsafe, non_camel_case_types, non_snake_case)]
        use std::cell::RefCell;

        type ExitStatus = i32;
        const O_CLOEXEC: i32 = 0o2000000;
        const POLLIN: i16 = 1;
        #[repr(C)]
        struct pollfd { fd: i32, events: i16, revents: i16 }

        #[derive(Default)]
        struct Trace { mode: u8, calls: Vec<&'static str> }
        thread_local! { static TRACE: RefCell<Trace> = RefCell::new(Trace::default()); }

        unsafe fn #pipe(pointer: usize, flags: usize) -> isize {
            TRACE.with_borrow_mut(|trace| {
                trace.calls.push("pipe");
                assert_eq!(flags, 524288);
                let pair = unsafe { &mut *(pointer as *mut [i32; 2]) };
                assert_eq!(*pair, [-1, -1]);
                if trace.mode == 1 { return -24; }
                // A failed copy can modify storage without installing either end.
                if trace.mode == 11 { pair[0] = 40; return -14; }
                *pair = [40, 41];
                0
            })
        }

        unsafe fn #poll(pointer: usize, length: usize, timeout: usize) -> isize {
            TRACE.with_borrow_mut(|trace| {
                let entry = unsafe { &mut *(pointer as *mut pollfd) };
                assert_eq!((entry.fd, entry.events, entry.revents), (40, 1, 0));
                assert_eq!(length, 1);
                match timeout {
                    10 => {
                        trace.calls.push("poll-empty");
                        if trace.mode == 2 { -4 } else { 0 }
                    }
                    1000 => {
                        trace.calls.push("poll-ready");
                        if trace.mode == 4 { return 0; }
                        if trace.mode == 12 { entry.revents = 1; return -4; }
                        entry.revents = match trace.mode {
                            5 => 16,
                            10 => 17,
                            _ => 1,
                        };
                        1
                    }
                    _ => panic!("unexpected poll timeout: {timeout}"),
                }
            })
        }

        unsafe fn #write(fd: usize, pointer: usize, length: usize) -> isize {
            TRACE.with_borrow_mut(|trace| {
                trace.calls.push("write");
                assert_eq!((fd, length), (41, 1));
                assert_eq!(unsafe { *(pointer as *const u8) }, b'x');
                if trace.mode == 13 { return -4; }
                if trace.mode == 3 { 0 } else { 1 }
            })
        }

        unsafe fn #read(fd: usize, pointer: usize, length: usize) -> isize {
            TRACE.with_borrow_mut(|trace| {
                trace.calls.push("read");
                assert_eq!((fd, length), (40, 1));
                let byte = unsafe { &mut *(pointer as *mut u8) };
                assert_eq!(*byte, 0);
                if trace.mode == 14 { *byte = b'x'; return -4; }
                if trace.mode == 6 { return 0; }
                *byte = if trace.mode == 7 { b'y' } else { b'x' };
                1
            })
        }

        unsafe fn #close(fd: usize) -> isize {
            TRACE.with_borrow_mut(|trace| match fd {
                41 => {
                    trace.calls.push("close-output");
                    if matches!(trace.mode, 8 | 15) { -4 } else { 0 }
                }
                40 => {
                    trace.calls.push("close-input");
                    if matches!(trace.mode, 9 | 15) { -4 } else { 0 }
                }
                _ => panic!("unexpected close descriptor: {fd}"),
            })
        }

        #item

        fn main() {
            assert_eq!(core::mem::size_of::<pollfd>(), 8);
            assert_eq!(core::mem::align_of::<pollfd>(), 4);
            assert_eq!(core::mem::offset_of!(pollfd, fd), 0);
            assert_eq!(core::mem::offset_of!(pollfd, events), 4);
            assert_eq!(core::mem::offset_of!(pollfd, revents), 6);
            let complete = ["pipe", "poll-empty", "write", "poll-ready", "read", "close-output", "close-input"];
            let cases: &[(u8, i32, &[&str])] = &[
                (0, 0, &complete),
                (1, 1, &["pipe"]),
                (2, 1, &["pipe", "poll-empty", "close-output", "close-input"]),
                (3, 1, &["pipe", "poll-empty", "write", "close-output", "close-input"]),
                (4, 1, &["pipe", "poll-empty", "write", "poll-ready", "close-output", "close-input"]),
                (5, 1, &["pipe", "poll-empty", "write", "poll-ready", "close-output", "close-input"]),
                (6, 1, &complete),
                (7, 1, &complete),
                (8, 1, &complete),
                (9, 1, &complete),
                (10, 0, &complete),
                (11, 1, &["pipe"]),
                (12, 1, &["pipe", "poll-empty", "write", "poll-ready", "close-output", "close-input"]),
                (13, 1, &["pipe", "poll-empty", "write", "close-output", "close-input"]),
                (14, 1, &complete),
                (15, 1, &complete),
            ];
            for &(mode, status, calls) in cases {
                TRACE.set(Trace { mode, calls: Vec::new() });
                assert_eq!(llmlang_main(), status, "mode {mode}");
                TRACE.with_borrow(|trace| assert_eq!(trace.calls, calls, "mode {mode}"));
            }
        }
    };
    let directory = super::tests::private_state_directory();
    let script_source = directory.path().join("pipe_poll_responses.rs");
    fs::write(&script_source, scripted.to_string())?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for (optimize, level) in [(false, "0"), (true, "3")] {
        let artifact = directory.path().join(format!("pipe-poll-o{level}"));
        native::compile(&output, &artifact, TARGET, false, optimize, None)?;
        let ordinary = Command::new(&artifact).output()?;
        assert_eq!(ordinary.status.code(), Some(0));
        assert!(ordinary.stdout.is_empty() && ordinary.stderr.is_empty());

        let script = directory
            .path()
            .join(format!("scripted-pipe-poll-o{level}"));
        let compiled = Command::new(&rustc)
            .args([
                "--edition=2021",
                "-C",
                "overflow-checks=yes",
                "-C",
                &format!("opt-level={level}"),
            ])
            .arg(&script_source)
            .arg("-o")
            .arg(&script)
            .output()?;
        assert!(
            compiled.status.success(),
            "{}",
            String::from_utf8_lossy(&compiled.stderr)
        );
        let result = Command::new(&script).output()?;
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
    Ok(())
}
