//! Resolve names in the owner's declarations. Direct calls pin the
//! implementation. Imported calls retain only the required public interface
//! until the selected package is independently checked and linked.
use super::*;
use crate::{decimal_write, obligations::ResolvedCall, record_result};
use llmlang_spg::{
    canonical_ast::{DirectCall, PackageCall, RecordCallSignature},
    named_function_text::{record_call::Reference, ScalarReference},
};

fn bad() -> crate::ServerError {
    validation("expected an exact, pure mixed call with a selected Linux x86-64 binding")
}

pub(crate) fn present(row: &Value) -> bool {
    row["canonical_body"]["body"]["kind"] == ast::KIND
        && row["named_text"]["scalar_references"]
            .as_array()
            .is_some_and(|refs| !refs.is_empty())
}

fn authored(package: &Package, owner: &str, name: &str) -> Result<Reference> {
    if let Some(reference) = changes::qualified_call_reference(package, owner, name)? {
        return Ok(Reference::Package(reference));
    }
    let (id, api) = changes::local_interface(package, name)?.ok_or_else(bad)?;
    let mut bindings = package.tables["bindings"].values().filter(|row| {
        row["interface_hash"] == *id && row["arch"] == "x86_64" && row["os"] == "linux"
    });
    let binding = bindings
        .next()
        .filter(|_| bindings.next().is_none())
        .ok_or_else(bad)?;
    let pin = binding["impl_hash"].as_str().ok_or_else(bad)?;
    let row = package.tables["functions"].get(pin).ok_or_else(bad)?;
    if row["function_signature_hash"] != api["function_signature_hash"] {
        llmlang_spg::signature_bindings::check_binding(
            package, api, row, binding["version_hash"].as_str(), native::LINUX_X86_64,
        ).map_err(validation)?;
    }
    Ok(Reference::Direct(DirectCall {
        impl_hash: pin.into(),
        required_contract_hash: api["public_contract_hash"].as_str().ok_or_else(bad)?.into(),
    }))
}

// The caller may consume a public case even when the implementation has
// an empty provided contract. Validate the two identities separately.
fn signature(package: &Package, call: &DirectCall) -> Result<RecordCallSignature> {
    let row = package.tables["functions"]
        .get(&call.impl_hash)
        .ok_or_else(bad)?;
    let sig = package.function_signature(row).map_err(validation)?.typed;
    if row["impl_hash"] != call.impl_hash
        || llmlang_spg::target_scope(row).map_err(validation)? != native::LINUX_X86_64
        || native::requires_unsafe_call(&package.manifest.language_version, &sig, row)
    {
        return Err(bad());
    }
    for hash in [
        call.required_contract_hash.as_str(),
        row["provided_contract_hash"].as_str().ok_or_else(bad)?,
    ] {
        changes::check_exact_function_contract(package, hash)?;
        if !record_result::ordinary_rules(package, hash).is_empty() {
            return Err(bad());
        }
    }
    prototype(&sig)
}

// Use the retained signature even if a provider with its own private
// contract is also present in the combined projection.
fn imported_signature(package: &Package, call: &PackageCall) -> Result<RecordCallSignature> {
    call.validate().map_err(validation)?;
    changes::exact_package_requirement_admission(package)(call).map_err(validation)?;
    if crate::record_call::public_cases(package, &call.required_contract_hash).is_none() {
        return Err(validation(
            "mixed package calls require a public case contract",
        ));
    }
    let retained = crate::record_call::retained_signature(package, call, native::LINUX_X86_64)?;
    prototype(&retained.signature.typed)
}

fn prototype(sig: &Value) -> Result<RecordCallSignature> {
    if ["safety", "type_parameters", "callable_kind"]
        .iter()
        .any(|k| sig.get(k).is_some())
    {
        return Err(bad());
    }
    Ok(RecordCallSignature {
        parameters: sig["parameters"]
            .as_array()
            .ok_or_else(bad)?
            .iter()
            .map(|p| ast::parse_type(&p["type"]).map_err(validation))
            .collect::<Result<_>>()?,
        result: ast::parse_type(&sig["result"]).map_err(validation)?,
    })
}

