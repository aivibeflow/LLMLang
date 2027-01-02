//! ADR-073 dependency admission for unified workspaces and replacements.
//!
//! Resolve the whole candidate on every verification. This deliberately
//! over-approximates a pin diff: a transitive replacement can leave every
//! direct VersionHash and every caller ImplHash unchanged. Providers must
//! close their own proofs. An implementation proof cannot substitute for
//! the universal relationship between two public contracts.

use super::*;
pub(super) mod lifecycle;
use llmlang_spg::canonical_ast::PackageCall;
use llmlang_spg::unified_imports::{from_rows, Import as PackageImport, ImportType};

/// Visit occurrences, not just distinct pins. The canonical-body JSON pointer
/// remains deterministic when two call sites have identical requirements.
pub(super) fn sites(
    node: &Value,
    path: &str,
    result: &mut Vec<(String, PackageCall)>,
) -> Result<()> {
    match node {
        Value::Object(fields) => {
            // File release carries the retained reference directly. There is
            // no nested `package_call` tag for the ordinary visitor to find.
            if let Some(call) = llmlang_spg::canonical_ast::file_release::FileRelease::close_requirement(node)
                .map_err(validation)?
            {
                result.push((format!("{path}/body/close"), call));
                return Ok(());
            }
            if node["kind"] == "syscall_adapter" {
                for (suffix, call) in unified_source::adapter_calls(node)? {
                    result.push((format!("{path}{suffix}"), call));
                }
                return Ok(());
            }
            if node["kind"] == "package_call" {
                let call: PackageCall =
                    serde_json::from_value(node["reference"].clone()).map_err(validation)?;
                call.validate().map_err(validation)?;
                result.push((path.to_owned(), call));
            }
            for (field, child) in fields {
                sites(child, &format!("{path}/{field}"), result)?;
            }
        }
        Value::Array(children) => {
            for (index, child) in children.iter().enumerate() {
                sites(child, &format!("{path}/{index}"), result)?;
            }
        }
        _ => {}
    }
    Ok(())
}

pub(super) fn scalar_contract(tables: &Tables, pin: &str, signature: &Value) -> Result<Value> {
    scalar_ir(tables, pin, signature, false)
}

// Only ordinary scalar subjects have the separate case gate. Their
// feature walk can validate case syntax without using it as proof.
// Callback and structural projections retain their narrower profiles.
fn scalar_ir(tables: &Tables, pin: &str, signature: &Value, cases: bool) -> Result<Value> {
    let contract = tables["contracts"]
        .get(pin)
        .ok_or_else(|| validation(format!("missing function contract {pin}")))?;
    let rules: Vec<_> = tables["contract_rules"]
        .values()
        .filter(|rule| rule["contract_hash"] == pin)
        .collect();
    // Never use a scalar VC to discharge obligations the scalar compiler
    // drops, such as a conversion-mode declaration or a process test.
    if contract["contract_kind"] != "function"
        || !contract["state_signature"].is_null()
        || rules.iter().any(|rule| {
            if cases && rule["kind"] == "function_case" { return false; }
            !matches!(
                rule["kind"].as_str(),
                Some("requires" | "ensures" | "error_declaration" | "error_guard" | "only_features" | "scheduling_effects")
            )
        })
    {
        return Err(ServerError::new(
            "UnsupportedProfile",
            format!("dependency proof has unsupported contract properties on {pin}"),
        ));
    }
    let (params, result) = scalar_backend::signature(signature)?;
    let clauses = scalar_backend::clauses(&rules, &params, result)?;
    let mut ir = contract_frontend::compile(&clauses)?.ir;
    if cases {
        changes::validate_function_cases(&rules, signature)?;
        let predicates: Vec<_> = rules.iter().filter(|rule| rule["kind"] == "function_case")
            .map(|rule| &rule["predicate"]).collect();
        if !predicates.is_empty() {
            ir["function_cases"] = json!(predicates);
        }
    }
    Ok(ir)
}

/// Build abstract declarations for modular caller proofs. The caller
/// can assume only its retained contract, never a concrete provider body
/// or a stronger guarantee introduced by an upgrade.
pub(super) fn declare_calls(
    package: &Package,
    body: &Value,
    declarations: &mut Rows,
) -> Result<()> {
    let mut calls = BTreeSet::new();
    obligations::collect_package_calls(body, &mut calls)?;
    for call in calls {
        let interface = package.tables["interfaces"]
            .get(&call.required_interface_hash)
            .ok_or_else(|| validation("unresolved required interface"))?;
        if interface["function_signature_hash"] != call.function_signature_hash
            || interface["public_contract_hash"] != call.required_contract_hash
            || interface["name"] != call.qualified_interface
        {
            return Err(validation(
                "package call differs from its retained interface",
            ));
        }
        let signature = package
            .function_signature(interface)
            .map_err(validation)?
            .into_scalar()
            .map_err(validation)?
            .typed;
        let ir = scalar_ir(&package.tables, &call.required_contract_hash, &signature, true)?;
        let declaration = boogie_lower::public_declaration(
            &json!(package.manifest),
            &call.required_interface_hash,
            &call.required_contract_hash,
            &signature,
            &ir,
        )?;
        declarations.insert(call.required_interface_hash, declaration);
    }
    Ok(())
}

pub(super) fn declare_observer(package: &Package, call: &PackageCall, declarations: &mut Rows) -> Result<()> {
    declare_visible(package, call, declarations, true)
}

pub(super) fn declare_nominal(package: &Package, call: &PackageCall, declarations: &mut Rows) -> Result<()> {
    declare_visible(package, call, declarations, false)
}

fn declare_visible(
    package: &Package,
    call: &PackageCall,
    declarations: &mut Rows,
    observer: bool,
) -> Result<()> {
    changes::exact_package_requirement_admission(package)(call).map_err(validation)?;
    let required = package
        .function_signature(&package.tables["interfaces"][&call.required_interface_hash])
        .map_err(validation)?;
    if observer && (!llmlang_spg::named_function_text::parametric_sum::observer(&required.typed)
        || llmlang_spg::named_function_text::sum_call::prototype(&required.typed).is_err()) {
        return Err(validation("invalid generic observer requirement"));
    }
    let signature = structural_result::nominal::visible_signature(
        package,
        &required.typed,
        &call.required_contract_hash,
    )?;
    let ir = scalar_contract(&package.tables, &call.required_contract_hash, &signature)?;
    let mut declaration = boogie_lower::public_declaration(
        &json!(package.manifest),
        &call.required_interface_hash,
        &call.required_contract_hash,
        &signature,
        &ir,
    )?;
    // The declaration identity already commits to this exact interface.
    // Preserve the kind for diagnostic replay of the visible scalar arguments.
    declaration[if observer { "observer_interface" } else { "nominal_interface" }] = json!(call.required_interface_hash);
    declarations.insert(call.required_interface_hash.clone(), declaration);
    Ok(())
}

fn prove_shared_forward(
    server: &Server,
    owner: &Program,
    caller: &str,
    call: &PackageCall,
    provider: &Program,
    implementation: &str,
    target: native::Target<'_>,
    check: &mut Value,
) -> Result<()> {
    let context = shared_forward::context(
        server, owner, caller, call, provider, implementation, target,
    )?;
    let proof = effects::prove_sequence_leaf(
        server, provider, implementation, &call.required_contract_hash, &call.required_interface_hash,
    )?;
    let fingerprint = &proof["sequence_checks"][0]["solver"]["fingerprint"];
    if !fingerprint["version"].is_string() || !fingerprint["executable_digest"].is_string() {
        return Err(validation("missing shared sequence proof tool identity"));
    }
    check["verification_context_hash"] = json!(hash(&(
        "llmlang-shared-sequence-proof/v1", context, &proof,
    ))?);
    check["implementation_proof"] = json!({
        "backend": "Z3",
        "query_hash": hash(&proof)?,
        "tools": {"Z3": {"version": fingerprint["version"],
            "executable_sha256": fingerprint["executable_digest"]}},
    });
    check["refinement_proof"] = json!("exact_required_contract");
    check["obligation"] = json!("dependency_compatibility");
    Ok(())
}

fn visible_refinement(
    retained: &Package, call: &PackageCall, candidate: &Package, public: &str,
) -> Result<Value> {
    Ok(if public == call.required_contract_hash {
        json!("identical_exact_contract")
    } else {
        // The provider's body VC quantifies the hidden tags and payloads.
        // Source contracts may mention only visible scalar positions.
        // Project both sides through that restriction before implication.
        let signature = retained.function_signature(
            &retained.tables["interfaces"][&call.required_interface_hash],
        ).map_err(validation)?;
        let visible = structural_result::nominal::visible_signature(
            retained, &signature.typed, &call.required_contract_hash,
        )?;
        structural_result::nominal::visible_signature(candidate, &signature.typed, public)?;
        let required = scalar_contract(&retained.tables, &call.required_contract_hash, &visible)?;
        let offered = scalar_contract(&candidate.tables, public, &visible)?;
        implication(&visible, &required, &offered)?
    })
}

fn prove_nominal(
    owner: &Program,
    caller: &str,
    call: &PackageCall,
    provider: &Program,
    implementation: &str,
    target: native::Target<'_>,
    check: &mut Value,
    prove_body: impl FnOnce(&str) -> Result<Value>,
) -> Result<()> {
    let row = &owner.tables["functions"][caller];
    let inputs = provider.publication_inputs()?;
    let selected =
        publication::select_package_binding(provider, call, &call.qualified_interface, target)?;
    if target != native::LINUX_X86_64
        || !provider.unified
        || provider.name != call.package_slot
        || structural_result::nominal::external(row)?.as_ref() != Some(call)
        || selected.implementation_hash != implementation
    {
        return Err(validation("changed nominal package requirement"));
    }
    let retained = owner.package();
    let candidate = provider.package();
    structural_result::nominal::checked(&retained, row)?;
    structural_result::nominal::selected_provider(&candidate, implementation, call, &selected.pin)?;
    let public = selected.pin.required_contract_hash.as_str();
    let binding = selected.resolved_dependent_binding(target, &inputs)?;
    let edge = obligations::ResolvedCall {
        callee_impl_hash: implementation.into(),
        required_contract_hash: call.required_contract_hash.clone(),
        binding: Some(binding),
    };
    let contract = |row: &Value| {
        row["provided_contract_hash"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| validation("missing nominal call contract"))
    };
    let (id, expected) = obligations::compatibility_row(
        &owner.manifest,
        caller,
        &contract(row)?,
        &contract(&provider.tables["functions"][implementation])?,
        &edge,
    )?;
    if owner.tables["verification_obligations"].get(&id) != Some(&expected) {
        return Err(validation(
            "nominal call differs from retained verification obligation",
        ));
    }
    check["obligation"] = json!("caller_contract_refinement");
    let refinement = visible_refinement(&retained, call, &candidate, public)?;
    check["obligation"] = json!("implementation_conformance_and_public_refinement");
    let proof = prove_body(public)?;
    check["verification_context_hash"] = json!(hash(&(
        "llmlang-nominal-call/v2",
        target,
        call,
        &inputs,
        &expected,
        &refinement,
        &proof
    ))?);
    check["implementation_proof"] = proof;
    check["refinement_proof"] = refinement;
    check["obligation"] = json!("dependency_compatibility");
    Ok(())
}

fn prove_provider(
    server: &Server,
    provider: &Program,
    implementation: &str,
    public: &str,
) -> Result<Value> {
    let dependencies = server.dependency_packages(provider)?;
    prove_provider_in(server, provider, implementation, public, &dependencies)
}

fn prove_provider_in(
    server: &Server,
    provider: &Program,
    implementation: &str,
    public: &str,
    dependencies: &BTreeMap<String, &Program>,
) -> Result<Value> {
    let roots = BTreeSet::from([implementation]);
    let package = server.combine_selected(provider, dependencies)?;
    // Always derive the plan from these exact inputs, including roots
    // with an empty contract. A solver receipt can cover only its own VC.
    let plan = server.prepare_selected_backend(
        "verify",
        provider,
        &package,
        Some(&roots),
        dependencies,
        true,
    )?;
    let unsupported: Vec<_> = plan.unsupported.iter().collect();
    let result = server.check_plan("verify", &plan, &package, provider, &unsupported)?;
    let report = &result["report"];
    let provided = &provider.tables["functions"][implementation]["provided_contract_hash"];
    if result["ok"] != true
        || report["status"] != "VERIFIED"
        || !provider_admission::verified_exact_provider(report, implementation, provided, public)
    {
        return Err(ServerError::new("VerificationFailed", format!(
            "implementation {implementation} lacks verified body conformance or public refinement ({})",
            report["status"].as_str().unwrap_or("UNKNOWN"),
        )));
    }
    let mut receipt = json!({
        "backend": "Boogie",
        "query_hash": report["boogie_source_sha256"],
        "tools": report["tools"],
    });
    let trusted: Vec<_> = report["checks"].as_array().into_iter().flatten()
        .flat_map(|c| c["trusted_runs"].as_array().into_iter().flatten()).collect();
    if !trusted.is_empty() {
        receipt["trusted_runs"] = json!(trusted);
        if report.get("tools").is_none() {
            receipt.as_object_mut().unwrap().remove("tools");
        }
    }
    // Check both uses even when they share the same rule and proof. A
    // private case establishes a provider obligation only. Callers still
    // see exactly their own retained contract through declare_calls.
    let provided = provided.as_str().ok_or_else(|| validation("missing provided contract"))?;
    for (role, pin) in [("provided", provided), ("public", public)] {
        for rule in provider.tables["contract_rules"].values().filter(|r|
            r["contract_hash"] == pin && r["kind"] == "function_case") {
            if !report["function_cases"].as_array().into_iter().flatten().any(|case|
                case["implementation_hash"] == implementation && case["role"] == role
                && case["contract_hash"] == pin && case["rule_hash"] == rule["rule_hash"]
                && case["predicate"] == rule["predicate"] && case["status"] == "VERIFIED") {
                return Err(validation("missing selected provider function_case proof"));
            }
            receipt["function_cases"] = report["function_cases"].clone();
        }
    }
    Ok(receipt)
}

/// Prove contract implication separately from implementation conformance.
/// Identical verifier IR is reflexive. Otherwise require the same universal
/// VC as the dependency upgrade gate, including normal and error outcomes.
fn implication(signature: &Value, required: &Value, candidate: &Value) -> Result<Value> {
    if candidate == required {
        return Ok(json!("identical_scalar_contract_ir"));
    }
    let vc = boogie_lower::dependency_refinement(signature, required, candidate)?;
    boogie_verify::dependency_refinement(&vc)
}

pub(super) mod callbacks;
pub(super) mod effects;
pub(crate) mod loans;

pub(super) fn prove(
    server: &Server,
    owner: &Program,
    call: &PackageCall,
    provider: &Program,
    implementation: &str,
    public: &str,
    evidence: &mut Value,
) -> Result<()> {
    prove_requirement(owner, call, provider, implementation, public, evidence)?;
    evidence["obligation"] = json!("implementation_conformance_and_public_refinement");
    evidence["implementation_proof"] = prove_provider(server, provider, implementation, public)?;
    evidence["obligation"] = json!("dependency_compatibility");
    Ok(())
}

fn prove_requirement(
    owner: &Program,
    call: &PackageCall,
    provider: &Program,
    implementation: &str,
    public: &str,
    evidence: &mut Value,
) -> Result<()> {
    let function = &provider.tables["functions"][implementation];
    let package = provider.package();
    // This backend quantifies scalar inputs, normal and error outcomes.
    // Refuse effects, state, references, layouts, foreign ABI or ownership
    // boundaries until a verifier for that exact boundary is available.
    if !unified_source::is_unified_row(&package, function) {
        return Err(validation(
            "dependency proof requires an admitted scalar implementation",
        ));
    }
    let signature = package
        .function_signature(function)
        .map_err(validation)?
        .into_scalar()
        .map_err(validation)?
        .typed;
    let required = scalar_ir(&owner.tables, &call.required_contract_hash, &signature, true)?;
    let candidate = scalar_ir(&provider.tables, public, &signature, true)?;
    let provided = function["provided_contract_hash"]
        .as_str()
        .ok_or_else(|| validation("missing provided contract"))?;
    scalar_ir(&provider.tables, provided, &signature, true)?;

    evidence["obligation"] = json!("caller_contract_refinement");
    require_function_cases(
        required["function_cases"].as_array().into_iter().flatten(),
        candidate["function_cases"].as_array().into_iter().flatten(),
    )?;
    evidence["refinement_proof"] = implication(&signature, &required, &candidate)?;
    Ok(())
}

// Compare the complete, checked input and expected outcome. The provider's
// private cases and implementation are never premises of a caller proof.
fn require_function_cases<'a>(
    required: impl Iterator<Item = &'a Value>,
    offered: impl Iterator<Item = &'a Value>,
) -> Result<()> {
    let public: std::collections::HashSet<_> = offered.collect();
    for expected in required {
        if !public.contains(expected) {
            return Err(validation("selected interface dropped a required function_case"));
        }
    }
    Ok(())
}

mod mixed_cases;
pub(crate) use mixed_cases::refinement as mixed_case_refinement;
mod selected;
pub(super) use selected::build_refinements;

/// Conditional source requirement only. Never manufacture a native runtime digest.
pub(super) fn source_abort(
    owner: &Program, caller: &str, call: &PackageCall, provider: &Program,
    implementation: &str, os: &str,
) -> Result<Value> {
    let row = &owner.tables["functions"][caller];
    if !llmlang_spg::source_member("", os)
        || llmlang_spg::target_scope(row).map_err(validation)? != ("", os)
        || !unified_source::is_vector_clone(row)
        || unified_source::vector_clone_trap(row)? != *call
        || unified_source::registered_builtin_selection(provider, call, "builtin__trap", ("", ""))? != implementation
    {
        return Err(validation("source copy requires the exact portable abort wrapper"));
    }
    for package in [owner.package(), provider.package()] {
        changes::check_exact_function_contract(&package, &call.required_contract_hash)?;
        if package.tables["contract_rules"].values().any(|r| r["contract_hash"] == call.required_contract_hash) {
            return Err(validation("source abort requires an empty interface contract"));
        }
    }
    let model = llmlang_spg::primitive::registration("builtin__trap", &call.required_contract_hash)
        .map_err(validation)?;
    if model["requires"] != json!([]) || model["outcomes"] != json!([{"kind":"aborts_process"}]) {
        return Err(validation("unrecognized abort model"));
    }
    let mut premise = json!({
        "kind":"source_requirement", "execution":"Unsupported",
        "execution_obligations":["abort_without_return", "fatal_reservation_failure", "owned_buffer_lifetime"],
        "target":{"arch":"","os":os}, "caller":caller, "requirement":call,
        "implementation_hash":implementation, "contract_hash":call.required_contract_hash,
        "primitive":"builtin__trap", "primitive_contract":model,
        "provider":provider.publication_inputs()?, "language_version":owner.manifest.language_version,
        "registry":owner.manifest.language_component_registry_digest,
    });
    let digest = hash(&("source-copy-abort/v1", &premise))?;
    premise["source_requirement_hash"] = json!(format!("sha256:{digest}"));
    Ok(premise)
}

/// An admitted native abort branch uses the existing registered Linux premise.
fn prove_registered_trap(
    owner: &Program,
    call: &PackageCall,
    provider: &Program,
    implementation: &str,
    target: native::Target<'_>,
    evidence: &mut Value,
) -> Result<()> {
    if target != native::LINUX_X86_64
        || unified_source::registered_builtin_selection(provider, call, "builtin__trap", ("", ""))? != implementation
    {
        return Err(validation("abort branch requires the exact registered Linux trap selection"));
    }
    let package = provider.package();
    changes::check_exact_function_contract(&owner.package(), &call.required_contract_hash)?;
    changes::check_exact_function_contract(&package, &call.required_contract_hash)?;
    if owner.tables["contract_rules"].values().any(|rule| rule["contract_hash"] == call.required_contract_hash)
        || provider.tables["contract_rules"].values().any(|rule| rule["contract_hash"] == call.required_contract_hash)
    {
        return Err(validation("abort branch requires the trap's exact empty public contract"));
    }
    let boundaries = primitive_contracts::resolve(&package, &BTreeSet::from([implementation]), &BTreeMap::new(), target)?;
    let [boundary] = boundaries.rows.as_slice() else {
        return Err(validation("missing registered abort premise"));
    };
    if !boundaries.missing.is_empty() || boundary["status"] != "ASSUMED"
        || boundary["primitive"] != "builtin__trap"
        || boundary["primitive_contract"]["requires"] != json!([])
        || boundary["primitive_contract"]["outcomes"] != json!([{"kind": "aborts_process"}])
    {
        return Err(validation("selected trap lacks its registered abort premise"));
    }
    evidence["obligation"] = json!("dependency_compatibility");
    evidence["refinement_proof"] = json!("identical_empty_contract");
    evidence["implementation_proof"] = json!({
        "backend": "primitive_registry",
        "primitive_contract_hash": boundary["primitive_contract_hash"],
    });
    evidence["assumptions"] = json!([boundary["primitive_contract_hash"]]);
    Ok(())
}

