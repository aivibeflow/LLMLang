//! Check the complete exact projector graph and lower its owned result.
use super::{
    bootstrap_byte_emitter::{self, Emitter},
    guarded_byte_read, native,
    obligations::{ResolvedBinding, ResolvedCall},
    token_guard, unified_source, validation, Package, Result,
};
use llmlang_spg::{
    canonical_ast::DirectCall, named_function_text::NamedFunctionText, FunctionSignature,
};
use serde_json::Value;

pub(super) fn resolve(
    package: &Package,
    provided: &str,
    calls: [DirectCall; 8],
) -> Result<Vec<ResolvedCall>> {
    resolve_in(package, provided, calls, None)
}

pub(super) fn resolve_source(
    package: &Package, owner: &str, members: &crate::publication::ClosureMembers,
    dispatch: &llmlang_spg::hosted_vector::SelectedDispatch, calls: [DirectCall; 8],
) -> Result<Vec<ResolvedCall>> {
    let root = dispatch.function();
    if !llmlang_spg::source_member(&root.arch, &root.os) || serde_json::json!(calls) != dispatch.selection()["calls"] {
        return Err(validation("wrong current source dispatcher or calls"));
    }
    resolve_in(package, &root.provided_contract_hash, calls, Some((owner, &root.os, members)))
}

// Source scopes require a live selected publication. A native caller
// cannot enter this path through a callee's stored target columns.
fn resolve_in(
    package: &Package, provided: &str, calls: [DirectCall; 8],
    source: Option<(&str, &str, &crate::publication::ClosureMembers)>,
) -> Result<Vec<ResolvedCall>> {
    unified_source::check_prefix_rewrite_contract(package, provided)?;
    calls
        .into_iter()
        .enumerate()
        .map(|(slot, reference)| {
            let row = package.tables["functions"]
                .get(&reference.impl_hash)
                .ok_or_else(|| {
                    validation(format!(
                        "missing exact row-projector provider at slot {slot}"
                    ))
                })?;
            let signature = package.function_signature(row).map_err(validation)?;
            if reference.required_contract_hash != provided
                || row["provided_contract_hash"] != provided
            {
                return Err(validation(format!(
                    "row-projector contract mismatch at slot {slot}"
                )));
            }
            let scope = llmlang_spg::target_scope(row).map_err(validation)?;
            if let Some((owner, os, members)) = source {
                let matching = package.tables["bindings"].values().filter(|b| {
                    b["impl_hash"] == reference.impl_hash
                        && llmlang_spg::target_scope(b).is_ok_and(|s| s == scope)
                        && b["interface_hash"].as_str().is_some_and(|api| {
                            members.selects_binding(owner, api, &reference.impl_hash)
                                && package.tables["interfaces"].get(api).is_some_and(|i|
                                    i["function_signature_hash"] == row["function_signature_hash"]
                                    && i["public_contract_hash"] == provided)
                        })
                });
                if scope != ("", os) || matching.count() != 1 {
                    return Err(validation("missing or ambiguous source projector binding"));
                }
            } else if scope == native::LINUX_X86_64 && matches!(slot, 1..=6) {
                // The closed projector also has Linux x86-64 scope. Prove
                // this exact implementation is selected by an exact local
                // binding, independently of the caller's literal ImplHash.
                let bound = package.tables["bindings"].values().any(|binding| {
                    binding["impl_hash"] == reference.impl_hash
                        && llmlang_spg::target_scope(binding).is_ok_and(|target| target == scope)
                        && binding["interface_hash"]
                            .as_str()
                            .and_then(|hash| package.tables["interfaces"].get(hash))
                            .is_some_and(|interface| {
                                interface["function_signature_hash"]
                                    == row["function_signature_hash"]
                                    && interface["public_contract_hash"] == provided
                            })
                });
                if !bound {
                    return Err(validation(
                        "Linux row-projector provider requires its exact scoped local binding",
                    ));
                }
            } else {
                native::check_direct_target(row)?;
            }
            match slot {
                0 => {
                    if !guarded_byte_read::is_field_end(&signature.typed) {
                        return Err(validation(
                            "row projector requires the bounded little-endian field reader",
                        ));
                    }
                    guarded_byte_read::checked_lowering(
                        package,
                        provided,
                        &signature.typed,
                        &unified_source::decode_row(package, row)?.body,
                    )?;
                }
                7 => {
                    if signature.typed["result"] != "Bool" || !token_guard::covers(&signature.typed)
                    {
                        return Err(validation(
                            "row projector requires the four-byte exclusive operand guard",
                        ));
                    }
                    token_guard::row_call(package, row)?;
                }
                _ => {
                    let Some(calls) = bootstrap_byte_emitter::row_calls(package, row, &signature)?
                    else {
                        return Err(validation(format!(
                            "missing named projector emitter at slot {slot}"
                        )));
                    };
                    let correct = match (&calls.emitter, slot) {
                        (Emitter::Rewrite(rewrite), 1) => !rewrite.preserve_quotes,
                        (Emitter::Rewrite(rewrite), 2) => rewrite.preserve_quotes,
                        (Emitter::LinkValidator { .. }, 3) | (Emitter::LinkJoin { .. }, 4) => true,
                        (Emitter::Token { read, .. }, 5 | 6) => *read == (slot == 6),
                        _ => false,
                    };
                    if !correct {
                        return Err(validation(format!(
                            "row-projector provider kind mismatch at slot {slot}"
                        )));
                    }
                }
            }
            Ok(ResolvedCall {
                callee_impl_hash: reference.impl_hash,
                required_contract_hash: reference.required_contract_hash,
                binding: None,
            })
        })
        .collect()
}

