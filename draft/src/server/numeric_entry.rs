//! Recheck the closed, typed decimal consumers against exact selected
//! arithmetic, sequence and File bindings before linking their call sites.
use super::{
    changes, native, native_resource::stdio_shape, obligations::ResolvedCall, publication,
    read_prefix, validation, Program, Result, Server,
};
use llmlang_spg::canonical_ast::{
    file_acquisition::FileAcquisition,
    stdio_entry::{Numeric, NumericStorage, StdioEntry},
};
use llmlang_spg::semantic_identity::SemanticFunction;
use llmlang_spg::Package;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use syn::{
    parse_quote,
    visit_mut::{self, VisitMut},
    Expr, ItemFn,
};

mod operation;

// A caller supplies the expected operation. The selected publication supplies
// identity and target. Neither suffices without validating the actual body.
fn check_role(
    name: &str,
    required: &str,
    implementation: &str,
    row: &Value,
    binding: &super::obligations::ResolvedBinding,
) -> Result<()> {
    let function = SemanticFunction::from_row(implementation, row).map_err(validation)?;
    if function.provided_contract_hash != required
        || binding.interface.name != name
        || binding.interface.required_contract_hash != required
        || binding.binding_arch != function.arch
        || binding.binding_os != function.os
    {
        return Err(validation(format!(
            "unreviewed numeric provider for {name}"
        )));
    }
    Ok(())
}

/// A direct edge belongs to the calling package and has no provider
/// selection. Validate the supplied contract and semantic identity before
/// considering its role in the existing checked expression.
pub(super) fn local_calls(
    package: &Package,
    profile: &Numeric,
) -> Result<Vec<(String, ResolvedCall)>> {
    let operators = Numeric::operators().map_err(validation)?;
    if operators.len() != profile.local.len() {
        return Err(validation("missing direct arithmetic references"));
    }
    operators
        .into_iter()
        .zip(&profile.local)
        .map(|((expected, label), reference)| {
            let id = &reference.impl_hash;
            let row = package.tables["functions"]
                .get(id)
                .ok_or_else(|| validation("missing local arithmetic implementation"))?;
            let function = SemanticFunction::from_row(id, row).map_err(validation)?;
            changes::check_exact_function_contract(package, &reference.required_contract_hash)?;
            let body = super::unified_source::decode_row(package, row)?.body;
            if !operation::checked_binary(&body, expected, llmlang_spg::canonical_ast::ScalarType::I64)
                || function.provided_contract_hash != reference.required_contract_hash
                || !function.arch.is_empty()
                || !function.os.is_empty()
            {
                return Err(validation(format!(
                    "wrong local arithmetic reference for {label}"
                )));
            }
            Ok((
                label.to_owned(),
                ResolvedCall {
                    callee_impl_hash: id.clone(),
                    required_contract_hash: reference.required_contract_hash.clone(),
                    binding: None,
                },
            ))
        })
        .collect()
}

