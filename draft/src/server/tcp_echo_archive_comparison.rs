//! Compare the archived freestanding loopback TCP echo example.

use super::{
    changes, framing_projection::emitted, native, native_projection::PACKAGES, obligations,
    stdio_entry_projection::SYSCALLS, stdlib_projection::require_item, validation, Package,
    Program, Result, Server,
};
use llmlang_spg::{
    canonical_ast::{
        bootstrap_stdio::Provider,
        raw_hello_archive::RAW,
        tcp_echo_archive::{self, NET_RECORD, NET_SNAPSHOT, PINS},
        BOOTSTRAP_LENGTH_CONTRACT as EMPTY,
    },
    semantic_identity::body_hash,
};
use quote::{format_ident, quote, ToTokens};
use serde_json::Value;
use std::{collections::BTreeMap, path::Path};
use syn::{parse_quote, File, Item, ItemFn};

const EXAMPLE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/0008-syscall-tcp-echo"
);
const SNAPSHOT: &str = "e721e62b0fdea4772b6703d6b5ffa3883dddd5199883aab859037a73e5ae50c8";
const ENTRY: &str = "c18a9169736826c65952e16d8f51e736e923c51c0f61ccc54ea9d59633c13be0";
const SIGNATURE: &str = "d2b7b1e4cf2da8dd72357b07d33b41a272c5770015e917ac85fdcd25dd83827c";
const BUILTIN: &str = "d0526cf34cc93eb289651b5201d37f7a698bf0cbbdc7f10014e7a1631d66ca1f";
const TARGET: native::Target<'_> = native::LINUX_X86_64;

fn program() -> Result<Program> {
    let (program, snapshot) = Server::load_snapshot(Path::new(EXAMPLE))?;
    if program.unified || snapshot != SNAPSHOT {
        return Err(validation("changed archived TCP echo executable"));
    }
    Ok(program)
}

fn lower(package: &Package) -> Result<(native::Output, [Provider; 11])> {
    let program = program()?;
    if package != &program.package() {
        return Err(validation("changed archived TCP echo package"));
    }
    let directory = super::tests::private_state_directory();
    let mut server = Server::open(directory.path())?;
    for (name, expected) in [
        ("builtin", BUILTIN),
        ("syscalls", SYSCALLS),
        ("linux_net", NET_SNAPSHOT),
    ] {
        let (dependency, snapshot) = Server::load_snapshot(&Path::new(PACKAGES).join(name))?;
        if snapshot != expected {
            return Err(validation(format!("changed archived {name} for TCP echo")));
        }
        server.state.snapshots.insert(snapshot, dependency);
    }
    let mut linked = server.validate(&program)?;
    let output = server.native_output(&program, &mut linked, TARGET)?;
    let syscalls = &server.state.snapshots[SYSCALLS];
    let linux_net = &server.state.snapshots[NET_SNAPSHOT];
    let builtin = &server.state.snapshots[BUILTIN];
    let sys_catalog = Server::native_catalog(syscalls)?;
    let net_catalog = Server::native_catalog(linux_net)?;
    let builtin_catalog = Server::native_catalog(builtin)?;
    let raw = &builtin_catalog["builtin.syscall"];
    if !output.executable
        || !output.imports.is_empty()
        || output.calls.len() != 13
        || output.calls.get(RAW).is_none_or(|edges| !edges.is_empty())
        || raw.select(TARGET, &builtin.tables["functions"])? != (TARGET, RAW)
    {
        return Err(validation(format!(
            "changed archived TCP echo closure: {:?}",
            output.calls.keys()
        )));
    }
    let top = output
        .calls
        .get(ENTRY)
        .ok_or_else(|| validation("missing TCP echo entry calls"))?;
    if top.len() != PINS.len() {
        return Err(validation(format!(
            "changed TCP echo entry call count: {}",
            top.len()
        )));
    }
    let mut providers = Vec::new();
    for pin in PINS {
        let (owner, snapshot, catalog) = if pin.number_and_arity.is_some() {
            (syscalls, SYSCALLS, &sys_catalog)
        } else {
            (linux_net, NET_SNAPSHOT, &net_catalog)
        };
        let binding = catalog
            .get(pin.name)
            .ok_or_else(|| validation(format!("missing archived {}", pin.name)))?;
        let row = &owner.tables["functions"][pin.implementation];
        let signature = owner
            .package()
            .function_signature(row)
            .map_err(validation)?;
        if binding.select(TARGET, &owner.tables["functions"])? != (TARGET, pin.implementation)
            || binding.pin.interface_hash != pin.interface
            || binding.pin.required_contract_hash != pin.contract
            || row["function_signature_hash"] != pin.signature
            || row["provided_contract_hash"] != pin.contract
            || changes::function_identity(
                &signature.typed,
                &row["canonical_body"],
                pin.contract,
                TARGET,
            )? != pin.implementation
            || !top
                .iter()
                .any(|edge| is_pinned(edge, pin.implementation, &binding.pin))
        {
            return Err(validation(format!(
                "changed archived {} signature or binding",
                pin.name
            )));
        }
        let edges = output
            .calls
            .get(pin.implementation)
            .ok_or_else(|| validation(format!("missing original caller {}", pin.name)))?;
        let expected = usize::from(pin.number_and_arity.is_some());
        if edges.len() != expected || edges.iter().any(|edge| !is_pinned(edge, RAW, &raw.pin)) {
            return Err(validation(format!(
                "changed original calls for {}: {edges:?}",
                pin.name
            )));
        }
        require_obligations(&mut linked, owner, &output, pin.implementation)?;
        providers.push(Provider {
            version_hash: binding.pin.version_hash.clone(),
            snapshot_id: snapshot.into(),
            qualified_interface: binding.pin.name.clone(),
            interface_hash: pin.interface.into(),
            required_contract_hash: pin.contract.into(),
            function_signature_hash: pin.signature.into(),
            implementation_hash: pin.implementation.into(),
        });
    }
    require_obligations(&mut linked, &program, &output, ENTRY)?;
    Ok((
        output,
        providers
            .try_into()
            .map_err(|_| validation("changed TCP echo provider count"))?,
    ))
}

