//! U018 comparison for the archived exact-length bootstrap frame scan.
use super::{
    bootstrap_index::INDEX,
    bootstrap_path::{check_private, direct, CONTRACT},
    bootstrap_tokens::OWNER,
    framing_projection::{self, Bootstrap},
    native, validation, Package, Result, Server,
};
use llmlang_spg::{
    canonical_ast::ARCHIVED_BOOTSTRAP_STRIDE as STRIDE,
    named_function_text::NamedFunctionText,
};
use quote::{quote, ToTokens};
use std::path::Path;

pub(super) const LAYOUT: &str = "5719c493aed854c2dff5b4cdd11f541cdacd00f8639f7f709dac159558f0f274";
// Reproduce with tests/bootstrap_layout_reference.py.
const REFERENCE_HASH: &str = "a6be9cda42e2ccb3fae655264cca931e3e2794dc3101fd49052c754a80d6a6a0";

/// Check the emitted scan and the result conventions of its two actual providers.
fn historical(file: &syn::File) -> Result<()> {
    let [layout, stride, read] = [LAYOUT, STRIDE, INDEX].map(native::source_symbol);
    let item = framing_projection::emitted(file, layout.clone())?;
    let signature = &framing_projection::emitted(file, stride.clone())?.sig;
    let expected_stride: syn::Signature = syn::parse_quote!(
        fn #stride(index: I32) -> core::result::Result<I32, LlmlangError>
    );
    let expected: syn::ItemFn = syn::parse_quote! {
        fn #layout(input: &[u8], count: I32) -> I32 {
            if count < 1_i32 || count > 256_i32 { return 0_i32; }
            let mut index = 0_i32;
            let mut end = 4_i32;
            while index < count {
                let offset = match #stride(index) {
                    Ok(value) => value,
                    Err(_) => return 0_i32,
                };
                if offset < 0_i32 || offset > 1279_i32 { return 0_i32; }
                let last = offset + 4_i32;
                if #read(input, last) < 0_i32 { return 0_i32; }
                end = last + 1_i32;
                index += 1_i32;
            }
            if #read(input, end) >= 0_i32 { return 0_i32; }
            return 1_i32;
        }
    };
    if signature.to_token_stream().to_string() != expected_stride.to_token_stream().to_string() {
        return Err(validation(format!("changed archived stride ABI: {}", signature.to_token_stream())));
    }
    if item.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(format!("changed archived frame layout emission: {}", item.to_token_stream())));
    }
    Ok(())
}

/// Parse the complete archived layout with its historical stride and reader pins.
fn project(package: &Package, source: &str) -> Result<String> {
    let signature = package.function_signature(&package.tables["functions"][LAYOUT]).map_err(validation)?;
    let syntax: syn::Block = syn::parse_str(source).map_err(validation)?;
    let text = NamedFunctionText::from_frame_layout(syntax.to_token_stream(), &signature).map_err(validation)?
        .ok_or_else(|| validation("changed archived frame layout source"))?;
    let (envelope, [stride, read]) = text.archived_frame_layout_body().map_err(validation)?
        .ok_or_else(|| validation("missing archived frame layout body"))?;
    if stride.impl_hash != STRIDE || read.impl_hash != INDEX
        || stride.required_contract_hash != CONTRACT || read.required_contract_hash != CONTRACT
        || text.frame_layout_body().is_ok()
    {
        return Err(validation("changed archived layout requirement or unified admission"));
    }
    envelope.body.body_hash().map_err(validation)
}

/// Verify the persisted call obligations and compare both historical projections.
pub(super) fn compare(package: &Package, bootstrap: &Bootstrap, file: &syn::File) -> Result<(String, String)> {
    check_private(package, bootstrap, OWNER, LAYOUT, "(input: ByteSlice, count: I32) -> I32", 1, 2)?;
    if !direct(bootstrap, LAYOUT, STRIDE) || !direct(bootstrap, LAYOUT, INDEX) {
        return Err(validation("changed archived layout provider selection"));
    }
    historical(file)?;
    let source = package.tables["functions"][LAYOUT]["canonical_body"].as_str()
        .ok_or_else(|| validation("missing archived layout source"))?;
    Ok((REFERENCE_HASH.into(), project(package, source)?))
}

/// Reject a substituted provider, changed bound, checked error arm or final length check.
#[test]
fn archived_frame_layout_keeps_exact_stride_and_reader() -> Result<()> {
    let package = Server::load_snapshot(&Path::new(super::native_projection::PACKAGES).join(crate::bootstrap_tokens::ARCHIVE))?.0.package();
    let bootstrap = framing_projection::lower_entry(OWNER, &package)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    let (old, new) = compare(&package, &bootstrap, &file)?;
    assert_eq!(old, new);
    let source = package.tables["functions"][LAYOUT]["canonical_body"].as_str().unwrap();
    for (before, after) in [
        (STRIDE, llmlang_spg::canonical_ast::ACTIVE_BOOTSTRAP_STRIDE),
        (INDEX, llmlang_spg::canonical_ast::ACTIVE_BOOTSTRAP_SIGNED_READ),
        (CONTRACT, &"ab".repeat(32)),
        ("1279_i32", "1278_i32"),
        ("Err(_) => return 0_i32", "Err(_) => return 1_i32"),
        ("input, end) >= 0_i32", "input, end) > 0_i32"),
    ] {
        let changed = source.replace(before, after);
        assert_ne!(changed, source);
        assert!(project(&package, &changed).is_err(), "{before}");
    }
    Ok(())
}

/// Exercise every valid count at the short, exact and long input boundaries.
#[test]
fn archived_frame_layout_observes_exact_input_length() -> Result<()> {
    use std::process::Command;

    let package = Server::load_snapshot(&Path::new(super::native_projection::PACKAGES).join(crate::bootstrap_tokens::ARCHIVE))?.0.package();
    let bootstrap = framing_projection::lower_entry(OWNER, &package)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    historical(&file)?;
    let layout = native::source_symbol(LAYOUT);
    let harness = quote! {
        #[test]
        fn layout_observations() {
            let data = [0u8; 1286];
            for count in 1i32..=256 {
                let length = 4 + 5 * count as usize;
                assert_eq!(#layout(&data[..length - 1], count), 0);
                assert_eq!(#layout(&data[..length], count), 1);
                assert_eq!(#layout(&data[..length + 1], count), 0);
            }
            for count in [i32::MIN, -1, 0, 257, i32::MAX] {
                assert_eq!(#layout(&data, count), 0);
            }
        }
    };
    let dir = super::tests::private_state_directory();
    let source = dir.path().join("layout.rs");
    let binary = dir.path().join("layout");
    std::fs::write(&source, format!("{}\n{harness}", bootstrap.output.source))?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for opt in ["opt-level=0", "opt-level=3"] {
        let built = Command::new(&rustc).args(["--edition=2021", "--test", "-C", opt])
            .arg(&source).arg("-o").arg(&binary).output()?;
        assert!(built.status.success(), "{opt}: {}", String::from_utf8_lossy(&built.stderr));
        let observed = Command::new(&binary).arg("layout_observations").output()?;
        assert!(observed.status.success(), "{opt}: {}", String::from_utf8_lossy(&observed.stdout));
    }
    Ok(())
}
