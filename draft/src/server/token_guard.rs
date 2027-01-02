//! Admission and native lowering of closed bootstrap token consumers.
use super::{changes, native, obligations::ResolvedCall, validation, Package, Result};
use llmlang_spg::{
    canonical_ast::DirectCall,
    named_function_text::NamedFunctionText,
    semantic_identity::SemanticFunction,
};
use serde_json::Value;

pub(super) fn is_decimal(signature: &Value) -> bool {
    signature["result"] == "USize" && signature["parameters"].as_array().is_some_and(|parameters| {
        matches!(parameters.as_slice(), [input, start, output]
            if input["type"] == "ByteSlice" && start["type"] == "USize" && output["type"] == "&mut [U8]")
    })
}

pub(super) fn covers(signature: &Value) -> bool {
    is_decimal(signature) || (signature["result"] == "Bool"
        && signature["parameters"].as_array().is_some_and(|parameters| {
            matches!(parameters.as_slice(), [input, output]
                if input["type"] == "ByteSlice" && output["type"] == "&mut [U8]")
        }))
}

pub(super) fn is_binary_helper(signature: &Value) -> bool {
    signature["result"] == "U8" && signature["parameters"].as_array().is_some_and(|parameters| {
        matches!(parameters.as_slice(), [input] if input["type"] == "ByteSlice")
            || matches!(parameters.as_slice(), [input, start]
                if input["type"] == "ByteSlice" && start["type"] == "USize")
    })
}

/// Match the signature of the compiler's three-byte operand writer.
pub(super) fn is_call_operands(signature: &Value) -> bool {
    signature["result"] == "Bool" && signature["parameters"].as_array().is_some_and(|parameters| {
        matches!(parameters.as_slice(), [input, implementation, contract, output]
            if [input, implementation, contract].iter().all(|parameter| parameter["type"] == "ByteSlice")
                && output["type"] == "&mut [U8]")
    })
}

/// Resolve the exact named scan, quote and operator bodies for the writer.
pub(super) fn resolve_call_operands(
    package: &Package, provided: &str, [scan, quote, operator]: [DirectCall; 3],
) -> Result<[ResolvedCall; 3]> {
    let binary = resolve_binary(package, provided, &scan, Some(operator))?;
    let quote_row = package.tables["functions"].get(&quote.impl_hash)
        .ok_or_else(|| validation("missing exact bootstrap quoted-pin provider"))?;
    native::check_direct_target(quote_row)?;
    if quote.required_contract_hash != binary.scanner.required_contract_hash
        || quote_row["provided_contract_hash"] != quote.required_contract_hash
        || quoted_call(package, quote_row)? != Some(binary.scanner.clone())
    {
        return Err(validation("bootstrap quoted-pin provider requires the same exact scanner and empty contract"));
    }
    Ok([binary.scanner, ResolvedCall {
        callee_impl_hash: quote.impl_hash,
        required_contract_hash: quote.required_contract_hash,
        binding: None,
    }, binary.operator.expect("selected operator")])
}

/// Recheck the stored body before using the writer's calls or emitting code.
pub(super) fn checked_call_operands(package: &Package, row: &Value) -> Result<Option<[ResolvedCall; 3]>> {
    let signature = package.function_signature(row).map_err(validation)?;
    if !is_call_operands(&signature.typed) {
        return Ok(None);
    }
    let function = SemanticFunction::from_row(row["impl_hash"].as_str()
        .ok_or_else(|| validation("missing bootstrap call operand writer identity"))?, row).map_err(validation)?;
    let text = function.named_text.ok_or_else(|| validation("missing named bootstrap call operand writer"))?;
    let (body, references) = text.call_operands(&signature).map_err(validation)?;
    if super::unified_source::decode_row(package, row)? != body {
        return Err(validation("bootstrap call operand writer text changes its canonical body"));
    }
    resolve_call_operands(package, &function.provided_contract_hash, references).map(Some)
}