fn is_pinned(edge: &obligations::ResolvedCall, id: &str, pin: &native::InterfacePin) -> bool {
    edge.callee_impl_hash == id
        && edge.required_contract_hash == pin.required_contract_hash
        && edge.binding.as_ref().is_some_and(|receipt| {
            receipt.interface == *pin
                && (receipt.target_arch.as_str(), receipt.target_os.as_str()) == TARGET
                && (receipt.binding_arch.as_str(), receipt.binding_os.as_str()) == TARGET
        })
}

fn require_obligations(
    linked: &mut Package,
    owner: &Program,
    output: &native::Output,
    caller: &str,
) -> Result<()> {
    let stored = owner.tables["verification_obligations"]
        .iter()
        .filter(|(_, row)| row["kind"] == "call_compatibility" && row["caller_impl_hash"] == caller)
        .map(|(id, row)| (id.clone(), row.clone()))
        .collect();
    linked.manifest = owner.manifest.clone();
    if obligations::rows(
        linked,
        &BTreeMap::from([(caller.into(), output.calls[caller].clone())]),
    )? != stored
    {
        return Err(validation(format!(
            "changed original TCP echo obligations for {caller}"
        )));
    }
    Ok(())
}

fn symbols() -> [syn::Ident; 11] {
    PINS.map(|pin| {
        if let Some(operation) = pin.name.strip_prefix("syscalls.") {
            format_ident!("llmlang_syscall_{operation}__{}", pin.implementation)
        } else {
            native::source_symbol(pin.implementation)
        }
    })
}

