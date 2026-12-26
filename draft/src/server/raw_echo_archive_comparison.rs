//! Compare the archived raw echo's whole native body and exact providers.

use super::{
    changes,
    framing_projection::emitted,
    native,
    native_projection::PACKAGES,
    obligations,
    stdio_entry_projection::{load_dependencies, SYSCALLS},
    stdlib_projection::require_item,
    validation, Package, Program, Result, Server,
};
use llmlang_spg::{
    canonical_ast::{
        bootstrap_stdio::Provider,
        raw_echo_archive::{self, DIAGNOSTIC, READ},
        raw_hello_archive::{RAW, WRITE},
        BOOTSTRAP_LENGTH_CONTRACT as EMPTY,
    },
    semantic_identity::body_hash,
};
use quote::{format_ident, quote, ToTokens};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
use syn::{parse_quote, File, ItemFn};

const EXAMPLE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/0004-syscall-echo"
);
const SNAPSHOT: &str = "a47901cfbb6aefce2f73bab7a442e38c6b87020725f9cd86df99f5e12dd90f22";
const ENTRY: &str = "2041ac164feb55abbaff921fd3b427acab01797bf8b0b1d3ad0114a0e1844465";
const SIGNATURE: &str = "d2b7b1e4cf2da8dd72357b07d33b41a272c5770015e917ac85fdcd25dd83827c";
const BUILTIN: &str = "d0526cf34cc93eb289651b5201d37f7a698bf0cbbdc7f10014e7a1631d66ca1f";
const LIBC: &str = "4c0d06fdcc0202f36fe117f26aef2ebdf42a855deb9e7809123eccb73203acab";
const TARGET: native::Target<'_> = native::LINUX_X86_64;
const DIAGNOSTIC_CHILDREN: [&str; 5] = [
    "4719134cf3dc6a7625ab516ee7d6f9498906047cff3c9b78d33671aaab4d099a",
    "9d5c2d551c6ef2bc1c1114da27fab94e53e29b302d5250751727eff21a265f1d",
    "45e131cf8d505ee46648823a68726e9e23516321bc9dafb952566985965cfcb4",
    "b23280508fb94aa9e484831ecc5b76f51b1895066df417c0315121ff3dfb327b",
    "39c2bac38cc6a404e0448efeb1113004c3089fd70c1ea3a3e3e82f9fae774324",
];

fn program() -> Result<Program> {
    let (program, snapshot) = Server::load_snapshot(Path::new(EXAMPLE))?;
    if program.unified || snapshot != SNAPSHOT {
        return Err(validation("changed archived raw echo executable"));
    }
    Ok(program)
}

