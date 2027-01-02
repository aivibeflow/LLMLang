//! Native lowering after the entire closed command source has been checked.
use super::{
    guarded_byte_read, native, obligations::ResolvedCall, unified_source, validation, Package,
    Program, Result, Server,
};
use llmlang_spg::{canonical_ast::{DirectCall, PackageCall}, semantic_identity::SemanticFunction};
use std::collections::BTreeMap;
use syn::{
    parse_quote,
    visit_mut::{self, VisitMut},
    Expr, ExprPath, TypePath,
};

/// The first publication is selected by the vector provider's trap edge.
/// Neither a matching package name nor a historical guard grants authority.
pub(super) fn check_links(dependencies: &BTreeMap<String, &Program>, links: &[u8]) -> Result<()> {
    let mut selected = None;
    for (id, &vector) in dependencies {
        for binding in vector.tables["bindings"].values() {
            let Some(row) = binding["impl_hash"].as_str()
                .and_then(|pin| vector.tables["functions"].get(pin))
                .filter(|row| unified_source::is_vector_clone(row)) else { continue };
            let trap = unified_source::vector_clone_trap(row)?;
            let mut providers = dependencies.values().copied().filter(|p| p.name == trap.package_slot);
            let (Some(provider), None) = (providers.next(), providers.next()) else {
                return Err(validation("command guard requires a unique trap publication"));
            };
            unified_source::registered_builtin_selection(provider, &trap, "builtin__trap", ("", ""))?;
            if selected.is_some_and(|(old, prior, _): (&String, &Program, &Program)| {
                old != id || prior.name != provider.name
            }) {
                return Err(validation("ambiguous command guard publications"));
            }
            selected = Some((id, provider, vector));
        }
    }
    let (_, provider, vector) = selected.ok_or_else(|| validation("missing vector publication"))?;
    let expected = [Server::unified_version_hash(provider)?, Server::unified_version_hash(vector)?].concat();
    if links != expected.as_bytes() {
        return Err(validation("command guard links differ from the resolved publications"));
    }
    Ok(())
}

pub(super) fn lower_rewrite(text: &str, references: &[PackageCall], vectors: &[ResolvedCall; 2]) -> Result<syn::Block> {
    let [clone, append] = vectors
        .each_ref()
        .map(|call| native::source_symbol(&call.callee_impl_hash));
    lower(
        text,
        RewriteLowering {
            providers: provider_names(references)?,
            clone,
            append: Some(append),
            push: None,
            direct: BTreeMap::new(),
        },
    )
}

pub(super) fn resolve(
    package: &Package,
    provided: &str,
    calls: Vec<DirectCall>,
) -> Result<Vec<ResolvedCall>> {
    use llmlang_spg::canonical_ast::{
        command_rewrite::{LEAF_SIGNATURE, MULTI_SIGNATURE},
        guard_projector::DISPATCH_SIGNATURE,
    };
    let signatures = if calls.len() == 2 {
        [None, Some(LEAF_SIGNATURE)].as_slice()
    } else {
        [Some(DISPATCH_SIGNATURE), None, Some(MULTI_SIGNATURE)].as_slice()
    };
    calls
        .into_iter()
        .zip(signatures)
        .map(|(reference, wanted)| {
            let row = package.tables["functions"]
                .get(&reference.impl_hash)
                .filter(|row| {
                    row["provided_contract_hash"] == provided
                        && reference.required_contract_hash == provided
                })
                .ok_or_else(|| validation("missing exact command provider or contract"))?;
            let signature = package.function_signature(row).map_err(validation)?;
            if let Some(wanted) = wanted {
                let function =
                    SemanticFunction::from_row(&reference.impl_hash, row).map_err(validation)?;
                let matches_form = function.named_text.is_some_and(|text| {
                    if *wanted == DISPATCH_SIGNATURE {
                        text.command_dispatch_calls()
                            .is_ok_and(|calls| calls.is_some_and(|calls| calls.len() == 2))
                    } else {
                        text.is_command_rewrite()
                    }
                });
                if llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?
                    != *wanted
                    || !matches_form
                    || llmlang_spg::target_scope(row).map_err(validation)? != native::LINUX_X86_64
                {
                    return Err(validation("wrong exact command provider shape or target"));
                }
            } else {
                native::check_direct_target(row)?;
                if !guarded_byte_read::is_field_end(&signature.typed) {
                    return Err(validation(
                        "command dispatcher requires the checked field reader",
                    ));
                }
                guarded_byte_read::checked_lowering(
                    package,
                    provided,
                    &signature.typed,
                    &unified_source::decode_row(package, row)?.body,
                )?;
            }
            Ok(ResolvedCall {
                callee_impl_hash: reference.impl_hash,
                required_contract_hash: reference.required_contract_hash,
                binding: None,
            })
        })
        .collect()
}

pub(super) fn lower_dispatch(
    text: &str,
    references: &[PackageCall],
    calls: &[ResolvedCall],
    clone: &ResolvedCall,
) -> Result<syn::Block> {
    let field_slot = usize::from(calls.len() == 3);
    let direct = calls
        .iter()
        .enumerate()
        .map(|(slot, call)| {
            (
                call.callee_impl_hash.clone(),
                (
                    native::source_symbol(&call.callee_impl_hash),
                    slot == field_slot,
                ),
            )
        })
        .collect();
    lower(
        text,
        RewriteLowering {
            providers: provider_names(references)?,
            clone: native::source_symbol(&clone.callee_impl_hash),
            append: None,
            push: None,
            direct,
        },
    )
}

