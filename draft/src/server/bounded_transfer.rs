//! Conditional extent checks for the two existing Linux transfer fragments.
//! The initialized repeat occupies one frame descriptor, never N scalar terms.
//! No entry admission, inferred descriptor rights or termination claim.
use super::{
    changes::{pinned_native_import, pinned_package_requirement},
    dependent_buffer_source::ForwardedFrame, dependent_syscall, hash, native, publication,
    read_prefix::native_transfer::check_wrapper, unified_resolution::RequiredPins, validation,
    write_loop::suffix_bounds, Package, Program, Result, Server, ServerError,
};
use llmlang_spg::canonical_ast::{file_transfer::Mode, file_open_active::EMPTY};
use quote::{quote, ToTokens};
use serde_json::{json, Value};
use syn::{parse_quote, Block, Expr, Stmt};

const READ: &str = "syscalls.read";
const WRITE: &str = "syscalls.write";

// Check every statement from the fresh array through the last inner exit.
// A copy may never return directly, including on a zero-length write.
fn frame(actual: &[Stmt], copy: bool) -> Result<usize> {
    let (size, input, output, label, result, eof, zero) = if copy {
        (16384, quote!(input as U32), quote!(output as U32), quote!('copy),
         quote!(result), quote!(break 0;), quote!(break 'copy 1;))
    } else {
        (8192, quote!(0), quote!(1), quote!('echo), quote!(error),
         quote!(return 0;), quote!(return 1;))
    };
    let length = syn::Index::from(size);
    let expected: Block = parse_quote!({
        let mut buffer = [0_u8; #length];
        let capacity = slice::len(buffer);
        let #result = #label: loop {
            let count = unsafe { syscalls::read(#input, &mut buffer, capacity) };
            if count == -EINTR { continue; }
            if count < 0 { break count; }
            if count == 0 { #eof }
            let count = count as USize;
            let mut sent = 0;
            while sent < count {
                let written = unsafe { syscalls::write(#output, &buffer[sent..count], count - sent) };
                if written == -EINTR { continue; }
                if written < 0 { break #label written; }
                if written == 0 { #zero }
                sent += written as USize;
            }
        };
    });
    if !same(actual, &expected) {
        return Err(validation("transfer requires the initialized fixed buffer, exact read extent, suffix progress and retry exits"));
    }
    Ok(size)
}

fn same(actual: &[Stmt], block: &Block) -> bool {
    actual.len() == block.stmts.len() && actual.iter().zip(&block.stmts).all(|(a,b)|
        a.to_token_stream().to_string() == b.to_token_stream().to_string())
}

pub(super) fn echo(package: &Package, source: &str) -> Result<()> {
    let body: Block = syn::parse_str(source).map_err(validation)?;
    let [Stmt::Local(first), _, Stmt::Local(third), ..] = body.stmts.as_slice() else { return Ok(()) };
    // Leave unrelated scalar repeat diagnostics alone.
    if first.to_token_stream().to_string() != quote!(let mut buffer = [0_u8; 8192];).to_string()
        || !third.to_token_stream().to_string().contains("'echo")
    { return Ok(()) }
    let capacity = frame(&body.stmts[..3], false)?;
    boundary(package, source, capacity, false)
}

// copy_acquisition has already checked the two open operations and rollback.
fn copy_frame(statement: &Stmt) -> Result<usize> {
    let bad = || validation("copy requires both releases before transfer, output and input status priority");
    let Stmt::Local(local) = statement else { return Err(bad()) };
    let Expr::Block(block) = local.init.as_ref().ok_or_else(bad)?.expr.as_ref() else { return Err(bad()) };
    let statements = &block.block.stmts;
    let [Stmt::Local(input), _, Stmt::Local(output), _, middle @ .., _, _, _, _, _] =
        statements.as_slice() else { return Err(bad()) };
    let shell = quote!(let result = 'transfer: { #(#statements)* };);
    let cleanup: Block = parse_quote!({
        let output_closed = unsafe { syscalls::close(output as U32) };
        let input_closed = unsafe { syscalls::close(input as U32) };
        if result != 0 { break 'transfer result; }
        if output_closed < 0 { break 'transfer output_closed; }
        input_closed
    });
    if statement.to_token_stream().to_string() != shell.to_string()
        || input.pat.to_token_stream().to_string() != "input"
        || output.pat.to_token_stream().to_string() != "output"
        || !same(&statements[statements.len() - 5..], &cleanup)
    { return Err(bad()) }
    frame(middle, true)
}

pub(super) fn copy(package: &Package, source: &str, transfer: &Stmt) -> Result<()> {
    boundary(package, source, copy_frame(transfer)?, true)
}

fn boundary(package: &Package, source: &str, capacity: usize, copy: bool) -> Result<()> {
    let slot = pinned_native_import(package, "syscalls")?;
    let mut requirements = json!({});
    for (role, signature) in [
        (READ, "(fd: U32, buf: WriteBuffer<count>, count: USize) -> I64"),
        (WRITE, "(fd: U32, buf: ReadBuffer<count>, count: USize) -> I64"),
    ] {
        let reference = pinned_package_requirement(package, "syscalls", role)?;
        llmlang_spg::resolve_function_signature(&package.manifest, &reference.function_signature_hash, signature)
            .map_err(validation)?;
        if reference.required_contract_hash != EMPTY { return Err(validation("expected exact transfer contract")); }
        requirements[role] = json!(reference);
    }
    let message = if copy {
        "copy transfer still requires pathname ownership, descriptor rights and application frame evidence"
    } else {
        "echo transfer still requires standard descriptor rights and application frame evidence"
    };
    Err(validation(message).with_verification(json!({"bounded_transfer":{
        "capacity":capacity, "source_hash":hash(&("llmlang-transfer-source/v1",source))?,
        "requirements":requirements, "syscalls_version":slot.version, "copy":copy, "application_admitted":false,
    }})))
}

pub(super) fn with_providers(server: &Server, owner: &Program, mut error: ServerError) -> ServerError {
    if let Some(report) = error.verification.as_deref_mut().and_then(|v|v.get_mut("bounded_transfer")) {
        report["providers"] = replay(server, owner, report).unwrap_or_else(|e|
            json!({"status":"REJECTED","message":e.message}));
    }
    error
}

fn replay(server: &Server, owner: &Program, report: &Value) -> Result<Value> {
    let package = owner.package();
    let slot = pinned_native_import(&package, "syscalls")?;
    if slot.version.as_deref() != report["syscalls_version"].as_str() {
        return Err(validation("transfer needs the staged syscall version"));
    }
    let mut pins = RequiredPins::default();
    pins.path.push(owner.name.clone());
    let (_, provider) = pins.select(server, owner, &slot)?.ok_or_else(||pins.missing.expect("missing pin"))?;
    let capacity = match (report["copy"].as_bool(), report["capacity"].as_u64()) {
        (Some(true), Some(16384)) => 16384,
        (Some(false), Some(8192)) => 8192,
        _ => return Err(validation("unexpected transfer capacity")),
    };
    let target = native::LINUX_X86_64;
    let mut calls = json!({});
    for (role, mode) in [(READ, Mode::Read), (WRITE, Mode::Write)] {
        let required = pinned_package_requirement(&package, "syscalls", role)?;
        if report["requirements"][role] != json!(required) {
            return Err(validation("transfer requires the unchanged staged syscall requirement"));
        }
        let selected = publication::select_package_binding(provider, &required, role, target)?;
        let implementation = selected.implementation_hash;
        let binding = selected.resolved_dependent_binding(target, &provider.publication_inputs()?)?;
        if binding.interface.interface_hash != required.required_interface_hash
            || binding.interface.required_contract_hash != EMPTY
            || required.required_contract_hash != EMPTY
            || provider.tables["functions"][implementation]["provided_contract_hash"] != EMPTY
        { return Err(validation("transfer requires exact selected contracts")); }
        let reviewed = dependent_syscall::replay_ordinary_transfer(server, provider, implementation)?;
        let p = &reviewed.premise;
        let read = mode == Mode::Read;
        let frame = read.then_some(ForwardedFrame::PreserveReadSuffix{buffer_parameter:1,count_parameter:2});
        if p.requires_writable_buffer != read || (p.buffer_parameter,p.count_parameter) != (1,2)
            || p.successful_read_frame != frame
            || p.result.ranges(Some(capacity)) != [(-4095,-1),(0,capacity as i64)]
        { return Err(validation("transfer requires exact prefix and count domains")); }
        let wrapper = check_wrapper(mode, &reviewed.wrapper, &reviewed.primitive.callee_impl_hash)?;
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
    fn compact_frames_require_the_actual_bounds_and_cleanup() {
        for (rows, capacity) in [
            (include_str!("../../examples/0004-syscall-echo/functions.json"), 8192),
            (include_str!("../../examples/0005-syscall-copy/functions.json"), 16384),
        ] {
            let rows: Value = serde_json::from_str(rows).unwrap();
            let body = rows[0]["canonicalBody"].as_str().unwrap().replace("Usize", "USize");
            let check = |source: &str| {
                let b = syn::parse_str::<Block>(source).unwrap();
                if capacity == 8192 { frame(&b.stmts[..3], false) } else { copy_frame(&b.stmts[3]) }
            };
            assert_eq!(check(&body).unwrap(), capacity);
            for (old, new) in [
                ("0_u8;", "1_u8;"), ("count - sent", "capacity"),
                ("count < 0", "count < -1"), ("sent..count", "sent..capacity"),
                ("written == 0", "written < 0"), ("sent +=", "sent -="),
            ] {
                assert!(check(&body.replacen(old,new,1)).is_err(), "{new}");
            }
            if capacity == 16384 {
                for (old, new) in [
                    ("break 'copy written", "return written"),
                    ("break 0;", "break 'transfer 0;"),
                    ("let output_closed", "if result != 0 { return 1; } let output_closed"),
                    ("if output_closed < 0", "if input_closed < 0"),
                ] {
                    assert!(check(&body.replacen(old,new,1)).is_err(), "{new}");
                }
            }
        }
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