fn lower(package: &Package) -> Result<(native::Output, [Provider; 3])> {
    let program = program()?;
    if package != &program.package() {
        return Err(validation("changed archived raw echo package"));
    }
    let directory = super::tests::private_state_directory();
    let mut server = Server::open(directory.path())?;
    load_dependencies(&mut server)?;
    let (libc, snapshot) = Server::load_snapshot(&Path::new(PACKAGES).join("libc"))?;
    if snapshot != LIBC {
        return Err(validation("changed archived raw echo libc snapshot"));
    }
    server.state.snapshots.insert(snapshot, libc);
    let mut linked = server.validate(&program)?;
    let output = server.native_output(&program, &mut linked, TARGET)?;
    let syscalls = &server.state.snapshots[SYSCALLS];
    let builtin = &server.state.snapshots[BUILTIN];
    let libc = &server.state.snapshots[LIBC];
    let raw_catalog = Server::native_catalog(builtin)?;
    let raw = &raw_catalog["builtin.syscall"];
    if raw.select(TARGET, &builtin.tables["functions"])? != (TARGET, RAW) {
        return Err(validation("changed archived raw syscall binding"));
    }
    if !output.executable || !output.imports.is_empty() || output.calls.len() != 10 {
        return Err(validation(format!(
            "changed archived raw echo closure: {:?}",
            output.calls.keys()
        )));
    }
    for (caller, expected, owner) in [
        (ENTRY, &[READ, WRITE, DIAGNOSTIC][..], &program),
        (READ, &[RAW][..], syscalls),
        (WRITE, &[RAW][..], syscalls),
        (DIAGNOSTIC, &DIAGNOSTIC_CHILDREN[..], libc),
    ] {
        let edges = output
            .calls
            .get(caller)
            .ok_or_else(|| validation(format!("missing archived raw echo edge set {caller}")))?;
        if edges.len() != expected.len()
            || edges
                .iter()
                .map(|edge| edge.callee_impl_hash.as_str())
                .collect::<BTreeSet<_>>()
                != expected.iter().copied().collect()
        {
            return Err(validation(format!(
                "changed archived raw echo call set for {caller}: {edges:?}"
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
                "changed original raw echo obligations for {caller}"
            )));
        }
    }
    for caller in [READ, WRITE] {
        let edge = output.calls[caller].first().expect("checked raw provider");
        if edge.required_contract_hash != EMPTY
            || !edge.binding.as_ref().is_some_and(|binding| {
                binding.interface == raw.pin
                    && (binding.target_arch.as_str(), binding.target_os.as_str()) == TARGET
                    && (binding.binding_arch.as_str(), binding.binding_os.as_str()) == TARGET
            })
        {
            return Err(validation(format!(
                "changed raw echo kernel edge for {caller}"
            )));
        }
    }
    for leaf in [RAW].into_iter().chain(DIAGNOSTIC_CHILDREN) {
        if output.calls.get(leaf).is_none_or(|edges| !edges.is_empty()) {
            return Err(validation(format!("changed archived raw echo leaf {leaf}")));
        }
    }

    let mut providers = Vec::new();
    let entry = &output.calls[ENTRY];
    for (name, implementation, owner, snapshot, prototype) in [
        (
            "syscalls.read",
            READ,
            syscalls,
            SYSCALLS,
            "(fd: U32, buf: WriteBuffer<count>, count: Usize) -> AbiResult",
        ),
        (
            "syscalls.write",
            WRITE,
            syscalls,
            SYSCALLS,
            "(fd: U32, buf: ReadBuffer<count>, count: Usize) -> AbiResult",
        ),
        (
            "libc.errno_message",
            DIAGNOSTIC,
            libc,
            LIBC,
            "(errno: AbiResult) -> ByteVec",
        ),
    ] {
        let catalog = Server::native_catalog(owner)?;
        let selected = &catalog[name];
        let edge = entry
            .iter()
            .find(|edge| edge.callee_impl_hash == implementation)
            .expect("checked entry edge");
        let binding = edge
            .binding
            .as_ref()
            .ok_or_else(|| validation("missing archived raw echo binding"))?;
        let row = &owner.tables["functions"][implementation];
        let signature = owner
            .package()
            .function_signature(row)
            .map_err(validation)?;
        if selected.select(TARGET, &owner.tables["functions"])? != (TARGET, implementation)
            || binding.interface != selected.pin
            || (binding.target_arch.as_str(), binding.target_os.as_str()) != TARGET
            || (binding.binding_arch.as_str(), binding.binding_os.as_str()) != TARGET
            || row["provided_contract_hash"] != edge.required_contract_hash
            || llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?
                != prototype
            || changes::function_identity(
                &signature.typed,
                &row["canonical_body"],
                &edge.required_contract_hash,
                TARGET,
            )? != implementation
        {
            return Err(validation(format!(
                "changed archived raw echo provider {name}"
            )));
        }
        providers.push(Provider {
            version_hash: binding.interface.version_hash.clone(),
            snapshot_id: snapshot.into(),
            qualified_interface: name.into(),
            interface_hash: binding.interface.interface_hash.clone(),
            required_contract_hash: edge.required_contract_hash.clone(),
            function_signature_hash: row["function_signature_hash"]
                .as_str()
                .expect("checked signature")
                .into(),
            implementation_hash: implementation.into(),
        });
    }
    Ok((
        output,
        providers.try_into().expect("three checked providers"),
    ))
}

