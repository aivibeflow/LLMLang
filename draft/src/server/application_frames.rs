//! Structural diagnostics for Linux proposals with missing foreign providers.
//! No application row or call is emitted. Only the two qualified by-value
//! network operations can resolve here. Bare syscall names remain unbound.
use super::{
    changes::{pinned_native_import, pinned_package_requirement},
    hash, layout_size::CheckedSize, native, publication, record_call,
    unified_resolution::RequiredPins, validation, Package, Program, Result, Server, ServerError,
};
use llmlang_spg::named_function_text::c_literal_bytes;
use quote::ToTokens;
use serde_json::{json, Value};
use std::alloc::Layout;
use syn::{parse_quote, Block, Expr, ExprLit, Lit, Stmt};

#[path = "pipe_memory.rs"]
mod pipe_memory;
#[path = "pipe_lowering.rs"]
mod pipe_lowering;

const CONSTRUCTOR: &str = "linux_net.sockaddr_in_loopback";
const SIZE: &str = "linux_net.sockaddr_in_size";

fn exact(actual: &Block, expected: Block, message: &str) -> Result<()> {
    if actual.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(message));
    }
    Ok(())
}

fn initializer(statement: &Stmt) -> Option<&Expr> {
    let Stmt::Local(local) = statement else { return None };
    Some(local.init.as_ref()?.expr.as_ref())
}

// Use the selected ABI scalar sizes. This constructs the required geometry
// locally, without registering pollfd as a published record or a pointer type.
fn scalar(kind: &str) -> Result<Layout> {
    let (_, width, alignment) = llmlang_spg::c_scalar_type(kind)
        .ok_or_else(|| validation("unsupported C frame field"))?;
    Layout::from_size_align(width as usize, alignment as usize).map_err(validation)
}

fn pipe_storage() -> Result<Value> {
    let fd = scalar("I32")?;
    let event = scalar("I16")?;
    let (pair, writer) = fd.extend(fd).map_err(validation)?;
    let (prefix, events) = fd.extend(event).map_err(validation)?;
    let (poll, revents) = prefix.extend(event).map_err(validation)?;
    let poll = poll.pad_to_align();
    if pair.align() != 4 || (writer, pair.size(), events, revents, poll.size(), poll.align()) != (4,8,4,6,8,4)
        || revents + event.size() != poll.size()
    {
        return Err(validation("unexpected C pair or poll geometry"));
    }
    Ok(json!({
        "slot_offsets":[0,writer], "pair_bytes":pair.size(),
        "required_pollfd":{"fields":["I32","I16","I16"],"offsets":[0,events,revents],
                           "size":poll.size(),"align":poll.align()},
    }))
}

fn pipe(body: &Block) -> Result<Value> {
    // Check the complete short-circuit chain. A one-element borrow by
    // itself supplies no evidence that pipe2 may write the adjacent slot.
    let expected: Block = parse_quote!({
        let mut fds = [-1_i32; 2];
        if unsafe { pipe2(&mut fds[0], O_CLOEXEC) } < 0 { return 1; }
        let mut entry = pollfd { fd: fds[0], events: POLLIN, revents: 0 };
        let mut byte = [0_u8; 1];
        let passed = unsafe { poll(&mut entry, 1, 10) } == 0
            && unsafe { write(fds[1] as U32, b"x", 1) } == 1
            && unsafe { poll(&mut entry, 1, 1000) } == 1
            && entry.revents & POLLIN != 0
            && unsafe { read(fds[0] as U32, &mut byte, 1) } == 1
            && byte[0] == b'x';
        let output_closed = unsafe { close(fds[1] as U32) };
        let input_closed = unsafe { close(fds[0] as U32) };
        if passed && output_closed == 0 && input_closed == 0 { return 0; }
        return 1;
    });
    let whole = pipe_memory::matches(body);
    if !whole { exact(body, expected, "pipe requires two I32 slots, one pollfd, matching byte operands and writer then reader cleanup")?; }
    let mut frame = pipe_storage()?;
    frame["kind"] = json!("pipe");
    frame["close_slots"] = json!([1,0]);
    frame["poll_count"] = json!(1);
    frame["timeouts"] = json!([10,1000]);
    frame["missing"] = json!(["pipe2","poll"]);
    frame["exclusive_pair_loan"] = json!(whole);
    Ok(frame)
}

fn c_string(value: &Expr) -> Result<(&syn::LitCStr, Vec<u8>)> {
    let Expr::Lit(ExprLit { lit: Lit::CStr(token), .. }) = value else {
        return Err(validation("expected a non-null C-string literal"));
    };
    Ok((token, c_literal_bytes(token).map_err(validation)?.into_bytes_with_nul()))
}