/// Check a scoped call against its exact provider and the reviewed conditional ABI model.
fn prove_scoped_transfer(
    owner: &Package,
    row: &Value,
    call: &PackageCall,
    provider: &Program,
    implementation: &str,
    evidence: &mut Value,
) -> Result<()> {
    let edge = dependent_syscall::resolve_builtin(provider, call)?;
    if edge.callee_impl_hash != implementation {
        return Err(validation("scoped transfer selected a different syscall implementation"));
    }
    let package = provider.package();
    for view in [owner, &package] {
        changes::check_exact_function_contract(view, &call.required_contract_hash)?;
        if view.tables["contract_rules"].values().any(|rule| rule["contract_hash"] == call.required_contract_hash) {
            return Err(validation("scoped transfer requires the syscall's exact empty public contract"));
        }
    }
    let caller = row["impl_hash"].as_str().ok_or_else(|| validation("missing scoped transfer caller"))?;
    let function = llmlang_spg::semantic_identity::SemanticFunction::from_row(caller, row).map_err(validation)?;
    let correspondence = dependent_syscall::ordinary_review(owner, &function, &edge)?
        .ok_or_else(|| validation("scoped transfer dependency requires reviewed correspondence"))?;
    let boundaries = primitive_contracts::resolve(
        &package, &BTreeSet::from([implementation]), &BTreeMap::new(), native::LINUX_X86_64,
    )?;
    let [boundary] = boundaries.rows.as_slice() else {
        return Err(validation("missing registered syscall premise"));
    };
    if !boundaries.missing.is_empty() || boundary["status"] != "ASSUMED"
        || boundary["primitive"] != "builtin__syscall" || boundary["implementation_hash"] != implementation
    {
        return Err(validation("selected syscall lacks its registered premise"));
    }
    if correspondence.get("conditional_transfer").is_some() {
        evidence["loan_frame"] = loans::check(
            &owner.function_signature(row).map_err(validation)?, &correspondence,
        )?;
    }
    evidence["obligation"] = json!("dependency_compatibility");
    evidence["refinement_proof"] = json!("identical_empty_contract");
    evidence["implementation_proof"] = json!({
        "backend": "primitive_registry",
        "primitive_contract_hash": boundary["primitive_contract_hash"],
        "correspondence_query_hash": correspondence["query_hash"],
    });
    evidence["assumptions"] = json!([boundary["primitive_contract_hash"]]);
    Ok(())
}

// Check each occurrence before consulting a proof shared by several
// callers. Compact byte programs have a separate typed operand decoder.
fn check_vector_instance(
    site: &Value,
    call: &PackageCall,
    required: &llmlang_spg::FunctionSignature,
) -> Result<()> {
    let declaration = llmlang_spg::function_signature_text(&required.typed).map_err(validation)?;
    let expected = llmlang_spg::canonical_ast::PackageCallSignature::byte_vector_with_declaration(call, &declaration)
        .map_err(validation)?;
    if site["kind"] != "package_call"
        || site["reference"] != json!(call)
        || site["signature"] != json!(expected)
        || site["arguments"].as_array().map(Vec::len) != required.typed["parameters"].as_array().map(Vec::len)
    {
        return Err(validation("expected exact U8 vector specialization and operands"));
    }
    Ok(())
}

/// Bind the supplied generic or bounded operation to its retained signature,
/// its public contract and its body. Only the selected provider's sequence
/// proof can discharge implementation conformance and public refinement.
pub(super) fn prove_bootstrap_vector_provider(
    server: &Server, owner: &Program, call: &PackageCall, provider: &Program,
    implementation: &str, public: &str, evidence: &mut Value,
) -> Result<()> {
    call.validate().map_err(validation)?;
    let row = provider.tables["functions"].get(implementation)
        .ok_or_else(|| validation("missing selected vector implementation"))?;
    if provider.name != call.package_slot || public != call.required_contract_hash
        || row["provided_contract_hash"] != public
        || row["function_signature_hash"] != call.function_signature_hash
    {
        return Err(validation("bootstrap rewrite requires exact verified vector providers"));
    }
    changes::exact_package_requirement_admission(&owner.package())(call).map_err(validation)?;
    let dependencies = server.dependency_packages(provider)?;
    let package = server.combine_selected(provider, &dependencies)?;
    let signature = package.function_signature(row).map_err(validation)?;
    if super::bounded_byte_append::covers(&signature.typed) {
        // row_byte checks the exact contract and distinguishes copying the
        // input from filling the destination with a constant byte.
        if super::bounded_byte_append::row_byte(&package, row, &signature.typed)?.is_some() {
            return Err(validation("bounded append must preserve the selected input bytes"));
        }
    } else if unified_source::is_vector_push(row) {
        unified_source::check_vector_push_contract(&package, public, &signature.typed)?;
    } else if unified_source::is_vector_clone(row) || unified_source::is_vector_extend(row) {
        unified_source::check_vector_contract(&package, public, &signature.typed, unified_source::is_vector_clone(row))?;
    } else {
        return Err(validation("unsupported selected vector operation"));
    }
    replay_sequence_provider(server, provider, implementation, public, evidence, &package, &dependencies)
}

fn prove_sequence_provider(
    server: &Server, provider: &Program, implementation: &str, public: &str, evidence: &mut Value,
) -> Result<()> {
    let dependencies = server.dependency_packages(provider)?;
    let package = server.combine_selected(provider, &dependencies)?;
    replay_sequence_provider(server, provider, implementation, public, evidence, &package, &dependencies)
}

/// Replay both sequence obligations with the package and dependencies
/// that supplied the selected signature, contract and body.
fn replay_sequence_provider(
    server: &Server, provider: &Program, implementation: &str, public: &str, evidence: &mut Value,
    package: &Package, dependencies: &BTreeMap<String, &Program>,
) -> Result<()> {
    let roots = BTreeSet::from([implementation]);
    let plan = server.prepare_selected_backend(
        "verify", provider, package, Some(&roots), dependencies, false,
    )?;
    let unsupported: Vec<_> = plan.unsupported.iter().collect();
    // Replay only the selected provider's independently checked witnesses.
    // This result is embedded in a dependency context, not a publication
    // of its own. Keep volatile run metadata out of the caller's identity.
    let mut scoped = verification_runs::History::selected_certificates(server, provider, dependencies)?;
    scoped.embedded = true;
    let result = server.check_plan_in_context(
        "verify", &plan, package, None, &unsupported, None, Some(&scoped), None,
    )?;
    let checks = result["report"]["sequence_checks"].as_array()
        .ok_or_else(|| validation("the selected generic provider lacks its ordered sequence proof"))?;
    let rule = package.tables["contract_rules"].values().find(|rule| rule["contract_hash"] == public)
        .ok_or_else(|| validation("missing selected vector provider contract rule"))?;
    let proof = |kind| checks.iter().find(|check| {
        check["status"] == "VERIFIED" && check["kind"] == kind
            && check["implementation_hash"] == implementation && check["contract_hash"] == public
            && check["rule_hash"] == rule["rule_hash"]
    });
    let matching = match (result["ok"].as_bool(), proof("body_conformance"), proof("public_refinement")) {
        (Some(true), Some(body), Some(public)) => [body, public],
        _ => return Err(validation("the selected generic provider lacks its ordered sequence proof")),
    };
    let assumptions = matching.iter().flat_map(|check| {
        check["primitive_assumptions"].as_array().into_iter().flatten().filter_map(Value::as_str)
    }).collect::<BTreeSet<_>>();
    evidence["obligation"] = json!("dependency_compatibility");
    evidence["refinement_proof"] = json!("identical_sequence_contract");
    evidence["implementation_proof"] = json!({"backend": "Z3", "checks": matching});
    evidence["assumptions"] = json!(assumptions);
    Ok(())
}

fn native_pins(program: &Program) -> Result<BTreeMap<String, Option<String>>> {
    Ok(from_rows(&program.tables["imports"], false)
        .map_err(validation)?
        .into_iter()
        .filter(|row| row.kind == ImportType::NativePackage)
        .map(|row| (row.library, row.version))
        .collect())
}

/// Follow admitted semantic call references, including both edges at each
/// checked application. Verification rows are derived evidence and cannot
/// add or suppress a caller's target. Unbound roots use their full scope.
fn caller_targets(owner: &Program) -> Result<BTreeMap<String, BTreeSet<native::Target<'static>>>> {
    caller_targets_in(owner, None)
}

fn caller_targets_in(
    owner: &Program, views: Option<(&Server, &publication::Views)>,
) -> Result<BTreeMap<String, BTreeSet<native::Target<'static>>>> {
    let catalog = Server::native_catalog(owner)?;
    let functions = &owner.tables["functions"];
    let graph = if let Some((server, views)) = views {
        publication::owner_graph(server, owner, Some(views))?
    } else {
        let mut view = owner.package();
        publication::prune_external_verification(&mut view);
        std::sync::Arc::new(llmlang_spg::Graph::from_named_package(&view, Some(&owner.name)).map_err(validation)?)
    };
    let mut edges = BTreeMap::<&str, Vec<&str>>::new();
    for caller in graph.objects().filter(|node| node.object().table == "functions") {
        for (callee, _) in caller.call_references() {
            edges.entry(&caller.object().storage_key).or_default().push(&callee.object().storage_key);
        }
    }
    let mut targets = BTreeMap::<String, BTreeSet<_>>::new();
    for &target in llmlang_spg::BUILD_TARGETS {
        let mut pending = Vec::new();
        if let Some(entry) = publication::publication_entry(owner, target)? {
            pending.push(entry);
        }
        for binding in catalog.values() {
            match binding.select(target, functions) {
                Ok((_, implementation)) => pending.push(implementation),
                Err(error) if error.code == "MissingImplementation" => {}
                Err(error) => return Err(error),
            }
        }
        while let Some(caller) = pending.pop() {
            if targets.entry(caller.to_owned()).or_default().insert(target) {
                pending.extend(edges.get(caller).into_iter().flatten().copied());
            }
        }
    }
    Ok(targets)
}

fn previous_providers<'a>(server: &'a Server, previous: &str) -> &'a Value {
    server
        .state
        .workspaces
        .values()
        .find(|workspace| workspace.committed.as_deref() == Some(previous))
        .and_then(|workspace| workspace.reports.get(&workspace.revision))
        .map(|report| &report["dependency_upgrade"]["providers"])
        .unwrap_or(&Value::Null)
}

/// Use the published caller's retained pin if no previous report survives.
fn previous_input<'a>(
    server: &'a Server, owner: &Program, slot: &str, key: &str,
) -> (Option<&'a str>, &'a Value) {
    let published = server.active_unified(&owner.name).ok().flatten();
    let previous = published
        .map(|(id, _)| &previous_providers(server, id)[slot])
        .unwrap_or(&Value::Null);
    let pin = published
        .and_then(|(_, base)| base.tables["imports"].get(key))
        .and_then(|row| row["version"].as_str());
    (previous["version_hash"].as_str().or(pin), &previous["imports"])
}

/// Resolution precedes ordinary verification. Report the exact rejected
/// edge while the resolver still has its owner and path. A different live
/// publication is diagnostic context only, never a candidate or proof input.
pub(super) fn unresolved(
    server: &Server,
    owner: &Program,
    import: &PackageImport,
    path: &[String],
    error: ServerError,
) -> ServerError {
    let slot = import.library.as_str();
    let active = server.active_unified(slot).ok().flatten();
    let (version, imports) = previous_input(server, owner, slot, &import.key());
    let detail = json!({
        "obligation": "resolve_dependency",
        "dependency_path": format!("{} -> {slot}", path.join(" -> ")),
        "previous_version": version, "previous_imports": imports,
        "candidate_version": import.version, "candidate_imports": null,
        "active_version": active.and_then(|(_, program)| Server::unified_version_hash(program).ok()),
        "active_imports": active.and_then(|(_, program)| program.publication_inputs().ok())
            .map(|inputs| inputs["imports"].clone()),
    });
    rejected_calls(owner, slot, None, None, detail, error)
}

/// Prototype changes are rejected by graph membership, before the
/// contract gate runs. Preserve that rejection and identify only the
/// selected public interface, never a similarly named historical one.
pub(super) fn rejected_prototype(
    owner: &Program,
    reference: &PackageCall,
    provider: &Program,
    error: ServerError,
) -> ServerError {
    if !owner.unified || !provider.unified {
        return error;
    }
    let catalog = Server::native_catalog(provider).ok();
    let pin = catalog
        .as_ref()
        .and_then(|catalog| catalog.get(&reference.qualified_interface))
        .map(|binding| &binding.pin);
    let detail = json!({
        "obligation": "resolve_interface_and_target",
        "previous_version": null, "previous_imports": null,
        "candidate_version": Server::unified_version_hash(provider).ok(),
        "candidate_imports": provider.publication_inputs().ok().map(|inputs| inputs["imports"].clone()),
        "candidate_interface_hash": pin.map(|pin| &pin.interface_hash),
        "candidate_contract_hash": pin.map(|pin| &pin.required_contract_hash),
        "candidate_function_signature_hash": pin.map(|pin|
            &provider.tables["interfaces"][&pin.interface_hash]["function_signature_hash"]),
    });
    rejected_calls(
        owner,
        &reference.package_slot,
        Some(reference),
        None,
        detail,
        error,
    )
}

/// Whole-closure effect checks run before the modular per-call proofs.
/// Report the exact selected edge while keeping the original rejection.
fn rejected_effect(
    server: &Server, owner: &Program, caller: &str, target: native::Target<'_>,
    call: &PackageCall, provider: &Program, selected: &publication::SelectedPackageBinding<'_>,
    error: ServerError,
) -> ServerError {
    let slot = call.package_slot.as_str();
    let (version, imports) = previous_input(server, owner, slot, &format!("{slot}:native_package"));
    let detail = json!({
        "obligation": "selected_source_effects",
        "previous_version": version, "previous_imports": imports,
        "candidate_version": selected.pin.version_hash,
        "candidate_imports": provider.publication_inputs().ok().map(|p| p["imports"].clone()),
        "candidate_interface_hash": selected.interface_hash,
        "candidate_contract_hash": selected.pin.required_contract_hash,
        "candidate_function_signature_hash":
            provider.tables["interfaces"][&selected.interface_hash]["function_signature_hash"],
        "binding_scope": selected.binding_target,
        "impl_hash": selected.implementation_hash,
        "provided_contract_hash":
            provider.tables["functions"][selected.implementation_hash]["provided_contract_hash"],
    });
    rejected_calls(owner, slot, Some(call), Some((caller, target)), detail, error)
}

fn rejected_slot(caller: &str, slot: &str, error: &ServerError) -> Value {
    json!({
        "status": "REJECTED", "code": error.code, "message": error.message,
        "package_slot": slot, "caller_package": caller,
        "caller_impl_hash": null, "call_site": null, "target": null,
        "qualified_interface": null, "required_interface_hash": null,
        "required_contract_hash": null, "function_signature_hash": null,
        "candidate_interface_hash": null, "candidate_contract_hash": null,
        "assumptions": [],
    })
}

fn rejected_calls(
    owner: &Program,
    slot: &str,
    reference: Option<&PackageCall>,
    selected: Option<(&str, native::Target<'_>)>,
    context: Value,
    error: ServerError,
) -> ServerError {
    let mut detail = rejected_slot(&owner.name, slot, &error);
    detail
        .as_object_mut()
        .unwrap()
        .extend(context.as_object().unwrap().clone());
    let mut failures = Vec::new();
    // These local tables may themselves be awaiting validation. Preserve
    // the original resolver error even when no call can be identified.
    let targets = match selected {
        Some((caller, target)) => Ok(BTreeMap::from([(caller.to_owned(), BTreeSet::from([target]))])),
        None => caller_targets(owner),
    };
    if let Ok(targets) = targets {
        for (caller, row) in &owner.tables["functions"] {
            if selected.is_some_and(|(id, _)| id != caller) {
                continue;
            }
            let mut calls = Vec::new();
            if sites(&row["canonical_body"], "/canonical_body", &mut calls).is_err() {
                continue;
            }
            let Ok(scope) = llmlang_spg::target_scope(row) else {
                continue;
            };
            for (site, call) in calls.into_iter().filter(|(_, call)| {
                call.package_slot == slot && reference.is_none_or(|pin| pin == call)
            }) {
                let mut failure = detail.clone();
                failure["caller_impl_hash"] = json!(caller);
                failure["call_site"] = json!(site);
                failure["qualified_interface"] = json!(call.qualified_interface);
                failure["required_interface_hash"] = json!(call.required_interface_hash);
                failure["required_contract_hash"] = json!(call.required_contract_hash);
                failure["function_signature_hash"] = json!(call.function_signature_hash);
                let source_targets = [scope];
                let candidates = if llmlang_spg::source_member(scope.0, scope.1) {
                    &source_targets[..]
                } else {
                    llmlang_spg::BUILD_TARGETS
                };
                for &target in candidates {
                    if llmlang_spg::target_matches(scope, target)
                        && targets
                            .get(caller)
                            .is_none_or(|supported| supported.contains(&target))
                    {
                        failure["target"] = json!({"arch":target.0, "os":target.1});
                        failures.push(failure.clone());
                    }
                }
            }
        }
    }
    if failures.is_empty() {
        failures.push(detail);
    }
    let gate = json!({
        "ok": false, "providers": {}, "checks": [], "failures": failures, "message": error.message,
    });
    error.with_verification(json!({"dependency_upgrade": gate}))
}

/// An unpublished draft may have a successful verify but no committed
/// report. Use that exact selection for diagnostics, even after the
/// provider has been retired. A VersionHash alone cannot recover past import pins.
pub(super) fn with_verified_selection(
    server: &Server,
    workspace: &Workspace,
    mut error: ServerError,
) -> ServerError {
    let Some(failures) = error
        .verification
        .as_mut()
        .and_then(|value| value.get_mut("dependency_upgrade"))
        .and_then(|gate| gate.get_mut("failures"))
        .and_then(Value::as_array_mut)
    else {
        return error;
    };
    let providers = workspace
        .verified_selection()
        .map(|report| &report["dependency_upgrade"]["providers"])
        .unwrap_or_else(|| previous_providers(server, &workspace.base_snapshot));
    // Without a local verification report, the committed import supplies
    // the provider version but cannot tell us what the provider imported.
    let pins = server
        .state
        .snapshots
        .get(&workspace.base_snapshot)
        .and_then(|base| native_pins(base).ok());
    for row in failures {
        let Some(slot) = row["package_slot"].as_str() else {
            continue;
        };
        let prior = &providers[slot];
        if prior["version_hash"].is_string() {
            row["previous_version"] = prior["version_hash"].clone();
            row["previous_imports"] = prior["imports"].clone();
        } else if row["caller_package"] == workspace.program.name
            && row["previous_version"].is_null()
        {
            row["previous_version"] = json!(pins.as_ref().and_then(|pins| pins.get(slot)));
        }
    }
    error
}

fn changed_names<'a>(before: &'a Value, after: &'a Value) -> BTreeSet<&'a String> {
    [before, after]
        .into_iter()
        .filter_map(Value::as_object)
        .flat_map(|map| map.keys())
        .filter(|name| before[*name] != after[*name])
        .collect()
}

/// Reverse dependencies may change even when the workspace's own pins
/// match. Keep the current call-site checks and any proof failures. Only
/// the exact publication identities come from the previous verification.
pub(super) fn changed_callers(previous: &Value, current: &Value) -> ServerError {
    let error = conflict("affected callers changed before commit, verify the workspace again");
    let before = &previous["dependency_upgrade"]["affected_callers"];
    let mut gate = current["dependency_upgrade"].clone();
    let after = &gate["affected_callers"];
    let mut failures = gate["failures"].as_array().cloned().unwrap_or_default();
    for caller in changed_names(before, after) {
        failures.push(json!({
            "status": "REJECTED", "code": error.code, "message": error.message,
            "obligation": "reverify_affected_caller", "caller_package": caller,
            "previous_selection": before[caller], "candidate_selection": after[caller],
        }));
    }
    gate["ok"] = json!(false);
    gate["message"] = json!(error.message);
    gate["failures"] = Value::Array(failures);
    error.with_verification(json!({"dependency_upgrade": gate}))
}

/// Commit must reject a changed selection even if its fresh proofs pass.
/// Keep any proof failures, or identify each changed slot that now needs
/// an explicit verify, including a transitive import with no call sites.
pub(super) fn changed_selection(owner: &Program, previous: &Value, current: &Value) -> ServerError {
    let error = conflict("verified dependency selections changed before commit");
    let before = &previous["dependency_upgrade"]["providers"];
    let mut gate = current["dependency_upgrade"].clone();
    let after = &gate["providers"];
    let mut failures = gate["failures"].as_array().cloned().unwrap_or_default();
    for slot in changed_names(before, after) {
        if failures
            .iter()
            .any(|row| row["package_slot"].as_str() == Some(slot.as_str()))
        {
            continue;
        }
        let mut sites: Vec<_> = gate["checks"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|row| row["package_slot"].as_str() == Some(slot.as_str()))
            .cloned()
            .collect();
        if sites.is_empty() {
            // A changed import may be transitive and have no call sites.
            // Name its actual owners, including a removed branch.
            let key = format!("{slot}:native_package");
            let mut callers = BTreeSet::new();
            for (name, provider) in [before, after].into_iter()
                .filter_map(Value::as_object).flatten()
            {
                if provider["imports"].get(&key).is_some() {
                    callers.insert(name.as_str());
                }
            }
            if callers.is_empty() || owner.tables["imports"].contains_key(&key) {
                callers.insert(&owner.name);
            }
            sites.extend(callers.into_iter().map(|name| rejected_slot(name, slot, &error)));
        }
        for mut row in sites {
            row["status"] = json!("REJECTED");
            row["code"] = json!(error.code);
            row["message"] = json!(error.message);
            row["obligation"] = json!("reverify_dependency_selection");
            row["candidate_version"] = after[slot]["version_hash"].clone();
            row["candidate_imports"] = after[slot]["imports"].clone();
            failures.push(row);
        }
    }
    for row in &mut failures {
        let slot = row["package_slot"].as_str().unwrap_or_default();
        let prior = &before[slot];
        row["previous_version"] = prior["version_hash"].clone();
        row["previous_imports"] = prior["imports"].clone();
    }
    gate["ok"] = json!(false);
    gate["message"] = json!(error.message);
    gate["failures"] = Value::Array(failures);
    error.with_verification(json!({"dependency_upgrade": gate}))
}

struct Gate<'a> {
    views: Option<&'a publication::Views<'a>>,
    server: &'a Server,
    previous_providers: &'a Value,
    providers: Value,
    // These scalar proofs have no target premises. Reuse within this one
    // immutable evaluation only for identical provider, implementation,
    // public, prototype and required identities. Each target and site still
    // has its own selected-binding check and context identity.
    proofs: BTreeMap<String, (Value, Result<()>)>,
    feature_contexts: BTreeSet<String>,
    checks: Vec<Value>,
    failures: Vec<Value>,
}

