//! Exact graph admission and lowering for the bootstrap byte emitters.
use super::{native, obligations::ResolvedCall, token_guard, validation, Package, Result};
use llmlang_spg::{
    canonical_ast::{ByteVectorOperation as Op, DirectCall, PackageCall, guard_projector::{DISPATCH_SIGNATURE, REWRITE_SIGNATURE}},
    named_function_text::{
        LinkJoin, LinkValidator, NamedFunctionText, SourceRewrite, VectorConcatInput, LINK_JOIN_SIGNATURE,
        OFFSET_EMITTER_SIGNATURE, ROW_PROJECTOR_SIGNATURE,
    },
    semantic_identity::SemanticFunction,
    FunctionSignature,
};
use serde_json::Value;

pub(super) enum Emitter {
    Token {
        direct: [ResolvedCall; 2],
        read: bool,
    },
    Rewrite(SourceRewrite),
    AuthenticatedRewrite(llmlang_spg::named_function_text::AuthenticatedRewrite),
    GuardRewrite(llmlang_spg::canonical_ast::guard_projector::GuardRewrite),
    GuardDispatch([ResolvedCall; 2]),
    FramingDecimal,
    LiteralChoice([Vec<u8>; 2]),
    FramingJson { text: String, direct: [ResolvedCall; 1] },
    CommandRewrite(String),
    CommandDispatch { text: String, direct: Vec<ResolvedCall> },
    Concat(Vec<VectorConcatInput>),
    RowProjector { direct: Vec<ResolvedCall>, guards: llmlang_spg::named_function_text::RowGuards },
    CallProjector { text: String, direct: [ResolvedCall; 3] },
    LinkJoin {
        join: LinkJoin,
        direct: [ResolvedCall; 2],
    },
    LinkValidator {
        validator: LinkValidator,
        direct: [ResolvedCall; 2],
    },
}

impl Emitter {
    pub(super) fn direct(&self) -> &[ResolvedCall] {
        match self {
            Self::Token { direct, .. }
            | Self::LinkJoin { direct, .. }
            | Self::LinkValidator { direct, .. } | Self::GuardDispatch(direct) => direct,
            Self::FramingJson { direct, .. } => direct,
            Self::CallProjector { direct, .. } => direct,
            Self::Rewrite(_) | Self::AuthenticatedRewrite(_) | Self::Concat(_) | Self::GuardRewrite(_) | Self::FramingDecimal | Self::LiteralChoice(_) | Self::CommandRewrite(_) => &[],
            Self::RowProjector { direct, .. } | Self::CommandDispatch { direct, .. } => direct,
        }
    }
}

pub(super) struct Calls {
    pub emitter: Emitter,
    pub vectors: Vec<PackageCall>,
}

pub(super) fn signature(signature: &FunctionSignature) -> bool {
    use llmlang_spg::canonical_ast::framing_decimal::SIGNATURE as DECIMAL_SIGNATURE;
    use llmlang_spg::canonical_ast::command_rewrite::{MULTI_SIGNATURE, LEAF_SIGNATURE};
    NamedFunctionText::vector_concat_signature(signature)
        || NamedFunctionText::literal_choice_signature(signature)
        || llmlang_spg::function_signature_text(&signature.typed).is_ok_and(|text| {
            [
                OFFSET_EMITTER_SIGNATURE, LINK_JOIN_SIGNATURE, ROW_PROJECTOR_SIGNATURE,
                DISPATCH_SIGNATURE, REWRITE_SIGNATURE, DECIMAL_SIGNATURE,
                MULTI_SIGNATURE, LEAF_SIGNATURE,
                llmlang_spg::canonical_ast::command_dispatch::SIGNATURE,
                llmlang_spg::canonical_ast::framing_utf8::RENDER_SIGNATURE,
            ].contains(&text.as_str())
        })
}

fn copy_and_append(package: &Package, vectors: &[PackageCall]) -> bool {
    matches!(vectors, [copy, append] if copy.package_slot == append.package_slot
        && super::vector_requirements::operation(package, copy) == Some(Op::Clone)
        && super::vector_requirements::operation(package, append) == Some(Op::Extend))
}