pub(crate) enum Scope<'a> {
    Owner(&'a str),
    Reopen(&'a NamedFunctionText),
}

pub(super) fn project(
    package: &Package,
    scope: &Scope<'_>,
    typed: &Value,
    source: &str,
    fields: Option<&ast::Catalog>,
    mut visit: impl FnMut(&str, &Reference) -> Result<()>,
) -> Result<(NamedFunctionText, Value)> {
    let mut index = 0;
    let mut failure = None;
    let mut resolve = |name: &str| -> Result<_> {
        let call = match scope {
            Scope::Owner(owner) => authored(package, owner, name)?,
            Scope::Reopen(text) => match text.scalar_references.get(index) {
                Some(ScalarReference::RecordDirect { reference, .. }) => {
                    Reference::Direct(reference.clone())
                }
                Some(ScalarReference::RecordPackage { reference, .. }) => {
                    Reference::Package(reference.clone())
                }
                _ => return Err(bad()),
            },
        };
        index += 1;
        let sig = match &call {
            Reference::Direct(call) => signature(package, call)?,
            Reference::Package(call) => imported_signature(package, call)?,
        };
        visit(name, &call)?;
        Ok((call, sig))
    };
    let projected = ast::project_calls(typed, source, fields, |name| match resolve(name) {
        Ok(pair) => Some(pair),
        Err(error) => {
            failure = Some(error);
            None
        }
    });
    projected.map_err(|err| failure.unwrap_or_else(|| validation(err)))
}

// Resolve source names only in the caller's own declarations. Replaying
// the named references alone cannot establish the authored package slot.
pub(crate) fn check_declaration(local: &Package, owner: &str, row: &Value) -> Result<()> {
    replay(local, owner, row, |_, _| Ok(()))
}

fn replay(
    local: &Package,
    owner: &str,
    row: &Value,
    mut direct: impl FnMut(&str, &DirectCall) -> Result<()>,
) -> Result<()> {
    let sig = local.function_signature(row).map_err(validation)?;
    let source = row["named_text"]["text"].as_str().ok_or_else(bad)?;
    let (text, ast) = project(
        local,
        &Scope::Owner(owner),
        &sig.typed,
        source,
        None,
        |name, call| match call {
            Reference::Direct(r) => direct(name, r),
            Reference::Package(_) => Ok(()),
        },
    )?;
    if serde_json::to_value(text)? != row["named_text"] || ast != row["canonical_body"] {
        return Err(bad());
    }
    Ok(())
}

fn selected_direct(
    package: &Package,
    catalog: &native::Catalog,
    name: &str,
    call: &DirectCall,
) -> Result<Vec<ResolvedCall>> {
    let direct = ResolvedCall {
        callee_impl_hash: call.impl_hash.clone(),
        required_contract_hash: call.required_contract_hash.clone(),
        binding: None,
    };
    decimal_write::select_named_bindings(
        package,
        catalog,
        [direct],
        [changes::selected_local_name(catalog, name)?],
    )
}

// Only direct edges have caller-owned compatibility obligations.
pub(crate) fn select(
    local: &Package,
    owner: &str,
    row: &Value,
    catalog: &native::Catalog,
) -> Result<BTreeSet<ResolvedCall>> {
    let mut edges = BTreeSet::new();
    replay(local, owner, row, |name, call| {
        edges.extend(selected_direct(local, catalog, name, call)?);
        Ok(())
    })?;
    Ok(edges)
}

pub(crate) fn reference_ir(package: &Package, row: &Value) -> Result<Value> {
    super::super::checked_row(package, row)?.ok_or_else(bad)?;
    let text: NamedFunctionText = serde_json::from_value(row["named_text"].clone())?;
    let mut edges = Vec::new();
    for entry in text.scalar_references {
        edges.push(match entry {
            ScalarReference::RecordDirect { reference, .. } => serde_json::json!({
                "callee_impl_hash":reference.impl_hash,
                "required_contract_hash":reference.required_contract_hash
            }),
            ScalarReference::RecordPackage { reference, .. } => serde_json::json!({
                "package_call":reference,"arguments":[]
            }),
            _ => return Err(bad()),
        });
    }
    Ok(Value::Array(edges))
}

pub(crate) fn check_target(package: &Package, row: &Value, reference: &Reference) -> Result<()> {
    let call = match reference {
        Reference::Direct(r) => r,
        Reference::Package(r) => {
            imported_signature(package, r)?;
            return Ok(());
        }
    };
    if !package.tables["verification_obligations"]
        .values()
        .any(|o| {
            o["kind"] == "call_compatibility"
                && o["caller_impl_hash"] == row["impl_hash"]
                && o["callee_impl_hash"] == call.impl_hash
                && o["caller_required_contract_hash"] == call.required_contract_hash
        })
    {
        return Err(validation("missing checked mixed call edge"));
    }
    Ok(())
}

// Link using the executable walk's owner-specific selection. The retained
// requirement alone does not identify a provider in the combined graph.
fn selected_import(
    package: &Package,
    caller: &str,
    reference: &PackageCall,
    bindings: &native::CallBindings,
    target: native::Target<'_>,
) -> Result<ResolvedCall> {
    let site = (caller.to_owned(), reference.clone());
    let pin = bindings.package_links.get(&site)
        .ok_or_else(|| validation("missing selected mixed package link"))?;
    let binding = bindings.dependent_bindings.get(&site)
        .ok_or_else(|| validation("missing selected mixed package binding"))?;
    if (binding.target_arch.as_str(), binding.target_os.as_str()) != target
        || (binding.binding_arch.as_str(), binding.binding_os.as_str()) != target
        || binding.provider_inputs_hash.is_none()
    {
        return Err(validation("changed mixed package interface or target"));
    }
    // The linked view retains both revisions by hash. Replay containment
    // against the selected public pin, keeping the caller's own requirement.
    crate::dependency_upgrade::mixed_case_refinement(
        package, package, reference, &binding.interface,
    )?;
    let callee = package.tables["functions"].get(pin).ok_or_else(bad)?;
    // The public prototype may name a structure under a sum. Compare
    // the resolved signature, including all nested declaration pins.
    let retained = crate::record_call::retained_signature(package, reference, target)?;
    if callee["impl_hash"] != *pin
        || package.function_signature(callee).map_err(validation)? != retained.signature
        || llmlang_spg::target_scope(callee).map_err(validation)? != target
    {
        return Err(validation("changed mixed package provider signature or target"));
    }
    Ok(ResolvedCall {
        callee_impl_hash: pin.clone(),
        required_contract_hash: reference.required_contract_hash.clone(),
        binding: Some(binding.clone()),
    })
}

// Rewrite both kinds of call in one pass. Each emitted symbol comes from
// the same edge that adds its provider to the native compilation closure.
pub(crate) fn linked_edges(
    package: &Package,
    row: &Value,
    bindings: &native::CallBindings,
    target: native::Target<'_>,
    body: &mut syn::Block,
) -> Result<BTreeSet<ResolvedCall>> {
    if target != native::LINUX_X86_64 {
        return Err(bad());
    }
    let caller = row["impl_hash"].as_str().ok_or_else(bad)?;
    let named: NamedFunctionText = serde_json::from_value(row["named_text"].clone())?;
    let mut edges = BTreeSet::new();
    let mut links = BTreeMap::new();
    let sig = package.function_signature(row).map_err(validation)?;
    project(
        package,
        &Scope::Reopen(&named),
        &sig.typed,
        &named.text,
        None,
        |name, call| {
            let edge = match call {
                Reference::Direct(r) => {
                    let catalog = bindings.interfaces.get(caller).ok_or_else(bad)?;
                    selected_direct(package, catalog, name, r)?.pop().ok_or_else(bad)?
                }
                Reference::Package(r) => selected_import(package, caller, r, bindings, target)?,
            };
            let callee = package.tables["functions"]
                .get(&edge.callee_impl_hash)
                .ok_or_else(bad)?;
            if callee["canonical_body"]["body"]["kind"] != ast::KIND {
                return Err(validation(
                    "mixed source linking requires a structural sum provider",
                ));
            }
            links.insert(name.to_owned(), native::source_symbol(&edge.callee_impl_hash));
            edges.insert(edge);
            Ok(())
        },
    )?;
    link(body, links)?;
    Ok(edges)
}

fn link(body: &mut syn::Block, links: BTreeMap<String, syn::Ident>) -> Result<()> {
    use syn::visit_mut::VisitMut;
    struct Emit {
        links: BTreeMap<String, syn::Ident>,
        used: BTreeSet<String>,
    }
    impl VisitMut for Emit {
        fn visit_expr_call_mut(&mut self, call: &mut syn::ExprCall) {
            if let syn::Expr::Path(path) = call.func.as_ref() {
                if let Some(name) = llmlang_spg::named_function_text::plain_qualified_call(path) {
                    if let Some(symbol) = self.links.get(&name) {
                        self.used.insert(name);
                        // A caller may bind the emitted symbol as a parameter, local or pattern.
                        call.func = Box::new(syn::parse_quote!(self::#symbol));
                    }
                }
            }
            syn::visit_mut::visit_expr_call_mut(self, call);
        }
    }
    let mut emit = Emit {
        links,
        used: BTreeSet::new(),
    };
    emit.visit_block_mut(body);
    if emit.used.len() != emit.links.len() {
        return Err(bad());
    }
    Ok(())
}
