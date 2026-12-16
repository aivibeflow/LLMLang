//! Exact graph admission and lowering for the bootstrap byte emitters.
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
    pub read: bool,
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
    let [scanner, decimal] = text.emitter_calls(signature).map_err(validation)?;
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
            "bootstrap emitter requires the exact decimal signature and empty requirement",
        ));
    }
    native::check_direct_target(row)?;
    if token_guard::row_call(package, row)? != scanner {
        return Err(validation(
            "bootstrap emitter and decimal reader must select the same scanner",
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
        .map_err(|_| validation("bootstrap emitter requires exactly two vector references"))?;
    Ok(Calls {
        direct: [scanner, decimal],
        vectors,
        read: text.is_read_emitter(),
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
        .ok_or_else(|| validation("missing named bootstrap emitter body"))?;
    if !text.has_bootstrap_emitter_shape() {
        return Ok(None);
    }
    check(package, signature, &function.provided_contract_hash, &text).map(Some)
}

pub(super) fn lower(
    signature: &FunctionSignature,
    direct: &[ResolvedCall; 2],
    vectors: &[ResolvedCall; 2],
    read: bool,
) -> Result<syn::Block> {
    let input: syn::Ident = syn::parse_str(
        signature.typed["parameters"][0]["name"]
            .as_str()
            .ok_or_else(|| validation("missing bootstrap emitter input"))?,
    )
    .map_err(validation)?;
    let [scan, decimal] = direct
        .each_ref()
        .map(|call| native::source_symbol(&call.callee_impl_hash));
    let [clone, append] = vectors
        .each_ref()
        .map(|call| native::source_symbol(&call.callee_impl_hash));
    if read {
        let table = llmlang_spg::named_function_text::read_emitter_tokens();
        let table_length = table.len();
        let tokens = table
            .iter()
            .map(|bytes| syn::LitByteStr::new(bytes, proc_macro2::Span::call_site()));
        return Ok(syn::parse_quote!({
            let input = #input;
            let tokens: [&[u8]; #table_length] = [#(&#tokens[..]),*];
            let length = input.len() as u64;
            let mut at = 0_u64;
            let mut token = 0_usize;
            let mut fallback = [0_u8; 4];
            let mut seen_fallback = false;
            while token < tokens.len() {
                let expected = tokens[token];
                if expected == b"<fallback>" {
                    let minus = #scan(input, at, b"-")?;
                    let negative = minus <= length;
                    let start = if negative { minus } else { at };
                    let mut value = [0_u8; 4];
                    at = #decimal(input, start, &mut value[..])?;
                    if negative {
                        let magnitude = i64::from(u32::from_be_bytes(value));
                        value = ((0_i64 - magnitude) as u32).to_be_bytes();
                    }
                    if seen_fallback && fallback != value {
                        return Ok(#clone::<u8>(b""));
                    }
                    fallback = value;
                    seen_fallback = true;
                } else {
                    at = #scan(input, at, expected)?;
                }
                if at > length { return Ok(#clone::<u8>(b"")); }
                token += 1;
            }
            if at != length { return Ok(#clone::<u8>(b"")); }
            let mut frame = #clone::<u8>(b"LSR\x02p\x00\x00\x00\x00p\x01\x00\x00\x00");
            #append::<u8>(&mut frame, &[b'c', fallback[0], fallback[1], fallback[2], fallback[3]]);
            #append::<u8>(&mut frame, b"G\x00\x01\x02\x00");
            Ok(frame)
        }));
    }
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
