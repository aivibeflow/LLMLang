//! Checked native lowering for general-purpose byte producers.
use super::{native, obligations::ResolvedCall, validation, Package, Result};
use llmlang_spg::{
    canonical_ast::{ByteVectorOperation as Op, PackageCall},
    named_function_text::{NamedFunctionText, VectorConcatInput},
    semantic_identity::SemanticFunction,
    FunctionSignature,
};
use serde_json::Value;
use std::collections::BTreeMap;
use syn::{parse_quote, visit_mut::{self, VisitMut}, Expr, ExprPath, TypePath};

pub(super) enum Emitter {
    Concat(Vec<VectorConcatInput>),
    LiteralChoice([Vec<u8>; 2]),
    FramingDecimal,
    FramingJson { text: String, direct: [ResolvedCall; 1] },
}

impl Emitter {
    pub(super) fn direct(&self) -> &[ResolvedCall] {
        match self {
            Self::FramingJson { direct, .. } => direct,
            Self::Concat(_) | Self::LiteralChoice(_) | Self::FramingDecimal => &[],
        }
    }
}

pub(super) struct Calls {
    pub emitter: Emitter,
    pub vectors: Vec<PackageCall>,
}


pub(super) fn signature(signature: &FunctionSignature) -> bool {
    use llmlang_spg::canonical_ast::{framing_decimal, framing_utf8};
    NamedFunctionText::vector_concat_signature(signature)
        || NamedFunctionText::literal_choice_signature(signature)
        || llmlang_spg::function_signature_text(&signature.typed).is_ok_and(|text| {
            [framing_decimal::SIGNATURE, framing_utf8::RENDER_SIGNATURE].contains(&text.as_str())
        })
}

pub(super) fn supports(text: &NamedFunctionText) -> Result<bool> {
    if text.is_framing_decimal() || text.literal_choice().map_err(validation)?.is_some()
        || text.framing_json_call().map_err(validation)?.is_some()
    {
        return Ok(true);
    }
    Ok(text.vector_concat().is_ok_and(|body| body.is_some()))
}

pub(super) fn check(
    package: &Package,
    provided: &str,
    text: &NamedFunctionText,
    scope: (&str, &str),
) -> Result<Calls> {
    let vectors = text.package_references.clone();

    if scope != native::LINUX_X86_64 {
        return Err(validation("byte emitter requires Linux x86-64 scope"));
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

    Err(validation("unsupported byte emitter"))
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
        .ok_or_else(|| validation("missing named byte emitter body"))?;
    if !supports(&text)? {
        return Ok(None);
    }
    check(package, &function.provided_contract_hash, &text, (&function.arch, &function.os)).map(Some)
}

pub(super) fn lower(
    signature: &FunctionSignature,
    emitter: &Emitter,
    references: &[PackageCall],
    vectors: &[ResolvedCall],
) -> Result<syn::Block> {
    if let Emitter::FramingJson { text, direct: [scan] } = emitter {
        let [clone, append, push] = vectors else { return Err(validation("missing JSON vector providers")); };
        return lower_json(text, references, scan, clone, append, push);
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
        .map_err(|_| validation("byte emitter requires two selected vector calls"))?;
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

    Err(validation("unsupported byte emitter"))
}

fn lower_json(
    text: &str,
    references: &[PackageCall],
    scan: &ResolvedCall,
    clone: &ResolvedCall,
    append: &ResolvedCall,
    push: &ResolvedCall,
) -> Result<syn::Block> {
    lower_json_body(
        text,
        RewriteLowering {
            providers: provider_names(references)?,
            clone: native::source_symbol(&clone.callee_impl_hash),
            append: Some(native::source_symbol(&append.callee_impl_hash)),
            push: Some(native::source_symbol(&push.callee_impl_hash)),
            direct: BTreeMap::from([(
                scan.callee_impl_hash.clone(),
                native::source_symbol(&scan.callee_impl_hash),
            )]),
        },
    )
}

fn lower_json_body(text: &str, mut lower: RewriteLowering) -> Result<syn::Block> {
    let mut body: syn::Block = syn::parse_str(text).map_err(validation)?;
    lower.visit_block_mut(&mut body);
    let Some(syn::Stmt::Expr(tail, None)) = body.stmts.last_mut() else {
        return Err(validation("missing JSON renderer result"));
    };
    *tail = parse_quote!(Ok(#tail));
    Ok(body)
}

fn provider_names(references: &[PackageCall]) -> Result<Vec<String>> {
    let names: Vec<_> = references.iter().map(|r| r.qualified_interface.replace('.', "::")).collect();
    for (i, name) in names.iter().enumerate() {
        if name == "slice::len" || names[..i].contains(name) {
            return Err(validation("ambiguous JSON vector provider"));
        }
    }
    Ok(names)
}

struct RewriteLowering {
    providers: Vec<String>,
    clone: syn::Ident,
    append: Option<syn::Ident>,
    push: Option<syn::Ident>,
    direct: BTreeMap<String, syn::Ident>,
}

impl VisitMut for RewriteLowering {
    fn visit_type_path_mut(&mut self, ty: &mut TypePath) {
        if ty.qself.is_none() && ty.path.is_ident("USize") {
            *ty = parse_quote!(usize);
        } else if ty.qself.is_none() && ty.path.is_ident("U8") {
            *ty = parse_quote!(u8);
        } else {
            visit_mut::visit_type_path_mut(self, ty);
        }
    }

    fn visit_expr_mut(&mut self, expr: &mut Expr) {
        visit_mut::visit_expr_mut(self, expr);
        match expr {
            Expr::Return(ret) => {
                if let Some(value) = &mut ret.expr {
                    *value = parse_quote!(Ok(#value));
                }
            }
            Expr::Call(call) => {
                let Expr::Path(ExprPath {
                    qself: None, path, ..
                }) = call.func.as_ref()
                else {
                    return;
                };
                if path.is_ident("call") {
                    let mut args = call.args.iter();
                    let Some(Expr::Lit(syn::ExprLit {
                        lit: syn::Lit::Str(pin),
                        ..
                    })) = args.next()
                    else {
                        return;
                    };
                    let Some(callee) = self.direct.get(&pin.value()) else {
                        return;
                    };
                    args.next();
                    let operands = args.collect::<Vec<_>>();
                    *expr = parse_quote!(#callee(#(#operands),*)?);
                    return;
                }
                let path = native::call_spelling(path);
                match self.providers.iter().position(|name| *name == path) {
                    Some(0) => {
                        let clone = &self.clone;
                        let args = &call.args;
                        *expr = parse_quote!(#clone::<u8>(#args));
                    }
                    Some(1) => {
                        let append = self
                            .append
                            .as_ref()
                            .expect("checked JSON append binding");
                        let mut args = call.args.iter();
                        let output = args.next().expect("checked JSON vector destination");
                        let input = args.next().expect("checked JSON append input");
                        *expr = parse_quote!(#append::<u8>(&mut #output, #input));
                    }
                    Some(2) => {
                        let push = self
                            .push
                            .as_ref()
                            .expect("checked byte-vector push binding");
                        let mut args = call.args.iter();
                        let output = args.next().expect("checked JSON destination");
                        let value = args.next().expect("checked JSON byte");
                        *expr = parse_quote!(#push::<u8>(&mut #output, #value));
                    }
                    None if path == "slice::len" => {
                        let input = call.args.first().expect("checked JSON slice operand");
                        *expr = parse_quote!((#input).len());
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
}
