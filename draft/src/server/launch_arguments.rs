//! Validate and lower the ordinary Linux startup argument dispatch.
use crate::syscall_contracts::DescriptorUse;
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
    // Both dispatch forms read the argument count. A retained declaration
    // owns that path even when its provider is not yet available.
    changes::check_intrinsic_path(package, native::SLICE_LEN)?;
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
    // Direct calls retain the implementation and contract, but no authored
    // alias. Refuse ambiguous exports instead of preferring a familiar name.
    let mut matches = catalog.iter().filter(|(_, binding)| {
        binding.pin.required_contract_hash == call.required_contract_hash
            && binding
                .select(native::LINUX_X86_64, &package.tables["functions"])
                .is_ok_and(|(target, pin)| {
                    target == native::LINUX_X86_64 && pin == call.callee_impl_hash
                })
    });
    let (name, binding) = matches
        .next()
        .ok_or_else(|| validation("missing exact selected run_frame binding"))?;
    if matches.next().is_some() {
        return Err(validation("ambiguous exact selected run_frame binding"));
    }
    let signature = package.tables["functions"][&call.callee_impl_hash]["function_signature_hash"]
        .as_str().ok_or_else(|| validation("missing selected frame signature"))?;
    let key = llmlang_spg::semantic_identity::interface_hash(name, &call.required_contract_hash, signature)
        .map_err(validation)?;
    if binding.associated || binding.pin.name != *name || binding.pin.interface_hash != key {
        return Err(validation("inconsistent selected frame interface"));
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

/// Resolve the qualified operand in the exit-status branch into a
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
    if path.path.segments.len() < 2 {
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
    let declared = llmlang_spg::semantic_identity::UnifiedInterface::from_row(interface, api)
        .map_err(validation)?;
    if package.tables["functions"][&reference.impl_hash]["function_signature_hash"]
        != declared.function_signature_hash
    {
        return Err(validation("frame interface and implementation disagree on signature"));
    }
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
    let length = super::primitive_contracts::sequence_length(parse_quote!(#parameter));
    parse_quote!({
        let #count_name = #length as u64;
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
    let length = super::primitive_contracts::sequence_length(parse_quote!(#parameter));
    parse_quote!({
        let #count_name = #length as u64;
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
    conversion: String,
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
    let Expr::Path(path) = call.func.as_ref() else { return Err(bad()) };
    let callee = &path.path;
    if path.qself.is_some() || callee.leading_colon.is_some() || callee.segments.len() < 2
        || !callee.segments.iter().all(|s| s.arguments.is_none())
    {
        return Err(bad());
    }
    let Some(Expr::Reference(view)) = call.args.first() else { return Err(bad()) };
    let Expr::Index(read) = view.expr.as_ref() else { return Err(bad()) };
    let Expr::Lit(index) = read.index.as_ref() else { return Err(bad()) };
    let syn::Lit::Int(index) = &index.lit else { return Err(bad()) };
    // Check the complete statement, including the actual arm use and
    // lack of extra effects, guard, mutable view, attributes or paths.
    let expected: Stmt = parse_quote! {
        let #name = match #callee(&#parameter[#index]) {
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
        conversion: callee.segments.iter().map(|s| s.ident.to_string()).collect::<Vec<_>>().join("."),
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
    if left.conversion != right.conversion {
        return Err(validation("copy requires the same checked conversion for both arguments"));
    }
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
fn copy_acquisition(
    statement: &Stmt, paths: &[PathRead; 2], open: &syn::Path, close_path: &syn::Path,
) -> Result<()> {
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
        let #input = unsafe { #open(AT_FDCWD, #left, O_RDONLY | O_CLOEXEC, 0) };
        if #input < 0 { break #label #input; }
        let #output = unsafe { #open(AT_FDCWD, #right, O_WRONLY | O_CREAT | O_EXCL | O_CLOEXEC, 0o600) };
        if #output < 0 {
            unsafe { #close_path(#input as U32) };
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
        let #last = unsafe { #close_path(#output as U32) };
        let #prior = unsafe { #close_path(#input as U32) };
    });
    if last == prior || last == input || [close_second, close_first].into_iter().zip(expected.stmts)
        .any(|(actual, wanted)| actual.to_token_stream().to_string() != wanted.to_token_stream().to_string())
    {
        return Err(close());
    }
    Ok(())
}

fn check_conversion(package: &Package, pin: &str, required: &str) -> Result<()> {
    let signature = package.retained_function_signature(pin).map_err(validation)?;
    if required != super::owned_c_string::conversion_contract(package, &signature)? {
        return Err(validation("pathname conversion requires the exact owns_c_string contract"));
    }
    Ok(())
}

/// Recognize only the existing two-path preflight. An exact conversion
/// prototype is necessary but insufficient to admit the continuation.
pub(super) fn check_path_prefix(package: &Package, owner: &str, parameter: &str, source: &str) -> Result<()> {
    let body = syn::parse_str::<Block>(source).map_err(validation)?;
    let [guard, first @ Stmt::Local(local), second, ..] = body.stmts.as_slice() else { return Ok(()) };
    let Some(syn::Expr::Match(branch)) = local.init.as_ref().map(|init| init.expr.as_ref()) else {
        return Ok(());
    };
    let syn::Expr::Call(call) = branch.expr.as_ref() else { return Ok(()) };
    if !matches!(call.args.first(), Some(syn::Expr::Reference(view))
        if matches!(view.expr.as_ref(), syn::Expr::Index(_))) {
        return Ok(());
    }
    changes::check_intrinsic_path(package, native::SLICE_LEN)?;
    let args = syn::parse_str::<Ident>(parameter).map_err(validation)?;
    let expected: Stmt = parse_quote! { if slice::len(#args) != 2 { return 2; } };
    if guard.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation("pathname conversion requires the two-argument rejection guard"));
    }
    let paths = copy_paths(first, second, &args)?;
    let missing = || validation("pathname conversion requires a selected package interface");
    let (conversion, _) = changes::qualified_package_requirement(package, &paths[0].conversion, missing)?
        .ok_or_else(missing)?;
    check_conversion(package, &conversion.function_signature_hash, &conversion.required_contract_hash)?;
    let transfer = body.stmts.get(3).ok_or_else(|| validation("missing copy acquisition"))?;
    let (calls, _) = crate::scalar_source::qualified_calls(source);
    let resolve = |required: DescriptorUse| {
        let path = changes::descriptor_path(&calls, required)?.ok_or_else(missing)?;
        let reference = changes::descriptor_call(package, owner, path, required)?;
        if reference.required_contract_hash != llmlang_spg::canonical_ast::file_open_active::open_contract() {
            return Err(validation(format!("copy requires the exact {path} contract")));
        }
        let role = required.call_role(&reference).map_err(validation)?;
        llmlang_spg::linux_review::path(role).map_err(validation)
    };
    let open = resolve(DescriptorUse::PATH_ALLOCATION)?;
    let release = resolve(DescriptorUse::RELEASE)?;
    copy_acquisition(transfer, &paths, &open, &release)?;
    super::bounded_transfer::copy(package, source, transfer)
}

#[test]
#[ignore = "requires LLMLANG_COMPILER_CATALOG from current_compiler_catalog_e2e.py"]
fn launch_arguments_resolve_frame_by_checked_local_binding() -> Result<()> {
    use llmlang_spg::semantic_identity::interface_hash;
    use serde_json::json;
    use std::collections::BTreeMap;
    let root = std::path::PathBuf::from(std::env::var_os("LLMLANG_COMPILER_CATALOG").unwrap());
    let owner = super::startup_frame::reserved_output::OWNER;
    let mut package = llmlang_spg::load(&root.join("bundle").join(owner), crate::VERSIONS, Default::default())
        .map_err(validation)?;
    let old = format!("{owner}.run_frame");
    let name = format!("{owner}.accept_input");
    let (reference, key) = qualified_frame(&package, &old)?;
    let key = key.to_owned();
    let mut api = package.tables["interfaces"][&key].clone();
    let signature = api["function_signature_hash"].as_str().unwrap().to_owned();
    let contract = &reference.required_contract_hash;
    let new = interface_hash(&name, contract, &signature).map_err(validation)?;
    let source = format!("{{ let mode = 0; if mode == 0 {{ return {owner}::accept_input() as I32; }} 1 }}");
    assert!(resolve_source(&package, &source).is_err());
    api["name"] = json!(name);
    api["interface_hash"] = json!(new);
    package.tables.get_mut("interfaces").unwrap().insert(new.clone(), api);
    for binding in package.tables.get_mut("bindings").unwrap().values_mut() {
        if binding["interface_hash"] == key {
            binding["interface_hash"] = json!(new);
        }
    }
    let resolved = resolve_source(&package, &source)?;
    assert!(resolved.contains(&reference.impl_hash) && resolved.contains(contract));
    assert!(resolve_source(&package, &source.replace("accept_input()", "accept_input(0)")).is_err());
    let call = ResolvedCall {
        callee_impl_hash: reference.impl_hash.clone(),
        required_contract_hash: contract.clone(),
        binding: None,
    };
    let candidate = |label: &str, hash: &str| native::InterfaceBinding {
        associated: false, version: "1".into(),
        pin: native::InterfacePin {
            name: label.into(), interface_hash: hash.into(),
            version_hash: "a".repeat(64), required_contract_hash: contract.clone(),
        },
        implementations: BTreeMap::from([("x86_64".into(), BTreeMap::from([
            ("linux".into(), reference.impl_hash.clone()),
        ]))]),
    };
    let mut catalog = native::Catalog::from([(name.clone(), candidate(&name, &new))]);
    let selected = select_frame(&package, &catalog, call.clone())?;
    assert_eq!(selected.binding.unwrap().interface.name, name);
    catalog.insert(old.clone(), candidate(&old, &key));
    assert!(select_frame(&package, &catalog, call.clone()).is_err());
    catalog.remove(&old);
    catalog.get_mut(&name).unwrap().pin.interface_hash = key;
    assert!(select_frame(&package, &catalog, call).is_err());
    Ok(())
}

#[test]
fn copy_rollback_and_final_cleanup_use_the_same_bound_operation() -> Result<()> {
    let open: syn::Path = parse_quote!(device::obtain);
    let release: syn::Path = parse_quote!(device::retire);
    let paths = ["left", "right"].map(|name| PathRead {
        conversion: "strings.borrow".into(), destination: name.into(),
        payload: "p".into(), index: 0, failure: 1,
    });
    let statement: Stmt = parse_quote! {
        let result = 'copy: {
            let a = unsafe { device::obtain(AT_FDCWD, left, O_RDONLY | O_CLOEXEC, 0) };
            if a < 0 { break 'copy a; }
            let b = unsafe { device::obtain(AT_FDCWD, right, O_WRONLY | O_CREAT | O_EXCL | O_CLOEXEC, 0o600) };
            if b < 0 {
                unsafe { device::retire(a as U32) };
                break 'copy b;
            }
            let second = unsafe { device::retire(b as U32) };
            let first = unsafe { device::retire(a as U32) };
            if second < 0 { break 'copy second; }
            if first < 0 { break 'copy first; }
            0
        };
    };
    copy_acquisition(&statement, &paths, &open, &release)?;
    let source = statement.to_token_stream().to_string();
    for (position, _) in source.match_indices("retire") {
        let mut wrong = source.clone();
        wrong.replace_range(position..position + "retire".len(), "other");
        let changed: Stmt = syn::parse_str(&wrong).map_err(validation)?;
        assert!(copy_acquisition(&changed, &paths, &open, &release).is_err());
    }
    Ok(())
}

#[test]
fn pathname_ownership_tracks_the_retained_conversion_parameter() -> Result<()> {
    let mut package = Package::empty(llmlang_spg::Manifest {
        language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    }).as_unified_profile().unwrap();
    let stage = |package: &mut Package, text: &str| {
        let signature = llmlang_spg::parse_function_signature(&package.manifest, text).unwrap();
        package.stage_function_signature(&signature.typed).unwrap()
    };
    let pin = stage(&mut package, "(octets: ByteSlice) -> CStringResult");
    let required = changes::required_contract::ensures(&package, "owns_c_string(octets)")?;
    check_conversion(&package, &pin, &required)?;
    let stale = changes::required_contract::ensures(&package, "owns_c_string(input)")?;
    assert!(check_conversion(&package, &pin, &stale).is_err());
    for text in ["(octets: U64) -> CStringResult", "(octets: ByteSlice) -> Bool",
                 "(octets: ByteSlice, extra: U8) -> CStringResult"] {
        let wrong = stage(&mut package, text);
        assert!(check_conversion(&package, &wrong, &required).is_err());
    }
    package.tables.get_mut("function_signatures").unwrap().get_mut(&pin).unwrap()
        ["function_signature_content"] = serde_json::json!("(input: ByteSlice) -> CStringResult");
    assert!(check_conversion(&package, &pin, &stale).is_err());
    Ok(())
}

#[test]
fn argument_count_cannot_override_a_retained_call() -> Result<()> {
    use serde_json::json;
    let mut package = Package::empty(llmlang_spg::Manifest {
        language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    }).as_unified_profile().unwrap();
    let contract = changes::apply("router", &mut package, &mut Default::default(), json!([
        {"op":"put_contract", "id":"plain", "rules":[]}
    ]), |_| Ok(Vec::new()))?.identities["plain"].clone();
    let sig = llmlang_spg::parse_function_signature(
        &package.manifest, "(paths: LaunchArgs) -> ExitStatus",
    ).map_err(validation)?;
    for source in [
        "{ if slice::len(paths) != 2 { return 2; } return 0; }",
        "{ let mode: U8 = match slice::len(paths) { 0 => 1, _ => return 2, }; return mode as I32; }",
    ] {
        let text = llmlang_spg::named_function_text::NamedFunctionText::from_launch_arguments(source, &sig)
            .map_err(validation)?;
        let body = text.launch_arguments_body().map_err(validation)?.unwrap();
        let dispatch = EntryDispatch::from_body(&body.body).map_err(validation)?;
        let check = |package: &Package| check_dispatch_contract(package, &contract, &dispatch);
        check(&package)?;
        for name in ["slice.len", "slice::len"] {
            let mut shadowed = package.clone();
            shadowed.tables.get_mut("interfaces").unwrap().insert("prototype".into(), json!({"name":name}));
            assert!(check(&shadowed).is_err());
        }
        let mut imported = package.clone();
        imported.tables.get_mut("imports").unwrap().insert("slice:native_package".into(), json!({
            "library":"slice", "type":"native_package", "version":"ab".repeat(32),
        }));
        assert!(check(&imported).is_err());
    }
    Ok(())
}
