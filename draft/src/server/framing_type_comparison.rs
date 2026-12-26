//! U018 comparison and native observations for the archived field-type renderer.
use super::{
    bootstrap_calls,
    bootstrap_lengths::WIRE_FIELD,
    callable_source,
    bootstrap_path::{check_private, direct, requirement, EXTEND, PUSH, TO_VEC},
    framing_projection::{self, Bootstrap, HEX, OWNER},
    native, validation, Package, Result,
};
use quote::ToTokens;

pub(super) const RENDER: &str = "445c65fec259ecd3a5462c03feea16d6ec79c700939a9114ef20a4c4f32eb36e";
// Reproduce with tests/framing_type_reference.py.
const REFERENCE_HASH: &str = "4b1170ac3b179800dfb5ad040542c4236b5765a6245cfc69fc09e03c16cad43d";

/// Compare the archived field extraction, literal cases and vector writes.
fn historical(item: &syn::ItemFn) -> Result<()> {
    let [render, field, hex, clone, push, extend] = [RENDER, WIRE_FIELD, HEX, TO_VEC, PUSH, EXTEND].map(native::source_symbol);
    let expected: syn::ItemFn = syn::parse_quote! {
        fn #render(input: &[u8]) -> Vec<u8> {
            let field = #field(input, 0usize);
            let start = ((field >> 8) & 65535) as Usize;
            let end = start + ((field >> 24) as Usize);
            if end != <[_]>::len(&(input)[..]) { return #clone(&(&b""[..])[..]); }
            let value = &input[start..end];
            let mut output = #clone(&(&b""[..])[..]);
            if field & 255 == 10 && (value == b"Bool" || value == b"I32" || value == b"U8" || value == b"U64") {
                #push(&mut (output), b'"');
                #extend(&mut (output), &(value)[..]);
                #push(&mut (output), b'"');
            } else if field & 255 == 34 && #hex(value) {
                #extend(&mut (output), &(b"{\"constant_hash\":\"")[..]);
                #extend(&mut (output), &(value)[..]);
                #extend(&mut (output), &(b"\"}")[..]);
            }
            output
        }
    };
    if item.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(format!("changed archived field-type renderer: {}", item.to_token_stream())));
    }
    Ok(())
}

/// Resolve the original direct and package requirements before projecting the caller.
fn check_archive(package: &Package, bootstrap: &Bootstrap, file: &syn::File) -> Result<()> {
    check_private(package, bootstrap, OWNER, RENDER, "(input: ByteSlice) -> ByteVec", 2, 5)?;
    if !direct(bootstrap, RENDER, WIRE_FIELD) || !direct(bootstrap, RENDER, HEX)
        || !native::slice_len_is_intrinsic(&package.manifest.language_version, &bootstrap.bindings.interfaces[RENDER])
    {
        return Err(validation("changed archived field-type helper resolution"));
    }
    let imports = bootstrap_calls::verification_vectors(package)?;
    for (id, name, prototype) in [
        (TO_VEC, "stdlib.to_vec", "<T>(value: CloneSequence<T>) -> Vector<T>"),
        (PUSH, "stdlib.push_value", "<T>(output: MutVector<T>, value: T) -> Unit"),
        (EXTEND, "stdlib.extend_from_slice", "<T>(output: MutVector<T>, source: CloneSequence<T>) -> Unit"),
    ] {
        if requirement(bootstrap, RENDER, id, name, prototype)? != imports[name] {
            return Err(validation("changed archived vector call requirement"));
        }
    }
    historical(framing_projection::emitted(file, native::source_symbol(RENDER))?)?;
    Ok(())
}

/// Project the archived caller with the original local and package requirements.
fn candidate(package: &Package, source: &str) -> Result<String> {
    let imports = bootstrap_calls::verification_vectors(package)?;
    let signature = package.function_signature(&package.tables["functions"][RENDER]).map_err(validation)?;
    callable_source::project_with_imports(package, signature, source, &imports)?
        .body_hash().map_err(validation)
}

/// Compare the archived emission and independently encoded semantic body.
pub(super) fn compare(package: &Package, bootstrap: &Bootstrap, file: &syn::File) -> Result<(String, String)> {
    check_archive(package, bootstrap, file)?;
    let source = package.tables["functions"][RENDER]["canonical_body"].as_str()
        .ok_or_else(|| validation("missing archived field-type renderer source"))?;
    Ok((REFERENCE_HASH.into(), candidate(package, source)?))
}

