//! U018 comparison of the shipped JSON string emitter and its exact dependencies.
use super::{
    bootstrap_path::{check_private, requirement, CONTRACT, EXTEND, PUSH, TO_VEC},
    bootstrap_utf8_comparison::SCANNER,
    framing_projection::{self, Bootstrap, OWNER},
    native, size_spelling, validation, Package, Result,
};
use llmlang_spg::{
    canonical_ast::{framing_utf8::RENDER_SIGNATURE, DirectCall, PackageCall},
    named_function_text::NamedFunctionText,
};
use quote::{quote, ToTokens};

pub(super) use llmlang_spg::canonical_ast::BOOTSTRAP_JSON_RENDERER as EMITTER;
// Rebuild with tests/framing_json_reference.py.
const HISTORICAL_BODY_HASH: &str = "bff621dc07b581c19a80cbccb51346dd4a491e16581fb7d75ccb12b22f44e6e0";

/// Match the whole historical emitter, including ordered match arms and borrows.
fn historical(item: &syn::ItemFn) -> Result<()> {
    let [name, scan, clone, append, push] = [EMITTER, SCANNER, TO_VEC, EXTEND, PUSH].map(native::source_symbol);
    let expected = quote! {
        fn #name(input: &[u8], prefix: &[u8]) -> Vec<u8> {
            let mut output = #clone(&(prefix)[..]);
            if !#scan(input) { return #clone(&(&b""[..])[..]); }
            #push(&mut (output), b'"');
            let hex = b"0123456789abcdef";
            let mut start: Usize = 0;
            while start < <[_]>::len(&(input)[..]) {
                let byte = input[start];
                match byte {
                    8 => #append(&mut (output), &(b"\\b")[..]),
                    9 => #append(&mut (output), &(b"\\t")[..]),
                    10 => #append(&mut (output), &(b"\\n")[..]),
                    12 => #append(&mut (output), &(b"\\f")[..]),
                    13 => #append(&mut (output), &(b"\\r")[..]),
                    b'"' => #append(&mut (output), &(b"\\\"")[..]),
                    b'\\' => #append(&mut (output), &(b"\\\\")[..]),
                    0..=31 => {
                        let escape = [b'\\', b'u', b'0', b'0', hex[(byte >> 4) as Usize], hex[(byte & 15) as Usize]];
                        #append(&mut (output), &(&escape[..])[..]);
                    }
                    _ => #push(&mut (output), byte),
                }
                start += 1;
            }
            #push(&mut (output), b'"');
            output
        }
    };
    if item.to_token_stream().to_string() != expected.to_string() {
        return Err(validation(format!("changed historical framing JSON emitter: {}", item.to_token_stream())));
    }
    Ok(())
}

/// Rebuild all stored call edges and recover the exact stdlib requirements.
fn requirements(package: &Package, bootstrap: &Bootstrap) -> Result<[PackageCall; 3]> {
    check_private(package, bootstrap, OWNER, EMITTER, RENDER_SIGNATURE, 13, 4)?;
    if !bootstrap.output.calls[EMITTER].iter().any(|edge| {
        edge.callee_impl_hash == SCANNER && edge.required_contract_hash == CONTRACT && edge.binding.is_none()
    }) {
        return Err(validation("changed framing JSON UTF-8 requirement"));
    }
    Ok([
        requirement(bootstrap, EMITTER, TO_VEC, "stdlib.to_vec", "<T>(value: CloneSequence<T>) -> Vector<T>")?,
        requirement(bootstrap, EMITTER, EXTEND, "stdlib.extend_from_slice",
            "<T>(output: MutVector<T>, source: CloneSequence<T>) -> Unit")?,
        requirement(bootstrap, EMITTER, PUSH, "stdlib.push_value", "<T>(output: MutVector<T>, value: T) -> Unit")?,
    ])
}

/// Build the named projection with the original UTF-8 and stdlib pins.
fn candidate(package: &Package, source: &str, references: &[PackageCall; 3]) -> Result<String> {
    let signature = package.function_signature(&package.tables["functions"][EMITTER]).map_err(validation)?;
    let active = size_spelling::restamp_source(source)?;
    let syntax: syn::Block = syn::parse_str(&active).map_err(validation)?;
    let named = NamedFunctionText::from_source_tokens(syntax.to_token_stream()).map_err(validation)?;
    let (named, envelope) = named.from_framing_json(&signature, references.clone()).map_err(validation)?;
    if named.framing_json_call().map_err(validation)? != Some(DirectCall {
        impl_hash: SCANNER.into(), required_contract_hash: CONTRACT.into(),
    }) {
        return Err(validation("changed named framing JSON UTF-8 pin"));
    }
    envelope.body.body_hash().map_err(validation)
}

/// Compare the entire historical emission with the named canonical body.
pub(super) fn compare(package: &Package, bootstrap: &Bootstrap, file: &syn::File) -> Result<(String, String)> {
    let references = requirements(package, bootstrap)?;
    historical(framing_projection::emitted(file, native::source_symbol(EMITTER))?)?;
    let source = package.tables["functions"][EMITTER]["canonical_body"].as_str()
        .ok_or_else(|| validation("missing historical framing JSON source"))?;
    Ok((HISTORICAL_BODY_HASH.into(), candidate(package, source, &references)?))
}

/// Reject revised escapes, byte ranges, caller pins and vector requirements.
#[test]
fn shipped_framing_json_keeps_escape_order_and_validation_pin() -> Result<()> {
    use super::{native_projection::PACKAGES, Server};
    use std::path::Path;
    let package = Server::load_snapshot(&Path::new(PACKAGES).join(crate::framing_projection::ARCHIVE))?.0.package();
    let bootstrap = framing_projection::lower_entry(OWNER, &package)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    let references = requirements(&package, &bootstrap)?;
    let item = framing_projection::emitted(&file, native::source_symbol(EMITTER))?;
    historical(item)?;
    let source = package.tables["functions"][EMITTER]["canonical_body"].as_str().unwrap();
    assert_eq!(HISTORICAL_BODY_HASH, candidate(&package, source, &references)?);
    for (before, after) in [
        ("0..=31", "0..=30"), ("byte >> 4", "byte >> 3"), ("byte & 15", "byte & 7"),
        (r#"b"\\t""#, r#"b"\\b""#),
    ] {
        let changed = source.replace(before, after);
        assert_ne!(&changed, source);
        assert!(candidate(&package, &changed, &references).is_err());
        let tokens = |text: &str| text.parse::<proc_macro2::TokenStream>().unwrap().to_string();
        let emitted = item.to_token_stream().to_string();
        let changed = emitted.replace(&tokens(before), &tokens(after));
        assert_ne!(emitted, changed);
        let item = syn::parse_str(&changed).map_err(validation)?;
        assert!(historical(&item).is_err());
    }
    assert!(candidate(&package, &source.replace(SCANNER, &"ab".repeat(32)), &references).is_err());
    let mut wrong = references.clone();
    wrong.swap(1, 2);
    assert!(candidate(&package, source, &wrong).is_err());

    let mut missing_edge = package;
    missing_edge.tables.get_mut("verification_obligations").unwrap().retain(|_, row| {
        row["caller_impl_hash"] != EMITTER || row["callee_impl_hash"] != SCANNER
    });
    assert!(requirements(&missing_edge, &bootstrap).is_err());
    Ok(())
}
