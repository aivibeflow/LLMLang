//! Compatibility evidence for a shared generic call whose result is returned
//! or compared. The caller supplies the substitution, the target walk selects
//! the implementation, and the provider supplies the operation's semantics.
use super::{
    changes, native, obligations::ResolvedCall, publication, unified_source, validation, Package, Program,
    Result,
};
use llmlang_spg::{
    canonical_ast::{Expression, PackageCall, PackageCallSignature, Statement},
    semantic_identity::SemanticFunction,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub(super) fn covers(row: &Value) -> bool {
    let Some(value) = row.pointer("/canonical_body/body/statements/0/value") else {
        return false;
    };
    let call = if value["kind"] == "compare" {
        &value["left"]
    } else {
        value
    };
    call["kind"] == "package_call" && call["signature"].get("shared_declaration").is_some()
}

fn invalid() -> super::ServerError {
    validation("shared call differs from its retained declaration or selected binding")
}

pub(super) struct Instance {
    caller: String,
    scope: (String, String),
    reference: PackageCall,
    version: String,
    arguments: Value,
}

pub(super) fn instance(package: &Package, row: &Value) -> Result<Instance> {
    let key = row["impl_hash"].as_str().ok_or_else(invalid)?;
    let function = SemanticFunction::from_row(key, row).map_err(validation)?;
    if function.named_text.is_none() || !llmlang_spg::valid_binding_target(&function.arch, &function.os) {
        return Err(invalid());
    }
    package.function_signature(row).map_err(validation)?;
    let envelope = unified_source::decode_row(package, row)?;
    let [Statement::Return { value }] = envelope.body.statements.as_slice() else {
        return Err(invalid());
    };
    let call = match value {
        Expression::Compare { left, .. } => left.as_ref(),
        _ => value,
    };
    let Expression::PackageCall {
        reference,
        signature: PackageCallSignature::GenericShared { type_arguments, .. },
        ..
    } = call
    else {
        return Err(invalid());
    };
    let (retained, version) =
        changes::qualified_package_requirement(package, &reference.qualified_interface, invalid)?
            .ok_or_else(invalid)?;
    if retained != *reference || function.provided_contract_hash != reference.required_contract_hash {
        return Err(invalid());
    }
    changes::check_exact_function_contract(package, &function.provided_contract_hash)?;
    if package.tables["contract_rules"]
        .values()
        .any(|r| r["contract_hash"] == function.provided_contract_hash)
    {
        return Err(validation("shared primitive calls require a rule-free contract"));
    }
    Ok(Instance {
        caller: function.impl_hash,
        scope: (function.arch, function.os),
        reference: retained,
        version,
        arguments: json!(type_arguments),
    })
}

impl Instance {
    pub(super) fn reference_ir(&self) -> Value {
        json!({"package_call": self.reference})
    }

    /// Recover the exact selected edge independently of the merged function
    /// table. Never assign primitive semantics based on a matching prototype.
    pub(super) fn select(
        &self,
        caller: &str,
        target: native::Target<'_>,
        bindings: &native::CallBindings,
        providers: &BTreeMap<String, &Program>,
    ) -> Result<ResolvedCall> {
        if self.caller != caller {
            return Err(invalid());
        }
        let reference = &self.reference;
        let provider = self.provider(providers)?;
        let (edge, _) = self.resolve(provider, target)?;
        let key = (caller.to_owned(), reference.clone());
        if bindings.package_links.get(&key) != Some(&edge.callee_impl_hash)
            || bindings.dependent_bindings.get(&key) != edge.binding.as_ref()
        {
            return Err(invalid());
        }
        Ok(edge)
    }

    fn provider<'a>(&self, providers: &BTreeMap<String, &'a Program>) -> Result<&'a Program> {
        let mut matching = providers.values().copied().filter(|p| p.name == self.reference.package_slot);
        let (Some(provider), None) = (matching.next(), matching.next()) else { return Err(invalid()) };
        Ok(provider)
    }

    fn resolve(&self, provider: &Program, target: native::Target<'_>) -> Result<(ResolvedCall, &'static str)> {
        let reference = &self.reference;
        if provider.name != reference.package_slot || !self.supports(target) {
            return Err(invalid());
        }
        let selected =
            publication::select_package_binding(provider, reference, &reference.qualified_interface, target)?;
        let binding = selected.resolved_dependent_binding(target, &provider.publication_inputs()?)?;
        if binding.interface.version_hash != self.version {
            return Err(invalid());
        }
        let edge = ResolvedCall {
            callee_impl_hash: selected.implementation_hash.into(),
            required_contract_hash: reference.required_contract_hash.clone(),
            binding: Some(binding),
        };
        Ok((edge, selected.source_registration.ok_or_else(invalid)?))
    }

    /// A rule-free public contract still needs the exact target assumption.
    pub(super) fn dependency(
        &self, provider: &Program, package: &Package, call: &PackageCall,
        implementation: &str, target: native::Target<'_>, check: &mut Value,
    ) -> Result<()> {
        let (edge, name) = self.resolve(provider, target)?;
        if *call != self.reference || implementation != edge.callee_impl_hash {
            return Err(invalid());
        }
        self.review(package, edge, name, target, check)
    }

    /// Reconstruct the operation premise when an outer caller relies on
    /// the semantics of an imported observation, not just its result type.
    pub(super) fn premise(
        &self, providers: &BTreeMap<String, &Program>, target: native::Target<'_>,
    ) -> Result<Value> {
        let provider = self.provider(providers)?;
        let (edge, name) = self.resolve(provider, target)?;
        let mut check = json!({
            "caller_impl_hash":self.caller, "impl_hash":edge.callee_impl_hash,
            "interface":self.reference,
        });
        self.review(&provider.package(), edge, name, target, &mut check)?;
        Ok(check)
    }

    fn review(
        &self, package: &Package, edge: ResolvedCall, name: &str, target: native::Target<'_>, check: &mut Value,
    ) -> Result<()> {
        let implementation = edge.callee_impl_hash.as_str();
        let arguments = self.arguments(package, &edge)?;
        let facts = super::primitive_contracts::resolve(
            package, &[implementation].into(), &BTreeMap::new(), target,
        )?;
        if !facts.missing.is_empty() {
            return Err(validation("missing reviewed shared operation for target"));
        }
        let [fact] = facts.rows.as_slice() else { return Err(invalid()) };
        if fact["status"] != "ASSUMED" || fact["primitive"] != name
            || fact["implementation_hash"] != implementation
            || fact["primitive_contract"]["requires"] != json!([])
            || fact["primitive_contract"]["effects"] != json!([])
        {
            return Err(invalid());
        }
        check["outcomes"] = fact["primitive_contract"]["outcomes"].clone();
        check["type_arguments"] = arguments;
        check["binding"] = json!(edge.binding);
        check["obligation"] = json!("dependency_compatibility");
        check["refinement_proof"] = json!("identical_empty_contract");
        check["implementation_proof"] = json!({
            "backend":"primitive_registry", "status":"ASSUMED",
            "primitive_contract_hash":fact["primitive_contract_hash"],
            "runtime_digest":fact["primitive_runtime_digest"],
        });
        check["assumptions"] = json!([fact["primitive_contract_hash"]]);
        Ok(())
    }

    fn supports(&self, target: native::Target<'_>) -> bool {
        llmlang_spg::BUILD_TARGETS.contains(&target)
            && llmlang_spg::target_matches((&self.scope.0, &self.scope.1), target)
    }

    pub(super) fn arguments(&self, package: &Package, call: &ResolvedCall) -> Result<Value> {
        let binding = call.binding.as_ref().ok_or_else(invalid)?;
        let row = package.tables["functions"]
            .get(&call.callee_impl_hash)
            .ok_or_else(invalid)?;
        let callee = SemanticFunction::from_row(&call.callee_impl_hash, row).map_err(validation)?;
        if !self.supports((&binding.target_arch, &binding.target_os))
            || callee.function_signature_hash != self.reference.function_signature_hash
            || callee.provided_contract_hash != self.reference.required_contract_hash
            || callee.canonical_body["body"]["kind"] != llmlang_spg::primitive::SOURCE
            || !callee.arch.is_empty()
            || !callee.os.is_empty()
        {
            return Err(invalid());
        }
        let signature = package.function_signature(row).map_err(validation)?;
        let declaration = llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?;
        llmlang_spg::primitive::selected_wrapper(&package.manifest, &callee, &declaration)
            .map_err(validation)?;
        if call.required_contract_hash != self.reference.required_contract_hash
            || binding.interface.name != self.reference.qualified_interface
            || binding.interface.interface_hash != self.reference.required_interface_hash
            || binding.interface.required_contract_hash != self.reference.required_contract_hash
            || binding.interface.version_hash != self.version
            || !binding.binding_arch.is_empty()
            || !binding.binding_os.is_empty()
        {
            return Err(invalid());
        }
        llmlang_spg::check_hash(binding.provider_inputs_hash.as_deref().ok_or_else(invalid)?)
            .map_err(validation)?;
        Ok(self.arguments.clone())
    }
}

