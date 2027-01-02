//! Bounded metadata comparisons. The literal keys are input data, distinct
//! from the direct and package edges that authorize executable code.
use crate::canonical_ast::command_dispatch::Routes;
use crate::{invalid, Result};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn marker(value: &str) -> Option<&'static str> {
    static MARKERS: std::sync::OnceLock<BTreeSet<String>> = std::sync::OnceLock::new();
    if !value.starts_with("__route_") {
        return None;
    }
    MARKERS
        .get_or_init(|| {
            let mut entries = BTreeSet::from(["__route_contract".to_string()]);
            for index in 0..20 {
                for kind in ["key", "proto", "sig"] {
                    entries.insert(format!("__route_{kind}{index}"));
                }
            }
            entries
        })
        .get(value)
        .map(String::as_str)
}

pub(super) fn read(names: &BTreeMap<String, String>, full: bool) -> Result<Routes> {
    let value = |key: &str| -> Result<String> {
        let literal = names
            .get(key)
            .ok_or_else(|| invalid("missing dispatch field"))?;
        String::from_utf8(super::source_rewrite::bytes(literal)?)
            .map_err(|_| invalid("invalid dispatch field"))
    };
    let mut keys = Vec::new();
    let mut signatures = Vec::new();
    let manifest = crate::canonical_ast::file_acquisition::manifest();
    if full && value("__route_contract")? != crate::canonical_ast::bootstrap_stdio_forward::stdio_contract() {
        return Err(invalid("unexpected dispatch contract"));
    }
    for i in 0..20 {
        let key = value(&format!("__route_key{i}"))?;
        crate::check_hash(&key)?;
        if keys.contains(&key) {
            return Err(invalid("duplicate dispatch selector"));
        }
        keys.push(key);
        if full {
            let prototype = value(&format!("__route_proto{i}"))?;
            let digest = value(&format!("__route_sig{i}"))?;
            if crate::signature::digest(&manifest, &prototype) != digest {
                return Err(invalid("dispatch prototype digest mismatch"));
            }
            // The consumer compares raw signature bytes. They do not
            // introduce declarations, implementations or callable edges.
            crate::signature::decode_signature(&prototype)?;
            signatures.push((prototype, digest));
        }
    }
    Ok(Routes { keys, signatures })
}

