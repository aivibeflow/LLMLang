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

pub(super) fn layouts(package: &Package, row: &Value) -> Result<BTreeMap<String, ExactLayout>> {
    let all = crate::changes::exact_layouts(package, &[])?;
    let mut result = BTreeMap::new();
    let mut pending = vec![(&row["canonical_body"]["body"]["candidate"], None::<&str>)];
    while let Some((record, required)) = pending.pop() {
        let pin = record["struct_impl_hash"]
            .as_str()
            .ok_or_else(|| validation("missing managed candidate pin"))?;
        let decl = native_record::declaration(package, pin)?;
        let mut choices = package.tables["structure_bindings"].values().filter(|r| {
            r["structure_name"] == decl.name
                && r["target_abi_profile"]["abi"] == llmlang_spg::LINUX_X86_64_C_ABI
                && r["target_abi_profile"]["version"] == 1
        });
        let layout = choices
            .next()
            .and_then(|r| r["type_hash"].as_str())
            .filter(|_| choices.next().is_none())
            .and_then(|ty| package.tables["structure_types"].get(ty))
            .and_then(|r| r["layout_hash"].as_str())
            .and_then(|hash| all.get(hash))
            .ok_or_else(|| validation("missing unique selected managed Linux layout"))?;
        let fields = record["fields"]
            .as_array()
            .ok_or_else(|| validation("missing managed fields"))?;
        if layout.declaration_hash() != pin
            || required.is_some_and(|hash| hash != layout.layout_hash())
            || decl.copy_policy != CopyPolicy::Copyable
            || !decl.parents.is_empty()
            || decl.variants.is_some()
            || decl.contract_hash.is_some()
            || decl.resource.is_some()
            || decl.cleanup.is_some()
            || fields.len() != decl.fields.len()
        {
            return Err(validation(
                "expected exact copyable managed layout without attachments",
            ));
        }
        for (f, init) in decl.fields.iter().zip(fields) {
            if init[0] != f.name || layout.field_byte_order(&f.name) != ByteOrder::Host {
                return Err(validation("expected declaration order and host byte order"));
            }
            match &f.kind {
                MemberType::Structure { struct_impl_hash }
                    if init[1]["record"]["struct_impl_hash"] == *struct_impl_hash =>
                {
                    let hash = layout
                        .nested_layout_hash(&f.name)
                        .ok_or_else(|| validation("missing managed nested layout"))?;
                    pending.push((&init[1]["record"], Some(hash)))
                }
                MemberType::Scalar(k) if k == "I64" && init[1]["literal"].is_i64() => (),
                _ => return Err(validation("wrong guarded candidate field type")),
            }
        }
        result.insert(pin.to_owned(), layout.clone());
    }
    Ok(result)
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
