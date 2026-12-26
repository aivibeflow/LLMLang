//! Authoring checks for the compiler's framed input and output path.
use super::{
    changes, hash, invalid, launch_arguments, native,
    native_resource::{affine::frame_io, stdio_shape},
    obligations::ResolvedCall, publication, read_prefix, unified_resolution::RequiredPins,
    validation, write_all, Package, Program, Result, Server, ServerError,
};
use llmlang_spg::canonical_ast::{
    file_acquisition::FileAcquisition,
    file_transfer::{FileTransfer, Mode},
    PackageCall,
};
use llmlang_spg::structure::{receiver_type, ReceiverMode};
use llmlang_spg::unified_imports::{self, ImportType};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block, Expr, Ident, Pat, Stmt};

mod dispatch_calls;
mod receive_proof;
mod renderer_safety_comparison;
mod renderer_source;
pub(super) use renderer_source::author_reserved;
mod renderer_successful_length;
mod renderer_typed_native;
pub(super) mod reserved_output;
pub(super) mod ordinary_output;
pub(super) mod project_helper;
pub(super) mod output_spans;
pub(super) mod ordinary_launcher;
mod window_proof;
pub(super) mod launcher_receive;
#[cfg(test)]
mod renderer_identity;
#[cfg(test)]
mod renderer_counted_comparison;

const RECEIVE_CAPACITY: u64 = 1285;

fn path_is(expression: &Expr, name: &str) -> bool {
    matches!(expression, Expr::Path(path) if path.qself.is_none()
        && path.path.leading_colon.is_none() && native::call_spelling(&path.path) == name)
}

fn initializer(statement: &Stmt) -> Option<(&Pat, &Expr)> {
    let Stmt::Local(local) = statement else {
        return None;
    };
    let init = local.init.as_ref()?;
    init.diverge.is_none().then_some((&local.pat, &init.expr))
}

fn binding(pattern: &Pat) -> Option<&Ident> {
    match pattern {
        Pat::Ident(binding) if binding.by_ref.is_none() && binding.subpat.is_none() => {
            Some(&binding.ident)
        }
        Pat::Type(annotation) => binding(&annotation.pat),
        _ => None,
    }
}

fn same_statement(actual: &Stmt, expected: Stmt) -> bool {
    actual.to_token_stream().to_string() == expected.to_token_stream().to_string()
}

fn is_stdin_acquisition(statement: &Stmt) -> bool {
    matches!(initializer(statement), Some((_, Expr::Match(matched)))
        if matches!(matched.expr.as_ref(), Expr::Call(call) if path_is(&call.func, "stdlib::io::stdin")))
}

fn local_name(statement: &Stmt) -> Result<&Ident> {
    initializer(statement)
        .and_then(|(pattern, _)| binding(pattern))
        .ok_or_else(|| validation("frame receive requires a named local"))
}

fn acquisition_binding(statement: &Stmt) -> Result<&Ident> {
    let Some((_, Expr::Match(matched))) = initializer(statement) else {
        return Err(validation("frame acquisition requires an owned outcome"));
    };
    let Some(Pat::TupleStruct(success)) = matched.arms.first().map(|arm| &arm.pat) else {
        return Err(validation(
            "frame acquisition requires its successful owner binding",
        ));
    };
    success
        .elems
        .first()
        .and_then(binding)
        .ok_or_else(|| validation("frame acquisition requires a named successful owner"))
}

