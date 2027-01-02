//! Conditional extent checks for the two existing Linux transfer fragments.
//! The initialized repeat occupies one frame descriptor, never N scalar terms.
//! No entry admission, inferred descriptor rights or termination claim.
use super::{
    changes::{pinned_native_import, pinned_package_requirement},
    dependent_syscall, hash, native, publication,
    unified_resolution::RequiredPins, validation,
    write_loop::suffix_bounds, Package, Program, Result, Server, ServerError,
};
use llmlang_spg::canonical_ast::{file_transfer::Mode, file_open_active::open_contract};
use quote::{quote, ToTokens};
use serde_json::{json, Value};
use syn::{parse_quote, Block, Expr, Stmt};

mod diagnostic;
mod access;
mod launch;

use crate::syscall_contracts::{descriptor_owner, descriptor_version, DescriptorUse};

fn descriptor_path() -> Result<syn::Path> {
    llmlang_spg::canonical_ast::ordinary_run_frame::slot_path(descriptor_owner()?).map_err(validation)
}

// Establish the same initialized storage fact for frame replay, guarded
// diagnostics and local loans. Never expand a source-sized array here.
fn zeroed_capacity(array: &syn::ExprRepeat) -> Result<usize> {
    let (byte, count) = llmlang_spg::canonical_ast::byte_expression_source::byte_repeat(array)
        .map_err(validation)?;
    if byte != 0 || count == 0 || count > i64::MAX as u64 {
        return Err(validation("expected a positive addressable zero-filled U8 array"));
    }
    usize::try_from(count).map_err(validation)
}

struct Transfer {
    capacity: usize,
    input: String,
    output: String,
    output_path: syn::Path,
}

// Capture only direct calls under the reviewed import. These are candidates
// until replay selects and checks the exact implementation for each direction.
fn transfer_call<'a>(statement: &'a Stmt, provider: &syn::Path) -> Result<&'a syn::Path> {
    let bad = || validation("expected a direct descriptor call in the transfer loop");
    let Stmt::Local(local) = statement else { return Err(bad()) };
    let Expr::Unsafe(region) = local.init.as_ref().ok_or_else(bad)?.expr.as_ref() else { return Err(bad()) };
    let [Stmt::Expr(Expr::Call(call), None)] = region.block.stmts.as_slice() else { return Err(bad()) };
    let Expr::Path(function) = call.func.as_ref() else { return Err(bad()) };
    let path = &function.path;
    if function.qself.is_some() || path.leading_colon.is_some()
        || path.segments.len() != provider.segments.len() + 1
        || path.segments.iter().any(|s| !s.arguments.is_empty())
        || path.segments.iter().zip(&provider.segments).any(|(a, b)| a.ident != b.ident)
    { return Err(bad()) }
    Ok(path)
}

