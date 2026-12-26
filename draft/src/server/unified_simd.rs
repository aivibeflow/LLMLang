//! Ordinary named ADR-049 operations. Keep the same target restrictions on replay.
pub(super) mod lanes;
pub(super) mod forward;
use super::{changes, native, validation, Package, Result};
use llmlang_spg::{
    named_function_text::{simd, NamedFunctionText},
    FunctionSignature,
};
use serde_json::Value;

pub(super) fn source(row: &Value) -> Option<&str> {
    let named = &row["named_text"];
    let text = named["text"].as_str()?;
    (row["canonical_body"].is_object()
        && (forward::reference(row).is_some() || simd::recognizes(named["scalar_signature"].as_str()?, text)))
    .then_some(text)
}

pub(super) fn author(
    package: &Package,
    sig: &FunctionSignature,
    source: &str,
    provided: &str,
    target: native::Target<'_>,
) -> Result<(NamedFunctionText, Value)> {
    if target != native::LINUX_X86_64
        || !llmlang_spg::supports_simd(&package.manifest.language_version)
    {
        return Err(validation("SIMD requires Linux x86-64 SIMD profile"));
    }
    if llmlang_spg::named_function_text::instruction::recognizes(source) {
        changes::check_exact_function_contract(package,provided)?;
        return forward::project(package,sig,source,provided);
    }
    let empty = changes::contract_identity(
        &package.manifest,
        "function",
        &Value::Null,
        std::iter::empty(),
    )?;
    let (named, envelope) = NamedFunctionText::from_simd(sig, source).map_err(validation)?;
    if provided != empty && !lanes::matches_contract(package, &sig.typed, &envelope.body, provided)?
    {
        return Err(validation(
            "SIMD requires the matching lane contract or the empty contract",
        ));
    }
    changes::check_exact_function_contract(package, provided)?;
    Ok((named, serde_json::to_value(envelope)?))
}

pub(super) fn check(package: &Package, row: &Value) -> Result<()> {
    let sig = package.function_signature(row).map_err(validation)?;
    let scope = llmlang_spg::target_scope(row).map_err(validation)?;
    let (named, ast) = author(
        package,
        &sig,
        source(row).ok_or_else(|| validation("missing SIMD source"))?,
        row["provided_contract_hash"]
            .as_str()
            .ok_or_else(|| validation("missing SIMD contract"))?,
        scope,
    )?;
    if ast != row["canonical_body"] || serde_json::to_value(named)? != row["named_text"] {
        return Err(validation("SIMD source and typed body disagree"));
    }
    Ok(())
}

/// These block instructions have exactly one implementation for the given
/// prototype and target. Reconstruct the content addresses from the
/// corresponding typed bodies, never from a mutable interface selection.
pub(super) fn references(package: &Package, row: &Value) -> Result<Value> {
    check(package, row)?;
    if let Some(reference) = forward::reference(row) {
        return Ok(serde_json::json!({"package_call":reference}));
    }
    let text = source(row).unwrap();
    let mut references = Vec::new();
    let scope = if text.contains("builtin::simd_") { "builtin" } else { "libm" };
    for (suffix, shape) in [("i32x4", "I32,4"), ("u8x16", "U8,16"), ("i16x8", "I16,8")] {
        for operation in ["load", "store", "add_sat"] {
            let store = operation == "store";
            let saturating = operation == "add_sat";
            let name = format!("{scope}::simd_{operation}_{suffix}(");
            if !text.contains(&name) {
                continue;
            }
            let prototype = if saturating {
                format!("(a: Vector<{shape}>, b: Vector<{shape}>) -> Vector<{shape}>")
            } else if store {
                format!("(destination: WriteBlock<{shape}>, value: Vector<{shape}>) -> Unit")
            } else {
                format!("(source: ReadBlock<{shape}>) -> Vector<{shape}>")
            };
            let signature = llmlang_spg::parse_function_signature(&package.manifest, &prototype)
                .map_err(validation)?;
            let (named, body) = if saturating {
                // Reconstruct the existing package call. Never authorize
                // assembly, synthesize a lane theorem or select a fallback.
                let (named, body) = forward::project(
                    package,
                    &signature,
                    &format!("{{ builtin::simd_add_sat_{suffix}(a, b) }}"),
                    row["provided_contract_hash"].as_str().unwrap_or_default(),
                )?;
                (named, serde_json::from_value(body)?)
            } else if store {
                NamedFunctionText::from_unit_simd_store(
                    &package.manifest.language_version,
                    &signature,
                    "{ *destination = vector_to_array(value); }",
                ).map_err(validation)?
            } else {
                NamedFunctionText::from_simd(&signature, "{ vector_from_array(*source) }")
                    .map_err(validation)?
            };
            let (hash, _) = package.tables["function_signatures"]
                .iter()
                .find(|(_, s)| s["function_signature_content"] == prototype)
                .ok_or_else(|| validation("missing exact SIMD block signature"))?;
            // Bind the source spelling to exactly one local interface. Its
            // requirement may be the original empty contract or the exact
            // lane relation. Never use a mutable provider to infer a pin.
            let interface_name = format!("{scope}.simd_{operation}_{suffix}");
            let mut candidates = package.tables["interfaces"]
                .iter()
                .filter(|(_, item)| item["name"] == interface_name);
            let (key, item) = candidates
                .next()
                .ok_or_else(|| validation(format!("missing {interface_name}")))?;
            let interface = llmlang_spg::semantic_identity::UnifiedInterface::from_row(key, item)
                .map_err(validation)?;
            let required = &interface.public_contract_hash;
            if candidates.next().is_some()
                || &interface.function_signature_hash != hash
                || (row["provided_contract_hash"] != *required
                    && !lanes::matches_contract(package, &signature.typed, &body.body, required)?)
            {
                return Err(validation(format!(
                    "invalid exact {interface_name} requirement"
                )));
            }
            let (arch, os) = native::LINUX_X86_64;
            let mut function = llmlang_spg::semantic_identity::SemanticFunction::new(
                hash,
                serde_json::to_value(body)?,
                required,
                arch,
                os,
            )
            .map_err(validation)?;
            function.named_text = Some(named);
            let pin = &function.impl_hash;
            if package.tables["functions"].get(pin) != Some(&function.to_row().map_err(validation)?)
            {
                return Err(validation("missing exact SIMD block implementation"));
            }
            references.push(
                serde_json::json!({"callee_impl_hash":pin,"required_contract_hash":required}),
            );
        }
    }
    Ok(Value::Array(references))
}

