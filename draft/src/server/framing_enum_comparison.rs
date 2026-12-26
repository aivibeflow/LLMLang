//! U018 comparison for the archived enum declaration renderer.
use super::{
    bootstrap_calls,
    bootstrap_lengths::WIRE_FIELD,
    bootstrap_path::{check_private, direct, requirement, EXTEND, PUSH, TO_VEC},
    callable_source,
    framing_projection::{self, Bootstrap, IDENT, OWNER},
    native, validation, Package, Result,
};
use quote::{quote, ToTokens};
use syn::{Expr, Stmt};

pub(super) const ENUM: &str = "4e81c13c83189babc8eec09880990a1c84d7bca0e584f50cf8131cc56a1c3e9a";
// Reproduce with tests/framing_enum_reference.py.
const REFERENCE_HASH: &str = "f1d848f99f91f51c851176de068ea3f32b290f1646e2a6e01962eb3dbf178d18";

/// Check the full historical emission, including the exact field reads and output order.
fn historical(item: &syn::ItemFn) -> Result<()> {
    let [name, field, ident, clone, append, push] = [ENUM, WIRE_FIELD, IDENT, TO_VEC, EXTEND, PUSH].map(native::source_symbol);
    let expected: syn::ItemFn = syn::parse_quote! {
        fn #name(payload: &[u8]) -> Vec<u8> {
            if <[_]>::len(&(payload)[..]) > 2048 { return #clone(&(&b""[..])[..]); }
            let declaration = #field(payload, 0usize);
            let start = ((declaration >> 8) & 65535) as Usize;
            if declaration & 255 != 18 || start + ((declaration >> 24) as Usize) != <[_]>::len(&(payload)[..]) {
                return #clone(&(&b""[..])[..]);
            }
            let enumeration = &payload[start..];
            let mut output = #clone(&(&b"{\"copy_policy\":\"copyable\",\"kind\":\"enum\",\"variants\":["[..])[..]);
            let mut cursor: Usize = 0;
            let mut count: Usize = 0;
            while cursor < <[_]>::len(&(enumeration)[..]) {
                if count == 16 { return #clone(&(&b""[..])[..]); }
                let variant = #field(enumeration, cursor);
                if variant & 255 != 18 { return #clone(&(&b""[..])[..]); }
                let start = ((variant >> 8) & 65535) as Usize;
                cursor = start + ((variant >> 24) as Usize);
                let variant = &enumeration[start..cursor];
                let name = #field(variant, 0usize);
                if name & 255 != 10 { return #clone(&(&b""[..])[..]); }
                let start = ((name >> 8) & 65535) as Usize;
                let end = start + ((name >> 24) as Usize);
                let identifier = &variant[start..end];
                if !#ident(identifier, true) { return #clone(&(&b""[..])[..]); }
                if count != 0 { #push(&mut (output), b','); }
                #append(&mut (output), &(b"{\"name\":\"")[..]);
                #append(&mut (output), &(identifier)[..]);
                #append(&mut (output), &(b"\",\"payload\":[")[..]);
                if end != <[_]>::len(&(variant)[..]) {
                    let field = #field(variant, end);
                    let start = ((field >> 8) & 65535) as Usize;
                    if field & 255 != 18 || field >> 24 != 1 || start + 1 != <[_]>::len(&(variant)[..]) {
                        return #clone(&(&b""[..])[..]);
                    }
                    match variant[start] {
                        5 => #append(&mut (output), &(b"\"I64\"")[..]),
                        9 => #append(&mut (output), &(b"\"U64\"")[..]),
                        _ => return #clone(&(&b""[..])[..]),
                    }
                }
                #append(&mut (output), &(b"]}")[..]);
                count += 1;
            }
            if count == 0 { return #clone(&(&b""[..])[..]); }
            #append(&mut (output), &(b"]}")[..]);
            output
        }
    };
    if item.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(format!("changed archived enum declaration renderer: {}", item.to_token_stream())));
    }
    Ok(())
}

/// Preserve the variable cursor step and evaluate the payload selector once.
fn candidate(package: &Package, source: &str) -> Result<llmlang_spg::canonical_ast::ScalarBody> {
    let signature = package.function_signature(&package.tables["functions"][ENUM]).map_err(validation)?;
    let mut block: syn::Block = syn::parse_str(source).map_err(validation)?;
    let [head @ .., Stmt::Expr(Expr::While(variants), None), empty, close, output] = block.stmts.as_mut_slice() else {
        return Err(validation("missing archived enum variant loop"));
    };
    if !variants.attrs.is_empty() || variants.label.is_some() {
        return Err(validation("unexpected archived enum loop attributes"));
    }
    let [.., Stmt::Expr(Expr::If(payload), None), _, _] = variants.body.stmts.as_mut_slice() else {
        return Err(validation("missing archived enum payload branch"));
    };
    let Some(dispatch) = payload.then_branch.stmts.pop() else {
        return Err(validation("missing archived enum payload selector"));
    };
    let expected = quote! {
        match variant[start] {
            5 => stdlib::extend_from_slice(output, b"\"I64\""),
            9 => stdlib::extend_from_slice(output, b"\"U64\""),
            _ => return stdlib::to_vec(&b""[..]),
        }
    };
    if dispatch.to_token_stream().to_string() != expected.to_string() {
        return Err(validation("changed archived enum payload selector"));
    }
    payload.then_branch.stmts.push(syn::parse_quote!(let payload_kind = variant[start];));
    payload.then_branch.stmts.push(syn::parse_quote! {
        if payload_kind == 5 {
            stdlib::extend_from_slice(output, b"\"I64\"");
        } else if payload_kind == 9 {
            stdlib::extend_from_slice(output, b"\"U64\"");
        } else {
            return stdlib::to_vec(&b""[..]);
        }
    });
    let condition = &variants.cond;
    let body = &variants.body.stmts;
    block = syn::parse_quote!({
        #(#head)*
        loop {
            if !(#condition) { break; }
            #(#body)*
        }
        #empty
        #close
        #output
    });
    callable_source::project_with_imports(package, signature, &block.to_token_stream().to_string(),
        &bootstrap_calls::verification_vectors(package)?)
}

/// Resolve the exact direct calls and check the three vector requirements.
fn check_archive(package: &Package, bootstrap: &Bootstrap, file: &syn::File) -> Result<()> {
    check_private(package, bootstrap, OWNER, ENUM, "(payload: ByteSlice) -> ByteVec", 1, 5)?;
    if !direct(bootstrap, ENUM, WIRE_FIELD) || !direct(bootstrap, ENUM, IDENT)
        || !native::slice_len_is_intrinsic(&package.manifest.language_version, &bootstrap.bindings.interfaces[ENUM])
    {
        return Err(validation("changed archived enum renderer local calls"));
    }
    let imports = bootstrap_calls::verification_vectors(package)?;
    for (id, name, prototype) in [
        (TO_VEC, "stdlib.to_vec", "<T>(value: CloneSequence<T>) -> Vector<T>"),
        (PUSH, "stdlib.push_value", "<T>(output: MutVector<T>, value: T) -> Unit"),
        (EXTEND, "stdlib.extend_from_slice", "<T>(output: MutVector<T>, source: CloneSequence<T>) -> Unit"),
    ] {
        if requirement(bootstrap, ENUM, id, name, prototype)? != imports[name] {
            return Err(validation("changed archived enum renderer vector requirement"));
        }
    }
    historical(framing_projection::emitted(file, native::source_symbol(ENUM))?)
}

/// Compare the archived emission with the independently encoded renderer body.
pub(super) fn compare(package: &Package, bootstrap: &Bootstrap, file: &syn::File) -> Result<(String, String)> {
    check_archive(package, bootstrap, file)?;
    let source = package.tables["functions"][ENUM]["canonical_body"].as_str()
        .ok_or_else(|| validation("missing archived enum renderer source"))?;
    Ok((REFERENCE_HASH.into(), candidate(package, source)?.body_hash().map_err(validation)?))
}

#[test]
fn archived_enum_renderer_keeps_variant_order_and_payload_tags() -> Result<()> {
    use super::{native_projection::PACKAGES, Server};
    let package = Server::load_snapshot(&std::path::Path::new(PACKAGES).join(crate::framing_projection::ARCHIVE))?.0.package();
    let bootstrap = framing_projection::lower_entry(OWNER, &package)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    check_archive(&package, &bootstrap, &file)?;
    let source = package.tables["functions"][ENUM]["canonical_body"].as_str().unwrap();
    assert_eq!(candidate(&package, source)?.body_hash().map_err(validation)?, REFERENCE_HASH);
    for (before, after) in [("count == 16", "count == 15"), ("identifier, true", "identifier, false"), ("name & 255 != 10", "name & 255 != 11")] {
        let changed = source.replace(before, after);
        assert_ne!(changed, source);
        assert_ne!(candidate(&package, &changed)?.body_hash().map_err(validation)?, REFERENCE_HASH);
    }
    let changed = source.replace("9 =>", "8 =>");
    assert_ne!(changed, source);
    assert!(candidate(&package, &changed).is_err());
    Ok(())
}

/// Exercise the historical emitted renderer with independent byte and JSON examples.
#[test]
fn archived_enum_renderer_observes_variant_and_frame_boundaries() -> Result<()> {
    use super::{native_projection::PACKAGES, Server};
    use std::{path::Path, process::Command};

    let package = Server::load_snapshot(&Path::new(PACKAGES).join(crate::framing_projection::ARCHIVE))?.0.package();
    let bootstrap = framing_projection::lower_entry(OWNER, &package)?;
    let name = native::source_symbol(ENUM);
    let driver = quote! {
        fn frame(tag: u8, bytes: &[u8]) -> Vec<u8> {
            assert!(bytes.len() < 16384);
            let mut result = vec![tag];
            if bytes.len() < 128 {
                result.push(bytes.len() as u8);
            } else {
                result.extend_from_slice(&[(bytes.len() as u8 & 127) | 128, (bytes.len() >> 7) as u8]);
            }
            result.extend_from_slice(bytes);
            result
        }

        fn variant(identifier: &[u8], payload: &[u8]) -> Vec<u8> {
            let mut fields = frame(10, identifier);
            fields.extend_from_slice(payload);
            frame(18, &fields)
        }

        #[test]
        fn enum_renderer_examples() {
            let variants = [
                variant(b"Empty", b""), variant(b"_i64", &[18, 1, 5]), variant(b"U64", &[18, 1, 9]),
            ].concat();
            let input = frame(18, &variants);
            assert_eq!(#name(&input), concat!(
                r#"{"copy_policy":"copyable","kind":"enum","variants":["#,
                r#"{"name":"Empty","payload":[]},"#,
                r#"{"name":"_i64","payload":["I64"]},"#,
                r#"{"name":"U64","payload":["U64"]}]}"#,
            ).as_bytes());
            for cut in 0..input.len() {
                assert!(#name(&input[..cut]).is_empty());
            }
            let mut trailing = input.clone();
            trailing.push(0);
            let mut wrong_tag = input;
            wrong_tag[0] = 26;
            for malformed in [
                trailing, wrong_tag, frame(18, b""), vec![0; 2049],
                frame(18, &variant(b"", b"")),
                frame(18, &variant(b"1Name", b"")),
                frame(18, &variant(b"With-Dash", b"")),
                frame(18, &variant(b"Name", &[18, 1, 6])),
                frame(18, &variant(b"Name", &[18, 2, 5, 9])),
                frame(18, &variant(b"Name", &[26, 1, 5])),
                frame(18, &variant(b"Name", &[18, 1, 5, 0])),
            ] {
                assert!(#name(&malformed).is_empty(), "{malformed:?}");
            }

            let entries: Vec<_> = (0..17).map(|n| variant(format!("Variant{n}").as_bytes(), b"")).collect();
            let expected_entries: Vec<_> = (0..16).map(|n| format!(r#"{{"name":"Variant{n}","payload":[]}}"#)).collect();
            let expected = format!(r#"{{"copy_policy":"copyable","kind":"enum","variants":[{}]}}"#, expected_entries.join(","));
            assert_eq!(#name(&frame(18, &entries[..16].concat())), expected.as_bytes());
            assert!(#name(&frame(18, &entries.concat())).is_empty());
        }
    };
    let dir = super::tests::private_state_directory();
    let source = dir.path().join("framing-enum.rs");
    let binary = dir.path().join("framing-enum");
    std::fs::write(&source, format!("{}\n{driver}", bootstrap.output.source))?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for opt in ["opt-level=0", "opt-level=3"] {
        let built = Command::new(&rustc).args(["--edition=2021", "--test", "-C", opt])
            .arg(&source).arg("-o").arg(&binary).output()?;
        assert!(built.status.success(), "{opt}: {}", String::from_utf8_lossy(&built.stderr));
        let observed = Command::new(&binary).arg("enum_renderer_examples").output()?;
        assert!(observed.status.success(), "{opt}: {}", String::from_utf8_lossy(&observed.stdout));
    }
    Ok(())
}
