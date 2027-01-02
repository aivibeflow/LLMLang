//! Ordinary floating bodies retain canonical named source. Cross-check the
//! verifier's independent reader against the typed projection before use.
use super::{
    builtin,
    float_verification::{self, Reader, Tail},
};
use crate::{validation, Package, Result};
use llmlang_spg::{
    canonical_ast::{self, DirectCall, FloatCallCatalog, FloatPackageCatalog, PackageCall},
    named_function_text::{floating, NamedFunctionText, ScalarReference},
    FunctionSignature,
};
use serde_json::{json, Value};
use std::collections::BTreeSet;

mod imports;
pub(super) use imports::{bind_native_call, prove_call, select_imports};

pub(super) fn source(row: &Value) -> Option<&str> {
    let text = &row["named_text"];
    if row["canonical_body"].is_object() && floating::recognizes(text["scalar_signature"].as_str()?)
    {
        text["text"].as_str()
    } else {
        None
    }
}

pub(super) fn author(
    package: &Package,
    parsed: &FunctionSignature,
    source: &str,
    provided: &str,
    target: (&str, &str),
) -> Result<(NamedFunctionText, Value)> {
    project(package, parsed, source, provided, target, None)
}

// A linked view may contain additional interfaces and imports. Replaying
// retained source uses exactly the references of its semantic body. The
// owner catalog independently resolves them against its own import slots.
fn project(
    package: &Package,
    parsed: &FunctionSignature,
    source: &str,
    provided: &str,
    target: (&str, &str),
    retained: Option<&BTreeSet<PackageCall>>,
) -> Result<(NamedFunctionText, Value)> {
    let sig =
        floating::signature(parsed).ok_or_else(|| validation("invalid floating signature"))?;
    let syntax = syn::parse_str::<syn::Block>(source).map_err(validation)?;
    let mut ir = float_verification::block(&syntax, Tail::Function, Reader::ProofFragment)
        .ok_or_else(|| validation("unsupported floating proof expression"))?;
    let hardware = builtin::uses_cpu_supports(source) || builtin::uses_register_asm(source);
    if hardware
        && (target != ("x86_64", "linux")
            || !llmlang_spg::supports_simd(&package.manifest.language_version)
            || !float_verification::has_f16c_operations(source))
    {
        return Err(validation(
            "F16C requires x86_64 Linux SIMD profile and feature query",
        ));
    }
    fn guarded(ir: &Value) -> bool {
        ir.as_array().is_some_and(|items| {
            items.first() == Some(&json!("guarded_float")) || items.iter().any(guarded)
        })
    }
    if guarded(&ir)
        && !package.tables["contract_rules"].values().any(|r| {
            r["contract_hash"] == provided
                && r["kind"] == "ensures"
                && r["check_boundary"].is_null()
        })
    {
        return Err(validation(
            "guarded float operations require a body proof contract",
        ));
    }
    // Resolve only calls in this body. A named reference cannot authorize
    // its own signature, target scope or required contract on replay.
    fn resolve(
        package: &Package,
        ir: &mut Value,
        catalog: &mut FloatCallCatalog,
        packages: &mut FloatPackageCatalog,
        retained: Option<&BTreeSet<PackageCall>>,
    ) -> Result<()> {
        let Some(items) = ir.as_array_mut() else {
            return Ok(());
        };
        // The conversion projector must still see the named truncation
        // argument. Resolve both pins here, leaving their spelling in the IR.
        let path = match items.as_slice() {
            [tag, name, _, _] if tag == "call" => name.as_str().filter(|n| n.contains("::")),
            _ => None,
        };
        if let Some(path) = path {
            let reference = match retained {
                Some(refs) => refs
                    .iter()
                    .find(|r| r.qualified_interface.replace('.', "::") == path)
                    .cloned(),
                None => super::changes::qualified_package_requirement(package, path, || {
                    validation(format!("missing retained floating interface {path}"))
                })?
                .map(|(reference, _)| reference),
            };
            if let Some(reference) = reference {
                let row = package.tables["interfaces"]
                    .get(&reference.required_interface_hash)
                    .ok_or_else(|| validation("missing floating interface"))?;
                if row["name"] != reference.qualified_interface
                    || row["public_contract_hash"] != reference.required_contract_hash
                    || row["function_signature_hash"] != reference.function_signature_hash
                {
                    return Err(validation(
                        "floating call differs from the retained interface",
                    ));
                }
                let signature = package.function_signature(row).map_err(validation)?;
                let prototype = floating::signature(&signature)
                    .ok_or_else(|| validation("expected a floating interface"))?;
                super::changes::check_exact_function_contract(
                    package,
                    &reference.required_contract_hash,
                )?;
                packages.insert(path.into(), (reference, prototype));
                for item in items {
                    resolve(package, item, catalog, packages, retained)?;
                }
                return Ok(());
            }
        }
        let local = path.map(|name| local_binding(package, name)).transpose()?;
        if let (Some(name), Some(reference)) = (path, &local) {
            catalog.locals.insert(name.to_owned(), reference.clone());
        }
        let resolved = match items.as_slice() {
            [tag, pin, required, args, _] if tag == "direct_call" => Some((
                pin.as_str()
                    .ok_or_else(|| validation("missing float implementation"))?,
                required
                    .as_str()
                    .ok_or_else(|| validation("missing float contract"))?,
                args,
            )),
            [tag, _, args, _] if tag == "call" => local.as_ref().map(|pin| {
                (
                    pin.impl_hash.as_str(),
                    pin.required_contract_hash.as_str(),
                    args,
                )
            }),
            _ => None,
        };
        if let Some((key, contract, args)) = resolved {
            // Only named portable calls may select a public contract that
            // differs from the implementation's provided contract.
            let row = package.tables["functions"]
                .get(key)
                .filter(|row| {
                    self::source(row).is_some()
                        && row["arch"] == ""
                        && row["os"] == ""
                        && (local.is_some() || row["provided_contract_hash"] == contract)
                })
                .ok_or_else(|| validation("unresolved exact float call"))?;
            super::changes::check_exact_function_contract(package, contract)?;
            // Apply the same ADR-047 gate as native resolution, including
            // conversions defined outside libm and both sides of refinement.
            let provided = row["provided_contract_hash"]
                .as_str()
                .ok_or_else(|| validation("missing provided float contract"))?;
            if float_verification::integral_conversion(package, row, contract)?.is_some()
                || provided != contract
                    && float_verification::integral_conversion(package, row, provided)?.is_some()
            {
                let Some([argument]) = args.as_array().map(Vec::as_slice) else {
                    return Err(validation("invalid F80 conversion arguments"));
                };
                let (name, _) = canonical_ast::f80_trunc_operand(argument).map_err(validation)?;
                let trunc = local_binding(package, name)?;
                check_truncation(package, &trunc.impl_hash, &trunc.required_contract_hash)?;
                catalog
                    .integral
                    .insert((key.to_owned(), contract.to_owned()));
            }
            let signature = package.function_signature(row).map_err(validation)?;
            let sig = floating::signature(&signature)
                .ok_or_else(|| validation("invalid float callee signature"))?;
            catalog
                .signatures
                .insert((key.to_owned(), contract.to_owned()), sig);
        }
        for item in items {
            resolve(package, item, catalog, packages, retained)?;
        }
        Ok(())
    }
    let mut catalog = FloatCallCatalog::new();
    let mut packages = FloatPackageCatalog::new();
    resolve(package, &mut ir, &mut catalog, &mut packages, retained)?;
    if !packages.is_empty() && target != super::native::LINUX_X86_64 {
        return Err(validation(
            "named floating dependency proofs require Linux x86-64",
        ));
    }
    let (text, ast) =
        NamedFunctionText::from_floating_with_packages(parsed, &syntax, &catalog, &packages)
            .map_err(validation)?;
    let params = parsed.typed["parameters"]
        .as_array()
        .ok_or_else(|| validation("missing float parameters"))?
        .iter()
        .zip(sig.parameters)
        .map(|(p, t)| {
            p["name"]
                .as_str()
                .map(|name| (name.to_owned(), t))
                .ok_or_else(|| validation("missing float parameter name"))
        })
        .collect::<Result<Vec<_>>>()?;
    if canonical_ast::project_float_ir_with_packages(&params, sig.result, &ir, &catalog, &packages)
        .map_err(validation)?
        != ast.body
    {
        return Err(validation(
            "floating proof projection differs from named source",
        ));
    }
    Ok((text, serde_json::to_value(ast)?))
}

