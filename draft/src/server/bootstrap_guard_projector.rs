//! Exact dependency and native lowering for the shipped guarded projector.
use super::{
    bootstrap_byte_emitter::{self, Emitter},
    bootstrap_row_projector, guarded_byte_read, native,
    obligations::ResolvedCall,
    unified_source, validation, Package, Result,
};
use llmlang_spg::{
    canonical_ast::{
        guard_projector::{GuardRewrite, END, FIRST, REWRITE_SIGNATURE, SECOND, SLOTS, START},
        DirectCall,
    },
    semantic_identity::SemanticFunction,
    FunctionSignature,
};
use serde_json::Value;

pub(super) fn is_dispatch(row: &Value) -> Result<bool> {
    if row["named_text"].is_null() {
        return Ok(false);
    }
    let implementation = row["impl_hash"]
        .as_str()
        .ok_or_else(|| validation("missing implementation identity"))?;
    let function = SemanticFunction::from_row(implementation, row).map_err(validation)?;
    let Some(text) = function.named_text else {
        return Ok(false);
    };
    Ok(text.has_bootstrap_emitter_shape()
        && (text.guard_dispatch_calls().map_err(validation)?.is_some()
            || text.command_dispatch_calls().map_err(validation)?.is_some()))
}

pub(super) fn resolve(
    package: &Package,
    provided: &str,
    refs: [DirectCall; 2],
) -> Result<[ResolvedCall; 2]> {
    let row = |reference: &DirectCall| {
        package.tables["functions"]
            .get(&reference.impl_hash)
            .filter(|row| {
                row["provided_contract_hash"] == provided
                    && reference.required_contract_hash == provided
            })
            .ok_or_else(|| validation("missing exact guard-projector provider or contract"))
    };
    let [reader, rewrite] = &refs;
    let reader_row = row(reader)?;
    native::check_direct_target(reader_row)?;
    let signature = package.function_signature(reader_row).map_err(validation)?;
    if !guarded_byte_read::is_field_end(&signature.typed) {
        return Err(validation(
            "guard dispatcher requires the bounded little-endian field reader",
        ));
    }
    guarded_byte_read::checked_lowering(
        package,
        provided,
        &signature.typed,
        &unified_source::decode_row(package, reader_row)?.body,
    )?;

    let rewrite_row = row(rewrite)?;
    let signature = package
        .function_signature(rewrite_row)
        .map_err(validation)?;
    if llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?
        != REWRITE_SIGNATURE
        || !matches!(bootstrap_byte_emitter::row_calls(package, rewrite_row, &signature)?, Some(calls) if matches!(calls.emitter, Emitter::GuardRewrite(_)))
    {
        return Err(validation(
            "guard dispatcher requires the checked tuple-match projector",
        ));
    }
    if llmlang_spg::target_scope(rewrite_row).map_err(validation)? != native::LINUX_X86_64 {
        return Err(validation(
            "guard dispatcher requires the Linux x86-64 guard projector",
        ));
    }
    Ok(refs.map(|reference| ResolvedCall {
        callee_impl_hash: reference.impl_hash,
        required_contract_hash: reference.required_contract_hash,
        binding: None,
    }))
}

fn parameters(signature: &FunctionSignature) -> Result<[syn::Ident; 5]> {
    let params = signature.typed["parameters"]
        .as_array()
        .ok_or_else(|| validation("missing guard-projector parameters"))?;
    params
        .iter()
        .map(|parameter| {
            let name = parameter["name"]
                .as_str()
                .ok_or_else(|| validation("missing guard-projector parameter name"))?;
            syn::parse_str(name).map_err(validation)
        })
        .collect::<Result<Vec<_>>>()?
        .try_into()
        .map_err(|_| validation("invalid guard-projector arity"))
}

