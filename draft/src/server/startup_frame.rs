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
    ordinary_run_frame::{Acquisition, Frame},
    PackageCall,
};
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
pub(super) mod reserved_output;
pub(super) mod ordinary_output;
pub(super) mod project_helper;
pub(super) mod output_spans;
pub(super) mod ordinary_launcher;
mod window_proof;
pub(super) mod launcher_receive;
const RECEIVE_CAPACITY: u64 = 1285;

#[cfg(test)]
fn compiler_input(name: &str, section: &str) -> (&'static Value, &'static Value, &'static str) {
    use sha2::{Digest, Sha256};
    use std::{env, fs, path::PathBuf, sync::LazyLock};

    // Both mutation tests use the same checked compiler publication.
    static CATALOG: LazyLock<(Value, llmlang_spg::Package, String)> = LazyLock::new(|| {
        let root = PathBuf::from(
            env::var_os("LLMLANG_COMPILER_CATALOG").expect("missing compiler catalog directory"),
        );
        let build: Value = serde_json::from_slice(&fs::read(root.join("build.json")).unwrap())
            .expect("compiler build evidence");
        let expected: Value = serde_json::from_str(include_str!(
            "../../build/server/tests/fixtures/compiler_publication.json"
        ))
        .unwrap();
        // Stage 0 replaces the ordinary main. Check its complete output here,
        // then bind each unmodified function to its own linked Rust evidence.
        let source = fs::read_to_string(root.join("stage1.rs")).unwrap();
        let digest = format!("{:x}", Sha256::digest(source.as_bytes()));
        assert_eq!(expected["seed"], digest);
        assert_eq!(build["bootstrap_package_entry"]["rust_sha256"], digest);
        assert_eq!(build["build_inputs"]["generated_source_sha256"], digest);
        let package = llmlang_spg::load(
            &root.join("bundle").join(reserved_output::OWNER),
            crate::VERSIONS,
            Default::default(),
        )
        .expect("compiler package");
        (build, package, source)
    });
    let (build, package, source) = &*CATALOG;
    let members = &build["bootstrap_package_entry"]["members"];
    let id = members[format!("{}.{name}", reserved_output::OWNER)]["implementation"]
        .as_str()
        .expect("selected compiler member");
    let proof = &build[section][id];
    assert_eq!(proof["status"], "CHECKED_LINKED_RUST");
    let subject = &proof["subject"];
    let row = &package.tables["functions"][id];
    assert_eq!(subject["implementation_hash"], id);
    assert_eq!(subject["body_hash"], row["body_hash"]);
    (subject, row, source)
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
        Pat::Ident(binding) if binding.attrs.is_empty() && binding.by_ref.is_none() && binding.subpat.is_none() => {
            llmlang_spg::canonical_ast::binding_ident(&binding.ident.to_string())?;
            Some(&binding.ident)
        }
        Pat::Type(annotation) if annotation.attrs.is_empty() => binding(&annotation.pat),
        _ => None,
    }
}

fn same_statement(actual: &Stmt, expected: Stmt) -> bool {
    actual.to_token_stream().to_string() == expected.to_token_stream().to_string()
}

// A zero-argument package call alone is not enough to select a frame.
// The bounded receive prefix must also contain the transfer loop.
fn receive_candidate(statements: &[Stmt]) -> bool {
    let [first, _, _, _, Stmt::Expr(Expr::Loop(_), _), ..] = statements else {
        return false;
    };
    initializer(first).is_some_and(|(_, expr)| {
        llmlang_spg::canonical_ast::ordinary_run_frame::input_candidate(expr)
    })
}