pub(super) fn check(
    package: &Package,
    signature: &FunctionSignature,
    provided: &str,
    text: &NamedFunctionText,
    scope: (&str, &str),
) -> Result<Calls> {
    let vectors = text.package_references.clone();
    if llmlang_spg::source_member(scope.0, scope.1) {
        super::unified_source::check_prefix_rewrite_contract(package, provided)?;
        if !copy_and_append(package, &vectors)
        {
            return Err(validation("missing source copy or append requirement"));
        }
        if let Some(rewrite) = text.checked_source_windows().map_err(validation)? {
            return Ok(Calls { emitter: Emitter::Rewrite(rewrite), vectors });
        }
        if text.decimal_emitter_calls().map_err(validation)?.is_some() {
            return token_calls(package, signature, provided, text, scope, vectors);
        }
        return link_calls(package, provided, text, scope)?
            .map(|emitter| Calls { emitter, vectors })
            .ok_or_else(|| validation("unsupported source emitter"));
    }
    if let Some((_, inputs)) = text.vector_concat().map_err(validation)? {
        if vectors.len() != 2 {
            return Err(validation("vector concatenation requires its two exact provider references"));
        }
        if matches!(llmlang_spg::canonical_ast::byte_program::refusal::scalar_rule(provided),
            Some("concat_bytes(arg0, arg1)" | "spg_content_bytes(arg0, arg1)"))
        {
            super::changes::check_exact_function_contract(package, provided)?;
        } else {
            super::unified_source::check_prefix_rewrite_contract(package, provided)?;
        }
        return Ok(Calls { emitter: Emitter::Concat(inputs), vectors });
    }
    if let Some(literals) = text.literal_choice().map_err(validation)? {
        let [clone] = vectors.as_slice() else {
            return Err(validation("literal choice requires exactly one vector reference"));
        };
        if super::vector_requirements::operation(package, clone) != Some(Op::Clone) {
            return Err(validation("literal choice requires the exact vector clone requirement"));
        }
        super::unified_source::check_prefix_rewrite_contract(package, provided)?;
        return Ok(Calls { emitter: Emitter::LiteralChoice(literals), vectors });
    }
    if let Some(refs) = text.guard_dispatch_calls().map_err(validation)? {
        super::unified_source::check_prefix_rewrite_contract(package, provided)?;
        if vectors.len() != 1 {
            return Err(validation("guard dispatcher requires exactly one vector provider"));
        }
        let resolved = super::bootstrap_guard_projector::resolve(package, provided, refs)?;
        return Ok(Calls { emitter: Emitter::GuardDispatch(resolved), vectors });
    }
    if let Some(refs) = text.command_dispatch_calls().map_err(validation)? {
        super::unified_source::check_prefix_rewrite_contract(package, provided)?;
        if vectors.len() != 1 {
            return Err(validation("command dispatcher requires exactly one vector clone"));
        }
        let direct = super::bootstrap_command_lowering::resolve(package, provided, refs)?;
        return Ok(Calls { emitter: Emitter::CommandDispatch { text: text.text.clone(), direct }, vectors });
    }
    if let Some(scan) = text.framing_json_call().map_err(validation)? {
        if matches!(llmlang_spg::canonical_ast::byte_program::refusal::scalar_rule(provided),
            Some("empty_or_extends_prefix(arg1)" | "json_string_bytes()"))
        {
            super::changes::check_exact_function_contract(package, provided)?;
        } else {
            super::unified_source::check_prefix_rewrite_contract(package, provided)?;
        }
        let scanner = package.tables["functions"].get(&scan.impl_hash)
            .filter(|row| row["provided_contract_hash"] == scan.required_contract_hash
                && (scan.required_contract_hash == llmlang_spg::canonical_ast::empty_length_contract()
                    || matches!(llmlang_spg::canonical_ast::byte_program::refusal::scalar_rule(&scan.required_contract_hash),
                        Some("accept_empty_input()" | "utf8_bytes()"))))
            .ok_or_else(|| validation("missing exact UTF-8 scanner implementation or contract"))?;
        native::check_direct_target(scanner)?;
        let scanner_signature = package.function_signature(scanner).map_err(validation)?;
        let function = SemanticFunction::from_row(&scan.impl_hash, scanner).map_err(validation)?;
        if vectors.len() != 3
            || llmlang_spg::function_signature_text(&scanner_signature.typed).map_err(validation)?
                != llmlang_spg::canonical_ast::framing_utf8::SCAN_SIGNATURE
            || !function.named_text.is_some_and(|text| text.framing_utf8_scan()) {
            return Err(validation("JSON renderer requires the exact named shared UTF-8 scanner"));
        }
        let direct = [ResolvedCall { callee_impl_hash: scan.impl_hash, required_contract_hash: scan.required_contract_hash, binding: None }];
        return Ok(Calls { emitter: Emitter::FramingJson { text: text.text.clone(), direct }, vectors });
    }
    if vectors.len() != 2 {
        return Err(validation("bootstrap emitter requires exactly two vector references"));
    }
    if text.is_command_rewrite() {
        super::unified_source::check_prefix_rewrite_contract(package, provided)?;
        return Ok(Calls { emitter: Emitter::CommandRewrite(text.text.clone()), vectors });
    }
    if text.is_framing_decimal() {
        if matches!(llmlang_spg::canonical_ast::byte_program::refusal::scalar_rule(provided),
            Some("extends_prefix(arg2)" | "decimal_bytes()"))
        {
            super::changes::check_exact_function_contract(package, provided)?;
        } else {
            super::unified_source::check_prefix_rewrite_contract(package, provided)?;
        }
        return Ok(Calls { emitter: Emitter::FramingDecimal, vectors });
    }
    if let Some(direct) = text.call_projector_calls().map_err(validation)? {
        return Ok(Calls {
            emitter: Emitter::CallProjector {
                text: text.text.clone(),
                direct: super::bootstrap_command_lowering::resolve_call_projector(package, provided, direct)?,
            },
            vectors,
        });
    }
    if let Some(rewrite) = text.guard_rewrite().map_err(validation)? {
        super::unified_source::check_prefix_rewrite_contract(package, provided)?;
        return Ok(Calls { emitter: Emitter::GuardRewrite(rewrite), vectors });
    }
    if let Some(direct) = text.row_projector_calls().map_err(validation)? {
        return Ok(Calls {
            emitter: Emitter::RowProjector {
                direct: super::bootstrap_row_projector::resolve(package, provided, direct)?,
                guards: text.row_guards().map_err(validation)?
                    .ok_or_else(|| validation("missing exact row-projector renderer links"))?,
            },
            vectors,
        });
    }
    if let Some(rewrite) = text.authenticated_rewrite().map_err(validation)? {
        super::unified_source::check_prefix_rewrite_contract(package, provided)?;
        return Ok(Calls { emitter: Emitter::AuthenticatedRewrite(rewrite), vectors });
    }
    if let Some(rewrite) = text.source_rewrite().map_err(validation)? {
        super::unified_source::check_prefix_rewrite_contract(package, provided)?;
        return Ok(Calls {
            emitter: Emitter::Rewrite(rewrite),
            vectors,
        });
    }
    if let Some(emitter) = link_calls(package, provided, text, scope)? {
        return Ok(Calls { emitter, vectors });
    }
    token_calls(package, signature, provided, text, scope, vectors)
}

