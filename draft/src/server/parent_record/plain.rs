//! Exact, stateless field copies. Resolve both sides of every assignment
//! independently. Repeated reads of one scalar are valid.
use super::*;
use llmlang_spg::structure::CopyPolicy;
use llmlang_spg::structure_layout::TargetAbiProfile;

type Fields = BTreeMap<String, String>;

fn bad() -> crate::ServerError {
    validation("expected a direct scalar field copy between plain copyable records")
}

fn fields(
    plan: &Plan<'_>,
    pin: &str,
    layouts: &mut BTreeMap<String, ExactLayout>,
) -> Result<Fields> {
    let decl = native_record::declaration(plan.package, pin)?;
    if decl.copy_policy != CopyPolicy::Copyable
        || !decl.parents.is_empty()
        || decl.contract_hash.is_some()
        || decl.resource.is_some()
        || decl.cleanup.is_some()
        || decl.variants.is_some()
    {
        return Err(bad());
    }
    let abi = TargetAbiProfile::for_native_target(native::LINUX_X86_64).map_err(validation)?;
    let layout = plan.package.select_declaration_layout(&plan.available, pin, &abi)
        .map_err(validation)?;
    let exact = ExactLayout::derive_record(pin, &decl, abi, Default::default(), |_| None)
        .map_err(validation)?;
    let ty = exact.type_hash().map_err(validation)?;
    if layout != &exact || !plan.package.tables["structure_types"].contains_key(&ty) {
        return Err(bad());
    }
    layouts.insert(pin.to_owned(), exact);
    decl.fields
        .into_iter()
        .map(|f| {
            let MemberType::Scalar(kind) = f.kind else {
                return Err(bad());
            };
            if kind != "Bool" && llmlang_spg::scalar_integer_kind(&kind).is_none()
                && llmlang_spg::structure::sum_field(&kind).is_none() {
                return Err(bad());
            }
            Ok((f.name, kind))
        })
        .collect()
}

pub(super) fn project(
    plan: &Plan<'_>,
    sig: &FunctionSignature,
    source: &str,
    root: &str,
) -> Result<(NamedFunctionText, Value, CheckedRow, Vec<Value>)> {
    let mut layouts = BTreeMap::new();
    let mut output = fields(plan, root, &mut layouts)?;
    let ty = layouts[root].type_hash().map_err(validation)?;
    let inputs = sig.typed["parameters"]
        .as_array()
        .ok_or_else(bad)?
        .iter()
        .map(|param| {
            let pin = param["type"]["struct_impl_hash"].as_str().ok_or_else(bad)?;
            fields(plan, pin, &mut layouts)
        })
        .collect::<Result<Vec<_>>>()?;
    let (named, node) = parent_record::project(&sig.typed, source, &ty).map_err(validation)?;
    let ast = node.ast(&ty).map_err(validation)?;
    let record = match node {
        Initializer::Projected {
            guard: false,
            value,
            ..
        } if inputs.len() == 1 => value,
        Initializer::Sources { value, .. } if inputs.len() > 1 => value,
        _ => return Err(bad()),
    };
    let Initializer::Record {
        struct_impl_hash,
        members,
    } = *record
    else {
        return Err(bad());
    };
    if struct_impl_hash != root {
        return Err(bad());
    }
    for (name, expr) in members {
        let (slot, field) = match &expr {
            Initializer::DirectField(field) => (0, field),
            Initializer::SourceField { slot, path } if path.len() == 1 => (*slot, &path[0]),
            _ => return Err(bad()),
        };
        let kind = inputs
            .get(slot)
            .and_then(|fields| fields.get(field))
            .ok_or_else(bad)?;
        if output.remove(&name).as_ref() != Some(kind) {
            return Err(bad());
        }
    }
    if !output.is_empty() {
        return Err(bad());
    }
    let checked = CheckedRow {
        body: syn::parse_str(&named.text).map_err(validation)?,
        layouts,
    };
    Ok((named, ast, checked, Vec::new()))
}