fn historical(item: &ItemFn, providers: &[Provider; 11]) -> Result<Value> {
    let [socket, bind, listen, bound_address, connect, accept, write, read, close, loopback, size] =
        symbols();
    let expected: ItemFn = parse_quote! {
        fn llmlang_main() -> ExitStatus {
            let listener = unsafe { unsafe {
                #socket((AF_INET) as usize, (SOCK_STREAM | SOCK_CLOEXEC) as usize, (0) as usize)
            } };
            if listener < 0 { return 1; }
            let listener = listener as i32;
            let mut address = #loopback(0);
            let mut address_size = #size() as i32;
            let mut client = -1_i32;
            let mut server = -1_i32;
            let mut status = 1;
            'exchange: {
                if unsafe { unsafe {
                    #bind((listener) as usize, ((&mut address as *mut _) as MutPtr<sockaddr>) as *mut _ as *mut u8 as usize, (address_size) as usize)
                } } < 0 || unsafe { unsafe {
                    #listen((listener) as usize, (1) as usize)
                } } < 0 || unsafe { unsafe {
                    #bound_address((listener) as usize, ((&mut address as *mut _) as MutPtr<sockaddr>) as *mut _ as *mut u8 as usize, (&mut address_size) as *mut _ as *mut u8 as usize)
                } } < 0 { break 'exchange; }
                client = unsafe { unsafe {
                    #socket((AF_INET) as usize, (SOCK_STREAM | SOCK_CLOEXEC) as usize, (0) as usize)
                } } as i32;
                if client < 0 || unsafe { unsafe {
                    #connect((client) as usize, ((&mut address as *mut _) as MutPtr<sockaddr>) as *mut _ as *mut u8 as usize, (address_size) as usize)
                } } < 0 { break 'exchange; }
                server = unsafe { unsafe { #accept((listener) as usize, 0usize, 0usize) } } as i32;
                if server < 0 { break 'exchange; }
                let message = b"LLMLang TCP echo\x00\xFF\n";
                let mut received = [0_u8; 19];
                let mut response = [0_u8; 19];
                for (source, destination, bytes) in [
                    (client, server, &mut received),
                    (server, client, &mut response),
                ] {
                    let mut sent = 0;
                    while sent < <[_]>::len(&(message)[..]) {
                        let written = unsafe { unsafe {
                            #write((source as u32) as usize, (&message[sent..]) as *const _ as *const u8 as usize, (<[_]>::len(&(message)[..]) - sent) as usize)
                        } };
                        if written == -EINTR { continue; }
                        if written <= 0 { break 'exchange; }
                        sent += written as Usize;
                    }
                    let mut count = 0;
                    while count < <[_]>::len(&(bytes)[..]) {
                        let remaining = <[_]>::len(&(bytes)[..]) - count;
                        let read_count = unsafe { unsafe {
                            #read((destination as u32) as usize, (&mut bytes[count..]) as *mut _ as *mut u8 as usize, (remaining) as usize)
                        } };
                        if read_count == -EINTR { continue; }
                        if read_count <= 0 { break 'exchange; }
                        count += read_count as Usize;
                    }
                    if &*bytes != message { break 'exchange; }
                }
                let mut sent = 0;
                while sent < <[_]>::len(&(response)[..]) {
                    let written = unsafe { unsafe {
                        #write((1) as usize, (&response[sent..]) as *const _ as *const u8 as usize, (<[_]>::len(&(response)[..]) - sent) as usize)
                    } };
                    if written == -EINTR { continue; }
                    if written <= 0 { break 'exchange; }
                    sent += written as Usize;
                }
                status = 0;
            }
            if server >= 0 && unsafe { unsafe { #close((server as u32) as usize) } } < 0 { status = 1; }
            if client >= 0 && unsafe { unsafe { #close((client as u32) as usize) } } < 0 { status = 1; }
            if unsafe { unsafe { #close((listener as u32) as usize) } } < 0 { status = 1; }
            return status;
        }
    };
    if item.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation("changed whole emitted TCP echo entry"));
    }
    tcp_echo_archive::comparison_body(providers).map_err(validation)
}

fn check_layout(file: &File) -> Result<()> {
    let record = format_ident!("Record_{NET_RECORD}");
    let [.., loopback, size] = symbols();
    let owner = file
        .items
        .iter()
        .find_map(|item| match item {
            Item::Mod(module) if module.ident == "llmlang_record_owner_0" => {
                module.content.as_ref().map(|(_, body)| body)
            }
            _ => None,
        })
        .ok_or_else(|| validation("missing archived TCP address owner"))?;
    for expected in [
        quote! {
            #[derive(Clone, Copy)] #[repr(C)]
            pub struct #record {
                pub family: u16, pub port: u16, pub address: u32,
                pub padding_first: u32, pub padding_second: u32,
            }
        },
        quote! {
            const _: () = {
                assert!(core::mem::size_of::<#record>() == 16);
                assert!(core::mem::align_of::<#record>() == 4);
                assert!(core::mem::offset_of!(#record, family) == 0);
                assert!(core::mem::offset_of!(#record, port) == 2);
                assert!(core::mem::offset_of!(#record, address) == 4);
                assert!(core::mem::offset_of!(#record, padding_first) == 8);
                assert!(core::mem::offset_of!(#record, padding_second) == 12);
            };
        },
        quote! {
            pub(crate) fn #size() -> u64 { (| | -> Result<_, LlmlangError> { return Ok(16u64); })().unwrap() }
        },
        quote! {
            pub(crate) fn #loopback(port: u16) -> #record {
                #record {
                    family: 2u16, port: (port - (port / 256u16) * 256u16) * 256u16 + port / 256u16,
                    address: 0x0100007fu32, padding_first: 0u32, padding_second: 0u32
                }
            }
        },
    ] {
        require_item(owner, expected)?;
    }
    for expected in [
        quote!(pub use llmlang_record_owner_0::#record;),
        quote!(pub(crate) use llmlang_record_owner_0::#loopback;),
        quote!(pub(crate) use llmlang_record_owner_0::#size;),
    ] {
        require_item(&file.items, expected)?;
    }
    Ok(())
}

fn checked_item(file: &File) -> Result<&ItemFn> {
    for attribute in ["no_std", "no_main"] {
        if !file
            .attrs
            .iter()
            .any(|item| item.path().is_ident(attribute))
        {
            return Err(validation("changed archived TCP echo freestanding scope"));
        }
    }
    check_layout(file)?;
    let raw = native::source_symbol(RAW);
    for (symbol, pin) in symbols().into_iter().zip(PINS) {
        let Some((number, arity)) = pin.number_and_arity else {
            continue;
        };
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
            type MutPtr<T> = *mut T;
        ),
        quote!(
            type sockaddr = u8;
        ),
        quote!(
            const EINTR: isize = 4;
        ),
        quote!(
            const AF_INET: i32 = 2;
        ),
        quote!(
            const O_CLOEXEC: i32 = 0o2000000;
        ),
        quote!(
            const SOCK_STREAM: i32 = 1;
        ),
        quote!(
            const SOCK_CLOEXEC: i32 = O_CLOEXEC;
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

/// Compare the whole entry and require explicit refusal at ordinary admission.
pub(super) fn compare(package: &Package) -> Result<BTreeMap<String, (String, String)>> {
    let (output, providers) = lower(package)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    let old = historical(checked_item(&file)?, &providers)?;
    let row = &package.tables["functions"][ENTRY];
    let source = row["canonical_body"]
        .as_str()
        .ok_or_else(|| validation("missing archived TCP echo source"))?;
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
        return Err(validation("changed archived TCP echo identity"));
    }
    let candidate = tcp_echo_archive::project(source, &providers).map_err(validation)?;
    for (before, after) in [
        ("sockaddr_in_loopback(0)", "sockaddr_in_loopback(1)"),
        ("&mut address_size", "&mut client"),
        ("accept(listener, null, null)", "accept(listener, null, &mut address_size)"),
        ("let mut received = [0_u8; 19]", "let mut received = [0_u8; 18]"),
        ("if client >= 0", "if client > 0"),
        ("accept(listener, null, null)", "accept(client, null, null)"),
        (
            "(server, client, &mut response)",
            "(client, server, &mut response)",
        ),
        ("&message[sent..]", "&message[..]"),
        ("&mut bytes[count..]", "&mut bytes[..]"),
        ("&*bytes != message", "&*bytes == message"),
        ("close(server as U32)", "close(client as U32)"),
    ] {
        let edit = source.replacen(before, after, 1);
        if edit == source || tcp_echo_archive::project(&edit, &providers).is_ok() {
            return Err(validation(format!(
                "TCP echo source edit was not rejected: {before}"
            )));
        }
    }
    super::libc_archive_comparison::require_archive_refusal(
        SIGNATURE,
        &candidate,
        "archived TCP echo is available only for comparison",
    )?;
    if old != candidate {
        return Err(validation("archived TCP echo correspondence differs"));
    }
    Ok(BTreeMap::from([(
        ENTRY.into(),
        (
            body_hash(&old).map_err(validation)?,
            body_hash(&candidate).map_err(validation)?,
        ),
    )]))
}

/// Observe the real loopback fixture and inject bounded progress and failure responses.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn archived_localhost_echo_observes_progress_and_cleanup() -> Result<()> {
    use super::float_verification::{self, Reader, Tail};
    use std::{fs, process::Command};

    for (small, lowers) in [
        (
            parse_quote!({
                let listener = 7;
                return listener;
            }),
            true,
        ),
        (
            parse_quote!({
                let listener = unsafe { socket(AF_INET, SOCK_STREAM | SOCK_CLOEXEC, 0) };
                return 1;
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
    let (output, mut providers) = lower(&package)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    let item = checked_item(&file)?;
    let projection = historical(item, &providers)?;
    crate::native_resource::affine::stream_cleanup::tcp(&projection["body"]);
    let mut wrong = item.clone();
    let original = wrong.block.to_token_stream().to_string();
    let edit = original.replacen("bytes [count ..]", "bytes [..]", 1);
    assert_ne!(original, edit);
    wrong.block = Box::new(syn::parse_str(&edit).map_err(validation)?);
    assert!(historical(&wrong, &providers).is_err());
    providers[9].snapshot_id = BUILTIN.into();
    assert!(tcp_echo_archive::comparison_body(&providers).is_err());

    let [socket, bind, listen, bound_address, connect, accept, write, read, close, loopback, size] =
        symbols();
    let scripted = quote! {
        #![allow(unused_parens, unused_unsafe, non_camel_case_types, non_snake_case)]
        use std::{cell::RefCell, collections::VecDeque};

        type ExitStatus = i32;
        type MutPtr<T> = *mut T;
        type sockaddr = u8;
        type Usize = usize;
        const EINTR: isize = 4;
        const AF_INET: i32 = 2;
        const SOCK_STREAM: i32 = 1;
        const SOCK_CLOEXEC: i32 = 524288;
        const PAYLOAD: &[u8; 19] = b"LLMLang TCP echo\0\xff\n";

        #[repr(C)]
        struct Address { family: u16, port: u16, address: [u8; 4], padding: [u8; 8] }
        fn #loopback(port: u16) -> Address {
            assert_eq!(port, 0);
            Address { family: 2, port, address: [127, 0, 0, 1], padding: [0; 8] }
        }
        fn #size() -> u64 { 16 }

        #[derive(Debug)]
        enum Step {
            Socket(isize), Bind(isize), Listen(isize), BoundAddress(isize), Connect(isize), Accept(isize),
            Write(usize, usize, isize), Read(usize, usize, isize, bool), Close(usize, isize),
        }
        use Step::*;
        thread_local! { static STEPS: RefCell<VecDeque<Step>> = RefCell::new(VecDeque::new()); }
        fn step() -> Step {
            STEPS.with_borrow_mut(|steps| steps.pop_front().expect("unexpected extra provider call"))
        }

        unsafe fn #socket(family: usize, kinds: usize, protocol: usize) -> isize {
            assert_eq!((family, kinds, protocol), (2, 524289, 0));
            let Socket(result) = step() else { panic!("unexpected socket") };
            result
        }
        unsafe fn assert_address(pointer: usize, port: u16) {
            let address = unsafe { &*(pointer as *const Address) };
            assert_eq!((address.family, address.port, address.address, address.padding),
                (2, port.to_be(), [127, 0, 0, 1], [0; 8]));
        }
        unsafe fn #bind(listener: usize, pointer: usize, len: usize) -> isize {
            assert_eq!((listener, len), (10, 16));
            unsafe { assert_address(pointer, 0) };
            let Bind(result) = step() else { panic!("unexpected bind") };
            result
        }
        unsafe fn #listen(listener: usize, backlog: usize) -> isize {
            assert_eq!((listener, backlog), (10, 1));
            let Listen(result) = step() else { panic!("unexpected listen") };
            result
        }
        unsafe fn #bound_address(listener: usize, pointer: usize, length: usize) -> isize {
            assert_eq!(listener, 10);
            unsafe { assert_address(pointer, 0) };
            assert_eq!(unsafe { *(length as *const i32) }, 16);
            let BoundAddress(result) = step() else { panic!("unexpected getsockname") };
            if result == 0 {
                unsafe { (*(pointer as *mut Address)).port = 45123u16.to_be(); }
            }
            result
        }
        unsafe fn #connect(client: usize, pointer: usize, len: usize) -> isize {
            assert_eq!((client, len), (11, 16));
            unsafe { assert_address(pointer, 45123) };
            let Connect(result) = step() else { panic!("unexpected connect") };
            result
        }
        unsafe fn #accept(listener: usize, address: usize, length: usize) -> isize {
            assert_eq!((listener, address, length), (10, 0, 0));
            let Accept(result) = step() else { panic!("unexpected accept") };
            result
        }
        unsafe fn #write(fd: usize, pointer: usize, length: usize) -> isize {
            let Write(expected_fd, expected_length, result) = step() else { panic!("unexpected write") };
            assert_eq!((fd, length), (expected_fd, expected_length));
            let supplied = unsafe { std::slice::from_raw_parts(pointer as *const u8, length) };
            assert_eq!(supplied, &PAYLOAD[PAYLOAD.len() - length..]);
            result
        }
        unsafe fn #read(fd: usize, pointer: usize, length: usize) -> isize {
            let Read(expected_fd, expected_length, result, corrupt) = step() else { panic!("unexpected read") };
            assert_eq!((fd, length), (expected_fd, expected_length));
            if result > 0 {
                let count = result as usize;
                assert!(count <= length);
                let start = PAYLOAD.len() - length;
                let returned = unsafe { std::slice::from_raw_parts_mut(pointer as *mut u8, count) };
                returned.copy_from_slice(&PAYLOAD[start..start + count]);
                if corrupt { returned[0] ^= 1; }
            }
            result
        }
        unsafe fn #close(fd: usize) -> isize {
            let Close(expected_fd, result) = step() else { panic!("unexpected close") };
            assert_eq!(fd, expected_fd);
            result
        }

        #item

        fn cleanup() -> [Step; 3] { [Close(12, 0), Close(11, 0), Close(10, 0)] }
        fn setup() -> [Step; 7] {
            [Socket(10), Bind(0), Listen(0), BoundAddress(0), Socket(11), Connect(0), Accept(12)]
        }
        fn exchange() -> [Step; 4] {
            [Write(11, 19, 19), Read(12, 19, 19, false), Write(12, 19, 19), Read(11, 19, 19, false)]
        }
        fn run(expected: i32, script: impl IntoIterator<Item = Step>) {
            STEPS.set(script.into_iter().collect());
            assert_eq!(llmlang_main(), expected);
            STEPS.with_borrow(|steps| assert!(steps.is_empty(), "unused provider calls: {steps:?}"));
        }

        fn main() {
            run(1, [Socket(-24)]);
            run(1, [Socket(10), Bind(-98), Close(10, 0)]);
            run(1, [Socket(10), Bind(0), Listen(-1), Close(10, 0)]);
            run(1, [Socket(10), Bind(0), Listen(0), BoundAddress(-22), Close(10, 0)]);
            run(1, [Socket(10), Bind(0), Listen(0), BoundAddress(0), Socket(-24), Close(10, 0)]);
            run(1, [Socket(10), Bind(0), Listen(0), BoundAddress(0), Socket(11), Connect(-111), Close(11, 0), Close(10, 0)]);
            run(1, [Socket(10), Bind(0), Listen(0), BoundAddress(0), Socket(11), Connect(0), Accept(-4), Close(11, 0), Close(10, 0)]);
            run(1, setup().into_iter().chain([Write(11, 19, 0)]).chain(cleanup()));
            run(1, setup().into_iter().chain([Write(11, 19, 19), Read(12, 19, 0, false)]).chain(cleanup()));
            run(1, setup().into_iter().chain([Write(11, 19, 19), Read(12, 19, 19, true)]).chain(cleanup()));
            run(1, setup().into_iter().chain(exchange()).chain([Write(1, 19, -28)]).chain(cleanup()));
            run(1, setup().into_iter().chain(exchange()).chain([Write(1, 19, 19), Close(12, -4), Close(11, 0), Close(10, 0)]));
            run(1, setup().into_iter().chain(exchange()).chain([Write(1, 19, 19), Close(12, -4), Close(11, -4), Close(10, -4)]));
            run(1, setup().into_iter().chain([Write(11, 19, 19), Read(12, 19, 19, false),
                Write(12, 19, 19), Read(11, 19, 19, true)]).chain(cleanup()));
            run(0, setup().into_iter().chain([
                Write(11, 19, -4), Write(11, 19, 5), Write(11, 14, 14),
                Read(12, 19, 6, false), Read(12, 13, -4, false), Read(12, 13, 13, false),
                Write(12, 19, 13), Write(12, 6, 6), Read(11, 19, 19, false),
                Write(1, 19, 3), Write(1, 16, -4), Write(1, 16, 16),
            ]).chain(cleanup()));
        }
    };
    let directory = super::tests::private_state_directory();
    let script_source = directory.path().join("tcp_echo_responses.rs");
    fs::write(&script_source, scripted.to_string())?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for (optimize, level) in [(false, "0"), (true, "3")] {
        let artifact = directory.path().join(format!("tcp-echo-o{level}"));
        native::compile(&output, &artifact, TARGET, false, optimize, None)?;
        let ordinary = Command::new(&artifact).output()?;
        assert_eq!(ordinary.status.code(), Some(0));
        assert_eq!(ordinary.stdout.as_slice(), tcp_echo_archive::MESSAGE);
        assert!(ordinary.stderr.is_empty());

        let script = directory.path().join(format!("scripted-tcp-echo-o{level}"));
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
