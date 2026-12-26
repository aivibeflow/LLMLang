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