fn link_calls(
    package: &Package, provided: &str, text: &NamedFunctionText, scope: (&str, &str),
) -> Result<Option<Emitter>> {
    if let Some((join, direct)) = text.link_join().map_err(validation)? {
        return Ok(Some(Emitter::LinkJoin {
            join, direct: resolve_link_providers(package, provided, direct, scope)?,
        }));
    }
    if let Some((validator, direct)) = text.link_validator().map_err(validation)? {
        return Ok(Some(Emitter::LinkValidator {
            validator, direct: resolve_link_providers(package, provided, direct, scope)?,
        }));
    }
    Ok(None)
}

fn token_calls(
    package: &Package, signature: &FunctionSignature, provided: &str,
    text: &NamedFunctionText, scope: (&str, &str), vectors: Vec<PackageCall>,
) -> Result<Calls> {
    let [scanner, decimal] = text.emitter_calls(signature).map_err(validation)?;
    let source = llmlang_spg::source_member(scope.0, scope.1);
    let scanner = if source {
        token_guard::resolve_for(package, provided, &scanner, scope)?
    } else {
        token_guard::resolve(package, provided, &scanner)?
    };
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
    if source {
        if llmlang_spg::target_scope(row).map_err(validation)? != scope {
            return Err(validation("expected same-member decimal reader"));
        }
    } else {
        native::check_direct_target(row)?;
    }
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
    Ok(Calls {
        emitter: Emitter::Token {
            direct: [scanner, decimal],
            read: text.is_read_emitter(),
        },
        vectors,
    })
}

