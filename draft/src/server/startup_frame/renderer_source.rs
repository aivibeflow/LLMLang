//! Source diagnostics for the exact guarded compiler renderer. All paths refuse authoring.

use super::{renderer_safety_comparison, renderer_successful_length};
use crate::{
    changes, dependency_upgrade, hash, invalid, native, obligations, primitive_contracts,
    publication, unified_resolution::RequiredPins, unified_source, validation, Package, Program,
    Result, Server, ServerError,
};
use llmlang_spg::{
    canonical_ast::{
        byte_renderer_source::{reserved, SIGNATURE}, AstEnvelope, PackageCall, PackageCallSignature,
        BOOTSTRAP_LENGTH_CONTRACT,
    },
    named_function_text::NamedFunctionText,
    semantic_identity::SemanticFunction,
    unified_imports::{self, ImportType},
    FunctionSignature,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

const OWNER: &str = "bootstrap_rust_compiller";
const SIGNATURE_HASH: &str = "92cc8408632a0ca1e8854bdc7a9a0fc230e49f614542ad8cd54c40e4dab9bef8";
const BODY_HASH: &str = "18400befa664def4887f32158bb9fa020392c85ce1a53b5d4faf75ee945cc291";
const TARGET: native::Target<'static> = native::LINUX_X86_64;

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Scope {
    language_version: String,
    registry_digest: String,
    stdlib_version: String,
    references: [PackageCall; 2],
}

impl Scope {
    fn read(package: &Package) -> Result<Self> {
        if !package.is_unified_profile()
            || package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
            || package.manifest.language_component_registry_digest
                != llmlang_spg::language_component_registry_digest()
        {
            return Err(validation(
                "renderer requires the exact unified language registry",
            ));
        }
        changes::check_exact_function_contract(package, BOOTSTRAP_LENGTH_CONTRACT)?;
        let imports =
            unified_imports::from_rows(&package.tables["imports"], false).map_err(validation)?;
        let slot = unified_imports::resolve_import(&imports, "stdlib", ImportType::NativePackage)
            .map_err(validation)?;
        let stdlib_version = slot
            .version
            .clone()
            .ok_or_else(|| validation("renderer requires the exact stdlib version pin"))?;
        Ok(Self {
            language_version: package.manifest.language_version.clone(),
            registry_digest: package.manifest.language_component_registry_digest.clone(),
            stdlib_version,
            references: retained_references(package)?,
        })
    }

    fn check_replay(&self, active: &Self) -> Result<()> {
        if self != active {
            return Err(validation(
                "renderer candidate dependencies differ from the current workspace",
            ));
        }
        Ok(())
    }
}

pub(super) fn retained_references(package: &Package) -> Result<[PackageCall; 2]> {
    let [clone, append] = ["stdlib.to_vec", "stdlib.extend_from_slice"]
        .map(|name| changes::pinned_package_requirement(package, "stdlib", name));
    let references = [clone?, append?];
    for reference in &references {
        PackageCallSignature::byte_vector(reference).map_err(validation)?;
    }
    Ok(references)
}

pub(super) struct VerifiedVectorLink {
    pub(super) call: obligations::ResolvedCall,
    pub(super) proof: Value,
}

pub(super) fn select_stdlib<'a>(server: &'a Server, owner: &Program) -> Result<&'a Program> {
    let imports =
        unified_imports::from_rows(&owner.tables["imports"], false).map_err(validation)?;
    let slot = unified_imports::resolve_import(&imports, "stdlib", ImportType::NativePackage)
        .map_err(validation)?;
    let mut required = RequiredPins::default();
    required.path.push(owner.name.clone());
    let (_, provider) = required.select(server, owner, slot)?.ok_or_else(|| {
        required
            .missing
            .unwrap_or_else(|| validation("unresolved renderer stdlib pin"))
    })?;
    if !provider.unified || provider.name != "stdlib" {
        return Err(validation(
            "frame renderer requires the selected unified stdlib",
        ));
    }
    Ok(provider)
}

