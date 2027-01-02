//! Replay the positional record-sum tree against the actual declarations.
//! Record payloads have no destructor, state premise or hidden resource.
use super::*;
use llmlang_spg::{named_function_text::record_sum as ast, structure::MemberType};
use llmlang_spg::{
    structure::CopyPolicy,
    structure_layout::{ByteOrder, TargetAbiProfile},
};
use std::collections::BTreeSet;

mod calls;
pub(crate) use calls::{
    check_declaration, check_target, linked_edges, present, reference_ir, select, Scope,
};

pub(crate) fn project(
    package: &Package,
    scope: Scope<'_>,
    sig: &FunctionSignature,
    provided: &str,
    source: &str,
    target: native::Target<'_>,
) -> Result<(NamedFunctionText, Value, CheckedRow)> {
    let bad = || validation("expected a pure record sum with exact plain Linux x86-64 layouts");
    changes::check_exact_function_contract(package, provided)?;
    if target != native::LINUX_X86_64
        || !super::super::record_result::ordinary_rules(package, provided).is_empty()
    {
        return Err(bad());
    }
    let types = sig.typed["parameters"]
        .as_array()
        .ok_or_else(bad)?
        .iter()
        .map(|p| &p["type"])
        .chain([&sig.typed["result"]])
        .map(|ty| ast::parse_type(ty).map_err(validation))
        .collect::<Result<Vec<_>>>()?;
    let mut pins = BTreeSet::new();
    for ty in &types {
        ast::pins(ty, &mut pins);
    }
    let (named, body) = calls::project(package, &scope, &sig.typed, source, None, |_, _| Ok(()))?;
    for entry in &named.scalar_references {
        let signature = match entry {
            named_function_text::ScalarReference::RecordDirect { signature, .. }
            | named_function_text::ScalarReference::RecordPackage { signature, .. } => signature,
            _ => return Err(bad()),
        };
        for ty in signature.parameters.iter().chain([&signature.result]) {
            ast::pins(ty, &mut pins);
        }
    }
    let whole = ast::whole_transfer(&body).map_err(validation)?;
    let (catalog, layouts) = resolve(package, target, pins, whole)?;
    if !whole {
        // The named wire cannot determine field types without the package.
        // Reconstruct again against exact layouts, including every member.
        calls::project(
            package,
            &calls::Scope::Reopen(&named),
            &sig.typed,
            source,
            Some(&catalog),
            |_, _| Ok(()),
        )?;
    }
    let checked = CheckedRow {
        body: syn::parse_str(&named.text).map_err(validation)?,
        layouts,
    };
    Ok((named, body, checked))
}

/// Identity of a stateless record containing sums has the existing positional
/// transfer AST. There is no mutation or state proof job for this operation.
pub(crate) fn identity(
    package: &Package,
    sig: &FunctionSignature,
    provided: &str,
    source: &str,
    target: native::Target<'_>,
) -> Result<Option<(NamedFunctionText, Value, CheckedRow)>> {
    use llmlang_spg::named_function_text::record_mutation::{self, Read};
    let Some(pin) = sig.typed["result"]["struct_impl_hash"].as_str() else {
        return Ok(None);
    };
    if target != native::LINUX_X86_64
        || !matches!(sig.typed["parameters"].as_array().map(Vec::as_slice), Some([p])
            if p["name"] != "self" && p["type"] == sig.typed["result"])
        || !super::super::record_result::ordinary_rules(package, provided).is_empty()
    {
        return Ok(None);
    }
    let decl = native_record::declaration(package, pin)?;
    if decl.contract_hash.is_some()
        || !decl.parents.is_empty()
        || !decl
            .fields
            .iter()
            .all(|f| matches!(&f.kind, MemberType::Scalar(_)))
        || !decl.fields.iter().any(|f| {
            matches!(&f.kind, MemberType::Scalar(k)
            if llmlang_spg::structure::sum_field(k).is_some())
        })
    {
        return Ok(None);
    }
    changes::check_exact_function_contract(package, provided)?;
    let (text, body) = record_mutation::project(&sig.typed, source).map_err(validation)?;
    if !body.steps.is_empty() || !matches!(body.returned, Read::Slot(0)) {
        return Err(validation("expected a single whole-value record transfer"));
    }
    let (_, layouts) = resolve(package, target, BTreeSet::from([pin]), true)?;
    let checked = CheckedRow {
        body: syn::parse_str(&text.text).map_err(validation)?,
        layouts,
    };
    Ok(Some((text, body.ast().map_err(validation)?, checked)))
}