fn child(body: &Block) -> Result<Value> {
    let bad = || validation("child requires the ordered path and argv, final null slots and matching execve and wait4 operands");
    let [path, args, ..] = body.stmts.as_slice() else { return Err(bad()) };
    let (path, program) = c_string(initializer(path).ok_or_else(bad)?)?;
    let Some(Expr::Array(array)) = initializer(args) else { return Err(bad()) };
    if array.elems.len() != 4 { return Err(bad()) }
    let (arg0, shell) = c_string(&array.elems[0])?;
    let (arg1, option) = c_string(&array.elems[1])?;
    let (arg2, command) = c_string(&array.elems[2])?;
    if program != b"/bin/sh\0" || shell != b"sh\0" || option != b"-c\0" || command != b"exit 23\0" {
        return Err(bad());
    }
    let expected: Block = parse_quote!({
        let path = #path;
        let args = [#arg0, #arg1, #arg2, null];
        let environment = [null];
        let child = unsafe { fork() };
        if child < 0 { return 1; }
        if child == 0 {
            unsafe { execve(path, &args, &environment) };
            unsafe { exit(127) };
            builtin::trap();
        }
        let mut status = 0_i32;
        loop {
            let waited = unsafe { wait4(child as I32, &mut status, 0, null) };
            if waited == -EINTR { continue; }
            if waited != child || status & 0x7f != 0 { return 1; }
            return ((status >> 8) & 0xff) as ExitStatus;
        }
    });
    exact(body, expected, &bad().message)?;
    // For this Linux x86-64 profile the pointer slots are eight bytes.
    // Never form a pointer or infer a foreign lifetime from its width.
    let abi = llmlang_spg::structure_layout::TargetAbiProfile::for_native_target(native::LINUX_X86_64)
        .map_err(validation)?;
    let word = abi.word_layout().map_err(validation)?.size_bytes() as usize;
    if word != 8 { return Err(validation("unexpected Linux word layout")); }
    Ok(json!({
        "kind":"child", "path":program, "argv":[shell,option,command,null], "envp":[null],
        "pointer_table_bytes":[word * array.elems.len(),word], "wait_status_bytes":scalar("I32")?.size(),
        "missing":["fork","execve","exit","wait4"], "pointer_lifetime_checked":false,
    }))
}

fn socket(body: &Block) -> Result<Value> {
    // Preserve the original proposal as an unguarded diagnostic. The guarded
    // variant consumes the reported length immediately, before allocating
    // the client. Never forward the mutable out-parameter across another call.
    socket_variant(body, false).or_else(|_| socket_variant(body, true))
}

fn socket_variant(body: &Block, guarded: bool) -> Result<Value> {
    let bad = "socket requires paired address and length operands, exact buffers and guarded reverse cleanup";
    let Some(Stmt::Expr(Expr::Block(exchange), _)) = body.stmts.get(8) else { return Err(validation(bad)) };
    let Some(Expr::Lit(ExprLit { lit: Lit::ByteStr(message), .. })) =
        exchange.block.stmts.get(5).and_then(initializer) else { return Err(validation(bad)) };
    let payload = message.value();
    if !message.suffix().is_empty() || payload != b"LLMLang TCP echo\x00\xFF\n" {
        return Err(validation("unexpected binary echo payload"));
    }
    let length = syn::Index::from(payload.len());
    let (name_failure, connect_length) = if guarded {
        (quote::quote!(!= 0 || address_size != 16), quote::quote!(16))
    } else {
        (quote::quote!(< 0), quote::quote!(address_size))
    };
    let expected: Block = parse_quote!({
        let listener = unsafe { socket(AF_INET, SOCK_STREAM | SOCK_CLOEXEC, 0) };
        if listener < 0 { return 1; }
        let listener = listener as I32;
        let mut address = linux_net::sockaddr_in_loopback(0);
        let mut address_size = linux_net::sockaddr_in_size() as I32;
        let mut client = -1_i32;
        let mut server = -1_i32;
        let mut status = 1;
        'exchange: {
            if unsafe { bind(listener, &mut address as MutPtr<sockaddr>, address_size) } < 0
                || unsafe { listen(listener, 1) } < 0
                || unsafe { getsockname(listener, &mut address as MutPtr<sockaddr>, &mut address_size) } #name_failure {
                break 'exchange;
            }
            client = unsafe { socket(AF_INET, SOCK_STREAM | SOCK_CLOEXEC, 0) } as I32;
            if client < 0 || unsafe { connect(client, &mut address as MutPtr<sockaddr>, #connect_length) } < 0 {
                break 'exchange;
            }
            server = unsafe { accept(listener, null, null) } as I32;
            if server < 0 { break 'exchange; }
            let message = #message;
            let mut received = [0_u8; #length];
            let mut response = [0_u8; #length];
            for (source, destination, bytes) in [
                (client, server, &mut received),
                (server, client, &mut response),
            ] {
                let mut sent = 0;
                while sent < slice::len(message) {
                    let written = unsafe { write(source as U32, &message[sent..], slice::len(message) - sent) };
                    if written == -EINTR { continue; }
                    if written <= 0 { break 'exchange; }
                    sent += written as USize;
                }
                let mut count = 0;
                while count < slice::len(bytes) {
                    let remaining = slice::len(bytes) - count;
                    let read_count = unsafe { read(destination as U32, &mut bytes[count..], remaining) };
                    if read_count == -EINTR { continue; }
                    if read_count <= 0 { break 'exchange; }
                    count += read_count as USize;
                }
                if &*bytes != message { break 'exchange; }
            }
            let mut sent = 0;
            while sent < slice::len(response) {
                let written = unsafe { write(1, &response[sent..], slice::len(response) - sent) };
                if written == -EINTR { continue; }
                if written <= 0 { break 'exchange; }
                sent += written as USize;
            }
            status = 0;
        }
        if server >= 0 && unsafe { close(server as U32) } < 0 { status = 1; }
        if client >= 0 && unsafe { close(client as U32) } < 0 { status = 1; }
        if unsafe { close(listener as U32) } < 0 { status = 1; }
        return status;
    });
    exact(body, expected, bad)?;
    let mut frame = json!({
        "kind":"socket", "payload_bytes":payload.len(), "length_slot_bytes":scalar("I32")?.size(),
        "close_order":["server","client","listener"], "returned_length_checked":false,
        "missing":["socket","bind","listen","getsockname","connect","accept"],
    });
    if guarded {
        frame["connect_guard"] = json!({
            "required_status":0, "required_length":16, "connect_length":16,
            "failure_before_client":true, "failure_cleanup":["listener"], "failure_status":1,
        });
    }
    Ok(frame)
}

// Dispatch on a real bare call. Comments, strings and namespaced calls
// must leave unrelated scalar sources on their normal frontend path.
fn calls(body: &mut Block, role: &str) -> bool {
    use syn::visit_mut::{self, VisitMut};
    struct Find<'a>(&'a str, bool);
    impl VisitMut for Find<'_> {
        fn visit_expr_call_mut(&mut self, call: &mut syn::ExprCall) {
            if matches!(call.func.as_ref(), Expr::Path(p) if p.qself.is_none() && p.path.is_ident(self.0)) {
                self.1 = true;
            } else {
                visit_mut::visit_expr_call_mut(self, call);
            }
        }
    }
    let mut found = Find(role, false);
    found.visit_block_mut(body);
    found.1
}

pub(super) fn preflight(package: &Package, source: &str) -> Result<()> {
    let Ok(mut body) = syn::parse_str::<Block>(source) else { return Ok(()) };
    let Some(Stmt::Local(local)) = body.stmts.first() else { return Ok(()) };
    let syn::Pat::Ident(name) = &local.pat else { return Ok(()) };
    let role = match (name.ident.to_string().as_str(), initializer(&body.stmts[0])) {
        ("fds", Some(Expr::Repeat(_))) => "pipe2",
        ("path", Some(Expr::Lit(ExprLit {lit: Lit::CStr(_), ..}))) => "execve",
        ("listener", Some(Expr::Unsafe(_))) => "getsockname",
        _ => return Ok(()),
    };
    if !calls(&mut body, role) { return Ok(()) }
    let (mut frame, message) = match role {
        "pipe2" => (pipe(&body)?, "pipe frame still requires pipe2 and poll contracts and descriptor ownership"),
        "execve" => (child(&body)?, "child frame still requires pointer lifetimes and process contracts"),
        "getsockname" => {
            let mut frame = socket(&body)?;
            frame["version"] = json!(pinned_native_import(package, "linux_net")?.version);
            for role in [CONSTRUCTOR, SIZE] {
                frame["requirements"][role] = json!(pinned_package_requirement(package, "linux_net", role)?);
            }
            let message = if frame.get("connect_guard").is_some() {
                "guarded socket frame still requires address initialization, socket contracts and descriptor ownership"
            } else {
                "socket frame still requires address output bounds, socket contracts and descriptor ownership"
            };
            (frame, message)
        }
        _ => return Ok(()),
    };
    frame["source_hash"] = json!(hash(&("llmlang-linux-frame-source/v1",source))?);
    frame["application_admitted"] = json!(false);
    let mut diagnostic = json!({"linux_frame":frame});
    if role == "pipe2" && frame["exclusive_pair_loan"] == true {
        diagnostic["pipe_memory"] = pipe_memory::review(&frame)?;
        diagnostic["pipe_requirements"] = pipe_lowering::requirements(package)
            .unwrap_or_else(|e|json!({"status":"REJECTED","message":e.message}));
    }
    if matches!(role, "pipe2" | "getsockname") {
        let mut evidence = super::native_resource::affine::application_descriptor::conditional(
            role == "getsockname",
        )?;
        evidence["source_hash"] = frame["source_hash"].clone();
        diagnostic["descriptor_ownership"] = evidence;
    }
    Err(validation(message).with_verification(diagnostic))
}

fn layout(server: &Server, owner: &Program, frame: &Value) -> Result<Value> {
    let package = owner.package();
    let slot = pinned_native_import(&package, "linux_net")?;
    let mut pins = RequiredPins::default();
    pins.path.push(owner.name.clone());
    let (_, provider) = pins.select(server, owner, &slot)?.ok_or_else(|| pins.missing.expect("missing pin"))?;
    let target = native::LINUX_X86_64;
    let mut evidence = json!({});
    if frame["version"] != Server::unified_version_hash(provider)? {
        return Err(validation("changed network version"));
    }
    for role in [SIZE, CONSTRUCTOR] {
        let requirement = pinned_package_requirement(&package, "linux_net", role)?;
        let binding = publication::select_package_binding(provider, &requirement, role, target)?;
        let row = &provider.tables["functions"][binding.implementation_hash];
        if frame["requirements"][role] != json!(requirement)
            || binding.interface_hash != requirement.required_interface_hash
            || provider.tables["interfaces"][&binding.interface_hash]["public_contract_hash"] != requirement.required_contract_hash
            || row["provided_contract_hash"] != requirement.required_contract_hash
            || row["function_signature_hash"] != requirement.function_signature_hash
            || llmlang_spg::target_scope(row).map_err(validation)? != target
        { return Err(validation("changed exact network requirement")); }
        evidence[role] = json!(binding.implementation_hash);
        if role == SIZE {
            let size = CheckedSize::resolve(server, [provider], binding.implementation_hash, row, target)?;
            evidence["layout"] = size.premise();
        } else {
            let premise = &evidence["layout"];
            let pin = premise["declaration_hash"].as_str().ok_or_else(|| validation("missing address identity"))?;
            let declaration = package.tables["structures"].get(pin).ok_or_else(|| validation("missing address declaration"))?;
            if premise["geometry"]["size"] != 16 || row["named_text"]["record_constructor_type_hash"] != premise["type_hash"]
                || !record_call::retain(server, owner, pin, "linux_net.SockaddrIn", declaration)?
            { return Err(validation("constructor and size require the same retained SockaddrIn")); }
        }
    }
    if let Some(guard) = frame.get("connect_guard") {
        let size = &evidence["layout"]["geometry"]["size"];
        if guard["required_length"] != *size || guard["connect_length"] != *size {
            return Err(validation("connect guard must equal the selected SockaddrIn extent"));
        }
        evidence["connect_extent"] = json!({
            "status":"CHECKED_SOURCE_BOUND", "bytes":size, "source_hash":frame["source_hash"],
            "address_initialized_by_provider":false, "foreign_access_authorized":false,
        });
    }
    Ok(evidence)
}

pub(super) fn with_layout(server: &Server, owner: &Program, operations: &Value, mut error: ServerError) -> ServerError {
    if let Some(report) = error.verification.as_deref_mut().filter(|v| v.get("pipe_memory").is_some()) {
        match pipe_lowering::review(server, owner, report, operations) {
            Ok((lowering, root)) => {
                report["pipe_lowering"] = lowering;
                report["pipe_root"] = root;
            }
            Err(e) => report["pipe_lowering"] = json!({"status":"REJECTED","message":e.message}),
        }
    }
    if let Some(frame) = error.verification.as_deref_mut().and_then(|v|v.get_mut("linux_frame")) {
        if frame["kind"] == "socket" {
            let selected = layout(server, owner, frame)
                .unwrap_or_else(|e|json!({"status":"REJECTED","message":e.message}));
            frame["returned_length_checked"] = json!(selected.get("connect_extent").is_some());
            frame["selected_layout"] = selected;
        }
    }
    error
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(rows: &str) -> String {
        let data: Value = serde_json::from_str(rows).unwrap();
        data[0]["canonicalBody"].as_str().unwrap().replace("Usize", "USize")
    }

    #[test]
    fn unrelated_sources_do_not_select_the_frame_diagnostic() {
        let mut body: Block = parse_quote!({
            let mut fds = [-1_i32; 2];
            let text = "pipe2";
            other::pipe2(&mut fds[0]);
        });
        assert!(!calls(&mut body, "pipe2"));
        let mut nested: Block = parse_quote!({ if unsafe { pipe2(&mut fds[0], 0) } < 0 { return 1; } });
        assert!(calls(&mut nested, "pipe2"));
    }

    #[test]
    fn pipe_slots_and_cleanup_are_ordered() {
        let text = source(include_str!("../../examples/0006-syscall-pipe-poll/functions.json"));
        let check = |s: &str| pipe(&syn::parse_str(s).unwrap());
        assert_eq!(check(&text).unwrap()["pair_bytes"], 8);
        for (old, new) in [
            ("-1_i32; 2", "-1_i32; 1"), ("&mut fds[0]", "&mut fds[1]"),
            ("fd: fds[0]", "fd: fds[1]"), ("entry, 1, 1000", "entry, 2, 1000"),
            ("close(fds[1]", "close(fds[0]"),
        ] {
            assert!(check(&text.replacen(old, new, 1)).is_err(), "{new}");
        }
    }

    #[test]
    fn child_decodes_each_literal_and_requires_distinct_terminators() {
        let text = source(include_str!("../../examples/0007-syscall-child/functions.json"));
        let check = |s: &str| child(&syn::parse_str(s).unwrap());
        let frame = check(&text).unwrap();
        assert_eq!(frame["pointer_table_bytes"], json!([32,8]));
        assert_eq!(check(&text.replace("/bin/sh", r"\x2fbin/sh")).unwrap(), frame);
        for (old, new) in [
            ("23\", null", "23\""), ("[null]", "[path]"),
            ("&args, &environment", "&environment, &args"), ("&mut status", "&status"),
        ] {
            assert!(check(&text.replace(old,new)).is_err(), "{new}");
        }
    }

    #[test]
    fn connect_length_guard_precedes_client_and_keeps_cleanup() {
        let source = source(include_str!("../../examples/0008-syscall-tcp-echo/functions.json"));
        let guarded = source.replace("&mut address_size) } < 0", "&mut address_size) } != 0 || address_size != 16")
            .replace("connect(client, &mut address as MutPtr<sockaddr>, address_size)",
                     "connect(client, &mut address as MutPtr<sockaddr>, 16)");
        let check = |s: &str| socket(&syn::parse_str(s).unwrap());
        let frame = check(&guarded).unwrap();
        assert_eq!(frame["connect_guard"]["failure_cleanup"], json!(["listener"]));
        assert_eq!(frame["returned_length_checked"], false); // no selected layout yet
        for (old, new) in [
            ("!= 0 || address_size", "< 0 || address_size"),
            ("address_size != 16", "address_size > 16"),
            ("address_size != 16", "address_size != 17"),
            ("sockaddr>, 16)", "sockaddr>, address_size)"),
            ("sockaddr>, 16)", "sockaddr>, 17)"),
            ("break 'exchange;", "return 1;"),
            ("close(listener", "close(client"),
        ] {
            assert!(check(&guarded.replacen(old, new, 1)).is_err(), "{new}");
        }
    }

    #[test]
    fn address_pairs_and_cleanup_remain_conditional() {
        let text = source(include_str!("../../examples/0008-syscall-tcp-echo/functions.json"));
        let check = |s: &str| socket(&syn::parse_str(s).unwrap());
        let frame = check(&text).unwrap();
        assert_eq!(frame["payload_bytes"], 19);
        assert_eq!(frame["returned_length_checked"], false);
        for (old, new) in [
            ("&mut address_size", "&mut status"), ("sockaddr>, address_size", "sockaddr>, 17"),
            ("listener, null, null", "listener, null, &mut address_size"),
            ("[0_u8; 19]", "[0_u8; 18]"), ("close(server", "close(client"),
        ] {
            assert!(check(&text.replace(old,new)).is_err(), "{new}");
        }
    }
}
