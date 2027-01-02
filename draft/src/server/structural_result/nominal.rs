//! Closed, Copy enum leaf operations with scalar-only contracts.
use super::{
    changes, native, native_constant, validation, FunctionSignature, NamedFunctionText, Package,
    Result,
};
use llmlang_spg::{
    constant::{Declaration, Variant},
    named_function_text::nominal::{self, Arm, Body, Leaf, Operation, Payload},
    structure::CopyPolicy,
};
use serde_json::{json, Value};

use crate::{decimal_write, obligations::ResolvedCall};
use llmlang_spg::{
    canonical_ast::{DirectCall, PackageCall},
    named_function_text::record_call::Reference,
};
use std::collections::BTreeMap;
type Declarations = BTreeMap<String, Vec<Variant>>;

/// Resolve owner-local paths before linking. Once providers have been
/// merged, replay only the selected source requirement from the row.
pub(crate) enum CallScope<'a> {
    Owner(&'a str),
    Reopen(&'a Value),
}

pub(crate) fn project(
    package: &Package,
    scope: CallScope<'_>,
    sig: &FunctionSignature,
    provided: &str,
    source: &str,
    target: (&str, &str),
) -> Result<(NamedFunctionText, Body, Declarations)> {
    if target != native::LINUX_X86_64
        || package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION
    {
        return Err(validation("unsupported nominal enum edition or target"));
    }
    changes::check_exact_function_contract(package, provided)?;
    let rules = package.tables["contract_rules"]
        .values()
        .filter(|r| r["contract_hash"] == provided)
        .collect::<Vec<_>>();
    super::proof::check_clauses(&sig.typed, &rules)?;
    let (text, body) = nominal::project(&sig.typed, source, |name| {
        let required = match scope {
            CallScope::Owner(owner) => changes::qualified_call_reference(package, owner, name).ok()?,
            CallScope::Reopen(row) => {
                let required = external(row).ok()?;
                if let Some(reference) = &required {
                    changes::pinned_native_import(package, &reference.package_slot).ok()?;
                    changes::exact_package_requirement_admission(package)(reference).ok()?;
                }
                required
            }
        };
        if let Some(reference) = required {
            return Some(Reference::Package(reference));
        }
        let provider = changes::named_local_provider(package, name, provided).ok()?;
        Some(Reference::Direct(DirectCall {
            impl_hash: provider["impl_hash"].as_str()?.into(),
            required_contract_hash: provided.into(),
        }))
    })
    .map_err(validation)?;
    let mut declarations = Declarations::new();
    for pin in body
        .parameters
        .iter()
        .chain([&body.result])
        .filter_map(|t| t["constant_hash"].as_str())
    {
        if declarations.contains_key(pin) {
            continue;
        }
        let Declaration::Enum {
            variants,
            copy_policy: CopyPolicy::Copyable,
        } = native_constant::declaration(package, pin)?
        else {
            return Err(validation("expected a Copyable closed enum"));
        };
        llmlang_spg::structure::variant_layout(&variants).map_err(validation)?;
        declarations.insert(pin.into(), variants);
    }
    body.check(&declarations).map_err(validation)?;
    if let Operation::Forward {
        slots, reference, ..
    } = &body.operation
    {
        let provider = &package.tables["functions"][&reference.impl_hash];
        // Only a selected closed match may receive a forwarded tuple.
        let node = &provider["canonical_body"]["body"];
        if node["kind"] != nominal::KIND
            || !node["operation"]["match"].is_object()
            || provider["named_text"]["scalar_references"]
                .as_array()
                .is_some_and(|a| !a.is_empty())
        {
            return Err(validation("expected a closed nominal match provider"));
        }
        let callee = package
            .function_signature(provider)
            .map_err(validation)?
            .typed;
        let params = callee["parameters"].as_array().ok_or_else(bad)?;
        if callee["result"] != body.result
            || params.len() != slots.len()
            || params
                .iter()
                .zip(slots)
                .any(|(p, i)| p["type"] != body.parameters[*i])
        {
            return Err(validation("wrong ordered nominal argument types"));
        }
    }
    if let Operation::Package {
        slots, reference, ..
    } = &body.operation
    {
        let interface = &package.tables["interfaces"][&reference.required_interface_hash];
        let callee = package
            .function_signature(interface)
            .map_err(validation)?
            .typed;
        let params = callee["parameters"].as_array().ok_or_else(bad)?;
        if !nominal::covers(&callee)
            || callee["result"] != body.result
            || params.len() != slots.len()
            || params
                .iter()
                .zip(slots)
                .any(|(p, i)| p["type"] != body.parameters[*i])
        {
            return Err(validation("wrong ordered nominal package argument types"));
        }
        visible_signature(package, &callee, &reference.required_contract_hash)?;
    }
    Ok((text, body, declarations))
}
pub(crate) fn checked(package: &Package, row: &Value) -> Result<(Body, Declarations)> {
    let sig = package.function_signature(row).map_err(validation)?;
    let (text, body, variants) = project(
        package,
        CallScope::Reopen(row),
        &sig,
        row["provided_contract_hash"].as_str().ok_or_else(bad)?,
        row["named_text"]["text"].as_str().ok_or_else(bad)?,
        llmlang_spg::target_scope(row).map_err(validation)?,
    )?;
    if serde_json::to_value(text)? != row["named_text"]
        || body.ast().map_err(validation)? != row["canonical_body"]
    {
        return Err(bad());
    }
    Ok((body, variants))
}
fn bad() -> crate::ServerError {
    validation("invalid nominal enum projection")
}

pub(crate) fn check_declaration(package: &Package, owner: &str, row: &Value) -> Result<()> {
    let required = external(row)?;
    let Some(name) = required.as_ref().map(|reference| reference.qualified_interface.as_str())
        .or_else(|| row["canonical_body"]["body"]["operation"]["forward"]["name"].as_str())
    else {
        return Ok(());
    };
    if changes::qualified_call_reference(package, owner, name)? != required {
        return Err(validation("changed nominal call requirement"));
    }
    Ok(())
}

pub(crate) fn external(row: &Value) -> Result<Option<PackageCall>> {
    let body = &row["canonical_body"]["body"];
    let node = &body["operation"]["package"];
    if body["kind"] == nominal::KIND && node["kind"] == "package_call" {
        return Ok(Some(serde_json::from_value(node["reference"].clone())?));
    }
    Ok(None)
}

// Only source-visible scalar positions can occur in the retained contract.
// The aggregate argument permutation is validated before this projection.
pub(crate) fn visible_signature(package: &Package, sig: &Value, pin: &str) -> Result<Value> {
    changes::check_exact_function_contract(package, pin)?;
    let rules = package.tables["contract_rules"]
        .values()
        .filter(|r| r["contract_hash"] == pin)
        .collect::<Vec<_>>();
    super::proof::check_clauses(sig, &rules)?;
    let params = sig["parameters"]
        .as_array()
        .ok_or_else(bad)?
        .iter()
        .filter_map(|p| nominal::scalar(&p["type"]).map(|t| json!([p["name"], t])))
        .collect::<Vec<_>>();
    Ok(json!({"params":params,"result":nominal::scalar(&sig["result"]).ok_or_else(bad)?}))
}

pub(crate) fn forwarding(row: &Value) -> bool {
    let node = &row["canonical_body"]["body"];
    node["kind"] == nominal::KIND && node["operation"]["forward"].is_object()
}

pub(crate) fn select(
    package: &Package,
    row: &Value,
    bindings: &native::CallBindings,
) -> Result<Vec<ResolvedCall>> {
    let (body, _) = checked(package, row)?;
    if let Operation::Package { reference, .. } = &body.operation {
        let key = (
            row["impl_hash"].as_str().ok_or_else(bad)?.to_owned(),
            reference.clone(),
        );
        let pin = bindings.package_links.get(&key).ok_or_else(bad)?;
        let binding = bindings.dependent_bindings.get(&key).ok_or_else(bad)?;
        if (binding.target_arch.as_str(), binding.target_os.as_str()) != native::LINUX_X86_64
            || (binding.binding_arch.as_str(), binding.binding_os.as_str()) != native::LINUX_X86_64
            || binding.provider_inputs_hash.is_none()
        {
            return Err(validation("changed nominal package binding"));
        }
        selected_provider(package, pin, reference, &binding.interface)?;
        return Ok(vec![ResolvedCall {
            callee_impl_hash: pin.clone(),
            required_contract_hash: reference.required_contract_hash.clone(),
            binding: Some(binding.clone()),
        }]);
    }
    let Operation::Forward {
        name, reference, ..
    } = body.operation
    else {
        return Err(bad());
    };
    let catalog = bindings
        .interfaces
        .get(row["impl_hash"].as_str().ok_or_else(bad)?)
        .ok_or_else(bad)?;
    let call = ResolvedCall {
        callee_impl_hash: reference.impl_hash,
        required_contract_hash: reference.required_contract_hash,
        binding: None,
    };
    let name = changes::selected_local_name(catalog, &name)?;
    decimal_write::select_named_bindings(package, catalog, [call], [name])
}

/// Resolve the selected interface independently of the caller's retained
/// interface. Both must bind the exact same prototype, including every
/// nominal type pin. Contract implication is a separate verification gate.
pub(crate) fn selected_provider(
    package: &Package,
    pin: &str,
    reference: &PackageCall,
    selected: &native::InterfacePin,
) -> Result<()> {
    let public = PackageCall {
        package_slot: reference.package_slot.clone(),
        qualified_interface: reference.qualified_interface.clone(),
        function_signature_hash: reference.function_signature_hash.clone(),
        required_interface_hash: selected.interface_hash.clone(),
        required_contract_hash: selected.required_contract_hash.clone(),
    };
    if selected.name != reference.qualified_interface {
        return Err(validation("changed nominal package interface"));
    }
    changes::exact_package_requirement_admission(package)(&public).map_err(validation)?;
    provider(package, pin, reference)
}

// Native lowering also validates the body selected by its unique stored
// compatibility obligation. The public pin lives on the binding above.
fn provider(package: &Package, pin: &str, reference: &PackageCall) -> Result<()> {
    let row = package.tables["functions"].get(pin).ok_or_else(bad)?;
    if row["function_signature_hash"] != reference.function_signature_hash
        || row["impl_hash"] != pin
        || llmlang_spg::target_scope(row).map_err(validation)? != native::LINUX_X86_64
        || row["canonical_body"]["body"]["kind"] != nominal::KIND
        || !row["canonical_body"]["body"]["operation"]["match"].is_object()
    {
        return Err(validation("expected selected closed nominal match"));
    }
    checked(package, row)?;
    Ok(())
}

pub(super) fn lower(package: &Package, row: &Value) -> Result<syn::Block> {
    let (body, _) = checked(package, row)?;
    let link = match body.operation {
        Operation::Forward {
            slots, reference, ..
        } => Some((slots, reference.impl_hash)),
        Operation::Package {
            slots, reference, ..
        } => {
            let mut obligations = package.tables["verification_obligations"]
                .values()
                .filter(|o| {
                    o["kind"] == "call_compatibility"
                        && o["caller_impl_hash"] == row["impl_hash"]
                        && o["caller_required_contract_hash"] == reference.required_contract_hash
                });
            let pin = obligations
                .next()
                .and_then(|o| o["callee_impl_hash"].as_str())
                .filter(|_| obligations.next().is_none())
                .ok_or_else(bad)?;
            provider(package, pin, &reference)?;
            Some((slots, pin.to_owned()))
        }
        _ => None,
    };
    if let Some((slots, pin)) = link {
        let signature = package.function_signature(row).map_err(validation)?.typed;
        let args = slots
            .iter()
            .map(|i| {
                syn::parse_str::<syn::Ident>(
                    signature["parameters"][*i]["name"]
                        .as_str()
                        .ok_or_else(bad)?,
                )
                .map_err(validation)
            })
            .collect::<Result<Vec<_>>>()?;
        let symbol = native::source_symbol(&pin);
        return Ok(syn::parse_quote!({ #symbol(#(#args),*) }));
    }
    syn::parse_str(row["named_text"]["text"].as_str().ok_or_else(bad)?).map_err(validation)
}

// One expansion per source slot, including repeated types. Re-matching
// the same parameter reads the original choices and payload variables.
struct Input<'a> {
    variants: &'a [Variant],
    prefix: String,
    components: Vec<Value>,
}
impl Input<'_> {
    fn field(&self, i: usize, k: usize) -> Value {
        json!(["var", format!("{}{i}_{k}", self.prefix)])
    }
    fn choice(&self, i: usize) -> Value {
        json!(["var", format!("{}choose_{i}", self.prefix)])
    }
}
fn branches(
    inputs: &[Input],
    slot: usize,
    arms: &[Arm],
    outer: &[(usize, usize)],
) -> Result<Value> {
    let input = &inputs[slot];
    let mut path = Value::Null;
    for (i, v) in input.variants.iter().enumerate().rev() {
        let frames = [&[(slot, i)][..], outer].concat();
        let field = |payload: Payload| -> Result<Value> {
            let (&(s, v), k) = payload.resolve(&frames).ok_or_else(bad)?;
            Ok(inputs[s].field(v, k))
        };
        let mut branch = Value::Null;
        for a in arms.iter().rev().filter(|a| a.variant == v.name) {
            let ret = match &a.value {
                Leaf::Match { slot, arms } => branches(inputs, *slot, arms, &frames)?,
                value => {
                    let term = match value {
                        Leaf::Parameter(j) => inputs[*j].components[0].clone(),
                        Leaf::Payload(j) => field(*j)?,
                        Leaf::Bool(b) => json!(["bool", b]),
                        Leaf::I8(n) => json!(["i8", n]),
                        Leaf::I16(n) => json!(["i16", n]),
                        Leaf::I32(n) => json!(["i32", n]),
                        Leaf::I64(n) => json!(["i64", n]),
                        Leaf::U8(n) => json!(["u8", n]),
                        Leaf::U16(n) => json!(["u16", n]),
                        Leaf::U32(n) => json!(["u32", n]),
                        Leaf::U64(n) => json!(["u64", n]),
                        Leaf::Match { .. } => return Err(bad()),
                    };
                    json!([["return", term]])
                }
            };
            branch = if let Some(k) = a.guard {
                json!([["if", field(k)?, ret, branch]])
            } else {
                ret
            };
        }
        path = if i + 1 == input.variants.len() {
            branch
        } else {
            json!([["if", input.choice(i), branch, path]])
        };
    }
    Ok(path)
}

pub(super) fn proof(package: &Package, row: &Value, sig: &Value) -> Result<(Value, Value)> {
    let (body, declarations) = checked(package, row)?;
    let params = sig["parameters"].as_array().ok_or_else(bad)?;
    let mut prefix = "enum_".to_owned();
    while params
        .iter()
        .any(|p| p["name"].as_str().is_some_and(|n| n.starts_with(&prefix)))
    {
        prefix.push('_')
    }
    let multiple = body
        .parameters
        .iter()
        .filter(|t| t["constant_hash"].is_string())
        .count()
        > 1;
    // Keep the previous scalar-first projection for existing single-enum VCs.
    let mut expanded: Vec<_> = params
        .iter()
        .filter_map(|p| nominal::scalar(&p["type"]).map(|t| json!([p["name"], t])))
        .collect();
    let mut inputs = Vec::new();
    for (slot, p) in params.iter().enumerate() {
        let mut input = Input {
            prefix: if multiple {
                format!("{prefix}slot{slot}_")
            } else {
                prefix.clone()
            },
            variants: &[],
            components: vec![],
        };
        let mut declare = |term: Value, kind: &str| {
            expanded.push(json!([term[1], kind]));
            term
        };
        if nominal::scalar(&p["type"]).is_some() {
            input.components.push(json!(["var", p["name"]]));
        } else {
            input.variants = declarations
                .get(p["type"]["constant_hash"].as_str().ok_or_else(bad)?)
                .ok_or_else(bad)?;
            for (i, v) in input.variants.iter().enumerate().rev() {
                for (k, t) in v.payload.iter().enumerate() {
                    input.components.push(declare(
                        input.field(i, k),
                        nominal::scalar(&json!(t)).ok_or_else(bad)?,
                    ));
                }
                if i + 1 < input.variants.len() {
                    input.components.push(declare(input.choice(i), "bool"));
                }
            }
        }
        inputs.push(input);
    }
    let path = match body.operation {
        Operation::Construct { .. } => json!([["return", ["bool", true]]]),
        Operation::Match { slot, arms } => branches(&inputs, slot, &arms, &[])?,
        Operation::Package {
            slots, reference, ..
        } => {
            let args = slots
                .iter()
                .filter(|i| inputs[**i].variants.is_empty())
                .flat_map(|i| &inputs[*i].components)
                .collect::<Vec<_>>();
            json!([["return",{"package_call":reference,"arguments":args}]])
        }
        Operation::Forward {
            slots, reference, ..
        } => {
            let args = slots
                .iter()
                .filter(|i| inputs[**i].variants.is_empty())
                .chain(slots.iter().filter(|i| !inputs[**i].variants.is_empty()))
                .flat_map(|i| &inputs[*i].components)
                .collect::<Vec<_>>();
            json!([["return",{"callee_impl_hash":reference.impl_hash,"required_contract_hash":reference.required_contract_hash,"arguments":args}]])
        }
    };
    Ok((
        json!({"params":expanded,"result":nominal::scalar(&body.result).unwrap_or("bool")}),
        path,
    ))
}

// Only selected provider enum declarations used by a retained prototype
// may be repeated in the caller's immutable constants table.
pub(crate) fn retain(
    server: &crate::Server,
    owner: &crate::Program,
    pin: &str,
    name: &str,
    row: &Value,
) -> Result<bool> {
    use llmlang_spg::unified_imports;
    let Some((slot, _)) = name.rsplit_once('.') else {
        return Ok(false);
    };
    if !owner.unified
        || row["canonical_declaration"]["kind"] != "enum"
        || row["canonical_declaration"]["copy_policy"] != "copyable"
    {
        return Ok(false);
    }
    let imports =
        unified_imports::from_rows(&owner.tables["imports"], false).map_err(validation)?;
    let Ok(import) =
        unified_imports::resolve_import(&imports, slot, unified_imports::ImportType::NativePackage)
    else {
        return Ok(false);
    };
    let mut pins = crate::unified_resolution::RequiredPins::default();
    pins.path.push(owner.name.clone());
    let Some((_, selected)) = pins.select(server, owner, import)? else {
        return Ok(false);
    };
    if import.version.as_deref() != Some(crate::Server::unified_version_hash(selected)?)
        || selected.tables["constants"].get(pin) != Some(row)
    {
        return Ok(false);
    }
    let package = owner.package();
    for interface in package.tables["interfaces"].values() {
        let Some(edge) = changes::retained_type_prototype(&package, slot, interface)? else {
            continue;
        };
        let sig = package
            .function_signature(interface)
            .map_err(validation)?
            .typed;
        if !nominal::covers(&sig)
            || !sig["parameters"]
                .as_array()
                .ok_or_else(bad)?
                .iter()
                .any(|p| p["type"]["constant_hash"] == pin)
        {
            continue;
        }
        let binding = crate::publication::select_package_binding(
            selected, &edge, &edge.qualified_interface, native::LINUX_X86_64,
        )?;
        let exact = binding.interface_hash == edge.required_interface_hash
            && binding.pin.required_contract_hash == edge.required_contract_hash;
        // An unused declaration has no call obligation. Keep its original
        // exact public pin. For a retained call, verification and build
        // replay the public refinement against the selected publication.
        if !exact {
            let mut retained = false;
            for function in package.tables["functions"].values() {
                if external(function)?.as_ref() == Some(&edge) {
                    checked(&package, function)?;
                    retained = true;
                    break;
                }
            }
            if !retained {
                continue;
            }
        }
        selected_provider(&selected.package(), binding.implementation_hash, &edge, &binding.pin)?;
        return Ok(true);
    }
    Err(validation(
        "retained enum requires its exact provider prototype and public contract",
    ))
}
