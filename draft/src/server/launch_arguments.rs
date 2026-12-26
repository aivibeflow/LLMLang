//! Validate and lower the ordinary Linux startup argument dispatch.
use super::{
    changes, native,
    obligations::{ResolvedBinding, ResolvedCall},
    unified_source, validation, Package, Result,
};
use llmlang_spg::{
    canonical_ast::{
        launch_arguments::{Dispatch, EntryDispatch},
        DirectCall,
    },
    named_function_text::launch_args_parameter,
};
use proc_macro2::Literal;
use quote::ToTokens;
use serde_json::Value;
use syn::{parse_quote, Block, Ident, Stmt};

pub(super) fn check_contract(package: &Package, contract: &str) -> Result<()> {
    changes::check_exact_function_contract(package, contract)?;
    if package.tables["contract_rules"]
        .values()
        .any(|rule| rule["contract_hash"] == contract)
    {
        return Err(validation(
            "LaunchArgs dispatch requires its empty provided contract",
        ));
    }
    Ok(())
}

// Only the pure exit dispatch may carry process observations. The
// process checker binds these to the selected main and runs them at
// verification and commit. Frame providers retain the empty contract.
pub(super) fn check_dispatch_contract(
    package: &Package,
    contract: &str,
    dispatch: &EntryDispatch,
) -> Result<()> {
    if !matches!(dispatch, EntryDispatch::Exit(_)) {
        return check_contract(package, contract);
    }
    changes::check_exact_function_contract(package, contract)?;
    if package.tables["contract_rules"].values().any(|rule| {
        rule["contract_hash"] == contract && rule["kind"] != super::process_contract::KIND
    }) {
        return Err(validation("argument exit dispatch supports only process cases"));
    }
    Ok(())
}

fn frame_provider(package: &Package, reference: &DirectCall) -> Result<()> {
    let row = package.tables["functions"]
        .get(&reference.impl_hash)
        .ok_or_else(|| validation("missing exact unified run_frame implementation"))?;
    if !unified_source::is_unified_row(package, row)
        || llmlang_spg::target_scope(row).map_err(validation)? != native::LINUX_X86_64
        || row["provided_contract_hash"] != reference.required_contract_hash
    {
        return Err(validation(
            "run_frame requires the exact unified Linux provider and contract",
        ));
    }
    check_contract(package, &reference.required_contract_hash)?;
    let signature = package.function_signature(row).map_err(validation)?;
    if llmlang_spg::function_signature_text(&signature.typed).map_err(validation)? != "() -> U8" {
        return Err(validation(
            "run_frame requires the exact ordinary () -> U8 signature",
        ));
    }
    Ok(())
}

pub(super) fn frame_ref(entry: &EntryDispatch, package: &Package) -> Result<Option<ResolvedCall>> {
    let Some(reference) = entry.frame() else {
        return Ok(None);
    };
    frame_provider(package, reference)?;
    Ok(Some(ResolvedCall {
        callee_impl_hash: reference.impl_hash.clone(),
        required_contract_hash: reference.required_contract_hash.clone(),
        binding: None,
    }))
}

pub(super) fn select_frame(
    package: &Package,
    catalog: &native::Catalog,
    mut call: ResolvedCall,
) -> Result<ResolvedCall> {
    let mut matches = catalog.values().filter(|binding| {
        binding.pin.name.ends_with(".run_frame")
            && binding.pin.required_contract_hash == call.required_contract_hash
            && binding
                .select(native::LINUX_X86_64, &package.tables["functions"])
                .is_ok_and(|(target, pin)| {
                    target == native::LINUX_X86_64 && pin == call.callee_impl_hash
                })
    });
    let binding = matches
        .next()
        .ok_or_else(|| validation("missing exact selected run_frame binding"))?;
    if matches.next().is_some() {
        return Err(validation("ambiguous exact selected run_frame binding"));
    }
    call.binding = Some(ResolvedBinding {
        target_arch: "x86_64".into(),
        target_os: "linux".into(),
        binding_arch: "x86_64".into(),
        binding_os: "linux".into(),
        provider_inputs_hash: None,
        interface: binding.pin.clone(),
    });
    Ok(call)
}

