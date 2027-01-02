//! Source obligations for an unchanged selected ordinary validator and a
//! separate selection of source providers. No relocated function is stored.
use super::*;
use crate::{named_function_text::ordinary_validator, semantic_identity::identity};
use ast::{
    frame_validator::{dispatch::transition, layout_facts, vir_prefix, ordinary_frame_body_hash},
    verification_ir::frame_validator::project_language,
    DirectCall, ScalarBody, portable_frame_capacity, portable_frame_layout,
    portable_frame_signed_read, portable_frame_stride, empty_length_contract,
};

fn exact_contract(package: &Package) -> Result<()> {
    if !package.tables["contracts"].contains_key(empty_length_contract())
        || package.tables["contract_rules"]
            .values()
            .any(|r| r["contract_hash"] == empty_length_contract())
    {
        return Err(invalid("validator requires its exact empty contract"));
    }
    Ok(())
}

// Resolve by the original pinned implementation, then select the very
// same interface from the member publication. Neither role nor signature
// alone grants authority to substitute a callee.
fn provider(
    origin: &Publication,
    selected: &Publication,
    pin: &DirectCall,
) -> Result<(SemanticFunction, SemanticFunction, String)> {
    let mut bindings = origin.manifest.bindings.iter().filter(|binding| {
        binding.impl_hash == pin.impl_hash && binding.arch.is_empty() && binding.os.is_empty()
    });
    let binding = bindings
        .next()
        .ok_or_else(|| invalid("missing original portable provider"))?;
    let interface = &binding.interface_hash;
    let original = origin.select(interface)?;
    let current = selected.select(interface)?;
    let member = selected
        .member
        .ok_or_else(|| invalid("missing source member"))?;
    let signature = |p: &Publication, f: &SemanticFunction| {
        p.package
            .function_signature(&p.package.tables["functions"][&f.impl_hash])
    };
    if bindings.next().is_some()
        || original.impl_hash != pin.impl_hash
        || !original.arch.is_empty()
        || !original.os.is_empty()
        || (current.arch.as_str(), current.os.as_str()) != member.pair()
        || pin.required_contract_hash != empty_length_contract()
        || original.provided_contract_hash != pin.required_contract_hash
        || current.provided_contract_hash != pin.required_contract_hash
        || original.function_signature_hash != current.function_signature_hash
        || signature(origin, &original)?.typed != signature(selected, &current)?.typed
    {
        return Err(invalid(
            "validator requires the exact typed provider selection",
        ));
    }
    selected.check_local(&current.impl_hash, false)?;
    Ok((original, current, interface.clone()))
}

fn leaf(original: &SemanticFunction, current: &SemanticFunction) -> Result<ScalarBody> {
    let body = current
        .named_text
        .as_ref()
        .and_then(|text| text.frame_leaf())
        .ok_or_else(|| invalid("missing selected validator leaf"))?;
    if original.canonical_body != current.canonical_body
        || current.canonical_body["body"] != serde_json::to_value(&body)?
    {
        return Err(invalid("changed selected validator leaf"));
    }
    Ok(body)
}

fn layout(function: &SemanticFunction) -> Result<(ScalarBody, [DirectCall; 2])> {
    let (projection, calls) = function
        .named_text
        .as_ref()
        .ok_or_else(|| invalid("missing selected layout source"))?
        .frame_layout_body()?
        .ok_or_else(|| invalid("expected a named layout"))?;
    if serde_json::to_value(&projection)? != function.canonical_body {
        return Err(invalid("changed selected layout body"));
    }
    Ok((projection.body, calls))
}

