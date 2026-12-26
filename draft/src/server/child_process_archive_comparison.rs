//! Compare the shipped hosted child process example with its whole native entry.

mod continuations;

use super::{
    changes, framing_projection::emitted, native, native_projection::PACKAGES, obligations,
    stdio_entry_projection::SYSCALLS, stdlib_projection::require_item, validation, Package,
    Program, Result, Server,
};
use llmlang_spg::{
    canonical_ast::{
        bootstrap_stdio::Provider,
        child_process_archive::{self, BUILTIN_SNAPSHOT, SYSCALLS as PROVIDERS, TRAP},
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
    "/../../examples/0007-syscall-child"
);
const SNAPSHOT: &str = "f02c816e76840fbf2597fa6c7b7a8e6bba33196096ee8158d9214de70a81ceb2";
const ENTRY: &str = "f98e481e195d7acb9acb027e95ea30004566498423ba19c98d22c29918f4f43d";
const SIGNATURE: &str = "d2b7b1e4cf2da8dd72357b07d33b41a272c5770015e917ac85fdcd25dd83827c";
const TARGET: native::Target<'_> = native::LINUX_X86_64;

fn program() -> Result<Program> {
    let (program, snapshot) = Server::load_snapshot(Path::new(EXAMPLE))?;
    if program.unified || snapshot != SNAPSHOT {
        return Err(validation("changed archived child process executable"));
    }
    Ok(program)
}

fn lower(package: &Package) -> Result<(native::Output, [Provider; 4], Provider)> {
    let program = program()?;
    if package != &program.package() {
        return Err(validation("changed archived child process package"));
    }
    let directory = super::tests::private_state_directory();
    let mut server = Server::open(directory.path())?;
    for (name, expected) in [("builtin", BUILTIN_SNAPSHOT), ("syscalls", SYSCALLS)] {
        let (dependency, snapshot) = Server::load_snapshot(&Path::new(PACKAGES).join(name))?;
        if snapshot != expected {
            return Err(validation(format!(
                "changed archived {name} for child process"
            )));
        }
        server.state.snapshots.insert(snapshot, dependency);
    }
    let mut linked = server.validate(&program)?;
    let output = server.native_output(&program, &mut linked, TARGET)?;
    let syscalls = &server.state.snapshots[SYSCALLS];
    let builtin = &server.state.snapshots[BUILTIN_SNAPSHOT];
    let sys_catalog = Server::native_catalog(syscalls)?;
    let builtin_catalog = Server::native_catalog(builtin)?;
    let raw = &builtin_catalog["builtin.syscall"];
    if !output.executable
        || !output.imports.is_empty()
        || output.calls.len() != 7
        || output.calls.get(RAW).is_none_or(|edges| !edges.is_empty())
        || output
            .calls
            .get(TRAP.0)
            .is_none_or(|edges| !edges.is_empty())
        || raw.select(TARGET, &builtin.tables["functions"])? != (TARGET, RAW)
    {
        return Err(validation("changed archived child process native closure"));
    }
    let top = output
        .calls
        .get(ENTRY)
        .ok_or_else(|| validation("missing child process entry calls"))?;
    if top.len() != PROVIDERS.len() + 1 {
        return Err(validation("changed child process entry call count"));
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
        let edges = output
            .calls
            .get(implementation)
            .ok_or_else(|| validation(format!("missing raw syscall provider for {name}")))?;
        if !top
            .iter()
            .any(|edge| is_pinned(edge, implementation, &binding.pin, TARGET))
            || edges.len() != 1
            || !edges
                .iter()
                .any(|edge| is_pinned(edge, RAW, &raw.pin, TARGET))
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
    let trap_binding = &builtin_catalog["builtin.trap"];
    let trap_row = &builtin.tables["functions"][TRAP.0];
    if trap_binding.select(TARGET, &builtin.tables["functions"])? != (("", ""), TRAP.0)
        || !top
            .iter()
            .any(|edge| is_pinned(edge, TRAP.0, &trap_binding.pin, ("", "")))
        || trap_binding.pin.interface_hash != TRAP.1
        || trap_row["function_signature_hash"] != TRAP.2
        || trap_row["provided_contract_hash"] != EMPTY
    {
        return Err(validation("changed archived child trap"));
    }
    let trap = Provider {
        version_hash: trap_binding.pin.version_hash.clone(),
        snapshot_id: BUILTIN_SNAPSHOT.into(),
        qualified_interface: trap_binding.pin.name.clone(),
        interface_hash: TRAP.1.into(),
        required_contract_hash: EMPTY.into(),
        function_signature_hash: TRAP.2.into(),
        implementation_hash: TRAP.0.into(),
    };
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
                "changed original child process obligations for {caller}"
            )));
        }
    }
    Ok((
        output,
        pinned
            .try_into()
            .map_err(|_| validation("changed child process provider count"))?,
        trap,
    ))
}

