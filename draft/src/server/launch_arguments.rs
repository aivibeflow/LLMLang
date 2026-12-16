//! Validate and lower the ordinary Linux startup argument dispatch.
use super::{changes, native, unified_source, validation, Package, Result};
use llmlang_spg::{
    canonical_ast::launch_arguments::{Dispatch, EntryDispatch},
    named_function_text::launch_args_parameter,
};
use proc_macro2::Literal;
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

pub(super) fn checked_row(
    package: &Package,
    row: &Value,
) -> Result<Option<(Ident, EntryDispatch)>> {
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
    check_contract(package, contract)?;
    let body = unified_source::decode_row(package, row)?.body;
    let dispatch = EntryDispatch::from_body(&body).map_err(validation)?;
    Ok(Some((
        syn::parse_str(parameter).map_err(validation)?,
        dispatch,
    )))
}

pub(super) fn lower(parameter: &Ident, entry: &EntryDispatch) -> Block {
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