pub(super) fn is_row_projector(row: &Value) -> Result<bool> {
    if row["named_text"].is_null() {
        return Ok(false);
    }
    let text: NamedFunctionText =
        serde_json::from_value(row["named_text"].clone()).map_err(validation)?;
    if !text.has_bootstrap_emitter_shape() {
        return Ok(false);
    }
    text.row_projector_calls()
        .map(|result| result.is_some())
        .map_err(validation)
}

pub(super) fn select_bindings(
    package: &Package,
    catalog: &native::Catalog,
    calls: impl IntoIterator<Item = ResolvedCall>,
) -> Result<Vec<ResolvedCall>> {
    calls
        .into_iter()
        .map(|mut call| {
            let row = package.tables["functions"]
                .get(&call.callee_impl_hash)
                .ok_or_else(|| validation("missing row-projector callee at binding selection"))?;
            if llmlang_spg::target_scope(row).map_err(validation)? == ("", "") {
                return Ok(call);
            }
            let mut matching = catalog.values().filter(|binding| {
                binding.pin.required_contract_hash == call.required_contract_hash
                    && binding
                        .select(native::LINUX_X86_64, &package.tables["functions"])
                        .is_ok_and(|(scope, implementation)| {
                            scope == native::LINUX_X86_64 && implementation == call.callee_impl_hash
                        })
            });
            let binding = matching
                .next()
                .ok_or_else(|| validation("missing exact selected row-projector binding"))?;
            if matching.next().is_some() {
                return Err(validation("ambiguous exact selected row-projector binding"));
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
        })
        .collect()
}

pub(super) fn lower(
    signature: &FunctionSignature,
    direct: &[ResolvedCall],
    vectors: &[ResolvedCall; 2],
    guards: &llmlang_spg::named_function_text::RowGuards,
) -> Result<syn::Block> {
    let params = signature.typed["parameters"]
        .as_array()
        .ok_or_else(|| validation("missing row-projector parameters"))?;
    let names = params
        .iter()
        .map(|p| {
            syn::parse_str::<syn::Ident>(
                p["name"]
                    .as_str()
                    .ok_or_else(|| validation("missing row-projector parameter name"))?,
            )
            .map_err(validation)
        })
        .collect::<Result<Vec<_>>>()?;
    let [input, implementation, contract, signature, mode, links] = names.as_slice() else {
        return Err(validation("invalid row-projector arity"));
    };
    let symbols: Vec<_> = direct
        .iter()
        .map(|call| native::source_symbol(&call.callee_impl_hash))
        .collect();
    let [field, launcher, renderer, validator, join, offset, read, guard] = symbols.as_slice()
    else {
        return Err(validation("row projector requires eight exact providers"));
    };
    let [clone, append] = vectors
        .each_ref()
        .map(|call| native::source_symbol(&call.callee_impl_hash));
    // The exact field reader returns either the sentinel or an end in
    // offset+4..=length. On success both tables keep offsets inside input.
    // Shared field windows live across the dispatch. Only the operand
    // guard borrows mutable storage, from its own local four-byte array.
    let scan = scan_fields(field, &clone);
    let launcher_key = syn::LitByteStr::new(&guards.launcher_key, proc_macro2::Span::call_site());
    let launcher_link = syn::LitByteStr::new(&guards.launcher_link, proc_macro2::Span::call_site());
    let renderer_key = syn::LitByteStr::new(&guards.renderer_key, proc_macro2::Span::call_site());
    let renderer_signature = syn::LitByteStr::new(&guards.renderer_signature, proc_macro2::Span::call_site());
    let renderer_links = syn::LitByteStr::new(&guards.renderer_links, proc_macro2::Span::call_site());
    Ok(syn::parse_quote!({
        let (input, implementation, contract, signature, source_mode, links) =
            (#input, #implementation, #contract, #signature, #mode, #links);
        #scan
        if source_mode == 4 {
            if source_signature != b"() -> U8" || implementation != #launcher_key
                || contract != b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509"
                || links != #launcher_link
            {
                return Ok(#clone::<u8>(b""));
            }
            return #launcher(body);
        }
        if source_mode == 3 {
            if source_signature != b"(input: ByteSlice, helper: Bool, callee_arity: U8) -> ByteVec"
                || implementation != #renderer_key
                || contract != b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509"
                || signature != #renderer_signature
                || links != #renderer_links {
                return Ok(#clone::<u8>(b""));
            }
            return #renderer(body);
        }
        if source_mode == 2 {
            if source_signature != b"(input: ByteSlice, callee_arity: U8) -> Bool" {
                return Ok(#clone::<u8>(b""));
            }
            return #validator(body, links);
        }
        if source_mode == 1 {
            if source_signature != b"(input: ByteSlice, count: I32) -> I32" || links.len() != 256
                || implementation == &links[..64] || implementation == &links[128..192] {
                return Ok(#clone::<u8>(b""));
            }
            return #join(body, links);
        }
        if source_signature == b"(index: I32) -> I32" { return #offset(body); }
        if source_signature == b"(input: ByteSlice, offset: I32) -> I32" { return #read(body); }
        if source_signature != b"(length: I32, capacity: I32) -> I32" { return Ok(#clone::<u8>(b"")); }
        let mut operands = [0_u8; 4];
        if !#guard(body, &mut operands[..])? { return Ok(#clone::<u8>(b"")); }
        let mut frame = #clone::<u8>(b"LSX\x02p\x00\x00\x00\x00p\x01\x00\x00\x00");
        #append::<u8>(&mut frame, &[b'<', operands[0], operands[1], 0, 0]);
        #append::<u8>(&mut frame, b"b\x02\x06\x00\x00");
        #append::<u8>(&mut frame, &[b'c', 0, 0, 0, operands[2]]);
        #append::<u8>(&mut frame, b"r\x04\x00\x00\x00");
        #append::<u8>(&mut frame, &[b'c', 0, 0, 0, operands[3]]);
        Ok(frame)
    }))
}

pub(super) fn scan_fields(field: &syn::Ident, clone: &syn::Ident) -> proc_macro2::TokenStream {
    quote::quote! {
        let length = input.len() as u64;
        let mut starts = [0_usize; 8];
        let mut ends = [0_usize; 8];
        let mut offset = 0_u64;
        let mut field = 0_usize;
        while field < 8 {
            let end = #field(input, offset)?;
            if end > length { return Ok(#clone::<u8>(b"")); }
            offset += 4;
            if matches!(field, 0 | 2 | 3 | 6) {
                if end - offset != 64 { return Ok(#clone::<u8>(b"")); }
                let mut byte = offset as usize;
                while byte < end as usize {
                    match input[byte] {
                        b'0'..=b'9' | b'a'..=b'f' => (),
                        _ => return Ok(#clone::<u8>(b"")),
                    }
                    byte += 1;
                }
            }
            starts[field] = offset as usize;
            ends[field] = end as usize;
            offset = end;
            field += 1;
        }
        let platform_ok = if source_mode == 4 {
            &input[starts[4]..ends[4]] == b"x86_64" && &input[starts[5]..ends[5]] == b"linux"
        } else {
            starts[4] == ends[4] && starts[5] == ends[5]
        };
        if offset != length || !platform_ok
            || &input[starts[0]..ends[0]] != implementation || &input[starts[2]..ends[2]] != contract
            || &input[starts[3]..ends[3]] != signature || &input[starts[6]..ends[6]] != signature
        {
            return Ok(#clone::<u8>(b""));
        }
        let source_signature = &input[starts[7]..ends[7]];
        let body = &input[starts[1]..ends[1]];
    }
}
