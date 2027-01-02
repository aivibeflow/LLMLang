//! Check the selected nominal return values for the Linux read_exact caller.

use crate::{changes, hash, native, native_record, validation, Package, Result};
use llmlang_spg::{
    constant::{self, Declaration},
    canonical_ast::file_transfer::TransferFields,
    structure::{variant_layout, CopyPolicy},
    structure_layout::{unit_enum_geometry, ExactLayout, TargetAbiProfile},
    RecordLayout, LINUX_X86_64_C_ABI,
};
use serde_json::{json, Value};

/// Recover nominal result layouts from the selected package and compare them to the ABI.
pub(super) fn check(package: &Package, caller: &Value, reader: &Value) -> Result<Value> {
    check_fields(package, caller, reader, &TransferFields::published())
}

pub(super) fn check_fields(
    package: &Package, caller: &Value, reader: &Value, fields: &TransferFields,
) -> Result<Value> {
    let fail = || validation("read_exact requires the selected nominal return types and layout");
    let read_signature = reader["function_signature_hash"].as_str().ok_or_else(fail)?;
    let reader_type = package.function_signature(reader).map_err(validation)?.typed;
    let outcome = reader_type["result"]["result"][0]["constant_hash"].as_str().ok_or_else(fail)?;
    let io_error = reader_type["result"]["result"][1]["constant_hash"].as_str().ok_or_else(fail)?;
    let transfer_error = caller["result"]["result"][1]["struct_impl_hash"].as_str().ok_or_else(fail)?;
    if caller["result"]["result"] != json!(["Unit", {"struct_impl_hash": transfer_error}])
        || reader_type["result"]["result"] != json!([{"constant_hash": outcome}, {"constant_hash": io_error}])
        || reader_type["parameters"][0]["type"] != caller["parameters"][0]["type"]
        || reader_type["parameters"][1]["type"] != caller["parameters"][1]["type"]
    {
        return Err(fail());
    }
    let nominal = |pin: &str| -> Result<Declaration> {
        let row = package.tables["constants"].get(pin).ok_or_else(fail)?;
        let name = row["name"].as_str().ok_or_else(fail)?;
        if row["constant_hash"] != pin { return Err(fail()); }
        constant::validate_row(pin, name, &row["canonical_declaration"]).map_err(validation)?;
        serde_json::from_value(row["canonical_declaration"].clone()).map_err(validation)
    };
    let Declaration::Enum {
        variants: causes,
        copy_policy: CopyPolicy::Copyable,
    } = nominal(io_error)?
    else {
        return Err(fail());
    };
    if causes.iter().any(|variant| !variant.payload.is_empty())
        || !causes.iter().any(|variant| variant.name == "Interrupted")
        || !causes.iter().any(|variant| variant.name == "UnexpectedEof")
    {
        return Err(fail());
    }
    let Declaration::Enum {
        variants: outcomes,
        copy_policy: CopyPolicy::Copyable,
    } = nominal(outcome)?
    else {
        return Err(fail());
    };
    let [bytes, eof, empty] = outcomes.as_slice() else {
        return Err(fail());
    };
    if bytes.name != "Bytes"
        || bytes.payload != ["U64"]
        || eof.name != "Eof"
        || !eof.payload.is_empty()
        || empty.name != "EmptyRequest"
        || !empty.payload.is_empty()
    {
        return Err(fail());
    }

    let record = native_record::load(package, transfer_error)?;
    if record.copy_policy != CopyPolicy::Copyable
        || !record.parents.is_empty()
        || record.resource.is_some()
        || record.cleanup.is_some()
        || !fields.matches(&record, io_error)
    {
        return Err(fail());
    }
    let abi = TargetAbiProfile {
        abi: LINUX_X86_64_C_ABI.into(),
        version: 1,
    };
    let record_layout = ExactLayout::derive_record_with_enums(
        transfer_error,
        &record,
        abi,
        Default::default(),
        |_| None,
        |pin| {
            package.tables["constants"]
                .get(pin)
                .map(|row| unit_enum_geometry(pin, row))
                .transpose()
        },
    )
    .map_err(validation)?;
    let type_hash = record_layout.type_hash().map_err(validation)?;
    let selected = package.tables["structure_types"]
        .get(&type_hash)
        .and_then(|row| row["layout_hash"].as_str())
        .ok_or_else(fail)?;
    if changes::exact_layouts(package, &[])?.get(selected) != Some(&record_layout) {
        return Err(fail());
    }

    let cause_layout = variant_layout(&causes).map_err(validation)?;
    let outcome_layout = variant_layout(&outcomes).map_err(validation)?;
    check_geometry(&cause_layout, 4, 4, &[0])?;
    check_geometry(&outcome_layout, 16, 8, &[0, 8])?;
    check_geometry(record_layout.geometry(), 16, 8, &[0, 8])?;
    let mut evidence = json!({
        "scope": native::LINUX_X86_64,
        "abi_profile": record_layout.target_abi_profile(),
        "caller_result": caller["result"],
        "reader_signature": read_signature,
        "io_error": {"constant_hash": io_error, "geometry": cause_layout},
        "read_outcome": {"constant_hash": outcome, "geometry": outcome_layout},
        "transfer_error": {"type_hash": type_hash, "layout": record_layout},
    });
    evidence["query_hash"] = json!(hash(&("llmlang-read-exact-return-layout/v1", &evidence))?);
    Ok(evidence)
}

/// Compare derived geometry to independent Linux x86-64 size, alignment and offsets.
fn check_geometry(layout: &RecordLayout, size: u64, align: u64, offsets: &[u64]) -> Result<()> {
    if layout.size != size
        || layout.array_stride != size
        || layout.alignment != align
        || layout.field_offsets != offsets
    {
        return Err(validation(
            "read_exact return geometry differs from the checked ABI",
        ));
    }
    Ok(())
}