fn is_pinned(
    edge: &obligations::ResolvedCall,
    implementation: &str,
    pin: &native::InterfacePin,
    binding_scope: native::Target<'_>,
) -> bool {
    edge.callee_impl_hash == implementation
        && edge.required_contract_hash == EMPTY
        && edge.binding.as_ref().is_some_and(|receipt| {
            receipt.interface == *pin
                && (receipt.target_arch.as_str(), receipt.target_os.as_str()) == TARGET
                && (receipt.binding_arch.as_str(), receipt.binding_os.as_str()) == binding_scope
        })
}

fn wrappers() -> [syn::Ident; 4] {
    PROVIDERS.map(|(name, implementation, _, _, _, _)| {
        format_ident!("llmlang_syscall_{name}__{implementation}")
    })
}

fn historical(item: &ItemFn, syscalls: &[Provider; 4], trap_provider: &Provider) -> Result<Value> {
    let [fork, exec, exit, wait] = wrappers();
    let trap = native::source_symbol(TRAP.0);
    let expected: ItemFn = parse_quote! {
        fn llmlang_main() -> ExitStatus {
            let path = c"/bin/sh";
            let args = [
                (c"sh").as_ptr(), (c"-c").as_ptr(), (c"exit 23").as_ptr(),
                core::ptr::null::<core::ffi::c_char>()
            ];
            let environment = [core::ptr::null::<core::ffi::c_char>()];
            let child = unsafe { unsafe { #fork() } };
            if child < 0 { return 1; }
            if child == 0 {
                unsafe {
                    match (
                        &(path),
                        (&args) as *const _ as *const u8 as usize,
                        (&environment) as *const _ as *const u8 as usize,
                    ) {
                        (__llmlang_syscall_arg_0, __llmlang_syscall_arg_1, __llmlang_syscall_arg_2,) => unsafe {
                            #exec(
                                core::convert::AsRef::<core::ffi::CStr>::as_ref(__llmlang_syscall_arg_0).as_ptr() as usize,
                                __llmlang_syscall_arg_1, __llmlang_syscall_arg_2
                            )
                        }
                    }
                };
                unsafe { unsafe { #exit((127) as usize) } };
                #trap();
            }
            let mut status = 0_i32;
            loop {
                let waited = unsafe { unsafe {
                    #wait((child as i32) as usize, (&mut status) as *mut _ as *mut u8 as usize, (0) as usize, 0usize)
                } };
                if waited == -EINTR { continue; }
                if waited != child || status & 0x7f != 0 { return 1; }
                return ((status >> 8) & 0xff) as ExitStatus;
            }
        }
    };
    if item.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(format!(
            "changed whole emitted child process entry: {}",
            item.to_token_stream()
        )));
    }
    child_process_archive::comparison_body(syscalls, trap_provider).map_err(validation)
}

fn checked_item(file: &File) -> Result<&ItemFn> {
    let raw = native::source_symbol(RAW);
    let trap = native::source_symbol(TRAP.0);
    for (symbol, (_, _, _, _, number, arity)) in wrappers().into_iter().zip(PROVIDERS) {
        let arguments: Vec<_> = (0..arity)
            .map(|index| format_ident!("word_{index}"))
            .collect();
        let words = arguments
            .iter()
            .map(|word| quote!(#word))
            .chain((arity..6).map(|_| quote!(0)));
        require_item(
            &file.items,
            quote! {
                pub unsafe fn #symbol(#(#arguments:usize),*) -> isize {
                    unsafe { #raw(#number as usize, #(#words),*) }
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
            const EINTR: isize = 4;
        ),
        quote!(
            fn main() {
                std::process::exit(llmlang_main());
            }
        ),
        quote!(fn #trap() -> ! { std::process::abort() }),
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
    ] {
        require_item(&file.items, expected)?;
    }
    emitted(file, parse_quote!(llmlang_main))
}

/// Require both whole-body projections and rejection by storage and graph admission.
pub(super) fn compare(package: &Package) -> Result<BTreeMap<String, (String, String)>> {
    let (output, providers, trap) = lower(package)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    let old = historical(checked_item(&file)?, &providers, &trap)?;
    let row = &package.tables["functions"][ENTRY];
    let source = row["canonical_body"]
        .as_str()
        .ok_or_else(|| validation("missing archived child process source"))?;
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
        return Err(validation("changed archived child process identity"));
    }
    let candidate =
        child_process_archive::project(source, &providers, &trap).map_err(validation)?;
    for (before, after) in [
        (r#"c"exit 23", null"#, r#"c"exit 23", c"extra""#),
        ("&args, &environment", "&environment, &args"),
        ("exit(127)", "exit(1)"),
        ("unsafe { exit(127) };", "return 127;"),
        ("child == 0", "child > 0"),
        ("let mut status = 0_i32;", "let mut status = 23_i32;"),
        ("&mut status, 0, null", "&mut status, 1, null"),
        ("waited != child || status & 0x7f != 0", "status & 0x7f != 0 || waited != child"),
        ("loop {", "return 0; loop {"),
        ("builtin::trap();", "return 1;"),
        ("-EINTR { continue;", "-EINTR { return 1;"),
        ("waited != child", "waited == child"),
        ("status & 0x7f", "status & 0xff"),
        ("status >> 8", "status >> 7"),
    ] {
        let altered = source.replacen(before, after, 1);
        if altered == source || child_process_archive::project(&altered, &providers, &trap).is_ok()
        {
            return Err(validation(format!(
                "child process source edit was not rejected: {before}"
            )));
        }
    }
    super::libc_archive_comparison::require_archive_refusal(
        SIGNATURE,
        &candidate,
        "archived child process is available only for comparison",
    )?;
    if old != candidate {
        return Err(validation("archived child process correspondence differs"));
    }
    Ok(BTreeMap::from([(
        ENTRY.into(),
        (
            body_hash(&old).map_err(validation)?,
            body_hash(&candidate).map_err(validation)?,
        ),
    )]))
}

/// Observe the fixed child command and exercise parent and child outcomes with inert providers.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn archived_child_process_preserves_exec_fallback_and_wait_status() -> Result<()> {
    use super::float_verification::{self, Reader, Tail};
    use std::{fs, process::Command};

    for (small, lowers) in [
        (
            parse_quote!({
                let path = 7;
                return path;
            }),
            true,
        ),
        (
            parse_quote!({
                let path = c"/bin/sh";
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
    let (output, mut providers, trap_provider) = lower(&package)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    let item = checked_item(&file)?;
    let comparison = historical(item, &providers, &trap_provider)?;
    continuations::check(&comparison["body"]);
    let mut wrong = item.clone();
    let original = wrong.block.to_token_stream().to_string();
    let edit = original.replacen("status >> 8", "status >> 7", 1);
    assert_ne!(original, edit);
    wrong.block = Box::new(syn::parse_str(&edit).map_err(validation)?);
    assert!(historical(&wrong, &providers, &trap_provider).is_err());
    providers[1].snapshot_id = BUILTIN_SNAPSHOT.into();
    assert!(child_process_archive::comparison_body(&providers, &trap_provider).is_err());

    let [fork, exec, exit, wait] = wrappers();
    let trap = native::source_symbol(TRAP.0);
    let scripted = quote! {
        #![allow(unused_parens, unused_unsafe, non_camel_case_types, non_snake_case)]
        use std::{cell::RefCell, ffi::{c_char, CStr}, panic};

        type ExitStatus = i32;
        const EINTR: isize = 4;
        const CHILD_PID: isize = 71;

        #[derive(Debug, PartialEq, Eq)]
        enum Outcome { Status(i32), ChildExit(i32), Trap, Replaced, Fatal }

        #[derive(Default)]
        struct Trace { mode: u8, waits: u8, calls: Vec<&'static str> }
        thread_local! { static TRACE: RefCell<Trace> = RefCell::new(Trace::default()); }

        unsafe fn #fork() -> isize {
            TRACE.with_borrow_mut(|trace| {
                trace.calls.push("fork");
                match trace.mode {
                    0 => -11,
                    1 | 2 | 11 | 12 => 0,
                    _ => CHILD_PID,
                }
            })
        }

        unsafe fn #exec(path: usize, arguments: usize, environment: usize) -> isize {
            TRACE.with_borrow_mut(|trace| trace.calls.push("exec"));
            let path = unsafe { CStr::from_ptr(path as *const c_char) };
            let args = unsafe { &*(arguments as *const [*const c_char; 4]) };
            let env = unsafe { &*(environment as *const [*const c_char; 1]) };
            assert_eq!(path.to_bytes_with_nul(), b"/bin/sh\0");
            for (actual, expected) in args[..3].iter().copied().zip([
                b"sh\0".as_slice(),
                b"-c\0",
                b"exit 23\0",
            ]) {
                assert_eq!(unsafe { CStr::from_ptr(actual) }.to_bytes_with_nul(), expected);
            }
            assert!(args[3].is_null());
            assert!(env[0].is_null());
            // No result word is delivered to the old caller on these edges.
            match TRACE.with_borrow(|trace| trace.mode) {
                11 => panic::panic_any(Outcome::Replaced),
                12 => panic::panic_any(Outcome::Fatal),
                _ => -2,
            }
        }

        unsafe fn #exit(status: usize) -> isize {
            let mode = TRACE.with_borrow_mut(|trace| {
                trace.calls.push("exit");
                trace.mode
            });
            assert_eq!(status, 127);
            if mode == 1 { panic::panic_any(Outcome::ChildExit(status as i32)); }
            -38
        }

        fn #trap() -> ! {
            TRACE.with_borrow_mut(|trace| trace.calls.push("trap"));
            panic::panic_any(Outcome::Trap)
        }

        unsafe fn #wait(child: usize, pointer: usize, options: usize, usage: usize) -> isize {
            TRACE.with_borrow_mut(|trace| {
                trace.calls.push("wait");
                assert_eq!((child, options, usage), (CHILD_PID as usize, 0, 0));
                let status = unsafe { &mut *(pointer as *mut i32) };
                trace.waits += 1;
                if trace.waits == 1 { assert_eq!(*status, 0); }
                match trace.mode {
                    3 => {
                        if trace.waits <= 2 {
                            *status = 0x7f;
                            return -4;
                        }
                        *status = 0x1700;
                    }
                    4 => { *status = 0x1700; return 72; }
                    5 => { *status = 0x1700; return -10; }
                    6 => *status = 0x008b,
                    7 => *status = 0x137f,
                    8 => *status = 0,
                    9 => *status = 0xff00,
                    10 => *status = 0xabcdef00_u32 as i32,
                    13 => { *status = 0x1700; return -14; }
                    14 => { *status = 0x1700; return 0; }
                    _ => panic!("unexpected wait in mode {}", trace.mode),
                }
                CHILD_PID
            })
        }

        #item

        fn main() {
            panic::set_hook(Box::new(|failure| {
                if failure.payload().downcast_ref::<Outcome>().is_none() { eprintln!("{failure}"); }
            }));
            let cases: &[(u8, Outcome, &[&str])] = &[
                (0, Outcome::Status(1), &["fork"]),
                (1, Outcome::ChildExit(127), &["fork", "exec", "exit"]),
                (2, Outcome::Trap, &["fork", "exec", "exit", "trap"]),
                (3, Outcome::Status(23), &["fork", "wait", "wait", "wait"]),
                (4, Outcome::Status(1), &["fork", "wait"]),
                (5, Outcome::Status(1), &["fork", "wait"]),
                (6, Outcome::Status(1), &["fork", "wait"]),
                (7, Outcome::Status(1), &["fork", "wait"]),
                (8, Outcome::Status(0), &["fork", "wait"]),
                (9, Outcome::Status(255), &["fork", "wait"]),
                (10, Outcome::Status(239), &["fork", "wait"]),
                (11, Outcome::Replaced, &["fork", "exec"]),
                (12, Outcome::Fatal, &["fork", "exec"]),
                (13, Outcome::Status(1), &["fork", "wait"]),
                (14, Outcome::Status(1), &["fork", "wait"]),
            ];
            for (mode, outcome, calls) in cases {
                TRACE.set(Trace { mode: *mode, ..Trace::default() });
                let actual = match panic::catch_unwind(llmlang_main) {
                    Ok(status) => Outcome::Status(status),
                    Err(message) => *message.downcast::<Outcome>().expect("scripted outcome"),
                };
                assert_eq!(&actual, outcome, "mode {mode}");
                TRACE.with_borrow(|trace| assert_eq!(&trace.calls[..], *calls, "mode {mode}"));
            }
        }
    };

    let directory = super::tests::private_state_directory();
    let script_source = directory.path().join("child_process_responses.rs");
    fs::write(&script_source, scripted.to_string())?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for (optimize, level) in [(false, "0"), (true, "3")] {
        let artifact = directory.path().join(format!("child-process-o{level}"));
        native::compile(&output, &artifact, TARGET, false, optimize, None)?;
        let ordinary = Command::new(&artifact).output()?;
        assert_eq!(ordinary.status.code(), Some(23));
        assert!(ordinary.stdout.is_empty() && ordinary.stderr.is_empty());

        let script = directory.path().join(format!("scripted-child-o{level}"));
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
