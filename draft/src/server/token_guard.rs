//! Admission and native lowering of the four-byte bootstrap operand guard.
use super::{changes, native, obligations::ResolvedCall, validation, Package, Result};
use llmlang_spg::{
    canonical_ast::DirectCall,
    named_function_text::{token_guard_body, NamedFunctionText},
    semantic_identity::SemanticFunction,
};
use serde_json::Value;

pub(super) fn covers(signature: &Value) -> bool {
    signature["result"] == "Bool" && signature["parameters"].as_array().is_some_and(|parameters| {
        matches!(parameters.as_slice(), [input, output]
            if input["type"] == "ByteSlice" && output["type"] == "&mut [U8]")
    })
}

pub(super) fn resolve(
    package: &Package,
    provided: &str,
    reference: &DirectCall,
) -> Result<ResolvedCall> {
    let empty = changes::contract_identity(
        &package.manifest, "function", &Value::Null, std::iter::empty(),
    )?;
    if provided != empty || reference.required_contract_hash != empty {
        return Err(validation("the bootstrap operand guard requires exact empty caller and scanner contracts"));
    }
    let row = package.tables["functions"].get(&reference.impl_hash)
        .ok_or_else(|| validation("missing exact bootstrap token scanner"))?;
    let target = SemanticFunction::from_row(&reference.impl_hash, row).map_err(validation)?;
    let signature = package.function_signature(row).map_err(validation)?;
    if target.named_text.is_none() || !super::guarded_byte_read::is_token_scan(&signature.typed) {
        return Err(validation("the specified provider is not the named bootstrap token scanner"));
    }
    native::check_direct_target(row)?;
    super::guarded_byte_read::checked_lowering(
        package, &target.provided_contract_hash, &signature.typed,
        &super::unified_source::decode_row(package, row)?.body,
    )?;
    Ok(ResolvedCall {
        callee_impl_hash: reference.impl_hash.clone(),
        required_contract_hash: empty,
        binding: None,
    })
}

fn exact_reference(package: &Package, row: &Value) -> Result<DirectCall> {
    let implementation = row["impl_hash"].as_str().ok_or_else(|| validation("missing guard identity"))?;
    let function = SemanticFunction::from_row(implementation, row).map_err(validation)?;
    let text: NamedFunctionText = function.named_text.ok_or_else(|| validation("missing named guard body"))?;
    let reference = text.token_guard_reference().map_err(validation)?;
    if super::unified_source::decode_row(package, row)?.body != token_guard_body(reference.clone()) {
        return Err(validation("guard text changes the canonical operand parser"));
    }
    Ok(reference)
}

pub(super) fn row_call(package: &Package, row: &Value) -> Result<ResolvedCall> {
    let reference = exact_reference(package, row)?;
    let provided = row["provided_contract_hash"].as_str()
        .ok_or_else(|| validation("missing guard provided contract"))?;
    resolve(package, provided, &reference)
}

pub(super) fn lower(signature: &Value, call: &ResolvedCall) -> Result<syn::Block> {
    let parameter = |index: usize| {
        syn::parse_str::<syn::Ident>(signature["parameters"][index]["name"].as_str()
            .ok_or_else(|| validation("missing operand guard parameter"))?).map_err(validation)
    };
    let input = parameter(0)?;
    let result = parameter(1)?;
    let scan = native::source_symbol(&call.callee_impl_hash);
    // The mutable loan has length four past the early return. Both counted
    // loops advance the same counter exactly once on each continuing path.
    // Each branch writes its current slot, and no scanner argument borrows
    // the exclusive destination. The second loop starts at two.
    Ok(syn::parse_quote!({
        let (__source, __result) = (#input, #result);
        if __result.len() != 4 { return Ok(false); }
        let __length = __source.len() as u64;
        let mut __at = #scan(__source, 0, b"{")?;
        __at = #scan(__source, __at, b"if")?;
        let mut __slot = 0;
        while __slot < 2 {
            let __on_length = #scan(__source, __at, b"length")?;
            if __on_length <= __length {
                __result[__slot] = 0;
                __at = __on_length;
            } else {
                __result[__slot] = 1;
                __at = #scan(__source, __at, b"capacity")?;
            }
            let __delimiter = if __slot == 0 { &b"<"[..] } else { &b"{"[..] };
            __at = #scan(__source, __at, __delimiter)?;
            __slot += 1;
        }
        while __slot < 4 {
            __at = #scan(__source, __at, b"return")?;
            let __on_zero = #scan(__source, __at, b"0_i32")?;
            if __on_zero <= __length {
                __result[__slot] = 0;
                __at = __on_zero;
            } else {
                __result[__slot] = 1;
                __at = #scan(__source, __at, b"1_i32")?;
            }
            __at = #scan(__source, __at, b";")?;
            __at = #scan(__source, __at, b"}")?;
            __slot += 1;
        }
        Ok(#scan(__source, __at, b"")? == __length)
    }))
}
