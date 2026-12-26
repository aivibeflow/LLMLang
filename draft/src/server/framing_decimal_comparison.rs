//! U018 comparison of the original framing decimal emitter and its exact calls.
use super::{
    bootstrap_path::{check_private, requirement, PUSH, TO_VEC},
    framing_projection::{self, Bootstrap, OWNER},
    native, size_spelling, validation, Package, Result,
};
use llmlang_spg::{
    canonical_ast::{framing_decimal::SIGNATURE, PackageCall},
    named_function_text::NamedFunctionText,
};
use quote::{quote, ToTokens};

pub(super) use llmlang_spg::canonical_ast::BOOTSTRAP_DECIMAL_RENDERER as EMITTER;
// Rebuild with tests/framing_decimal_reference.py.
const HISTORICAL_BODY_HASH: &str = "98f06b03d8e4d363edfffba7b330de1a872dcb4843902f1c5e5328370ed5dc82";

/// Match the complete historical emission, including both push sites.
fn historical(item: &syn::ItemFn) -> Result<()> {
    let [name, clone, push] = [EMITTER, TO_VEC, PUSH].map(native::source_symbol);
    let expected = quote! {
        fn #name(value: u64, signed: bool, prefix: &[u8]) -> Vec<u8> {
            let mut output = #clone(&(prefix)[..]);
            let mut magnitude: u64 = if signed { value >> 1 } else { value };
            if signed && value & 1 != 0 {
                #push(&mut (output), b'-');
                magnitude += 1;
            }
            let mut digits = [0_u8; 20];
            let mut used: Usize = 0;
            loop {
                digits[used] = b'0' + ((magnitude % 10) as u8);
                used += 1;
                magnitude /= 10;
                if magnitude == 0 { break; }
            }
            while used != 0 {
                used -= 1;
                #push(&mut (output), digits[used]);
            }
            output
        }
    };
    if item.to_token_stream().to_string() != expected.to_string() {
        return Err(validation(format!("changed historical framing decimal emitter: {}", item.to_token_stream())));
    }
    Ok(())
}

/// Recover both historical package requirements and all thirteen obligations.
fn requirements(package: &Package, bootstrap: &Bootstrap) -> Result<[PackageCall; 2]> {
    check_private(package, bootstrap, OWNER, EMITTER, SIGNATURE, 11, 2)?;
    Ok([
        requirement(bootstrap, EMITTER, TO_VEC, "stdlib.to_vec", "<T>(value: CloneSequence<T>) -> Vector<T>")?,
        requirement(bootstrap, EMITTER, PUSH, "stdlib.push_value", "<T>(output: MutVector<T>, value: T) -> Unit")?,
    ])
}

/// Use the active named projector with the exact requirements from the archive.
fn candidate(package: &Package, source: &str, requirements: &[PackageCall; 2]) -> Result<String> {
    let signature = package.function_signature(&package.tables["functions"][EMITTER]).map_err(validation)?;
    let active = size_spelling::restamp_source(source)?;
    let syntax: syn::Block = syn::parse_str(&active).map_err(validation)?;
    let [clone, push] = requirements.clone();
    let (text, envelope) = NamedFunctionText::from_bootstrap_emitter(
        syntax.to_token_stream(), &signature, clone, push,
    ).map_err(validation)?;
    if !text.is_framing_decimal() {
        return Err(validation("expected the checked framing decimal emitter"));
    }
    envelope.body.body_hash().map_err(validation)
}

/// Compute the two BodyHashes without changing the original published rows.
pub(super) fn compare(package: &Package, bootstrap: &Bootstrap, file: &syn::File) -> Result<(String, String)> {
    let requirements = requirements(package, bootstrap)?;
    historical(framing_projection::emitted(file, native::source_symbol(EMITTER))?)?;
    let source = package.tables["functions"][EMITTER]["canonical_body"].as_str()
        .ok_or_else(|| validation("missing historical framing decimal source"))?;
    Ok((HISTORICAL_BODY_HASH.into(), candidate(package, source, &requirements)?))
}

/// Alter digit order, signedness and exact vector requirements independently.
#[test]
fn shipped_framing_decimal_keeps_order_and_exact_vector_calls() -> Result<()> {
    use super::{native_projection::PACKAGES, Server};
    use std::path::Path;
    let package = Server::load_snapshot(&Path::new(PACKAGES).join(crate::framing_projection::ARCHIVE))?.0.package();
    let bootstrap = framing_projection::lower_entry(OWNER, &package)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    let [clone, push] = requirements(&package, &bootstrap)?;
    let item = framing_projection::emitted(&file, native::source_symbol(EMITTER))?;
    historical(item)?;
    let source = package.tables["functions"][EMITTER]["canonical_body"].as_str().unwrap();
    let exact = [clone.clone(), push.clone()];
    assert_eq!(HISTORICAL_BODY_HASH, candidate(&package, source, &exact)?);
    for (before, after) in [
        ("value >> 1", "value >> 2"), ("magnitude += 1", "magnitude += 2"),
        ("magnitude % 10", "magnitude % 9"), ("digits[used]", "digits[0]"),
    ] {
        let changed = source.replace(before, after);
        assert_ne!(&changed, source);
        assert!(candidate(&package, &changed, &exact).is_err());
        let tokens = |text: &str| text.parse::<proc_macro2::TokenStream>().unwrap().to_string();
        let emitted = item.to_token_stream().to_string();
        let changed = emitted.replace(&tokens(before), &tokens(after));
        assert_ne!(emitted, changed);
        let item = syn::parse_str(&changed).map_err(validation)?;
        assert!(historical(&item).is_err());
    }
    assert!(candidate(&package, source, &[push, clone]).is_err());
    let mut missing_edge = package;
    missing_edge.tables.get_mut("verification_obligations").unwrap().retain(|_, row| {
        row["caller_impl_hash"] != EMITTER || row["callee_impl_hash"] != PUSH
    });
    assert!(requirements(&missing_edge, &bootstrap).is_err());
    Ok(())
}
