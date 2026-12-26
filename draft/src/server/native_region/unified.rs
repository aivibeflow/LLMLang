//! Guarded publication on the unified logical-record edition. Rebuild the
//! named tree before exposing it to the shared proof and runtime lowerers.
use super::*;
use llmlang_spg::named_function_text::managed;

pub(crate) fn unified(row: &Value) -> bool {
    row["canonical_body"]["body"]["kind"] == managed::KIND
}

pub(super) fn source(row: &Value) -> Option<&str> {
    if unified(row) {
        row["named_text"]["text"].as_str()
    } else {
        row["canonical_body"].as_str()
    }
}

// A signature selects a logical revision. Check every physical edge,
// including nested occurrences, before sharing a visited subgraph.
fn selected(package: &Package, roots: Vec<String>) -> Result<BTreeMap<String, ExactLayout>> {
    selected_layouts(package, roots, None)
}

pub(super) fn selected_layouts(package: &Package, roots: Vec<String>, receipt: Option<&str>) -> Result<BTreeMap<String, ExactLayout>> {
    let all = crate::changes::exact_layouts(package, &[])?;
    let mut result = BTreeMap::new();
    let mut pending = roots
        .into_iter()
        .map(|p| (p, None::<String>))
        .collect::<Vec<_>>();
    while let Some((pin, required)) = pending.pop() {
        let decl = native_record::declaration(package, &pin)?;
        let mut choices = package.tables["structure_bindings"].values().filter(|r| {
            r["structure_name"] == decl.name
                && r["target_abi_profile"]["abi"] == llmlang_spg::LINUX_X86_64_C_ABI
                && r["target_abi_profile"]["version"] == 1
        });
        let ty = choices
            .next()
            .and_then(|r| r["type_hash"].as_str())
            .filter(|_| choices.next().is_none())
            .ok_or_else(|| validation("missing unique selected managed Linux type"))?;
        let layout = package.tables["structure_types"]
            .get(ty)
            .and_then(|r| r["layout_hash"].as_str())
            .and_then(|hash| all.get(hash))
            .ok_or_else(|| validation("missing selected managed layout"))?;
        let abi = layout.target_abi_profile();
        if layout.declaration_hash() != pin
            || required.is_some_and(|hash| hash != layout.layout_hash())
            || layout.type_hash().map_err(validation)? != ty
            || abi.abi != llmlang_spg::LINUX_X86_64_C_ABI
            || abi.version != 1
            || decl.copy_policy != CopyPolicy::Copyable
            || !decl.parents.is_empty()
            || decl.variants.is_some()
            || decl.contract_hash.is_some()
            || decl.resource.is_some()
            || decl.cleanup.is_some()
        {
            return Err(validation(
                "expected exact copyable managed layout without attachments",
            ));
        }
        if result.contains_key(&pin) {
            continue;
        }
        for f in &decl.fields {
            if layout.field_byte_order(&f.name) != ByteOrder::Host {
                return Err(validation("expected managed host byte order"));
            }
            match &f.kind {
                MemberType::Structure { struct_impl_hash } => {
                    let hash = layout
                        .nested_layout_hash(&f.name)
                        .ok_or_else(|| validation("missing managed nested layout"))?;
                    pending.push((struct_impl_hash.clone(), Some(hash.to_owned())));
                }
                MemberType::Scalar(k) if matches!(k.as_str(), "I64" | "U64" | "Bool") => (),
                MemberType::Scalar(k) if k == "I32" && receipt == Some(pin.as_str()) => (),
                _ => return Err(validation("unsupported managed field type")),
            }
        }
        result.insert(pin, layout.clone());
    }
    Ok(result)
}

pub(super) fn layouts(package: &Package, row: &Value) -> Result<BTreeMap<String, ExactLayout>> {
    let root = &row["canonical_body"]["body"]["candidate"];
    let mut pending = vec![root];
    while let Some(record) = pending.pop() {
        let pin = record["struct_impl_hash"]
            .as_str()
            .ok_or_else(|| validation("missing managed candidate pin"))?;
        let decl = native_record::declaration(package, pin)?;
        let fields = record["fields"]
            .as_array()
            .filter(|a| a.len() == decl.fields.len())
            .ok_or_else(|| validation("missing managed fields"))?;
        for (f, init) in decl.fields.iter().zip(fields) {
            if init[0] != f.name {
                return Err(validation("expected managed declaration order"));
            }
            match &f.kind {
                MemberType::Structure { struct_impl_hash }
                    if init[1]["record"]["struct_impl_hash"] == *struct_impl_hash =>
                {
                    pending.push(&init[1]["record"])
                }
                MemberType::Scalar(k) if k == "I64" && (init[1]["literal"].is_i64() || init[1]["parameter"].is_u64()) => (),
                _ => return Err(validation("wrong guarded candidate field type")),
            }
        }
    }
    selected(
        package,
        vec![root["struct_impl_hash"]
            .as_str()
            .expect("checked root")
            .to_owned()],
    )
}

