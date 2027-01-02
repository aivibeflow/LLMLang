//! Structural diagnostics for Linux proposals with missing foreign providers.
//! No application row or call is emitted. Only the two qualified by-value
//! network operations can resolve here. Bare syscall names remain unbound.
use super::{
    changes::{pinned_native_import, pinned_package_requirement, qualified_call_reference, qualified_package_requirement},
    hash, layout_size::CheckedSize, native, publication, record_call,
    unified_resolution::RequiredPins, validation, Package, Program, Result, Server, ServerError,
};
use llmlang_spg::named_function_text::c_literal_bytes;
use serde_json::{json, Value};
use std::alloc::Layout;
use syn::{parse_quote, Block, Expr, ExprLit, Lit, Stmt};

#[path = "pipe_memory.rs"]
mod pipe_memory;
#[path = "pipe_lowering.rs"]
mod pipe_lowering;

fn exact(actual: &Block, expected: Block, message: &str) -> Result<()> {
    if llmlang_spg::canonical_ast::matched_names(actual, &expected, &[], &[]).is_none() {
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

/// Scalar C fields in declaration order. Padding is part of the layout,
/// but an output loan may only span contiguous declared fields.
struct ScalarFrame<const N: usize> {
    fields: [&'static str; N],
    offsets: [usize; N],
    layout: Layout,
}

impl<const N: usize> ScalarFrame<N> {
    fn derive(fields: [&'static str; N]) -> Result<Self> {
        let mut layout = Layout::new::<()>();
        let mut offsets = [0; N];
        for (slot, field) in fields.iter().enumerate() {
            (layout, offsets[slot]) = layout.extend(scalar(field)?).map_err(validation)?;
        }
        Ok(Self { fields, offsets, layout: layout.pad_to_align() })
    }

    fn writable(&self, slots: std::ops::Range<usize>) -> Result<([usize; 2], u8)> {
        let bad = || validation("invalid or unsupported byte loan");
        if slots.is_empty() || slots.end > N || self.layout.size() > u8::BITS as usize {
            return Err(bad());
        }
        let start = self.offsets[slots.start];
        let mut end = start;
        for slot in slots {
            if self.offsets[slot] != end {
                return Err(bad());
            }
            end = end.checked_add(scalar(self.fields[slot])?.size()).ok_or_else(bad)?;
        }
        if end > self.layout.size() {
            return Err(bad());
        }
        let mask = (start..end).fold(0u8, |bits, byte| bits | (1u8 << byte));
        Ok(([start, end], mask))
    }
}

struct PipeStorage {
    pair: ScalarFrame<2>,
    poll: ScalarFrame<3>,
}

impl PipeStorage {
    fn checked() -> Result<Self> {
        let pair = ScalarFrame::derive(["I32", "I32"])?;
        let poll = ScalarFrame::derive(["I32", "I16", "I16"])?;
        // ADR-052 grants these exact Linux ABI extents and no others.
        if (pair.offsets, pair.layout.size(), pair.layout.align()) != ([0, 4], 8, 4)
            || (poll.offsets, poll.layout.size(), poll.layout.align()) != ([0, 4, 6], 8, 4)
            || poll.writable(2..3)?.0 != [6, 8]
        {
            return Err(validation("unexpected C pair or poll geometry"));
        }
        Ok(Self { pair, poll })
    }

    fn evidence(&self, whole: bool) -> Value {
        json!({
            "kind":"pipe", "close_slots":[1,0], "poll_count":1, "timeouts":[10,1000],
            "missing":["pipe2","poll"], "exclusive_pair_loan":whole,
            "slot_offsets":self.pair.offsets, "pair_bytes":self.pair.layout.size(),
            "required_pollfd":{"fields":self.poll.fields,"offsets":self.poll.offsets,
                "size":self.poll.layout.size(),"align":self.poll.layout.align()},
        })
    }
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
    Ok(PipeStorage::checked()?.evidence(whole))
}

fn c_string(value: &Expr) -> Result<(&syn::LitCStr, Vec<u8>)> {
    let Expr::Lit(ExprLit { lit: Lit::CStr(token), .. }) = value else {
        return Err(validation("expected a non-null C-string literal"));
    };
    Ok((token, c_literal_bytes(token).map_err(validation)?.into_bytes_with_nul()))
}

// A table owns no storage. Retain the literal bytes for each non-null
// slot and require one final sentinel before computing ABI geometry.
fn pointer_table(statement: &Stmt) -> Result<(Vec<&syn::LitCStr>, Vec<Option<Vec<u8>>>)> {
    let bad = || validation("expected a null-terminated C-string array");
    let Some(Expr::Array(array)) = initializer(statement) else { return Err(bad()) };
    let mut items = array.elems.iter();
    let Some(Expr::Path(end)) = items.next_back() else { return Err(bad()) };
    if !end.attrs.is_empty() || end.qself.is_some() || !end.path.is_ident("null") {
        return Err(bad());
    }
    let mut literals = Vec::new();
    let mut slots = Vec::new();
    for item in items {
        let (literal, bytes) = c_string(item)?;
        literals.push(literal);
        slots.push(Some(bytes));
    }
    slots.push(None);
    Ok((literals, slots))
}

fn child(body: &Block) -> Result<Value> {
    let bad = || validation("child requires the ordered path and argv, final null slots and matching execve and wait4 operands");
    let [path, args, environment, ..] = body.stmts.as_slice() else { return Err(bad()) };
    let (path, program) = c_string(initializer(path).ok_or_else(bad)?)?;
    let (arguments, argv) = pointer_table(args)?;
    let (variables, envp) = pointer_table(environment)?;
    let executable = argv.first().and_then(Option::as_deref).ok_or_else(bad)?;
    // This diagnostic checks only the ABI. It never executes a command or
    // infers an exit status from a particular example's argument bytes.
    if !program.starts_with(b"/") || program.rsplit(|b| *b == b'/').next() != Some(executable)
        || executable.len() < 2
    {
        return Err(bad());
    }
    let abort: syn::Path = syn::parse_str(&llmlang_spg::primitive::operation_source("trap")
        .ok_or_else(bad)?).map_err(|_|bad())?;
    let expected: Block = parse_quote!({
        let path = #path;
        let args = [#(#arguments,)* null];
        let environment = [#(#variables,)* null];
        let child = unsafe { fork() };
        if child < 0 { return 1; }
        if child == 0 {
            unsafe { execve(path, &args, &environment) };
            unsafe { exit(127) };
            #abort();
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
    let argv_bytes = word.checked_mul(argv.len()).ok_or_else(bad)?;
    let envp_bytes = word.checked_mul(envp.len()).ok_or_else(bad)?;
    if word != 8 { return Err(validation("unexpected Linux word layout")); }
    Ok(json!({
        "kind":"child", "path":program, "argv":argv, "envp":envp,
        "pointer_table_bytes":[argv_bytes,envp_bytes], "wait_status_bytes":scalar("I32")?.size(),
        "missing":["fork","execve","exit","wait4"], "pointer_lifetime_checked":false,
    }))
}

/// Read a direct, qualified call without admitting methods, type arguments or computed callees.
fn provider_path(expr: &Expr) -> Option<&syn::Path> {
    let Expr::Call(call) = expr else { return None };
    let Expr::Path(path) = call.func.as_ref() else { return None };
    (call.attrs.is_empty() && path.qself.is_none() && path.attrs.is_empty()
        && path.path.leading_colon.is_none() && path.path.segments.len() >= 2
        && path.path.segments.iter().all(|part| {
            part.arguments.is_none() && !part.ident.to_string().starts_with("r#")
        }))
        .then_some(&path.path)
}

/// Extract only an immediate positive, I32-representable return-length guard.
/// The surrounding frame check below also requires the same literal at the call site.
fn guarded_extent<'a>(condition: &'a Expr, slot: &syn::Ident) -> Option<(&'a syn::LitInt, i32)> {
    let Expr::Binary(chain) = condition else { return None };
    let Expr::Binary(test) = chain.right.as_ref() else { return None };
    let Expr::Lit(ExprLit { lit: Lit::Int(token), .. }) = test.right.as_ref() else { return None };
    if !matches!(chain.op, syn::BinOp::Or(_)) || !matches!(test.op, syn::BinOp::Ne(_))
        || !matches!(test.left.as_ref(), Expr::Path(p) if p.qself.is_none() && p.path.is_ident(slot))
        || !token.suffix().is_empty()
    {
        return None;
    }
    let value = token.base10_parse::<i32>().ok()?;
    (value > 0).then_some((token, value))
}

fn socket(body: &Block) -> Result<Value> {
    let bad = "socket requires paired address and length operands, exact buffers and guarded reverse cleanup";
    let Some(Stmt::Expr(Expr::Block(exchange), _)) = body.stmts.get(8) else { return Err(validation(bad)) };
    let constructor = initializer(&body.stmts[3]).and_then(provider_path).ok_or_else(|| validation(bad))?;
    let Some(Expr::Cast(size)) = initializer(&body.stmts[4]) else { return Err(validation(bad)) };
    let size_query = provider_path(&size.expr).ok_or_else(|| validation(bad))?;
    let Some(Stmt::Expr(Expr::If(check), _)) = exchange.block.stmts.first() else { return Err(validation(bad)) };
    let Stmt::Local(length_slot) = &body.stmts[4] else { return Err(validation(bad)) };
    let syn::Pat::Ident(length) = &length_slot.pat else { return Err(validation(bad)) };
    let extent = guarded_extent(&check.cond, &length.ident);
    let Some(Expr::Lit(ExprLit { lit: Lit::ByteStr(message), .. })) =
        exchange.block.stmts.get(5).and_then(initializer) else { return Err(validation(bad)) };
    // This refusal describes storage geometry only. It cannot establish
    // transport progress, delivery, or a bound on externally returned data.
    if !message.suffix().is_empty() {
        return Err(validation("expected an unsuffixed byte string"));
    }
    let bytes = message.value().len();
    let length = syn::LitInt::new(&bytes.to_string(), message.span());
    // Keep the unguarded diagnostic, but never infer a bound from its mutable out-parameter.
    let (name_failure, connect_length) = if let Some((literal, _)) = extent {
        (quote::quote!(!= 0 || address_size != #literal), quote::quote!(#literal))
    } else {
        (quote::quote!(< 0), quote::quote!(address_size))
    };
    let expected: Block = parse_quote!({
        let listener = unsafe { socket(AF_INET, SOCK_STREAM | SOCK_CLOEXEC, 0) };
        if listener < 0 { return 1; }
        let listener = listener as I32;
        let mut address = #constructor(0);
        let mut address_size = #size_query() as I32;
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
        "kind":"socket", "payload_bytes":bytes, "length_slot_bytes":scalar("I32")?.size(),
        "close_order":["server","client","listener"], "returned_length_checked":false,
        "missing":["socket","bind","listen","getsockname","connect","accept"],
    });
    for (role, path) in [("constructor", constructor), ("size_query", size_query)] {
        frame[role] = json!(path.segments.iter().map(|part| part.ident.to_string()).collect::<Vec<_>>().join("."));
    }
    if let Some((_, bytes)) = extent {
        frame["connect_guard"] = json!({
            "required_status":0, "required_length":bytes, "connect_length":bytes,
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

fn source_hash(source: &str) -> Result<String> {
    hash(&("llmlang-linux-frame-source/v1", source))
}

pub(super) fn preflight(package: &Package, source: &str) -> Result<()> {
    let Ok(mut body) = syn::parse_str::<Block>(source) else { return Ok(()) };
    let Some(Stmt::Local(local)) = body.stmts.first() else { return Ok(()) };
    let syn::Pat::Ident(_) = &local.pat else { return Ok(()) };
    let role = match initializer(&body.stmts[0]) {
        Some(Expr::Repeat(_)) => "pipe2",
        Some(Expr::Lit(ExprLit {lit: Lit::CStr(_), ..})) => "execve",
        Some(Expr::Unsafe(_)) => "getsockname",
        _ => return Ok(()),
    };
    if !calls(&mut body, role) { return Ok(()) }
    let (mut frame, message) = match role {
        "pipe2" => (pipe(&body)?, "pipe frame still requires pipe2 and poll contracts and descriptor ownership"),
        "execve" => (child(&body)?, "child frame still requires pointer lifetimes and process contracts"),
        "getsockname" => {
            let mut frame = socket(&body)?;
            for role in ["constructor", "size_query"] {
                let path = frame[role].as_str().ok_or_else(|| validation("missing socket provider path"))?;
                let missing = || validation(format!("missing imported socket prototype {path}"));
                let (call, version) = qualified_package_requirement(package, path, missing)?.ok_or_else(missing)?;
                if role == "constructor" {
                    frame["package_slot"] = json!(call.package_slot);
                    frame["version"] = json!(version);
                } else if frame["package_slot"] != call.package_slot || frame["version"] != version
                    || frame["constructor"] == frame["size_query"]
                {
                    return Err(validation("address and size require distinct calls to one pinned provider"));
                }
                frame["requirements"][&call.qualified_interface] = json!(call);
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
    frame["source_hash"] = json!(source_hash(source)?);
    frame["application_admitted"] = json!(false);
    let mut diagnostic = json!({"linux_frame":frame});
    if role == "pipe2" && frame["exclusive_pair_loan"] == true {
        diagnostic["pipe_memory"] = pipe_memory::review(&frame, source)?;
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
    let library = frame["package_slot"].as_str().ok_or_else(|| validation("missing address provider"))?;
    let slot = pinned_native_import(&package, library)?;
    let mut pins = RequiredPins::default();
    pins.path.push(owner.name.clone());
    let (_, provider) = pins.select(server, owner, &slot)?.ok_or_else(|| pins.missing.expect("missing pin"))?;
    let target = native::LINUX_X86_64;
    let mut evidence = json!({});
    if frame["version"] != Server::unified_version_hash(provider)? {
        return Err(validation("changed network version"));
    }
    let remote = provider.package();
    for role in ["size_query", "constructor"] {
        let path = frame[role].as_str().ok_or_else(|| validation("missing address operation"))?;
        let requirement = qualified_call_reference(&package, &owner.name, path)?
            .ok_or_else(|| validation("missing imported address operation"))?;
        let interface = &requirement.qualified_interface;
        if requirement.package_slot != library || frame["requirements"][interface] != json!(requirement) {
            return Err(validation("changed address operation or package slot"));
        }
        let binding = publication::select_package_binding(provider, &requirement, interface, target)?;
        let row = &provider.tables["functions"][binding.implementation_hash];
        let signature = remote.function_signature(row).map_err(validation)?;
        if package.function_signature(&json!({"function_signature_hash": requirement.function_signature_hash}))
            .map_err(validation)? != signature
            || binding.interface_hash != requirement.required_interface_hash
            || provider.tables["interfaces"][&binding.interface_hash]["public_contract_hash"] != requirement.required_contract_hash
            || row["provided_contract_hash"] != requirement.required_contract_hash
            || row["function_signature_hash"] != requirement.function_signature_hash
            || llmlang_spg::target_scope(row).map_err(validation)? != target
        { return Err(validation("changed exact network requirement")); }
        evidence[interface] = json!(binding.implementation_hash);
        if role == "size_query" {
            if signature.typed != json!({"parameters": [], "result": "U64"}) {
                return Err(validation("address extent requires a synchronous () -> U64 query"));
            }
            let size = CheckedSize::resolve(server, [provider], binding.implementation_hash, row, target)?;
            if i32::try_from(size.layout.geometry().size).is_err() {
                return Err(validation("address extent does not fit its I32 length operand"));
            }
            evidence["layout"] = size.premise();
        } else {
            let premise = &evidence["layout"];
            let pin = premise["declaration_hash"].as_str().ok_or_else(|| validation("missing address identity"))?;
            let declaration = package.tables["structures"].get(pin).ok_or_else(|| validation("missing address declaration"))?;
            let name = declaration["canonical_declaration"]["name"].as_str()
                .ok_or_else(|| validation("missing address record name"))?;
            let parameter = signature.typed["parameters"][0]["name"].as_str()
                .ok_or_else(|| validation("missing address constructor parameter"))?;
            if signature.typed != json!({"parameters":[{"name":parameter, "type":"U16"}],
                    "result":{"struct_impl_hash":pin}})
                || row["named_text"]["record_constructor_type_hash"] != premise["type_hash"]
                || super::structural_result::checked_row(&remote, row)?.is_none()
                || !record_call::retain(server, owner, pin, name, declaration)?
            { return Err(validation("constructor and size require the same retained address record")); }
        }
    }
    if let Some(guard) = frame.get("connect_guard") {
        let size = &evidence["layout"]["geometry"]["size"];
        if guard["required_length"] != *size || guard["connect_length"] != *size {
            return Err(validation("connect guard must equal the selected address extent"));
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

    #[test]
    fn socket_storage_uses_decoded_bytes_for_both_arrays() -> Result<()> {
        let source = r#"{
            let listener = unsafe { socket(AF_INET, SOCK_STREAM | SOCK_CLOEXEC, 0) };
            if listener < 0 { return 1; }
            let listener = listener as I32;
            let mut address = wire::loopback(0);
            let mut address_size = wire::width() as I32;
            let mut client = -1_i32;
            let mut server = -1_i32;
            let mut status = 1;
            'exchange: {
                if unsafe { bind(listener, &mut address as MutPtr<sockaddr>, address_size) } < 0
                    || unsafe { listen(listener, 1) } < 0
                    || unsafe { getsockname(listener, &mut address as MutPtr<sockaddr>, &mut address_size) } != 0
                    || address_size != 16 { break 'exchange; }
                client = unsafe { socket(AF_INET, SOCK_STREAM | SOCK_CLOEXEC, 0) } as I32;
                if client < 0 || unsafe { connect(client, &mut address as MutPtr<sockaddr>, 16) } < 0 {
                    break 'exchange;
                }
                server = unsafe { accept(listener, null, null) } as I32;
                if server < 0 { break 'exchange; }
                let message = b"\x81\0\n";
                let mut received = [0_u8; 3];
                let mut response = [0_u8; 3];
                for (source, destination, bytes) in [
                    (client, server, &mut received), (server, client, &mut response),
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
        }"#;
        let check = |text: &str| socket(&syn::parse_str(text).unwrap());
        for (literal, bytes) in [(r"\x81\0\n", 3), ("other", 5), ("", 0)] {
            let changed = source.replace(r"\x81\0\n", literal)
                .replace("0_u8; 3", &format!("0_u8; {bytes}"));
            let frame = check(&changed)?;
            assert_eq!(frame["payload_bytes"], bytes);
            assert_eq!(frame["connect_guard"]["required_length"], 16);
        }
        let renamed = source.replace("listener", "acceptor")
            .replace("address_size", "length_word").replace("message", "payload")
            .replace("received", "inbound").replace("response", "outbound");
        assert_eq!(check(&renamed)?, check(source)?);
        for (old, new) in [
            ("length_word !=", "address_size !="),
            ("&mut inbound", "&mut outbound"),
            ("client, server, &mut", "server, client, &mut"),
        ] {
            assert!(check(&renamed.replace(old, new)).is_err());
        }
        for (old, new) in [
            ("received = [0_u8; 3]", "received = [0_u8; 2]"),
            ("response = [0_u8; 3]", "response = [0_u8; 4]"),
            (r"\x81\0\n", "longer"),
            ("&message[sent..]", "&message[..]"),
            ("close(server", "close(client"),
        ] {
            assert!(check(&source.replace(old, new)).is_err());
        }
        Ok(())
    }

    #[test]
    fn child_pointer_tables_preserve_order_and_terminal_slots() -> Result<()> {
        let trap: syn::Path = syn::parse_str(&llmlang_spg::primitive::operation_source("trap").unwrap()).unwrap();
        let frame = |args: Expr, vars: Expr| child(&parse_quote!({
            let executable = c"/opt/worker";
            let arguments = #args;
            let vars = #vars;
            let pid = unsafe { fork() };
            if pid < 0 { return 1; }
            if pid == 0 {
                unsafe { execve(executable, &arguments, &vars) };
                unsafe { exit(127) };
                #trap();
            }
            let mut code = 0_i32;
            loop {
                let result = unsafe { wait4(pid as I32, &mut code, 0, null) };
                if result == -EINTR { continue; }
                if result != pid || code & 0x7f != 0 { return 1; }
                return ((code >> 8) & 0xff) as ExitStatus;
            }
        }));
        let short = frame(parse_quote!([c"worker", null]), parse_quote!([null]))?;
        assert_eq!(short["pointer_table_bytes"], json!([16, 8]));
        let long = frame(parse_quote!([c"worker", c"A", c"B", c"C", null]),
                         parse_quote!([c"X=1", c"Y=4", null]))?;
        assert_eq!(long["pointer_table_bytes"], json!([40, 24]));
        assert_eq!(long["argv"][2], json!([66, 0]));
        assert_eq!(long["envp"][0], json!([88, 61, 49, 0]));
        assert_eq!(long["pointer_lifetime_checked"], false);
        for input in [parse_quote!([null]), parse_quote!([c"other", null]),
                      parse_quote!([c"worker"]), parse_quote!([c"worker", null, null]),
                      parse_quote!([c"worker", other, null])] {
            assert!(frame(input, parse_quote!([null])).is_err());
        }
        assert!(frame(parse_quote!([c"worker", null]), parse_quote!([c"X=1"])).is_err());
        Ok(())
    }

    #[test]
    fn address_providers_require_direct_qualified_paths() {
        let call: Expr = parse_quote!(wire::ipv4::local(0));
        assert_eq!(provider_path(&call).unwrap().segments.len(), 3);
        for call in ["local(0)", "wire.local(0)", "wire::local::<U32>(0)", "(wire::local)(0)", "wire::r#local(0)"] {
            assert!(provider_path(&syn::parse_str(call).unwrap()).is_none(), "{call}");
        }
    }

    #[test]
    fn length_guard_requires_a_positive_literal_in_the_operand_range() {
        let condition: Expr = parse_quote!(failed || address_size != 28);
        assert_eq!(guarded_extent(&condition, &parse_quote!(address_size)).unwrap().1, 28);
        for condition in [
            "failed && address_size != 28", "failed || address_size == 28",
            "failed || other_size != 28", "failed || address_size != expected",
            "failed || address_size != 0", "failed || address_size != 2147483648",
        ] {
            assert!(guarded_extent(&syn::parse_str(condition).unwrap(), &parse_quote!(address_size)).is_none(), "{condition}");
        }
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
}
