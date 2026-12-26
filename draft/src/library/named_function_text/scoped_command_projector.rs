//! Closed named forms for source emission of one current projector.
use super::source_rewrite::bytes;
use crate::{
    canonical_ast::{scoped_command_projector::ScopedProjector, DirectCall},
    Result,
};
use std::collections::BTreeMap;

pub(super) const BOUNDED_MARKER: &str = "__scoped_projector_bounded_rust";

pub(super) const BYTE_MARKERS: &[&str] = &[
    "__scoped_projector_pin",
    "__scoped_projector_signature",
    "__scoped_projector_contract",
    "__scoped_projector_links",
    "__scoped_projector_body",
    "__scoped_projector_rust",
    BOUNDED_MARKER,
];

pub(super) const SOURCE: &str = r#"{
    if __implementation != b"__scoped_projector_pin" {
        return call("__command_dispatch_provider", "__scan_contract", __input, __implementation, __contract, __signature, __links, __full);
    }
    if !__full {
        return stdlib::to_vec(b"");
    }
    let __source_mode = 4_u8;
    let __length = slice::len(__input);
    let mut __starts = [0 as USize; 8];
    let mut __ends = [0 as USize; 8];
    let mut __offset: USize = 0;
    let mut __field: USize = 0;
    while __field < 8 {
        let __end = call("__root_field_reader", "__scan_contract", __input, __offset);
        if __end > __length {
            return stdlib::to_vec(b"");
        }
        __offset += 4;
        if __field == 0 || __field == 2 || __field == 3 || __field == 6 {
            if __end - __offset != 64 {
                return stdlib::to_vec(b"");
            }
            let mut __byte = __offset;
            while __byte < __end {
                match __input[__byte] {
                    b'0'..=b'9' | b'a'..=b'f' => (),
                    _ => return stdlib::to_vec(b""),
                }
                __byte += 1;
            }
        }
        __starts[__field] = __offset;
        __ends[__field] = __end;
        __offset = __end;
        __field += 1;
    }

    let __platform_ok = if __source_mode == 4 {
        &__input[__starts[4]..__ends[4]] == b"x86_64" && &__input[__starts[5]..__ends[5]] == b"linux"
    } else {
        __starts[4] == __ends[4] && __starts[5] == __ends[5]
    };
    if __offset != __length || !__platform_ok
        || &__input[__starts[0]..__ends[0]] != __implementation
        || &__input[__starts[2]..__ends[2]] != __contract
        || &__input[__starts[3]..__ends[3]] != __signature
        || &__input[__starts[6]..__ends[6]] != __signature {
        return stdlib::to_vec(b"");
    }
    let __source_signature = &__input[__starts[7]..__ends[7]];
    let __body = &__input[__starts[1]..__ends[1]];
    if __contract != b"__scoped_projector_contract" {
        return stdlib::to_vec(b"");
    }
    if __signature != b"__scoped_projector_signature" {
        return stdlib::to_vec(b"");
    }
    if __links != b"__scoped_projector_links" {
        return stdlib::to_vec(b"");
    }
    if __source_signature != b"(input: ByteSlice, implementation: ByteSlice, contract: ByteSlice, signature: ByteSlice, source_mode: U8, links: ByteSlice) -> ByteVec" {
        return stdlib::to_vec(b"");
    }
    if __body != b"__scoped_projector_body" {
        return stdlib::to_vec(b"");
    }
    stdlib::to_vec(b"__scoped_projector_rust")
}"#;

/// Build the opt-in grammar from the full-only form without changing its bytes.
pub(super) fn bounded_source() -> &'static str {
    static BOUNDED_SOURCE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    BOUNDED_SOURCE.get_or_init(|| {
        let legacy_refusal = "    if !__full {\n        return stdlib::to_vec(b\"\");\n    }\n";
        let full_tail = "    stdlib::to_vec(b\"__scoped_projector_rust\")\n}";
        let bounded_tail = concat!(
            "    if __full {\n        return stdlib::to_vec(b\"__scoped_projector_rust\");\n    }\n",
            "    stdlib::to_vec(b\"__scoped_projector_bounded_rust\")\n}",
        );
        let without_refusal = SOURCE.replacen(legacy_refusal, "", 1);
        assert_ne!(without_refusal, SOURCE, "missing fixed scoped full-only refusal");
        let source = without_refusal.replacen(full_tail, bounded_tail, 1);
        assert_ne!(source, without_refusal, "missing fixed scoped output position");
        source
    })
}

pub(super) fn read(names: &BTreeMap<String, String>) -> Result<ScopedProjector> {
    let data = |marker: &str| bytes(&names[marker]);
    let direct = |marker: &str| DirectCall {
        impl_hash: names[marker].clone(),
        required_contract_hash: names["__scan_contract"].clone(),
    };
    Ok(ScopedProjector {
        implementation: data("__scoped_projector_pin")?,
        signature: data("__scoped_projector_signature")?,
        contract: data("__scoped_projector_contract")?,
        canonical_body: data("__scoped_projector_body")?,
        links: data("__scoped_projector_links")?,
        rust: data("__scoped_projector_rust")?,
        bounded_rust: names
            .get(BOUNDED_MARKER)
            .map(|text| bytes(text))
            .transpose()?,
        fallback: direct("__command_dispatch_provider"),
        field: direct("__root_field_reader"),
    })
}