// Keep the normal verifier's exact selected proof and assumptions together.
pub(super) fn verified_vector_links(
    server: &Server,
    owner: &Program,
    references: &[PackageCall; 2],
) -> Result<[VerifiedVectorLink; 2]> {
    if !owner.unified || &retained_references(&owner.package())? != references {
        return Err(validation(
            "frame renderer vector requirements differ from those owned by the caller",
        ));
    }
    let provider = select_stdlib(server, owner)?;
    let inputs = provider.publication_inputs()?;
    let resolve = |reference: &PackageCall| -> Result<VerifiedVectorLink> {
        let selected = publication::select_package_binding(
            provider,
            reference,
            &reference.qualified_interface,
            TARGET,
        )?;
        if selected.interface_hash != reference.required_interface_hash {
            return Err(validation(
                "frame renderer vector provider differs from its retained requirement",
            ));
        }
        let implementation = selected.implementation_hash;
        let provided = reference.required_contract_hash.as_str();
        let mut proof = json!({});
        dependency_upgrade::prove_bootstrap_vector_provider(
            server,
            owner,
            reference,
            provider,
            implementation,
            provided,
            &mut proof,
        )?;
        Ok(VerifiedVectorLink {
            call: obligations::ResolvedCall {
                callee_impl_hash: implementation.into(),
                required_contract_hash: provided.into(),
                binding: Some(selected.resolved_dependent_binding(TARGET, &inputs)?),
            },
            proof,
        })
    };
    Ok([resolve(&references[0])?, resolve(&references[1])?])
}

pub(super) fn selected_clone_trap(
    provider: &Program,
    members: &publication::ClosureMembers,
    dependencies: &BTreeMap<String, &Program>,
    clone: &str,
) -> Result<(PackageCall, obligations::ResolvedCall)> {
    let row = provider.tables["functions"]
        .get(clone)
        .ok_or_else(|| validation("missing guarded renderer clone provider"))?;
    let reference = unified_source::vector_clone_trap(row)?;
    let trap = unified_source::vector_clone_call(row, dependencies)?;
    if members.links.get(&(clone.to_owned(), reference.clone())) != Some(&trap.callee_impl_hash) {
        return Err(validation(
            "guarded renderer clone trap differs from the selected closure",
        ));
    }

    Ok((reference, trap))
}

/// Bind the selected clone trap to the same registered assumption used by its proof.
pub(super) fn checked_clone_boundary(
    mut package: Package,
    calls: &obligations::CallsByCaller,
    links: &[VerifiedVectorLink; 2],
    trap: &obligations::ResolvedCall,
) -> Result<Value> {
    let [clone, append] = links
        .each_ref()
        .map(|link| link.call.callee_impl_hash.as_str());
    let trap_id = trap.callee_impl_hash.as_str();
    let rows = obligations::rows(&package, calls)?;
    obligations::replace(&mut package, rows);
    let boundaries = primitive_contracts::resolve(
        &package,
        &BTreeSet::from([clone, append, trap_id]),
        &BTreeMap::from([(clone, vec![trap_id])]),
        TARGET,
    )?;
    let [boundary] = boundaries.rows.as_slice() else {
        return Err(validation(
            "guarded renderer clone requires exactly one registered primitive boundary",
        ));
    };
    if !boundaries.missing.is_empty()
        || boundary["status"] != "ASSUMED"
        || boundary["primitive"] != "builtin__trap"
        || boundary["implementation_hash"] != trap_id
        || boundary["primitive_contract"]["outcomes"] != json!([{"kind": "aborts_process"}])
        || links[0].proof["assumptions"] != json!([&boundary["primitive_contract_hash"]])
        || links[1].proof["assumptions"] != json!([])
    {
        return Err(validation(
            "guarded renderer vector proofs differ from the exact registered clone trap",
        ));
    }
    Ok(boundary.clone())
}