/// Re-derive typed source safety, bounded access and return obligations.
/// The Linux publication supplies immutable source syntax and literal pins
/// only. No verification receipt, executable target or native ABI is reused.
pub fn check_validator_member(
    member: SourceTarget,
    original: &Package,
    original_version: &str,
    interface: &str,
    providers: &Package,
    provider_version: &str,
) -> Result<Value> {
    let (_, os) = member.pair();
    if !crate::source_member("", os) || original.manifest != providers.manifest {
        return Err(invalid("incompatible validator source member or edition"));
    }
    exact_contract(original)?;
    exact_contract(providers)?;
    let origin = Publication::new(original, original_version)?;
    let selected = Publication::for_target(providers, provider_version, Some(member))?;
    let root = origin.select(interface)?;
    let contract = &root.provided_contract_hash;
    let text = root
        .named_text
        .as_ref()
        .ok_or_else(|| invalid("missing ordinary validator source"))?;
    let signature = original.function_signature(&original.tables["functions"][&root.impl_hash])?;
    let envelope = ordinary_validator::wire_body(text, contract)?;
    if root.body_hash != ordinary_frame_body_hash()
        || serde_json::to_value(&envelope)? != root.canonical_body
    {
        return Err(invalid("changed ordinary validator replay"));
    }

    let vir = project_language(&envelope, &signature)?;
    let body = &envelope.body;
    let correspondence = vir.check_correspondence(body)?;
    let header = vir_prefix::header::project_header(body)?;
    let bounds = vir_prefix::header_bounds::generate(&header)?;
    let mut bodies = BTreeMap::new();
    let mut calls = Vec::new();
    let mut nested = None;
    for (pin, path) in vir.calls() {
        let (before, after, api) = provider(&origin, &selected, pin)?;
        let actual = if pin.impl_hash == portable_frame_layout() {
            // Both projections must match the full scan including its error
            // branch. They differ only by the checked pair of nested pins.
            let (portable, _) = layout(&before)?;
            layout_facts::checked_layout(&portable)?;
            let (current, edges) = layout(&after)?;
            layout_facts::checked_source_layout(&current, os)?;
            nested = Some(edges);
            current
        } else {
            leaf(&before, &after)?
        };
        calls.push(json!({"path":path,"literal":pin,"interface":api,
            "signature":after.function_signature_hash,"selected":after.impl_hash,
            "body":after.body_hash,"contract":after.provided_contract_hash}));
        bodies.insert(pin.impl_hash.clone(), (after.impl_hash, actual));
    }
    let [capacity, scan, stride, read] = [
        portable_frame_capacity(),
        portable_frame_layout(),
        portable_frame_stride(),
        portable_frame_signed_read(),
    ]
    .map(|id| bodies.get(id));
    let (Some(capacity), Some(scan), Some(stride), Some(read), Some(edges)) =
        (capacity, scan, stride, read, nested)
    else {
        return Err(invalid("incomplete validator call graph"));
    };
    if edges.iter().zip([stride, read]).any(|(call, target)| {
        call.impl_hash != target.0 || call.required_contract_hash != empty_length_contract()
    }) {
        return Err(invalid(
            "layout must select the validator's stride and reader",
        ));
    }
    let source = vir.check_member_source(os, [&capacity.1, &scan.1, &stride.1, &read.1])?;
    let transitions = transition::check(body)?;
    // Entry composition independently reconciles all four extent partitions,
    // both capacity assignments, five ordered sites and all ordinal offsets.
    let entry = vir.check_entry_composition(body, &source, &transitions)?;
    let reads = vir_prefix::header_bounds::check(body, &bounds, 9)?;
    let bindings = bodies
        .into_iter()
        .map(|(literal, (pin, _))| (literal, pin))
        .collect();
    let witness = control::render(&selected, member, body, bindings)?;
    let terms = serde_json::to_value(&vir)?;
    let subject = json!({
        "member":member.pair(), "edition":original.manifest.language_version,
        "registry":original.manifest.language_component_registry_digest,
        "origin":{"version":original_version,"interface":interface,"implementation":root.impl_hash,
            "signature":root.function_signature_hash,"contract":contract,"body":root.body_hash,
            "text_digest":identity("validator-named-input/v1",&serde_json::to_value(text)?)?},
        "providers":selected.provenance()?, "calls":calls, "layout_calls":edges,
        "vir_digest":identity("validator-source-terms/v1",&terms)?,
        "entry_narrowing":terms["entry_narrowing"], "obligations":terms["obligations"],
        "entry_bounds":bounds, "capacity":header.capacity,
    });
    let proof = json!({"correspondence":correspondence, "source":source,
        "entry":entry, "header_offsets":reads, "transitions":transitions});
    let query = identity("validator-member-source/v1", &subject)?;
    Ok(json!({"subject":subject,"proof":proof,"query_digest":query,
        "proof_digest":identity("validator-member-result/v1",&json!([query,proof]))?,
        "witness":witness, "source_digest":identity("validator-emitted-bytes/v1",&json!([query, witness.source]))?,
        "scope":"typed source only", "execution":"Unsupported"}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn ordinary_source_rejects_changed_entry_ordinal_and_providers() -> Result<()> {
        let package = crate::load(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/bootstrap_rust_compiller"),
            &[crate::CALLABLE_EFFECTS_LANGUAGE_VERSION],
            Default::default(),
        )?;
        let mut rows = package.tables["functions"].iter().filter(|(_, row)| {
            row["body_hash"] == ordinary_frame_body_hash()
                && row["arch"] == "x86_64"
                && row["os"] == "linux"
        });
        let (id, row) = rows.next().expect("maintained ordinary validator");
        assert!(rows.next().is_none());
        let root = SemanticFunction::from_row(id, row)?;
        let signature = package.function_signature(row)?;
        let body = ordinary_validator::wire_body(
            root.named_text.as_ref().unwrap(),
            &root.provided_contract_hash,
        )?;
        let vir = project_language(&body, &signature)?;
        vir.check_correspondence(&body.body)?;
        // A language projection never changes the native entry point.
        for target in [("", "c-lang"), ("", "rust-lang"), ("", "")] {
            assert!(
                ast::verification_ir::frame_validator::project(&body, &signature, target).is_err()
            );
        }
        for (path, replacement) in [
            ("0/initializer/operand/id", json!(1)),
            ("1/condition/right/value", json!("2147483648")),
            ("2/initializer/operand/id", json!(1)),
            ("3/initializer/arguments/0/value", json!("8")),
            ("4/initializer/arguments/1/value", json!("1285")),
            (
                "15/condition/left/reference/impl_hash",
                json!(portable_frame_signed_read()),
            ),
            ("23/body/1/condition/right/value", json!("2147483648")),
            ("23/body/2/initializer/operand/id", json!(2)),
            (
                "23/body/3/initializer/reference/required_contract_hash",
                json!("f".repeat(64)),
            ),
            ("23/body/6/initializer/arguments/1/id", json!(21)),
        ] {
            let mut changed = root.canonical_body.clone();
            let term = changed
                .pointer_mut(&format!("/body/statements/{path}"))
                .unwrap();
            assert_ne!(*term, replacement);
            *term = replacement;
            let altered: AstEnvelope = serde_json::from_value(changed)?;
            assert!(vir.check_correspondence(&altered.body).is_err(), "{path}");
            assert!(project_language(&altered, &signature).is_err(), "{path}");
        }
        Ok(())
    }
}

/// Render the checked local member body with the exact source pins it stores.
/// Reconstruct the schema's names only for renderer aliases, after proving
/// that every selected implementation is the one bound by this publication.
pub fn lower_validator_member(
    member: SourceTarget,
    root: &Package,
    version: &str,
    interface: &str,
) -> Result<Witness> {
    use crate::named_function_text::validator_member;
    let caller = Publication::for_target(root, version, Some(member))?;
    let function = caller.select(interface)?;
    if (function.arch.as_str(), function.os.as_str()) != member.pair()
        || function.provided_contract_hash != empty_length_contract()
        || function.named_text.is_none()
    {
        return Err(invalid("expected a named member validator"));
    }
    let envelope: ast::AstEnvelope = serde_json::from_value(function.canonical_body)?;
    let reference = validator_member::reference(&envelope.body, &function.os)?;
    let mut selected = BTreeMap::new();
    for ((_, literal), pin) in ast::verification_ir::frame_validator::entry_composition::call_schema()
        .into_iter()
        .zip(validator_member::pins(&function.os)?)
    {
        caller.check_local(pin, false)?;
        selected.insert(literal.into(), pin.into());
    }
    control::render(&caller, member, &reference.body, selected)
}