pub(crate) fn observes(row: &Value) -> bool {
    row["canonical_body"]["body"]["kind"] == llmlang_spg::named_function_text::managed_read::KIND
}

pub(crate) fn observation(
    package: &Package,
    row: &Value,
) -> Result<(crate::structural_result::CheckedRow, Value)> {
    if !package.is_unified_profile()
        || llmlang_spg::target_scope(row).map_err(validation)? != ("x86_64", "linux")
        || package.manifest.language_version != CALLABLE_EFFECTS_LANGUAGE_VERSION
    {
        return Err(validation(
            "managed observations require unified callable-effects Linux x86-64",
        ));
    }
    let provided = row["provided_contract_hash"]
        .as_str()
        .ok_or_else(|| validation("missing read contract"))?;
    crate::changes::check_exact_function_contract(package, provided)?;
    if package.tables["contract_rules"]
        .values()
        .any(|r| r["contract_hash"] == provided)
    {
        return Err(validation(
            "scoped managed read requires empty function clauses",
        ));
    }
    let sig = package.function_signature(row).map_err(validation)?.typed;
    let source = row["named_text"]["text"]
        .as_str()
        .ok_or_else(|| validation("missing managed observation text"))?;
    let (text, ast) = llmlang_spg::named_function_text::managed_read::project(&sig, source)
        .map_err(validation)?;
    if serde_json::to_value(text)? != row["named_text"] || ast != row["canonical_body"] {
        return Err(validation("managed observation differs from stored body"));
    }
    let syntax: Block = syn::parse_str(source).map_err(validation)?;
    check_provider(package, &sig, &syntax)?;
    let call = tail(&syntax)
        .and_then(|e| direct_call(e, "region_read"))
        .ok_or_else(|| validation("expected one scoped read"))?;
    let expr = lower(package, "region_read", call)?;
    let handle = llmlang_spg::managed_read_type(&sig["parameters"][0]["type"])
        .map_err(validation)?
        .ok_or_else(|| validation("missing managed observation handle"))?;
    let mut roots = vec![handle.record.to_owned()];
    if let Some(pin) = sig["result"]["struct_impl_hash"].as_str() {
        let declaration = native_record::declaration(package, pin)?;
        let fields = ast["body"]["observation"]["snapshot"]
            .as_array()
            .ok_or_else(|| validation("missing snapshot fields"))?;
        if fields.len() != declaration.fields.len()
            || fields
                .iter()
                .zip(&declaration.fields)
                .any(|(field, expected)| field[0] != expected.name)
        {
            return Err(validation("expected managed snapshot in declaration order"));
        }
        roots.push(pin.to_owned());
    }
    let layouts = selected(package, roots)?;
    let mut pins = BTreeMap::new();
    for (id, l) in &layouts {
        pins.insert(
            id.clone(),
            json!({"layout_hash":l.layout_hash(),"type_hash":l.type_hash().map_err(validation)?}),
        );
    }
    // No behavioral theorem follows from reading a runtime domain. This
    // diagnostic is rebuilt from the exact selected graph on every check.
    let mut evidence = json!({"status":"CHECKED","implementation_hash":row["impl_hash"],
        "signature_hash":row["function_signature_hash"],"provided_contract_hash":provided,
        "handle":sig["parameters"][0]["type"]["managed_region"],"result":sig["result"],
        "observation":ast["body"]["observation"],"layouts":pins,"target":{"arch":"x86_64","os":"linux"}});
    evidence["context_hash"] = json!(crate::hash(&("llmlang-scoped-read/v1", &evidence))?);
    Ok((
        crate::structural_result::CheckedRow {
            body: parse_quote!({#expr}),
            layouts,
        },
        evidence,
    ))
}

pub(crate) fn checked(
    package: &Package,
    row: &Value,
) -> Result<crate::structural_result::CheckedRow> {
    if llmlang_spg::target_scope(row).map_err(validation)? != ("x86_64", "linux")
        || !package.is_unified_profile()
    {
        return Err(validation(
            "guarded publication requires unified Linux x86-64",
        ));
    }
    let sig = package.function_signature(row).map_err(validation)?;
    let source = source(row).ok_or_else(|| validation("missing managed named body"))?;
    let (text, ast) = managed::project(&sig.typed, source).map_err(validation)?;
    if serde_json::to_value(text)? != row["named_text"] || ast != row["canonical_body"] {
        return Err(validation("managed projection differs from stored body"));
    }
    exact_guarded_result(package, row).ok_or_else(|| {
        validation("expected static domain and guarded admission/update proof shape")
    })?;
    Ok(crate::structural_result::CheckedRow {
        layouts: layouts(package, row)?,
        body: lower_static_body(package, None, source)?,
    })
}