fn clone_trap(server: &Server, owner: &Program, links: &[VerifiedVectorLink; 2]) -> Result<Value> {
    let provider = select_stdlib(server, owner)?;
    let [clone, append] = links
        .each_ref()
        .map(|link| link.call.callee_impl_hash.as_str());
    let members = publication::verification_members(
        server,
        provider,
        TARGET,
        &BTreeSet::from([clone, append]),
    )?;
    let dependencies = server.selected_providers(&members)?;
    let (reference, trap) = selected_clone_trap(provider, &members, &dependencies, clone)?;
    let package = server.combine_selected(provider, &dependencies)?;
    let calls = BTreeMap::from([(clone.to_owned(), BTreeSet::from([trap.clone()]))]);
    let boundary = checked_clone_boundary(package, &calls, links, &trap)?;
    Ok(json!({
        "selected_closure": members.receipt(),
        "reference": reference,
        "call": trap,
        "boundary": boundary,
    }))
}

pub(super) fn check_requirements(
    owner: &str,
    package: &Package,
    signature: &FunctionSignature,
    source: &str,
    provided: &str,
    target: native::Target<'_>,
) -> Result<()> {
    if owner != OWNER
        || !llmlang_spg::function_signature_text(&signature.typed)
            .is_ok_and(|text| text == SIGNATURE)
    {
        return Ok(());
    }
    if target != TARGET || provided != BOOTSTRAP_LENGTH_CONTRACT {
        return Err(invalid(
            "guarded renderer requires explicit Linux x86-64 scope and its exact provided contract",
        ));
    }
    let scope = Scope::read(package)?;
    let signature_hash = package
        .clone()
        .stage_function_signature(&signature.typed)
        .map_err(validation)?;
    let (named, body) =
        NamedFunctionText::from_counted_renderer(source, signature, scope.references.clone())
            .map_err(validation)?;
    let mut function = SemanticFunction::new(
        &signature_hash,
        serde_json::to_value(body)?,
        provided,
        target.0,
        target.1,
    )
    .map_err(validation)?;
    function.named_text = Some(named);
    let row = function.to_row().map_err(validation)?;
    check_identity(package, &scope, &function.impl_hash, &row)?;
    Err(invalid("guarded renderer requires allocation and whole-body verification").with_verification(json!({
        "guarded_renderer": {
            "status": "REQUIRES_WHOLE_BODY_VERIFICATION",
            "body_hash": function.body_hash,
            "implementation_hash": function.impl_hash,
            "function_signature_hash": signature_hash,
            "provided_contract_hash": provided,
            "target": { "arch": target.0, "os": target.1 },
            "requirements": scope.references,
            "stdlib_version": scope.stdlib_version,
            "allocation_failure": {
                "status": "OPEN",
                "provider": "stdlib.extend_from_slice",
                "operation": "Vec::reserve",
                "premise": "selected append sequence evidence assumes successful reservation",
                "preallocated_output": "NO_CALLER_OUTPUT_PARAMETER",
                "initial_allocation": "the renderer clones its nonempty header into a fresh vector",
            },
            "_candidate": { "scope": scope, "row": row },
        }
    })))
}

pub(crate) fn author_reserved(
    owner: &str, package: &Package, signature: &FunctionSignature, source: &str, provided: &str, target: native::Target<'_>,
) -> Result<SemanticFunction> {
    if owner != OWNER || target != TARGET || provided != BOOTSTRAP_LENGTH_CONTRACT {
        return Err(invalid("reserved renderer requires explicit Linux x86-64 scope and the exact provided contract"));
    }
    let scope = Scope::read(package)?;
    let [clone, append] = scope.references.clone();
    let bounded = changes::pinned_package_requirement(package, "stdlib", "stdlib.append_bytes")?;
    let signature_hash = package.clone().stage_function_signature(&signature.typed).map_err(validation)?;
    let (named, body, reference) =
        NamedFunctionText::from_reserved_renderer(source, signature, [clone, append, bounded]).map_err(validation)?;
    if reference.body.body_hash().map_err(validation)? != BODY_HASH {
        return Err(invalid("reserved renderer differs from the exact guarded control and byte expressions"));
    }
    let mut function = SemanticFunction::new(&signature_hash, serde_json::to_value(body)?, provided, target.0, target.1)
        .map_err(validation)?;
    function.named_text = Some(named);
    NamedFunctionText::reopen_reserved_renderer(&package.manifest, &function).map_err(validation)
}

