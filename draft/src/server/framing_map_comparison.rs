//! U018 comparison of the archived string and integer map-entry renderer.
use super::{
    bootstrap_calls,
    bootstrap_lengths::{VARINT, WIRE_FIELD},
    bootstrap_path::{check_private, direct, requirement, PUSH, TO_VEC},
    callable_source,
    framing_decimal_comparison::EMITTER as DECIMAL,
    framing_json_comparison::EMITTER as JSON,
    framing_projection::{self, Bootstrap, OWNER},
    native, validation, Package, Result,
};
use quote::ToTokens;

pub(super) const ENTRY: &str = "c9fc831d7d10dcf0d454dabcf877c0cf2dd5d8a1fb6e5b1c7f8fb3cb9b492a7e";
// Reproduce with tests/framing_map_reference.py.
const REFERENCE_HASH: &str = "c109627a271e88b19d08d5d4bd8c7f6db58c45766631ca3e08989f561d46c010";

/// Match the full historical Rust body, including replacement of the borrowed prefix.
fn historical(item: &syn::ItemFn) -> Result<()> {
    let [name, field, json, varint, decimal, clone, push] =
        [ENTRY, WIRE_FIELD, JSON, VARINT, DECIMAL, TO_VEC, PUSH].map(native::source_symbol);
    let expected: syn::ItemFn = syn::parse_quote! {
        fn #name(input: &[u8], strings: bool, prefix: &[u8]) -> Vec<u8> {
            let mut output = #clone(&(prefix)[..]);
            let key = #field(input, 0usize);
            if key & 255 != 10 { return #clone(&(&b""[..])[..]); }
            let start = ((key >> 8) & 65535) as Usize;
            let end = start + ((key >> 24) as Usize);
            if start == end { return #clone(&(&b""[..])[..]); }
            output = #json(&input[start..end], &output[..]);
            if <[_]>::len(&(output)[..]) == 0 { return output; }
            #push(&mut (output), b':');
            let value = #field(input, end);
            if strings {
                if value & 255 != 18 { return #clone(&(&b""[..])[..]); }
                let start = ((value >> 8) & 65535) as Usize;
                let end = start + ((value >> 24) as Usize);
                if end != <[_]>::len(&(input)[..]) { return #clone(&(&b""[..])[..]); }
                return #json(&input[start..end], &output[..]);
            }
            if value == 0 {
                if end != <[_]>::len(&(input)[..]) { return #clone(&(&b""[..])[..]); }
                #push(&mut (output), b'0');
                return output;
            }
            if value & 255 != 16 || (((value >> 8) & 65535) as Usize) != <[_]>::len(&(input)[..]) {
                return #clone(&(&b""[..])[..]);
            }
            let number = #varint(&input[end + 1..]);
            if number > 4294967295 { return #clone(&(&b""[..])[..]); }
            #decimal(number, false, &output[..])
        }
    };
    if item.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(format!("changed historical map-entry renderer: {}", item.to_token_stream())));
    }
    Ok(())
}

/// Keep all incoming and outgoing requirements tied to the archived publication.
fn check_archive(package: &Package, bootstrap: &Bootstrap, file: &syn::File) -> Result<()> {
    check_private(package, bootstrap, OWNER, ENTRY, "(input: ByteSlice, strings: Bool, prefix: ByteSlice) -> ByteVec", 10, 6)?;
    if ![WIRE_FIELD, JSON, VARINT, DECIMAL].into_iter().all(|pin| direct(bootstrap, ENTRY, pin))
        || !native::slice_len_is_intrinsic(&package.manifest.language_version, &bootstrap.bindings.interfaces[ENTRY])
    {
        return Err(validation("changed map-entry local call or length intrinsic"));
    }
    let imports = bootstrap_calls::verification_vectors(package)?;
    for (id, name, proto) in [
        (TO_VEC, "stdlib.to_vec", "<T>(value: CloneSequence<T>) -> Vector<T>"),
        (PUSH, "stdlib.push_value", "<T>(output: MutVector<T>, value: T) -> Unit"),
    ] {
        if requirement(bootstrap, ENTRY, id, name, proto)? != imports[name] {
            return Err(validation("changed map-entry vector requirement"));
        }
    }
    historical(framing_projection::emitted(file, native::source_symbol(ENTRY))?)
}

/// Lower the archived caller with its original local and package requirements.
fn candidate(package: &Package, source: &str) -> Result<llmlang_spg::canonical_ast::ScalarBody> {
    let signature = package.function_signature(&package.tables["functions"][ENTRY]).map_err(validation)?;
    callable_source::project_with_imports(package, signature, source, &bootstrap_calls::verification_vectors(package)?)
}

/// Compare the original call sites with the independently encoded body.
pub(super) fn compare(package: &Package, bootstrap: &Bootstrap, file: &syn::File) -> Result<(String, String)> {
    check_archive(package, bootstrap, file)?;
    let source = package.tables["functions"][ENTRY]["canonical_body"].as_str()
        .ok_or_else(|| validation("missing archived map-entry body"))?;
    Ok((REFERENCE_HASH.into(), candidate(package, source)?.body_hash().map_err(validation)?))
}

/// Check both rendering modes and reject malformed call and replacement evidence.
#[test]
fn archived_map_entry_keeps_ordered_prefix_and_value_calls() -> Result<()> {
    use super::{native_projection::PACKAGES, Server};
    let package = Server::load_snapshot(&std::path::Path::new(PACKAGES).join(crate::framing_projection::ARCHIVE))?.0.package();
    let bootstrap = framing_projection::lower_entry(OWNER, &package)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    check_archive(&package, &bootstrap, &file)?;
    let source = package.tables["functions"][ENTRY]["canonical_body"].as_str().unwrap();
    let body = candidate(&package, source)?;
    assert_eq!(body.body_hash().map_err(validation)?, REFERENCE_HASH);
    let envelope = serde_json::to_value(llmlang_spg::canonical_ast::AstEnvelope {
        encoding_version: 1, body,
    })?;
    for (path, replacement) in [
        ("/body/statements/6/value/arguments/1/id", serde_json::json!(2)),
        ("/body/statements/6/value/reference/impl_hash", serde_json::json!(DECIMAL)),
        ("/body/statements/6/value/reference/required_contract_hash", serde_json::json!("0".repeat(64))),
        ("/body/statements/6/value/signature/argument_roles/1", serde_json::json!("exclusive")),
        ("/body/statements/13/initializer/reference/impl_hash", serde_json::json!(WIRE_FIELD)),
        ("/body/statements/15/value/reference/impl_hash", serde_json::json!(JSON)),
    ] {
        let mut altered = envelope.clone();
        *altered.pointer_mut(path).unwrap_or_else(|| panic!("missing test path {path}")) = replacement;
        assert!(llmlang_spg::semantic_identity::body_hash(&altered).is_err(), "{path}");
    }
    for (before, after) in [
        ("if key & 255 != 10", "if key & 255 != 18"),
        ("number > 4294967295", "number > 65535"),
        ("number, false, &output[..]", "number, true, &output[..]"),
    ] {
        let changed = source.replace(before, after);
        assert_ne!(source, changed);
        assert_ne!(candidate(&package, &changed)?.body_hash().map_err(validation)?, REFERENCE_HASH);
    }

    Ok(())
}

/// Run both renderer modes and their rejection cases against the historical executable.
#[test]
fn archived_map_entry_matches_string_and_unsigned_wire_examples() -> Result<()> {
    use super::{native_projection::PACKAGES, Server};
    use std::{path::Path, process::Command};

    let package = Server::load_snapshot(&Path::new(PACKAGES).join(crate::framing_projection::ARCHIVE))?.0.package();
    let bootstrap = framing_projection::lower_entry(OWNER, &package)?;
    let entry = native::source_symbol(ENTRY);
    let driver = quote::quote! {
        fn put_varint(mut value: u64, bytes: &mut Vec<u8>) {
            while value >= 128 {
                bytes.push((value as u8 & 127) | 128);
                value >>= 7;
            }
            bytes.push(value as u8);
        }

        fn key_wire(key: &[u8]) -> Vec<u8> {
            let mut bytes = vec![10];
            put_varint(key.len() as u64, &mut bytes);
            bytes.extend_from_slice(key);
            bytes
        }

        #[test]
        fn map_entry_wire_cases() {
            for (key, value, expected) in [
                (&b"key"[..], &b"value"[..], &b"{\"key\":\"value\""[..]),
                (b"q\"", b"\n", b"{\"q\\\"\":\"\\n\""),
                (b"empty", b"", b"{\"empty\":\"\""),
            ] {
                let mut wire = key_wire(key);
                wire.push(18);
                put_varint(value.len() as u64, &mut wire);
                wire.extend_from_slice(value);
                assert_eq!(#entry(&wire, true, b"{"), expected);
                assert!(#entry(&wire, false, b"{").is_empty());
                for end in 0..wire.len() {
                    assert!(#entry(&wire[..end], true, b"{").is_empty());
                }
                wire.push(0);
                assert!(#entry(&wire, true, b"{").is_empty());
            }
            for number in [0, 1, 127, 128, 16383, 16384, u32::MAX] {
                let mut wire = key_wire(b"n");
                wire.push(16);
                put_varint(u64::from(number), &mut wire);
                assert_eq!(#entry(&wire, false, b"{"), format!("{{\"n\":{number}").as_bytes());
                assert!(#entry(&wire, true, b"{").is_empty());
                wire.push(0);
                assert!(#entry(&wire, false, b"{").is_empty());
            }
            assert_eq!(#entry(&key_wire(b"n"), false, b"{"), b"{\"n\":0");
            assert!(#entry(&key_wire(b""), false, b"{").is_empty());
            assert!(#entry(&key_wire(&[255]), false, b"{").is_empty());
            let mut too_wide = key_wire(b"n");
            too_wide.push(16);
            put_varint(u64::from(u32::MAX) + 1, &mut too_wide);
            assert!(#entry(&too_wide, false, b"{").is_empty());
        }
    };
    let dir = super::tests::private_state_directory();
    let source = dir.path().join("framing-map.rs");
    let binary = dir.path().join("framing-map");
    std::fs::write(&source, format!("{}\n{driver}", bootstrap.output.source))?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for opt in ["opt-level=0", "opt-level=3"] {
        let built = Command::new(&rustc).args(["--edition=2021", "--test", "-C", opt])
            .arg(&source).arg("-o").arg(&binary).output()?;
        assert!(built.status.success(), "{opt}: {}", String::from_utf8_lossy(&built.stderr));
        let observed = Command::new(&binary).arg("map_entry_wire_cases").output()?;
        assert!(observed.status.success(), "{opt}: {}", String::from_utf8_lossy(&observed.stdout));
    }
    Ok(())
}