pub(super) fn references(package: &Package, row: &Value) -> Result<Value> {
    let parsed = package.function_signature(row).map_err(validation)?;
    let retained = package_calls(row)?;
    let (text, ast) = project(
        package,
        &parsed,
        source(row).ok_or_else(|| validation("missing named float body"))?,
        row["provided_contract_hash"].as_str().unwrap_or_default(),
        (
            row["arch"].as_str().unwrap_or_default(),
            row["os"].as_str().unwrap_or_default(),
        ),
        Some(&retained),
    )?;
    if row["canonical_body"] != ast || row["named_text"] != serde_json::to_value(&text)? {
        let stored: NamedFunctionText =
            serde_json::from_value(row["named_text"].clone()).map_err(validation)?;
        let retained = stored.local_float_calls().map_err(validation)?;
        for (name, pin) in text.local_float_calls().map_err(validation)? {
            if retained.get(&name) != Some(&pin) {
                let provider = &package.tables["functions"][&pin.impl_hash];
                return Err(binding_error(
                    &name,
                    provider["named_text"]["scalar_signature"]
                        .as_str()
                        .is_some_and(|s| s.contains("F80")),
                ));
            }
        }
        return Err(validation(
            "floating projection differs from stored function",
        ));
    }
    let mut pins = Vec::with_capacity(text.scalar_references.len());
    for entry in text.scalar_references {
        let reference = match entry {
            ScalarReference::FloatDirect { reference, .. } => reference,
            ScalarReference::FloatPackage { reference, .. } if retained.contains(&reference) => {
                pins.push(json!({"package_call":reference}));
                continue;
            }
            _ => return Err(validation("invalid floating call")),
        };
        pins.push(json!({"callee_impl_hash":reference.impl_hash,"required_contract_hash":reference.required_contract_hash}));
    }
    Ok(Value::Array(pins))
}