fn resolve(
    package: &Package,
    target: native::Target<'_>,
    pins: BTreeSet<&str>,
    whole: bool,
) -> Result<(ast::Catalog, BTreeMap<String, ExactLayout>)> {
    let bad = || validation("expected a pure record sum with exact plain Linux x86-64 layouts");
    let available = changes::exact_layouts(package, &[])?;
    let abi = TargetAbiProfile::for_native_target(target).map_err(validation)?;
    let mut catalog = ast::Catalog::new();
    let mut layouts = BTreeMap::new();
    let mut todo: Vec<(String, Option<String>)> =
        pins.into_iter().map(|p| (p.to_owned(), None)).collect();
    while let Some((pin, expected)) = todo.pop() {
        let exact = package.select_declaration_layout(&available, &pin, &abi)
            .map_err(validation)?;
        let ty = exact.type_hash().map_err(validation)?;
        if expected.as_ref().is_some_and(|l| l != exact.layout_hash())
            || !package.tables["structure_types"].contains_key(&ty)
        {
            return Err(bad());
        }
        if layouts.contains_key(&pin) {
            continue;
        }
        let decl = native_record::declaration(package, &pin)?;
        if decl.cleanup.is_some()
            || decl.variants.is_some()
            || decl.resource.is_some()
            || (!whole && (decl.copy_policy != CopyPolicy::Copyable || !decl.parents.is_empty()))
        {
            return Err(bad());
        }
        if let Some(contract) = decl.contract_hash {
            let state = package.tables["contracts"].get(&contract).ok_or_else(bad)?;
            let rules = package.tables["contract_rules"]
                .values()
                .filter(|r| r["contract_hash"] == contract);
            if !whole
                || state["contract_kind"] != "structure"
                || state["state_signature"]["compatibility"] != "static"
                || rules.clone().next().is_none()
                || rules.into_iter().any(|r| {
                    r["kind"] != "invariant"
                        || !matches!(
                            r["check_boundary"].as_str(),
                            Some("operation_exit" | "write")
                        )
                })
            {
                return Err(bad());
            }
        }
        let mut child = |name: &str, id: String| -> Result<()> {
            let layout = exact.nested_layout_hash(name).ok_or_else(bad)?;
            todo.push((id, Some(layout.to_owned())));
            Ok(())
        };
        for parent in decl.parents {
            child(&parent.name, parent.struct_impl_hash)?
        }
        let mut fields = BTreeMap::new();
        for field in decl.fields {
            match field.kind {
                MemberType::Scalar(kind) => {
                    if !whole && exact.field_byte_order(&field.name) != ByteOrder::Host {
                        return Err(bad());
                    }
                    let ty = ast::parse_type(&Value::String(kind)).map_err(validation)?;
                    if fields.insert(field.name, ty).is_some() {
                        return Err(bad());
                    }
                }
                MemberType::FixedArray { fixed_array } if whole => {
                    if !matches!(
                        ast::parse_type(&Value::String(fixed_array.element)).map_err(validation)?,
                        BodyType::Scalar(_)
                    ) {
                        return Err(bad());
                    }
                }
                MemberType::Structure { struct_impl_hash } if whole => {
                    child(&field.name, struct_impl_hash)?
                }
                _ => return Err(bad()),
            }
        }
        catalog.insert(pin.clone(), fields);
        layouts.insert(pin, exact.clone());
    }
    Ok((catalog, layouts))
}