pub(super) fn lower_dispatch(
    signature: &FunctionSignature,
    direct: &[ResolvedCall; 2],
    clone: &ResolvedCall,
) -> Result<syn::Block> {
    let [input, implementation, contract, signature, links] = parameters(signature)?;
    let [field, rewrite] = direct
        .each_ref()
        .map(|call| native::source_symbol(&call.callee_impl_hash));
    let clone = native::source_symbol(&clone.callee_impl_hash);
    let scan = bootstrap_row_projector::scan_fields(&field, &clone);
    Ok(syn::parse_quote!({
        let (input, implementation, contract, signature, links) = (#input, #implementation, #contract, #signature, #links);
        let source_mode = 3_u8;
        #scan
        #rewrite(body, source_signature, implementation, signature, links)
    }))
}

pub(super) fn lower_rewrite(
    signature: &FunctionSignature,
    rewrite: &GuardRewrite,
    vectors: &[ResolvedCall; 2],
) -> Result<syn::Block> {
    let [input, source_signature, implementation, signature, links] = parameters(signature)?;
    let [clone, append] = vectors
        .each_ref()
        .map(|call| native::source_symbol(&call.callee_impl_hash));
    let literal = |bytes: &[u8]| syn::LitByteStr::new(bytes, proc_macro2::Span::call_site());
    let expected_links = literal(&rewrite.links);
    let expected_implementation = literal(&rewrite.implementation);
    let expected_signature = literal(&rewrite.signature);
    let expected_source_signature = literal(&rewrite.source_signature);
    let expected_input = literal(&rewrite.input);
    let header = literal(&rewrite.header);
    let prologue = literal(&rewrite.prologue);
    let epilogue = literal(&rewrite.epilogue);
    let operands = rewrite.operands.iter().map(|item| literal(item));
    let replacements = rewrite.replacements.iter().map(|item| literal(item));
    Ok(syn::parse_quote!({
        let (source, source_signature, implementation, signature, links) = (#input, #source_signature, #implementation, #signature, #links);
        if links != #expected_links { return Ok(#clone::<u8>(b"")); }
        let (header, is_guard) = match implementation {
            #expected_implementation => {
                if signature != #expected_signature || source_signature != #expected_source_signature || source != #expected_input {
                    return Ok(#clone::<u8>(b""));
                }
                (& #header[..], true)
            }
            _ => return Ok(#clone::<u8>(b"")),
        };
        let mut output = #clone::<u8>(header);
        let (mut first, mut second, mut last) = (0, 0, source.len());
        if is_guard {
            (first, second, last) = (#FIRST, #SECOND, #END);
            #append::<u8>(&mut output, #prologue);
        }
        let operands: [&[u8]; #SLOTS] = [#(&#operands[..]),*];
        let replacements: [&[u8]; #SLOTS] = [#(&#replacements[..]),*];
        let mut cursor = if is_guard { #START } else { 0 };
        let mut unchanged = cursor;
        while cursor < last {
            if is_guard && cursor == first {
                #append::<u8>(&mut output, &source[unchanged..cursor]);
                cursor = second;
                unchanged = cursor;
            }
            let limit = if is_guard && cursor < first { first } else { last };
            let delimiter = source[cursor];
            if delimiter == b'"' || delimiter == 39 {
                cursor += 1;
                while cursor < limit && source[cursor] != delimiter {
                    if source[cursor] == b'\\' {
                        cursor += 1;
                        if cursor == limit { return Ok(#clone::<u8>(b"")); }
                    }
                    cursor += 1;
                }
                if cursor == limit { return Ok(#clone::<u8>(b"")); }
                cursor += 1;
                continue;
            }
            let mut slot = 0;
            while slot < #SLOTS {
                let operand = operands[slot];
                let width = operand.len();
                if width <= limit - cursor && &source[cursor..cursor + width] == operand {
                    #append::<u8>(&mut output, &source[unchanged..cursor]);
                    #append::<u8>(&mut output, replacements[slot]);
                    cursor += width;
                    unchanged = cursor;
                    break;
                }
                slot += 1;
            }
            if slot == #SLOTS { cursor += 1; }
        }
        #append::<u8>(&mut output, &source[unchanged..last]);
        if is_guard { #append::<u8>(&mut output, #epilogue); }
        Ok(output)
    }))
}
