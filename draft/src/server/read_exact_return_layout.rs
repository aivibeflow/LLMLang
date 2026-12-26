//! Check the selected nominal return values for the Linux read_exact caller.

use llmlang_spg::canonical_ast::{
    memory_read::TRANSFER as TRANSFER_ERROR,
    ordinary_run_frame::{IO_ERROR, READ_OUTCOME as OUTCOME},
};
const READ_SIGNATURE: &str = "eec74cdfed96840264c98700426a5ec5862d09074308f59e438b5c76abd0ac7d";
use crate::{changes, hash, native, native_record, validation, Package, Result};
use llmlang_spg::{
    constant::{self, Declaration},
    structure::{variant_layout, CopyPolicy, MemberType},
    structure_layout::{unit_enum_geometry, ExactLayout, TargetAbiProfile},
    RecordLayout, LINUX_X86_64_C_ABI,
};
use serde_json::{json, Value};

/// Recover nominal result layouts from the selected package and compare them to the ABI.
pub(super) fn check(package: &Package, caller: &Value, reader: &Value) -> Result<Value> {
    let fail = || validation("read_exact requires the selected nominal return types and layout");
    if caller["result"]["result"] != json!(["Unit", {"struct_impl_hash": TRANSFER_ERROR}])
        || reader["function_signature_hash"] != READ_SIGNATURE
        || package
            .function_signature(reader)
            .map_err(validation)?
            .typed["result"]["result"]
            != json!([{"constant_hash": OUTCOME}, {"constant_hash": IO_ERROR}])
    {
        return Err(fail());
    }
    let nominal = |pin: &str, name: &str| -> Result<Declaration> {
        let row = package.tables["constants"].get(pin).ok_or_else(fail)?;
        if row["name"] != name || row["constant_hash"] != pin {
            return Err(fail());
        }
        constant::validate_row(pin, name, &row["canonical_declaration"]).map_err(validation)?;
        serde_json::from_value(row["canonical_declaration"].clone()).map_err(validation)
    };
    let Declaration::Enum {
        variants: causes,
        copy_policy: CopyPolicy::Copyable,
    } = nominal(IO_ERROR, "stdlib.IoError")?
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
    } = nominal(OUTCOME, "stdlib.ReadOutcome")?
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

    let record = native_record::load(package, TRANSFER_ERROR)?;
    let [cause, transferred] = record.fields.as_slice() else {
        return Err(fail());
    };
    if record.name != "stdlib.TransferError"
        || record.copy_policy != CopyPolicy::Copyable
        || !record.parents.is_empty()
        || record.resource.is_some()
        || record.cleanup.is_some()
        || cause.name != "cause"
        || transferred.name != "transferred"
        || !matches!(&cause.kind, MemberType::Constant { constant_hash } if constant_hash == IO_ERROR)
        || !matches!(&transferred.kind, MemberType::Scalar(kind) if kind == "U64")
    {
        return Err(fail());
    }
    let abi = TargetAbiProfile {
        abi: LINUX_X86_64_C_ABI.into(),
        version: 1,
    };
    let record_layout = ExactLayout::derive_record_with_enums(
        TRANSFER_ERROR,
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
        "reader_signature": READ_SIGNATURE,
        "io_error": {"constant_hash": IO_ERROR, "geometry": cause_layout},
        "read_outcome": {"constant_hash": OUTCOME, "geometry": outcome_layout},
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

/// Exercise the declaration gate using the exact cold package and same reader.
#[cfg(test)]
pub(super) fn check_controls(
    package: &Package,
    caller: &Value,
    reader: &Value,
    evidence: &Value,
) -> Result<()> {
    let mut altered = package.clone();
    altered
        .tables
        .get_mut("constants")
        .expect("constant table")
        .get_mut(OUTCOME)
        .expect("selected ReadOutcome")["canonical_declaration"]["variants"][0]["payload"][0] =
        json!("U32");
    assert!(check(&altered, caller, reader).is_err());

    let type_hash = evidence["transfer_error"]["type_hash"]
        .as_str()
        .ok_or_else(|| validation("missing selected TransferError type"))?;
    let mut altered = package.clone();
    assert!(altered
        .tables
        .get_mut("structure_types")
        .expect("type table")
        .remove(type_hash)
        .is_some());
    assert!(check(&altered, caller, reader).is_err());

    let mut altered_caller = caller.clone();
    altered_caller["result"]["result"][1]["struct_impl_hash"] = json!("0".repeat(64));
    assert!(check(package, &altered_caller, reader).is_err());
    let mut altered_reader = reader.clone();
    altered_reader["function_signature_hash"] = json!("0".repeat(64));
    assert!(check(package, caller, &altered_reader).is_err());
    Ok(())
}