pub(super) struct Plan {
    site: Instance,
    edge: ResolvedCall,
}

impl Instance {
    pub(super) fn plan(
        self,
        caller: &str,
        target: native::Target<'_>,
        bindings: &native::CallBindings,
        providers: &BTreeMap<String, &Program>,
    ) -> Result<Plan> {
        let edge = self.select(caller, target, bindings, providers)?;
        Ok(Plan { site: self, edge })
    }
}

pub(super) fn lower(
    package: &Package,
    row: &Value,
    bindings: &native::CallBindings,
    target: native::Target<'_>,
) -> Result<(syn::Block, std::collections::BTreeSet<ResolvedCall>)> {
    use syn::parse_quote;
    let caller = row["impl_hash"].as_str().ok_or_else(invalid)?;
    let Plan { site, edge } = bindings.shared_operations.get(caller).ok_or_else(invalid)?;
    let key = (caller.to_owned(), site.reference.clone());
    let binding = edge.binding.as_ref().ok_or_else(invalid)?;
    if site.caller != caller
        || (binding.target_arch.as_str(), binding.target_os.as_str()) != target
        || bindings.package_links.get(&key) != Some(&edge.callee_impl_hash)
        || bindings.dependent_bindings.get(&key) != Some(binding)
    {
        return Err(invalid());
    }
    SemanticFunction::from_row(caller, row).map_err(validation)?;
    site.arguments(package, edge)?;
    let callee = &package.tables["functions"][&edge.callee_impl_hash];
    let operation = super::primitive_contracts::operation(callee, target)?.ok_or_else(invalid)?;
    let sig = package.function_signature(row).map_err(validation)?;
    let ast = unified_source::decode_row(package, row)?;
    let (call, comparison) = observation(&ast.body.statements)?;
    let Expression::PackageCall {
        arguments,
        reference,
        ..
    } = call
    else {
        return Err(invalid());
    };
    if *reference != site.reference
        || arguments.len() != operation.arity
        || operation.needs_std
        || operation.floating
    {
        return Err(invalid());
    }
    let mut args = syn::punctuated::Punctuated::new();
    for arg in arguments {
        let Expression::Binding { id } = arg else {
            return Err(invalid());
        };
        let param = super::iterator_chain::parameter(&sig.typed, *id as usize)?;
        args.push(parse_quote!(#param));
    }
    let result = operation.lower(&args);
    // Native sequence offsets fit the fixed-width source USize on admitted targets.
    let result: syn::Expr = if package.function_signature(callee).map_err(validation)?.typed["result"] == "USize" {
        parse_quote!((#result as u64))
    } else {
        result
    };
    let body = emit(&sig.typed, result, comparison)?;
    Ok((body, [edge.clone()].into()))
}

type Bound<'a> = Option<(&'a llmlang_spg::canonical_ast::Comparison, &'a Expression)>;

fn observation(statements: &[Statement]) -> Result<(&Expression, Bound<'_>)> {
    let [Statement::Return { value }] = statements else {
        return Err(invalid());
    };
    let (call, comparison) = match value {
        Expression::Compare {
            left,
            operator,
            right,
        } => (left.as_ref(), Some((operator, right.as_ref()))),
        _ => (value, None),
    };
    Ok((call, comparison))
}

/// Stored direct syntax has no imported callee. Its source, target scope
/// and absence of a shadowing interface are obligations of this path only.
pub(super) fn lower_archived(
    package: &Package,
    row: &Value,
    bindings: &native::CallBindings,
) -> Result<syn::Block> {
    unified_source::reference_ir(package, row)?;
    let caller = row["impl_hash"].as_str().ok_or_else(invalid)?;
    let catalog = bindings.interfaces.get(caller).ok_or_else(invalid)?;
    if !native::slice_len_is_intrinsic(&package.manifest.language_version, catalog) {
        return Err(validation("sequence observation requires intrinsic slice length"));
    }
    let sig = package.function_signature(row).map_err(validation)?;
    let ast = unified_source::decode_row(package, row)?;
    let (Expression::SliceLen { operand }, comparison) = observation(&ast.body.statements)? else {
        return Err(invalid());
    };
    let Expression::Binding { id } = operand.as_ref() else {
        return Err(invalid());
    };
    let input = super::iterator_chain::parameter(&sig.typed, *id as usize)?;
    let result = super::primitive_contracts::sequence_length(syn::parse_quote!(#input));
    emit(&sig.typed, result, comparison)
}

fn emit(signature: &Value, result: syn::Expr, comparison: Bound<'_>) -> Result<syn::Block> {
    use syn::parse_quote;
    let body = match comparison {
        None => parse_quote!({ #result }),
        Some((op, bound)) => {
            let op: syn::BinOp =
                syn::parse_str(unified_source::comparison(op)).map_err(|_| invalid())?;
            let bound: syn::Expr = match bound {
                Expression::Integer { value, .. } => {
                    let literal: syn::LitInt = syn::parse_str(value).map_err(|_| invalid())?;
                    parse_quote!(#literal)
                }
                Expression::Binding { id } => {
                    let input = super::iterator_chain::parameter(signature, *id as usize)?;
                    parse_quote!(#input)
                }
                _ => return Err(invalid()),
            };
            parse_quote!({ #result #op #bound })
        }
    };
    Ok(body)
}

#[cfg(test)]
pub(super) fn observation_fixture() -> Result<(Program, Package, PackageCall, String)> {
    use crate::Server;
    use llmlang_spg::unified_imports::{self, Import, ImportType};
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/builtin");
    let (provider, _) = Server::load_snapshot(&path)?;
    let version = Server::unified_version_hash(&provider)?;
    let mut package = provider.package();
    package.tables.insert(
        "imports".into(),
        unified_imports::to_rows(
            &[Import {
                library: provider.name.clone(),
                kind: ImportType::NativePackage,
                version: Some(version.into()),
            }],
            false,
        )
        .map_err(validation)?,
    );
    let reference = changes::pinned_package_requirement(&package, &provider.name, "builtin.len")?;
    let decl = package
        .retained_function_signature(&reference.function_signature_hash)
        .map_err(validation)?;
    let declaration = llmlang_spg::function_signature_text(&decl.typed).map_err(validation)?;
    Ok((provider, package, reference, declaration))
}

#[test]
fn shared_obligation_preserves_substitution_and_selected_inputs() -> Result<()> {
    use crate::obligations;
    use llmlang_spg::named_function_text::shared_call;
    let (provider, mut package, reference, declaration) = observation_fixture()?;
    let target = native::LINUX_X86_64;
    let providers = BTreeMap::from([(provider.name.clone(), &provider)]);
    let selection =
        publication::select_package_binding(&provider, &reference, &reference.qualified_interface, target)?;
    let binding = selection.resolved_dependent_binding(target, &provider.publication_inputs()?)?;
    let mut contexts = std::collections::BTreeSet::new();
    for (source, ty, output) in [
        ("{ builtin::len(left) < 9 }", "u8", "Bool"),
        ("{ builtin::len(right) < 9 }", "u32", "Bool"),
        ("{ builtin::len(right) }", "u32", "USize"),
    ] {
        let sig = llmlang_spg::parse_function_signature(
            &package.manifest, &format!("(left: Sequence<U8>, right: Sequence<U32>) -> {output}"),
        ).map_err(validation)?;
        let signature = package.stage_function_signature(&sig.typed).map_err(validation)?;
        let (text, ast) =
            shared_call::project(&sig, source, reference.clone(), &declaration).map_err(validation)?;
        let function = SemanticFunction::from_projection(
            &signature,
            ast,
            &reference.required_contract_hash,
            "",
            "",
            Some(text),
        )
        .map_err(validation)?;
        let row = function.to_row().map_err(validation)?;
        let caller = function.impl_hash;
        package
            .tables
            .get_mut("functions")
            .unwrap()
            .insert(caller.clone(), row.clone());
        let site = (caller.clone(), reference.clone());
        let mut links = native::CallBindings::default();
        links
            .package_links
            .insert(site.clone(), selection.implementation_hash.into());
        links.dependent_bindings.insert(site.clone(), binding.clone());
        let checked = instance(&package, &row)?;
        let select = |links: &native::CallBindings| checked.select(&caller, target, links, &providers);
        let edge = select(&links)?;
        assert!(lower(&package, &row, &links, target).is_err());
        let plan = instance(&package, &row)?.plan(&caller, target, &links, &providers)?;
        links.shared_operations.insert(caller.clone(), plan);
        assert!(lower(&package, &row, &links, ("", "")).is_err());
        let (body, edges) = lower(&package, &row, &links, target)?;
        assert_eq!(edges, [edge.clone()].into());
        // Distinct sizes on opposite sides of the bound expose a swapped operand.
        let expected = ty == "u8";
        let probe = if output == "USize" {
            quote::quote! {
                fn observe(left: &[u8], right: &[u32]) -> u64 #body
                fn main() { assert_eq!(observe(&[0; 8], &[0; 9]), 9u64); }
            }
        } else { quote::quote! {
            fn observe(left: &[u8], right: &[u32]) -> bool #body
            fn main() {
                assert_eq!(observe(&[0; 8], &[0; 9]), #expected);
                assert_eq!(observe(&[0; 10], &[0; 7]), !#expected);
            }
        }};
        let work = tempfile::tempdir().unwrap();
        let path = work.path().join("observe.rs");
        let exe = work.path().join("observe");
        std::fs::write(&path, probe.to_string()).unwrap();
        for level in ["opt-level=0", "opt-level=3"] {
            let built = std::process::Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
                .args(["--edition=2021", "-C", level]).arg(&path).arg("-o").arg(&exe).output().unwrap();
            assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
            assert!(std::process::Command::new(&exe).status().unwrap().success());
        }
        assert!(checked.select(&caller, ("", ""), &links, &providers).is_err());
        let mut wrong = edge.clone();
        wrong.callee_impl_hash = caller.clone();
        assert!(obligations::rows(&package, &BTreeMap::from([(caller.clone(), [wrong].into())])).is_err());
        let calls = BTreeMap::from([(caller.clone(), [edge].into())]);
        let rows = obligations::rows(&package, &calls)?;
        // A consumer of this caller inherits a structural slot, never its version.
        let mut linked = package.clone();
        let slot = linked.tables.get_mut("imports").unwrap().values_mut().next().unwrap();
        slot.as_object_mut().unwrap().remove("version");
        assert!(obligations::rows(&linked, &calls).is_err());
        let replay = obligations::rows_in(&linked, &calls, |id, selected| {
            assert_eq!(id, caller);
            assert_eq!(selected, &row);
            Ok(Some(package.clone()))
        })?;
        assert_eq!(replay, rows);
        let mut stale = package.clone();
        let slot = stale.tables.get_mut("imports").unwrap().values_mut().next().unwrap();
        slot["version"] = json!("ad".repeat(32));
        assert!(obligations::rows_in(&linked, &calls, |_, _| Ok(Some(stale.clone()))).is_err());
        let [fact] = rows.values().collect::<Vec<_>>()[..] else {
            panic!("missing shared obligation")
        };
        assert_eq!(fact["caller_impl_hash"], caller);
        assert_eq!(fact["callee_impl_hash"], selection.implementation_hash);
        let expected = crate::hash(&(
            "llmlang-verification-context/v1",
            json!({
                "language_version": package.manifest.language_version,
                "language_component_registry_digest": package.manifest.language_component_registry_digest,
                "caller_provided_contract_hash": reference.required_contract_hash,
                "callee_provided_contract_hash": reference.required_contract_hash,
                "binding": binding, "type_arguments":[ty],
            }),
        ))?;
        assert_eq!(fact["verification_context_hash"], expected);
        if output == "Bool" {
            assert!(contexts.insert(expected));
        } else {
            assert!(contexts.contains(&expected));
        }
        links
            .dependent_bindings
            .get_mut(&site)
            .unwrap()
            .provider_inputs_hash = Some("cd".repeat(32));
        assert!(select(&links).is_err());
        assert!(lower(&package, &row, &links, target).is_err());
        links.dependent_bindings.insert(site.clone(), binding.clone());
        links.package_links.insert(site.clone(), caller.clone());
        assert!(select(&links).is_err());
        assert!(lower(&package, &row, &links, target).is_err());
        links
            .package_links
            .insert(site.clone(), selection.implementation_hash.into());
        links.dependent_bindings.remove(&site);
        assert!(select(&links).is_err());
        assert!(lower(&package, &row, &links, target).is_err());
    }
    Ok(())
}