/// Emit the checked writer. The length guard and two iterations account
/// for both indexed writes in the loop and the last write at slot two.
pub(super) fn lower_call_operands(signature: &Value, calls: &[ResolvedCall; 3]) -> Result<syn::Block> {
    let parameters = signature["parameters"].as_array().ok_or_else(|| validation("missing operand parameters"))?;
    let names = parameters.iter().map(|parameter| {
        syn::parse_str::<syn::Ident>(parameter["name"].as_str()
            .ok_or_else(|| validation("missing bootstrap call operand parameter name"))?).map_err(validation)
    }).collect::<Result<Vec<_>>>()?;
    let [source, implementation, contract, result] = names.as_slice() else {
        return Err(validation("expected four bootstrap call operand parameters"));
    };
    let [scan, quoted, operator] = calls.each_ref().map(|call| native::source_symbol(&call.callee_impl_hash));
    Ok(syn::parse_quote!({
        let (__source, __implementation, __contract, __result) = (#source, #implementation, #contract, #result);
        let __length = __source.len() as u64;
        if __result.len() != 3 { return Ok(false); }
        let mut __at = #scan(__source, 0, b"{")?;
        __at = #scan(__source, __at, b"let")?;
        __at = #scan(__source, __at, b"delta")?;
        __at = #scan(__source, __at, b"=")?;
        __at = #scan(__source, __at, b"call")?;
        __at = #scan(__source, __at, b"(")?;
        __at = #quoted(__source, __at, __implementation)?;
        __at = #scan(__source, __at, b",")?;
        __at = #quoted(__source, __at, __contract)?;
        __at = #scan(__source, __at, b",")?;
        let mut __argument = 0;
        while __argument < 2 {
            let __left = #scan(__source, __at, b"left")?;
            if __left <= __length {
                __result[__argument] = 0;
                __at = __left;
            } else {
                __result[__argument] = 1;
                __at = #scan(__source, __at, b"right")?;
            }
            let __delimiter = if __argument == 0 { b"," } else { b")" };
            __at = #scan(__source, __at, __delimiter)?;
            __argument += 1;
        }
        __at = #scan(__source, __at, b";")?;
        __at = #scan(__source, __at, b"return")?;
        __at = #scan(__source, __at, b"delta")?;
        let __op = #operator(__source, __at)?;
        __result[2] = __op;
        __at = #scan(__source, __at, &[__op])?;
        __at = #scan(__source, __at, b"1_i32")?;
        __at = #scan(__source, __at, b";")?;
        __at = #scan(__source, __at, b"}")?;
        __at = #scan(__source, __at, b"")?;
        Ok(__op != 0 && __at == __length)
    }))
}

pub(super) struct BinaryCalls {
    scanner: ResolvedCall,
    operator: Option<ResolvedCall>,
}

impl BinaryCalls {
    pub(super) fn references(self) -> impl Iterator<Item = ResolvedCall> {
        std::iter::once(self.scanner).chain(self.operator)
    }
}

pub(super) fn resolve_binary(
    package: &Package, provided: &str, scanner: &DirectCall, operator: Option<DirectCall>,
) -> Result<BinaryCalls> {
    let scan = resolve(package, provided, scanner)?;
    let operator = operator.map(|reference| -> Result<ResolvedCall> {
        let row = package.tables["functions"].get(&reference.impl_hash)
            .ok_or_else(|| validation("missing exact bootstrap operator provider"))?;
        native::check_direct_target(row)?;
        if reference.required_contract_hash != scan.required_contract_hash
            || row["provided_contract_hash"] != reference.required_contract_hash
        {
            return Err(validation("bootstrap operator requires the exact empty contract"));
        }
        let signature = package.function_signature(row).map_err(validation)?;
        let function = SemanticFunction::from_row(&reference.impl_hash, row).map_err(validation)?;
        let text = function.named_text.ok_or_else(|| validation("expected a named bootstrap operator provider"))?;
        let (envelope, used_scanner, nested) = text.binary_helper(&signature).map_err(validation)?;
        if nested.is_some() || &used_scanner != scanner
            || super::unified_source::decode_row(package, row)? != envelope
        {
            return Err(validation("bootstrap operator requires the same exact scanner and its checked body"));
        }
        Ok(ResolvedCall {
            callee_impl_hash: reference.impl_hash,
            required_contract_hash: reference.required_contract_hash,
            binding: None,
        })
    }).transpose()?;
    Ok(BinaryCalls { scanner: scan, operator })
}

pub(super) fn checked_binary(package: &Package, row: &Value) -> Result<Option<BinaryCalls>> {
    if row["named_text"].is_null() {
        return Ok(None);
    }
    let signature = package.function_signature(row).map_err(validation)?;
    if !is_binary_helper(&signature.typed) {
        return Ok(None);
    }
    let text: NamedFunctionText = serde_json::from_value(row["named_text"].clone()).map_err(validation)?;
    let (body, scanner, operator) = text.binary_helper(&signature).map_err(validation)?;
    if super::unified_source::decode_row(package, row)? != body {
        return Err(validation("bootstrap binary helper text changes its canonical body"));
    }
    let provided = row["provided_contract_hash"].as_str()
        .ok_or_else(|| validation("missing bootstrap binary helper contract"))?;
    resolve_binary(package, provided, &scanner, operator).map(Some)
}

pub(super) fn lower_binary(signature: &Value, calls: &BinaryCalls) -> Result<syn::Block> {
    let parameter = |index: usize| {
        syn::parse_str::<syn::Ident>(signature["parameters"][index]["name"].as_str()
            .ok_or_else(|| validation("missing bootstrap binary helper parameter"))?).map_err(validation)
    };
    let input = parameter(0)?;
    let scan = native::source_symbol(&calls.scanner.callee_impl_hash);
    if let Some(operator) = &calls.operator {
        let choose = native::source_symbol(&operator.callee_impl_hash);
        // Only shared slices (including a one-byte local) reach the scanner.
        // Keep the eight calls in source order through the final whitespace scan.
        return Ok(syn::parse_quote!({
            let __source = #input;
            let mut __at = #scan(__source, 0, b"{")?;
            __at = #scan(__source, __at, b"return")?;
            __at = #scan(__source, __at, b"left")?;
            let __op = #choose(__source, __at)?;
            __at = #scan(__source, __at, &[__op])?;
            __at = #scan(__source, __at, b"right")?;
            __at = #scan(__source, __at, b";")?;
            __at = #scan(__source, __at, b"}")?;
            __at = #scan(__source, __at, b"")?;
            Ok(if __at == __source.len() as u64 { __op } else { 0 })
        }));
    }
    let start = parameter(1)?;
    Ok(syn::parse_quote!({
        let (__source, __start) = (#input, #start);
        let __length = __source.len() as u64;
        Ok(if #scan(__source, __start, b"+")? <= __length { b'+' }
            else if #scan(__source, __start, b"-")? <= __length { b'-' }
            else if #scan(__source, __start, b"*")? <= __length { b'*' }
            else { 0 })
    }))
}

pub(super) fn resolve(
    package: &Package,
    provided: &str,
    reference: &DirectCall,
) -> Result<ResolvedCall> {
    resolve_for(package, provided, reference, ("", ""))
}

pub(super) fn resolve_for(
    package: &Package,
    provided: &str,
    reference: &DirectCall,
    caller: (&str, &str),
) -> Result<ResolvedCall> {
    let empty = changes::contract_identity(
        &package.manifest, "function", &Value::Null, std::iter::empty(),
    )?;
    if provided != empty || reference.required_contract_hash != empty {
        return Err(validation("bootstrap token consumers require exact empty caller and scanner contracts"));
    }
    let row = package.tables["functions"].get(&reference.impl_hash)
        .ok_or_else(|| validation("missing exact bootstrap token scanner"))?;
    let target = SemanticFunction::from_row(&reference.impl_hash, row).map_err(validation)?;
    let signature = package.function_signature(row).map_err(validation)?;
    if target.named_text.is_none() || !super::guarded_byte_read::is_token_scan(&signature.typed) {
        return Err(validation("the specified provider is not the named bootstrap token scanner"));
    }
    if llmlang_spg::source_member(caller.0, caller.1) {
        if (target.arch.as_str(), target.os.as_str()) != caller || target.provided_contract_hash != empty {
            return Err(validation("expected exact same-member source scanner and contract"));
        }
    } else {
        native::check_direct_target(row)?;
    }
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
    let implementation = row["impl_hash"].as_str().ok_or_else(|| validation("missing token consumer identity"))?;
    let function = SemanticFunction::from_row(implementation, row).map_err(validation)?;
    let text: NamedFunctionText = function.named_text.ok_or_else(|| validation("missing named token consumer body"))?;
    let signature = package.function_signature(row).map_err(validation)?;
    let (envelope, reference) = text.token_consumer(&signature).map_err(validation)?;
    if super::unified_source::decode_row(package, row)? != envelope {
        return Err(validation("token consumer text changes its canonical body"));
    }
    Ok(reference)
}

pub(super) fn row_call(package: &Package, row: &Value) -> Result<ResolvedCall> {
    let reference = exact_reference(package, row)?;
    let provided = row["provided_contract_hash"].as_str()
        .ok_or_else(|| validation("missing token consumer provided contract"))?;
    resolve_for(package, provided, &reference, llmlang_spg::target_scope(row).map_err(validation)?)
}

/// Reconstruct only admitted source scanner consumers. Keep native
/// quoted-pin selection independent from exclusive output writers.
pub(super) fn source_scanner_call(package: &Package, row: &Value) -> Result<Option<ResolvedCall>> {
    if !row["named_text"].is_null() {
        let text: NamedFunctionText = serde_json::from_value(row["named_text"].clone()).map_err(validation)?;
        if text.is_stored_token_guard() || text.is_token_decimal() {
            return row_call(package, row).map(Some);
        }
    }
    quoted_call(package, row)
}

pub(super) fn quoted_call(package: &Package, row: &Value) -> Result<Option<ResolvedCall>> {
    if row["named_text"].is_null() {
        return Ok(None);
    }
    let signature = package.function_signature(row).map_err(validation)?;
    if !super::guarded_byte_read::is_token_scan(&signature.typed) {
        return Ok(None);
    }
    let text: NamedFunctionText = serde_json::from_value(row["named_text"].clone()).map_err(validation)?;
    if !text.is_quoted_pin() {
        return Ok(None);
    }
    row_call(package, row).map(Some)
}

pub(super) fn lower_quoted(signature: &Value, call: &ResolvedCall) -> Result<syn::Block> {
    let parameter = |index: usize| {
        syn::parse_str::<syn::Ident>(signature["parameters"][index]["name"].as_str()
            .ok_or_else(|| validation("missing quoted pin parameter"))?).map_err(validation)
    };
    let (input, start, expected) = (parameter(0)?, parameter(1)?, parameter(2)?);
    let scan = native::source_symbol(&call.callee_impl_hash);
    // The remaining length establishes both endpoints before either
    // indexing or borrowing the immutable input window.
    Ok(syn::parse_quote!({
        let (__input, __start, __expected) = (#input, #start, #expected);
        let __length = __input.len() as u64;
        let __at = #scan(__input, __start, b"\"")?;
        if __at > __length || __length - __at < 65
            || __input[(__at + 64) as usize] != b'"'
            || &__input[__at as usize..(__at + 64) as usize] != __expected
        {
            return Ok(__length + 1);
        }
        Ok(__at + 65)
    }))
}

pub(super) fn lower(signature: &Value, call: &ResolvedCall, row: &Value) -> Result<syn::Block> {
    let parameter = |index: usize| {
        syn::parse_str::<syn::Ident>(signature["parameters"][index]["name"].as_str()
            .ok_or_else(|| validation("missing token consumer parameter"))?).map_err(validation)
    };
    let input = parameter(0)?;
    if is_decimal(signature) {
        return Ok(lower_decimal(input, parameter(1)?, parameter(2)?, call));
    }
    let result = parameter(1)?;
    let scan = native::source_symbol(&call.callee_impl_hash);
    // The mutable loan has length four past the early return. Both counted
    // loops advance the same counter exactly once on each continuing path.
    // Each branch writes its current slot, and no scanner argument borrows
    // the exclusive destination. The second loop starts at two.
    let text: NamedFunctionText = serde_json::from_value(row["named_text"].clone()).map_err(validation)?;
    // row_call has already reconstructed and compared the exact AST. Retain
    // the legacy lowering byte-for-byte for existing named guards.
    let stored = text.is_stored_token_guard();
    let open = stored.then(|| quote::quote! {
        let __open = #scan(__source, __at, b"(")?;
        if __open <= __length { __at = __open; }
    });
    let close = stored.then(|| quote::quote! {
        if __slot == 1 && __open <= __length { __at = #scan(__source, __at, b")")?; }
    });
    let (zero, one) = if stored {
        (quote::quote!(if __open <= __length { &b"0i32"[..] } else { &b"0_i32"[..] }),
         quote::quote!(if __open <= __length { &b"1i32"[..] } else { &b"1_i32"[..] }))
    } else {
        (quote::quote!(b"0_i32"), quote::quote!(b"1_i32"))
    };
    Ok(syn::parse_quote!({
        let (__source, __result) = (#input, #result);
        if __result.len() != 4 { return Ok(false); }
        let __length = __source.len() as u64;
        let mut __at = #scan(__source, 0, b"{")?;
        __at = #scan(__source, __at, b"if")?;
        #open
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
            #close
            let __delimiter = if __slot == 0 { &b"<"[..] } else { &b"{"[..] };
            __at = #scan(__source, __at, __delimiter)?;
            __slot += 1;
        }
        while __slot < 4 {
            __at = #scan(__source, __at, b"return")?;
            let __on_zero = #scan(__source, __at, #zero)?;
            if __on_zero <= __length {
                __result[__slot] = 0;
                __at = __on_zero;
            } else {
                __result[__slot] = 1;
                __at = #scan(__source, __at, #one)?;
            }
            __at = #scan(__source, __at, b";")?;
            __at = #scan(__source, __at, b"}")?;
            __slot += 1;
        }
        Ok(#scan(__source, __at, b"")? == __length)
    }))
}


fn lower_decimal(input: syn::Ident, start: syn::Ident, result: syn::Ident, call: &ResolvedCall) -> syn::Block {
    let scan = native::source_symbol(&call.callee_impl_hash);
    // Both scanner calls receive only shared input. The length check keeps
    // the four writes in bounds, and every rejection precedes the writes.
    // Each continuing digit iteration starts with value <= i32::MAX, so
    // multiplying by ten and adding a digit fits U64 before the next check.
    syn::parse_quote!({
        let (__input, __start, __result) = (#input, #start, #result);
        let __length = __input.len() as u64;
        if __result.len() != 4 { return Ok(__length + 1); }
        let __first = #scan(__input, __start, b"")?;
        let mut __at = __first;
        let mut __value = 0_u64;
        while __at < __length {
            let __byte = __input[__at as usize];
            if __byte < b'0' || __byte > b'9' { break; }
            __value = __value * 10 + u64::from(__byte - b'0');
            if __value > 2_147_483_647 { return Ok(__length + 1); }
            __at += 1;
        }
        if __at == __first || (__at - __first > 1 && __input[__first as usize] == b'0') {
            return Ok(__length + 1);
        }
        let __end = #scan(__input, __at, b"_i32")?;
        if __end > __length || __end != __at + 4 { return Ok(__length + 1); }
        __result[0] = (__value >> 24) as u8;
        __result[1] = (__value >> 16) as u8;
        __result[2] = (__value >> 8) as u8;
        __result[3] = __value as u8;
        Ok(__end)
    })
}