/// Check native behavior and the exact typed comparison at the packed field.
#[test]
fn archived_field_type_renders_literals_and_rejects_unknown_fields() -> Result<()> {
    use llmlang_spg::canonical_ast::{parse_body_type_annotation, DirectCallSignature};
    use std::{path::Path, process::Command};
    use super::{native_projection::PACKAGES, Server};

    let package = Server::load_snapshot(&Path::new(PACKAGES).join(crate::framing_projection::ARCHIVE))?.0.package();
    let bootstrap = framing_projection::lower_entry(OWNER, &package)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    check_archive(&package, &bootstrap, &file)?;

    let reader = package.function_signature(&package.tables["functions"][WIRE_FIELD]).map_err(validation)?;
    assert_eq!(llmlang_spg::function_signature_text(&reader.typed).map_err(validation)?,
        "(input: ByteSlice, cursor: Usize) -> U64");
    let parse = |text| parse_body_type_annotation(text).map_err(validation);
    let parameters = vec![parse("ByteSlice")?, parse("Usize")?];
    let result = parse("U64")?;
    assert!(DirectCallSignature::borrowed(parameters, result).is_ok());
    let original = package.tables["functions"][RENDER]["canonical_body"].as_str().unwrap();
    assert_eq!(candidate(&package, original)?, REFERENCE_HASH);
    for (before, after) in [("65535", "32767"), ("field & 255 == 34", "field & 255 == 18")] {
        let changed = original.replace(before, after);
        assert_ne!(changed, original);
        assert_ne!(candidate(&package, &changed)?, REFERENCE_HASH);
    }
    let substituted = original.replace(WIRE_FIELD, super::bootstrap_lengths::SPAN);
    assert_ne!(substituted, original);
    assert!(candidate(&package, &substituted).is_err());

    let renderer = native::source_symbol(RENDER);
    let driver = quote::quote! {
        #[test]
        fn framing_type_vectors() {
            for (field_type, expected) in [
                (&b"Bool"[..], &b"\"Bool\""[..]), (b"I32", b"\"I32\""),
                (b"U8", b"\"U8\""), (b"U64", b"\"U64\""),
                (b"I64", b""), (b"U16", b""), (b"bool", b""), (b"", b""),
            ] {
                let wire = [&[10u8, field_type.len() as u8], field_type].concat();
                assert_eq!(#renderer(&wire), expected);
                let mut trailing = wire.clone();
                trailing.push(0);
                assert!(#renderer(&trailing).is_empty());
                for end in 0..wire.len() {
                    assert!(#renderer(&wire[..end]).is_empty());
                }
            }
            let hash = "0123456789abcdef".repeat(4);
            let expected = format!("{{\"constant_hash\":\"{hash}\"}}");
            let accepted = [&[34u8, 64], hash.as_bytes()].concat();
            assert_eq!(#renderer(&accepted), expected.into_bytes());
            for position in 2..accepted.len() {
                let mut invalid = accepted.clone();
                invalid[position] = b'A';
                assert!(#renderer(&invalid).is_empty());
            }
            let different_tag = [&[18u8, 64], hash.as_bytes()].concat();
            assert!(#renderer(&different_tag).is_empty());
            assert!(#renderer(&[34, 0x80]).is_empty());
        }
    };
    let directory = super::tests::private_state_directory();
    let source = directory.path().join("framing-type.rs");
    let executable = directory.path().join("framing-type");
    std::fs::write(&source, format!("{}\n{driver}", bootstrap.output.source))?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for opt in ["opt-level=0", "opt-level=3"] {
        let built = Command::new(&rustc).args(["--edition=2021", "--test", "-C", opt])
            .arg(&source).arg("-o").arg(&executable).output()?;
        assert!(built.status.success(), "{opt}: {}", String::from_utf8_lossy(&built.stderr));
        let observed = Command::new(&executable).arg("framing_type_vectors").output()?;
        assert!(observed.status.success(), "{opt}: {}", String::from_utf8_lossy(&observed.stdout));
    }
    Ok(())
}