pub(super) const FULL: &str = r#"{
    let __source_mode = if __implementation == b"__route_key0" { 4_u8 } else { 3_u8 };
    let __length = slice::len(__input);
    let mut __starts = [0 as USize; 8];
    let mut __ends = [0 as USize; 8];
    let mut __offset: USize = 0;
    let mut __field: USize = 0;
    while __field < 8 {
        let __end = call("__root_field_reader", "__scan_contract", __input, __offset);
        if __end > __length {
            return __vector_clone_path(b"");
        }
        __offset += 4;
        if __field == 0 || __field == 2 || __field == 3 || __field == 6 {
            if __end - __offset != 64 {
                return __vector_clone_path(b"");
            }
            let mut __byte = __offset;
            while __byte < __end {
                match __input[__byte] {
                    b'0'..=b'9' | b'a'..=b'f' => (),
                    _ => return __vector_clone_path(b""),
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
        return __vector_clone_path(b"");
    }
    let __source_signature = &__input[__starts[7]..__ends[7]];
    let __body = &__input[__starts[1]..__ends[1]];




    let __supported = match __implementation {
        b"__route_key0" => __source_signature == b"__route_proto0"
            && __signature == b"__route_sig0"
            && __contract == b"__route_contract",
        b"__route_key1" => __source_signature == b"__route_proto1"
            && __signature == b"__route_sig1"
            && __contract == b"__route_contract",
        b"__route_key2" => __source_signature == b"__route_proto2"
            && __signature == b"__route_sig2"
            && __contract == b"__route_contract",
        b"__route_key3" => __source_signature == b"__route_proto3"
            && __signature == b"__route_sig3"
            && __contract == b"__route_contract",
        b"__route_key4" => __source_signature == b"__route_proto4"
            && __signature == b"__route_sig4"
            && __contract == b"__route_contract",
        b"__route_key5" => __source_signature == b"__route_proto5"
            && __signature == b"__route_sig5"
            && __contract == b"__route_contract",
        b"__route_key6" => __source_signature == b"__route_proto6"
            && __signature == b"__route_sig6"
            && __contract == b"__route_contract",
        b"__route_key7" => __source_signature == b"__route_proto7"
            && __signature == b"__route_sig7"
            && __contract == b"__route_contract",
        b"__route_key8" => __source_signature == b"__route_proto8"
            && __signature == b"__route_sig8"
            && __contract == b"__route_contract",
        b"__route_key9" => __source_signature == b"__route_proto9"
            && __signature == b"__route_sig9"
            && __contract == b"__route_contract",
        b"__route_key10" => __source_signature == b"__route_proto10"
            && __signature == b"__route_sig10"
            && __contract == b"__route_contract",
        b"__route_key11" => __source_signature == b"__route_proto11"
            && __signature == b"__route_sig11"
            && __contract == b"__route_contract",
        b"__route_key12" => __source_signature == b"__route_proto12"
            && __signature == b"__route_sig12"
            && __contract == b"__route_contract",
        b"__route_key13" => __source_signature == b"__route_proto13"
            && __signature == b"__route_sig13"
            && __contract == b"__route_contract",
        b"__route_key14" => __source_signature == b"__route_proto14"
            && __signature == b"__route_sig14"
            && __contract == b"__route_contract",
        b"__route_key15" => __source_signature == b"__route_proto15"
            && __signature == b"__route_sig15"
            && __contract == b"__route_contract",
        b"__route_key16" => __source_signature == b"__route_proto16"
            && __signature == b"__route_sig16"
            && __contract == b"__route_contract",
        b"__route_key17" => __source_signature == b"__route_proto17"
            && __signature == b"__route_sig17"
            && __contract == b"__route_contract",
        b"__route_key18" => __source_signature == b"__route_proto18"
            && __signature == b"__route_sig18"
            && __contract == b"__route_contract",
        b"__route_key19" => __source_signature == b"__route_proto19"
            && __signature == b"__route_sig19"
            && __contract == b"__route_contract",
        _ => false,
    };
    if !__supported || __links != b"__guard_links" {
        return __vector_clone_path(b"");
    }
    call("__command_leaf_provider", "__scan_contract", __body)
}"#;

pub(super) const COMBINED: &str = r#"{
    if __full && (__implementation == b"__route_key0" || __implementation == b"__route_key1" || __implementation == b"__route_key2" || __implementation == b"__route_key3" || __implementation == b"__route_key4" || __implementation == b"__route_key5" || __implementation == b"__route_key6" || __implementation == b"__route_key7" || __implementation == b"__route_key8" || __implementation == b"__route_key9") || __implementation == b"__route_key10" || __implementation == b"__route_key11" || __implementation == b"__route_key12" || __implementation == b"__route_key13" || __implementation == b"__route_key14" || __implementation == b"__route_key15" || __implementation == b"__route_key16" || __implementation == b"__route_key17" || __implementation == b"__route_key18" || __implementation == b"__route_key19" {
        return call("__command_dispatch_provider", "__scan_contract", __input, __implementation, __contract, __signature, __links);
    }
    let __source_mode = 3_u8;
    let __length = slice::len(__input);
    let mut __starts = [0 as USize; 8];
    let mut __ends = [0 as USize; 8];
    let mut __offset: USize = 0;
    let mut __field: USize = 0;
    while __field < 8 {
        let __end = call("__root_field_reader", "__scan_contract", __input, __offset);
        if __end > __length {
            return __vector_clone_path(b"");
        }
        __offset += 4;
        if __field == 0 || __field == 2 || __field == 3 || __field == 6 {
            if __end - __offset != 64 {
                return __vector_clone_path(b"");
            }
            let mut __byte = __offset;
            while __byte < __end {
                match __input[__byte] {
                    b'0'..=b'9' | b'a'..=b'f' => (),
                    _ => return __vector_clone_path(b""),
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
        return __vector_clone_path(b"");
    }
    let __source_signature = &__input[__starts[7]..__ends[7]];
    let __body = &__input[__starts[1]..__ends[1]];



    call("__command_multi_provider", "__scan_contract", __body, __source_signature, __implementation, __signature, __links, __full)
}"#;

#[test]
fn dispatch_metadata_binds_each_selector_and_prototype() -> Result<()> {
    let mut names = BTreeMap::new();
    let bytes = |s: &str| proc_macro2::Literal::byte_string(s.as_bytes()).to_string();
    let signature = "(input: ByteSlice) -> ByteVec";
    let manifest = crate::canonical_ast::file_acquisition::manifest();
    let digest = crate::signature::digest(&manifest, signature);
    names.insert(
        "__route_contract".into(),
        bytes(crate::canonical_ast::bootstrap_stdio_forward::stdio_contract()),
    );
    for i in 0..20 {
        names.insert(format!("__route_key{i}"), bytes(&format!("{i:064x}")));
        names.insert(format!("__route_proto{i}"), bytes(signature));
        names.insert(format!("__route_sig{i}"), bytes(&digest));
    }
    assert_eq!(read(&names, true)?.keys.len(), 20);
    for (field, value) in [
        ("key2", format!("{:064x}", 0)),
        ("sig1", "42".repeat(32)),
        ("proto3", "(input: ByteSlice) -> Bool".into()),
        ("contract", "11".repeat(32)),
    ] {
        let mut changed = names.clone();
        changed.insert(format!("__route_{field}"), bytes(&value));
        assert!(read(&changed, true).is_err());
    }
    Ok(())
}