pub(super) fn link(
    server: &Server,
    owner: &Program,
    provider: &Program,
    entry: &StdioEntry,
    profile: &Numeric,
    results: &[String; 2],
    source: &str,
    calls: &mut Vec<ResolvedCall>,
    evidence: &mut Value,
) -> Result<ItemFn> {
    let target = native::LINUX_X86_64;
    let file_imports = crate::syscall_contracts::file_imports()?;
    if evidence[crate::receipt_fields::PROVIDER]["imports"] != file_imports {
        return Err(validation(
            "numeric consumer requires exact Linux File premises",
        ));
    }
    if calls.len() != 2 {
        return Err(validation("missing numeric output calls"));
    }
    for (reference, call) in [&entry.stdout, &entry.write].into_iter().zip(calls.iter()) {
        check_role(
            &reference.qualified_interface,
            &reference.required_contract_hash,
            &call.callee_impl_hash,
            &provider.tables["functions"][&call.callee_impl_hash],
            call.binding
                .as_ref()
                .ok_or_else(|| validation("missing numeric output binding"))?,
        )?;
    }
    let package = owner.package();
    let mut proofs = BTreeMap::new();
    let catalog = Server::native_catalog(owner)?;
    let selected_package = provider.package();
    let operations = Numeric::operations().map_err(validation)?;
    for (reference, role) in profile.extra.iter().zip(&operations[2..]) {
        changes::exact_package_requirement_admission(&package)(reference).map_err(validation)?;
        if reference.package_slot != provider.name {
            return Err(validation("unexpected numeric import"));
        }
        let name = &reference.qualified_interface;
        let selected = publication::select_package_binding(provider, reference, name, target)?;
        let id = selected.implementation_hash;
        let row = &provider.tables["functions"][id];
        if selected.interface_hash != reference.required_interface_hash
            || selected.pin.required_contract_hash != reference.required_contract_hash
        {
            return Err(validation(
                "numeric provider interface or contract mismatch",
            ));
        }
        let binding = selected.resolved_dependent_binding(target, &evidence[crate::receipt_fields::PROVIDER])?;
        check_role(
            name,
            &reference.required_contract_hash,
            id,
            row,
            &binding,
        )?;
        let call = ResolvedCall {
            callee_impl_hash: id.into(),
            required_contract_hash: reference.required_contract_hash.clone(),
            binding: Some(binding),
        };
        let mut proof = json!({"implementation":id,"binding":call.binding});
        if matches!(role.as_str(), "input" | "error_output") {
            let file = FileAcquisition::from_body(&row["canonical_body"]).map_err(validation)?;
            if file.record_impl_hash != evidence["file"] || file.error_constant_hash != results[1]
                || file.standard_descriptor != if role == "error_output" { 2 } else { 0 }
            {
                return Err(validation("wrong stdio descriptor or File type"));
            }
            let acquired = stdio_shape::replay_acquisition(server, provider, &selected_package, id, row)?;
            proof["catalog_digest"] = json!(acquired.descriptor_catalog);
            proof["ownership_query_hash"] = json!(acquired.ownership_query_hash);
            proof["cleanup"] = json!(acquired.cleanup);
        } else if role == "read" {
            let transfer = llmlang_spg::canonical_ast::file_transfer::FileTransfer::from_body(
                &row["canonical_body"],
            ).map_err(validation)?;
            if transfer.record_impl_hash != evidence["file"]
                || transfer.outcome_constant_hash.as_ref() != Some(&results[0])
                || transfer.error_constant_hash != results[1]
            {
                return Err(validation("numeric read uses different receiver or result types"));
            }
            let read = read_prefix::replay_staged(server, provider, id, row)?;
            proof["catalog_digest"] =
                read.evidence["provider_correspondence"]["catalog_digest"].clone();
            proof["source_query_hash"] = read.evidence["query_hash"].clone();
            proof["native_query_hash"] = read.native["query_hash"].clone();
        } else if super::shared_call::covers(row) {
            let dependencies = server.dependency_packages(provider)?;
            proof["shared_predicate"] = operation::shared_predicate(
                &selected_package, row, role, &dependencies, target,
            )?;
        } else {
            operation::check(&selected_package, row, role)?;
        }
        proofs.insert(name.clone(), proof);
        calls.push(call);
    }
    for (name, call) in local_calls(&package, profile)? {
        proofs.insert(
            name,
            json!({"implementation":call.callee_impl_hash,
            "required_contract_hash":call.required_contract_hash}),
        );
        calls.push(call);
    }
    let operations = [
        "slice::len",
        "allocation::try_values",
        "allocation::prefix",
        "allocation::capacity",
        "allocation::push",
    ];
    if !operations.iter().all(|op| {
        native::collection_operation_is_intrinsic(op, &package.manifest.language_version, &catalog)
    }) {
        return Err(validation("shadowed numeric operation"));
    }
    evidence["numeric"] = json!({"providers":proofs,"storage":storage(&profile.storage)?});
    lower(entry, profile, source, calls)
}

fn storage(layout: &NumericStorage) -> Result<Value> {
    layout.validate().map_err(validation)?;
    let read = layout.read_capacity as i128;
    // Every append happens after either a successful fit test or a
    // reservation of twice the current capacity. length <= capacity and
    // chunk <= read_capacity <= capacity imply length + chunk <= 2*capacity.
    use super::linear_certificate::{implies, Inequality};
    let bound = |coefficients, upper| Inequality {
        coefficients,
        upper,
    };
    let facts = [
        bound([1, -1, 0], 0),
        bound([0, -1, 0], -read),
        bound([0, 0, 1], read),
        bound([0, 1, 0], (u64::MAX / 2) as i128),
    ];
    if !implies(&facts, &[0, 1, 2], bound([1, -2, 1], 0))
        || !implies(&facts, &[3, 3], bound([0, 2, 0], u64::MAX as i128))
    {
        return Err(validation("unproved record or signed report bound"));
    }
    Ok(
        json!({"variables":["length","capacity","chunk"],"growth":facts,"decimal":layout.decimal_capacity,"failure_before_write":true}),
    )
}

