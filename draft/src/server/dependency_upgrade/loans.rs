//! Conditional byte-transfer proof. The model is obtained by replaying a
//! registered correspondence, never from an assertion in a candidate report.
use super::*;
use crate::{dependent_buffer_source::ForwardedFrame, dependent_syscall::OrdinaryTransfer};
use llmlang_spg::canonical_ast::dependent_call::{extent, ExtentAccess};

/// No variance rule is registered for moving, borrowing, callable safety,
/// suspension or dependent buffer slots. Require the resolved boundary
/// itself to agree, separately from proving value and frame guarantees.
pub(super) fn boundary(
    required: &llmlang_spg::FunctionSignature,
    public: &llmlang_spg::FunctionSignature,
    implementation: &llmlang_spg::FunctionSignature,
) -> Result<String> {
    let loans = extent::entry_loans(required).map_err(validation)?;
    for actual in [public, implementation] {
        if required.callable_kind() != actual.callable_kind()
            || required.typed["safety"] != actual.typed["safety"]
        {
            return Err(validation("callable safety or suspension premise changed"));
        }
        if extent::entry_loans(actual).map_err(validation)? != loans {
            return Err(validation(
                "dependent loan access or extent premise changed",
            ));
        }
        if actual != required {
            return Err(validation("exact callable ownership or type changed"));
        }
    }
    hash(&("llmlang-callable-boundary/v1", &required.typed, loans))
}

pub(crate) fn check(signature: &llmlang_spg::FunctionSignature, reviewed: &Value) -> Result<Value> {
    let transfer: OrdinaryTransfer =
        serde_json::from_value(reviewed["conditional_transfer"].clone())?;
    let loans = extent::entry_loans(signature).map_err(validation)?;
    let [loan] = loans.as_slice() else {
        return Err(validation(
            "reviewed transfer requires one exact entry loan",
        ));
    };
    let writable = loan.requires == ExtentAccess::ExclusiveWritableRange;
    if transfer.buffer_parameter != loan.buffer_parameter
        || transfer.count_parameter != loan.extent_parameter
        || transfer.requires_writable_buffer != writable
    {
        return Err(validation(
            "transfer changed the buffer access or extent premise",
        ));
    }
    // A count bound alone gives no information about suffix preservation.
    // The admitted read model requires the frame on success only.
    let frame = writable.then_some(ForwardedFrame::PreserveReadSuffix {
        buffer_parameter: loan.buffer_parameter,
        count_parameter: loan.extent_parameter,
    });
    if transfer.successful_read_frame != frame {
        return Err(validation("transfer changed the successful read frame"));
    }
    let digest = |name: &str| {
        reviewed[name]
            .as_str()
            .filter(|s| llmlang_spg::check_hash(s).is_ok())
            .ok_or_else(|| validation(format!("missing transfer {name}")))
    };
    Ok(
        json!({"entry_loan":loan,"transfer":transfer,"catalog_digest":digest("catalog_digest")?,
        "correspondence_query_hash":digest("query_hash")?}),
    )
}

#[test]
fn exact_loan_access_extent_and_frame_are_independent() -> Result<()> {
    let manifest = llmlang_spg::Manifest {
        language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    };
    let signature = |ty: &str| {
        llmlang_spg::parse_function_signature(
            &manifest,
            &format!("(fd: U32, buf: {ty}<count>, count: USize) -> I64"),
        )
        .map_err(validation)
    };
    let writable = signature("WriteBuffer")?;
    let readable = signature("ReadBuffer")?;
    boundary(&readable, &readable, &readable)?;
    assert!(boundary(&readable, &writable, &writable)
        .unwrap_err()
        .message
        .contains("loan access"));
    assert!(boundary(&writable, &writable, &readable)
        .unwrap_err()
        .message
        .contains("loan access"));
    let reviewed = json!({"catalog_digest":"aa".repeat(32),"query_hash":"bb".repeat(32),
        "conditional_transfer":{"buffer_parameter":1,"count_parameter":2,
            "requires_writable_buffer":true, "result":{"success_cap":2147479552,"errno_range":[-4095,-1]},
            "successful_read_frame":{"kind":"preserve_read_suffix","buffer_parameter":1,"count_parameter":2}}});
    check(&writable, &reviewed)?;
    assert!(check(&readable, &reviewed)
        .unwrap_err()
        .message
        .contains("access"));
    for (field, value, message) in [
        ("count_parameter", json!(0), "extent"),
        ("buffer_parameter", json!(2), "extent"),
        ("requires_writable_buffer", json!(false), "access"),
        ("successful_read_frame", Value::Null, "frame"),
        (
            "successful_read_frame",
            json!({"kind":"preserve_read_suffix","buffer_parameter":1,"count_parameter":0}),
            "frame",
        ),
    ] {
        let mut changed = reviewed.clone();
        changed["conditional_transfer"][field] = value;
        assert!(check(&writable, &changed)
            .unwrap_err()
            .message
            .contains(message));
    }
    let mut write = reviewed;
    write["conditional_transfer"]["requires_writable_buffer"] = json!(false);
    write["conditional_transfer"]["successful_read_frame"] = Value::Null;
    check(&readable, &write)?;
    Ok(())
}