/// Resolve source operands in the caller before linking provider tables.
fn frame_requirements(package: &Package, paths: [String; 4]) -> Result<[PackageCall; 4]> {
    let [stdin, read, stdout, write] = paths.map(|name| changes::io_requirement(package, &name));
    let calls = [stdin?, read?, stdout?, write?];
    Frame::check_calls(&calls, &package.tables["function_signatures"]).map_err(validation)?;
    llmlang_spg::canonical_ast::ordinary_run_frame::Catalog::selected(
        &package.tables["imports"], &calls[0].package_slot,
    ).map_err(validation)?;
    Ok(calls)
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

fn check_send(statements: &[Stmt], paths: [&str; 2]) -> Result<()> {
    let [.., result, nonempty, stdout, write] = statements else {
        return Err(validation("incomplete frame output body"));
    };
    let [acquire, transfer] = paths.map(llmlang_spg::canonical_ast::ordinary_run_frame::slot_path);
    let (acquire, transfer) = (acquire.map_err(validation)?, transfer.map_err(validation)?);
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
                let mut #stdout_name = match #acquire() { Ok(#file) => #file, Err(_) => return 2, };
            },
        )
        || !same_statement(
            write,
            parse_quote! {
                match #transfer(&mut #stdout_name, &#output[..]) { Ok(()) => 0, Err(_) => 2, }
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
        reserved: true,
    })
}