fn resolve_link_providers(
    package: &Package,
    provided: &str,
    [scanner, quoted]: [DirectCall; 2],
    scope: (&str, &str),
) -> Result<[ResolvedCall; 2]> {
    let scanner = token_guard::resolve_for(package, provided, &scanner, scope)?;
    let row = package.tables["functions"]
        .get(&quoted.impl_hash)
        .ok_or_else(|| validation("missing exact quoted pin reader"))?;
    if llmlang_spg::source_member(scope.0, scope.1) {
        if llmlang_spg::target_scope(row).map_err(validation)? != scope {
            return Err(validation("expected same-member quoted reader"));
        }
    } else {
        native::check_direct_target(row)?;
    }
    if row["provided_contract_hash"] != quoted.required_contract_hash
        || quoted.required_contract_hash != scanner.required_contract_hash
        || token_guard::quoted_call(package, row)? != Some(scanner.clone())
    {
        return Err(validation(
            "link emitter requires the exact quoted reader and its selected scanner",
        ));
    }
    Ok([
        scanner,
        ResolvedCall {
            callee_impl_hash: quoted.impl_hash,
            required_contract_hash: quoted.required_contract_hash,
            binding: None,
        },
    ])
}

/// A staged row can use the current grammar only after exact scoped
/// reconstruction, including selected inputs and provider call order.
/// This recognizer grants no eligibility for native lowering.
pub(super) fn selected_dispatch_vectors(
    package: &Package, row: &Value, selected: &llmlang_spg::hosted_vector::SelectedDispatch,
) -> Result<()> {
    let function = selected.function();
    // Replay the selected named projection before resolving the prototype
    // by its authenticated key. Ordinary named-signature replay has no scope.
    if !llmlang_spg::source_member(&function.arch, &function.os)
        || function.to_selected_row(selected).map_err(validation)? != *row
    {
        return Err(validation("wrong staged source dispatcher"));
    }
    let signature = package.function_signature(&serde_json::json!({
        "function_signature_hash": function.function_signature_hash
    })).map_err(validation)?;
    if llmlang_spg::function_signature_text(&signature.typed).map_err(validation)? != ROW_PROJECTOR_SIGNATURE {
        return Err(validation("staged dispatcher signature mismatch"));
    }
    super::unified_source::check_prefix_rewrite_contract(package, &function.provided_contract_hash)?;
    let text = function.named_text.as_ref().ok_or_else(|| validation("missing selected grammar"))?;
    if !copy_and_append(package, &text.package_references)
    {
        return Err(validation("missing selected dispatcher vectors"));
    }
    Ok(())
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
    check(package, signature, &function.provided_contract_hash, &text, (&function.arch, &function.os)).map(Some)
}

