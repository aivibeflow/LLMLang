//! Exact bindings, ownership validation and native lowering for hosted UTF-8 compositions.
use super::{
    bounded_byte_append, changes, decimal_text, decimal_write, native, obligations::ResolvedCall,
    validation, Package, Result,
};
use llmlang_spg::{
    canonical_ast::{owned_text::Form, DirectCall, PackageCall},
    named_function_text::{NamedFunctionText, ScalarReference},
    FunctionSignature,
};
use serde_json::{json, Value};

const COPY_CONTRACT: &str = "1d4f04babc457977525fa30308c7038cb04bb395a00c43bb1a670a6099536165";
const PUSH_STR_CONTRACT: &str = "d3ce7cd882347edc8e9e8edde3542f443991975eada82669772ff9dbb67fe2ce";
const PUSH_CHAR_CONTRACT: &str = "9bf74c101e61ea679878f2913c838383f3c2789cafa951f6e97991fd36809325";

pub(super) fn form(row: &Value) -> Option<Form> {
    Form::of_body(&row["canonical_body"])
}

pub(super) fn project(
    package: &Package,
    signature: &FunctionSignature,
    provided: &str,
    source: &str,
    target: native::Target<'_>,
) -> Result<(NamedFunctionText, Value)> {
    let shape = Form::of_signature(signature)
        .filter(|_| target == native::LINUX_X86_64)
        .ok_or_else(|| validation("expected a supported Linux UTF-8 ownership prototype"))?;
    let (original, provider_name, contract) = properties(shape);
    changes::check_exact_function_contract(package, provided)?;
    if provided != original {
        return Err(validation(
            "UTF-8 ownership requires the original public contract",
        ));
    }
    let provider = decimal_write::provider(package, provider_name, contract)?;
    if shape == Form::PushChar {
        if form(provider) != Some(Form::Append) {
            return Err(validation(
                "scalar append requires the exact checked UTF-8 append",
            ));
        }
        checked_row(package, provider)?;
    } else {
        let signature = package
            .function_signature(provider)
            .map_err(validation)?
            .typed;
        if !bounded_byte_append::covers(&signature)
            || bounded_byte_append::row_byte(package, provider, &signature)?.is_some()
        {
            return Err(validation(
                "UTF-8 ownership requires the exact bounded byte-copy append",
            ));
        }
    }
    let trap = (shape != Form::PushChar)
        .then(|| changes::pinned_package_requirement(package, "builtin", "builtin.trap"))
        .transpose()?;
    let reference = DirectCall {
        impl_hash: provider["impl_hash"]
            .as_str()
            .expect("checked exact binding")
            .into(),
        required_contract_hash: contract.into(),
    };
    NamedFunctionText::from_owned_text(source, signature, reference, trap).map_err(validation)
}

fn properties(form: Form) -> (&'static str, &'static str, &'static str) {
    match form {
        Form::Copy => (
            COPY_CONTRACT,
            "stdlib.append_bytes",
            decimal_text::APPEND_CONTRACT,
        ),
        Form::Append => (
            PUSH_STR_CONTRACT,
            "stdlib.append_bytes",
            decimal_text::APPEND_CONTRACT,
        ),
        Form::PushChar => (PUSH_CHAR_CONTRACT, "stdlib.push_str", PUSH_STR_CONTRACT),
    }
}

pub(super) fn checked_row(
    package: &Package,
    row: &Value,
) -> Result<(Form, ResolvedCall, Option<PackageCall>)> {
    let shape = form(row).ok_or_else(|| validation("missing text ownership projection"))?;
    let signature = package.function_signature(row).map_err(validation)?;
    let text: NamedFunctionText = serde_json::from_value(row["named_text"].clone())?;
    let (replayed, body) = project(
        package,
        &signature,
        row["provided_contract_hash"]
            .as_str()
            .ok_or_else(|| validation("missing text ownership contract"))?,
        &text.text,
        llmlang_spg::target_scope(row).map_err(validation)?,
    )?;
    if text != replayed || body != row["canonical_body"] {
        return Err(validation(
            "stored UTF-8 ownership differs from its checked body or exact bindings",
        ));
    }
    let [ScalarReference::RecordDirect { reference, .. }] = text.scalar_references.as_slice()
    else {
        return Err(validation("missing exact UTF-8 ownership call"));
    };
    Ok((
        shape,
        ResolvedCall {
            callee_impl_hash: reference.impl_hash.clone(),
            required_contract_hash: reference.required_contract_hash.clone(),
            binding: None,
        },
        text.package_references.into_iter().next(),
    ))
}