fn receive_loop(statements: &[Stmt], paths: [&str; 2]) -> Result<[String; 2]> {
    receive_loop_with_limit(statements, paths, RECEIVE_CAPACITY, |limit, capacity| {
        parse_quote!(let #limit: USize = #capacity;)
    })
}

fn receive_loop_with_limit(
    statements: &[Stmt],
    paths: [&str; 2],
    capacity: u64,
    expected_limit: impl FnOnce(&Ident, &syn::LitInt) -> Stmt,
) -> Result<[String; 2]> {
    let [stdin, buffer, limit, used, read, view, ..] = statements else {
        return Err(validation("incomplete frame receive body"));
    };
    let [acquire, transfer] = paths.map(llmlang_spg::canonical_ast::ordinary_run_frame::slot_path);
    let (acquire, transfer) = (acquire.map_err(validation)?, transfer.map_err(validation)?);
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
            let mut #owner = match #acquire() { Ok(#file) => #file, Err(_) => return 2, };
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
                    match #transfer(&mut #owner, &mut #buffer_name[#used_name..#limit_name]) {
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

/// Resolve the exact implementation of one local role in the owning
/// candidate, before dependency tables are merged for native lowering.
pub(super) fn local_reference(
    package: &Package, owner: &str, role: &str, prototype: &str,
) -> Result<llmlang_spg::canonical_ast::DirectCall> {
    use llmlang_spg::canonical_ast::{DirectCall, empty_length_contract};
    let name = format!("{owner}.{role}");
    let bad = || validation(format!("missing or mismatched local dispatch provider {name}"));
    let (key, api) = changes::local_interface(package, &name)?.ok_or_else(bad)?;
    let interface = llmlang_spg::semantic_identity::UnifiedInterface::from_row(key, api).map_err(validation)?;
    let mut matches = package.tables["bindings"].values().filter(|b| {
        b["interface_hash"] == key.as_str() && llmlang_spg::target_scope(b).ok() == Some(native::LINUX_X86_64)
    });
    let binding = matches.next().filter(|_| matches.next().is_none()).ok_or_else(bad)?;
    let pin = binding["impl_hash"].as_str().ok_or_else(bad)?;
    let row = package.tables["functions"].get(pin).ok_or_else(bad)?;
    if interface.name != name || interface.public_contract_hash != empty_length_contract()
        || row["impl_hash"] != pin || row["provided_contract_hash"] != empty_length_contract()
        || row["function_signature_hash"] != interface.function_signature_hash
        || llmlang_spg::target_scope(row).map_err(validation)? != native::LINUX_X86_64
        || row["named_text"].is_null()
        || llmlang_spg::resolve_function_signature(&package.manifest, &interface.function_signature_hash, prototype).is_err()
    {
        return Err(bad());
    }
    Ok(DirectCall { impl_hash: pin.into(), required_contract_hash: interface.public_contract_hash })
}

fn dispatch_providers(package: &Package, owner: &str, body: &Block) -> Result<[llmlang_spg::canonical_ast::DirectCall; 2]> {
    use llmlang_spg::canonical_ast::{frame_validator, byte_renderer_source::reserved};
    let paths = llmlang_spg::canonical_ast::ordinary_run_frame::dispatch_paths(body).map_err(validation)?;
    let [guard, render] = paths.each_ref().map(|name| name.rsplit_once('.')
        .filter(|(scope, _)| *scope == owner).map(|(_, member)| member)
        .ok_or_else(|| validation("foreign dispatch provider")));
    let validator = local_reference(package, owner, guard?, frame_validator::SIGNATURE)?;
    let renderer = local_reference(package, owner, render?, reserved::SIGNATURE)?;
    if !crate::frame_validator::ordinary_covers(&package.tables["functions"][&validator.impl_hash])
        || !reserved_output::covers(&package.tables["functions"][&renderer.impl_hash])
    {
        return Err(validation("expected checked validator and reserved renderer bodies"));
    }
    Ok([validator, renderer])
}

pub(super) fn check_dispatch_owner(package: &Package, owner: &str, row: &Value) -> Result<()> {
    use llmlang_spg::canonical_ast::ordinary_run_frame as frame;
    let text = row["named_text"]["text"].as_str().ok_or_else(|| validation("missing dispatch source"))?;
    let body = syn::parse_str(text).map_err(validation)?;
    // Owner inference only finds the candidate. Replay all local call sites
    // before accepting the namespace, including the negated validator guards.
    if ordinary_output::covers(row) {
        frame::checked_source(&body).ok_or_else(|| validation("invalid frame dispatch source"))?;
    } else {
        use llmlang_spg::canonical_ast::ordinary_project_helper as helper;
        let append = helper::requirement(&row["canonical_body"]).map_err(validation)?;
        helper::checked_source(text, &append.qualified_interface).map_err(validation)?;
    }
    if frame::source_owner(&body).map_err(validation)? != owner
        || frame::dispatch(&row["canonical_body"]).map_err(validation)? != dispatch_providers(package, owner, &body)?
    {
        return Err(validation("ordinary dispatch differs from its local provider graph"));
    }
    Ok(())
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
    let named = llmlang_spg::named_function_text::NamedFunctionText::from_ordinary_run_frame(
        source, signature, &report.frame, &dispatch_providers(package, owner, &syn::parse_str(source).map_err(validation)?)?,
    ).map_err(validation)?;
    Ok(Some(named))
}

/// The source and the linked replay share one validated set of I/O prototypes.
struct FrameSource {
    frame: Frame,
    version: String,
    receive_source: String,
    dispatch: Value,
    ownership_source: frame_io::ActiveSource,
}

fn frame_source_report(
    package: &Package, signature: &llmlang_spg::FunctionSignature, source: &str,
    provided: &str, target: native::Target<'_>,
) -> Result<Option<FrameSource>> {
    let signature = &signature.typed;
    if signature["result"] != "U8"
        || !signature["parameters"]
            .as_array()
            .is_some_and(Vec::is_empty)
    {
        return Ok(None);
    }
    let Ok(body) = syn::parse_str::<Block>(source) else {
        return Ok(None);
    };
    if !receive_candidate(&body.stmts) {
        return Ok(None);
    }
    if target != native::LINUX_X86_64 {
        return Err(invalid(
            "compiler frame requires explicit Linux x86-64 scope",
        ));
    }
    launch_arguments::check_contract(package, provided)?;
    // Keep diagnostics for other frame proposals on their original source.
    // Only a complete lexical match can supply the lowerer's binding names.
    let body = llmlang_spg::canonical_ast::ordinary_run_frame::checked_source(&body)
        .map_or(body, |(_, checked)| checked);
    let paths = llmlang_spg::canonical_ast::ordinary_run_frame::source_io(&body)
        .ok_or_else(|| validation("missing frame I/O operands"))?;
    let pins = receive_loop(&body.stmts, [&paths[0], &paths[1]])?;
    let frame_calls = check_frame_windows(package, &body.stmts)?;
    check_send(&body.stmts, [&paths[2], &paths[3]])?;
    let ownership_source = ownership_source(&body.stmts, &frame_calls, provided)?;
    // Keep the public owner until selection. Frame::resolve checks the
    // complete prototypes, including both exclusive borrows, against it.
    let frame = Frame::resolve(
        frame_requirements(package, paths)?,
        Acquisition::Signatures(&package.tables["function_signatures"]),
    ).map_err(validation)?;
    if frame.outcome != pins[0] || frame.error != pins[1] {
        return Err(validation("frame read arms differ from the retained signature"));
    }
    let imports =
        unified_imports::from_rows(&package.tables["imports"], false).map_err(validation)?;
    let version = unified_imports::selected_package_version(&imports, &frame.io[0].package_slot)
        .map_err(validation)?.to_owned();
    let receive_source = Block {
        brace_token: body.brace_token,
        stmts: body.stmts[..6].to_vec(),
    }
    .to_token_stream()
    .to_string();
    Ok(Some(FrameSource {
        frame,
        version,
        receive_source,
        dispatch: frame_calls,
        ownership_source,
    }))
}

/// Attach checked provider selection for the launcher and renderer diagnostics.
pub(super) fn with_io_selection(
    server: &Server,
    owner: &Program,
    mut error: ServerError,
) -> ServerError {
    launcher_receive::with_provider_selection(server, owner, &mut error);
    renderer_source::with_provider_selection(server, owner, &mut error);
    error
}

/// Replay the four exact Linux providers and require that they share one owned File type.
fn replay_io(
    server: &Server,
    owner: &Program,
    proposed_version: &str,
    requirements: &[PackageCall; 4],
    receive_source: &str,
    ownership_source: &frame_io::ActiveSource,
    dispatch: &Value,
) -> Result<(Value, Result<Value>)> {
    let slot=&requirements[0].package_slot;
    let imports =
        unified_imports::from_rows(&owner.tables["imports"], false).map_err(validation)?;
    let import = unified_imports::resolve_import(&imports, &slot, ImportType::NativePackage)
        .map_err(validation)?;
    if import
        .version
        .as_deref()
        .is_none_or(|version| proposed_version != version)
    {
        return Err(validation(
            "compiler frame requires its own exact staged I/O provider version",
        ));
    }
    let mut pins = RequiredPins::default();
    pins.path.push(owner.name.clone());
    let (_, provider) = pins
        .select(server, owner, import)?
        .ok_or_else(|| pins.missing.expect("unresolved frame provider pin"))?;
    let target = native::LINUX_X86_64;
    let inputs = provider.publication_inputs()?;
    let mut bindings = Vec::new();
    let signatures = &owner.tables["function_signatures"];
    Frame::check_calls(requirements, signatures)
        .map_err(validation)?;
    for reference in requirements {
        let name = &reference.qualified_interface;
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
    let receive = receive_proof::check(
        receive_source,
        [&requirements[0].qualified_interface, &requirements[1].qualified_interface],
        &reader, &read_proof,
    )?;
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
        (crate::receipt_fields::PROVIDER): inputs,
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
    evidence["transfer_outcomes"] = json!({
        "read": read_proof.evidence["outcomes"],
        "write_all": {
            "interrupted": written.evidence["interrupted"],
            "error": written.evidence["error"],
            "normal_exit": written.evidence["normal_exit"],
            "termination": written.evidence["termination"],
        },
    });
    evidence["query_hash"] = json!(hash(&(
        "llmlang-frame-io-providers/v1",
        requirements,
        &evidence
    ))?);
    let ownership = frame_io::check_active(ownership_source, frame_io::ActiveSelection {
        signatures,
        file,
        requirements,
        calls: &calls,
        acquisitions: [&stdin_proof, &stdout_proof],
        providers: &evidence,
        dispatch,
    });
    Ok((evidence, ownership))
}