// Check every statement from the fresh array through the last inner exit.
// A copy may never return directly, including on a zero-length write.
fn frame(actual: &[Stmt], descriptors: Option<(&str, &str)>) -> Result<Transfer> {
    let copy = descriptors.is_some();
    let bad = || validation("transfer requires a positive literal byte extent and a labeled retry loop");
    let [Stmt::Local(storage), _, Stmt::Local(result), ..] = actual else { return Err(bad()) };
    let Expr::Repeat(array) = storage.init.as_ref().ok_or_else(bad)?.expr.as_ref() else { return Err(bad()) };
    let size = zeroed_capacity(array)?;
    let Expr::Loop(retry) = result.init.as_ref().ok_or_else(bad)?.expr.as_ref() else { return Err(bad()) };
    let label = &retry.label.as_ref().ok_or_else(bad)?.name;
    if matches!(label.ident.to_string().as_str(), "_" | "static") { return Err(bad()) }
    let (input, output, result, eof, zero) = if copy {
        (quote!(input as U32), quote!(output as U32), quote!(result),
         quote!(break 0;), quote!(break #label 1;))
    } else {
        (quote!(0), quote!(1), quote!(error), quote!(return 0;), quote!(return 1;))
    };
    let provider = descriptor_path()?;
    let [first, .., Stmt::Expr(Expr::While(progress), _)] = retry.body.stmts.as_slice() else { return Err(bad()) };
    let receive = transfer_call(first, &provider)?;
    let send = transfer_call(progress.body.stmts.first().ok_or_else(bad)?, &provider)?;
    let input_role = native::call_spelling(receive).replace("::", ".");
    let output_role = native::call_spelling(send).replace("::", ".");
    if input_role == output_role {
        return Err(validation("transfer requires distinct input and output interfaces"));
    }
    let mut expected: Block = parse_quote!({
        let mut buffer = #array;
        let capacity = slice::len(buffer);
        let #result = #label: loop {
            let count = unsafe { #receive(#input, &mut buffer, capacity) };
            if count == -EINTR { continue; }
            if count < 0 { break count; }
            if count == 0 { #eof }
            let count = count as USize;
            let mut sent = 0;
            while sent < count {
                let written = unsafe { #send(#output, &buffer[sent..count], count - sent) };
                if written == -EINTR { continue; }
                if written < 0 { break #label written; }
                if written == 0 { #zero }
                sent += written as USize;
            }
        };
    });
    // Match cleanup in the same scope. Its status guard must consume the
    // result of this loop, even when a local shadows an earlier binding.
    let mut names = Vec::new();
    let mut slots = Vec::new();
    if let Some((source, destination)) = descriptors {
        names.extend([source, destination]);
        slots.extend(["input", "output"]);
        let [_, _, _, close, ..] = actual else { return Err(bad()) };
        let release = transfer_call(close, &provider)?;
        let interface = native::call_spelling(release).replace("::", ".");
        if DescriptorUse::RELEASE.reviewed_role(&interface).is_none() {
            return Err(validation("copy cleanup requires a reviewed descriptor release"));
        }
        let cleanup: Block = parse_quote!({
            let output_closed = unsafe { #release(output as U32) };
            let input_closed = unsafe { #release(input as U32) };
            if result != 0 { break 'transfer result; }
            if output_closed < 0 { break 'transfer output_closed; }
            input_closed
        });
        expected.stmts.extend(cleanup.stmts);
    }
    let block = Block { brace_token: Default::default(), stmts: actual.to_vec() };
    if llmlang_spg::canonical_ast::matched_names(&block, &expected, &names, &slots).is_none() {
        return Err(validation("transfer requires the initialized fixed buffer, exact read extent, suffix progress and retry exits"));
    }
    Ok(Transfer { capacity: size, input: input_role, output: output_role, output_path: send.clone() })
}

fn same(actual: &[Stmt], block: &Block) -> bool {
    actual.len() == block.stmts.len() && actual.iter().zip(&block.stmts).all(|(a,b)|
        a.to_token_stream().to_string() == b.to_token_stream().to_string())
}

fn stream_prefix(body: &Block) -> Result<Option<Transfer>> {
    let [Stmt::Local(first), _, Stmt::Local(third), ..] = body.stmts.as_slice() else { return Ok(None) };
    // Only the initialized byte array followed by a labeled transfer loop
    // enters this refusal path. Other repeat expressions remain independent.
    let Some(Expr::Repeat(array)) = first.init.as_ref().map(|init| init.expr.as_ref()) else { return Ok(None) };
    // Classify the element independently of the count so an invalid
    // extent still fails frame replay instead of skipping the check.
    use llmlang_spg::canonical_ast::{byte_expression_source, AuthoredExpression, ScalarType};
    let Expr::Lit(element) = &*array.expr else { return Ok(None) };
    let Ok(Some((AuthoredExpression::Integer { ty: ScalarType::U8, value }, _))) =
        byte_expression_source::literal(element) else { return Ok(None) };
    if value != "0" || !matches!(third.init.as_ref().map(|init| init.expr.as_ref()), Some(Expr::Loop(retry)) if retry.label.is_some())
    { return Ok(None) }
    frame(&body.stmts[..3], None).map(Some)
}

pub(super) fn echo(package: &Package, source: &str) -> Result<()> {
    let body: Block = syn::parse_str(source).map_err(validation)?;
    let Some(transfer) = stream_prefix(&body)? else { return Ok(()) };
    boundary(package, source, &transfer, false).map_err(|mut error| {
        if let Some(data) = error.verification.as_deref_mut() {
            if let Ok((capacity, role)) = diagnostic::tail(&body.stmts, &transfer) {
                let selected = diagnostic::requirement(package, &role).ok();
                data["diagnostic_site"] = json!({"capacity":capacity, "role":role, "selected":selected});
                data["transfer_locals"] = launch::collect(&body, &role, &transfer);
            }
        }
        error
    })
}

// copy_acquisition has already checked the two open operations and rollback.
fn copy_frame(statement: &Stmt) -> Result<Transfer> {
    let bad = || validation("copy requires both releases before transfer, output and input status priority");
    let Stmt::Local(local) = statement else { return Err(bad()) };
    let Expr::Block(block) = local.init.as_ref().ok_or_else(bad)?.expr.as_ref() else { return Err(bad()) };
    let statements = &block.block.stmts;
    let [Stmt::Local(input), _, Stmt::Local(output), _, transfer @ ..] =
        statements.as_slice() else { return Err(bad()) };
    let shell = quote!(let result = 'transfer: { #(#statements)* };);
    if statement.to_token_stream().to_string() != shell.to_string() {
        return Err(bad());
    }
    let name = |local: &syn::Local| {
        let syn::Pat::Ident(pat) = &local.pat else { return Err(bad()) };
        if pat.by_ref.is_some() || pat.mutability.is_some() || pat.subpat.is_some() || !pat.attrs.is_empty() {
            return Err(bad());
        }
        Ok(pat.ident.to_string())
    };
    frame(transfer, Some((&name(input)?, &name(output)?)))
}

pub(super) fn copy(package: &Package, source: &str, transfer: &Stmt) -> Result<()> {
    boundary(package, source, &copy_frame(transfer)?, true)
}

fn boundary(package: &Package, source: &str, transfer: &Transfer, copy: bool) -> Result<()> {
    crate::changes::check_intrinsic_path(package, native::SLICE_LEN)?;
    let owner = descriptor_owner()?;
    let slot = pinned_native_import(package, owner)?;
    let mut requirements = json!({});
    use llmlang_spg::ByteBufferAccess;
    for (role, access) in [
        (&transfer.input, ByteBufferAccess::Write),
        (&transfer.output, ByteBufferAccess::Read),
    ] {
        let reference = pinned_package_requirement(package, owner, role)?;
        package.retained_function_signature(&reference.function_signature_hash)
            .and_then(|signature| signature.check_descriptor_transfer(access))
            .map_err(validation)?;
        if reference.required_contract_hash != open_contract() { return Err(validation("expected exact transfer contract")); }
        requirements[role] = json!(reference);
    }
    let message = if copy {
        "copy transfer still requires pathname ownership, descriptor rights and application frame evidence"
    } else {
        "echo transfer still requires standard descriptor rights and application frame evidence"
    };
    Err(validation(message).with_verification(json!({"bounded_transfer":{
        "capacity":transfer.capacity, "source_hash":hash(&("llmlang-transfer-source/v1",source))?,
        "requirements":requirements, "syscalls_version":slot.version, "copy":copy, "application_admitted":false,
    }})))
}

pub(super) fn with_providers(server: &Server, owner: &Program, operations: &Value, mut error: ServerError) -> ServerError {
    if let Some(report) = error.verification.as_deref_mut().and_then(|v|v.get_mut("bounded_transfer")) {
        report["providers"] = replay(server, owner, operations, report).unwrap_or_else(|e|
            json!({"status":"REJECTED","message":e.message}));
    }
    if let Some(data) = error.verification.as_deref_mut().and_then(Value::as_object_mut) {
        if let Some(site) = data.remove("diagnostic_site") {
            let checked = diagnostic::replay(server, owner, &data["bounded_transfer"], site)
                .unwrap_or_else(|e| json!({"status":"REJECTED","message":e.message}));
            if let Some(locals) = data.remove("transfer_locals") {
                let launch = launch::replay(&data["bounded_transfer"], &checked, locals)
                    .unwrap_or_else(|e| json!({"status":"REJECTED","message":e.message}));
                if launch["status"] == "BLOCKED" {
                    let access = access::lower(server, owner, &launch, &data["bounded_transfer"])
                        .unwrap_or_else(|e| json!({"status":"REJECTED","message":e.message}));
                    data.insert("transfer_access".into(), access);
                }
                data.insert("transfer_launch".into(), launch);
            }
            data.insert("bounded_diagnostic".into(), checked);
        }
    }
    error
}

/// Re-derive the extent from the submitted source before combining it
/// with provider evidence. A capacity in a diagnostic is not authoritative.
fn source_transfer(operations: &Value, report: &Value) -> Result<Transfer> {
    let bad = || validation("missing or stale transfer extent");
    let copy = report["copy"].as_bool().ok_or_else(bad)?;
    for operation in operations.as_array().ok_or_else(bad)? {
        let Some(source) = operation["canonical_body"].as_str() else { continue };
        if operation["op"] != "put_function"
            || report["source_hash"] != hash(&("llmlang-transfer-source/v1", source))?
        { continue }
        let body: Block = syn::parse_str(source).map_err(validation)?;
        let transfer = if copy {
            copy_frame(body.stmts.get(3).ok_or_else(bad)?)?
        } else {
            stream_prefix(&body)?.ok_or_else(bad)?
        };
        if report["capacity"] != transfer.capacity { return Err(bad()) }
        return Ok(transfer);
    }
    Err(bad())
}

fn replay(server: &Server, owner: &Program, operations: &Value, report: &Value) -> Result<Value> {
    let transfer = source_transfer(operations, report)?;
    let capacity = transfer.capacity as u64;
    let package = owner.package();
    crate::changes::check_intrinsic_path(&package, native::SLICE_LEN)?;
    let provider_name = descriptor_owner()?;
    let slot = pinned_native_import(&package, provider_name)?;
    if slot.version.as_deref() != report["syscalls_version"].as_str() || slot.version.as_deref() != Some(descriptor_version()?) {
        return Err(validation("transfer needs the staged syscall version"));
    }
    let mut pins = RequiredPins::default();
    pins.path.push(owner.name.clone());
    let (_, provider) = pins.select(server, owner, &slot)?.ok_or_else(||pins.missing.expect("missing pin"))?;
    let target = native::LINUX_X86_64;
    let mut calls = json!({});
    for (role, mode) in [(transfer.input, Mode::Read), (transfer.output, Mode::Write)] {
        let required = pinned_package_requirement(&package, provider_name, &role)?;
        if report["requirements"][&role] != json!(required) {
            return Err(validation("transfer requires the unchanged staged syscall requirement"));
        }
        let operation = mode.descriptor_use().call_role(&required).map_err(validation)?;
        crate::syscall_contracts::check_descriptor(provider, &required, operation)?;
        let selected = publication::select_package_binding(provider, &required, &role, target)?;
        let implementation = selected.implementation_hash;
        let binding = selected.resolved_dependent_binding(target, &provider.publication_inputs()?)?;
        if binding.interface.interface_hash != required.required_interface_hash
            || binding.interface.required_contract_hash != open_contract()
            || required.required_contract_hash != open_contract()
            || provider.tables["functions"][implementation]["provided_contract_hash"] != open_contract()
        { return Err(validation("transfer requires exact selected contracts")); }
        let reviewed = dependent_syscall::replay_ordinary_transfer(server, provider, implementation, mode, &required)?;
        if reviewed.premise.result.ranges(Some(capacity)) != [(-4095,-1),(0,capacity as i64)]
        { return Err(validation("transfer requires exact prefix and count domains")); }
        let wrapper = reviewed.wrapper_hash;
        calls[role] = json!({"implementation":implementation, "binding":binding, "primitive":reviewed.primitive,
            "wrapper_hash":wrapper, "correspondence":reviewed.correspondence});
    }
    let mut evidence = json!({
        "status":"CHECKED_CONDITIONAL", "calls":calls,
        "variables":["sent","positive_read_count","written"],
        "positive_write_bounds":suffix_bounds(capacity as usize)?,
        "retry":"EINTR leaves offset unchanged", "termination":"not established",
        "read_errno_frame":"no successful prefix", "assumes":["live writable array","valid descriptor rights","EINTR = 4"],
    });
    evidence["query_hash"] = json!(hash(&("llmlang-bounded-transfer/v1",target,&owner.name,report,&evidence))?);
    Ok(evidence)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transfer_checks_the_pinned_loan_independently_of_parameter_names() -> Result<()> {
        use llmlang_spg::{ByteBufferAccess, CALLABLE_EFFECTS_LANGUAGE_VERSION};
        let mut package = Package::empty(llmlang_spg::Manifest {
            language_version: CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: Default::default(),
        });
        let stage = |package: &mut Package, text: &str| {
            let signature = llmlang_spg::parse_function_signature(&package.manifest, text)?;
            package.stage_function_signature(&signature.typed)
        };
        let mut pins = Vec::new();
        for declaration in [
            "(handle: U32, region: WriteBuffer<limit>, limit: USize) -> I64",
            "(channel: U32, target: WriteBuffer<size>, size: USize) -> I64",
        ] {
            let pin = stage(&mut package, declaration).map_err(validation)?;
            let signature = package.retained_function_signature(&pin).map_err(validation)?;
            signature.check_descriptor_transfer(ByteBufferAccess::Write).map_err(validation)?;
            assert!(signature.check_descriptor_transfer(ByteBufferAccess::Read).is_err());
            Mode::Read.descriptor_use().check_signature(&package, &pin).map_err(validation)?;
            assert!(Mode::Write.descriptor_use().check_signature(&package, &pin).is_err());
            pins.push(pin);
        }
        let output = stage(&mut package, "(port: U32, data: ReadBuffer<n>, n: USize) -> I64")
            .map_err(validation)?;
        Mode::Write.descriptor_use().check_signature(&package, &output).map_err(validation)?;
        assert!(Mode::Read.descriptor_use().check_signature(&package, &output).is_err());
        assert_ne!(pins[0], pins[1]);
        let other = package.tables["function_signatures"][&pins[1]].clone();
        package.tables.get_mut("function_signatures").unwrap()
            .get_mut(&pins[0]).unwrap()["function_signature_content"] = other["function_signature_content"].clone();
        assert!(package.retained_function_signature(&pins[0]).is_err());
        assert!(Mode::Read.descriptor_use().check_signature(&package, &pins[0]).is_err());
        for declaration in [
            "(slot: U64, area: WriteBuffer<n>, n: USize) -> I64",
            "(slot: U32, area: WriteBuffer<n>, n: U64) -> I64",
            "(slot: U32, n: USize, area: WriteBuffer<n>) -> I64",
            "(slot: U32, area: WriteBuffer<n>, n: USize) -> U64",
            "(slot: U32, area: WriteBuffer<n>, n: USize, more: USize) -> I64",
        ] {
            let signature = llmlang_spg::parse_function_signature(&package.manifest, declaration)
                .map_err(validation)?;
            assert!(signature.check_descriptor_transfer(ByteBufferAccess::Write).is_err());
        }
        Ok(())
    }

    #[test]
    fn copy_extent_preserves_the_cleanup_exit() -> Result<()> {
        let provider = descriptor_path()?;
        let fragment: Block = parse_quote!({
            let mut buffer = [0_u8; 513];
            let capacity = slice::len(buffer);
            let result = 'relay: loop {
                let count = unsafe { #provider::read(input as U32, &mut buffer, capacity) };
                if count == -EINTR { continue; }
                if count < 0 { break count; }
                if count == 0 { break 0; }
                let count = count as USize;
                let mut sent = 0;
                while sent < count {
                    let written = unsafe { #provider::write(output as U32, &buffer[sent..count], count - sent) };
                    if written == -EINTR { continue; }
                    if written < 0 { break 'relay written; }
                    if written == 0 { break 'relay 1; }
                    sent += written as USize;
                }
            };
            let sink_closed = unsafe { #provider::close(output as U32) };
            let src_closed = unsafe { #provider::close(input as U32) };
            if result != 0 { break 'transfer result; }
            if sink_closed < 0 { break 'transfer sink_closed; }
            src_closed
        });
        assert_eq!(frame(&fragment.stmts, Some(("input", "output")))?.capacity, 513);
        assert!(frame(&fragment.stmts, Some(("output", "input"))).is_err());
        let renamed = fragment.to_token_stream().to_string()
            .replace("input", "origin").replace("output", "destination").replace("result", "outcome");
        let valid: Block = syn::parse_str(&renamed).map_err(validation)?;
        assert_eq!(frame(&valid.stmts, Some(("origin", "destination")))?.capacity, 513);
        let captured: Block = syn::parse_str(&renamed.replace("sink_closed", "outcome")).map_err(validation)?;
        assert!(frame(&captured.stmts, Some(("origin", "destination"))).is_err());
        let original = fragment.to_token_stream().to_string();
        for wrong in [original.replacen(":: close", ":: read", 1), original.replace(":: close", ":: read")] {
            assert_ne!(wrong, original);
            let body: Block = syn::parse_str(&wrong).map_err(validation)?;
            assert!(frame(&body.stmts, Some(("input", "output"))).is_err());
        }
        let hex: Block = syn::parse_str(&original.replace("0_u8", "0x00u8")).map_err(validation)?;
        assert_eq!(frame(&hex.stmts, Some(("input", "output")))?.capacity, 513);
        for fill in ["1u8", "0u32", "make_byte()", "#[cfg(test)] 0u8"] {
            let body: Block = syn::parse_str(&original.replace("0_u8", fill)).map_err(validation)?;
            assert!(frame(&body.stmts, Some(("input", "output"))).is_err());
        }
        for exit in ["return 1", "break 'transfer 1"] {
            let changed = original.replace("break 'relay 1", exit);
            assert_ne!(changed, original);
            let body: Block = syn::parse_str(&changed).map_err(validation)?;
            assert!(frame(&body.stmts, Some(("input", "output"))).is_err());
        }
        Ok(())
    }

    #[test]
    fn transfer_extent_and_retry_target_follow_the_source() -> Result<()> {
        let provider = descriptor_path()?;
        let body: Block = parse_quote!({
            let mut buffer = [0_u8; 3073];
            let capacity = slice::len(buffer);
            let error = 'pump: loop {
                let count = unsafe { #provider::read(0, &mut buffer, capacity) };
                if count == -EINTR { continue; }
                if count < 0 { break count; }
                if count == 0 { return 0; }
                let count = count as USize;
                let mut sent = 0;
                while sent < count {
                    let written = unsafe { #provider::write(1, &buffer[sent..count], count - sent) };
                    if written == -EINTR { continue; }
                    if written < 0 { break 'pump written; }
                    if written == 0 { return 1; }
                    sent += written as USize;
                }
            };
        });
        let text = body.to_token_stream().to_string();
        let operations = |source: &str| json!([{"op":"put_function", "canonical_body":source}]);
        let report = |source: &str, n: u64| json!({
            "source_hash":hash(&("llmlang-transfer-source/v1", source)).unwrap(), "copy":false, "capacity":n,
        });
        let renamed = text.replace("buffer", "area").replace("capacity", "limit")
            .replace("count", "amount").replace("sent", "offset").replace("written", "step");
        assert_eq!(stream_prefix(&syn::parse_str(&renamed).map_err(validation)?)?.map(|t| t.capacity), Some(3073));
        let captured = renamed.replace("offset", "amount");
        assert!(stream_prefix(&syn::parse_str(&captured).map_err(validation)?).is_err());
        let alternate = text.replace(":: read", ":: receive").replace(":: write", ":: transmit");
        let sites = source_transfer(&operations(&alternate), &report(&alternate, 3073))?;
        assert_eq!(sites.input, format!("{}.receive", descriptor_owner()?));
        assert_eq!(sites.output, format!("{}.transmit", descriptor_owner()?));
        for invalid in ["receive", "transmit::<u8>", "other::transmit"] {
            let bad = alternate.replace("transmit", invalid);
            assert!(source_transfer(&operations(&bad), &report(&bad, 3073)).is_err());
        }
        let checked = report(&text, 3073);
        assert_eq!(source_transfer(&operations(&text), &checked)?.capacity, 3073);
        for fill in ["0u8", "0x00u8", r"b'\0'"] {
            let changed = text.replace("0_u8", fill);
            assert_ne!(changed, text);
            let candidate = operations(&changed);
            assert_eq!(source_transfer(&candidate, &report(&changed, 3073))?.capacity, 3073);
            assert!(source_transfer(&candidate, &checked).is_err());
            let malformed = changed.replace("3073", "next()");
            assert!(stream_prefix(&syn::parse_str(&malformed).map_err(validation)?).is_err());
        }
        let other = text.replace("3073", "97").replace("pump", "again");
        assert_eq!(source_transfer(&operations(&other), &report(&other, 97))?.capacity, 97);
        assert!(source_transfer(&operations(&other), &checked).is_err());
        assert!(source_transfer(&operations(&other), &report(&other, 3073)).is_err());
        for (from, to) in [("3073", "0"), ("3073", "3073_u32"), ("3073", "9223372036854775808"),
            ("pump", "other"), ("& mut buffer", "& buffer"), ("count - sent", "count")] {
            let changed = text.replacen(from, to, 1);
            assert_ne!(changed, text);
            assert!(stream_prefix(&syn::parse_str(&changed).map_err(validation)?).is_err());
        }
        Ok(())
    }

    #[test]
    fn progress_requires_remaining_length_and_positive_result() {
        // Concrete counterexamples to dropping either guard. One byte
        // remains, so using the full count would admit an overrun on a two-byte write.
        for capacity in [8192usize, 16384] {
            let bounds = suffix_bounds(capacity).unwrap();
            let count = capacity as i64;
            let failures = |written: i64| {
                let values = [count - 1, count, written];
                bounds.as_array().unwrap().iter().enumerate().filter_map(|(i, fact)| {
                    let sum = fact["coefficients"].as_array().unwrap().iter().zip(values)
                        .map(|(c,x)| c.as_i64().unwrap() * x).sum::<i64>();
                    (sum > fact["upper"].as_i64().unwrap()).then_some(i)
                }).collect::<Vec<_>>()
            };
            assert!(failures(1).is_empty());
            assert_eq!(failures(0), [3]);
            assert_eq!(failures(2), [4]);
        }
    }
}