// Named calls also require catalog selection for proof and native emission.
pub(super) fn uses_named_calls(row: &Value) -> bool {
    // A positional forwarder carries its sole call in package_references.
    // Its floating signature does not make the path a local scalar call.
    if super::unified_simd::forward::reference(row).is_some() {
        return false;
    }
    source(row).is_some_and(|s| {
        has_imports(row)
            || s.contains("::")
                && !serde_json::from_value::<NamedFunctionText>(row["named_text"].clone())
                    .map_err(validation)
                    .and_then(|text| text.local_float_calls().map_err(validation))
                    .is_ok_and(|paths| paths.is_empty())
    })
}

pub(super) fn has_imports(row: &Value) -> bool {
    row["named_text"]["scalar_references"]
        .as_array()
        .is_some_and(|refs| refs.iter().any(|r| r["kind"] == "float_package"))
}

fn package_calls(row: &Value) -> Result<BTreeSet<PackageCall>> {
    let mut calls = BTreeSet::new();
    for entry in row["named_text"]["scalar_references"]
        .as_array()
        .into_iter()
        .flatten()
    {
        if entry["kind"] == "float_package" {
            let call: PackageCall =
                serde_json::from_value(entry["reference"].clone()).map_err(validation)?;
            call.validate().map_err(validation)?;
            calls.insert(call);
        }
    }
    Ok(calls)
}

fn binding_error(path: &str, f80: bool) -> crate::ServerError {
    let kind = if f80 { "F80" } else { "float" };
    validation(format!("wrong portable {kind} binding for {path}"))
}

fn local_binding(package: &Package, path: &str) -> Result<DirectCall> {
    let (api, interface) = super::changes::local_interface(package, path)?
        .ok_or_else(|| validation(format!("unresolved local floating call {path}")))?;
    let signature = package.function_signature(interface).map_err(validation)?;
    let sig =
        floating::signature(&signature).ok_or_else(|| validation("expected floating interface"))?;
    let bad = || {
        binding_error(
            path,
            sig.parameters.contains(&canonical_ast::BodyType::Float(
                canonical_ast::FloatType::F80,
            )),
        )
    };
    let mut bindings = package.tables["bindings"]
        .values()
        .filter(|b| b["interface_hash"] == api.as_str());
    let binding = bindings.next().ok_or_else(bad)?;
    let pin = binding["impl_hash"].as_str().ok_or_else(bad)?;
    let provider = package.tables["functions"].get(pin).ok_or_else(bad)?;
    if bindings.next().is_some()
        || binding["arch"] != ""
        || binding["os"] != ""
        || provider["impl_hash"] != pin
        || provider["arch"] != ""
        || provider["os"] != ""
        || provider["function_signature_hash"] != interface["function_signature_hash"]
        || source(provider).is_none()
    {
        return Err(bad());
    }
    Ok(DirectCall {
        impl_hash: pin.into(),
        required_contract_hash: interface["public_contract_hash"]
            .as_str()
            .ok_or_else(bad)?
            .into(),
    })
}

// The proof and native readers must use the very same selected binding,
// even for a replacement with an identical ABI and public contract.
pub(super) fn check_catalog(
    row: &Value,
    catalog: &super::native::Catalog,
    functions: &llmlang_spg::Rows,
) -> Result<()> {
    let text: NamedFunctionText =
        serde_json::from_value(row["named_text"].clone()).map_err(validation)?;
    for (path, reference) in text.local_float_calls().map_err(validation)? {
        let pin = &reference.impl_hash;
        let provider = functions
            .get(pin)
            .ok_or_else(|| validation("missing portable float provider"))?;
        let f80 = provider["named_text"]["scalar_signature"]
            .as_str()
            .is_some_and(|s| s.contains("F80"));
        let bad = || binding_error(&path, f80);
        let name = super::changes::selected_local_name(catalog, &path).map_err(|_| bad())?;
        let binding = &catalog[name];
        let targets = &binding.implementations;
        if targets.len() != 1
            || targets
                .get("")
                .is_none_or(|os| os.len() != 1 || os.get("") != Some(pin))
            || binding.pin.required_contract_hash != reference.required_contract_hash
            || llmlang_spg::target_scope(provider).map_err(validation)? != ("", "")
        {
            return Err(bad());
        }
    }
    Ok(())
}

