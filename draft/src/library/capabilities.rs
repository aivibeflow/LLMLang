//! ADR-076 textual vocabulary. Registration does not grant availability.
pub const NAMES: &[&str] = &[
    "hw.interrupts",
    "hw.mmio",
    "hw.port_io",
    "lang.atomic.cas.16",
    "lang.atomic.cas.32",
    "lang.atomic.cas.64",
    "lang.atomic.cas.8",
    "lang.atomic.cas.bool",
    "lang.atomic.exchange.16",
    "lang.atomic.exchange.32",
    "lang.atomic.exchange.64",
    "lang.atomic.exchange.8",
    "lang.atomic.exchange.bool",
    "lang.atomic.fence",
    "lang.atomic.fetch.add.16",
    "lang.atomic.fetch.add.32",
    "lang.atomic.fetch.add.64",
    "lang.atomic.fetch.add.8",
    "lang.atomic.fetch.and.16",
    "lang.atomic.fetch.and.32",
    "lang.atomic.fetch.and.64",
    "lang.atomic.fetch.and.8",
    "lang.atomic.fetch.max_signed.16",
    "lang.atomic.fetch.max_signed.32",
    "lang.atomic.fetch.max_signed.64",
    "lang.atomic.fetch.max_signed.8",
    "lang.atomic.fetch.max_unsigned.16",
    "lang.atomic.fetch.max_unsigned.32",
    "lang.atomic.fetch.max_unsigned.64",
    "lang.atomic.fetch.max_unsigned.8",
    "lang.atomic.fetch.min_signed.16",
    "lang.atomic.fetch.min_signed.32",
    "lang.atomic.fetch.min_signed.64",
    "lang.atomic.fetch.min_signed.8",
    "lang.atomic.fetch.min_unsigned.16",
    "lang.atomic.fetch.min_unsigned.32",
    "lang.atomic.fetch.min_unsigned.64",
    "lang.atomic.fetch.min_unsigned.8",
    "lang.atomic.fetch.or.16",
    "lang.atomic.fetch.or.32",
    "lang.atomic.fetch.or.64",
    "lang.atomic.fetch.or.8",
    "lang.atomic.fetch.sub.16",
    "lang.atomic.fetch.sub.32",
    "lang.atomic.fetch.sub.64",
    "lang.atomic.fetch.sub.8",
    "lang.atomic.fetch.xor.16",
    "lang.atomic.fetch.xor.32",
    "lang.atomic.fetch.xor.64",
    "lang.atomic.fetch.xor.8",
    "lang.atomic.load.16",
    "lang.atomic.load.32",
    "lang.atomic.load.64",
    "lang.atomic.load.8",
    "lang.atomic.load.bool",
    "lang.atomic.store.16",
    "lang.atomic.store.32",
    "lang.atomic.store.64",
    "lang.atomic.store.8",
    "lang.atomic.store.bool",
    "lang.atomic.value.16",
    "lang.atomic.value.32",
    "lang.atomic.value.64",
    "lang.atomic.value.8",
    "lang.atomic.value.bool",
    "lang.cleanup",
    "lang.indirect_call",
    "lang.recursion",
    "lang.static.package",
    "lang.task_stackful",
    "lang.task_stackless",
    "lang.type.f16",
    "lang.type.f32",
    "lang.type.f64",
    "lang.type.f80",
    "lang.type.f8e4m3fn",
    "lang.type.f8e5m2",
    "lang.type.i64",
    "lang.type.u64",
    "lang.utf8.constant",
    "lang.vector.i16x8",
    "lang.vector.i32x4",
    "lang.vector.u8x16",
];

pub fn validate(names: &[String]) -> Result<(), String> {
    for name in names {
        if NAMES.binary_search(&name.as_str()).is_err() {
            return Err(format!("unknown only_features name {name:?}"));
        }
    }
    for pair in names.windows(2) {
        if pair[0] >= pair[1] {
            return Err(format!(
                "duplicate or unsorted only_features name {:?}",
                pair[1]
            ));
        }
    }
    Ok(())
}

pub(crate) fn check_rule(row: &serde_json::Value, unified: bool) -> super::Result<()> {
    if row["kind"] != "only_features" && row.get("allowed_features").is_none() {
        return Ok(());
    }
    if !unified
        || row["kind"] != "only_features"
        || ["predicate", "error_label", "check_boundary"]
            .iter()
            .any(|key| row.get(*key).is_some())
    {
        return Err(super::invalid(
            "expected unified only_features rule without predicate, boundary or label",
        ));
    }
    let names: Vec<String> = serde_json::from_value(row["allowed_features"].clone())
        .map_err(|_| super::invalid("expected only_features string array"))?;
    validate(&names).map_err(super::invalid)
}