pub(super) fn lower_json(
    text: &str,
    references: &[PackageCall],
    scan: &ResolvedCall,
    clone: &ResolvedCall,
    append: &ResolvedCall,
    push: &ResolvedCall,
) -> Result<syn::Block> {
    lower(
        text,
        RewriteLowering {
            providers: provider_names(references)?,
            clone: native::source_symbol(&clone.callee_impl_hash),
            append: Some(native::source_symbol(&append.callee_impl_hash)),
            push: Some(native::source_symbol(&push.callee_impl_hash)),
            direct: BTreeMap::from([(
                scan.callee_impl_hash.clone(),
                (native::source_symbol(&scan.callee_impl_hash), false),
            )]),
        },
    )
}

/// Require the exact field reader, scalar helper recognizer and three-byte writer.
pub(super) fn resolve_call_projector(
    package: &Package,
    provided: &str,
    [field, helper, writer]: [DirectCall; 3],
) -> Result<[ResolvedCall; 3]> {
    fn checked<'a>(package: &'a Package, provided: &str, reference: &DirectCall) -> Result<&'a serde_json::Value> {
        let row = package.tables["functions"]
            .get(&reference.impl_hash)
            .filter(|row| row["provided_contract_hash"] == provided && reference.required_contract_hash == provided)
            .ok_or_else(|| validation("missing exact call-projector provider or contract"))?;
        native::check_direct_target(row)?;
        Ok(row)
    }

    unified_source::check_prefix_rewrite_contract(package, provided)?;
    let field_row = checked(package, provided, &field)?;
    let field_signature = package.function_signature(field_row).map_err(validation)?;
    if !guarded_byte_read::is_field_end(&field_signature.typed) {
        return Err(validation("call projector requires the bounded little-endian field reader"));
    }
    guarded_byte_read::checked_lowering(
        package, provided, &field_signature.typed, &unified_source::decode_row(package, field_row)?.body,
    )?;

    let helper_row = checked(package, provided, &helper)?;
    let signature = package.function_signature(helper_row).map_err(validation)?;
    if llmlang_spg::function_signature_text(&signature.typed).map_err(validation)? != "(input: ByteSlice) -> U8" {
        return Err(validation("call projector requires the shared scalar helper recognizer"));
    }
    let [scan, operator] = super::token_guard::checked_binary(package, helper_row)?
        .ok_or_else(|| validation("call projector requires a checked helper recognizer"))?
        .references().collect::<Vec<_>>().try_into()
        .map_err(|_| validation("call-projector helper requires scanner and operator providers"))?;
    let writer_row = checked(package, provided, &writer)?;
    let [writer_scan, _, writer_operator] = super::token_guard::checked_call_operands(package, writer_row)?
        .ok_or_else(|| validation("call projector requires the checked three-byte operand writer"))?;
    if (writer_scan, writer_operator) != (scan, operator) {
        return Err(validation("call-projector parsers require the same exact scanner and operator"));
    }

    Ok([field, helper, writer].map(|reference| ResolvedCall {
        callee_impl_hash: reference.impl_hash,
        required_contract_hash: reference.required_contract_hash,
        binding: None,
    }))
}

/// Emit the complete checked source using the selected byte-vector and local providers.
pub(super) fn lower_call_projector(
    text: &str,
    references: &[PackageCall],
    [field, helper, writer]: &[ResolvedCall; 3],
    [clone, append]: &[ResolvedCall; 2],
) -> Result<syn::Block> {
    let direct = [(field, true), (helper, false), (writer, false)].into_iter()
        .map(|(call, field)| (call.callee_impl_hash.clone(), (native::source_symbol(&call.callee_impl_hash), field)))
        .collect();
    lower(text, RewriteLowering {
        providers: provider_names(references)?,
        clone: native::source_symbol(&clone.callee_impl_hash),
        append: Some(native::source_symbol(&append.callee_impl_hash)),
        push: None,
        direct,
    })
}

fn lower(text: &str, mut lower: RewriteLowering) -> Result<syn::Block> {
    let mut body: syn::Block = syn::parse_str(text).map_err(validation)?;
    lower.visit_block_mut(&mut body);
    let Some(syn::Stmt::Expr(tail, None)) = body.stmts.last_mut() else {
        return Err(validation("missing command rewrite result"));
    };
    *tail = parse_quote!(Ok(#tail));
    Ok(body)
}

fn provider_names(references: &[PackageCall]) -> Result<Vec<String>> {
    let names: Vec<_> = references.iter().map(|r| r.qualified_interface.replace('.', "::")).collect();
    for (i, name) in names.iter().enumerate() {
        if name == "slice::len" || names[..i].contains(name) {
            return Err(validation("ambiguous command vector provider"));
        }
    }
    Ok(names)
}

struct RewriteLowering {
    providers: Vec<String>,
    clone: syn::Ident,
    append: Option<syn::Ident>,
    push: Option<syn::Ident>,
    direct: BTreeMap<String, (syn::Ident, bool)>,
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
                    let Some((callee, field)) = self.direct.get(&pin.value()) else {
                        return;
                    };
                    args.next();
                    if *field {
                        let input = args.next().expect("checked field input");
                        let offset = args.next().expect("checked field offset");
                        *expr = parse_quote!((#callee(#input, #offset as u64)? as usize));
                    } else {
                        let operands = args.collect::<Vec<_>>();
                        *expr = parse_quote!(#callee(#(#operands),*)?);
                    }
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
                            .expect("checked command append binding");
                        let mut args = call.args.iter();
                        let output = args.next().expect("checked command vector destination");
                        let input = args.next().expect("checked command append input");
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
                        let input = call.args.first().expect("checked command slice operand");
                        *expr = parse_quote!((#input).len());
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
}
