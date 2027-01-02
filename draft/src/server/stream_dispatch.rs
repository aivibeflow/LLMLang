//! Resolve typed local pins in their caller's catalog and package calls
//! against the selected publication. Rebuild native code from the same tree.
use super::{native, obligations::ResolvedCall, validation, Package, Result};
use llmlang_spg::{
    canonical_ast::{dispatch, ordinary_run_frame::Acquisition, DirectCall, PackageCall, RecordCallSignature},
    named_function_text::{NamedFunctionText, ScalarReference},
};
use serde_json::Value;
use std::collections::BTreeSet;
pub(super) fn covers(row: &Value) -> bool {
    row["canonical_body"]["body"]["kind"] == dispatch::KIND
}
pub(super) fn uses_file(row: &Value, call: &PackageCall) -> Result<bool> {
    dispatch::uses_file(call, &row["canonical_body"]).map_err(validation)
}

fn split_imports(row: &Value, imports: Vec<PackageCall>) -> Result<(Vec<PackageCall>, Vec<PackageCall>)> {
    let (mut files, mut vectors) = (Vec::new(), Vec::new());
    for call in imports {
        if uses_file(row, &call)? {
            files.push(call);
        } else {
            vectors.push(call);
        }
    }
    Ok((files, vectors))
}

fn declaration(package: &Package, pin: &DirectCall) -> Result<RecordCallSignature> {
    let row = package.tables["functions"]
        .get(&pin.impl_hash)
        .ok_or_else(|| validation("unknown stream implementation pin"))?;
    if !llmlang_spg::canonical_ast::byte_program::refusal::direct(&pin.required_contract_hash)
        || row["provided_contract_hash"] != pin.required_contract_hash
        || row["named_text"].is_null()
        || !matches!(
            llmlang_spg::target_scope(row).map_err(validation)?,
            ("", "") | native::LINUX_X86_64
        )
        || super::unified_source::is_total_row(package, row)?
    {
        return Err(validation("incorrect checked stream declaration"));
    }
    let sig = package.function_signature(row).map_err(validation)?;
    let text = llmlang_spg::function_signature_text(&sig.typed).map_err(validation)?;
    let sig = dispatch::signature(&text).map_err(validation)?;
    if sig.parameters.len() == 8 && !covers(row) {
        return Err(validation("missing checked stream command"));
    }
    Ok(sig)
}
fn invalid(e: impl std::fmt::Display) -> llmlang_spg::Error {
    llmlang_spg::Error::Invalid(e.to_string())
}
pub(super) fn author(
    package: &Package,
    sig: &str,
    source: &str,
    contract: &str,
) -> Result<(NamedFunctionText, Value)> {
    super::changes::check_exact_function_contract(package, contract)?;
    if !dispatch::assurance::admitted(contract, sig.ends_with(" -> ExitStatus")) {
        return Err(validation("invalid stream dispatch contract"));
    }
    NamedFunctionText::from_dispatch(
        source,
        sig,
        &|p| declaration(package, p).map_err(invalid),
        &|name| {
            let call = super::changes::io_requirement(package,name)
                .map_err(invalid)?;
            Ok((call, quote::format_ident!("provider")))
        },
        Acquisition::Signatures(&package.tables["function_signatures"]),
    )
    .map_err(validation)
}
pub(super) fn direct(package: &Package, row: &Value) -> Result<Vec<ResolvedCall>> {
    let (pins, _) = dispatch::decode(&row["canonical_body"]).map_err(validation)?;
    pins.into_iter()
        .map(|r| {
            let ScalarReference::RecordDirect {
                reference,
                signature,
            } = r
            else {
                return Err(validation("expected direct stream pin"));
            };
            if declaration(package, &reference)? != signature {
                return Err(validation("stream signature mismatch"));
            }
            if llmlang_spg::target_scope(&package.tables["functions"][&reference.impl_hash])
                .map_err(validation)?
                == ("", "")
            {
                native::check_direct_target(&package.tables["functions"][&reference.impl_hash])?
            }
            Ok(ResolvedCall {
                callee_impl_hash: reference.impl_hash,
                required_contract_hash: reference.required_contract_hash,
                binding: None,
            })
        })
        .collect()
}
pub(super) fn selected_calls(
    package: &Package,
    row: &Value,
    bindings: &native::CallBindings,
    target: native::Target<'_>,
) -> Result<BTreeSet<ResolvedCall>> {
    let id = row["impl_hash"]
        .as_str()
        .ok_or_else(|| validation("missing stream caller"))?;
    let catalog = bindings
        .interfaces
        .get(id)
        .ok_or_else(|| validation("missing stream catalog"))?;
    let sig = llmlang_spg::function_signature_text(
        &package.function_signature(row).map_err(validation)?.typed,
    )
    .map_err(validation)?;
    if !dispatch::assurance::admitted(
        row["provided_contract_hash"].as_str().unwrap_or_default(),
        sig.ends_with(" -> ExitStatus"),
    ) {
        return Err(validation("incorrect scoped dispatch contract"));
    }
    if !native::slice_len_is_intrinsic(&package.manifest.language_version, catalog) {
        return Err(validation("missing intrinsic length"));
    }
    let calls =
        super::bootstrap_row_projector::select_bindings(package, catalog, direct(package, row)?)?;
    let (_, imports) = dispatch::decode(&row["canonical_body"]).map_err(validation)?;
    let mut selected = super::file_buffer::select_io(
        package,
        row,
        bindings,
        target,
        split_imports(row, imports)?.0,
    )?;
    selected.extend(calls);
    Ok(selected)
}
pub(super) fn lower(
    package: &Package,
    row: &Value,
    bindings: &native::CallBindings,
    target: native::Target<'_>,
) -> Result<(syn::Block, BTreeSet<ResolvedCall>)> {
    let mut calls = selected_calls(package, row, bindings, target)?;
    let id = row["impl_hash"]
        .as_str()
        .ok_or_else(|| validation("missing stream caller"))?;
    let named: NamedFunctionText =
        serde_json::from_value(row["named_text"].clone()).map_err(validation)?;
    let sig = llmlang_spg::function_signature_text(
        &package.function_signature(row).map_err(validation)?.typed,
    )
    .map_err(validation)?;
    let body = syn::parse_str(&named.text).map_err(validation)?;
    let p = dispatch::project(
        &sig,
        &body,
        &|pin| declaration(package, pin).map_err(invalid),
        &|name| {
            let call = named
                .package_references
                .iter()
                .find(|r| r.qualified_interface == name)
                .ok_or_else(|| invalid("missing stream requirement"))?;
            let provider = bindings
                .package_links
                .get(&(id.into(), call.clone()))
                .ok_or_else(|| invalid("missing stream provider"))?;
            Ok((call.clone(), native::source_symbol(provider)))
        },
        Acquisition::Signatures(&package.tables["function_signatures"]),
    )
    .map_err(validation)?;
    if p.ast != row["canonical_body"]
        || p.imports != named.package_references
        || p.direct != named.scalar_references
    {
        return Err(validation("changed stream body or references"));
    }
    calls.extend(native::bootstrap_vector_providers(
        package,
        row,
        split_imports(row, p.imports)?.1,
        bindings,
        target,
        &mut BTreeSet::new(),
    )?);
    Ok((p.code, calls))
}

