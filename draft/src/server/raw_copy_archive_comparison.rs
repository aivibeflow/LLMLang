//! Compare archived file-copy source with its whole ordinary native item.

use super::{
    changes,
    framing_projection::emitted,
    native,
    native_projection::PACKAGES,
    obligations,
    stdio_entry_projection::{load_dependencies, STDLIB, SYSCALLS},
    stdlib_projection::require_item,
    validation, Package, Program, Result, Server,
};
use llmlang_spg::{
    canonical_ast::{
        bootstrap_stdio::Provider,
        raw_copy_archive::{self, CLOSE, CSTRING, OPENAT},
        raw_echo_archive::{DIAGNOSTIC, READ},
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
    "/../../examples/0005-syscall-copy"
);
const SNAPSHOT: &str = "8ed32fe56a87842aeb1d6400f8834d4cb1cc474a4d5319976a09765e040c2881";
const ENTRY: &str = "b44a0492d2ac47d3f573fc38ee88ade78f5ffbb8c5c7f9070c11e08c9381e645";
const SIGNATURE: &str = "db81768e3d6e813f315bc28fb67fa8909a31cbbfdd7f181ddf5d7b968f63159d";
const LIBC: &str = "4c0d06fdcc0202f36fe117f26aef2ebdf42a855deb9e7809123eccb73203acab";
const BUILTIN: &str = "d0526cf34cc93eb289651b5201d37f7a698bf0cbbdc7f10014e7a1631d66ca1f";
const TARGET: native::Target<'_> = native::LINUX_X86_64;
const TRAP: &str = "39c2bac38cc6a404e0448efeb1113004c3089fd70c1ea3a3e3e82f9fae774324";
const APPEND: &str = "b23280508fb94aa9e484831ecc5b76f51b1895066df417c0315121ff3dfb327b";
const CSTRING_CHILDREN: [&str; 3] = [
    "92393a1195a5c28ed2637f49e08fa837a85508c86706fd42ac58521af22d1e4a",
    APPEND,
    TRAP,
];
const DIAGNOSTIC_CHILDREN: [&str; 5] = [
    "4719134cf3dc6a7625ab516ee7d6f9498906047cff3c9b78d33671aaab4d099a",
    "9d5c2d551c6ef2bc1c1114da27fab94e53e29b302d5250751727eff21a265f1d",
    "45e131cf8d505ee46648823a68726e9e23516321bc9dafb952566985965cfcb4",
    APPEND,
    TRAP,
];
const SYSCALLS_USED: [(&str, &str, u16, usize); 4] = [
    ("openat", OPENAT, 257, 4),
    ("close", CLOSE, 3, 1),
    ("read", READ, 0, 3),
    ("write", WRITE, 1, 3),
];

fn program() -> Result<Program> {
    let (program, snapshot) = Server::load_snapshot(Path::new(EXAMPLE))?;
    if program.unified || snapshot != SNAPSHOT {
        return Err(validation("changed archived raw copy executable"));
    }
    Ok(program)
}

fn lower(package: &Package) -> Result<(native::Output, [Provider; 6])> {
    let program = program()?;
    if package != &program.package() {
        return Err(validation("changed archived raw copy package"));
    }
    let directory = super::tests::private_state_directory();
    let mut server = Server::open(directory.path())?;
    load_dependencies(&mut server)?;
    let (libc, snapshot) = Server::load_snapshot(&Path::new(PACKAGES).join("libc"))?;
    if snapshot != LIBC {
        return Err(validation("changed archived raw copy libc snapshot"));
    }
    server.state.snapshots.insert(snapshot, libc);
    let mut linked = server.validate(&program)?;
    let output = server.native_output(&program, &mut linked, TARGET)?;
    let syscalls = &server.state.snapshots[SYSCALLS];
    let builtin = &server.state.snapshots[BUILTIN];
    let libc = &server.state.snapshots[LIBC];
    let stdlib = &server.state.snapshots[STDLIB];
    let builtin_catalog = Server::native_catalog(builtin)?;
    let raw = &builtin_catalog["builtin.syscall"];
    if raw.select(TARGET, &builtin.tables["functions"])? != (TARGET, RAW)
        || !output.executable
        || !output.imports.is_empty()
        || output.calls.len() != 14
    {
        return Err(validation(format!(
            "changed archived raw copy closure: {:?}",
            output.calls.keys()
        )));
    }
    for (caller, expected, owner) in [
        (
            ENTRY,
            &[CSTRING, OPENAT, CLOSE, READ, WRITE, DIAGNOSTIC][..],
            &program,
        ),
        (CSTRING, &CSTRING_CHILDREN[..], stdlib),
        (DIAGNOSTIC, &DIAGNOSTIC_CHILDREN[..], libc),
        (OPENAT, &[RAW][..], syscalls),
        (CLOSE, &[RAW][..], syscalls),
        (READ, &[RAW][..], syscalls),
        (WRITE, &[RAW][..], syscalls),
    ] {
        let edges = output
            .calls
            .get(caller)
            .ok_or_else(|| validation(format!("missing archived raw copy edge set {caller}")))?;
        if edges.len() != expected.len()
            || edges
                .iter()
                .map(|edge| edge.callee_impl_hash.as_str())
                .collect::<BTreeSet<_>>()
                != expected.iter().copied().collect()
        {
            return Err(validation(format!(
                "changed archived raw copy call set for {caller}: {edges:?}"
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
                "changed original raw copy obligations for {caller}"
            )));
        }
    }
    for (_, caller, _, _) in SYSCALLS_USED {
        let edge = output.calls[caller].first().expect("checked raw provider");
        if edge.required_contract_hash != EMPTY
            || !edge.binding.as_ref().is_some_and(|binding| {
                binding.interface == raw.pin
                    && (binding.target_arch.as_str(), binding.target_os.as_str()) == TARGET
                    && (binding.binding_arch.as_str(), binding.binding_os.as_str()) == TARGET
            })
        {
            return Err(validation(format!(
                "changed raw copy kernel edge for {caller}"
            )));
        }
    }
    let leaves: BTreeSet<_> = [RAW]
        .into_iter()
        .chain(CSTRING_CHILDREN)
        .chain(DIAGNOSTIC_CHILDREN)
        .collect();
    for leaf in leaves {
        if output.calls.get(leaf).is_none_or(|edges| !edges.is_empty()) {
            return Err(validation(format!("changed archived raw copy leaf {leaf}")));
        }
    }
    let mut providers = Vec::new();
    let entry = &output.calls[ENTRY];
    for (name, implementation, owner, snapshot, scope, prototype) in [
        (
            "stdlib.cstring_from_bytes",
            CSTRING,
            stdlib,
            STDLIB,
            ("", ""),
            "(input: ByteSlice) -> CStringResult",
        ),
        (
            "syscalls.openat",
            OPENAT,
            syscalls,
            SYSCALLS,
            TARGET,
            "(dfd: I32, path: CString, flags: I32, mode: U16) -> AbiResult",
        ),
        (
            "syscalls.close",
            CLOSE,
            syscalls,
            SYSCALLS,
            TARGET,
            "(fd: U32) -> AbiResult",
        ),
        (
            "syscalls.read",
            READ,
            syscalls,
            SYSCALLS,
            TARGET,
            "(fd: U32, buf: WriteBuffer<count>, count: Usize) -> AbiResult",
        ),
        (
            "syscalls.write",
            WRITE,
            syscalls,
            SYSCALLS,
            TARGET,
            "(fd: U32, buf: ReadBuffer<count>, count: Usize) -> AbiResult",
        ),
        (
            "libc.errno_message",
            DIAGNOSTIC,
            libc,
            LIBC,
            TARGET,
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
            .ok_or_else(|| validation("missing archived raw copy binding"))?;
        let row = &owner.tables["functions"][implementation];
        let signature = owner
            .package()
            .function_signature(row)
            .map_err(validation)?;
        if selected.select(TARGET, &owner.tables["functions"])? != (scope, implementation)
            || binding.interface != selected.pin
            || (binding.target_arch.as_str(), binding.target_os.as_str()) != TARGET
            || (binding.binding_arch.as_str(), binding.binding_os.as_str()) != scope
            || row["provided_contract_hash"] != edge.required_contract_hash
            || llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?
                != prototype
            || changes::function_identity(
                &signature.typed,
                &row["canonical_body"],
                &edge.required_contract_hash,
                scope,
            )? != implementation
        {
            return Err(validation(format!(
                "changed archived raw copy provider {name}"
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
        providers.try_into().expect("six exact archived providers"),
    ))
}

fn wrappers() -> [syn::Ident; 4] {
    SYSCALLS_USED.map(|(name, implementation, _, _)| {
        format_ident!("llmlang_syscall_{name}__{implementation}")
    })
}

fn historical(item: &ItemFn, providers: &[Provider; 6]) -> Result<Value> {
    let [openat, close, read, write] = wrappers();
    let [cstring, diagnostic] = [CSTRING, DIAGNOSTIC].map(native::source_symbol);
    let open = |path: syn::Ident,
                flags: proc_macro2::TokenStream,
                mode: proc_macro2::TokenStream| {
        quote! {
            unsafe {
                match ((AT_FDCWD) as usize,&(#path),(#flags) as usize,(#mode) as usize,) {
                    (__llmlang_syscall_arg_0,__llmlang_syscall_arg_1,__llmlang_syscall_arg_2,__llmlang_syscall_arg_3,) => unsafe {
                        #openat(__llmlang_syscall_arg_0,
                            core::convert::AsRef::<core::ffi::CStr>::as_ref(__llmlang_syscall_arg_1).as_ptr() as usize,
                            __llmlang_syscall_arg_2,__llmlang_syscall_arg_3)
                    }
                }
            }
        }
    };
    let source_open = open(
        parse_quote!(source),
        quote!(O_RDONLY | O_CLOEXEC),
        quote!(0),
    );
    let dest_open = open(
        parse_quote!(destination),
        quote!(O_WRONLY | O_CREAT | O_EXCL | O_CLOEXEC),
        quote!(0o600),
    );
    let expected: ItemFn = parse_quote! {
        fn llmlang_main(args:LaunchArgs)->ExitStatus {
            if <[_]>::len(&(args)[..]) != 2 { return 2; }
            let source=match #cstring(&args[0]) { Ok(path)=>path,Err(_)=>return 2, };
            let destination=match #cstring(&args[1]) { Ok(path)=>path,Err(_)=>return 2, };
            let result='transfer: {
                let input=#source_open;
                if input<0 { break 'transfer input; }
                let output=#dest_open;
                if output<0 {
                    unsafe { unsafe { #close((input as u32) as usize) } };
                    break 'transfer output;
                }
                let mut buffer=[0_u8;16384];
                let capacity=<[_]>::len(&(buffer)[..]);
                let result='copy: loop {
                    let count=unsafe { unsafe {
                        #read((input as u32) as usize,(&mut buffer) as *mut _ as *mut u8 as usize,(capacity) as usize)
                    } };
                    if count==-EINTR { continue; }
                    if count<0 { break count; }
                    if count==0 { break 0; }
                    let count=count as Usize;
                    let mut sent=0;
                    while sent<count {
                        let written=unsafe { unsafe {
                            #write((output as u32) as usize,(&buffer[sent..count]) as *const _ as *const u8 as usize,(count-sent) as usize)
                        } };
                        if written==-EINTR { continue; }
                        if written<0 { break 'copy written; }
                        if written==0 { break 'copy 1; }
                        sent+=written as Usize;
                    }
                };
                let output_closed=unsafe { unsafe { #close((output as u32) as usize) } };
                let input_closed=unsafe { unsafe { #close((input as u32) as usize) } };
                if result!=0 { break 'transfer result; }
                if output_closed<0 { break 'transfer output_closed; }
                input_closed
            };
            if result<0 {
                let diagnostic=#diagnostic(-result);
                unsafe { unsafe {
                    #write((2) as usize,(&diagnostic[..]) as *const _ as *const u8 as usize,(<[_]>::len(&(diagnostic)[..])) as usize)
                } };
            }
            if result!=0 { return 1; }
            return 0;
        }
    };
    if item.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(format!(
            "changed emitted raw copy entry: {}",
            item.to_token_stream()
        )));
    }
    raw_copy_archive::comparison_body(providers).map_err(validation)
}

fn checked_item(file: &File) -> Result<&ItemFn> {
    let raw = native::source_symbol(RAW);
    for (symbol, (_, _, number, arity)) in wrappers().into_iter().zip(SYSCALLS_USED) {
        let arguments: Vec<_> = (0..arity)
            .map(|index| format_ident!("word_{index}"))
            .collect();
        let padding = vec![quote!(0); 6 - arity];
        require_item(
            &file.items,
            quote! {
                pub unsafe fn #symbol(#(#arguments:usize),*)->isize {
                    unsafe { #raw(#number as usize,#(#arguments),*,#(#padding),*) }
                }
            },
        )?;
    }
    let args_type: syn::ItemType = parse_quote!(
        type LaunchArgs = Vec<Vec<u8>>;
    );
    for item in [
        args_type.to_token_stream(),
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
            const AT_FDCWD: i32 = -100;
        ),
        quote!(
            const O_RDONLY: i32 = 0;
        ),
        quote!(
            const O_WRONLY: i32 = 1;
        ),
        quote!(
            const O_CREAT: i32 = 0o100;
        ),
        quote!(
            const O_EXCL: i32 = 0o200;
        ),
        quote!(
            const O_CLOEXEC: i32 = 0o2000000;
        ),
        quote! {
            fn main() {
                std::process::exit(llmlang_main(
                    std::env::args_os().skip(1).map(std::os::unix::ffi::OsStringExt::into_vec).collect()
                ));
            }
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
        require_item(&file.items, item)?;
    }
    emitted(file, parse_quote!(llmlang_main))
}

/// Check both projections and the comparison-only storage boundary.
pub(super) fn compare(package: &Package) -> Result<BTreeMap<String, (String, String)>> {
    let (output, providers) = lower(package)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    let old = historical(checked_item(&file)?, &providers)?;
    let row = &package.tables["functions"][ENTRY];
    let source = row["canonical_body"]
        .as_str()
        .ok_or_else(|| validation("missing raw copy source"))?;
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
        return Err(validation("changed archived raw copy entry identity"));
    }
    let canonical = raw_copy_archive::project(source, &providers).map_err(validation)?;
    for (before, after) in [
        ("&args[1]", "&args[0]"),
        ("O_CREAT | O_EXCL", "O_CREAT"),
        ("unsafe { syscalls::close(input as U32) };", "return 1;"),
        ("break 'transfer output;", "break 'transfer input;"),
        ("&buffer[sent..count]", "&buffer[sent..]"),
        ("break 'copy 1", "return 1"),
        (
            "let output_closed = unsafe { syscalls::close(output",
            "let output_closed = unsafe { syscalls::close(input",
        ),
        ("break 'transfer result", "break 'transfer input_closed"),
        ("errno_message(-result)", "errno_message(result)"),
    ] {
        let edit = source.replacen(before, after, 1);
        if edit == source || raw_copy_archive::project(&edit, &providers).is_ok() {
            return Err(validation(format!(
                "raw copy source mutation was not rejected: {before}"
            )));
        }
    }
    super::libc_archive_comparison::require_archive_refusal(
        SIGNATURE,
        &canonical,
        "archived raw copy is available only for comparison",
    )?;
    if old != canonical {
        return Err(validation(
            "archived raw copy canonical correspondence differs",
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

/// Observe the original file-copy artifact and independently exercise ordered error replies.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn archived_raw_copy_preserves_path_bytes_transfer_and_cleanup_priority() -> Result<()> {
    use std::{
        ffi::OsStr,
        fs,
        os::unix::{ffi::OsStrExt, fs::PermissionsExt},
        process::Command,
    };

    let package = program()?.package();
    compare(&package)?;
    let (output, providers) = lower(&package)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    let item = checked_item(&file)?;
    let projection = historical(item, &providers)?;
    crate::native_resource::affine::stream_cleanup::copy(&projection["body"]);
    let mut changed = item.clone();
    let original = changed.block.to_token_stream().to_string();
    let edit = original.replacen(
        "break 'transfer output_closed",
        "break 'transfer input_closed",
        1,
    );
    assert_ne!(original, edit);
    changed.block = Box::new(syn::parse_str(&edit).map_err(validation)?);
    assert!(historical(&changed, &providers).is_err());

    let [openat, close, read, write] = wrappers();
    let [cstring, diagnostic] = [CSTRING, DIAGNOSTIC].map(native::source_symbol);
    let witness = quote! {
        #![allow(unused_unsafe,unused_parens,non_snake_case)]
        use std::{cell::RefCell,collections::VecDeque,ffi::{CString,CStr}};
        type LaunchArgs=Vec<Vec<u8>>;
        type ExitStatus=i32;
        type Usize=usize;
        const EINTR:isize=4;
        const AT_FDCWD:i32=-100;
        const O_RDONLY:i32=0;
        const O_WRONLY:i32=1;
        const O_CREAT:i32=0o100;
        const O_EXCL:i32=0o200;
        const O_CLOEXEC:i32=0o2000000;

        enum Call {
            CString(&'static [u8]),
            Open { path:&'static [u8], flags:usize,mode:usize,result:isize },
            Read(&'static [u8],isize),
            Write { descriptor:usize,offset:usize,bytes:&'static [u8],result:isize },
            Close(usize,isize),
            Diagnostic(isize),
        }
        #[derive(Default)]
        struct Trace { calls:VecDeque<Call>, base:Option<usize> }
        thread_local!{ static TRACE:RefCell<Trace> = Default::default(); }
        fn next()->Call { TRACE.with(|t| t.borrow_mut().calls.pop_front().expect("unexpected call")) }
        fn #cstring(bytes:&[u8])->Result<CString,std::ffi::NulError> {
            let Call::CString(expected)=next() else {panic!("unexpected conversion")};
            assert_eq!(bytes,expected);
            CString::new(bytes)
        }
        unsafe fn #openat(directory:usize,path:usize,flags:usize,mode:usize)->isize {
            let Call::Open{path:expected,flags:expected_flags,mode:expected_mode,result}=next()
                else {panic!("unexpected open")};
            assert_eq!((directory,flags,mode),((-100i32) as usize,expected_flags,expected_mode));
            assert_eq!(unsafe {CStr::from_ptr(path as *const std::ffi::c_char)}.to_bytes(),expected);
            result
        }
        unsafe fn #read(descriptor:usize,address:usize,length:usize)->isize {
            let Call::Read(bytes,result)=next() else {panic!("unexpected read")};
            assert_eq!((descriptor,length),(7,16384));
            TRACE.with(|t| {
                let mut trace=t.borrow_mut();
                assert_eq!(*trace.base.get_or_insert(address),address);
            });
            assert_eq!(result.max(0) as usize,bytes.len());
            if !bytes.is_empty() {
                unsafe {std::ptr::copy_nonoverlapping(bytes.as_ptr(),address as *mut u8,bytes.len());}
            }
            result
        }
        unsafe fn #write(descriptor:usize,address:usize,length:usize)->isize {
            let Call::Write {descriptor:expected,offset,bytes,result}=next() else {panic!("unexpected write")};
            assert_eq!((descriptor,length),(expected,bytes.len()));
            if descriptor==8 {
                let base=TRACE.with(|t| t.borrow().base.expect("read precedes file writes"));
                assert_eq!(address,base+offset);
            }
            assert_eq!(unsafe {std::slice::from_raw_parts(address as *const u8,length)},bytes);
            result
        }
        unsafe fn #close(descriptor:usize)->isize {
            let Call::Close(expected,result)=next() else {panic!("unexpected close")};
            assert_eq!(descriptor,expected);
            result
        }
        fn #diagnostic(value:isize)->Vec<u8> {
            let Call::Diagnostic(expected)=next() else {panic!("unexpected diagnostic")};
            assert_eq!(value,expected);
            format!("error {value}").into_bytes()
        }

        #item

        fn check(args:&[&[u8]],calls:Vec<Call>,status:i32) {
            TRACE.with(|t| *t.borrow_mut()=Trace {calls:calls.into(),base:None});
            assert_eq!(llmlang_main(args.iter().map(|arg|arg.to_vec()).collect()),status);
            TRACE.with(|t| assert!(t.borrow().calls.is_empty(),"omitted call"));
        }
        fn step(fd:usize,offset:usize,bytes:&'static[u8],result:isize)->Call {
            Call::Write {descriptor:fd,offset,bytes,result}
        }
        fn paths()->Vec<Call> {vec![Call::CString(b"in\xff"),Call::CString(b"out\xfe")]}
        fn source(result:isize)->Call {
            Call::Open {path:b"in\xff",flags:0o2000000,mode:0,result}
        }
        fn destination(result:isize)->Call {
            Call::Open {path:b"out\xfe",flags:0o2000301,mode:0o600,result}
        }
        fn acquired()->Vec<Call> {
            let mut calls=paths();
            calls.extend([source(7),destination(8)]);
            calls
        }
        fn main() {
            let args=&[&b"in\xff"[..],&b"out\xfe"[..]];
            check(&[],vec![],2);
            check(&[b"bad\0",b"b"],vec![Call::CString(b"bad\0")],2);
            check(&[b"a",b"bad\0"],vec![Call::CString(b"a"),Call::CString(b"bad\0")],2);

            let mut calls=paths();
            calls.extend([source(-2),Call::Diagnostic(2),step(2,0,b"error 2",7)]);
            check(args,calls,1);
            let mut calls=paths();
            calls.extend([source(7),destination(-17),Call::Close(7,-4),Call::Diagnostic(17),step(2,0,b"error 17",-4)]);
            check(args,calls,1);

            let mut calls=acquired();
            calls.extend([Call::Read(b"",-4),Call::Read(b"ab\xff",3),step(8,0,b"ab\xff",1),
                step(8,1,b"b\xff",-4),step(8,1,b"b\xff",2),Call::Read(b"x",1),step(8,0,b"x",1),
                Call::Read(b"",0),Call::Close(8,0),Call::Close(7,0)]);
            check(args,calls,0);
            let mut calls=acquired();
            calls.extend([Call::Read(b"",-5),Call::Close(8,-28),Call::Close(7,-9),Call::Diagnostic(5),
                step(2,0,b"error 5",1)]);
            check(args,calls,1);
            let mut calls=acquired();
            calls.extend([Call::Read(b"a",1),step(8,0,b"a",-32),Call::Close(8,-28),Call::Close(7,-9),
                Call::Diagnostic(32),step(2,0,b"error 32",-4)]);
            check(args,calls,1);
            let mut calls=acquired();
            calls.extend([Call::Read(b"a",1),step(8,0,b"a",0),Call::Close(8,-28),Call::Close(7,-9)]);
            check(args,calls,1);
            let mut calls=acquired();
            calls.extend([Call::Read(b"",0),Call::Close(8,-28),Call::Close(7,-9),
                Call::Diagnostic(28),step(2,0,b"error 28",8)]);
            check(args,calls,1);
            let mut calls=acquired();
            calls.extend([Call::Read(b"",0),Call::Close(8,0),Call::Close(7,-9),
                Call::Diagnostic(9),step(2,0,b"error 9",7)]);
            check(args,calls,1);
        }
    };
    let directory = super::tests::private_state_directory();
    let artifact = directory.path().join("archived_raw_copy");
    let script = directory.path().join("archived_raw_copy_trace");
    let source = directory.path().join("archived_raw_copy_trace.rs");
    fs::write(&source, witness.to_string())?;
    let payload: Vec<_> = (0..32777).map(|value| value as u8).collect();
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for optimize in [false, true] {
        native::compile(&output, &artifact, TARGET, false, optimize, None)?;
        let inputs = directory.path().join(if optimize { "o3" } else { "o0" });
        fs::create_dir(&inputs)?;
        let input = inputs.join(OsStr::from_bytes(b"input\xff"));
        let destination = inputs.join(OsStr::from_bytes(b"output\xfe"));
        fs::write(&input, &payload)?;
        let copied = Command::new(&artifact)
            .args([&input, &destination])
            .output()?;
        assert!(copied.status.success() && copied.stdout.is_empty() && copied.stderr.is_empty());
        assert_eq!(fs::read(&destination)?, payload);
        assert_eq!(
            fs::metadata(&destination)?.permissions().mode() & 0o777,
            0o600
        );
        let existing = Command::new(&artifact)
            .args([&input, &destination])
            .output()?;
        assert_eq!(existing.status.code(), Some(1));
        assert_eq!(existing.stderr, b"Error: Kernel(Errno(17))\n");
        assert_eq!(fs::read(&destination)?, payload);
        let untouched = inputs.join("untouched");
        let missing = Command::new(&artifact)
            .args([&inputs.join("missing"), &untouched])
            .output()?;
        assert_eq!(missing.status.code(), Some(1));
        assert_eq!(missing.stderr, b"Error: Kernel(Errno(2))\n");
        assert!(!untouched.exists());
        let empty = inputs.join("empty");
        fs::write(&empty, b"")?;
        let empty_copy = inputs.join("empty_copy");
        assert!(Command::new(&artifact)
            .args([&empty, &empty_copy])
            .output()?
            .status
            .success());
        assert!(fs::read(&empty_copy)?.is_empty());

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
