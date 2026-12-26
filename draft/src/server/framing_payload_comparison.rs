//! U018 comparison for rendering an archived format and opaque byte payload.
use super::{
    bootstrap_calls,
    bootstrap_lengths::WIRE_SPAN,
    bootstrap_path::{check_private, direct, requirement, EXTEND, PUSH, TO_VEC},
    callable_source, framing_json_comparison::EMITTER as JSON,
    framing_projection::{self, Bootstrap, OWNER},
    native, validation, Package, Result,
};
use quote::{quote, ToTokens};
use syn::{Expr, Stmt};

pub(super) const PAYLOAD: &str = "c1d64056d7e173fa49d4275ebc24f629fff935c6f9061dcb77889281798ea72b";
// Reproduce with tests/framing_payload_reference.py.
const REFERENCE_HASH: &str = "bdc710f81ccc24b929da4aae8aaa6a38c0a6c6b2dba650633b1a053f03d3af52";

/// Check the complete historical emission, including the three-byte grouping and both padding sites.
fn historical(item: &syn::ItemFn) -> Result<()> {
    let [name, span, json, clone, append, push] = [PAYLOAD, WIRE_SPAN, JSON, TO_VEC, EXTEND, PUSH].map(native::source_symbol);
    let expected: syn::ItemFn = syn::parse_quote! {
        fn #name(input: &[u8], prefix: &[u8]) -> Vec<u8> {
            let field = #span(input, 0usize, 10u8);
            if field == 0 { return #clone(&(&b""[..])[..]); }
            let start = (field >> 32) as Usize;
            let end = start + ((field as u32) as Usize);
            let format = &input[start..end];
            if <[_]>::len(&(format)[..]) == 0 { return #clone(&(&b""[..])[..]); }
            let mut i: Usize = 0;
            while i < <[_]>::len(&(format)[..]) {
                if format[i] < 33 || format[i] > 126 { return #clone(&(&b""[..])[..]); }
                i += 1;
            }
            let field = #span(input, end, 18u8);
            let start = (field >> 32) as Usize;
            let end = start + ((field as u32) as Usize);
            if field == 0 || end != <[_]>::len(&(input)[..]) { return #clone(&(&b""[..])[..]); }
            let payload = &input[start..end];
            let mut output = #clone(&(prefix)[..]);
            #append(&mut (output), &(b"{\"format\":")[..]);
            output = #json(format, &output[..]);
            if <[_]>::len(&(output)[..]) == 0 { return output; }
            #append(&mut (output), &(b",\"payload\":\"")[..]);
            let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
            let mut i: Usize = 0;
            let length = <[_]>::len(&(payload)[..]);
            while i < length {
                let first = payload[i] as Usize;
                let second = if i + 1 < length { payload[i + 1] as Usize } else { 0 };
                let third = if i + 2 < length { payload[i + 2] as Usize } else { 0 };
                #push(&mut (output), alphabet[first >> 2]);
                #push(&mut (output), alphabet[((first & 3) << 4) | (second >> 4)]);
                #push(&mut (output), if i + 1 < length { alphabet[((second & 15) << 2) | (third >> 6)] } else { b'=' });
                #push(&mut (output), if i + 2 < length { alphabet[third & 63] } else { b'=' });
                i += 3;
            }
            #append(&mut (output), &(b"\"}")[..]);
            output
        }
    };
    if item.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(format!("changed archived opaque payload renderer: {}", item.to_token_stream())));
    }
    Ok(())
}

/// Keep the group's guards and stride, using U64 lanes for the x86-64 word operations.
fn candidate(package: &Package, source: &str) -> Result<llmlang_spg::canonical_ast::ScalarBody> {
    let signature = package.function_signature(&package.tables["functions"][PAYLOAD]).map_err(validation)?;
    let mut block: syn::Block = syn::parse_str(source).map_err(validation)?;
    let [head @ .., Stmt::Expr(Expr::While(group), None), suffix, result] = block.stmts.as_slice() else {
        return Err(validation("missing archived payload group loop"));
    };
    if !group.attrs.is_empty() || group.label.is_some() || group.cond.to_token_stream().to_string() != quote!(i < length).to_string() {
        return Err(validation("changed archived payload group guard"));
    }
    let [first, second, third, one, two, three, four, step] = group.body.stmts.as_slice() else {
        return Err(validation("changed archived payload group"));
    };
    let expected = [
        quote!(let first = payload[i] as Usize;),
        quote!(let second = if i + 1 < length { payload[i + 1] as Usize } else { 0 };),
        quote!(let third = if i + 2 < length { payload[i + 2] as Usize } else { 0 };),
        quote!(stdlib::push_value(output, alphabet[first >> 2]);),
        quote!(stdlib::push_value(output, alphabet[((first & 3) << 4) | (second >> 4)]);),
        quote!(stdlib::push_value(output, if i + 1 < length { alphabet[((second & 15) << 2) | (third >> 6)] } else { b'=' });),
        quote!(stdlib::push_value(output, if i + 2 < length { alphabet[third & 63] } else { b'=' });),
    ];
    if [first, second, third, one, two, three, four].into_iter().zip(expected)
        .any(|(actual, expected)| actual.to_token_stream().to_string() != expected.to_string())
    {
        return Err(validation("changed archived Base64 read or output operand"));
    }
    block = syn::parse_quote!({
        #(#head)*
        loop {
            if !(i < length) { break; }
            let first = payload[i] as U64;
            let mut second: U64 = 0;
            if i + 1 < length { second = payload[i + 1] as U64; }
            let mut third: U64 = 0;
            if i + 2 < length { third = payload[i + 2] as U64; }
            let first_digit = alphabet[(first >> 2) as Usize];
            stdlib::push_value(output, first_digit);
            let second_digit = alphabet[(((first & 3) << 4) | (second >> 4)) as Usize];
            stdlib::push_value(output, second_digit);
            let mut third_digit = b'=';
            if i + 1 < length { third_digit = alphabet[(((second & 15) << 2) | (third >> 6)) as Usize]; }
            stdlib::push_value(output, third_digit);
            let mut fourth_digit = b'=';
            if i + 2 < length { fourth_digit = alphabet[(third & 63) as Usize]; }
            stdlib::push_value(output, fourth_digit);
            #step
        }
        #suffix
        #result
    });
    callable_source::project_with_imports(package, signature, &block.to_token_stream().to_string(),
        &bootstrap_calls::verification_vectors(package)?)
}

/// Keep the wire-span and JSON calls and the three original stdlib requirements.
fn check_archive(package: &Package, bootstrap: &Bootstrap, file: &syn::File) -> Result<()> {
    check_private(package, bootstrap, OWNER, PAYLOAD, "(input: ByteSlice, prefix: ByteSlice) -> ByteVec", 1, 5)?;
    if !direct(bootstrap, PAYLOAD, WIRE_SPAN) || !direct(bootstrap, PAYLOAD, JSON)
        || !native::slice_len_is_intrinsic(&package.manifest.language_version, &bootstrap.bindings.interfaces[PAYLOAD])
    {
        return Err(validation("changed payload renderer local calls"));
    }
    let imports = bootstrap_calls::verification_vectors(package)?;
    for (id, name, prototype) in [
        (TO_VEC, "stdlib.to_vec", "<T>(value: CloneSequence<T>) -> Vector<T>"),
        (PUSH, "stdlib.push_value", "<T>(output: MutVector<T>, value: T) -> Unit"),
        (EXTEND, "stdlib.extend_from_slice", "<T>(output: MutVector<T>, source: CloneSequence<T>) -> Unit"),
    ] {
        if requirement(bootstrap, PAYLOAD, id, name, prototype)? != imports[name] {
            return Err(validation("changed payload renderer vector requirement"));
        }
    }
    historical(framing_projection::emitted(file, native::source_symbol(PAYLOAD))?)
}

/// Compare the archived emission with the independently encoded renderer body.
pub(super) fn compare(package: &Package, bootstrap: &Bootstrap, file: &syn::File) -> Result<(String, String)> {
    check_archive(package, bootstrap, file)?;
    let source = package.tables["functions"][PAYLOAD]["canonical_body"].as_str()
        .ok_or_else(|| validation("missing archived payload renderer"))?;
    Ok((REFERENCE_HASH.into(), candidate(package, source)?.body_hash().map_err(validation)?))
}

/// Check the typed projection and distinguish changed tags, stride and padding.
#[test]
fn archived_payload_renderer_keeps_wire_spans_and_padding() -> Result<()> {
    use super::{native_projection::PACKAGES, Server};
    let package = Server::load_snapshot(&std::path::Path::new(PACKAGES).join(crate::framing_projection::ARCHIVE))?.0.package();
    let bootstrap = framing_projection::lower_entry(OWNER, &package)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    check_archive(&package, &bootstrap, &file)?;
    let source = package.tables["functions"][PAYLOAD]["canonical_body"].as_str().unwrap();
    assert_eq!(candidate(&package, source)?.body_hash().map_err(validation)?, REFERENCE_HASH);
    for (before, after) in [("0usize, 10u8", "0usize, 11u8"), ("i += 3", "i += 2"), ("format[i] < 33", "format[i] < 34")] {
        let changed = source.replace(before, after);
        assert_ne!(changed, source);
        assert_ne!(candidate(&package, &changed)?.body_hash().map_err(validation)?, REFERENCE_HASH);
    }
    let changed = source.replace("else { b'=' }", "else { b'_' }");
    assert_ne!(changed, source);
    assert!(candidate(&package, &changed).is_err());
    Ok(())
}

/// Observe the historical renderer on the full groups, both tails and malformed framing.
#[test]
fn archived_payload_renderer_matches_base64_and_format_examples() -> Result<()> {
    use super::{native_projection::PACKAGES, Server};
    use std::{path::Path, process::Command};

    let package = Server::load_snapshot(&Path::new(PACKAGES).join(crate::framing_projection::ARCHIVE))?.0.package();
    let bootstrap = framing_projection::lower_entry(OWNER, &package)?;
    let name = native::source_symbol(PAYLOAD);
    let driver = quote! {
        fn wire(format: &[u8], payload: &[u8]) -> Vec<u8> {
            let mut result = vec![10, format.len() as u8];
            result.extend_from_slice(format);
            result.extend_from_slice(&[18, payload.len() as u8]);
            result.extend_from_slice(payload);
            result
        }

        #[test]
        fn payload_renderer_examples() {
            for (data, encoded) in [
                (&b""[..], ""), (b"f", "Zg=="), (b"fo", "Zm8="), (b"foo", "Zm9v"),
                (b"foob", "Zm9vYg=="), (b"fooba", "Zm9vYmE="), (b"foobar", "Zm9vYmFy"),
                (&[255, 255, 255], "////"), (&[251, 255], "+/8="),
            ] {
                let frame = wire(b"proof", data);
                let expected = format!("prefix:{{\"format\":\"proof\",\"payload\":\"{encoded}\"}}");
                assert_eq!(#name(&frame, b"prefix:"), expected.as_bytes());
                for cut in 0..frame.len() {
                    assert!(#name(&frame[..cut], b"prefix:").is_empty());
                }
                let mut excess = frame.clone();
                excess.push(0);
                assert!(#name(&excess, b"prefix:").is_empty());
            }
            assert_eq!(#name(&wire(b"x\"y", b"f"), b""), b"{\"format\":\"x\\\"y\",\"payload\":\"Zg==\"}");
            for format in [&b""[..], &b"white space"[..], &[0], &[127], &[255]] {
                assert!(#name(&wire(format, b"f"), b"").is_empty());
            }
            let mut tag = wire(b"x", b"f");
            tag[3] = 26;
            assert!(#name(&tag, b"").is_empty());
        }
    };
    let dir = super::tests::private_state_directory();
    let source = dir.path().join("framing-payload.rs");
    let binary = dir.path().join("framing-payload");
    std::fs::write(&source, format!("{}\n{driver}", bootstrap.output.source))?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for opt in ["opt-level=0", "opt-level=3"] {
        let built = Command::new(&rustc).args(["--edition=2021", "--test", "-C", opt])
            .arg(&source).arg("-o").arg(&binary).output()?;
        assert!(built.status.success(), "{opt}: {}", String::from_utf8_lossy(&built.stderr));
        let observed = Command::new(&binary).arg("payload_renderer_examples").output()?;
        assert!(observed.status.success(), "{opt}: {}", String::from_utf8_lossy(&observed.stdout));
    }
    Ok(())
}