pub(super) fn replay_reserved(server: &Server, owner: &Program, implementation: &str, row: &Value) -> Result<super::reserved_output::Plan> {
    if owner.name != OWNER { return Err(validation("wrong reserved renderer owner")); }
    let package = owner.package();
    let function = SemanticFunction::from_row(implementation, row).map_err(validation)?;
    if function.provided_contract_hash != BOOTSTRAP_LENGTH_CONTRACT || llmlang_spg::target_scope(row).map_err(validation)? != TARGET {
        return Err(validation("reserved renderer proof scope changed"));
    }
    let declared = llmlang_spg::resolve_function_signature(&package.manifest, &function.function_signature_hash, reserved::SIGNATURE)
        .map_err(validation)?;
    let scope = Scope::read(&package)?;
    let [clone, append] = scope.references.clone();
    let bounded = changes::pinned_package_requirement(&package, "stdlib", "stdlib.append_bytes")?;
    let named = function.named_text.ok_or_else(|| validation("missing reserved renderer source"))?;
    let (printed, body, reference) =
        NamedFunctionText::from_reserved_renderer(&named.text, &declared, [clone, append, bounded.clone()]).map_err(validation)?;
    if printed != named || serde_json::to_value(&body)? != function.canonical_body {
        return Err(validation("reserved renderer named replay changed its typed writes"));
    }
    let mut calls = Vec::new();
    dependency_upgrade::sites(&function.canonical_body, "", &mut calls)?;
    let checked_write = |path: &str| {
        let Some(statement) = path.strip_suffix("/condition/operand")
            .and_then(|path| function.canonical_body.pointer(path)) else { return false; };
        statement["kind"] == "if"
            && statement["condition"]["kind"] == "logical_not"
            && statement["else_branch"] == json!([])
            && statement["then_branch"] == json!([{
                "kind": "return",
                "value": {"kind": "err", "operand": {
                    "kind": "integer", "ty": "u8", "value": reserved::INSUFFICIENT_CAPACITY.to_string(),
                }},
            }])
            && statement["condition"]["operand"]["arguments"][0] == json!({"kind": "binding", "id": 3})
    };
    if calls.len() != 97 || calls.iter().any(|(path, call)| call != &bounded || !checked_write(path)) {
        return Err(validation("reserved renderer must use its exact bounded provider at all 97 writes"));
    }
    let links = verified_vector_links(server, owner, &scope.references)?;
    let requirements = [&scope.references[0], &scope.references[1]];
    let safety = renderer_safety_comparison::check(&reference.body, requirements, [&links[0].call, &links[1].call])?;
    let lengths = renderer_successful_length::derive(&reference.body, requirements, &safety)?;
    if lengths["one_output_maximum_bytes"] != reserved::MAX_ADDITIONAL {
        return Err(validation("reserved renderer preflight differs from the proved output bound"));
    }
    let provider = select_stdlib(server, owner)?;
    let selected = publication::select_package_binding(provider, &bounded, "stdlib.append_bytes", TARGET)?;
    if selected.interface_hash != bounded.required_interface_hash {
        return Err(validation("reserved renderer append interface pin changed"));
    }
    let verify_append = || {
        let mut proof = json!({});
        dependency_upgrade::prove_bootstrap_vector_provider(
            server, owner, &bounded, provider, selected.implementation_hash, &bounded.required_contract_hash, &mut proof,
        )?;
        Ok(proof)
    };
    let proof = replay_append(verify_append)?;
    if proof["assumptions"] != json!([]) {
        return Err(validation("reserved renderer append requires unconditional sequence proof"));
    }
    let paired = reserved::MAX_ADDITIONAL.checked_mul(2).filter(|bound| *bound <= i64::MAX as u64)
        .ok_or_else(|| validation("reserved paired output exceeds the Linux byte allocation limit"))?;
    let binding = selected.resolved_dependent_binding(TARGET, &provider.publication_inputs()?)?;
    let mut evidence = json!({
        "status": "CHECKED_SOURCE_CAPACITY",
        "body_hash": function.body_hash,
        "reference_safety_query": safety["query_hash"],
        "reference_lengths": lengths,
        "append_query_paths": calls.into_iter().map(|(path, _)| path).collect::<Vec<_>>(),
        "append": {
            "reference": bounded,
            "implementation": selected.implementation_hash,
            "binding": binding,
            "proof": proof,
        },
        "required_spare_bytes": reserved::MAX_ADDITIONAL,
        "paired_reservation_bytes_from_empty": paired,
        "terminator_bytes": 0,
        "errors": {"invalid_frame": reserved::INVALID_FRAME, "insufficient_capacity": reserved::INSUFFICIENT_CAPACITY},
    });
    evidence["query_hash"] = json!(hash(&("llmlang-reserved-renderer-source-capacity/v1", &evidence))?);
    Ok(super::reserved_output::Plan {
        requirement: bounded.clone(),
        call: obligations::ResolvedCall {
            callee_impl_hash: selected.implementation_hash.into(),
            required_contract_hash: bounded.required_contract_hash,
            binding: Some(binding),
        },
        proof: evidence,
    })
}