/// The stock launcher names the local interface. Resolve it once into a
/// direct reference before printing, and independently check the selected
/// interface binding from the graph on verification and native build.
pub(super) fn resolve_source(package: &Package, source: &str) -> Result<String> {
    let mut block = syn::parse_str::<Block>(source).map_err(validation)?;
    let Some(Stmt::Expr(syn::Expr::If(branch), _)) = block.stmts.get_mut(1) else {
        return Ok(source.into());
    };
    let [Stmt::Expr(syn::Expr::Return(returned), _)] = branch.then_branch.stmts.as_mut_slice()
    else {
        return Ok(source.into());
    };
    let Some(syn::Expr::Cast(cast)) = returned.expr.as_deref_mut() else {
        return Ok(source.into());
    };
    let syn::Expr::Call(call) = cast.expr.as_ref() else {
        return Ok(source.into());
    };
    let syn::Expr::Path(path) = call.func.as_ref() else {
        return Ok(source.into());
    };
    if path.path.segments.len() < 2
        || path
            .path
            .segments
            .last()
            .is_none_or(|last| last.ident != "run_frame")
    {
        return Ok(source.into());
    }
    let name = native::call_spelling(&path.path).replace("::", ".");
    if !call.args.is_empty()
        || !call.attrs.is_empty()
        || !path.attrs.is_empty()
        || path.qself.is_some()
        || path.path.leading_colon.is_some()
        || path
            .path
            .segments
            .iter()
            .any(|part| !part.arguments.is_empty())
    {
        return Err(validation(
            "run_frame requires an ordinary qualified zero-argument call",
        ));
    }
    let (reference, _) = qualified_frame(package, &name)?;
    let DirectCall {
        impl_hash,
        required_contract_hash,
    } = reference;
    cast.expr = Box::new(parse_quote!(call(#impl_hash, #required_contract_hash)));
    Ok(block.to_token_stream().to_string())
}

pub(super) fn qualified_frame<'a>(package: &'a Package, name: &str) -> Result<(DirectCall, &'a str)> {
    let mut bindings = package.tables["bindings"].values().filter_map(|binding| {
        let api = package.tables["interfaces"].get(binding["interface_hash"].as_str()?)?;
        (api["name"] == name && llmlang_spg::target_scope(binding).ok()? == native::LINUX_X86_64)
            .then_some((binding, api))
    });
    let (binding, api) = bindings
        .next()
        .ok_or_else(|| validation(format!("missing exact unified Linux binding for {name}")))?;
    if bindings.next().is_some() {
        return Err(validation("ambiguous run_frame binding"));
    }
    let reference = DirectCall {
        impl_hash: binding["impl_hash"]
            .as_str()
            .ok_or_else(|| validation("missing frame implementation"))?
            .into(),
        required_contract_hash: api["public_contract_hash"]
            .as_str()
            .ok_or_else(|| validation("missing frame contract"))?
            .into(),
    };
    frame_provider(package, &reference)?;
    let interface = binding["interface_hash"].as_str()
        .ok_or_else(|| validation("missing frame interface"))?;
    Ok((reference, interface))
}

pub(super) fn checked_row(
    package: &Package,
    row: &Value,
) -> Result<Option<(Ident, EntryDispatch)>> {
    if super::stream_dispatch::covers(row) || super::startup_frame::ordinary_launcher::covers(row) || row["canonical_body"]["body"]["kind"] == "stdio_entry" {
        return Ok(None);
    }
    let signature = package.function_signature(row).map_err(validation)?;
    let Some(parameter) = launch_args_parameter(&signature.typed) else {
        return Ok(None);
    };
    if llmlang_spg::target_scope(row).map_err(validation)? != native::LINUX_X86_64
        || row["named_text"].is_null()
    {
        return Err(validation(
            "LaunchArgs dispatch requires named text and explicit Linux x86-64 scope",
        ));
    }
    let contract = row["provided_contract_hash"]
        .as_str()
        .ok_or_else(|| validation("missing LaunchArgs contract"))?;
    let body = unified_source::decode_row(package, row)?.body;
    let dispatch = EntryDispatch::from_body(&body).map_err(validation)?;
    check_dispatch_contract(package, contract, &dispatch)?;
    frame_ref(&dispatch, package)?;
    Ok(Some((
        syn::parse_str(parameter).map_err(validation)?,
        dispatch,
    )))
}

pub(super) fn lower(parameter: &Ident, entry: &EntryDispatch, frame_total: bool) -> Block {
    // Pick a generated local distinct from the sole source parameter.
    let count_name = if *parameter == "argument_count" {
        quote::format_ident!("llmlang_argument_count")
    } else {
        quote::format_ident!("argument_count")
    };
    let (dispatch, preflight) = match entry {
        EntryDispatch::Exit(dispatch) => return lower_exit(parameter, dispatch),
        EntryDispatch::BindMode {
            dispatch,
            preflight,
            ..
        } => (dispatch, preflight),
    };
    let arms = dispatch.arms.iter().map(|arm| {
        let count = Literal::u64_unsuffixed(arm.count);
        let guard = arm.guard.as_ref().map(|guard| {
            let index = Literal::u64_unsuffixed(guard.index);
            let bytes = Literal::byte_string(&guard.bytes);
            quote::quote!(if &#parameter[#index][..] == #bytes)
        });
        let selected = Literal::u8_suffixed(u8::try_from(arm.status).expect("checked mode body"));
        quote::quote!(#count #guard => #selected,)
    });
    let fallback = dispatch.fallback;
    let selected_mode = if *parameter == "selected_mode" {
        quote::format_ident!("llmlang_selected_mode")
    } else {
        quote::format_ident!("selected_mode")
    };
    let frame = entry.frame().map(|reference| {
        let symbol = native::source_symbol(&reference.impl_hash);
        let status = if frame_total {
            quote::quote!(#symbol())
        } else {
            quote::quote!(#symbol().unwrap())
        };
        quote::quote! {
            if #selected_mode == 0 {
                return i32::from(#status);
            }
        }
    });
    let preflight = preflight.as_ref().map(|preflight| {
        let mode = Literal::u8_suffixed(preflight.mode);
        let selected = Literal::u64_unsuffixed(preflight.selector.index);
        let key = Literal::byte_string(&preflight.selector.bytes);
        let mismatch = preflight.required.iter().map(|pin| {
            let index = Literal::u64_unsuffixed(pin.index);
            let bytes = Literal::byte_string(&pin.bytes);
            quote::quote!(&#parameter[#index][..] != #bytes)
        });
        let failure = preflight.failure;
        quote::quote! {
            if #selected_mode == #mode && &#parameter[#selected][..] == #key
                && (#(#mismatch)||*)
            {
                return #failure;
            }
        }
    });
    parse_quote!({
        let #count_name = <[_]>::len(&#parameter[..]) as u64;
        let #selected_mode: u8 = match #count_name {
            #(#arms)*
            _ => return #fallback,
        };
        #frame
        #preflight
        i32::from(#selected_mode)
    })
}
fn lower_exit(parameter: &Ident, dispatch: &Dispatch) -> Block {
    // Pick a generated local distinct from the sole source parameter.
    let count_name = if *parameter == "argument_count" {
        quote::format_ident!("llmlang_argument_count")
    } else {
        quote::format_ident!("argument_count")
    };
    let branches = dispatch.arms.iter().map(|arm| {
        let count = Literal::u64_unsuffixed(arm.count);
        let status = arm.status;
        let statement: Stmt = if let Some(guard) = &arm.guard {
            let index = Literal::u64_unsuffixed(guard.index);
            let bytes = Literal::byte_string(&guard.bytes);
            parse_quote! {
                if #count_name == #count && &#parameter[#index][..] == #bytes {
                    return #status;
                }
            }
        } else {
            parse_quote! {
                if #count_name == #count {
                    return #status;
                }
            }
        };
        statement
    });
    let fallback = dispatch.fallback;
    parse_quote!({
        let #count_name = <[_]>::len(&#parameter[..]) as u64;
        #(#branches)*
        #fallback
    })
}

/// A successful arm moves one conversion result into an outer local.
/// The payload binder is arm-local, so consecutive matches can reuse it.
/// This is a source check only. There is no general CStringResult node
/// in the scalar body encoding and no ownership transfer to a syscall.
#[derive(Debug, PartialEq)]
struct PathRead {
    destination: String,
    payload: String,
    index: u64,
    failure: i32,
}

fn path_read(statement: &Stmt, parameter: &Ident, count: u64) -> Result<PathRead> {
    use syn::{Expr, Pat};
    let bad = || validation("expected a checked argument conversion with one success move and one error exit");
    let Stmt::Local(local) = statement else { return Err(bad()) };
    let Pat::Ident(destination) = &local.pat else { return Err(bad()) };
    let name = &destination.ident;
    let Expr::Match(branch) = local.init.as_ref().ok_or_else(bad)?.expr.as_ref() else { return Err(bad()) };
    let [success, failure] = branch.arms.as_slice() else { return Err(bad()) };
    let Pat::TupleStruct(pattern) = &success.pat else { return Err(bad()) };
    let Some(Pat::Ident(payload)) = pattern.elems.first() else { return Err(bad()) };
    let payload = &payload.ident;
    let Expr::Return(exit) = failure.body.as_ref() else { return Err(bad()) };
    let Some(Expr::Lit(status)) = exit.expr.as_deref() else { return Err(bad()) };
    let syn::Lit::Int(status) = &status.lit else { return Err(bad()) };
    let Expr::Call(call) = branch.expr.as_ref() else { return Err(bad()) };
    let Some(Expr::Reference(view)) = call.args.first() else { return Err(bad()) };
    let Expr::Index(read) = view.expr.as_ref() else { return Err(bad()) };
    let Expr::Lit(index) = read.index.as_ref() else { return Err(bad()) };
    let syn::Lit::Int(index) = &index.lit else { return Err(bad()) };
    // Check the complete statement, including the actual arm use and
    // lack of extra effects, guard, mutable view, attributes or paths.
    let expected: Stmt = parse_quote! {
        let #name = match stdlib::cstring_from_bytes(&#parameter[#index]) {
            Ok(#payload) => #payload,
            Err(_) => return #status,
        };
    };
    if statement.to_token_stream().to_string() != expected.to_token_stream().to_string()
        || !index.suffix().is_empty() || !matches!(status.suffix(), "" | "i32")
        || name == parameter
    {
        return Err(bad());
    }
    let index = index.base10_parse().map_err(validation)?;
    if index >= count {
        return Err(validation("pathname argument index exceeds guarded count"));
    }
    Ok(PathRead {
        destination: name.to_string(), payload: payload.to_string(), index,
        failure: status.base10_parse().map_err(validation)?,
    })
}

/// The existing copy entry consumes two ordered path conversions. Do not
/// mistake a repeated argument for a second path, or an early success exit
/// for a conversion failure. Payload names are local to their match arms.
fn copy_paths(first: &Stmt, second: &Stmt, args: &Ident) -> Result<[PathRead; 2]> {
    let left = path_read(first, args, 2)?;
    let right = path_read(second, args, 2)?;
    if left.destination == right.destination {
        return Err(validation("pathname conversion would shadow a live owned result"));
    }
    if (left.index, right.index) != (0, 1) || (left.failure, right.failure) != (2, 2) {
        return Err(validation("copy requires ordered pathname arguments 0 and 1 and conversion failure exit 2"));
    }
    Ok([left, right])
}

/// Check the acquisition and release statements surrounding the unadmitted
/// transfer. This establishes source order and operands only. In particular,
/// the intervening loop may have early exits and obtains no cleanup credit.
fn copy_acquisition(statement: &Stmt, paths: &[PathRead; 2]) -> Result<()> {
    use syn::{Expr, Pat};
    let bad = || validation("copy requires ordered openat operands and input cleanup on output failure");
    let Stmt::Local(result) = statement else { return Err(bad()) };
    let Expr::Block(transfer) = result.init.as_ref().ok_or_else(bad)?.expr.as_ref() else {
        return Err(bad());
    };
    let label = &transfer.label.as_ref().ok_or_else(bad)?.name;
    let [first, guard, second, rollback, .., close_second, close_first, _, _, _] =
        transfer.block.stmts.as_slice() else { return Err(bad()) };
    fn binder(statement: &Stmt) -> Option<&Ident> {
        let Stmt::Local(local) = statement else { return None };
        let Pat::Ident(name) = &local.pat else { return None };
        Some(&name.ident)
    }
    let input = binder(first).ok_or_else(bad)?;
    let output = binder(second).ok_or_else(bad)?;
    let left = syn::parse_str::<Ident>(&paths[0].destination).map_err(validation)?;
    let right = syn::parse_str::<Ident>(&paths[1].destination).map_err(validation)?;
    if input == output || [input, output].iter().any(|id| **id == left || **id == right) {
        return Err(validation("copy descriptor would shadow a live path or descriptor"));
    }
    let expected: Block = parse_quote!({
        let #input = unsafe { syscalls::openat(AT_FDCWD, #left, O_RDONLY | O_CLOEXEC, 0) };
        if #input < 0 { break #label #input; }
        let #output = unsafe { syscalls::openat(AT_FDCWD, #right, O_WRONLY | O_CREAT | O_EXCL | O_CLOEXEC, 0o600) };
        if #output < 0 {
            unsafe { syscalls::close(#input as U32) };
            break #label #output;
        }
    });
    for (actual, wanted) in [first, guard, second, rollback].into_iter().zip(expected.stmts) {
        if actual.to_token_stream().to_string() != wanted.to_token_stream().to_string() {
            return Err(bad());
        }
    }
    let close = || validation("copy requires output then input cleanup after transfer");
    let last = binder(close_second).ok_or_else(close)?;
    let prior = binder(close_first).ok_or_else(close)?;
    let expected: Block = parse_quote!({
        let #last = unsafe { syscalls::close(#output as U32) };
        let #prior = unsafe { syscalls::close(#input as U32) };
    });
    if last == prior || last == input || [close_second, close_first].into_iter().zip(expected.stmts)
        .any(|(actual, wanted)| actual.to_token_stream().to_string() != wanted.to_token_stream().to_string())
    {
        return Err(close());
    }
    Ok(())
}

/// Recognize only the existing two-path preflight. An exact conversion
/// prototype is necessary but insufficient to admit the continuation.
pub(super) fn check_path_prefix(package: &Package, parameter: &str, source: &str) -> Result<()> {
    let body = syn::parse_str::<Block>(source).map_err(validation)?;
    let [guard, first @ Stmt::Local(local), second, ..] = body.stmts.as_slice() else { return Ok(()) };
    let Some(syn::Expr::Match(branch)) = local.init.as_ref().map(|init| init.expr.as_ref()) else {
        return Ok(());
    };
    let syn::Expr::Call(call) = branch.expr.as_ref() else { return Ok(()) };
    if call.func.to_token_stream().to_string() != quote::quote!(stdlib::cstring_from_bytes).to_string() {
        return Ok(());
    }
    let args = syn::parse_str::<Ident>(parameter).map_err(validation)?;
    let expected: Stmt = parse_quote! { if slice::len(#args) != 2 { return 2; } };
    if guard.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation("pathname conversion requires the two-argument rejection guard"));
    }
    let conversion = changes::pinned_package_requirement(package, "stdlib", "stdlib.cstring_from_bytes")?;
    llmlang_spg::resolve_function_signature(
        &package.manifest, &conversion.function_signature_hash, "(input: ByteSlice) -> CStringResult",
    ).map_err(validation)?;
    if conversion.required_contract_hash != super::owned_c_string::CONTRACT {
        return Err(validation("pathname conversion requires the exact owns_c_string contract"));
    }
    let paths = copy_paths(first, second, &args)?;
    let transfer = body.stmts.get(3).ok_or_else(|| validation("missing copy acquisition"))?;
    copy_acquisition(transfer, &paths)?;
    for (role, signature) in [
        ("syscalls.openat", "(dfd: I32, path: CString, flags: I32, mode: U16) -> I64"),
        ("syscalls.close", "(fd: U32) -> I64"),
    ] {
        let reference = changes::pinned_package_requirement(package, "syscalls", role)?;
        llmlang_spg::resolve_function_signature(
            &package.manifest, &reference.function_signature_hash, signature,
        ).map_err(validation)?;
        if reference.required_contract_hash != llmlang_spg::canonical_ast::file_open_active::EMPTY {
            return Err(validation(format!("copy requires the exact {role} contract")));
        }
    }
    let [left, right] = paths;
    Err(validation(format!(
        "checked pathname inputs {args}[{}] -> {}, {args}[{}] -> {} require owned result cleanup and a checked continuation",
        left.index, left.destination, right.index, right.destination
    )))
}

#[test]
fn checked_path_read_keeps_scope_order_and_error_exit() {
    let original = include_str!("../../examples/0005-syscall-copy/functions.json");
    let rows: Value = serde_json::from_str(original).unwrap();
    let body: Block = syn::parse_str(rows[0]["canonicalBody"].as_str().unwrap()).unwrap();
    let args = parse_quote!(args);
    for (offset, name) in ["source", "destination"].into_iter().enumerate() {
        assert_eq!(path_read(&body.stmts[offset + 1], &args, 2).unwrap(), PathRead {
            destination: name.into(), payload: "path".into(), index: offset as u64, failure: 2,
        });
    }
    let read = |stmt: &str| path_read(&syn::parse_str(stmt).unwrap(), &args, 2);
    let source = "let file = match stdlib::cstring_from_bytes(&args[1]) {
        Ok(bytes) => bytes, Err(_) => return 5, };";
    assert_eq!(read(source).unwrap(), PathRead {
        destination: "file".into(), payload: "bytes".into(), index: 1, failure: 5,
    });
    for (from, to) in [
        ("args[1]", "args[2]"), ("args[1]", "other[1]"), ("&args", "&mut args"),
        ("=> bytes", "=> file"), ("return 5", "return 2147483648"),
        ("let file", "let args"), ("return 5", "continue"), ("stdlib", "other"),
        ("Ok(bytes)", "Ok(bytes) if true"),
    ] {
        assert!(read(&source.replace(from, to)).is_err(), "{to}");
    }
}

#[test]
fn copy_path_preflight_rejects_operand_and_release_drift() {
    let rows: Value = serde_json::from_str(include_str!("../../examples/0005-syscall-copy/functions.json")).unwrap();
    let source = rows[0]["canonicalBody"].as_str().unwrap();
    let check = |source: &str| -> Result<()> {
        let body: Block = syn::parse_str(source).unwrap();
        let paths = copy_paths(&body.stmts[1], &body.stmts[2], &parse_quote!(args))?;
        copy_acquisition(&body.stmts[3], &paths)
    };
    check(source).unwrap();
    check(&source.replace("source", "from_path").replace("destination", "to_path")).unwrap();
    for (before, after) in [
        ("args[1]", "args[0]"), ("Err(_) => return 2", "Err(_) => return 0"),
        ("AT_FDCWD, source", "AT_FDCWD, destination"), ("O_EXCL", "O_TRUNC"),
        ("0o600", "0o666"), ("break 'transfer output;", "break 'transfer input;"),
        ("close(input as U32)", "close(output as U32)"),
        ("close(output as U32)", "close(input as U32)"),
        ("output_closed =", "input ="), ("let input =", "let destination ="),
    ] {
        let changed = source.replacen(before, after, 1);
        assert_ne!(changed, source);
        assert!(check(&changed).is_err(), "{after}");
    }
}