fn check_frame_windows(package: &Package, statements: &[Stmt]) -> Result<Value> {
    let [_, _, _, used, _, view, fallback, output, _, _, _] = statements else {
        return Err(validation("incomplete frame window dispatch"));
    };
    let used = local_name(used)?;
    let bytes = local_name(view)?;
    let fallback_name = local_name(fallback)?;
    let Some((_, Expr::If(dispatch))) = initializer(output) else {
        return Err(validation(
            "frame dispatch requires a value from either input format",
        ));
    };
    if !matches!(output, Stmt::Local(local) if local.attrs.is_empty()) || !dispatch.attrs.is_empty() {
        return Err(validation("frame window dispatch requires an unannotated output initializer"));
    }
    let [short, split, bounds, helper, caller, tags, arity, paired @ ..] =
        dispatch.then_branch.stmts.as_slice()
    else {
        return Err(validation("incomplete two-record frame branch"));
    };
    let end = local_name(split)?;
    let helper_name = local_name(helper)?;
    let caller_name = local_name(caller)?;
    let arity_name = local_name(arity)?;
    let condition: Expr = parse_quote!(
        #used >= 3 && #bytes[0] == b'L' && #bytes[1] == b'S' && #bytes[2] == b'C'
    );
    let Some((_, single)) = &dispatch.else_branch else {
        return Err(validation("frame dispatch requires both input formats"));
    };
    if dispatch.cond.to_token_stream().to_string() != condition.to_token_stream().to_string()
        || !same_statement(fallback, parse_quote!(let #fallback_name = 255_u8;))
        || !same_statement(short, parse_quote!(if #used < 5 { return 1; }))
        || !same_statement(
            split,
            parse_quote! {
                let #end = 5 + (#bytes[3] as USize) * 256 + (#bytes[4] as USize);
            },
        )
        || !same_statement(
            bounds,
            parse_quote! {
                if #end < 14 || #end > #used || #used - #end < 9 { return 1; }
            },
        )
        || !same_statement(helper, parse_quote!(let #helper_name = &#bytes[5..#end];))
        || !same_statement(caller, parse_quote!(let #caller_name = &#bytes[#end..];))
        || !same_statement(
            tags,
            parse_quote! {
                if #helper_name[2] != b'W' || #caller_name[2] != b'W' { return 1; }
            },
        )
        || !same_statement(arity, parse_quote!(let #arity_name = #helper_name[3];))
        || [
            used,
            bytes,
            fallback_name,
            end,
            helper_name,
            caller_name,
            arity_name,
        ]
        .into_iter()
        .collect::<std::collections::BTreeSet<_>>()
        .len()
            != 7
    {
        return Err(validation(
            "frame dispatch must preserve the ordered header and both bounded record windows",
        ));
    }
    let mut requirements = dispatch_calls::check(
        package,
        paired,
        single,
        [caller_name, helper_name, bytes, arity_name, fallback_name],
    )?;
    let source: Vec<_> = statements.iter().map(|stmt| stmt.to_token_stream().to_string()).collect();
    requirements["window_source_hash"] = json!(hash(&("llmlang-frame-window-source/v1", source))?);
    Ok(requirements)
}

fn check_send(statements: &[Stmt]) -> Result<()> {
    let [.., result, nonempty, stdout, write] = statements else {
        return Err(validation("incomplete frame output body"));
    };
    let stdout_name = local_name(stdout)?;
    let file = acquisition_binding(stdout)?;
    let Some((pattern, _)) = initializer(result) else {
        return Err(validation("frame write requires the selected owned output"));
    };
    let output =
        binding(pattern).ok_or_else(|| validation("frame write requires a named output"))?;
    if output == stdout_name
        || !same_statement(
            nonempty,
            parse_quote! {
                if slice::len(&#output[..]) == 0 { return 1; }
            },
        )
        || !same_statement(
            stdout,
            parse_quote! {
                let mut #stdout_name = match stdlib::io::stdout() { Ok(#file) => #file, Err(_) => return 2, };
            },
        )
        || !same_statement(
            write,
            parse_quote! {
                match stdlib::io::write_all(&mut #stdout_name, &#output[..]) { Ok(()) => 0, Err(_) => 2, }
            },
        )
    {
        return Err(validation(
            "frame write must preserve its exclusive file and both exit outcomes",
        ));
    }
    Ok(())
}

/// Capture the initialized File sinks after all three closed source checks.
fn ownership_source(statements: &[Stmt], dispatch: &Value, provided: &str) -> Result<frame_io::ActiveSource> {
    let [input, buffer, limit, used, _, view, fallback, output, _, stdout, _] = statements else {
        return Err(validation("incomplete frame ownership shape"));
    };
    let names = [input, buffer, limit, used, view, fallback, output, stdout]
        .map(local_name).into_iter().collect::<Result<Vec<_>>>()?;
    let distinct: std::collections::BTreeSet<_> = names.iter()
        .map(|name| name.to_string().trim_start_matches("r#").to_owned()).collect();
    if distinct.len() != names.len() {
        return Err(validation("frame ownership requires distinct lexical input and output owners and locals"));
    }
    Ok(frame_io::ActiveSource {
        source_hash: dispatch["window_source_hash"].as_str().ok_or_else(|| validation("missing checked frame source hash"))?.into(),
        provided_contract: provided.into(),
        input_owner: names[0].to_string(),
        output_owner: names[7].to_string(),
        reserved: !dispatch["reserved_storage"].is_null(),
    })
}

fn receive_loop(statements: &[Stmt]) -> Result<[String; 2]> {
    receive_loop_with_limit(statements, RECEIVE_CAPACITY, |limit, capacity| {
        parse_quote!(let #limit: USize = #capacity;)
    })
}

fn receive_loop_with_limit(
    statements: &[Stmt],
    capacity: u64,
    expected_limit: impl FnOnce(&Ident, &syn::LitInt) -> Stmt,
) -> Result<[String; 2]> {
    let [stdin, buffer, limit, used, read, view, ..] = statements else {
        return Err(validation("incomplete frame receive body"));
    };
    let owner = local_name(stdin)?;
    let file = acquisition_binding(stdin)?;
    let buffer_name = local_name(buffer)?;
    let limit_name = local_name(limit)?;
    let used_name = local_name(used)?;
    let view_name = local_name(view)?;
    let capacity = syn::LitInt::new(
        &capacity.to_string(),
        proc_macro2::Span::call_site(),
    );
    // The owner can only be exclusively borrowed by read. Full capacity
    // exits before the next read; EOF is the only edge reaching the view.
    if !same_statement(
        stdin,
        parse_quote! {
            let mut #owner = match stdlib::io::stdin() { Ok(#file) => #file, Err(_) => return 2, };
        },
    ) || !same_statement(
        buffer,
        parse_quote!(let mut #buffer_name = [0_u8; #capacity];),
    ) || !same_statement(limit, expected_limit(limit_name, &capacity))
        || !same_statement(used, parse_quote!(let mut #used_name: USize = 0;))
        || !same_statement(
            view,
            parse_quote!(let #view_name = &#buffer_name[..#used_name];),
        )
        || [owner, buffer_name, limit_name, used_name, view_name]
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            != 5
    {
        return Err(validation(
            "frame receive requires the exact owned file, bounded buffer and shared prefix",
        ));
    }
    let Stmt::Expr(Expr::Loop(receive), _) = read else {
        return Err(validation("frame receive requires an ordered read loop"));
    };
    let [Stmt::Expr(Expr::Match(matched), _)] = receive.body.stmts.as_slice() else {
        return Err(validation("frame read must match its exact outcome"));
    };
    let [progress, _, interrupted, _] = matched.arms.as_slice() else {
        return Err(validation(
            "frame read requires progress, EOF, interrupted and error outcomes",
        ));
    };
    let Pat::TupleStruct(progress) = &progress.pat else {
        return Err(validation("missing successful frame read variant"));
    };
    let Pat::TupleStruct(interrupted) = &interrupted.pat else {
        return Err(validation("missing interrupted frame read variant"));
    };
    let Some(Pat::TupleStruct(bytes)) = progress.elems.first() else {
        return Err(validation("missing exact frame read byte count"));
    };
    let Some(Pat::Path(interrupted)) = interrupted.elems.first() else {
        return Err(validation("missing exact frame read error enum"));
    };
    let (Some(kind), Some(error), Some(count)) = (
        bytes.path.segments.first().map(|item| &item.ident),
        interrupted.path.segments.first().map(|item| &item.ident),
        bytes.elems.first().and_then(binding),
    ) else {
        return Err(validation("missing frame read enum or count binding"));
    };
    let kind_name = kind.to_string();
    let error_name = error.to_string();
    let enum_pin = |name| {
        llmlang_spg::constant::source_constant_pin(name)
            .map(str::to_owned)
            .ok_or_else(|| validation("frame outcomes require exact enum declaration pins"))
    };
    let pins = [enum_pin(&kind_name)?, enum_pin(&error_name)?];
    if [owner, buffer_name, limit_name, used_name, view_name].contains(&count)
        || !same_statement(
            read,
            parse_quote! {
                loop {
                    match stdlib::io::read(&mut #owner, &mut #buffer_name[#used_name..#limit_name]) {
                        Ok(#kind::Bytes(#count)) => {
                            #used_name += #count as USize;
                            if #used_name == #limit_name { return 1; }
                        }
                        Ok(#kind::Eof) => break,
                        Err(#error::Interrupted) => continue,
                        _ => return 2,
                    }
                }
            },
        )
    {
        return Err(validation(
            "frame read must preserve exclusive bounds, progress and outcome order",
        ));
    }
    Ok(pins)
}

/// Check the closed receive prefix against the stock compiler's source
/// semantics. Transfer facts and cleanup evidence still have to come from
/// the selected providers before a full frame body can be staged.
pub(super) fn check_requirements(
    owner: &str,
    package: &Package,
    signature: &llmlang_spg::FunctionSignature,
    source: &str,
    provided: &str,
    target: native::Target<'_>,
) -> Result<Option<(llmlang_spg::named_function_text::NamedFunctionText, Value)>> {
    renderer_source::check_requirements(owner, package, signature, source, provided, target)?;
    let Some(report) = frame_source_report(package, signature, source, provided, target)? else {
        return Ok(None);
    };
    if owner == llmlang_spg::canonical_ast::ordinary_run_frame::OWNER
        && !report["dispatch"]["reserved_storage"].is_null()
    {
        let io = serde_json::from_value(report["requirements"].clone())?;
        use llmlang_spg::canonical_ast::ordinary_run_frame::{Catalog, Frame};
        let selected = ordinary_launcher::selected_catalog(package)?;
        let receipt = Catalog::source_receipt(source).map_err(validation)?;
        let catalog = if receipt == Some(Catalog::Descriptor) {
            Catalog::for_inputs(selected.provider().0, llmlang_spg::canonical_ast::ordinary_run_frame::DESCRIPTOR_INPUTS)
                .map_err(validation)?
        } else {
            if receipt.is_some_and(|value| value != selected) {
                return Err(validation("incorrect ordinary frame input receipt"));
            }
            Catalog::for_version(selected.provider().0).map_err(validation)?
        };
        let frame = Frame { io, catalog };
        let named = llmlang_spg::named_function_text::NamedFunctionText::from_ordinary_run_frame(
            source, signature, &frame,
        ).map_err(validation)?;
        return Ok(Some(named));
    }
    Err(validation("compiler frame requires verified resource transfer, cleanup and validator/renderer providers")
        .with_verification(json!({"compiler_frame_io": report})))
}

fn frame_source_report(
    package: &Package, signature: &llmlang_spg::FunctionSignature, source: &str,
    provided: &str, target: native::Target<'_>,
) -> Result<Option<Value>> {
    let signature = &signature.typed;
    if signature["result"] != "U8"
        || !signature["parameters"]
            .as_array()
            .is_some_and(Vec::is_empty)
        || !source.contains("stdin")
    {
        return Ok(None);
    }
    let Ok(body) = syn::parse_str::<Block>(source) else {
        return Ok(None);
    };
    if !body.stmts.first().is_some_and(is_stdin_acquisition) {
        return Ok(None);
    }
    if target != native::LINUX_X86_64 {
        return Err(invalid(
            "compiler frame requires explicit Linux x86-64 scope",
        ));
    }
    launch_arguments::check_contract(package, provided)?;
    let pins = receive_loop(&body.stmts)?;
    let frame_calls = check_frame_windows(package, &body.stmts)?;
    check_send(&body.stmts)?;
    let ownership_source = ownership_source(&body.stmts, &frame_calls, provided)?;
    let acquire = changes::pinned_package_requirement(package, "stdlib", "stdlib.io.stdin")?;
    let read = changes::pinned_package_requirement(package, "stdlib", "stdlib.io.read")?;
    let stdout = changes::pinned_package_requirement(package, "stdlib", "stdlib.io.stdout")?;
    let write = changes::pinned_package_requirement(package, "stdlib", "stdlib.io.write_all")?;
    check_io_signatures(package, &acquire, &read, &stdout, &write, &pins)?;
    let imports =
        unified_imports::from_rows(&package.tables["imports"], false).map_err(validation)?;
    let import = unified_imports::resolve_import(&imports, "stdlib", ImportType::NativePackage)
        .map_err(validation)?;
    let receive_source = Block {
        brace_token: body.brace_token,
        stmts: body.stmts[..6].to_vec(),
    }
    .to_token_stream()
    .to_string();
    Ok(Some(json!({
            "requirements": [acquire, read, stdout, write],
            "stdlib_version": import.version,
            "receive_source": receive_source,
            "dispatch": frame_calls,
            "ownership_source": ownership_source,
        })))
}

/// Report provider evidence on a rejected frame proposal without creating an implementation.
pub(super) fn with_io_selection(
    server: &Server,
    owner: &Program,
    mut error: ServerError,
) -> ServerError {
    launcher_receive::with_provider_selection(server, owner, &mut error);
    renderer_source::with_provider_selection(server, owner, &mut error);
    let Some(report) = error
        .verification
        .as_deref_mut()
        .and_then(|verification| verification.get_mut("compiler_frame_io"))
    else {
        return error;
    };
    dispatch_calls::attach_validator_publication(server, owner, &mut report["dispatch"]);
    reserved_output::attach_publication(server, owner, &mut report["dispatch"]);
    let ownership_source = report.as_object_mut().and_then(|object| object.remove("ownership_source"));
    let evidence = serde_json::from_value(report["requirements"].clone())
        .map_err(validation)
        .and_then(|requirements| {
            let receive_source = report["receive_source"]
                .as_str()
                .ok_or_else(|| validation("missing compiler frame receive prefix"))?;
            let ownership_source: frame_io::ActiveSource = serde_json::from_value(
                ownership_source.ok_or_else(|| validation("missing internal frame ownership source"))?,
            )?;
            if report["dispatch"]["window_source_hash"] != ownership_source.source_hash {
                return Err(validation("frame ownership source differs from checked dispatch and send"));
            }
            replay_io(
                server,
                owner,
                &report["stdlib_version"],
                &requirements,
                receive_source,
                &ownership_source,
                &report["dispatch"],
            )
        });
    let (providers, ownership) = match evidence {
        Ok((providers, ownership)) => (providers, ownership),
        Err(error) => (
            json!({"status": "REJECTED", "message": &error.message}),
            Err(error),
        ),
    };
    report["provider_evidence"] = providers;
    report["ownership"] = match ownership {
        Ok(evidence) => evidence,
        Err(error) => json!({"status": "REJECTED", "message": error.message}),
    };
    let windows = window_proof::check(
        &report["dispatch"]["window_source_hash"],
        &report["provider_evidence"]["receive_bounds"],
    );
    report["dispatch"]["window_bounds"] = match windows {
        Ok(evidence) => evidence,
        Err(error) => json!({"status": "REJECTED", "message": error.message}),
    };
    if report["dispatch"]["reserved_storage"].is_null() {
        let append = dispatch_calls::replay_append(server, owner, &report["dispatch"]["append_source_hash"]);
        report["dispatch"]["append_provider"] = match append {
            Ok(evidence) => evidence,
            Err(error) => json!({"status": "REJECTED", "message": error.message}),
        };
    }
    error
}

/// Replay the four exact Linux providers and require that they share one owned File type.
fn replay_io(
    server: &Server,
    owner: &Program,
    proposed_version: &Value,
    requirements: &[PackageCall; 4],
    receive_source: &str,
    ownership_source: &frame_io::ActiveSource,
    dispatch: &Value,
) -> Result<(Value, Result<Value>)> {
    let imports =
        unified_imports::from_rows(&owner.tables["imports"], false).map_err(validation)?;
    let import = unified_imports::resolve_import(&imports, "stdlib", ImportType::NativePackage)
        .map_err(validation)?;
    if import
        .version
        .as_deref()
        .is_none_or(|version| proposed_version != version)
    {
        return Err(validation(
            "compiler frame requires its own exact staged stdlib version",
        ));
    }
    let mut pins = RequiredPins::default();
    pins.path.push(owner.name.clone());
    let (_, provider) = pins
        .select(server, owner, import)?
        .ok_or_else(|| pins.missing.expect("unresolved frame stdlib pin"))?;
    let target = native::LINUX_X86_64;
    let inputs = provider.publication_inputs()?;
    let mut bindings = Vec::new();
    for (reference, name) in requirements.iter().zip([
        "stdlib.io.stdin",
        "stdlib.io.read",
        "stdlib.io.stdout",
        "stdlib.io.write_all",
    ]) {
        if reference.package_slot != "stdlib" || reference.qualified_interface != name {
            return Err(validation("compiler frame I/O requirement changed"));
        }
        let selected = publication::select_package_binding(provider, reference, name, target)?;
        let row = &provider.tables["functions"][selected.implementation_hash];
        if selected.interface_hash != reference.required_interface_hash
            || row["provided_contract_hash"] != reference.required_contract_hash
        {
            return Err(validation(format!(
                "compiler frame requires the exact contract and interface for {name}"
            )));
        }
        bindings.push(selected);
    }
    let [stdin, read, stdout, write] = bindings.as_slice() else {
        return Err(validation(
            "compiler frame requires four exact I/O bindings",
        ));
    };
    let [stdin_row, read_row, stdout_row] = [stdin, read, stdout]
        .map(|binding| &provider.tables["functions"][binding.implementation_hash]);
    let acquired_in =
        FileAcquisition::from_body(&stdin_row["canonical_body"]).map_err(validation)?;
    let acquired_out =
        FileAcquisition::from_body(&stdout_row["canonical_body"]).map_err(validation)?;
    let reader = FileTransfer::from_body(&read_row["canonical_body"]).map_err(validation)?;
    let file = &acquired_in.record_impl_hash;
    let written = write_all::replay(
        server,
        provider,
        write.implementation_hash,
        &provider.tables["functions"][write.implementation_hash],
    )?;
    if acquired_in.standard_descriptor != 0
        || acquired_out.standard_descriptor != 1
        || acquired_out.record_impl_hash != *file
        || reader.record_impl_hash != *file
        || reader.mode() != Mode::Read
        || written.operation.file != *file
    {
        return Err(validation(
            "compiler frame I/O providers must share the same exact File and use stdin and stdout",
        ));
    }
    let provider_package = provider.package();
    let stdin_proof = stdio_shape::replay_acquisition(
        server,
        provider,
        &provider_package,
        stdin.implementation_hash,
        stdin_row,
    )?;
    let stdout_proof = stdio_shape::replay_acquisition(
        server,
        provider,
        &provider_package,
        stdout.implementation_hash,
        stdout_row,
    )?;
    let read_proof =
        read_prefix::replay_staged(server, provider, read.implementation_hash, read_row)?;
    let receive = receive_proof::check(receive_source, &reader, &read_proof)?;
    if stdin_proof.cleanup != stdout_proof.cleanup {
        return Err(validation(
            "compiler frame I/O providers disagree on File cleanup",
        ));
    }
    let mut calls = Vec::new();
    for (selected, reference) in bindings.into_iter().zip(requirements) {
        calls.push(ResolvedCall {
            callee_impl_hash: selected.implementation_hash.into(),
            required_contract_hash: reference.required_contract_hash.clone(),
            binding: Some(selected.resolved_dependent_binding(target, &inputs)?),
        });
    }
    let mut evidence = json!({
        "status": "CHECKED_CONDITIONAL",
        "target": target,
        "stdlib": inputs,
        "file": file,
        "calls": calls,
        "stdin_ownership_query_hash": stdin_proof.ownership_query_hash,
        "stdout_ownership_query_hash": stdout_proof.ownership_query_hash,
        "cleanup": stdin_proof.cleanup,
        "read_query_hash": read_proof.evidence["query_hash"],
        "read_native_query_hash": read_proof.native["query_hash"],
        "receive_bounds": receive,
        "write_all_query_hash": written.evidence["query_hash"],
        "write_all_native_query_hash": written.native["query_hash"],
    });
    if ownership_source.reserved {
        evidence["transfer_outcomes"] = json!({
            "read": read_proof.evidence["outcomes"],
            "write_all": {
                "interrupted": written.evidence["interrupted"],
                "error": written.evidence["error"],
                "normal_exit": written.evidence["normal_exit"],
                "termination": written.evidence["termination"],
            },
        });
    }
    evidence["query_hash"] = json!(hash(&(
        "llmlang-frame-io-providers/v1",
        requirements,
        &evidence
    ))?);
    let ownership = frame_io::check_active(ownership_source, frame_io::ActiveSelection {
        file,
        requirements,
        calls: &calls,
        acquisitions: [&stdin_proof, &stdout_proof],
        providers: &evidence,
        dispatch,
    });
    Ok((evidence, ownership))
}

fn check_io_signatures(
    package: &Package,
    acquire: &PackageCall,
    read: &PackageCall,
    stdout: &PackageCall,
    write: &PackageCall,
    pins: &[String; 2],
) -> Result<()> {
    let resolve = |call: &PackageCall| {
        package
            .function_signature(&serde_json::json!({
                "function_signature_hash": call.function_signature_hash,
            }))
            .map(|signature| signature.typed)
            .map_err(validation)
    };
    let acquired = resolve(acquire)?;
    let file = acquired["result"]["result"][0]["struct_impl_hash"]
        .as_str()
        .ok_or_else(|| validation("frame acquisition must return an owned File"))?;
    let plain_error = |payload: &Value| payload["constant_hash"] == pins[1];
    if !acquired["parameters"].as_array().is_some_and(Vec::is_empty)
        || !plain_error(&acquired["result"]["result"][1])
        || acquire.function_signature_hash != stdout.function_signature_hash
        || acquire.required_contract_hash != stdout.required_contract_hash
    {
        return Err(validation(
            "frame stdin and stdout require the same exact owned acquisition signature",
        ));
    }
    let borrow = |signature: &Value, slice: &str| {
        signature["parameters"]
            .as_array()
            .is_some_and(|parameters| {
                matches!(parameters.as_slice(), [owner, bytes]
                if receiver_type(&owner["type"]) == Some((file, ReceiverMode::Exclusive))
                && bytes["type"] == slice)
            })
    };
    let read_signature = resolve(read)?;
    let write_signature = resolve(write)?;
    let read_payloads = &read_signature["result"]["result"];
    let write_payloads = &write_signature["result"]["result"];
    if !borrow(&read_signature, "&mut [U8]")
        || !borrow(&write_signature, "&[U8]")
        || read_payloads[0]["constant_hash"] != pins[0]
        || !plain_error(&read_payloads[1])
        || write_payloads[0] != "Unit"
        || write_payloads[1]["struct_impl_hash"].as_str().is_none()
    {
        return Err(validation(
            "frame transfer requires exact exclusive File loans and declared outcome pins",
        ));
    }
    Ok(())
}