/// The Linux x86-64 Rust runtime names its 64-bit index alias Usize.
/// Translate only the closed lane selectors after exact operation replay.
pub(super) fn runtime_source(checked: &str) -> String {
    checked.replace(" as USize]", " as Usize]")
}

/// Select platform calls through the owning interface catalog. Verify both
/// exact implementations again after selection, before any native lowering.
pub(super) fn selected(
    owner: &str,
    package: &Package,
    row: &Value,
    bindings: &native::CallBindings,
) -> Result<std::collections::BTreeSet<super::obligations::ResolvedCall>> {
    let mut expected = std::collections::BTreeSet::new();
    super::obligations::collect_pins(&references(package, row)?, &mut expected);
    let mut projected = row.clone();
    projected["canonical_body"] = Value::String(runtime_source(source(row).unwrap()));
    let calls = native::resolved_calls(owner, package, &projected, bindings)?;
    if let Some(reference) = forward::reference(row) {
        forward::select(package, reference, &calls)?;
        return Ok(calls);
    }
    if calls.len() != expected.len()
        || calls.iter().any(|call| {
            let mut direct = call.clone();
            direct.binding.take().is_none_or(|b| {
                (b.binding_arch.as_str(), b.binding_os.as_str()) != native::LINUX_X86_64
                    || (b.target_arch.as_str(), b.target_os.as_str()) != native::LINUX_X86_64
            }) || !expected.remove(&direct)
        })
    {
        return Err(validation(
            "SIMD dispatch requires exact Linux x86-64 block bindings",
        ));
    }
    Ok(calls)
}

#[test]
fn named_simd_matches_independent_archive_readers() -> Result<()> {
    use super::{
        libm_crc32c_archive, libm_extrq_archive, native_projection::PACKAGES, simd_projection,
        Server,
    };
    let package = Server::load_snapshot(&std::path::Path::new(PACKAGES).join("libm"))?
        .0
        .package();
    let mut pairs = simd_projection::compare(&package)?;
    pairs.extend(libm_crc32c_archive::compare(&package)?);
    pairs.extend(libm_extrq_archive::compare(&package)?);
    assert_eq!(pairs.len(), 21);
    for (key, (historical, parsed)) in pairs {
        let row = &package.tables["functions"][&key];
        let signature = package.function_signature(row).map_err(validation)?;
        let text = row["canonical_body"].as_str().unwrap();
        let (_, active) = if signature.typed["result"] == "Unit" {
            NamedFunctionText::from_unit_simd_store(
                &package.manifest.language_version,
                &signature,
                text,
            )
        } else {
            let active = super::size_spelling::restamp_source(text)?;
            if active != text {
                assert!(NamedFunctionText::from_simd(&signature, text).is_err());
                for wrong in ["Usize", "U64", "UWord", "ISize", "usize"] {
                    let bad = active.replacen("as USize", &format!("as {wrong}"), 1);
                    assert!(NamedFunctionText::from_simd(&signature, &bad).is_err());
                }
            }
            NamedFunctionText::from_simd(&signature, &active)
        }
        .map_err(validation)?;
        assert_eq!(historical, parsed);
        assert_eq!(
            active.body.body_hash().map_err(validation)?,
            historical,
            "{key}"
        );
    }
    Ok(())
}