enum OwnerRole {
    Candidate,
    Dependency,
    Incoming,
}

impl Gate<'_> {
    fn check_owner(
        &mut self,
        owner: &Program,
        previous: Option<&Program>,
        selected: &BTreeMap<&str, &Program>,
        role: OwnerRole,
    ) -> Result<()> {
        let incoming_only = matches!(role, OwnerRole::Incoming);
        if !incoming_only {
            callbacks::check(self.server, owner)?;
            let preview = matches!(role, OwnerRole::Candidate).then_some(selected);
            self.feature_contexts.extend(effects::check_limits_in(
                self.server, owner, None, None, preview,
            )?);
        }
        let pins = native_pins(owner)?;
        if pins.is_empty() {
            return Ok(());
        }
        let targets = caller_targets_in(owner, self.views.map(|views| (self.server, views)))?;
        self.check_sites(owner, previous, selected, incoming_only, &pins, &targets, None)
    }

    fn check_sites(
        &mut self,
        owner: &Program,
        previous: Option<&Program>,
        selected: &BTreeMap<&str, &Program>,
        incoming_only: bool,
        pins: &BTreeMap<String, Option<String>>,
        targets: &BTreeMap<String, BTreeSet<native::Target<'static>>>,
        staged: Option<&llmlang_spg::hosted_vector::SelectedDispatch>,
    ) -> Result<()> {
        let before = previous.map(native_pins).transpose()?.unwrap_or_default();
        let guarded: BTreeSet<_> = owner.tables["contract_rules"]
            .values()
            .filter(|rule| rule["kind"] == "requires")
            .filter_map(|rule| rule["contract_hash"].as_str())
            .collect();
        let owner_package = owner.package();
        let mut catalogs = BTreeMap::new();
        // This immutable selection fixes the provider object for each slot.
        // Each call still selects its own target, contract and proof.
        let mut packages = BTreeMap::new();
        for (caller, row) in &owner.tables["functions"] {
            // A separate incremental pass checks only the newly staged row.
            // Its immutable base was checked in the live workspace pass.
            if let Some(scope) = staged {
                if caller != &scope.function().impl_hash {
                    continue;
                }
                bootstrap_byte_emitter::selected_dispatch_vectors(&owner_package, row, scope)?;
            }
            let mut calls = Vec::new();
            sites(&row["canonical_body"], "/canonical_body", &mut calls)?;
            if calls.is_empty() {
                continue;
            }
            let byte_builder = row["canonical_body"]["body"]["kind"] == llmlang_spg::canonical_ast::byte_program::KIND
                && !llmlang_spg::canonical_ast::byte_program::vectors(&row["canonical_body"])
                    .map_err(validation)?.is_empty();
            let bootstrap_vectors = staged.is_some() || super::stream_dispatch::covers(row) || byte_builder || super::startup_frame::reserved_output::covers(row)
                || super::startup_frame::project_helper::covers(row)
                || unified_source::prefix_rewrite(&owner_package, row)?.is_some()
                || super::bootstrap_byte_emitter::row_calls(
                    &owner_package, row, &owner_package.function_signature(row).map_err(validation)?,
                )?.is_some();
            let scope = llmlang_spg::target_scope(row).map_err(validation)?;
            let scoped = dependent_syscall::scoped_requirement(&row["canonical_body"])?;
            let mut hosted_plan = None;
            for (path, call) in calls {
                let slot = call.package_slot.as_str();
                let Some(&provider) = selected.get(slot) else {
                    if incoming_only {
                        continue;
                    }
                    return Err(validation(format!("unresolved package call slot {slot}")));
                };
                let version = Server::unified_version_hash(provider)?;
                let inputs = if incoming_only {
                    provider.publication_inputs()?
                } else {
                    self.providers[slot].clone()
                };
                if !pins
                    .get(slot)
                    .is_some_and(|pin| pin.as_deref().is_none_or(|pin| pin == version))
                {
                    return Err(validation(format!(
                        "unresolved native_package pin for {slot}"
                    )));
                }
                if !catalogs.contains_key(slot) {
                    catalogs.insert(call.package_slot.clone(), Server::native_catalog(provider)?);
                }
                // A proof of contract refinement is conditional on the
                // caller meeting RequiredPre. Never discharge a nontrivial
                // application condition using a skipped caller proof.
                let missing_caller_proof = guarded.contains(call.required_contract_hash.as_str())
                    && !scalar_source::supported_signature(&owner_package, row)
                    && !(super::sum_call::covers(row)
                        && super::structural_result::observer::covers(row, &owner_package.function_signature(row).map_err(validation)?.typed))
                    && !(super::structural_result::calls::present(row)
                        && super::structural_result::proof::signature(&owner_package, row)?.is_some());
                let binding = catalogs[slot].get(&call.qualified_interface);
                let source = llmlang_spg::source_member(scope.0, scope.1);
                let source_targets = [scope];
                let candidates = if source { &source_targets[..] } else { llmlang_spg::BUILD_TARGETS };
                for &target in candidates {
                    if !llmlang_spg::target_matches(scope, target)
                        || targets
                            .get(caller)
                            .is_some_and(|supported| !supported.contains(&target))
                    {
                        continue;
                    }
                    let mut check = json!({
                        "obligation": "resolve_interface_and_target",
                        "package_slot": slot,
                        "candidate_version": version, "candidate_imports": inputs["imports"],
                        "caller_package": owner.name, "caller_impl_hash": caller,
                        "call_site": path, "target": {"arch": target.0, "os": target.1},
                        "qualified_interface": call.qualified_interface,
                        "required_interface_hash": call.required_interface_hash,
                        "required_contract_hash": call.required_contract_hash,
                        "function_signature_hash": call.function_signature_hash,
                        "candidate_interface_hash": binding.map(|b| &b.pin.interface_hash),
                        "candidate_contract_hash": binding.map(|b| &b.pin.required_contract_hash),
                        "assumptions": [],
                    });
                    let result = (|| -> Result<()> {
                        let binding = binding.ok_or_else(|| {
                            validation(format!(
                                "missing provider interface {}",
                                call.qualified_interface
                            ))
                        })?;
                        let interface = &provider.tables["interfaces"][&binding.pin.interface_hash];
                        let (binding_scope, implementation) =
                            binding.select(target, &provider.tables["functions"])?;
                        let function = &provider.tables["functions"][implementation];
                        if source {
                            check["execution"] = json!("Unsupported");
                        }
                        check["binding_scope"] = json!(binding_scope);
                        check["impl_hash"] = json!(implementation);
                        check["provided_contract_hash"] =
                            function["provided_contract_hash"].clone();
                        if interface["function_signature_hash"] != call.function_signature_hash {
                            return Err(validation(
                                "candidate prototype differs from caller signature",
                            ));
                        }
                        let required = owner_package.function_signature(&json!({"function_signature_hash":call.function_signature_hash})).map_err(validation)?;
                        if source && binding_scope != scope
                            && llmlang_spg::named_function_text::vector_clone_parameter(&required.typed).is_some()
                        {
                            return Err(validation("missing exact source clone binding"));
                        }
                        let package = match packages.entry(call.package_slot.clone()) {
                            std::collections::btree_map::Entry::Occupied(entry) => {
                                run_timing::measure("admission", "reuse provider package", || {
                                    Ok::<_, ServerError>(entry.into_mut())
                                })?
                            }
                            std::collections::btree_map::Entry::Vacant(entry) => {
                                run_timing::measure("admission", "provider package", || {
                                    Ok::<_, ServerError>(entry.insert(provider.package()))
                                })?
                            }
                        };
                        let public = package.function_signature(interface).map_err(validation)?;
                        if public != required {
                            return Err(validation("candidate prototype differs from caller signature"));
                        }
                        let actual = package.function_signature(function).map_err(validation)?;
                        let boundary = if function["function_signature_hash"] == call.function_signature_hash {
                            loans::boundary(&required, &public, &actual)?
                        } else {
                            use llmlang_spg::signature_bindings::{check_binding, resolve_with};
                            let selected = check_binding(package, interface, function, Some(version), target)
                                .map_err(|e| validation(format!("candidate prototype differs from caller signature: {e}")))?;
                            // The requirement names the provider's types. Replay it
                            // using only that provider's exact version and ABI.
                            // Record callers additionally check their own layouts
                            // before either publication contributes to linking.
                            let retained = resolve_with(&required, |name| {
                                selected.records.get(name).cloned().ok_or_else(|| {
                                    llmlang_spg::Error::Invalid(format!("unresolved structure {name}"))
                                })
                            }).map_err(validation)?;
                            check["resolved_structures"] = json!(selected.records);
                            loans::boundary(&retained.signature, &selected.signature, &actual)?
                        };
                        check["callable_boundary_hash"] = json!(boundary);
                        if super::unified_float::has_imports(row) {
                            let (refinement, proof) = super::unified_float::prove_call(
                                self.server, owner, caller, &call, provider, implementation, target,
                            )?;
                            check["obligation"] = json!("dependency_compatibility");
                            check["refinement_proof"] = json!(refinement);
                            check["implementation_proof"] = proof;
                            return Ok(());
                        }
                        if effects::restricted(owner, &call.required_contract_hash) {
                            check["obligation"] = json!("selected_source_effects");
                            effects::scheduling::check_public(owner, &call, provider, &binding.pin.required_contract_hash)?;
                            let facts = effects::resolve(self.server, provider, implementation, target)?;
                            if let Some(context) = facts.enforce(self.server,provider,implementation,target,owner,&call.required_contract_hash)? {
                                check["feature_context"] = json!(context);
                                self.feature_contexts.insert(context);
                            }
                        }
                        if super::hosted::covers(row) {
                            let refs = super::hosted::refs(row)?;
                            let index = refs.iter().position(|r| r == &call)
                                .ok_or_else(|| validation("unknown hosted call"))?;
                            let name = llmlang_spg::canonical_ast::hosted::registration(&call.qualified_interface)
                                .ok_or_else(|| validation("unregistered hosted operation"))?;
                            if path != format!("/canonical_body/body/providers/{index}")
                                || scope != native::LINUX_X86_64 || binding_scope != scope || target != scope
                                || provider.name != call.package_slot || !authorized_owner(&provider.name)
                                || binding.pin.interface_hash != call.required_interface_hash
                                || binding.pin.required_contract_hash != call.required_contract_hash
                                || function["provided_contract_hash"] != call.required_contract_hash
                                || missing_caller_proof || pins[slot].as_deref() != Some(version)
                                || unified_source::registered_builtin_selection(provider, &call, &name, target)? != implementation
                            {
                                return Err(validation("hosted operation requires exact Linux registration"));
                            }
                            let boundaries = super::primitive_contracts::resolve(
                                &package, &BTreeSet::from([implementation]), &BTreeMap::new(), target,
                            )?;
                            let [boundary] = boundaries.rows.as_slice() else {
                                return Err(validation("missing hosted assumption"));
                            };
                            if boundary["status"] != "ASSUMED" || boundary["primitive"] != name {
                                return Err(validation("incorrect hosted assumption"));
                            }
                            check["obligation"] = json!("dependency_compatibility");
                            check["refinement_proof"] = json!("identical_empty_contract");
                            check["implementation_proof"] = json!({"status":"ASSUMED",
                                "runtime_digest":boundary["primitive_runtime_digest"]});
                            check["assumptions"] = json!([boundary["primitive_contract_hash"]]);
                            return Ok(());
                        }
                        if let Some(reference) = super::unified_simd::forward::reference(row) {
                            if call != reference || path != "/canonical_body/body/statements/0/value"
                                || scope != native::LINUX_X86_64 || binding_scope != scope || target != scope
                                || provider.name != call.package_slot || !llmlang_spg::primitive::authorized_owner(&provider.name) || binding.pin.interface_hash != call.required_interface_hash
                                || binding.pin.required_contract_hash != call.required_contract_hash
                                || function["provided_contract_hash"] != call.required_contract_hash
                                || row["provided_contract_hash"] != call.required_contract_hash
                                || missing_caller_proof || pins[slot].as_deref() != Some(version)
                            {
                                return Err(validation("instruction requires an exact provider source contract"));
                            }
                            return super::unified_simd::forward::dependency(self.server, provider, implementation, &call, &mut check);
                        }
                        use llmlang_spg::checked_callback::{Application, Target};
                        let callback = matches!(
                            Application::from_body(&row["canonical_body"]).map_err(validation)?,
                            Some(Application { target: Target::PackageCall(edge), .. }) if edge == call
                        );
                        if callback {
                            callbacks::provider_closure(self.server, provider, implementation, target)?;
                            check["retained_callback"] = callbacks::retained::premises(owner, caller, &call, target)?;
                            check["importer_version"] = json!(Server::unified_version_hash(owner)?);
                        }
                        if callback && llmlang_spg::checked_callback::record_operand(
                            &owner_package.function_signature(row).map_err(validation)?.typed).is_some()
                        {
                            if pins.get(slot).and_then(|v| v.as_deref()) != Some(version) {
                                return Err(validation("record callback requires exact provider version"));
                            }
                            let proof = callbacks::records::selection(&owner_package,package,&call,function,
                                &binding.pin.required_contract_hash)?;
                            check["obligation"] = json!("dependency_compatibility");
                            check["refinement_proof"] = proof["refinement_proof"].clone();
                            check["implementation_proof"] = proof["implementation_proof"].clone();
                            return Ok(());
                        }
                        if callback && llmlang_spg::checked_callback::pointer_shape(
                            &owner_package.function_signature(row).map_err(validation)?.typed)
                        {
                            if pins.get(slot).and_then(|v| v.as_deref()) != Some(version) {
                                return Err(validation("pointer callback requires an exact pinned interface and contract"));
                            }
                            check["implementation_proof"] = callbacks::retained::pointer_proof(
                                provider, implementation, &call, &binding.pin.interface_hash,
                                &binding.pin.required_contract_hash,
                            )?;
                            check["obligation"] = json!("dependency_compatibility");
                            check["refinement_proof"] = json!("identical_empty_contract");
                            return Ok(());
                        }
                        if super::shared_call::covers(row) {
                            if missing_caller_proof || pins.get(slot).and_then(|v| v.as_deref()) != Some(version)
                                || provider.publication_inputs()? != inputs
                            {
                                return Err(validation("unresolved shared operation provider"));
                            }
                            return super::shared_call::instance(&owner_package, row)?.dependency(
                                provider, package, &call, implementation, target, &mut check,
                            );
                        }
                        if shared_forward::covers(row) {
                            if missing_caller_proof || path != "/canonical_body/body/statements/0/value"
                                || pins.get(slot).and_then(|v| v.as_deref()) != Some(version)
                                || provider.publication_inputs()? != inputs
                            {
                                return Err(validation("unresolved selected shared sequence call"));
                            }
                            return prove_shared_forward(
                                self.server, owner, caller, &call, provider, implementation, target, &mut check,
                            );
                        }
                        if structural_result::record_sum::present(row) {
                            if pins.get(slot).and_then(|v|v.as_deref()) != Some(version)
                                || binding_scope != target || provider.publication_inputs()? != inputs
                            {
                                return Err(validation("unresolved mixed package selection"));
                            }
                            check["obligation"] = json!("caller_contract_refinement");
                            let (types, refinement) = mixed_cases::boundary(
                                &owner_package, package, &call, implementation, &binding.pin, target,
                            )?;
                            check["selected_record_types"] = json!(types);
                            check["refinement_proof"] = json!(refinement);
                            check["obligation"] = json!("implementation_conformance_and_public_refinement");
                            let key = hash(&("mixed-case-provider/v1", slot, &inputs, implementation,
                                &binding.pin, target))?;
                            let (proof, result) = self.proofs.entry(key).or_insert_with(|| {
                                match prove_provider(self.server, provider, implementation, &binding.pin.required_contract_hash) {
                                    Ok(proof) => (proof, Ok(())),
                                    Err(e) => (Value::Null, Err(e)),
                                }
                            });
                            if let Err(error) = result {
                                return Err(ServerError::new(error.code, &error.message));
                            }
                            check["implementation_proof"] = proof.clone();
                            check["obligation"] = json!("dependency_compatibility");
                            return Ok(());
                        }
                        if structural_result::nominal::external(row)?.is_some() {
                            if path != "/canonical_body/body/operation/package"
                                || pins.get(slot).and_then(|v|v.as_deref())!=Some(version)
                                || provider.publication_inputs()? != inputs {
                                return Err(validation("unresolved selected nominal package call"));
                            }
                            return prove_nominal(owner, caller, &call, provider, implementation, target,
                                &mut check, |public| prove_provider(self.server, provider, implementation, public));
                        }
                        if super::record_call::tail(row) {
                            let context = hash(&(
                                "llmlang-dependency-verification/v2",
                                &owner.manifest.language_version,
                                &owner.manifest.language_component_registry_digest,
                                &self.providers,
                                &check,
                            ))?;
                            if missing_caller_proof || path != "/canonical_body/body/call"
                                || super::record_call::external(row)?.as_ref() != Some(&call)
                                || !provider.unified || provider.name != call.package_slot
                                || Server::unified_version_hash(provider)? != version
                                || provider.publication_inputs()? != inputs
                                || row["provided_contract_hash"] != call.required_contract_hash
                            {
                                return Err(validation("changed record provider or application contract"));
                            }
                            let selected = super::publication::select_package_binding(
                                provider, &call, &call.qualified_interface, target,
                            )?;
                            if selected.implementation_hash != implementation {
                                return Err(validation("record call selected a different implementation"));
                            }
                            let (id, expected) = selected::record_obligation(
                                owner, provider, caller, row, &call, &selected, target, &inputs,
                            )?;
                            // Rebuild the retained application and its selected layout.
                            // The state solver still checks writes in the caller's places.
                            let (plan, types) = selected::record_plan(
                                self.server, owner, provider, row, &call, implementation, target,
                            )?;
                            check["obligation"] = json!("dependency_compatibility");
                            let observer = plan.generic_sum
                                && llmlang_spg::named_function_text::sum_call::observer_call(&row["canonical_body"]);
                            if !observer {
                                check["refinement_proof"] = if owner.tables["contract_rules"].values()
                                    .any(|r| r["contract_hash"] == call.required_contract_hash) {
                                    json!("identical_record_result_contract")
                                } else { json!("identical_empty_contract") };
                            }
                            check["verification_context_hash"] = if plan.generic_sum {
                                let args = &row["canonical_body"]["body"]["call"]["type_arguments"];
                                check["implementation_proof"] = json!({"backend":"parametric_sum",
                                    "provider":implementation, "type_arguments":args,
                                    "obligation_hash":id});
                                if observer {
                                    let public = &selected.pin.required_contract_hash;
                                    check["obligation"] = json!("caller_contract_refinement");
                                    let refinement = visible_refinement(&owner_package, &call, package, public)?;
                                    check["obligation"] = json!("implementation_conformance_and_public_refinement");
                                    let proof = prove_provider(self.server, provider, implementation, public)?;
                                    let path = if super::sum_call::covers(function) {
                                        let deps = self.server.resolve_unified_dependencies(provider)?;
                                        Some(selected::forwarded_sum(self.server, &deps, provider, implementation, args, target)?)
                                    } else { None };
                                    check["implementation_proof"]["provider_proof"] = proof.clone();
                                    check["obligation"] = json!("dependency_compatibility");
                                    check["refinement_proof"] = refinement;
                                    let base = hash(&("llmlang-sum-observer-context/v1", &context, &expected, args, path, proof))?;
                                    if public == &call.required_contract_hash {
                                        json!(base)
                                    } else {
                                        json!(hash(&("llmlang-sum-observer-refinement/v1", base, &check["refinement_proof"]))?)
                                    }
                                } else if super::sum_call::covers(function) {
                                    let dependencies = self.server.resolve_unified_dependencies(provider)?;
                                    let inner = selected::forwarded_sum(self.server, &dependencies, provider, implementation, args, target)?;
                                    json!(hash(&("llmlang-forwarded-sum-context/v1", &context, &expected, args, inner))?)
                                } else {
                                    json!(hash(&("llmlang-parametric-sum-context/v1", &context, &expected, args))?)
                                }
                            } else {
                                check["selected_record_types"] = json!(types);
                                json!(hash(&("llmlang-record-call-context/v2", &context, &expected, &types, &plan.jobs))?)
                            };
                            return Ok(());
                        }
                        if foreign_tail::covers(row) {
                            let context = hash(&(
                                "llmlang-dependency-verification/v2",
                                &owner.manifest.language_version,
                                &owner.manifest.language_component_registry_digest,
                                &self.providers,
                                &check,
                            ))?;
                            if path != "/canonical_body/body/call" {
                                return Err(validation("unexpected typed foreign call location"));
                            }
                            let evidence = foreign_tail::verify(
                                self.server, &owner_package, row, provider, target, &call, &inputs,
                            )?;
                            check["obligation"] = json!("dependency_compatibility");
                            check["verification_context_hash"] = json!(hash(&(
                                "llmlang-foreign-tail-context/v1", &context, &evidence,
                            ))?);
                            check["refinement_proof"] = json!("identical_empty_contract");
                            check["assumptions"] = json!([format!("sha256:{}", hash(&evidence["native_resolution"])?)]);
                            check["implementation_proof"] = evidence;
                            return Ok(());
                        }
                        if (super::stream_dispatch::covers(row) && super::stream_dispatch::uses_file(row, &call)?)
                            || super::file_buffer::covers(row)
                            || super::startup_frame::ordinary_output::covers(row)
                            || super::startup_frame::ordinary_launcher::covers(row)
                        {
                            use llmlang_spg::canonical_ast::ordinary_run_frame as frame;
                            let buffer = super::file_buffer::covers(row) || super::stream_dispatch::covers(row);
                            if super::startup_frame::ordinary_output::covers(row) {
                                frame::Frame::from_body(&row["canonical_body"])
                                    .and_then(|frame|frame.check_provider(&provider.package(), &call, function))
                                    .map_err(validation)?;
                            } else if super::startup_frame::ordinary_launcher::covers(row) {
                                llmlang_spg::canonical_ast::ordinary_launcher::selected_frame(row)
                                    .and_then(|frame|frame.check_provider(&provider.package(), &call, function)).map_err(validation)?;
                            } else {
                                super::file_buffer::check_provider(&provider.package(), row, &call, function)?;
                            }
                            let selection = obligations::dependent_provider_inputs(version, &inputs["imports"])?;
                            let mut catalog = if buffer {
                                super::file_buffer::catalog(&owner_package,row,&call.package_slot)?
                            } else {
                                frame::Catalog::selected(&owner_package.tables["imports"],&call.package_slot).map_err(validation)?
                            };
                            catalog.require(version, Some(&selection)).map_err(validation)?;
                            if provider.name != call.package_slot || target != native::LINUX_X86_64
                                || binding_scope != target || function["impl_hash"] != implementation
                                || binding.pin.version_hash != version
                                || binding.pin.interface_hash != call.required_interface_hash
                                || binding.pin.required_contract_hash != call.required_contract_hash
                                || function["provided_contract_hash"] != call.required_contract_hash
                            {
                                return Err(validation("ordinary frame requires its exact selected I/O publication"));
                            }
                            check["obligation"] = json!("dependency_compatibility");
                            check["refinement_proof"] = json!("identical_exact_contract");
                            check["provider_inputs_hash"] = json!(selection);
                            return Ok(());
                        }
                        if missing_caller_proof {
                            check["obligation"] = json!("caller_precondition");
                            return Err(ServerError::new("UnsupportedProfile",
                                "the calling convention has no scalar proof of the required precondition"));
                        }
                        if let Some(operation) = llmlang_spg::canonical_ast::bootstrap_stdio_forward::ordinary(&row["canonical_body"]) {
                            let plan = crate::bootstrap_stdio_forward::Plan::replay_staged(self.server, owner, caller, row)?;
                            let expected = obligations::dependent_provider_inputs(version, &inputs["imports"])?;
                            if target != native::LINUX_X86_64 || path != crate::bootstrap_stdio_forward::CALL_SITE
                                || plan.call.callee_impl_hash != implementation
                                || plan.call.required_contract_hash != call.required_contract_hash
                                || plan.call.binding.as_ref().is_none_or(|actual| {
                                    actual.interface != binding.pin || actual.provider_inputs_hash.as_deref() != Some(expected.as_str())
                                })
                            {
                                return Err(validation("bootstrap stdio upgrade differs from its exact selected provider"));
                            }
                            check["obligation"] = json!("dependency_compatibility");
                            if operation == llmlang_spg::canonical_ast::bootstrap_stdio_forward::Operation::Read {
                                let proof = plan.read_proof()?;
                                let catalog = proof["catalog_digest"].as_str()
                                    .ok_or_else(|| validation("missing approved bootstrap reader catalog"))?;
                                check["refinement_proof"] = json!("identical_selected_read_prefix");
                                check["implementation_proof"] = json!({
                                    "backend":"checked_bootstrap_read_tail", "status":"CHECKED_CONDITIONAL",
                                    "obligation_hash":plan.obligation(&owner.manifest)?.0,
                                    "read_query_hash":proof["query_hash"],
                                });
                                check["assumptions"] = json!([format!("sha256:{catalog}")]);
                                return Ok(());
                            }
                            if operation == llmlang_spg::canonical_ast::bootstrap_stdio_forward::Operation::WriteAll {
                                let proof = plan.write_proof()?;
                                let catalog = proof.evidence["catalog_digest"].as_str()
                                    .ok_or_else(|| validation("missing approved bootstrap writer catalog"))?;
                                check["refinement_proof"] = json!("identical_empty_contract");
                                check["implementation_proof"] = json!({
                                    "backend":"checked_bootstrap_write_all_tail", "status":"CHECKED_CONDITIONAL",
                                    "obligation_hash":plan.obligation(&owner.manifest)?.0,
                                    "write_query_hash":proof.evidence["query_hash"],
                                });
                                check["assumptions"] = json!([format!("sha256:{catalog}")]);
                                return Ok(());
                            }
                            let proof = plan.acquisition_proof()?;
                            check["refinement_proof"] = json!("identical_empty_contract");
                            let backend = if operation == llmlang_spg::canonical_ast::bootstrap_stdio_forward::Operation::Stdin {
                                "checked_bootstrap_stdin_tail"
                            } else {
                                "checked_bootstrap_stdout_tail"
                            };
                            check["implementation_proof"] = json!({
                                "backend":backend, "status":"CHECKED_CONDITIONAL",
                                "obligation_hash":plan.obligation(&owner.manifest)?.0,
                                "ownership_query_hash":proof.evidence["query_hash"],
                            });
                            let catalog = proof.evidence["catalog_digest"].as_str()
                                .ok_or_else(|| validation("missing approved bootstrap acquisition catalog"))?;
                            check["assumptions"] = json!([format!("sha256:{catalog}")]);
                            return Ok(());
                        }
                        if let Some(proof) = errno_adapter::forward::proof(&owner_package, row)? {
                            if proof["required"] != json!(call) || missing_caller_proof {
                                return Err(validation("changed public errno requirement"));
                            }
                            let evidence = errno_adapter::forward::selected(self.server, provider, implementation,
                                &call, &binding.pin.interface_hash, &binding.pin.required_contract_hash, target)?;
                            check["obligation"] = json!("dependency_compatibility");
                            check["refinement_proof"] = json!("identical_exact_contract");
                            check["public_forward"] = proof;
                            check["assumptions"] = evidence["assumptions"].clone();
                            check["implementation_proof"] = evidence;
                            return Ok(());
                        }
                        if super::errno_adapter::covers(row) {
                            let plan = super::errno_adapter::derive(self.server, owner, caller, row, true)?;
                            let index = plan.refs.iter().position(|r| r == &call).ok_or_else(|| validation("unknown errno call"))?;
                            let selected = &plan.calls[index];
                            let expected = obligations::dependent_provider_inputs(version, &inputs["imports"])?;
                            if target != native::LINUX_X86_64 || path != format!("/canonical_body/body/calls/{index}")
                                || selected.callee_impl_hash != implementation || missing_caller_proof
                                || selected.binding.as_ref().is_none_or(|b| b.interface != binding.pin
                                    || b.provider_inputs_hash.as_deref() != Some(expected.as_str())) {
                                return Err(validation("errno selection changed"));
                            }
                            check["obligation"] = json!("dependency_compatibility");
                            check["refinement_proof"] = json!("identical_empty_contract");
                            check["implementation_proof"] = plan.proof.clone();
                            check["assumptions"] = plan.proof["assumptions"].clone();
                            return Ok(());
                        }
                        if row["canonical_body"]["body"]["kind"] == "literal_write_loop" {
                            let plan = write_loop::replay(self.server, owner, caller, row)?;
                            let expected = obligations::dependent_provider_inputs(version, &inputs["imports"])?;
                            if target != native::LINUX_X86_64 || path != "/canonical_body/body/write"
                                || plan.call.callee_impl_hash != implementation
                                || plan.call.required_contract_hash != call.required_contract_hash
                                || plan.call.binding.as_ref().is_none_or(|actual| {
                                    actual.interface != binding.pin || actual.provider_inputs_hash.as_deref() != Some(expected.as_str())
                                })
                            {
                                return Err(validation("literal write replay selected a different provider"));
                            }
                            check["obligation"] = json!("dependency_compatibility");
                            check["refinement_proof"] = json!("identical_empty_contract");
                            check["implementation_proof"] = json!({
                                "backend": "checked_literal_write", "status": "CHECKED_CONDITIONAL",
                                "query_hash": plan.evidence["query_hash"],
                            });
                            let catalog = plan.evidence["provider"]["catalog_digest"].as_str()
                                .ok_or_else(|| validation("missing approved literal write catalog"))?;
                            check["assumptions"] = json!([format!("sha256:{catalog}")]);
                            return Ok(());
                        }
                        if row["canonical_body"]["body"]["kind"] == "stdio_entry" {
                            let (index, role) = match path.as_str() {
                                site if site.starts_with("/canonical_body/body/extra/") => {
                                    let index = site.trim_start_matches("/canonical_body/body/extra/").parse::<usize>()
                                        .map_err(|_| validation("invalid numeric call index"))?;
                                    let Some(extra) = row["canonical_body"]["body"]["extra"].as_array() else {
                                        return Err(validation("unexpected numeric dependency"));
                                    };
                                    if index >= extra.len() || site != format!("/canonical_body/body/extra/{index}") {
                                        return Err(validation("invalid numeric call site"));
                                    }
                                    (index + 2, "numeric")
                                }
                                "/canonical_body/body/join" if row["canonical_body"]["body"]["join"].is_object() => (2, "join"),
                                "/canonical_body/body/stdout" => (0, "stdout"),
                                "/canonical_body/body/write" => (1, "write_all"),
                                _ => return Err(validation("unrecognized hosted stdio call site")),
                            };
                            if hosted_plan.is_none() {
                                hosted_plan = Some(stdio_entry::replay(self.server, owner, caller, row)?);
                            }
                            let plan = hosted_plan.as_ref().expect("replayed this caller");
                            let selected = &plan.calls[index];
                            let expected = obligations::dependent_provider_inputs(version, &inputs["imports"])?;
                            if target != native::LINUX_X86_64 || selected.callee_impl_hash != implementation
                                || selected.required_contract_hash != call.required_contract_hash
                                || selected.binding.as_ref().is_none_or(|actual| {
                                    actual.interface != binding.pin || actual.provider_inputs_hash.as_deref() != Some(expected.as_str())
                                })
                            {
                                return Err(validation("hosted stdio replay selected a different provider"));
                            }
                            check["obligation"] = json!("dependency_compatibility");
                            if role == "numeric" {
                                let name = call.qualified_interface.as_str();
                                let proof = &plan.evidence["numeric"]["providers"][name];
                                if proof["implementation"] != implementation || binding.pin.required_contract_hash != call.required_contract_hash
                                    || binding.pin.interface_hash != call.required_interface_hash || missing_caller_proof {
                                    return Err(validation("unproved numeric dependency or guard"));
                                }
                                if function["provided_contract_hash"] != call.required_contract_hash {
                                    if call.package_slot == plan.entry.stdout.package_slot || proof["provided_contract_hash"] != function["provided_contract_hash"] {
                                        return Err(validation("numeric contract differs from replayed provider"));
                                    }
                                    return prove(self.server, owner, &call, provider, implementation, &binding.pin.required_contract_hash, &mut check);
                                }
                                if proof.get("catalog_digest").is_some() {
                                    let digest = proof["catalog_digest"].as_str().ok_or_else(|| validation("missing numeric I/O premise"))?;
                                    check["implementation_proof"] = proof.clone();
                                    check["refinement_proof"] = json!("identical_file_contract");
                                    check["assumptions"] = json!([format!("sha256:{digest}")]);
                                    return Ok(());
                                }
                                if unified_source::SequenceProfile::decode(&function["canonical_body"]).is_some() {
                                    return prove_sequence_provider(self.server, provider, implementation, &call.required_contract_hash, &mut check);
                                }
                                if super::generic_arithmetic::unified(function) {
                                    let roots = BTreeSet::from([implementation]);
                                    let dependencies = self.server.dependency_packages(provider)?;
                                    let package = self.server.combine_selected(provider, &dependencies)?;
                                    let plan = self.server.prepare_selected_backend("verify", provider, &package, Some(&roots), &dependencies, false)?;
                                    let unsupported = plan.unsupported.iter().collect::<Vec<_>>();
                                    let result = self.server.check_plan("verify", &plan, &package, provider, &unsupported)?;
                                    let checks = result["report"]["generic_arithmetic_checks"].as_array()
                                        .ok_or_else(|| validation("missing checked numeric provider proofs"))?;
                                    if result["ok"] != true || !["body_conformance", "public_refinement"].iter().all(|kind| {
                                        checks.iter().any(|c| c["status"] == "VERIFIED" && c["kind"] == *kind
                                            && c["contract_hash"] == call.required_contract_hash && c["implementation_hash"] == implementation
                                            && (*kind == "body_conformance" || c["interface_hash"] == call.required_interface_hash))
                                    }) { return Err(validation("incomplete checked arithmetic proof")); }
                                    check["implementation_proof"] = json!({"backend":"generic_arithmetic","checks":checks});
                                    check["refinement_proof"] = json!("identical_checked_contract");
                                    return Ok(());
                                }
                                if super::shared_call::covers(function) {
                                    let premise = &proof["shared_predicate"];
                                    if premise["caller_impl_hash"] != implementation
                                        || premise["implementation_proof"]["status"] != "ASSUMED"
                                        || !premise["assumptions"].is_array()
                                    {
                                        return Err(validation("missing selected predicate premise"));
                                    }
                                    check["assumptions"] = premise["assumptions"].clone();
                                    check["implementation_proof"] = json!({
                                        "backend":"affine_comparison", "body_hash":function["body_hash"],
                                        "premise":premise,
                                    });
                                    check["refinement_proof"] = json!("identical_empty_contract");
                                    return Ok(());
                                }
                                if unified_source::is_empty_sequence(function) {
                                    unified_source::reference_ir(package, function)?;
                                    if !native::slice_len_is_intrinsic(&provider.manifest.language_version, &catalogs[slot]) {
                                        return Err(validation("shadowed length observation"));
                                    }
                                    check["implementation_proof"] = json!({"backend":"exact_shared_length","body_hash":function["body_hash"]});
                                    check["refinement_proof"] = json!("identical_empty_contract");
                                    return Ok(());
                                }
                                return prove(self.server, owner, &call, provider, implementation, &call.required_contract_hash, &mut check);
                            }
                            if role == "join" {
                                return prove_sequence_provider(self.server, provider, implementation,
                                    &call.required_contract_hash, &mut check);
                            }
                            check["refinement_proof"] = json!("identical_empty_contract");
                            check["implementation_proof"] = json!({
                                "backend": "checked_hosted_stdio", "status": "CHECKED_CONDITIONAL",
                                "source_query_hash": plan.evidence["query_hash"],
                                "native_query_hash": plan.evidence["native"]["query_hash"],
                            });
                            let catalog = plan.evidence[role]["catalog_digest"].as_str()
                                .ok_or_else(|| validation("missing approved hosted stdio catalog"))?;
                            check["assumptions"] = json!([format!("sha256:{catalog}")]);
                            return Ok(());
                        }
                        if row["canonical_body"]["body"]["kind"] == "file_release" {
                            if target != native::LINUX_X86_64 || path != "/canonical_body/body/close" {
                                return Err(validation("File release requires its exact Linux close site"));
                            }
                            let (replay, _) = native_resource::stdio_shape::replay_staged(
                                self.server, owner, &owner_package, caller, row,
                            )?.ok_or_else(|| validation("missing File cleanup evidence"))?;
                            native_resource::stdio_shape::check_staged_obligation(&owner_package, caller, &replay)?;
                            let selected = publication::select_package_binding(provider, &call, &call.qualified_interface, target)?;
                            let resolved = obligations::ResolvedCall {
                                callee_impl_hash: implementation.into(),
                                required_contract_hash: call.required_contract_hash.clone(),
                                binding: Some(selected.resolved_dependent_binding(target, &inputs)?),
                            };
                            let proof = &replay["provider"];
                            if proof["release"] != json!(resolved) {
                                return Err(validation("File release replay selected a different syscall publication"));
                            }
                            let compatibility = &proof["call_compatibility"];
                            let query = &compatibility["query"];
                            check["obligation"] = json!("dependency_compatibility");
                            check["refinement_proof"] = json!("identical_empty_contract");
                            check["implementation_proof"] = json!({
                                "backend": "checked_file_release", "status": compatibility["status"],
                                "obligation_hash": compatibility["obligation_hash"], "query_hash": proof["query_hash"],
                            });
                            let catalog = query["close_catalog"].as_str()
                                .ok_or_else(|| validation("missing File release catalog"))?;
                            check["assumptions"] = json!([format!("sha256:{catalog}"), query["primitive_contract"]]);
                            return Ok(());
                        }
                        if row["canonical_body"]["body"]["kind"] == "file_close" {
                            if target != native::LINUX_X86_64 || path != "/canonical_body/body/close" {
                                return Err(validation("owned close requires its exact Linux close site"));
                            }
                            let plan = native_resource::affine::owned_close::replay_staged(self.server, owner, caller, row)?;
                            let expected = obligations::dependent_provider_inputs(version, &inputs["imports"])?;
                            if plan.call.callee_impl_hash != implementation || plan.call.required_contract_hash != call.required_contract_hash
                                || plan.call.binding.as_ref().is_none_or(|selected| {
                                    selected.interface != binding.pin || selected.provider_inputs_hash.as_deref() != Some(expected.as_str())
                                })
                            {
                                return Err(validation("owned close replay selected a different syscall publication"));
                            }
                            check["obligation"] = json!("dependency_compatibility");
                            check["refinement_proof"] = json!("identical_empty_contract");
                            check["implementation_proof"] = json!({
                                "backend": "checked_owned_close", "status": "CHECKED_CONDITIONAL",
                                "obligation_hash": plan.obligation()?.0, "cleanup_impl_hash": plan.cleanup,
                            });
                            check["assumptions"] = json!([format!("sha256:{}", plan.assumption()?)]);
                            return Ok(());
                        }
                        if row["canonical_body"]["body"]["kind"] == "file_open" {
                            let plan = file_open_native::derive(self.server, owner, caller, row, true)?;
                            let selected = publication::select_package_binding(provider, &call, &call.qualified_interface, target)?;
                            let resolved = obligations::ResolvedCall {
                                callee_impl_hash: selected.implementation_hash.into(),
                                required_contract_hash: call.required_contract_hash.clone(),
                                binding: Some(selected.resolved_dependent_binding(target, &inputs)?),
                            };
                            if target != native::LINUX_X86_64 {
                                return Err(validation("changed File open target"));
                            }
                            let key = file_open_native::checked_provider_key(
                                &plan.providers, &path, &call, &resolved,
                            )?;
                            let premise = &plan.evidence["providers"][key];
                            let digest = premise["catalog_digest"].as_str().ok_or_else(|| validation("missing File open assumption"))?;
                            check["obligation"] = json!("dependency_compatibility");
                            check["refinement_proof"] = json!("identical_empty_contract");
                            check["implementation_proof"] = json!({"backend":"checked_file_open",
                                "status":"CHECKED_CONDITIONAL", "query_hash":plan.evidence["query_hash"]});
                            check["assumptions"] = json!([format!("sha256:{digest}")]);
                            return Ok(());
                        }
                        if row["canonical_body"]["body"]["kind"] == "file_seek" {
                            let input = file_seek_native::admission::AdmissionInput::replay_staged(
                                self.server, owner, caller, row,
                            )?;
                            let selected = publication::select_package_binding(
                                provider, &call, &call.qualified_interface, target,
                            )?;
                            let resolved = obligations::ResolvedCall {
                                callee_impl_hash: selected.implementation_hash.into(),
                                required_contract_hash: call.required_contract_hash.clone(),
                                binding: Some(selected.resolved_dependent_binding(target, &inputs)?),
                            };
                            input.check_selected_edge(&path, &resolved)?;
                            let linked = self.server.combined_package(owner)?;
                            let checked = self.server.check_file_resource_output(owner, &linked)?;
                            let proof = checked.seeks.get(caller).ok_or_else(|| {
                                validation("File seek upgrade requires the exact assembled caller evidence")
                            })?;
                            let (obligation, _) = input.obligation()?;
                            if proof["status"] != "CHECKED_CONDITIONAL" || proof["obligation_hash"] != obligation {
                                return Err(validation("File seek upgrade changed the assembled caller evidence"));
                            }
                            check["obligation"] = json!("dependency_compatibility");
                            check["refinement_proof"] = json!("identical_empty_contract");
                            check["implementation_proof"] = json!({
                                "backend": "checked_file_seek", "status": "CHECKED_CONDITIONAL",
                                "obligation_hash": obligation, "query_hash": proof["query_hash"],
                            });
                            check["assumptions"] = proof["assumptions"].clone();
                            return Ok(());
                        }
                        if row["canonical_body"]["body"]["kind"] == "file_acquisition" {
                            if target != native::LINUX_X86_64 || path != "/canonical_body/body/fcntl" {
                                return Err(validation("File acquisition requires its exact Linux fcntl site"));
                            }
                            let plan = native_resource::stdio_shape::replay_acquisition(self.server, owner, &owner_package, caller, row)?;
                            let expected = obligations::dependent_provider_inputs(version, &inputs["imports"])?;
                            if plan.call.callee_impl_hash != implementation || plan.call.required_contract_hash != call.required_contract_hash
                                || plan.call.binding.as_ref().is_none_or(|selected| {
                                    selected.interface != binding.pin || selected.provider_inputs_hash.as_deref() != Some(expected.as_str())
                                })
                            {
                                return Err(validation("File acquisition replay selected a different fcntl publication"));
                            }
                            check["obligation"] = json!("dependency_compatibility");
                            check["refinement_proof"] = json!("identical_empty_contract");
                            check["implementation_proof"] = json!({
                                "backend": "checked_stdio_acquisition", "status": "CHECKED_CONDITIONAL",
                                "fcntl_return_hash": plan.checked_return_hash, "cleanup_impl_hash": plan.cleanup,
                                "ownership_query_hash": plan.ownership_query_hash,
                            });
                            check["assumptions"] = json!([format!("sha256:{}", plan.descriptor_catalog)]);
                            return Ok(());
                        }
                        if let Some(mode) = llmlang_spg::canonical_ast::file_transfer::Mode::from_body(&row["canonical_body"]) {
                            let site = match mode {
                                llmlang_spg::canonical_ast::file_transfer::Mode::Read => "/canonical_body/body/read",
                                llmlang_spg::canonical_ast::file_transfer::Mode::Write => "/canonical_body/body/write",
                            };
                            if target != native::LINUX_X86_64 || path != site {
                                return Err(validation("File transfer requires its exact Linux syscall site"));
                            }
                            let transfer = crate::read_prefix::replay_staged(self.server, owner, caller, row)?;
                            let expected = obligations::dependent_provider_inputs(version, &inputs["imports"])?;
                            if transfer.call.callee_impl_hash != implementation || transfer.call.required_contract_hash != call.required_contract_hash
                                || transfer.call.binding.as_ref().is_none_or(|selected| {
                                    selected.interface != binding.pin || selected.provider_inputs_hash.as_deref() != Some(expected.as_str())
                                })
                            {
                                return Err(validation("File transfer replay selected a different syscall publication"));
                            }
                            let signature = package.function_signature(function).map_err(validation)?;
                            check["loan_frame"] = loans::check(
                                &signature, &transfer.evidence["provider_correspondence"],
                            )?;
                            check["obligation"] = json!("dependency_compatibility");
                            check["refinement_proof"] = json!("exact_required_contract");
                            check["implementation_proof"] = json!({"backend": if mode.kind() == "file_read" { "checked_file_read" } else { "checked_file_write" }, "status": "CHECKED_CONDITIONAL",
                                "source_query_hash": transfer.evidence["query_hash"], "native_query_hash": transfer.native["query_hash"]});
                            let assumption = transfer.evidence["provider_correspondence"]["catalog_digest"].as_str()
                                .ok_or_else(|| validation("missing approved File transfer catalog"))?;
                            check["assumptions"] = json!([format!("sha256:{assumption}")]);
                            return Ok(());
                        }
                        if let Some(requirement) = &scoped {
                            if target != native::LINUX_X86_64 || requirement != &call
                                || path != "/canonical_body/body/statements/0/value"
                                || binding.pin.required_contract_hash != call.required_contract_hash
                            {
                                return Err(validation("scoped transfer requires its exact site, target and public contract"));
                            }
                            return prove_scoped_transfer(&owner_package, row, &call, provider, implementation, &mut check);
                        }
                        let checked_trap = (unified_source::is_vector_clone(row)
                            && path == "/canonical_body/body/on_push_failure")
                            || (super::decimal_text::applies(row) && matches!(path.as_str(),
                                "/canonical_body/body/statements/4/then_branch/0"
                                | "/canonical_body/body/statements/5/arms/1/statements/0"
                            )) || super::owned_text::form(row).is_some_and(|form| form.abort_site(&path))
                            || (super::owned_c_string::covers(row) && path == if super::owned_c_string::is_join(row) {
                                "/canonical_body/body/on_failure"
                            } else { "/canonical_body/body/on_append_failure" });
                        if source && checked_trap {
                            let premise = source_abort(owner, caller, &call, provider, implementation, scope.1)?;
                            check["obligation"] = json!("dependency_compatibility");
                            check["source_requirement"] = premise.clone();
                            check["implementation_proof"] = premise;
                            return Ok(());
                        }
                        if checked_trap {
                            return prove_registered_trap(owner, &call, provider, implementation, target, &mut check);
                        }
                        if bootstrap_vectors && row["canonical_body"]["body"]["statements"].is_array()
                            && required.typed.get("type_parameters").is_some()
                        {
                            let site = row.pointer(&path).ok_or_else(|| validation("missing vector call site"))?;
                            check_vector_instance(site, &call, &required)?;
                        }
                        let key = hash(&(slot, &inputs, implementation, &binding.pin, &call, bootstrap_vectors))?;
                        let (evidence, result) = self.proofs.entry(key).or_insert_with(|| {
                            let mut evidence =
                                json!({"obligation": "supported_contract_properties"});
                            let result = if bootstrap_vectors {
                                prove_bootstrap_vector_provider(
                                    self.server, owner, &call, provider, implementation,
                                    &binding.pin.required_contract_hash, &mut evidence,
                                )
                            } else {
                                prove(
                                    self.server, owner, &call, provider, implementation,
                                    &binding.pin.required_contract_hash, &mut evidence,
                                )
                            };
                            (evidence, result)
                        });
                        check
                            .as_object_mut()
                            .unwrap()
                            .extend(evidence.as_object().unwrap().clone());
                        if let Err(error) = result {
                            return Err(ServerError::new(error.code, &error.message));
                        }
                        if !bootstrap_vectors {
                            check["obligation"] = json!("selected_source_effects");
                            check["source_effects"] = json!(effects::resolve(
                                self.server, provider, implementation, target,
                            )?);
                            check["obligation"] = json!("dependency_compatibility");
                        }
                        Ok(())
                    })();
                    // Reuse modular VCs only on their own inputs. Bind each
                    // concrete result after deriving all target-specific facts
                    // and approved assumptions, before adding history.
                    if result.is_ok() {
                        check["verification_context_hash"] = json!(hash(&(
                            "llmlang-dependency-verification/v3",
                            &owner.manifest.language_version,
                            &owner.manifest.language_component_registry_digest,
                            &self.providers,
                            &check,
                        ))?);
                    }
                    // Report the selected prototype even when binding or
                    // signature compatibility fails. Diagnostic fields
                    // stay outside the verified context preimage.
                    if let Some(binding) = binding {
                        check["candidate_function_signature_hash"] = provider.tables["interfaces"]
                            [&binding.pin.interface_hash]["function_signature_hash"]
                            .clone();
                    }
                    // Prior selections are diagnostics, never proof premises.
                    let old = &self.previous_providers[slot];
                    check["previous_version"] = if old["version_hash"].is_null() {
                        json!(before.get(slot))
                    } else {
                        old["version_hash"].clone()
                    };
                    check["previous_imports"] = old["imports"].clone();
                    match result {
                        Ok(()) => {
                            check["status"] = json!("VERIFIED");
                            self.checks.push(check);
                        }
                        Err(error) => {
                            check["status"] = json!("REJECTED");
                            check["code"] = json!(error.code);
                            check["message"] = json!(error.message);
                            self.failures.push(check);
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

/// Perform the actual per-site dependency checks on the reopened
/// in-transaction caller. Never put it in a published member inventory.
#[cfg(any())]
pub(super) fn staged_sites(
    server: &Server, base: &Program, owner: &Program, scope: &llmlang_spg::hosted_vector::SelectedDispatch,
) -> Result<Vec<Value>> {
    let dependencies = server.resolve_unified_dependencies(base)?;
    let mut selected = BTreeMap::new();
    let mut providers = json!({});
    for &provider in dependencies.values() {
        providers[&provider.name] = provider.publication_inputs()?;
        selected.insert(provider.name.as_str(), provider);
    }
    let mut gate = Gate {
        views: None, server, previous_providers: &Value::Null,
        providers, proofs: BTreeMap::new(), feature_contexts: BTreeSet::new(),
        checks: Vec::new(), failures: Vec::new(),
    };
    gate.check_sites(owner, None, &selected, false, &native_pins(owner)?, &BTreeMap::new(), Some(scope))?;
    if let Some(failure) = gate.failures.first() {
        return Err(validation(format!("staged caller dependency failed: {}", failure["message"])));
    }
    if gate.checks.is_empty() {
        return Err(validation("missing staged caller checks"));
    }
    Ok(gate.checks)
}

#[cfg(test)]
pub(super) fn check(server: &Server, program: &Program, previous: &str) -> Result<Option<Value>> {
    let views = publication::Views::new(server, program);
    views.during(|| check_in(server, program, previous, Some(&views)))
}

pub(super) fn check_in(
    server: &Server, program: &Program, previous: &str, views: Option<&publication::Views>,
) -> Result<Option<Value>> {
    if !program.unified {
        return Ok(None);
    }
    let base = server.state.snapshots.get(previous);
    let previous_providers = previous_providers(server, previous);
    let dependencies = server.resolve_unified_dependencies(program)?;
    let mut selected = BTreeMap::new();
    let mut providers = json!({});
    for &provider in dependencies.values() {
        providers[&provider.name] = provider.publication_inputs()?;
        selected.insert(provider.name.as_str(), provider);
    }
    let mut gate = Gate {
        views,
        server,
        previous_providers,
        providers,
        proofs: BTreeMap::new(),
        feature_contexts: BTreeSet::new(),
        checks: Vec::new(),
        failures: Vec::new(),
    };
    run_timing::measure("admission", "candidate owner", || {
        gate.check_owner(program, base, &selected, OwnerRole::Candidate)
    })?;
    for &provider in dependencies.values() {
        // A transitive provider's current imports describe this candidate,
        // not an earlier selection. Only a retained report can supply it.
        run_timing::measure("admission", "dependency owner", || {
            gate.check_owner(provider, None, &selected, OwnerRole::Dependency)
        })?;
    }
    // A stable pin can change its effective graph without changing
    // importer bytes. Also cover reactivation of a previously missing
    // version. Never expose the staged replacement to other workspaces.
    let mut affected_callers = BTreeMap::new();
    if let Some(previous) = base {
        let changed = previous.publication_inputs()? != program.publication_inputs()?;
        let incoming = if changed {
            server.check_replacement_paths(program)?
        } else {
            // Reissuing evidence without changing resolution inputs still
            // checks direct callers. Unrelated stale slots need no replay.
            let version = Server::unified_version_hash(program)?;
            let mut callers = Vec::new();
            for owner in server.state.snapshots.values().filter(|owner| owner.unified) {
                if native_pins(owner)?.get(&program.name)
                    .is_some_and(|pin| pin.as_deref().is_none_or(|pin| pin == version))
                {
                    let mut closure = dependencies.clone();
                    closure.insert(catalog_key(program)?, program);
                    callers.push(unified_resolution::AffectedCaller {
                        owner, dependencies: closure,
                    });
                }
            }
            callers
        };
        let replay = if !incoming.is_empty() && !previous.same_publication(program) {
            Some(server.replacement_catalog(program)?)
        } else {
            None
        };
        // A caller can reach the changed package through several branches.
        // Finish the reverse walk before selecting edges so an early visit
        // to a diamond join cannot omit the second affected provider.
        let mut affected = BTreeSet::from([program.name.as_str()]);
        if changed {
            affected.extend(incoming.iter().map(|path| path.owner.name.as_str()));
        }
        for path in &incoming {
            let owner = path.owner;
            let mut selected = BTreeMap::new();
            let mut providers = json!({});
            let mut prior = json!({});
            for &provider in path.dependencies.values() {
                let name = provider.name.as_str();
                providers[name] = provider.publication_inputs()?;
                if affected.contains(name) {
                    selected.insert(name, provider);
                    // A reactivated pin can differ from the installed version.
                    // Intermediate providers keep their own previous inputs.
                    prior[name] = if name == program.name {
                        previous.publication_inputs()?
                    } else {
                        providers[name].clone()
                    };
                }
            }
            if changed {
                affected_callers.insert(owner.name.as_str(), json!({
                    "caller": owner.publication_inputs()?, "providers": providers,
                }));
            }
            let mut checks = Gate {
                views: None, server: replay.as_ref().unwrap_or(server),
                previous_providers: &prior, providers, proofs: BTreeMap::new(),
                feature_contexts: BTreeSet::new(), checks: Vec::new(), failures: Vec::new(),
            };
            checks.check_owner(owner, Some(owner), &selected, OwnerRole::Incoming)?;
            gate.checks.extend(checks.checks);
            gate.failures.extend(checks.failures);
            gate.feature_contexts.extend(checks.feature_contexts);
        }
    }
    let mut report = json!({
        "ok": gate.failures.is_empty(), "providers": gate.providers,
        "checks": gate.checks, "failures": gate.failures,
    });
    if !affected_callers.is_empty() {
        report["affected_callers"] = json!(affected_callers);
    }
    if gate.failures.is_empty() {
        let contexts = run_timing::measure("admission", "lifecycle", || {
            lifecycle::check_in(server, program, &dependencies, None, views)
        })?;
        if !contexts.is_empty() {
            report["lifecycle_contexts"] = json!(contexts);
        }
    }
    if !gate.feature_contexts.is_empty() {
        report["feature_contexts"] = json!(gate.feature_contexts);
    }
    if let Some(first) = gate.failures.first() {
        report["message"] = json!(format!(
            "dependency {} at {}: {}",
            first["package_slot"].as_str().unwrap_or_default(),
            first["call_site"].as_str().unwrap_or_default(),
            first["message"].as_str().unwrap_or_default()
        ));
    }
    Ok(Some(report))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::private_state_directory;

    fn create(server: &mut Server, name: &str) -> Value {
        server.call("create_package", json!({
            "name": name, "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
            "unified": true,
        })).unwrap()
    }

    fn edit(server: &mut Server, workspace: &Value, operations: Value) -> Value {
        server.call("apply_change_set", json!({
            "workspace_id": workspace["workspace_id"], "expected_revision": workspace["revision"],
            "idempotency_key": format!("stage-{}", workspace["revision"]),
            "operations": operations,
        })).unwrap()
    }

    fn scope(workspace: &Value) -> Value {
        json!({"workspace_id":workspace["workspace_id"], "expected_revision":workspace["revision"]})
    }

    #[test]
    fn portable_binding_does_not_expand_platform_entry_scope() {
        let directory = private_state_directory();
        let mut server = Server::open(directory.path()).unwrap();
        let workspace = create(&mut server, "mixed");
        let staged = edit(&mut server, &workspace, json!([
            {"op":"put_contract","id":"plain","rules":[]},
            {"op":"put_function","id":"value","signature":"() -> I32",
             "canonical_body":"{ return 7i32; }","provided_contract":{"local":"plain"}},
            {"op":"put_interface","id":"api","name":"mixed.value","signature":"() -> I32",
             "public_contract":{"local":"plain"}},
            {"op":"bind","interface":{"local":"api"},"implementation":{"local":"value"},
             "expected_implementation":null},
            {"op":"put_function","id":"entry","signature":"() -> ExitStatus","arch":"x86_64","os":"linux",
             "canonical_body":"{ return 1i32; }","provided_contract":{"local":"plain"}},
            {"op":"set_entry_point","implementation":{"local":"entry"},"expected_implementation":null}
        ]));
        let program = &server.state.workspaces[staged["workspace_id"].as_str().unwrap()].program;
        let value = staged["identities"]["value"].as_str().unwrap();
        let entry = staged["identities"]["entry"].as_str().unwrap();
        let targets = caller_targets(program).unwrap();
        let reported = publication::build_closures(&server, program);
        let owner = "mixed[candidate]";
        assert_eq!(reported["targets"]["portable"]["implementations"][owner], json!([value]));
        let mut both = [entry, value];
        both.sort();
        assert_eq!(reported["targets"]["x86_64-linux"]["implementations"][owner], json!(both));
        for &target in llmlang_spg::BUILD_TARGETS {
            let selected = target == native::LINUX_X86_64;
            assert!(lifecycle::selected_target(program, target));
            assert!(targets[value].contains(&target));
            assert_eq!(targets[entry].contains(&target), selected);
            let members = publication::lifecycle_members(&server, program, target, None).unwrap();
            assert!(members.reaches(value));
            assert_eq!(members.reaches(entry), selected);
            // An explicit executable request must still check the entry.
            assert_eq!(publication::target_members(&server, program, target, false).is_ok(), selected);
        }
        let mut bad = program.clone();
        bad.selection.entry_point = Some("0".repeat(64));
        assert!(publication::lifecycle_members(&server, &bad, native::LINUX_X86_64, None).is_err());

        // The OS-only binding must not overwrite the portable view.
        // The architecture-only entry participates on matching targets only.
        let ids = &staged["identities"];
        let partial = edit(&mut server, &staged, json!([
            {"op":"bind","interface":ids["api"],"implementation":value,"os":"linux",
             "expected_implementation":null},
            {"op":"put_function","id":"entry","signature":"() -> ExitStatus","arch":"x86_64",
             "canonical_body":"{ return 1i32; }","provided_contract":ids["plain"]},
            {"op":"set_entry_point","implementation":{"local":"entry"},"expected_implementation":entry}
        ]));
        let program = &server.state.workspaces[staged["workspace_id"].as_str().unwrap()].program;
        let views = publication::build_closures(&server, program);
        let targets = &views["targets"];
        assert_eq!(targets["portable"]["capability_graph"]["inventory"]["target"], json!(["", ""]));
        assert!(targets.get("x86_64-").is_none());
        for &(arch, os) in llmlang_spg::BUILD_TARGETS {
            let view = targets.get(format!("{arch}-{os}"));
            assert_eq!(view.is_some(), arch == "x86_64" || os == "linux");
            if let Some(view) = view {
                let reached = view["implementations"][owner].as_array().unwrap();
                assert!(reached.contains(&ids["value"]));
                assert_eq!(reached.contains(&partial["identities"]["entry"]), arch == "x86_64");
            }
        }
    }

    /// Imports deliberately carry no trusted verdict. The dependency gate
    /// must prove the selected body, even if its provider asserts a stronger
    /// contract than the one the caller needs.
    fn replace_provider(server: &mut Server, public: &str, body: i32, os: &str) -> String {
        install_provider(
            server,
            "provider.value",
            "() -> I32",
            json!([{"kind":"ensures","predicate":public}]),
            body,
            os,
        )
    }

    fn install_provider(
        server: &mut Server,
        name: &str,
        signature: &str,
        public: Value,
        body: i32,
        os: &str,
    ) -> String {
        install_body(
            server,
            name,
            signature,
            public,
            &format!("{{ return {body}i32; }}"),
            os,
        )
    }

    fn install_body(
        server: &mut Server,
        name: &str,
        signature: &str,
        public: Value,
        body: &str,
        os: &str,
    ) -> String {
        let directory = private_state_directory();
        let mut author = Server::open(directory.path()).unwrap();
        let workspace = create(&mut author, "provider");
        edit(
            &mut author,
            &workspace,
            json!([
                {"op":"put_contract","id":"public","rules":public},
                {"op":"put_contract","id":"provided","rules":[{"kind":"ensures","predicate":"result == 7"}]},
                {"op":"put_function","id":"value","signature":signature,
                 "canonical_body":body,"provided_contract":{"local":"provided"}},
                {"op":"put_interface","id":"api","name":name,"signature":signature,
                 "public_contract":{"local":"public"}},
                {"op":"bind","interface":{"local":"api"},"implementation":{"local":"value"},
                 "os":os,"expected_implementation":null},
            ]),
        );
        let provider = author.state.workspaces[workspace["workspace_id"].as_str().unwrap()]
            .program
            .clone();
        let key = catalog_key(&provider).unwrap();
        let version = Server::unified_version_hash(&provider).unwrap().to_owned();
        let previous = server
            .active_unified("provider")
            .unwrap()
            .map(|(_, active)| active.publication_inputs().unwrap());
        server
            .import_snapshot_expected(provider, key, previous.as_ref())
            .unwrap();
        version
    }

    fn stage_consumer(server: &mut Server, version: &str) -> Value {
        stage_call(
            server,
            version,
            "() -> I32",
            "{ return provider::value(); }",
            json!([{"kind":"ensures","predicate":"result >= 1"}]),
        )
    }

    fn stage_call(
        server: &mut Server,
        version: &str,
        signature: &str,
        body: &str,
        required: Value,
    ) -> Value {
        let workspace = create(server, "consumer");
        let retained = edit(
            server,
            &workspace,
            json!([
                {"op":"put_import","library":"provider","type":"native_package","version":version},
                {"op":"put_contract","id":"required","rules":required},
                {"op":"put_interface","id":"required_api","name":"provider.value","signature":signature,
                 "public_contract":{"local":"required"}},
            ]),
        );
        edit(
            server,
            &retained,
            json!([
                {"op":"put_contract","id":"plain","rules":[]},
                {"op":"put_function","id":"caller","signature":"() -> I32 effects(suspends)",
                 "canonical_body":body,"provided_contract":{"local":"plain"}},
                {"op":"put_interface","id":"api","name":"consumer.caller",
                 "signature":"() -> I32 effects(suspends)","public_contract":{"local":"plain"}},
                {"op":"bind","interface":{"local":"api"},"implementation":{"local":"caller"},
                 "expected_implementation":null},
            ]),
        )
    }

    #[test]
    fn rechecking_provider_runs_preserves_its_inputs_and_validates_incoming_calls() {
        let directory = private_state_directory();
        let mut server = Server::open(directory.path()).unwrap();
        let original = replace_provider(&mut server, "result >= 1", 7, "");
        let staged = stage_consumer(&mut server, &original);
        server.call("commit_workspace", scope(&staged)).unwrap();

        // Rechecking an imported provider records fresh proof rows without
        // changing any of the caller's resolution inputs.
        let provider = unified_key("provider");
        assert!(server.state.snapshots[&provider].tables["verification_runs"].is_empty());
        let reopened = server
            .call("open_workspace", json!({"package_name":"provider"}))
            .unwrap();
        let preview = server.call("verify_workspace", scope(&reopened)).unwrap();
        assert_eq!(preview["report"]["ok"], true, "{preview}");
        let checks = &preview["dependency_upgrade"]["checks"];
        assert_eq!(checks[0]["caller_package"], "consumer");
        assert_eq!(checks[0]["previous_version"], original);
        assert_eq!(checks[0]["candidate_version"], original);
        assert_eq!(checks[0]["previous_imports"], json!({}));
        assert_eq!(checks[0]["candidate_imports"], json!({}));
        assert!(server.state.snapshots[&provider].tables["verification_runs"].is_empty());
        let committed = server.call("commit_workspace", scope(&reopened)).unwrap();
        assert_eq!(committed["version_hash"], original);
        assert_eq!(&committed["dependency_upgrade"]["checks"], checks);
        assert!(!server.state.snapshots[&provider].tables["verification_runs"].is_empty());
    }

    #[test]
    fn reactivating_a_retired_pin_reports_the_replaced_version() {
        let directory = private_state_directory();
        let mut server = Server::open(directory.path()).unwrap();
        let original = replace_provider(&mut server, "result >= 1", 7, "");
        let saved = server.state.snapshots[&unified_key("provider")].clone();
        let staged = stage_consumer(&mut server, &original);
        server.call("commit_workspace", scope(&staged)).unwrap();
        let changed = replace_provider(&mut server, "result >= 5", 7, "");
        let gate = check(&server, &saved, &unified_key("provider"))
            .unwrap()
            .unwrap();
        assert_eq!(gate["ok"], true, "{gate}");
        let row = &gate["checks"][0];
        assert_eq!(row["caller_package"], "consumer");
        assert_eq!(row["previous_version"], changed);
        assert_eq!(row["candidate_version"], original);
    }

    #[test]
    fn retired_provider_reports_the_verified_selection_without_substituting_the_live_one() {
        let directory = private_state_directory();
        let mut server = Server::open(directory.path()).unwrap();
        let original = replace_provider(&mut server, "result >= 1", 7, "");
        let staged = stage_consumer(&mut server, &original);
        let verified = server.call("verify_workspace", scope(&staged)).unwrap();
        assert_eq!(verified["report"]["ok"], true);
        let changed = replace_provider(&mut server, "result >= 5", 7, "");
        let rejected = server.call("verify_workspace", scope(&staged)).unwrap_err();
        let commit = server.call("commit_workspace", scope(&staged)).unwrap_err();
        assert_eq!(rejected.code, "MissingDependency");
        assert_eq!(rejected.code, commit.code);
        assert_eq!(rejected.verification, commit.verification);
        let detail = rejected.verification.unwrap();
        let failures = detail["dependency_upgrade"]["failures"].as_array().unwrap();
        let checks = verified["dependency_upgrade"]["checks"].as_array().unwrap();
        assert_eq!(failures.len(), llmlang_spg::BUILD_TARGETS.len());
        assert_eq!(failures.len(), checks.len());
        for (row, old) in failures.iter().zip(checks) {
            assert_eq!(row["obligation"], "resolve_dependency");
            assert_eq!(row["dependency_path"], "consumer -> provider");
            assert_eq!(row["status"], "REJECTED");
            assert_eq!(row["previous_imports"], json!({}));
            assert_eq!(row["previous_version"], original);
            assert_eq!(row["candidate_version"], original);
            assert_eq!(row["active_imports"], json!({}));
            assert_eq!(row["active_version"], changed);
            assert!(row["candidate_imports"].is_null());
            assert!(row["candidate_contract_hash"].is_null());
            for key in [
                "package_slot",
                "caller_package",
                "caller_impl_hash",
                "call_site",
                "target",
                "qualified_interface",
                "required_interface_hash",
                "required_contract_hash",
                "function_signature_hash",
            ] {
                assert_eq!(row[key], old[key], "{key}");
            }
        }
        assert!(server.active_unified("consumer").unwrap().is_none());
        let repaired = edit(
            &mut server,
            &staged,
            json!([
                {"op":"put_import","library":"provider","type":"native_package","version":changed}
            ]),
        );
        assert!(server.call("commit_workspace", scope(&repaired)).is_ok());
    }

    fn scalar_caller(server: &mut Server, version: &str, postcondition: &str) -> Value {
        let workspace = create(server, "consumer");
        let retained = edit(
            server,
            &workspace,
            json!([
                {"op":"put_import","library":"provider","type":"native_package","version":version},
                {"op":"put_contract","id":"required","rules":[{"kind":"ensures","predicate":"result >= 1"}]},
                {"op":"put_interface","id":"required_api","name":"provider.value","signature":"() -> I32",
                 "public_contract":{"local":"required"}},
            ]),
        );
        edit(
            server,
            &retained,
            json!([
                {"op":"put_contract","id":"goal","rules":[{"kind":"ensures","predicate":postcondition}]},
                {"op":"put_function","id":"caller","signature":"() -> I32",
                 "canonical_body":"{ return provider::value(); }","provided_contract":{"local":"goal"}},
                {"op":"put_interface","id":"api","name":"consumer.caller","signature":"() -> I32",
                 "public_contract":{"local":"goal"}},
                {"op":"bind","interface":{"local":"api"},"implementation":{"local":"caller"},
                 "expected_implementation":null},
            ]),
        )
    }

    #[test]
    fn only_features_canonical_rules() {
        let directory = private_state_directory();
        let mut server = Server::open(directory.path()).unwrap();
        let workspace = create(&mut server, "limits");
        for (i,rules) in [
            json!([{"kind":"only_features"}]),
            json!([{"kind":"only_features","allowed_features":["lang.type.I64"]}]),
            json!([{"kind":"only_features","allowed_features":["hw.mmio","hw.mmio"]}]),
            json!([{"kind":"only_features","allowed_features":[],"predicate":true}]),
            json!([{"kind":"only_features","allowed_features":[]},{"kind":"only_features","allowed_features":["hw.mmio"]}]),
        ].into_iter().enumerate() {
            assert!(server.call("apply_change_set",json!({
                "workspace_id":workspace["workspace_id"],"expected_revision":0,
                "idempotency_key":format!("invalid-{i}"),"operations":[{"op":"put_contract","id":"bad","rules":rules}]
            })).is_err());
        }
        let staged = edit(
            &mut server,
            &workspace,
            json!([
                {"op":"put_contract","id":"one","rules":[{"kind":"only_features","allowed_features":["lang.type.i64","hw.mmio"]}]},
                {"op":"put_contract","id":"two","rules":[{"kind":"only_features","allowed_features":["hw.mmio","lang.type.i64"]}]},
                {"op":"put_contract","id":"none","rules":[{"kind":"only_features","allowed_features":[]}]},
                {"op":"put_contract","id":"plain","rules":[]}
            ]),
        );
        let ids = &staged["identities"];
        assert_eq!(ids["one"], ids["two"]);
        assert_ne!(ids["one"], ids["none"]);
        assert_ne!(ids["none"], ids["plain"]);
    }

    #[test]
    fn only_features_selected_transitive_repin_and_recovery() {
        let directory = private_state_directory();
        let mut server = Server::open_with_store(directory.path(), StateStore::File).unwrap();
        let plain = replace_provider(&mut server, "result >= 1", 7, "");
        let workspace = create(&mut server, "consumer");
        let retained = edit(
            &mut server,
            &workspace,
            json!([
                {"op":"put_import","library":"provider","type":"native_package","version":plain},
                {"op":"put_contract","id":"required","rules":[{"kind":"ensures","predicate":"result >= 1"},{"kind":"only_features","allowed_features":["lang.type.i64"]}]},
                {"op":"put_interface","id":"required_api","name":"provider.value","signature":"() -> I32","public_contract":{"local":"required"}}
            ]),
        );
        let staged = edit(
            &mut server,
            &retained,
            json!([
                {"op":"put_contract","id":"goal","rules":[{"kind":"ensures","predicate":"result >= 1"}]},
                {"op":"put_contract","id":"bound","rules":[{"kind":"ensures","predicate":"result >= 1"},{"kind":"only_features","allowed_features":[]}]},
                {"op":"put_function","id":"caller","signature":"() -> I32","canonical_body":"{ return provider::value(); }","provided_contract":{"local":"goal"}},
                {"op":"put_interface","id":"api","name":"consumer.caller","signature":"() -> I32","public_contract":{"local":"bound"}},
                {"op":"bind","interface":{"local":"api"},"implementation":{"local":"caller"},"expected_implementation":null,"arch":"x86_64","os":"linux"}
            ]),
        );
        let initial = server.call("verify_workspace", scope(&staged)).unwrap();
        assert_eq!(initial["report"]["ok"], true, "{initial}");
        server.call("commit_workspace", scope(&staged)).unwrap();
        drop(server);
        let mut server = Server::open_with_store(directory.path(), StateStore::File).unwrap();
        let repin = |server: &mut Server, version: &str| {
            let opened = server
                .call("open_workspace", json!({"package_name":"consumer"}))
                .unwrap();
            edit(
                server,
                &opened,
                json!([{"op":"put_import","library":"provider","type":"native_package","version":version}]),
            )
        };
        let wide = install_body(
            &mut server,
            "provider.value",
            "() -> I32",
            json!([{"kind":"ensures","predicate":"result >= 1"}]),
            "{ let n = 7i64; if n == 7i64 { return 7i32; } else { return 0i32; } }",
            "",
        );
        let changed = repin(&mut server, &wide);
        let rejected = server
            .call("verify_workspace", scope(&changed))
            .unwrap_err();
        assert!(
            rejected.message.contains("lang.type.i64")
                && rejected.message.contains("consumer@")
                && rejected.message.contains("provider@"),
            "{rejected}"
        );
        assert!(server.call("commit_workspace", scope(&changed)).is_err());
        assert_eq!(replace_provider(&mut server, "result >= 1", 7, ""), plain);
        let back = repin(&mut server, &plain);
        let restored = server.call("verify_workspace", scope(&back)).unwrap();
        assert_eq!(restored["report"]["ok"], true, "{restored}");
        assert_eq!(
            restored["dependency_upgrade"]["checks"][0]["verification_context_hash"],
            initial["dependency_upgrade"]["checks"][0]["verification_context_hash"]
        );
        server.call("commit_workspace", scope(&back)).unwrap();
    }

    #[test]
    fn function_features_publication_lookup_import_and_recovery() -> Result<()> {
        let directory = private_state_directory();
        let mut server = Server::open_with_store(directory.path(), StateStore::File)?;
        let workspace = create(&mut server, "sample");
        let staged = edit(
            &mut server,
            &workspace,
            json!([
                {"op":"put_contract","id":"plain","rules":[]},
                {"op":"put_function","id":"value","signature":"() -> I64","canonical_body":"{ return 7i64; }","provided_contract":{"local":"plain"}},
                {"op":"put_interface","id":"api","name":"sample.value","signature":"() -> I64","public_contract":{"local":"plain"}},
                {"op":"bind","interface":{"local":"api"},"implementation":{"local":"value"},"expected_implementation":null,"arch":"x86_64","os":"linux"}
            ]),
        );
        let row = &staged["function_features"][0];
        let key = format!(
            "{}:{}",
            row["impl_hash"].as_str().unwrap(),
            row["analysis_context_digest"].as_str().unwrap()
        );
        let lookup = json!({"package_name":"sample","table":"function_features","key":key});
        let committed = server.call("commit_workspace", scope(&staged))?;
        let path = PathBuf::from(committed["package_path"].as_str().unwrap());
        let file = path.join(llmlang_spg::capabilities::INDEX_FILE);
        let original = fs::read(&file)?;
        let read = server.call("inspect_spg", lookup.clone())?;
        assert_eq!(&read["tables"]["function_features"][&key], row);
        let mut bad = lookup.clone();
        bad["key"] = json!(format!("{}:{}", "a".repeat(64), "b".repeat(64)));
        assert!(server.call("inspect_spg", bad).is_err());
        let other = private_state_directory();
        let mut importer = Server::open(other.path())?;
        let mut forged = llmlang_spg::decode_object(&original).map_err(validation)?;
        forged["rows"][&key]["direct_features"] = json!([]);
        fs::write(
            &file,
            llmlang_spg::encode_object(&forged).map_err(validation)?,
        )?;
        for (method, args) in [
            ("inspect_spg", lookup.clone()),
            (
                "build_package",
                json!({"package_name":"sample","target":"linux-x86_64"}),
            ),
        ] {
            assert!(server
                .call(method, args)
                .unwrap_err()
                .message
                .contains("function feature index"));
        }
        drop(server);
        assert!(Server::open_with_store(directory.path(), StateStore::File).is_err());
        assert!(importer
            .call("import_package", json!({"path":path}))
            .unwrap_err()
            .message
            .contains("function feature index"));
        fs::write(&file, &original)?;
        let mut server = Server::open_with_store(directory.path(), StateStore::File)?;
        assert_eq!(server.call("inspect_spg", lookup.clone())?, read);
        // Packages predating the derived index keep the same identity.
        let legacy = private_state_directory();
        fs::rename(&file,legacy.path().join("saved"))?;
        let imported = importer.call("import_package", json!({"path":path}))?;
        fs::rename(legacy.path().join("saved"),&file)?;
        assert_eq!(imported["version_hash"], committed["version_hash"]);
        assert_eq!(importer.call("inspect_spg", lookup.clone())?, read);
        assert_eq!(
            fs::read(
                importer
                    .package_path(importer.active_unified("sample")?.unwrap().1)?
                    .join(llmlang_spg::capabilities::INDEX_FILE)
            )?,
            original
        );
        Ok(())
    }

    #[test]
    fn eligibility_pins_context_and_feature_filter() -> Result<()> {
        let directory = private_state_directory();
        let mut server = Server::open(directory.path())?;
        let plain = replace_provider(&mut server, "result >= 1", 7, "");
        let staged = scalar_caller(&mut server, &plain, "result >= 1");
        let method = "find_functions_by_parameter_types";
        let mut query = json!({"scope":scope(&staged),"parameters":[],"target":"linux-x86_64","runtime_profile":"auto","only_features":[],"limit":1});
        let first = server.call(method, query.clone())?;
        assert_eq!(
            first["matches"][0]["interface_name"], "consumer.caller",
            "{first}"
        );
        assert_eq!(server.call(method, query.clone())?, first);
        query["cursor"] = first["next_cursor"].clone();
        let second = server.call(method, query.clone())?;
        assert_eq!(
            second["matches"][0]["interface_name"], "provider.value",
            "{second}"
        );
        let mut changed = query.clone();
        changed["only_features"] = json!(["lang.type.i64"]);
        assert!(server.call(method, changed).is_err());
        query.as_object_mut().unwrap().remove("cursor");
        for (field, value) in [
            ("runtime_profile", json!("independent")),
            ("only_features", json!(["lang.type.I64"])),
            ("only_features", json!(["lang.type.i64", "lang.type.i64"])),
            ("target", json!("macos-aarch64")),
            (
                "scope",
                json!({"workspace_id":staged["workspace_id"],"expected_revision":0}),
            ),
        ] {
            let mut bad = query.clone();
            bad[field] = value;
            assert!(server.call(method, bad.clone()).is_err(), "{bad}");
        }
        server.call("verify_workspace", scope(&staged))?;
        server.call("commit_workspace", scope(&staged))?;
        let wide = install_body(
            &mut server,
            "provider.value",
            "() -> I32",
            json!([{"kind":"ensures","predicate":"result >= 1"}]),
            "{ let n = 7i64; if n == 7i64 { return 7i32; } else { return 0i32; } }",
            "",
        );
        let opened = server.call("open_workspace", json!({"package_name":"consumer"}))?;
        let next = edit(
            &mut server,
            &opened,
            json!([{"op":"put_import","library":"provider","type":"native_package","version":wide}]),
        );
        query["scope"] = scope(&next);
        assert_eq!(server.call(method, query.clone())?["matches"], json!([]));
        query["only_features"] = json!(["lang.type.i64"]);
        query["limit"] = json!(10);
        let new = server.call(method, query.clone())?;
        assert_eq!(new["matches"].as_array().unwrap().len(), 2, "{new}");
        for (i, old) in [first, second].iter().enumerate() {
            let current = &new["matches"][i]["eligibility"];
            assert_eq!(current["required_features"], json!(["lang.type.i64"]));
            for field in ["capability_graph_digest", "verification_context_hash"] {
                assert_ne!(current[field], old["matches"][0]["eligibility"][field]);
            }
        }
        Ok(())
    }
    #[test]
    fn only_features_hosted_main() -> Result<()> {
        for (allowed, missing) in [
            (vec!["lang.static.package","lang.type.u64"], Some("lang.type.i64")),
            (vec!["lang.type.i64","lang.type.u64"], Some("lang.static.package")),
            (vec!["lang.static.package","lang.type.i64"], Some("lang.type.u64")),
            (vec!["lang.static.package","lang.type.i64","lang.type.u64"], None),
        ] {
            let directory = private_state_directory();
            let mut server = Server::open(directory.path())?;
            let workspace = create(&mut server, "hosted");
            use crate::changes::initializer_fixture as init;
            let mut ops = init::declarations();
            ops.push(json!({"op":"put_structure","id":"state","name":"hosted.State","parents":[],"copy_policy":"copyable","fields":[{"name":"n","type":"U64"}]}));
            let fields = edit(&mut server,&workspace,json!(ops));
            let pin = fields["identities"]["state"].as_str().unwrap();
            let empty = fields["identities"]["empty"].as_str().unwrap();
            let made = edit(&mut server,&fields,json!([init::constructor(pin,"n: 12u64",empty)]));
            let staged = edit(
                &mut server,
                &made,
                json!([
                init::slot(pin,made["identities"]["init"].as_str().unwrap(),empty),
                {"op":"put_contract","id":"limited","rules":[{"kind":"only_features","allowed_features":allowed}]},
                {"op":"put_function","id":"main","arch":"x86_64","os":"linux","signature":"() -> ExitStatus","canonical_body":"{ let n = 7i64; if n == 7i64 { return 7i32; } else { return 0i32; } }","provided_contract":{"local":"limited"}},
                {"op":"put_interface","id":"api","name":"hosted.main","signature":"() -> ExitStatus","public_contract":{"local":"limited"}},
                {"op":"bind","interface":{"local":"api"},"implementation":{"local":"main"},"expected_implementation":null,"arch":"x86_64","os":"linux"},
                {"op":"set_entry_point","implementation":{"local":"main"},"expected_implementation":null}
                ]),
            );
            let result = server.call("verify_workspace", scope(&staged));
            if let Some(missing)=missing {
                let e = result.unwrap_err();
                assert!(e.message.contains(missing),"{e:?}");
                assert!(server.call("commit_workspace", scope(&staged)).is_err());
                continue;
            }
            let error = result.unwrap_err();
            assert_eq!(error.code, "UnsupportedProfile");
            let reason = if cfg!(all(target_arch = "x86_64", target_os = "linux", target_env = "gnu")) {
                "lacks checked helper effects"
            } else {
                "no admitted runtime"
            };
            assert!(error.message.contains(reason), "{error:?}");
            assert!(server.call("commit_workspace", scope(&staged)).is_err());
        }
        Ok(())
    }

    #[test]
    fn only_features_machine_availability_and_receipt() {
        let gnu = cfg!(all(target_arch = "x86_64", target_os = "linux", target_env = "gnu"));
        let darwin = cfg!(all(target_arch = "aarch64", target_os = "macos"));
        for ((arch, os), target, permitted) in [
            (native::LINUX_X86_64, "linux-x86_64", gnu),
            (native::MACOS_AARCH64, "macos-aarch64", darwin),
        ] {
            let directory = private_state_directory();
            let mut server = Server::open(directory.path()).unwrap();
            let workspace = create(&mut server, "sample");
            let staged = edit(
                &mut server,
                &workspace,
                json!([
                    {"op":"put_contract","id":"limited","rules":[{"kind":"only_features","allowed_features":["lang.type.i64","hw.port_io"]},{"kind":"ensures","predicate":"result == 7"}]},
                    {"op":"put_function","id":"value","signature":"() -> I32","canonical_body":"{ let n = 7i64; if n == 7i64 { return 7i32; } else { return 0i32; } }","provided_contract":{"local":"limited"}},
                    {"op":"put_interface","id":"api","name":"sample.value","signature":"() -> I32","public_contract":{"local":"limited"}},
                    {"op":"bind","interface":{"local":"api"},"implementation":{"local":"value"},"expected_implementation":null,"arch":arch,"os":os}
                ]),
            );
            assert_eq!(
                staged["function_features"][0]["direct_features"],
                json!(["lang.type.i64"]),
                "{staged}"
            );
            let verified = server.call("verify_workspace", scope(&staged));
            if !permitted {
                assert!(verified
                    .unwrap_err()
                    .message
                    .contains("no admitted runtime"));
                assert!(server.call("commit_workspace", scope(&staged)).is_err());
                continue;
            }
            let verified = verified.unwrap();
            assert_eq!(verified["report"]["ok"], true, "{verified}");
            let contexts = &verified["dependency_upgrade"]["feature_contexts"];
            assert_eq!(contexts.as_array().unwrap().len(), 1);
            let waiting = server.workspace(staged["workspace_id"].as_str().unwrap()).unwrap();
            let mut changed = verified.clone();
            changed["dependency_upgrade"]["feature_contexts"][0] = json!("ab".repeat(32));
            let error = waiting.check_verified_selection(&changed).unwrap_err();
            assert_eq!(error.code, "VerificationFailed");
            assert!(error.message.contains("feature inputs changed"));
            server.call("commit_workspace", scope(&staged)).unwrap();
            let mut args = json!({"package_name":"sample","target":target});
            let build = server.call("build_package", args.clone()).unwrap();
            assert_eq!(&build["build_inputs"]["feature_contexts"], contexts);
            args["expected_build_inputs"] = build["build_inputs"].clone();
            server.call("build_package", args.clone()).unwrap();
            args["expected_build_inputs"]["feature_contexts"][0] = json!("ab".repeat(32));
            assert!(server
                .call("build_package", args)
                .unwrap_err()
                .message
                .contains("recorded build inputs"));
        }
    }

    #[test]
    fn exact_source_features_follow_provider_and_recovery() {
        let directory = private_state_directory();
        let mut server = Server::open(directory.path()).unwrap();
        let plain = replace_provider(&mut server, "result >= 1", 7, "");
        let first = scalar_caller(&mut server, &plain, "result >= 1");
        let baseline = server.call("verify_workspace", scope(&first)).unwrap();
        let initial = server.call("commit_workspace", scope(&first)).unwrap();
        let check = &baseline["dependency_upgrade"]["checks"][0];
        assert_eq!(check["source_effects"]["features"], json!([]));
        let repin = |server: &mut Server, version: &str| {
            let opened = server
                .call("open_workspace", json!({"package_name":"consumer"}))
                .unwrap();
            edit(
                server,
                &opened,
                json!([
                    {"op":"put_import","library":"provider","type":"native_package","version":version}
                ]),
            )
        };
        let wide = install_body(
            &mut server,
            "provider.value",
            "() -> I32",
            json!([{"kind":"ensures","predicate":"result >= 1"}]),
            "{ let n = 7i64; if n == 7i64 { return 7i32; } else { return 0i32; } }",
            "",
        );
        assert_ne!(wide, plain);
        let next = repin(&mut server, &wide);
        let after = server.call("verify_workspace", scope(&next)).unwrap();
        assert_eq!(after["report"]["ok"], true, "{after}");
        let changed = &after["dependency_upgrade"]["checks"][0];
        assert_eq!(
            changed["source_effects"]["features"],
            json!(["lang.type.i64"])
        );
        assert_eq!(
            changed["source_effects"]["feature_paths"]["lang.type.i64"],
            json!([format!(
                "provider@{}",
                changed["impl_hash"].as_str().unwrap()
            )])
        );
        assert_eq!(
            changed["source_effects"]["publication_inputs"]["provider"]["version_hash"],
            wide
        );
        assert_ne!(
            check["verification_context_hash"],
            changed["verification_context_hash"]
        );
        assert_eq!(check["caller_impl_hash"], changed["caller_impl_hash"]);
        assert_eq!(
            check["candidate_contract_hash"],
            changed["candidate_contract_hash"]
        );
        let published = server.call("commit_workspace", scope(&next)).unwrap();
        assert_eq!(initial["version_hash"], published["version_hash"]);
        let invalid = replace_provider(&mut server, "result >= 1", 6, "");
        let failed = repin(&mut server, &invalid);
        assert!(server.call("commit_workspace", scope(&failed)).is_err());
        let restored = replace_provider(&mut server, "result >= 1", 7, "");
        assert_eq!(restored, plain);
        let back = repin(&mut server, &restored);
        let recovered = server.call("verify_workspace", scope(&back)).unwrap();
        let receipt = &recovered["dependency_upgrade"]["checks"][0];
        assert_eq!(
            check["verification_context_hash"],
            receipt["verification_context_hash"]
        );
        assert_eq!(receipt["source_effects"]["features"], json!([]));
        server.call("commit_workspace", scope(&back)).unwrap();
    }

    #[test]
    fn compatible_body_replacement_reuses_only_the_contract_based_caller_proof() {
        let directory = private_state_directory();
        let mut server = Server::open(directory.path()).unwrap();
        let original = replace_provider(&mut server, "result >= 1", 7, "");
        let staged = scalar_caller(&mut server, &original, "result >= 1");
        let before = server.call("verify_workspace", scope(&staged)).unwrap();
        assert_eq!(before["report"]["ok"], true, "{before}");
        let previous = server.call("commit_workspace", scope(&staged)).unwrap();
        let key = unified_key("consumer");
        let obligations = server.state.snapshots[&key].tables["verification_obligations"].clone();
        assert!(obligations
            .values()
            .any(|row| row["kind"] == "body_conformance"));

        let replacement = install_body(
            &mut server,
            "provider.value",
            "() -> I32",
            json!([{"kind":"ensures","predicate":"result >= 1"}]),
            "{ let n = 7i32; return n; }",
            "",
        );
        assert_ne!(replacement, original);
        let reopened = server
            .call("open_workspace", json!({"package_name":"consumer"}))
            .unwrap();
        let repinned = edit(
            &mut server,
            &reopened,
            json!([
                {"op":"put_import","library":"provider","type":"native_package","version":replacement}
            ]),
        );
        let after = server.call("verify_workspace", scope(&repinned)).unwrap();
        assert_eq!(after["report"]["ok"], true, "{after}");
        let prior = &before["dependency_upgrade"]["checks"][0];
        let selected = &after["dependency_upgrade"]["checks"][0];
        assert_eq!(
            prior["candidate_contract_hash"],
            selected["candidate_contract_hash"]
        );
        assert_eq!(prior["caller_impl_hash"], selected["caller_impl_hash"]);
        assert_ne!(prior["impl_hash"], selected["impl_hash"]);
        assert_ne!(
            prior["verification_context_hash"],
            selected["verification_context_hash"]
        );
        assert_ne!(
            prior["implementation_proof"]["query_hash"],
            selected["implementation_proof"]["query_hash"]
        );

        let old_check = &before["report"]["report"]["checks"][0];
        let check = &after["report"]["report"]["checks"][0];
        assert!(old_check["modular_query_hash"].is_string());
        assert_eq!(old_check["modular_query_hash"], check["modular_query_hash"]);
        assert!(check["reused_procedures"]
            .as_array()
            .unwrap()
            .contains(&check["body_procedure"]));
        let published = server.call("commit_workspace", scope(&repinned)).unwrap();
        assert_eq!(previous["version_hash"], published["version_hash"]);
        assert_eq!(
            obligations,
            server.state.snapshots[&key].tables["verification_obligations"]
        );

        // The same public declaration cannot rescue a new body that breaks
        // its own provided contract. The prior caller result stays scoped.
        let invalid = replace_provider(&mut server, "result >= 1", 6, "");
        let reopened = server
            .call("open_workspace", json!({"package_name":"consumer"}))
            .unwrap();
        let invalid = edit(
            &mut server,
            &reopened,
            json!([
                {"op":"put_import","library":"provider","type":"native_package","version":invalid}
            ]),
        );
        let rejected = server
            .call("commit_workspace", scope(&invalid))
            .unwrap_err();
        assert_eq!(rejected.code, "VerificationFailed");
        assert_eq!(
            rejected.verification.unwrap()["failures"][0]["obligation"],
            "implementation_conformance_and_public_refinement"
        );
        assert_eq!(
            obligations,
            server.state.snapshots[&key].tables["verification_obligations"]
        );
    }

    #[test]
    fn scalar_caller_proves_only_against_its_retained_requirement() {
        for (postcondition, expected) in [("result >= 1", true), ("result >= 5", false)] {
            let directory = private_state_directory();
            let mut server = Server::open(directory.path()).unwrap();
            let version = replace_provider(&mut server, "result >= 5", 7, "");
            let staged = scalar_caller(&mut server, &version, postcondition);
            let verified = server.call("verify_workspace", scope(&staged)).unwrap();
            assert_eq!(verified["dependency_upgrade"]["ok"], true, "{verified}");
            assert_eq!(verified["report"]["ok"], expected, "{verified}");
            assert_eq!(
                server.call("commit_workspace", scope(&staged)).is_ok(),
                expected
            );
        }
    }

    #[test]
    fn compatible_upgrade_preserves_caller_and_incompatible_repin_rolls_back() {
        let directory = private_state_directory();
        let mut server = Server::open(directory.path()).unwrap();
        let original = replace_provider(&mut server, "result >= 1", 7, "");
        let staged = stage_consumer(&mut server, &original);
        let caller = &staged["identities"]["caller"];
        let initial = server.call("commit_workspace", scope(&staged)).unwrap();
        // A fresh verifier must also see transitive changes under an
        // unchanged direct pin, even when it has no direct package calls.
        let dependent = create(&mut server, "dependent");
        let dependent = edit(
            &mut server,
            &dependent,
            json!([
                {"op":"put_import","library":"consumer","type":"native_package","version":initial["version_hash"]},
                {"op":"put_contract","id":"plain","rules":[]},
                {"op":"put_function","id":"entry","signature":"() -> I32",
                 "canonical_body":"{ return 1i32; }","provided_contract":{"local":"plain"}},
                {"op":"set_entry_point","implementation":{"local":"entry"},"expected_implementation":null},
            ]),
        );
        let frozen = server.call("verify_workspace", scope(&dependent)).unwrap();
        // A pending process run still has a checked dependency map. Neither
        // a later failed resolution nor a restart may clear that selection.
        let mut waiting = server.workspace(dependent["workspace_id"].as_str().unwrap()).unwrap().clone();
        let mut pending = frozen.clone();
        pending["report"] = json!({"ok":false, "report":{"status":"PROCESS_CASES_PENDING"}});
        waiting.record_report(&pending);
        waiting.record_report(&json!({"report":{"ok":false}, "dependency_upgrade":{"ok":false}}));
        assert_eq!(waiting.reports[&waiting.revision], pending);
        let waiting: Workspace = serde_json::from_slice(&serde_json::to_vec(&waiting).unwrap()).unwrap();
        let transitive = &frozen["dependency_upgrade"]["checks"][0];
        assert_eq!(transitive["candidate_version"], original);
        assert!(transitive["previous_version"].is_null());
        assert!(transitive["previous_imports"].is_null());
        assert_eq!(
            frozen["dependency_upgrade"]["providers"]["provider"],
            json!({"version_hash":original, "imports":{}})
        );
        let compatible = replace_provider(&mut server, "result >= 5", 7, "");
        // The rejected edge belongs to consumer even though the workspace
        // being checked only imports consumer and holds no package calls.
        let unresolved = server
            .call("verify_workspace", scope(&dependent))
            .unwrap_err();
        assert_eq!(unresolved.code, "MissingDependency");
        let detail = unresolved.verification.unwrap();
        let failure = &detail["dependency_upgrade"]["failures"][0];
        assert_eq!(
            failure["dependency_path"],
            "dependent -> consumer -> provider"
        );
        assert_eq!(failure["caller_impl_hash"], *caller);
        assert_eq!(failure["previous_version"], original);
        assert_eq!(failure["active_version"], compatible);
        let reopened = server
            .call("open_workspace", json!({"package_name":"consumer"}))
            .unwrap();
        let repin = edit(
            &mut server,
            &reopened,
            json!([
                {"op":"put_import","library":"provider","type":"native_package","version":compatible}
            ]),
        );
        let verified = server.call("verify_workspace", scope(&repin)).unwrap();
        assert_eq!(verified["report"]["ok"], true, "{verified}");
        let gate = &verified["dependency_upgrade"];
        let checks = gate["checks"].as_array().unwrap();
        assert_eq!(checks.len(), llmlang_spg::BUILD_TARGETS.len());
        assert!(checks.iter().all(|row| row["caller_impl_hash"] == *caller
            && row["previous_version"] == original
            && row["candidate_version"] == compatible
            && row["candidate_interface_hash"] != row["required_interface_hash"]
            && row["refinement_proof"]["backend"] == "Boogie"
            && row["implementation_proof"]["backend"] == "Boogie"));
        assert_ne!(
            checks[0]["verification_context_hash"],
            initial["dependency_upgrade"]["checks"][0]["verification_context_hash"]
        );
        let committed = server.call("commit_workspace", scope(&repin)).unwrap();
        assert_eq!(committed["dependency_upgrade"], *gate);
        assert_eq!(committed["version_hash"], initial["version_hash"]);
        assert_eq!(initial["imports"]["provider:native_package"], original);
        assert_eq!(committed["imports"]["provider:native_package"], compatible);
        let stale = server
            .call("commit_workspace", scope(&dependent))
            .unwrap_err();
        assert!(
            stale
                .message
                .contains("verified dependency selections changed"),
            "{stale}"
        );
        assert_eq!(stale.code, "Conflict");
        let report = stale.verification.unwrap();
        let gate = &report["dependency_upgrade"];
        assert_eq!(gate["ok"], false);
        let failures = gate["failures"].as_array().unwrap();
        // The direct dependency kept its VersionHash but repinned a provider.
        // The transitive provider changed its VersionHash.
        let direct = failures
            .iter()
            .find(|row| row["package_slot"] == "consumer")
            .unwrap();
        assert_eq!(direct["previous_version"], initial["version_hash"]);
        assert_eq!(direct["candidate_version"], initial["version_hash"]);
        assert_eq!(direct["previous_imports"], initial["imports"]);
        assert_eq!(direct["candidate_imports"], committed["imports"]);
        assert!(direct["call_site"].is_null());
        assert_eq!(failures.len(), llmlang_spg::BUILD_TARGETS.len() + 1);
        for row in failures
            .iter()
            .filter(|row| row["package_slot"] == "provider")
        {
            assert_eq!(row["obligation"], "reverify_dependency_selection");
            assert_eq!(row["caller_impl_hash"], *caller);
            assert_eq!(row["previous_imports"], json!({}));
            assert_eq!(row["candidate_imports"], json!({}));
            assert_eq!(row["previous_version"], original);
            assert_eq!(row["candidate_version"], compatible);
            assert_eq!(
                row["candidate_contract_hash"],
                checks[0]["candidate_contract_hash"]
            );
        }
        let fresh = server.call("verify_workspace", scope(&dependent)).unwrap();
        assert_eq!(waiting.check_verified_selection(&fresh).unwrap_err().code, "Conflict");
        let updates = &fresh["dependency_upgrade"];
        assert_eq!(updates["providers"]["provider"]["version_hash"], compatible);
        assert_eq!(
            updates["providers"]["consumer"]["version_hash"],
            initial["version_hash"]
        );
        assert_eq!(updates["checks"][0]["caller_impl_hash"], *caller);
        assert_ne!(
            updates["checks"][0]["verification_context_hash"],
            frozen["dependency_upgrade"]["checks"][0]["verification_context_hash"]
        );
        let current = &unified_key("consumer");
        let active = server.state.snapshots[current].clone();

        // The actual body still returns 7, but the new public contract
        // allows 0. Proving just the implementation must not admit it.
        let weaker = replace_provider(&mut server, "result >= 0", 7, "");
        let reopened = server
            .call("open_workspace", json!({"package_name":"consumer"}))
            .unwrap();
        let repin = edit(
            &mut server,
            &reopened,
            json!([
                {"op":"put_import","library":"provider","type":"native_package","version":weaker}
            ]),
        );
        let rejected = server.call("verify_workspace", scope(&repin)).unwrap();
        assert_eq!(rejected["report"]["ok"], false, "{rejected}");
        let failure = &rejected["failures"][0];
        assert_eq!(failure["obligation"], "caller_contract_refinement");
        assert_eq!(failure["previous_version"], compatible);
        assert_eq!(failure["candidate_version"], weaker);
        assert_eq!(failure["caller_impl_hash"], *caller);
        assert!(failure["call_site"]
            .as_str()
            .unwrap()
            .starts_with("/canonical_body/"));
        let error = server.call("commit_workspace", scope(&repin)).unwrap_err();
        assert_eq!(error.code, "VerificationFailed");
        assert_eq!(
            error.verification.unwrap()["failures"],
            rejected["failures"]
        );
        assert_eq!(
            server.active_unified("consumer").unwrap().unwrap().0,
            current
        );
        assert_eq!(server.state.snapshots[current].tables, active.tables);
        assert!(
            server.state.workspaces[repin["workspace_id"].as_str().unwrap()]
                .committed
                .is_none()
        );
    }

    #[test]
    fn both_apis_reject_stronger_preconditions_changed_effects_and_missing_interfaces() {
        let unchanged = json!([{"kind":"ensures","predicate":"result >= 1"}]);
        let ordinary = "() -> I32";
        let unary = "(value: I32) -> I32";
        for (case, original, candidate, name, rules) in [
            (
                "precondition",
                unary,
                unary,
                "provider.value",
                json!([{"kind":"requires","predicate":"value > 0"},
                       {"kind":"ensures","predicate":"result >= 1"}]),
            ),
            (
                // A cold computation is a valid provider on its own, but
                // cannot replace the retained synchronous prototype.
                "effect",
                ordinary,
                "async () -> I32",
                "provider.value",
                unchanged.clone(),
            ),
            (
                "missing",
                ordinary,
                ordinary,
                "provider.other",
                unchanged.clone(),
            ),
        ] {
            let directory = private_state_directory();
            let mut server = Server::open(directory.path()).unwrap();
            let old_version = install_provider(
                &mut server,
                "provider.value",
                original,
                unchanged.clone(),
                7,
                "",
            );
            // The argument satisfies even the new precondition. Upgrade
            // admission must still quantify over the old public domain.
            let staged = if case == "precondition" {
                stage_call(
                    &mut server,
                    &old_version,
                    unary,
                    "{ return provider::value(7i32); }",
                    unchanged.clone(),
                )
            } else {
                stage_consumer(&mut server, &old_version)
            };
            server.call("commit_workspace", scope(&staged)).unwrap();
            let previous = &unified_key("consumer");
            let before = server.state.snapshots[previous].tables.clone();
            let reopened = server
                .call("open_workspace", json!({"package_name":"consumer"}))
                .unwrap();
            // Explicitly choosing a mismatched prototype already fails
            // during apply. Let a valid unpinned draft see its provider
            // change so verify and commit must each check it again.
            let draft = if case == "precondition" {
                reopened
            } else {
                let draft = edit(
                    &mut server,
                    &reopened,
                    json!([
                        {"op":"put_import","library":"provider","type":"native_package"}
                    ]),
                );
                let preview = server.call("verify_workspace", scope(&draft)).unwrap();
                assert_eq!(preview["report"]["ok"], true, "{preview}");
                draft
            };
            let new_version = install_provider(&mut server, name, candidate, rules, 7, "");
            let (draft, rejected) = if case == "precondition" {
                let repin = edit(
                    &mut server,
                    &draft,
                    json!([
                        {"op":"put_import","library":"provider","type":"native_package","version":new_version}
                    ]),
                );
                let preview = server.call("verify_workspace", scope(&repin)).unwrap();
                assert_eq!(preview["report"]["ok"], false, "{preview}");
                let error = server.call("commit_workspace", scope(&repin)).unwrap_err();
                assert_eq!(error.code, "VerificationFailed");
                assert_eq!(error.verification.unwrap()["failures"], preview["failures"]);
                (repin, preview)
            } else {
                let apply = server.call("apply_change_set", json!({
                    "workspace_id": draft["workspace_id"], "expected_revision": draft["revision"],
                    "idempotency_key": "incompatible-repin",
                    "operations": [
                        {"op":"put_import","library":"provider","type":"native_package","version":new_version}
                    ],
                })).unwrap_err();
                let preview = server.call("verify_workspace", scope(&draft)).unwrap_err();
                let commit = server.call("commit_workspace", scope(&draft)).unwrap_err();
                assert_eq!(preview.code, "ValidationFailed");
                assert_eq!(preview.code, apply.code);
                assert_eq!(preview.verification, apply.verification);
                assert_eq!(preview.code, commit.code);
                assert_eq!(preview.verification, commit.verification);
                (draft, *preview.verification.unwrap())
            };
            let failures = rejected["dependency_upgrade"]["failures"]
                .as_array()
                .unwrap();
            assert_eq!(failures.len(), llmlang_spg::BUILD_TARGETS.len());
            for failure in failures {
                assert_eq!(failure["previous_imports"], json!({}));
                assert_eq!(failure["previous_version"], old_version);
                assert_eq!(failure["candidate_imports"], json!({}));
                assert_eq!(failure["candidate_version"], new_version);
                assert_eq!(failure["caller_impl_hash"], staged["identities"]["caller"]);
                assert_eq!(failure["qualified_interface"], "provider.value");
                assert_eq!(failure["status"], "REJECTED");
                match case {
                    "precondition" => {
                        assert_eq!(
                            failure["obligation"], "caller_contract_refinement",
                            "{failure}"
                        );
                        assert_ne!(
                            failure["candidate_contract_hash"],
                            failure["required_contract_hash"]
                        );
                    }
                    "effect" => {
                        assert_eq!(failure["obligation"], "resolve_interface_and_target");
                        assert_eq!(
                            failure["candidate_contract_hash"],
                            failure["required_contract_hash"]
                        );
                        assert!(failure["candidate_function_signature_hash"].is_string());
                        assert_ne!(
                            failure["candidate_function_signature_hash"],
                            failure["function_signature_hash"]
                        );
                        assert!(failure["message"]
                            .as_str()
                            .unwrap()
                            .contains("differs from the caller's pinned signature"));
                    }
                    _ => {
                        assert_eq!(failure["obligation"], "resolve_interface_and_target");
                        assert!(failure["candidate_interface_hash"].is_null());
                        assert!(failure["candidate_contract_hash"].is_null());
                        assert!(failure["message"]
                            .as_str()
                            .unwrap()
                            .contains("no matching interface prototype"));
                    }
                }
            }
            assert_eq!(
                server.active_unified("consumer").unwrap().unwrap().0,
                previous
            );
            assert_eq!(server.state.snapshots[previous].tables, before);
            let workspace = server
                .workspace(draft["workspace_id"].as_str().unwrap())
                .unwrap();
            assert!(workspace.committed.is_none());
            assert_eq!(workspace.revision, draft["revision"].as_u64().unwrap());
        }
    }

    #[test]
    fn unavailable_caller_precondition_proof_blocks_verify_and_commit() {
        let directory = private_state_directory();
        let mut server = Server::open(directory.path()).unwrap();
        let signature = "(value: I32) -> I32";
        let rules = json!([
            {"kind":"requires","predicate":"value > 0"},
            {"kind":"ensures","predicate":"result >= 1"}
        ]);
        let version = install_provider(
            &mut server,
            "provider.value",
            signature,
            rules.clone(),
            7,
            "",
        );
        // The literal satisfies the guard and the public contracts match.
        // A suspending caller still lacks an admitted scalar proof.
        let staged = stage_call(
            &mut server,
            &version,
            signature,
            "{ return provider::value(7i32); }",
            rules,
        );
        let preview = server.call("verify_workspace", scope(&staged)).unwrap();
        assert_eq!(preview["report"]["ok"], false, "{preview}");
        let failures = preview["failures"].as_array().unwrap();
        assert_eq!(failures.len(), llmlang_spg::BUILD_TARGETS.len());
        for failure in failures {
            assert_eq!(failure["code"], "UnsupportedProfile");
            assert_eq!(failure["obligation"], "caller_precondition");
            assert_eq!(failure["caller_impl_hash"], staged["identities"]["caller"]);
            assert_eq!(failure["candidate_version"], version);
            assert_eq!(
                failure["required_contract_hash"],
                failure["candidate_contract_hash"]
            );
            assert!(failure.get("implementation_proof").is_none());
        }
        let error = server.call("commit_workspace", scope(&staged)).unwrap_err();
        assert_eq!(error.code, "VerificationFailed");
        assert_eq!(error.verification.unwrap()["failures"], preview["failures"]);
        assert!(server.active_unified("consumer").unwrap().is_none());
    }

    #[test]
    fn missing_non_host_binding_and_unproved_body_each_block_publication() {
        for (body, os, obligation) in [
            (7, "linux", "resolve_interface_and_target"),
            (6, "", "implementation_conformance_and_public_refinement"),
        ] {
            let directory = private_state_directory();
            let mut server = Server::open(directory.path()).unwrap();
            let version = replace_provider(&mut server, "result >= 1", body, os);
            let staged = stage_consumer(&mut server, &version);
            let verified = server.call("verify_workspace", scope(&staged)).unwrap();
            assert_eq!(verified["report"]["ok"], false, "{verified}");
            let failures = verified["failures"].as_array().unwrap();
            assert!(!failures.is_empty());
            assert!(
                failures.iter().all(|row| row["obligation"] == obligation),
                "{verified}"
            );
            if os == "linux" {
                assert!(failures.iter().any(|row| row["target"]["os"] == "macos"));
                assert!(failures.iter().all(|row| row["target"]["os"] != "linux"));
            }
            let rejected = server.call("commit_workspace", scope(&staged)).unwrap_err();
            assert_eq!(rejected.code, "VerificationFailed");
            assert_eq!(
                rejected.verification.unwrap()["failures"],
                verified["failures"]
            );
            assert!(server.active_unified("consumer").unwrap().is_none());
        }
    }

    #[test]
    fn checked_callback_package_repin_replays_exact_binding() {
        let directory = private_state_directory();
        let mut server = Server::open(directory.path()).unwrap();
        let install = |server: &mut Server, predicate: &str| install_provider(
            server, "provider.value", "(value: I32) -> I32",
            json!([{"kind":"ensures","predicate":predicate}]), 7, "",
        );
        let original = install(&mut server, "result >= 1");
        let workspace = create(&mut server, "consumer");
        let retained = edit(&mut server, &workspace, json!([
            {"op":"put_import","library":"provider","type":"native_package","version":original},
            {"op":"put_contract","id":"plain","rules":[]},
            {"op":"put_contract","id":"required","rules":[{"kind":"ensures","predicate":"result >= 1"}]},
            {"op":"put_interface","id":"required_api","name":"provider.value","signature":"(value: I32) -> I32",
             "public_contract":{"local":"required"}}
        ]));
        let required = retained["identities"]["required"].as_str().unwrap();
        let plain = retained["identities"]["plain"].as_str().unwrap();
        let staged = edit(&mut server, &retained, json!([
            {"op":"put_function","id":"invoke","signature":format!(r#"(x: I32, cb: Callable<(value: I32) -> I32, "{required}">) -> I32"#),
             "canonical_body":"{ cb(x) }","provided_contract":plain}
        ]));
        let invoke = staged["identities"]["invoke"].as_str().unwrap();
        let bound = edit(&mut server, &staged, json!([
            {"op":"put_function","id":"wrapper","signature":"(x: I32) -> I32","provided_contract":required,
             "canonical_body":format!(r#"{{ call("{invoke}", "{plain}", x, |v| provider::value(v)) }}"#)},
            {"op":"put_interface","id":"api","name":"consumer.run","signature":"(x: I32) -> I32","public_contract":required},
            {"op":"bind","interface":{"local":"api"},"implementation":{"local":"wrapper"},"expected_implementation":null,
             "arch":"x86_64","os":"linux"}
        ]));
        let before = server.call("verify_workspace",scope(&bound)).unwrap();
        assert_eq!(before["report"]["ok"],true,"{before}");
        let first = server.call("commit_workspace",scope(&bound)).unwrap();
        let replacement = install(&mut server,"result >= 3");
        let repin = |server: &mut Server, version: &str| {
            let opened = server.call("open_workspace",json!({"package_name":"consumer"})).unwrap();
            edit(server,&opened,json!([{"op":"put_import","library":"provider","type":"native_package","version":version}]))
        };
        let next = repin(&mut server,&replacement);
        let after = server.call("verify_workspace",scope(&next)).unwrap();
        assert_eq!(after["report"]["ok"],true,"{after}");
        let old = &before["dependency_upgrade"]["checks"][0];
        let new = &after["dependency_upgrade"]["checks"][0];
        assert_eq!(new["call_site"],"/canonical_body/body/callback");
        assert_eq!(new["caller_impl_hash"],bound["identities"]["wrapper"]);
        assert_eq!(new["required_contract_hash"],required);
        assert_eq!(new["candidate_version"],replacement);
        assert_ne!(new["verification_context_hash"],old["verification_context_hash"]);
        assert_ne!(new["candidate_contract_hash"],old["candidate_contract_hash"]);
        assert_eq!(new["refinement_proof"]["backend"],"Boogie");
        let current = server.call("commit_workspace",scope(&next)).unwrap();
        assert_eq!(current["version_hash"],first["version_hash"]);
        let weak = install(&mut server,"result >= 0");
        let incompatible = repin(&mut server,&weak);
        let rejected = server.call("verify_workspace",scope(&incompatible)).unwrap();
        assert_eq!(rejected["dependency_upgrade"]["ok"],false,"{rejected}");
        assert!(rejected["dependency_upgrade"]["failures"][0]["message"].as_str().unwrap().contains("weaker"));
        assert!(server.call("commit_workspace",scope(&incompatible)).is_err());
    }

    #[test]
    fn refinement_quantifies_inputs_and_normal_and_error_outcomes() {
        let signature = json!({"params":[["x","i32"]], "result":"i32"});
        let contract = |pre: &str, post: &str, errors: Value| {
            contract_frontend::compile(&json!({"parameters":[["x","I32"]], "returns":"I32",
                "requires":[pre],"ensures":[post],"errors":errors}))
            .unwrap()
            .ir
        };
        let required = contract("x >= 0", "result >= 0", json!({}));
        let prove = |candidate: Value| {
            let source =
                boogie_lower::dependency_refinement(&signature, &required, &candidate).unwrap();
            let proof = boogie_verify::dependency_refinement(&source)?;
            assert_eq!(proof["query_hash"], format!("{:x}", Sha256::digest(source.as_bytes())));
            for label in ["Boogie", "Z3"] {
                let tool = &proof["tools"][label];
                assert!(!tool["version"].as_str().unwrap().is_empty());
                llmlang_spg::check_hash(tool["executable_sha256"].as_str().unwrap()).unwrap();
            }
            Ok::<_, ServerError>(())
        };
        prove(contract("x >= -1", "result == x", json!({}))).unwrap();
        assert!(prove(contract("x > 0", "result == x", json!({}))).is_err());
        assert!(prove(contract("x >= 0", "result >= -1", json!({}))).is_err());
        assert!(prove(contract("x >= 0", "result == x", json!({"NewError":[]}))).is_err());
    }
}

#[test]
fn bound_push_rechecks_each_specialization() {
    let call = PackageCall {
        package_slot: "stdlib".into(),
        qualified_interface: "stdlib.push_value".into(),
        required_interface_hash: "da68e209401299be3c2f1389cc89141826eed7c3ac894a5bcbdcecf62a1cf95f".into(),
        required_contract_hash: "75b2cd30fae106516f98523cf2cdf25bd7cb979ce0a1737a66ac4f9585916f37".into(),
        function_signature_hash: "ce24e1f1be9278e71215da70f87cd544b29f9f68b4fd8c489ec4af59b2e6f8b8".into(),
    };
    let site = json!({"kind":"package_call","reference":call,
        "signature":{"parameters":["&mut Vector<U8>","u8"],"type_arguments":["u8"],
            "argument_roles":["exclusive","value"],"result":"Unit"},
        "arguments":[{"kind":"binding","id":3},{"kind":"binding","id":4}]});
    let manifest = llmlang_spg::Manifest {
        language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    };
    let signature = llmlang_spg::resolve_function_signature(
        &manifest, &call.function_signature_hash, "<T>(output: MutVector<T>, value: T) -> Unit",
    ).unwrap();
    check_vector_instance(&site, &call, &signature).unwrap();
    let mut alternate = call.clone();
    alternate.package_slot = "containers".into();
    alternate.qualified_interface = "containers.insert".into();
    let mut alternate_site = site.clone();
    alternate_site["reference"] = json!(alternate);
    assert!(check_vector_instance(&alternate_site, &alternate, &signature).is_err());
    alternate.required_interface_hash = llmlang_spg::semantic_identity::interface_hash(
        &alternate.qualified_interface, &alternate.required_contract_hash, &alternate.function_signature_hash,
    ).unwrap();
    alternate_site["reference"] = json!(alternate);
    check_vector_instance(&alternate_site, &alternate, &signature).unwrap();
    for (path, value) in [
        ("/signature/type_arguments", json!([])),
        ("/signature/type_arguments/0", json!("u16")),
        ("/signature/argument_roles/0", json!("shared")),
        ("/signature/argument_roles/1", json!("exclusive")),
        ("/signature/parameters/0", json!("Vector<U8>")),
        ("/signature/result", json!("bool")),
        ("/reference/required_contract_hash", json!("0".repeat(64))),
        ("/arguments", json!([])),
    ] {
        let mut wrong = site.clone();
        *wrong.pointer_mut(path).unwrap() = value;
        assert!(check_vector_instance(&wrong, &call, &signature).is_err(), "{path}");
    }
}
