//! Exact graph admission and lowering for the bootstrap offset emitter.
use super::{native, obligations::ResolvedCall, token_guard, validation, Package, Result};
use llmlang_spg::{
    canonical_ast::PackageCall,
    named_function_text::{NamedFunctionText, OFFSET_EMITTER_SIGNATURE},
    semantic_identity::SemanticFunction,
    FunctionSignature,
};
use serde_json::Value;

pub(super) struct Calls {
    pub direct: [ResolvedCall; 2],
    pub vectors: [PackageCall; 2],
}

pub(super) fn signature(signature: &FunctionSignature) -> bool {
    llmlang_spg::function_signature_text(&signature.typed)
        .is_ok_and(|text| text == OFFSET_EMITTER_SIGNATURE)
}

pub(super) fn check(
    package: &Package,
    signature: &FunctionSignature,
    provided: &str,
    text: &NamedFunctionText,
) -> Result<Calls> {
    let [scanner, decimal] = text.offset_calls(signature).map_err(validation)?;
    let scanner = token_guard::resolve(package, provided, &scanner)?;
    let row = package.tables["functions"]
        .get(&decimal.impl_hash)
        .ok_or_else(|| validation("missing exact bootstrap decimal reader"))?;
    let decimal_signature = package.function_signature(row).map_err(validation)?;
    if !token_guard::is_decimal(&decimal_signature.typed)
        || row["provided_contract_hash"] != decimal.required_contract_hash
        || decimal.required_contract_hash != scanner.required_contract_hash
    {
        return Err(validation(
            "offset emitter requires the exact decimal signature and empty requirement",
        ));
    }
    native::check_direct_target(row)?;
    if token_guard::row_call(package, row)? != scanner {
        return Err(validation(
            "offset emitter and decimal reader must select the same scanner",
        ));
    }
    let decimal = ResolvedCall {
        callee_impl_hash: decimal.impl_hash,
        required_contract_hash: decimal.required_contract_hash,
        binding: None,
    };
    let vectors: [PackageCall; 2] = text
        .package_references
        .clone()
        .try_into()
        .map_err(|_| validation("offset emitter requires exactly two vector references"))?;
    Ok(Calls {
        direct: [scanner, decimal],
        vectors,
    })
}

pub(super) fn row_calls(
    package: &Package,
    row: &Value,
    signature: &FunctionSignature,
) -> Result<Option<Calls>> {
    if !self::signature(signature) || row["named_text"].is_null() {
        return Ok(None);
    }
    let implementation = row["impl_hash"]
        .as_str()
        .ok_or_else(|| validation("missing emitter identity"))?;
    let function = SemanticFunction::from_row(implementation, row).map_err(validation)?;
    let text = function
        .named_text
        .ok_or_else(|| validation("missing named emitter body"))?;
    if !text.has_offset_emitter_shape() {
        return Ok(None);
    }
    check(package, signature, &function.provided_contract_hash, &text).map(Some)
}

pub(super) fn lower(
    signature: &FunctionSignature,
    direct: &[ResolvedCall; 2],
    vectors: &[ResolvedCall; 2],
) -> Result<syn::Block> {
    let input: syn::Ident = syn::parse_str(
        signature.typed["parameters"][0]["name"]
            .as_str()
            .ok_or_else(|| validation("missing offset emitter input"))?,
    )
    .map_err(validation)?;
    let [scan, decimal] = direct
        .each_ref()
        .map(|call| native::source_symbol(&call.callee_impl_hash));
    let [clone, append] = vectors
        .each_ref()
        .map(|call| native::source_symbol(&call.callee_impl_hash));
    // The three arrays own disjoint four-byte layouts. Each decimal call
    // borrows one array exclusively and never takes a view into the vector.
    // The scanner's sentinel stays past the end through every later call.
    // Only the accepted parse reaches the ordered appends to one live owner.
    Ok(syn::parse_quote!({
        let __input = #input;
        let mut __limit = [0_u8; 4];
        let mut __base = [0_u8; 4];
        let mut __stride = [0_u8; 4];
        let mut __at = #scan(__input, 0, b"{")?;
        let mut __guard = 0_u8;
        while __guard < 2 {
            __at = #scan(__input, __at, b"if")?;
            if __guard == 0 {
                __at = #scan(__input, __at, b"index")?;
                __at = #scan(__input, __at, b"<")?;
                __at = #scan(__input, __at, b"0_i32")?;
            } else {
                __at = #decimal(__input, __at, &mut __limit[..])?;
                __at = #scan(__input, __at, b"<")?;
                __at = #scan(__input, __at, b"index")?;
            }
            __at = #scan(__input, __at, b"{")?;
            __at = #scan(__input, __at, b"return")?;
            __at = #scan(__input, __at, b"-")?;
            __at = #scan(__input, __at, b"1_i32")?;
            __at = #scan(__input, __at, b";")?;
            __at = #scan(__input, __at, b"}")?;
            __guard += 1;
        }
        __at = #scan(__input, __at, b"return")?;
        __at = #decimal(__input, __at, &mut __base[..])?;
        __at = #scan(__input, __at, b"+")?;
        __at = #scan(__input, __at, b"index")?;
        __at = #scan(__input, __at, b"*")?;
        __at = #decimal(__input, __at, &mut __stride[..])?;
        __at = #scan(__input, __at, b";")?;
        __at = #scan(__input, __at, b"}")?;
        __at = #scan(__input, __at, b"")?;
        if __at != __input.len() as u64 {
            return Ok(#clone::<u8>(b""));
        }
        let mut __frame = #clone::<u8>(b"LSX\x01p\x00\x00\x00\x00c\x00\x00\x00\x00");
        #append::<u8>(&mut __frame, b"<\x00\x01\x00\x00b\x02\x06\x00\x00");
        #append::<u8>(&mut __frame, b"c\xff\xff\xff\xffr\x04\x00\x00\x00");
        #append::<u8>(&mut __frame, &[b'c', __limit[0], __limit[1], __limit[2], __limit[3]]);
        #append::<u8>(&mut __frame, b"<\x06\x00\x00\x00b\x07\x0b\x00\x00");
        #append::<u8>(&mut __frame, b"c\xff\xff\xff\xffr\x09\x00\x00\x00");
        #append::<u8>(&mut __frame, &[b'c', __base[0], __base[1], __base[2], __base[3]]);
        #append::<u8>(&mut __frame, &[b'c', __stride[0], __stride[1], __stride[2], __stride[3]]);
        #append::<u8>(&mut __frame, b"*\x00\x0c\x00\x00+\x0b\x0d\x00\x00");
        Ok(__frame)
    }))
}
