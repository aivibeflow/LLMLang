//! Resolve scalar leaves in a sum body without putting selected package
//! implementations in the stored caller. Local names freeze to exact pins.
use super::{changes, native, validation, Package, Result};
use crate::{obligations::ResolvedCall, scalar_source, unified_source};
use llmlang_spg::{
    canonical_ast as ast,
    named_function_text::{plain_qualified_call, NamedFunctionText, ScalarReference},
    unified_imports::slot_prefixes_interface,
};
use quote::ToTokens;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use syn::{parse_quote, visit_mut::VisitMut, Expr};

pub(crate) fn present(row: &Value) -> bool {
    row["named_text"]["scalar_references"].as_array().is_some_and(|refs| !refs.is_empty())
}

// Recheck retained scalar calls while only the caller's declarations
// are visible, before merging the selected provider's import slots.
pub(crate) fn check_declaration(package: &Package, owner: &str, row: &Value) -> Result<()> {
    let signature = package.function_signature(row).map_err(validation)?;
    if !super::concrete_sum(row, &signature.typed) { return Ok(()); }
    let named: NamedFunctionText = serde_json::from_value(row["named_text"].clone())?;
    for entry in &named.scalar_references {
        if let ScalarReference::Package { reference, .. } = entry {
            let selected = changes::qualified_call_reference(package, owner, &reference.qualified_interface)?;
            if selected.as_ref() != Some(reference) {
                return Err(validation("scalar sum import differs from the declared requirement"));
            }
        }
    }
    Ok(())
}

pub(crate) fn pin_local(package: &Package, owner: &str, source: &str) -> Result<String> {
    if !scalar_source::has_qualified_calls(source) { return Ok(source.into()); }
    let mut syntax: syn::Block = syn::parse_str(source).map_err(validation)?;
    struct Local<'a> {
        package: &'a Package,
        owner: &'a str,
        invalid: bool,
    }
    impl VisitMut for Local<'_> {
        fn visit_expr_call_mut(&mut self, call: &mut syn::ExprCall) {
            syn::visit_mut::visit_expr_call_mut(self, call);
            let Expr::Path(path) = call.func.as_ref() else { return };
            let Some(name) = plain_qualified_call(path) else { return };
            if !matches!(slot_prefixes_interface(self.owner, &name), Ok(true)) { return; }
            match changes::qualified_call_reference(self.package, self.owner, &name) {
                Ok(None) => {}
                Ok(Some(_)) => return,
                Err(_) => { self.invalid = true; return; }
            }
            let tables = &self.package.tables;
            let Ok(Some((_, interface))) = changes::local_interface(self.package, &name)
                else { self.invalid = true; return };
            let mut selected = tables["bindings"].values()
                .filter(|b| b["interface_hash"] == interface["interface_hash"]);
            let Some(binding) = selected.next() else { self.invalid = true; return };
            if selected.next().is_some()
                || binding["arch"] != "" || binding["os"] != "" || !call.attrs.is_empty()
                || tables["imports"].values().any(|r| r["library"] == self.owner)
            {
                self.invalid = true;
                return;
            }
            let Some(pin) = binding["impl_hash"].as_str() else { self.invalid = true; return };
            let Some(contract) = interface["public_contract_hash"].as_str() else { self.invalid = true; return };
            if !tables["functions"].get(pin).is_some_and(|row|
                row["function_signature_hash"] == interface["function_signature_hash"]
                && row["provided_contract_hash"] == contract)
            {
                self.invalid = true;
                return;
            }
            let args = &call.args;
            *call = parse_quote!(call(#pin, #contract, #args));
        }
    }
    let mut resolve = Local { package, owner, invalid: false };
    resolve.visit_block_mut(&mut syntax);
    if resolve.invalid { return Err(validation("expected one exact portable local scalar binding")); }
    Ok(syntax.into_token_stream().to_string())
}

pub(super) fn imports(package: &Package, source: &str, retained: Option<&NamedFunctionText>)
    -> Result<BTreeMap<String, ast::PackageCall>>
{
    let mut refs = BTreeMap::new();
    let mut add = |reference: &ast::PackageCall| -> Result<()> {
        if refs.insert(reference.qualified_interface.replace("::", "."), reference.clone()).is_some() {
            return Err(validation("ambiguous sum package call"));
        }
        Ok(())
    };
    if let Some(named) = retained {
        for entry in &named.scalar_references {
            if let ScalarReference::Package { reference, .. } = entry {
                changes::exact_package_requirement_admission(package)(reference).map_err(validation)?;
                add(reference)?;
            }
        }
    } else if scalar_source::has_qualified_calls(source) {
        let catalog = scalar_source::unified_requirement_context(package, source)?
            .ok_or_else(|| validation("missing scalar sum import requirement"))?;
        for reference in catalog.packages().keys() {
            add(reference)?;
        }
    }
    Ok(refs)
}