fn wrappers() -> [syn::Ident; 2] {
    [
        format_ident!("llmlang_syscall_read__{READ}"),
        format_ident!("llmlang_syscall_write__{WRITE}"),
    ]
}

fn historical(item: &ItemFn, providers: &[Provider; 3]) -> Result<Value> {
    let [read, write] = wrappers();
    let diagnostic = native::source_symbol(DIAGNOSTIC);
    let expected: ItemFn = parse_quote! {
        fn llmlang_main() -> ExitStatus {
            let mut buffer = [0_u8;8192];
            let capacity = <[_]>::len(&(buffer)[..]);
            let error = 'echo: loop {
                let count = unsafe { unsafe {
                    #read((0) as usize, (&mut buffer) as *mut _ as *mut u8 as usize, (capacity) as usize)
                } };
                if count == -EINTR { continue; }
                if count < 0 { break count; }
                if count == 0 { return 0; }
                let count = count as Usize;
                let mut sent = 0;
                while sent < count {
                    let written = unsafe { unsafe {
                        #write((1) as usize, (&buffer[sent..count]) as *const _ as *const u8 as usize, (count - sent) as usize)
                    } };
                    if written == -EINTR { continue; }
                    if written < 0 { break 'echo written; }
                    if written == 0 { return 1; }
                    sent += written as Usize;
                }
            };
            let diagnostic = #diagnostic(-error);
            unsafe { unsafe {
                #write((2) as usize, (&diagnostic[..]) as *const _ as *const u8 as usize,
                    (<[_]>::len(&(diagnostic)[..])) as usize)
            } };
            return 1;
        }
    };
    if item.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(format!(
            "changed emitted raw echo body: {}",
            item.to_token_stream()
        )));
    }
    raw_echo_archive::comparison_body(providers).map_err(validation)
}