fn check_identity(
    package: &Package,
    scope: &Scope,
    identity: &str,
    row: &Value,
) -> Result<SemanticFunction> {
    let function = SemanticFunction::from_row(identity, row).map_err(validation)?;
    if function.body_hash != BODY_HASH
        || function.function_signature_hash != SIGNATURE_HASH
        || function.provided_contract_hash != BOOTSTRAP_LENGTH_CONTRACT
        || llmlang_spg::target_scope(row).map_err(validation)? != TARGET
        || !function.named_text.as_ref().is_some_and(|text| {
            text.scalar_signature.as_deref() == Some(SIGNATURE)
                && text.package_references.as_slice() == scope.references
        })
    {
        return Err(validation("source differs from the exact guarded renderer"));
    }
    llmlang_spg::resolve_function_signature(&package.manifest, SIGNATURE_HASH, SIGNATURE)
        .map_err(validation)?;
    match llmlang_spg::unified_record_proto_json(&package.manifest, "functions", identity, row) {
        Err(error)
            if error.to_string()
                == "functions: counted renderer is available only for comparison" =>
        {
            Ok(function)
        }
        _ => Err(validation(
            "the guarded renderer comparison-only storage gate changed",
        )),
    }
}

pub(super) fn with_provider_selection(server: &Server, owner: &Program, error: &mut ServerError) {
    let Some(report) = error
        .verification
        .as_deref_mut()
        .and_then(|report| report.get_mut("guarded_renderer"))
        .and_then(Value::as_object_mut)
    else {
        return;
    };
    let result = report
        .remove("_candidate")
        .ok_or_else(|| validation("missing internal guarded renderer candidate"))
        .and_then(|candidate| {
            let identity = report
                .get("implementation_hash")
                .and_then(Value::as_str)
                .ok_or_else(|| validation("missing guarded renderer identity"))?;
            replay(server, owner, identity, &candidate)
        });
    report.insert(
        "provider_evidence".into(),
        match result {
            Ok(evidence) => evidence,
            Err(error) => json!({"status": "REJECTED", "message": error.message}),
        },
    );
}