pub(super) fn check(package: &Package, text: &NamedFunctionText) -> Result<()> {
    let mut pins = Vec::new();
    for entry in &text.scalar_references {
        let (contract, sig) = match entry {
            ScalarReference::Direct { reference, signature } => {
                pins.push((reference.impl_hash.clone(), reference.required_contract_hash.clone()));
                (&reference.required_contract_hash, signature)
            }
            ScalarReference::Package { reference, signature } => (&reference.required_contract_hash, signature),
            _ => return Err(validation("non-scalar sum call")),
        };
        changes::check_exact_function_contract(package, contract)?;
        if sig.parameters.iter().chain([&sig.result]).any(|t| !matches!(t, ast::ScalarType::Bool | ast::ScalarType::I32))
            || package.tables["contract_rules"].values().any(|rule| rule["contract_hash"] == *contract
                && !matches!(rule["kind"].as_str(), Some("requires" | "ensures")))
        {
            return Err(validation("sum calls require ordinary Bool/I32 scalar contracts"));
        }
    }
    ast::build_exact_scalar_call_catalog(&package.manifest, &package.tables["functions"],
        &package.tables["function_signatures"], &pins, ("", ""), changes::exact_direct_contract_admission(package))
        .map_err(validation)?;
    Ok(())
}

// The ordinary checked scalar channel stays outside the user sum. This
// pass runs after explicit user-sum propagation has become match/return.
pub(crate) fn link(package: &Package, row: &Value, bindings: &native::CallBindings,
    target: native::Target<'_>, mut body: syn::Block) -> Result<(syn::Block, BTreeSet<ResolvedCall>)> {
    let named: NamedFunctionText = serde_json::from_value(row["named_text"].clone())?;
    let caller = row["impl_hash"].as_str().ok_or_else(|| validation("missing sum caller"))?;
    let mut links = BTreeMap::new();
    let mut resolved = BTreeSet::new();
    for entry in named.scalar_references {
        let (key, pin, contract, expected) = match entry {
            ScalarReference::Direct { reference, signature } =>
                (reference.impl_hash.clone(), reference.impl_hash, reference.required_contract_hash, signature),
            ScalarReference::Package { reference, signature } => {
                let pin = bindings.package_links.get(&(caller.into(), reference.clone()))
                    .ok_or_else(|| validation("missing exact sum provider link"))?;
                (reference.qualified_interface.replace("::", "."), pin.clone(), reference.required_contract_hash, signature)
            }
            _ => return Err(validation("unexpected sum link")),
        };
        let callee = package.tables["functions"].get(&pin).ok_or_else(|| validation("missing sum provider"))?;
        if key == pin { native::check_direct_target(callee)?; }
        native::require_function_target(callee, target)?;
        let actual = ast::scalar_signature_from_row(&package.manifest, callee["function_signature_hash"]
            .as_str().ok_or_else(|| validation("missing sum provider signature"))?, &package.tables["function_signatures"])
            .map_err(validation)?;
        if actual != expected || !unified_source::is_unified_row(package, callee)
            || unified_source::is_total_row(package, callee)? || unified_source::primitive_name(callee)?.is_some()
        {
            return Err(validation("sum provider is not an ordinary checked scalar"));
        }
        links.insert(key, native::source_symbol(&pin));
        resolved.insert(ResolvedCall { callee_impl_hash: pin, required_contract_hash: contract, binding: None });
    }
    struct Emit {
        links: BTreeMap<String, syn::Ident>,
        used: BTreeSet<String>,
    }
    impl VisitMut for Emit {
        fn visit_expr_mut(&mut self, value: &mut Expr) {
            syn::visit_mut::visit_expr_mut(self, value);
            if let Expr::Return(ret) = value {
                if let Some(result) = &ret.expr {
                    *value = parse_quote!(return Ok(#result));
                }
                return;
            }
            let Expr::Call(call) = value else { return };
            let Expr::Path(path) = call.func.as_ref() else { return };
            let mut args = call.args.iter();
            let key = if path.path.is_ident("call") {
                let Some(Expr::Lit(syn::ExprLit { lit: syn::Lit::Str(pin), .. })) = args.next() else { return };
                args.next();
                pin.value()
            } else if let Some(name) = plain_qualified_call(path) { name } else { return };
            if let Some(symbol) = self.links.get(&key) {
                self.used.insert(key);
                *value = parse_quote!(self::#symbol(#(#args),*)?);
            }
        }
    }
    let mut emit = Emit { links, used: BTreeSet::new() };
    emit.visit_block_mut(&mut body);
    if emit.used.len() != emit.links.len() { return Err(validation("unconsumed native sum link")); }
    Ok((parse_quote!({ Ok(#body) }), resolved))
}