/// Ordinary launchers have their own admission rules. Route a hosted
/// command invocation by its call shape, independent of identifier spelling.
pub(super) fn calls_command(source: &str) -> bool {
    use syn::visit_mut::VisitMut;
    struct Calls(bool);
    impl VisitMut for Calls {
        fn visit_expr_call_mut(&mut self, e: &mut syn::ExprCall) {
            if e.args.len() == 10
                && matches!(&*e.func,syn::Expr::Path(p) if p.path.is_ident("call"))
            {
                self.0 = true
            }
            syn::visit_mut::visit_expr_call_mut(self, e)
        }
    }
    let Ok(mut block) = syn::parse_str::<syn::Block>(source) else {
        return false;
    };
    let mut calls = Calls(false);
    calls.visit_block_mut(&mut block);
    calls.0
}

/// A whole dispatch graph on a single line makes each rustc diagnostic
/// include the entire graph. Break only at token boundaries, before the
/// assembled-source checks, preserving string and byte literal content.
pub(super) fn diagnostic_lines(source: &str) -> Result<String> {
    use proc_macro2::{Delimiter, TokenStream, TokenTree};
    fn collect(tokens: TokenStream, ends: &mut Vec<usize>) {
        for token in tokens {
            match token {
                TokenTree::Group(group) => {
                    if group.delimiter() == Delimiter::Brace {
                        ends.push(group.span_open().byte_range().end)
                    }
                    collect(group.stream(), ends);
                    if group.delimiter() == Delimiter::Brace {
                        ends.push(group.span_close().byte_range().end)
                    }
                }
                TokenTree::Punct(p) if p.as_char() == ';' => ends.push(p.span().byte_range().end),
                _ => {}
            }
        }
    }
    let mut ends = vec![];
    collect(source.parse().map_err(validation)?, &mut ends);
    let mut output = String::with_capacity(source.len() + ends.len());
    let mut pos = 0;
    for end in ends {
        output.push_str(
            source
                .get(pos..end)
                .ok_or_else(|| validation("invalid generated source range"))?,
        );
        output.push('\n');
        pos = end;
    }
    output.push_str(&source[pos..]);
    Ok(output)
}