struct Linker {
    pins: BTreeMap<String, (syn::Ident, bool)>,
    used: BTreeSet<String>,
    unknown: Option<String>,
}
impl VisitMut for Linker {
    fn visit_type_mut(&mut self, ty: &mut syn::Type) {
        if let syn::Type::Path(p) = ty {
            if p.path.is_ident("USize") {
                *ty = parse_quote!(usize);
            } else if p.path.is_ident("U64") {
                *ty = parse_quote!(u64);
            } else if p.path.is_ident("U8") {
                *ty = parse_quote!(u8);
            }
        }
    }
    fn visit_expr_mut(&mut self, expr: &mut Expr) {
        visit_mut::visit_expr_mut(self, expr);
        let Expr::Call(call) = expr else { return };
        let Expr::Path(path) = call.func.as_ref() else {
            self.unknown = Some("indirect numeric call".into());
            return;
        };
        let mut name = path
            .path
            .segments
            .iter()
            .map(|s| s.ident.to_string())
            .collect::<Vec<_>>()
            .join(".");
        if name == "call" {
            let mut args = call.args.iter();
            let mut pin = || match args.next()? {
                Expr::Lit(syn::ExprLit { lit: syn::Lit::Str(literal), .. }) => Some(literal.value()),
                _ => None,
            };
            let (Some(id), Some(required)) = (pin(), pin()) else {
                self.unknown = Some("invalid direct pins".into());
                return;
            };
            name = format!("{id}:{required}");
            call.args = args.cloned().collect();
        }
        let args = &call.args;
        if let Some((symbol, fallible)) = self.pins.get(&name) {
            self.used.insert(name.clone());
            *expr = if *fallible {
                parse_quote!(match #symbol(#args){Ok(value)=>value,Err(_)=>return 1i32})
            } else {
                parse_quote!(#symbol(#args))
            };
            return;
        }
        *expr = match name.as_str() {
            "slice.len" => parse_quote!((#args).len()),
            "allocation.try_values" => parse_quote!(crate::llmlang_allocate_values::<u8>(#args)),
            "allocation.prefix" => parse_quote!(crate::llmlang_allocation_prefix(#args)),
            "allocation.capacity" => parse_quote!(crate::llmlang_allocation_capacity(#args)),
            "allocation.push" => parse_quote!(crate::llmlang_allocation_push(#args)),
            "Some" | "Ok" | "Err" => return,
            _ => {
                self.unknown = Some(name);
                return;
            }
        }
    }
}
pub(super) fn lower(
    entry: &StdioEntry,
    profile: &Numeric,
    source: &str,
    calls: &[ResolvedCall],
) -> Result<ItemFn> {
    let mut linker = Linker {
        pins: BTreeMap::new(),
        used: BTreeSet::new(),
        unknown: None,
    };
    if calls.len() != profile.extra.len() + 2 + profile.local.len()
        || profile.local.len() != Numeric::operators().map_err(validation)?.len()
    {
        return Err(validation("incomplete numeric implementation list"));
    }
    if entry.numeric.as_ref() != Some(profile) {
        return Err(validation("inconsistent numeric call profile"));
    }
    let edges = [&entry.stdout, &entry.write].into_iter().chain(&profile.extra);
    let names = edges.zip(Numeric::operations().map_err(validation)?)
        .map(|(edge, role)| (edge.qualified_interface.clone(), matches!(role.as_str(),
            "output" | "write" | "input" | "read" | "error_output" | "digit")))
        .chain(profile.local.iter().map(|edge| (
            format!("{}:{}", edge.impl_hash, edge.required_contract_hash), false,
        )));
    for ((name, fallible), call) in names.zip(calls) {
        llmlang_spg::check_hash(&call.callee_impl_hash).map_err(validation)?;
        if linker.pins.insert(name, (native::source_symbol(&call.callee_impl_hash), fallible)).is_some() {
            return Err(validation("ambiguous entry call"));
        }
    }
    // Lower the very block whose typed edges were checked. Reconstructing a
    // separate program here would discard authored control flow and operands.
    let mut block = syn::parse_str::<syn::Block>(source).map_err(validation)?;
    linker.visit_block_mut(&mut block);
    if let Some(name) = linker.unknown {
        return Err(validation(format!("unknown numeric call {name}")));
    }
    if linker.used.len() != calls.len() {
        return Err(validation("unused numeric provider"));
    }
    Ok(parse_quote!(pub(crate) fn checked_numeric()->i32 #block))
}