fn replay(server: &Server, owner: &Program, identity: &str, candidate: &Value) -> Result<Value> {
    if owner.name != OWNER || !owner.unified {
        return Err(validation("wrong guarded renderer owner scope"));
    }
    let package = owner.package();
    let scope: Scope = serde_json::from_value(candidate["scope"].clone())?;
    scope.check_replay(&Scope::read(&package)?)?;
    let function = check_identity(&package, &scope, identity, &candidate["row"])?;
    let body: AstEnvelope = serde_json::from_value(function.canonical_body)?;
    let links = verified_vector_links(server, owner, &scope.references)?;
    let trap = clone_trap(server, owner, &links)?;
    let references = [&scope.references[0], &scope.references[1]];
    let safety = renderer_safety_comparison::check(
        &body.body,
        references,
        [&links[0].call, &links[1].call],
    )?;
    let lengths = renderer_successful_length::derive(&body.body, references, &safety)?;
    let mut evidence = json!({
        "status": "CHECKED_CONDITIONAL",
        "scope": scope,
        "implementation_hash": identity,
        "body_hash": BODY_HASH,
        "local_safety": safety,
        "successful_return_lengths": lengths,
        "provider_proofs": [&links[0].proof, &links[1].proof],
        "registered_clone_trap": trap,
        "append_failure_effect": "OPEN",
    });
    evidence["query_hash"] = json!(hash(&(
        "llmlang-guarded-renderer-source-diagnostic/v2",
        &evidence
    ))?);
    Ok(evidence)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replay_checks_every_candidate_scope_before_provider_selection() {
        let references = ["stdlib.to_vec", "stdlib.extend_from_slice"].map(|name| PackageCall {
            package_slot: "stdlib".into(),
            qualified_interface: name.into(),
            required_interface_hash: "1".repeat(64),
            required_contract_hash: "2".repeat(64),
            function_signature_hash: "3".repeat(64),
        });
        let retained = Scope {
            language_version: "exact".into(),
            registry_digest: "4".repeat(64),
            stdlib_version: "5".repeat(64),
            references,
        };
        let value = json!(retained);
        assert!(retained
            .check_replay(&serde_json::from_value(value.clone()).unwrap())
            .is_ok());
        for (pointer, change) in [
            ("/stdlib_version", json!("6".repeat(64))),
            ("/registry_digest", json!("6".repeat(64))),
            ("/language_version", json!("other")),
            (
                "/references/0/required_contract_hash",
                json!("7".repeat(64)),
            ),
            (
                "/references/1/function_signature_hash",
                json!("7".repeat(64)),
            ),
        ] {
            let mut actual = value.clone();
            *actual.pointer_mut(pointer).unwrap() = change;
            assert!(retained
                .check_replay(&serde_json::from_value(actual).unwrap())
                .is_err());
        }
        let mut actual = value;
        actual["references"].as_array_mut().unwrap().swap(0, 1);
        assert!(retained
            .check_replay(&serde_json::from_value(actual).unwrap())
            .is_err());
    }
}


// A portable stdlib certificate can discharge import before this standalone
// check has a local receipt. Bind the renderer to an actual second check in
// that case, just as on subsequent builds. Never manufacture a cache hit.
fn replay_append(verify: impl Fn() -> Result<Value>) -> Result<Value> {
    let first = verify()?;
    if first["implementation_proof"]["checks"][0]["solver_check"] != true {
        return Ok(first);
    }
    let replay = verify()?;
    // Compare the entire proof, allowing only the cold body check to be
    // served by the receipt it just issued. Keep the verifier's output intact.
    let mut expected = first;
    if replay["implementation_proof"]["checks"][0]["solver_check"] == false {
        expected["implementation_proof"]["checks"][0]["solver_check"] = json!(false);
    }
    if replay != expected {
        return Err(validation("reserved renderer append proof changed during replay"));
    }
    Ok(replay)
}

#[test]
fn cold_append_replay_preserves_the_selected_proof() {
    use std::cell::Cell;
    let cold = json!({"implementation_proof":{"checks":[
        {"solver_check":true,"history_query_digest":"query","rule_hash":"rule"},
        {"solver_check":false,"kind":"public_refinement"}
    ]},"assumptions":[]});
    let mut warm = cold.clone();
    warm["implementation_proof"]["checks"][0]["solver_check"] = json!(false);
    let pair = |next: Value| {
        let initial = Cell::new(true);
        replay_append(|| Ok(if initial.replace(false) { cold.clone() } else { next.clone() }))
    };
    assert_eq!(pair(warm.clone()).unwrap(), warm);
    assert_eq!(pair(cold.clone()).unwrap(), cold);
    for field in ["history_query_digest", "rule_hash"] {
        let mut changed = warm.clone();
        changed["implementation_proof"]["checks"][0][field] = json!("other");
        assert!(pair(changed).is_err());
    }
    let mut changed = warm.clone();
    changed["assumptions"] = json!(["unexpected"]);
    assert!(pair(changed).is_err());
    let mut changed = warm;
    changed["implementation_proof"]["checks"][1]["solver_check"] = json!(true);
    assert!(pair(changed).is_err());
}