pub(super) fn lower(
    signature: &FunctionSignature,
    emitter: &Emitter,
    references: &[PackageCall],
    vectors: &[ResolvedCall],
) -> Result<syn::Block> {
    if let Emitter::GuardDispatch(direct) = emitter {
        let [clone] = vectors else { return Err(validation("missing guard dispatcher vector clone")); };
        return super::bootstrap_guard_projector::lower_dispatch(signature, direct, clone);
    }
    if let Emitter::CommandDispatch { text, direct } = emitter {
        let [clone] = vectors else { return Err(validation("missing command dispatcher vector clone")); };
        return super::bootstrap_command_lowering::lower_dispatch(text, references, direct, clone);
    }
    if let Emitter::FramingJson { text, direct: [scan] } = emitter {
        let [clone, append, push] = vectors else { return Err(validation("missing JSON vector providers")); };
        return super::bootstrap_command_lowering::lower_json(text, references, scan, clone, append, push);
    }
    if let Emitter::LiteralChoice([when_true, when_false]) = emitter {
        let [clone] = vectors else { return Err(validation("missing literal choice vector clone")); };
        let clone = native::source_symbol(&clone.callee_impl_hash);
        let name = signature.typed["parameters"][0]["name"].as_str()
            .ok_or_else(|| validation("missing literal choice condition"))?;
        let condition: syn::Ident = syn::parse_str(name).map_err(validation)?;
        let span = proc_macro2::Span::call_site();
        let when_true = syn::LitByteStr::new(when_true, span);
        let when_false = syn::LitByteStr::new(when_false, span);
        return Ok(syn::parse_quote!({
            let selected: &[u8] = if #condition { #when_true } else { #when_false };
            Ok(#clone::<u8>(selected))
        }));
    }
    let vectors: &[ResolvedCall; 2] = vectors.try_into()
        .map_err(|_| validation("bootstrap emitter requires two selected vector calls"))?;
    if let Emitter::CommandRewrite(text) = emitter {
        return super::bootstrap_command_lowering::lower_rewrite(text, references, vectors);
    }
    if let Emitter::CallProjector { text, direct } = emitter {
        return super::bootstrap_command_lowering::lower_call_projector(text, references, direct, vectors);
    }
    if matches!(emitter, Emitter::FramingDecimal) {
        let [clone, push] = vectors.each_ref().map(|call| native::source_symbol(&call.callee_impl_hash));
        let parameters = signature.typed["parameters"].as_array()
            .ok_or_else(|| validation("missing framing decimal parameters"))?;
        let names = parameters.iter().map(|parameter| {
            syn::parse_str::<syn::Ident>(parameter["name"].as_str().ok_or_else(|| validation("missing framing decimal parameter name"))?)
                .map_err(validation)
        }).collect::<Result<Vec<_>>>()?;
        let [value, signed, prefix] = names.as_slice() else { return Err(validation("invalid framing decimal signature")); };
        return Ok(syn::parse_quote!({
            let (value, signed, prefix) = (#value, #signed, #prefix);
            let mut output = #clone::<u8>(prefix);
            let mut magnitude = if signed { value >> 1 } else { value };
            if signed && value & 1 != 0 {
                #push::<u8>(&mut output, b'-');
                magnitude += 1;
            }
            let mut digits = [0_u8; 20];
            let mut used = 0usize;
            loop {
                digits[used] = b'0' + (magnitude % 10) as u8;
                used += 1;
                magnitude /= 10;
                if magnitude == 0 { break; }
            }
            while used != 0 {
                used -= 1;
                #push::<u8>(&mut output, digits[used]);
            }
            Ok(output)
        }));
    }
    if let Emitter::GuardRewrite(rewrite) = emitter {
        return super::bootstrap_guard_projector::lower_rewrite(signature, rewrite, vectors);
    }
    if let Emitter::Concat(inputs) = emitter {
        let [clone, append] = vectors.each_ref().map(|call| native::source_symbol(&call.callee_impl_hash));
        let parameters = signature.typed["parameters"].as_array()
            .ok_or_else(|| validation("missing vector concatenation parameters"))?;
        let arguments = inputs.iter().map(|input| match input {
            VectorConcatInput::Parameter(index) => {
                let name: syn::Ident = syn::parse_str(parameters[*index]["name"].as_str()
                    .ok_or_else(|| validation("missing vector concatenation parameter"))?).map_err(validation)?;
                Ok(syn::parse_quote!(#name))
            }
            VectorConcatInput::Literal(bytes) => {
                let literal = syn::LitByteStr::new(bytes, proc_macro2::Span::call_site());
                Ok(syn::parse_quote!(#literal))
            }
        }).collect::<Result<Vec<syn::Expr>>>()?;
        let [first, rest @ ..] = arguments.as_slice() else {
            return Err(validation("missing vector concatenation clone operand"));
        };
        // Use a hygienic owner so a user parameter cannot capture the result.
        let mut name = String::from("__llmlang_concat");
        while parameters.iter().any(|parameter| parameter["name"] == name) {
            name.push('_');
        }
        let owner = syn::Ident::new(&name, proc_macro2::Span::call_site());
        return Ok(syn::parse_quote!({
            let mut #owner = #clone::<u8>(#first);
            #(#append::<u8>(&mut #owner, #rest);)*
            Ok(#owner)
        }));
    }
    if let Emitter::RowProjector { direct, guards } = emitter {
        return super::bootstrap_row_projector::lower(signature, direct, vectors, guards);
    }
    let input: syn::Ident = syn::parse_str(
        signature.typed["parameters"][0]["name"]
            .as_str()
            .ok_or_else(|| validation("missing bootstrap emitter input"))?,
    )
    .map_err(validation)?;
    if let Emitter::Rewrite(rewrite) = emitter {
        return lower_rewrite(input, rewrite, vectors);
    }
    if let Emitter::AuthenticatedRewrite(rewrite) = emitter {
        let links: syn::Ident = syn::parse_str(
            signature.typed["parameters"][1]["name"]
                .as_str()
                .ok_or_else(|| validation("missing source rewrite signature bytes"))?,
        ).map_err(validation)?;
        let clone = native::source_symbol(&vectors[0].callee_impl_hash);
        let literal = |value: &[u8]| syn::LitByteStr::new(value, proc_macro2::Span::call_site());
        let [(key_a, head_a), (key_b, head_b), (key_c, head_c)] =
            rewrite.headers.each_ref().map(|(key, head)| (literal(key), literal(head)));
        let prologue = quote::quote! {
            let (source, links) = (#input, #links);
            let header: &[u8] = if links == #key_a {
                #head_a
            } else if links == #key_b {
                #head_b
            } else if links == #key_c {
                #head_c
            } else {
                return Ok(#clone::<u8>(b""));
            };
            let mut output = #clone::<u8>(header);
        };
        return lower_rewrite_walk(prologue, quote::quote!(), true, &rewrite.operands, &rewrite.replacements, vectors);
    }
    if let Emitter::LinkJoin { join, direct } = emitter {
        let links: syn::Ident = syn::parse_str(
            signature.typed["parameters"][1]["name"]
                .as_str()
                .ok_or_else(|| validation("missing link join dependency bytes"))?,
        )
        .map_err(validation)?;
        return lower_link_join(input, links, join, direct, vectors);
    }
    if let Emitter::LinkValidator { validator, direct } = emitter {
        let links: syn::Ident = syn::parse_str(
            signature.typed["parameters"][1]["name"]
                .as_str()
                .ok_or_else(|| validation("missing link validator dependency bytes"))?,
        )
        .map_err(validation)?;
        return lower_link_validator(input, links, validator, direct, vectors);
    }
    let Emitter::Token { direct, read } = emitter else {
        unreachable!("token emitter")
    };
    let [scan, decimal] = direct
        .each_ref()
        .map(|call| native::source_symbol(&call.callee_impl_hash));
    let [clone, append] = vectors
        .each_ref()
        .map(|call| native::source_symbol(&call.callee_impl_hash));
    if *read {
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

fn lower_rewrite(
    input: syn::Ident,
    rewrite: &SourceRewrite,
    vectors: &[ResolvedCall; 2],
) -> Result<syn::Block> {
    let clone = native::source_symbol(&vectors[0].callee_impl_hash);
    let literal = |bytes: &[u8]| syn::LitByteStr::new(bytes, proc_macro2::Span::call_site());
    let expected = literal(&rewrite.input);
    let prefix = literal(&rewrite.prefix);
    let prologue = quote::quote! {
        let source = #input;
        if source != #expected { return Ok(#clone::<u8>(b"")); }
    };
    let initialize = quote::quote! { let mut output = #clone::<u8>(#prefix); };
    lower_rewrite_walk(prologue, initialize, rewrite.preserve_quotes, &rewrite.operands, &rewrite.replacements, vectors)
}

fn lower_rewrite_walk(
    prologue: proc_macro2::TokenStream,
    initialize: proc_macro2::TokenStream,
    preserve_quotes: bool,
    operands: &[Vec<u8>],
    replacements: &[Vec<u8>],
    vectors: &[ResolvedCall; 2],
) -> Result<syn::Block> {
    let [clone, append] = vectors.each_ref().map(|call| native::source_symbol(&call.callee_impl_hash));
    let literal = |bytes: &[u8]| syn::LitByteStr::new(bytes, proc_macro2::Span::call_site());
    let count = operands.len();
    let operands = operands.iter().map(|item| literal(item));
    let replacements = replacements.iter().map(|item| literal(item));
    let quote_walk = preserve_quotes.then(|| {
        quote::quote! {
            let quote = source[cursor];
            if quote == b'"' || quote == b'\'' {
                cursor += 1;
                while cursor < limit && source[cursor] != quote {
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
        }
    });
    Ok(syn::parse_quote!({
        #prologue
        let operands: [&[u8]; #count] = [#(&#operands[..]),*];
        let replacements: [&[u8]; #count] = [#(&#replacements[..]),*];
        #initialize
        let limit = source.len();
        let mut cursor = 0_usize;
        let mut unchanged = 0_usize;
        while cursor < limit {
            #quote_walk
            let mut slot = 0_usize;
            while slot < #count {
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
            if slot == #count { cursor += 1; }
        }
        #append::<u8>(&mut output, &source[unchanged..]);
        Ok(output)
    }))
}

fn lower_link_join(
    input: syn::Ident,
    links: syn::Ident,
    join: &LinkJoin,
    direct: &[ResolvedCall; 2],
    vectors: &[ResolvedCall; 2],
) -> Result<syn::Block> {
    let [scan, quoted] = direct
        .each_ref()
        .map(|call| native::source_symbol(&call.callee_impl_hash));
    let [clone, append] = vectors
        .each_ref()
        .map(|call| native::source_symbol(&call.callee_impl_hash));
    let literal = |bytes: &[u8]| syn::LitByteStr::new(bytes, proc_macro2::Span::call_site());
    let [prefix, before_read, before_end, suffix] = join.chunks.each_ref().map(|x| literal(x));
    let count = join.tokens.len();
    let tokens = join.tokens.iter().map(|item| literal(item));
    Ok(syn::parse_quote!({
        let (input, links) = (#input, #links);
        if links.len() != 256 || links[..64] == links[128..192] {
            return Ok(#clone::<u8>(b""));
        }
        for &byte in links {
            match byte {
                b'0'..=b'9' | b'a'..=b'f' => (),
                _ => return Ok(#clone::<u8>(b"")),
            }
        }
        let tokens: [&[u8]; #count] = [#(&#tokens[..]),*];
        let length = input.len() as u64;
        let mut at = 0_u64;
        for &expected in &tokens {
            at = if expected == b"<offset implementation>" {
                #quoted(input, at, &links[..64])?
            } else if expected == b"<offset contract>" {
                #quoted(input, at, &links[64..128])?
            } else if expected == b"<read implementation>" {
                #quoted(input, at, &links[128..192])?
            } else if expected == b"<read contract>" {
                #quoted(input, at, &links[192..256])?
            } else {
                #scan(input, at, expected)?
            };
            if at > length {
                return Ok(#clone::<u8>(b""));
            }
        }
        if at != length {
            return Ok(#clone::<u8>(b""));
        }
        let mut offset_name = #clone::<u8>(b"pinned_");
        #append::<u8>(&mut offset_name, &links[..64]);
        #append::<u8>(&mut offset_name, b"_");
        #append::<u8>(&mut offset_name, &links[64..128]);
        let mut read_name = #clone::<u8>(b"pinned_");
        #append::<u8>(&mut read_name, &links[128..192]);
        #append::<u8>(&mut read_name, b"_");
        #append::<u8>(&mut read_name, &links[192..256]);
        let mut output = #clone::<u8>(#prefix);
        #append::<u8>(&mut output, &offset_name[..]);
        #append::<u8>(&mut output, #before_read);
        #append::<u8>(&mut output, &read_name[..]);
        #append::<u8>(&mut output, #before_end);
        #append::<u8>(&mut output, &read_name[..]);
        #append::<u8>(&mut output, #suffix);
        Ok(output)
    }))
}

fn lower_link_validator(
    input: syn::Ident,
    links: syn::Ident,
    validator: &LinkValidator,
    direct: &[ResolvedCall; 2],
    vectors: &[ResolvedCall; 2],
) -> Result<syn::Block> {
    let [scan, quoted] = direct
        .each_ref()
        .map(|call| native::source_symbol(&call.callee_impl_hash));
    let [clone, append] = vectors
        .each_ref()
        .map(|call| native::source_symbol(&call.callee_impl_hash));
    let literal = |bytes: &[u8]| syn::LitByteStr::new(bytes, proc_macro2::Span::call_site());
    let heads = validator.heads.iter().map(|bytes| literal(bytes));
    let tails = validator.tails.iter().map(|bytes| literal(bytes));
    let shape = literal(&validator.shape);
    Ok(syn::parse_quote!({
        let (input, links) = (#input, #links);
        if links.len() != 512 { return Ok(#clone::<u8>(b"")); }
        for &byte in links {
            match byte {
                b'0'..=b'9' | b'a'..=b'f' => (),
                _ => return Ok(#clone::<u8>(b"")),
            }
        }
        let mut output = #clone::<u8>(b"mod slice { pub fn len(input: &[u8]) -> usize { input.len() } }\n");
        let heads: [&[u8]; 4] = [#(&#heads[..]),*];
        let tails: [&[u8]; 4] = [#(&#tails[..]),*];
        let mut slot = 0_usize;
        while slot < 4 {
            let start = slot * 128;
            #append::<u8>(&mut output, heads[slot]);
            #append::<u8>(&mut output, b"pinned_");
            #append::<u8>(&mut output, &links[start..start + 64]);
            #append::<u8>(&mut output, b"_");
            #append::<u8>(&mut output, &links[start + 64..start + 128]);
            #append::<u8>(&mut output, tails[slot]);
            slot += 1;
        }
        #append::<u8>(&mut output, b"pub fn validate(input: &[u8], callee_arity: u8) -> bool ");
        let shape = #shape;
        let length = input.len() as u64;
        let mut source = 0_u64;
        let mut at = 0_usize;
        while at < shape.len() {
            let start = at;
            while at < shape.len() && shape[at] != b' ' {
                at += 1;
            }
            let token = &shape[start..at];
            at += 1;
            let slot = match token {
                b"@capacity" => 0, b"@span" => 1, b"@offset" => 2, b"@read" => 3, _ => 4,
            };
            if slot < 4 {
                let pin = slot * 128;
                source = #scan(input, source, b"call")?;
                source = #scan(input, source, b"(")?;
                source = #quoted(input, source, &links[pin..pin + 64])?;
                source = #scan(input, source, b",")?;
                source = #quoted(input, source, &links[pin + 64..pin + 128])?;
                source = #scan(input, source, b",")?;
                #append::<u8>(&mut output, &token[1..]);
                #append::<u8>(&mut output, b"(");
            } else {
                source = #scan(input, source, token)?;
                let lowered = match token {
                    b"USize" => &b"usize"[..], b"U8" => &b"u8"[..], b"I32" => &b"i32"[..], _ => token,
                };
                #append::<u8>(&mut output, lowered);
            }
            if source > length { return Ok(#clone::<u8>(b"")); }
            let spacing = if matches!(token, b";" | b"{" | b"}" | b",") { b"\n" } else { b" " };
            #append::<u8>(&mut output, spacing);
        }
        if #scan(input, source, b"")? != length { return Ok(#clone::<u8>(b"")); }
        Ok(output)
    }))
}