#[cfg(test)]
pub(super) fn conversion_call(name: &str) -> Option<&'static [String; 2]> {
    use std::{collections::BTreeMap, sync::LazyLock};
    static PINS: LazyLock<BTreeMap<String, [String; 2]>> = LazyLock::new(|| {
        serde_json::from_str(include_str!("../library/named_function_text/f80_pins.json")).unwrap()
    });
    PINS.get(name)
}

pub(super) fn selected(
    owner: &str,
    package: &Package,
    row: &Value,
    bindings: &super::native::CallBindings,
) -> Result<std::collections::BTreeSet<super::obligations::ResolvedCall>> {
    let text = source(row).ok_or_else(|| validation("missing conversion source"))?;
    let mut projected = row.clone();
    projected["canonical_body"] = json!(text);
    super::native::resolved_calls(owner, package, &projected, bindings)
}

pub(super) fn check_truncation(
    package: &Package,
    implementation: &str,
    required: &str,
) -> Result<()> {
    let bad = || validation(canonical_ast::EXPLICIT_F80_TRUNCATION);
    let row = package.tables["functions"]
        .get(implementation)
        .ok_or_else(bad)?;
    let signature = package.function_signature(row).map_err(validation)?.typed;
    let Some([parameter]) = signature["parameters"].as_array().map(Vec::as_slice) else {
        return Err(bad());
    };
    let name = parameter["name"].as_str().ok_or_else(bad)?;
    let ensures = package.tables["contract_rules"]
        .values()
        .filter_map(|rule| {
            (rule["contract_hash"] == required
                && rule["kind"] == "ensures"
                && rule["check_boundary"].is_null())
            .then(|| rule["predicate"].as_str())
            .flatten()
        });
    if parameter["type"] != "F80"
        || signature["result"] != "F80"
        || !super::floating_predicate::guarantees_f80_truncation(name, ensures)
    {
        return Err(bad());
    }
    Ok(())
}

#[test]
fn renamed_local_paths_require_the_selected_exact_pin_and_contract() {
    use super::native::{Catalog, InterfaceBinding, InterfacePin};
    use std::collections::BTreeMap;
    let signature = FunctionSignature {
        typed: json!({"parameters":[{"name":"x","type":"F32"}],"result":"F32"}),
    };
    let mut calls = FloatCallCatalog::new();
    let mut catalog = Catalog::new();
    let mut functions = llmlang_spg::Rows::new();
    for (name, byte) in [("outer", "fe"), ("inner", "ab")] {
        let pin = byte.repeat(32);
        let required = "cd".repeat(32);
        let path = format!("numbers::{name}");
        calls.signatures.insert(
            (pin.clone(), required.clone()),
            floating::signature(&signature).unwrap(),
        );
        calls.locals.insert(
            path,
            DirectCall {
                impl_hash: pin.clone(),
                required_contract_hash: required.clone(),
            },
        );
        functions.insert(pin.clone(), json!({"arch":"","os":""}));
        let name = format!("numbers.{name}");
        catalog.insert(
            name.clone(),
            InterfaceBinding {
                associated: false,
                version: String::new(),
                pin: InterfacePin {
                    name,
                    version_hash: "aa".repeat(32),
                    interface_hash: "bb".repeat(32),
                    required_contract_hash: required,
                },
                implementations: BTreeMap::from([(
                    String::new(),
                    BTreeMap::from([(String::new(), pin)]),
                )]),
            },
        );
    }
    let syntax = syn::parse_str("{ numbers::outer(numbers::inner(x)) }").unwrap();
    let (text, _) = NamedFunctionText::from_floating(&signature, &syntax, &calls).unwrap();
    assert_eq!(text.local_float_calls().unwrap(), calls.locals);
    let row = json!({"named_text":text});
    check_catalog(&row, &catalog, &functions).unwrap();
    let mut changed = row.clone();
    changed["named_text"]["text"] = json!("{ numbers::inner(numbers::outer(x)) }");
    assert!(check_catalog(&changed, &catalog, &functions).is_err());
    let mut stale = catalog.clone();
    stale
        .get_mut("numbers.inner")
        .unwrap()
        .pin
        .required_contract_hash = "dd".repeat(32);
    assert!(check_catalog(&row, &stale, &functions).is_err());
    let targets = &mut catalog.get_mut("numbers.outer").unwrap().implementations;
    targets.insert(
        "x86_64".into(),
        BTreeMap::from([("linux".into(), "fe".repeat(32))]),
    );
    assert!(check_catalog(&row, &catalog, &functions).is_err());
}