pub(super) fn reference_ir(package: &Package, row: &Value) -> Result<Value> {
    let (_, provider, trap) = checked_row(package, row)?;
    let mut refs = vec![json!({
        "callee_impl_hash":provider.callee_impl_hash, "required_contract_hash":provider.required_contract_hash,
    })];
    if let Some(trap) = trap {
        refs.push(json!({"package_call":trap}));
    }
    Ok(json!(refs))
}

pub(super) fn select(
    package: &Package,
    catalog: &native::Catalog,
    shape: Form,
    call: ResolvedCall,
) -> Result<Vec<ResolvedCall>> {
    let operations: &[&str] = match shape {
        Form::Copy => &[
            "text::bytes",
            "allocation::values",
            "allocation::into_utf8",
            "slice::len",
        ],
        Form::Append => &[
            "text::bytes",
            "text::take_bytes",
            "allocation::reserve",
            "allocation::into_utf8",
            "slice::len",
        ],
        Form::PushChar => &["text::encode_scalar"],
    };
    if !operations.iter().all(|op| {
        native::collection_operation_is_intrinsic(op, &package.manifest.language_version, catalog)
    }) {
        return Err(validation(
            "UTF-8 ownership requires the exact intrinsic operations",
        ));
    }
    decimal_write::select_named_bindings(package, catalog, [call], [properties(shape).1])
}

pub(super) fn lower(
    package: &Package,
    row: &Value,
    bindings: &native::CallBindings,
) -> Result<(syn::Block, Vec<ResolvedCall>)> {
    let (shape, call, trap) = checked_row(package, row)?;
    let caller = row["impl_hash"]
        .as_str()
        .ok_or_else(|| validation("missing UTF-8 ownership identity"))?;
    let catalog = bindings
        .interfaces
        .get(caller)
        .ok_or_else(|| validation("missing UTF-8 ownership binding catalog"))?;
    let mut resolved = select(package, catalog, shape, call)?;
    let provider = native::source_symbol(&resolved[0].callee_impl_hash);
    let signature = package.function_signature(row).map_err(validation)?;
    let parameter = |index: usize| -> Result<syn::Ident> {
        syn::parse_str(
            signature.typed["parameters"][index]["name"]
                .as_str()
                .ok_or_else(|| validation("missing UTF-8 ownership parameter"))?,
        )
        .map_err(validation)
    };
    let value = parameter(0)?;
    let body = if let Some(trap) = trap {
        let linked = decimal_text::linked_trap(package, bindings, caller, &trap)?;
        let abort = native::source_symbol(&linked.callee_impl_hash);
        resolved.push(linked);
        if shape == Form::Copy {
            syn::parse_quote!({
                let __bytes = llmlang_text_bytes(#value);
                let mut __owner = llmlang_allocate_values_or_abort(__bytes.len());
                if !matches!(#provider(&mut __owner, __bytes), core::result::Result::Ok(true)) { #abort(); }
                match llmlang_allocation_into_utf8(__owner) { core::result::Result::Ok(text) => core::result::Result::Ok(text), core::result::Result::Err(_) => #abort() }
            })
        } else {
            let other = parameter(1)?;
            syn::parse_quote!({
                let (__target, __suffix) = (#value, #other);
                let __bytes = llmlang_text_bytes(__suffix);
                let mut __owner = llmlang_text_take_bytes(__target);
                llmlang_allocation_reserve(&mut __owner, __bytes.len());
                if !matches!(#provider(&mut __owner, __bytes), core::result::Result::Ok(true)) { #abort(); }
                *__target = match llmlang_allocation_into_utf8(__owner) { core::result::Result::Ok(text) => text, core::result::Result::Err(_) => #abort() };
                core::result::Result::Ok(())
            })
        }
    } else {
        let other = parameter(1)?;
        syn::parse_quote!({
            let (__target, __scalar) = (#value, #other);
            let mut __buffer = [0u8; 4];
            let __encoded = llmlang_text_encode_scalar(__scalar, &mut __buffer);
            #provider(__target, __encoded)
        })
    };
    Ok((body, resolved))
}