fn checked_item(file: &File) -> Result<&ItemFn> {
    let raw = native::source_symbol(RAW);
    for (symbol, number) in wrappers().into_iter().zip([0u16, 1u16]) {
        require_item(
            &file.items,
            quote! {
                pub unsafe fn #symbol(word_0:usize,word_1:usize,word_2:usize)->isize {
                    unsafe { #raw(#number as usize,word_0,word_1,word_2,0,0,0) }
                }
            },
        )?;
    }
    for expected in [
        quote!(
            type ExitStatus = i32;
        ),
        quote!(
            type AbiResult = isize;
        ),
        quote!(
            type Usize = usize;
        ),
        quote!(
            const EINTR: isize = 4;
        ),
        quote! {
            fn main() { std::process::exit(llmlang_main()); }
        },
        quote! {
            #[deny(unsafe_op_in_unsafe_fn)]
            unsafe fn #raw(number:Usize,arg0:Usize,arg1:Usize,arg2:Usize,
                arg3:Usize,arg4:Usize,arg5:Usize)->AbiResult {
                unsafe { invoke_syscall(number,[arg0,arg1,arg2,arg3,arg4,arg5]) }
            }
        },
        quote! {
            #[cfg(all(target_os="linux",target_arch="x86_64"))]
            unsafe fn invoke_syscall(number:Usize,words:[Usize;6])->AbiResult {
                if matches!(number,15|58|335) { return -38; }
                unsafe { raw_syscall(number,words) }
            }
        },
        quote! {
            #[cfg(all(target_os="linux",target_arch="x86_64"))]
            unsafe fn raw_syscall(number:usize,args:[usize;6])->isize {
                let mut result=number as isize;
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

/// Compare the complete ordinary native item against the closed archival body.
pub(super) fn compare(package: &Package) -> Result<BTreeMap<String, (String, String)>> {
    let (output, providers) = lower(package)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    let old = historical(checked_item(&file)?, &providers)?;
    let row = &package.tables["functions"][ENTRY];
    let source = row["canonical_body"]
        .as_str()
        .ok_or_else(|| validation("missing raw echo source"))?;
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
        return Err(validation("changed archived raw echo identity"));
    }
    let canonical = raw_echo_archive::project(source, &providers).map_err(validation)?;
    for (before, after) in [
        ("[0_u8; 8192]", "[0_u8; 8191]"),
        ("count == -EINTR", "count == -1"),
        ("break 'echo written", "return 1"),
        ("&buffer[sent..count]", "&buffer[sent..]"),
        ("count - sent", "capacity - sent"),
        ("sent += written as Usize", "sent += count"),
        ("written == 0 { return 1", "written == 0 { continue;"),
        ("syscalls::write(2", "syscalls::write(1"),
    ] {
        let changed = source.replacen(before, after, 1);
        if changed == source || raw_echo_archive::project(&changed, &providers).is_ok() {
            return Err(validation(format!(
                "changed raw echo source control was not rejected: {before}"
            )));
        }
    }
    super::libc_archive_comparison::require_archive_refusal(
        SIGNATURE, &canonical, "archived raw echo is available only for comparison",
    )?;
    if old != canonical {
        return Err(validation(
            "archived raw echo canonical correspondence differs",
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

/// Exercise real Linux descriptors and independently scripted return values.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn archived_raw_echo_checks_prefixes_retry_order_and_diagnostics() -> Result<()> {
    use std::{
        fs,
        process::{Command, Stdio},
    };

    let package = program()?.package();
    compare(&package)?;
    let (output, providers) = lower(&package)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    let item = checked_item(&file)?;
    historical(item, &providers)?;
    let mut changed = item.clone();
    let tokens = changed.block.to_token_stream().to_string();
    let edit = tokens.replacen("count - sent", "count", 1);
    assert_ne!(tokens, edit);
    changed.block = Box::new(syn::parse_str(&edit).map_err(validation)?);
    assert!(historical(&changed, &providers).is_err());

    let [read, write] = wrappers();
    let diagnose = native::source_symbol(DIAGNOSTIC);
    let witness = quote! {
        #![allow(unused_unsafe,unused_parens,non_snake_case)]
        use std::{cell::RefCell,collections::VecDeque};
        type Usize=usize;
        type ExitStatus=i32;
        const EINTR:isize=4;

        enum Call {
            Read(Vec<u8>,isize),
            Write { fd:usize,offset:usize,bytes:Vec<u8>,result:isize },
            Diagnostic(isize),
        }
        #[derive(Default)]
        struct Trace {
            calls:VecDeque<Call>,
            base:Option<usize>,
        }
        thread_local! { static TRACE:RefCell<Trace> = Default::default(); }
        fn next() -> Call { TRACE.with(|t| t.borrow_mut().calls.pop_front().expect("unexpected call")) }
        unsafe fn #read(fd:usize,address:usize,capacity:usize)->isize {
            assert_eq!((fd,capacity),(0,8192));
            TRACE.with(|t| {
                let mut trace=t.borrow_mut();
                let base=*trace.base.get_or_insert(address);
                assert_eq!(base,address);
            });
            let Call::Read(bytes,result)=next() else { panic!("expected read") };
            assert_eq!(result.max(0) as usize,bytes.len());
            if !bytes.is_empty() {
                unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(),address as *mut u8,bytes.len()); }
            }
            result
        }
        unsafe fn #write(fd:usize,address:usize,count:usize)->isize {
            let Call::Write {fd:expected_fd,offset,bytes,result}=next() else {panic!("expected write")};
            assert_eq!((fd,count),(expected_fd,bytes.len()));
            if fd==1 {
                let base=TRACE.with(|t| t.borrow().base.expect("read precedes stdout write"));
                assert_eq!(address,base+offset);
            }
            assert_eq!(unsafe { std::slice::from_raw_parts(address as *const u8,count) },bytes);
            result
        }
        fn #diagnose(errno:isize)->Vec<u8> {
            let Call::Diagnostic(expected)=next() else {panic!("expected diagnostic formatter")};
            assert_eq!(errno,expected);
            format!("diagnostic {errno}").into_bytes()
        }
        #item

        fn read(bytes:&[u8],result:isize)->Call {Call::Read(bytes.to_owned(),result)}
        fn write(fd:usize,offset:usize,bytes:&[u8],result:isize)->Call {
            Call::Write {fd,offset,bytes:bytes.to_owned(),result}
        }
        fn check(calls:Vec<Call>,expected:i32) {
            TRACE.with(|t| *t.borrow_mut()=Trace { calls:calls.into(),base:None });
            assert_eq!(llmlang_main(),expected);
            TRACE.with(|t| assert!(t.borrow().calls.is_empty(),"omitted call"));
        }
        fn main() {
            check(vec![read(b"",0)],0);
            check(vec![
                read(b"", -4),read(b"abcd",4),
                write(1,0,b"abcd",-4),write(1,0,b"abcd",1),
                write(1,1,b"bcd",-4),write(1,1,b"bcd",3),
                read(b"\x00\xff",2),write(1,0,b"\x00\xff",2),read(b"",0),
            ],0);
            check(vec![
                read(b"", -5),Call::Diagnostic(5),write(2,0,b"diagnostic 5",-4),
            ],1);
            check(vec![
                read(b"abc",3),write(1,0,b"abc",1),write(1,1,b"bc",-32),
                Call::Diagnostic(32),write(2,0,b"diagnostic 32",1),
            ],1);
            check(vec![read(b"z",1),write(1,0,b"z",0)],1);
            let full:Vec<_>=(0..8192).map(|n| n as u8).collect();
            check(vec![
                read(&full,8192),write(1,0,&full,8191),write(1,8191,&full[8191..],1),
                read(b"x",1),write(1,0,b"x",1),read(b"",0),
            ],0);
        }
    };

    let directory = super::tests::private_state_directory();
    let artifact = directory.path().join("archived_raw_echo");
    let script = directory.path().join("archived_raw_echo_trace");
    let source = directory.path().join("archived_raw_echo_trace.rs");
    fs::write(&source, witness.to_string())?;
    let input = directory.path().join("input");
    let payload: Vec<_> = (0..20003).map(|n| n as u8).collect();
    fs::write(&input, &payload)?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for optimize in [false, true] {
        native::compile(&output, &artifact, TARGET, false, optimize, None)?;
        let eof = Command::new(&artifact).stdin(Stdio::null()).output()?;
        assert!(eof.status.success() && eof.stdout.is_empty() && eof.stderr.is_empty());
        let good = Command::new(&artifact)
            .stdin(Stdio::from(fs::File::open(&input)?))
            .output()?;
        assert!(good.status.success());
        assert_eq!(good.stdout, payload);
        assert!(good.stderr.is_empty());
        let read_failure = Command::new(&artifact)
            .stdin(Stdio::from(
                fs::OpenOptions::new().write(true).open(&input)?,
            ))
            .output()?;
        assert_eq!(read_failure.status.code(), Some(1));
        assert!(read_failure.stdout.is_empty());
        assert_eq!(read_failure.stderr, b"Error: Kernel(Errno(9))\n");
        let write_failure = Command::new(&artifact)
            .stdin(Stdio::from(fs::File::open(&input)?))
            .stdout(Stdio::from(
                fs::OpenOptions::new().write(true).open("/dev/full")?,
            ))
            .output()?;
        assert_eq!(write_failure.status.code(), Some(1));
        assert_eq!(write_failure.stderr, b"Error: Kernel(Errno(28))\n");

        let level = if optimize {
            "opt-level=3"
        } else {
            "opt-level=0"
        };
        let compiled = Command::new(&rustc)
            .args(["--edition=2021", "-C", "overflow-checks=yes", "-C", level])
            .arg(&source)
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
