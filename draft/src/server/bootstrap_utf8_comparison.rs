//! Compare the shipped framing scanner with the checked canonical UTF-8 form.
use super::{
    bootstrap_path::{check_private, CONTRACT},
    framing_projection::{self, Bootstrap, OWNER},
    native, validation, Package, Result,
};
use llmlang_spg::{
    canonical_ast::framing_utf8::{scan, SCAN_SIGNATURE},
    named_function_text::NamedFunctionText,
};
use quote::{quote, ToTokens};

pub(super) const SCANNER: &str = "a80b34f9f6c5025beaeda5747b1e8a1006c609118f090df8f1067a322a09b10b";
// Rebuild with tests/bootstrap_utf8_reference.py.
const HISTORICAL_BODY_HASH: &str = "c4f7df033320dbc1af886b7a2299206e2c4e87aba393ec4fa74d38f6ea462895";

/// Match the complete Rust emission before applying the independent AST hash.
fn historical(item: &syn::ItemFn) -> Result<()> {
    let symbol = native::source_symbol(SCANNER);
    let expected = quote! {
        fn #symbol(input: &[u8]) -> bool {
            let limit = <[_]>::len(&(input)[..]);
            let mut cursor: Usize = 0;
            while cursor < limit {
                let lead = input[cursor];
                cursor += 1;
                if lead <= 127 { continue; }
                let extra: Usize = if lead >= 194 && lead <= 223 { 1 }
                    else if lead >= 224 && lead <= 239 { 2 }
                    else if lead >= 240 && lead <= 244 { 3 }
                    else { return false; };
                if extra > limit - cursor { return false; }
                let first = input[cursor];
                if (lead == 224 && first < 160) || (lead == 237 && first > 159)
                    || (lead == 240 && first < 144) || (lead == 244 && first > 143) {
                    return false;
                }
                let end = cursor + extra;
                while cursor < end {
                    let byte = input[cursor];
                    if byte < 128 || byte > 191 { return false; }
                    cursor += 1;
                }
            }
            true
        }
    };
    if item.to_token_stream().to_string() != expected.to_string() {
        return Err(validation(format!("changed historical UTF-8 scanner: {}", item.to_token_stream())));
    }
    Ok(())
}

/// Recognize the named form and project it through the checked native path.
fn candidate(package: &Package, source: &str) -> Result<(String, syn::Block)> {
    let row = &package.tables["functions"][SCANNER];
    let signature = package.function_signature(row).map_err(validation)?;
    let active = super::size_spelling::restamp_source(source)?;
    let syntax: syn::Block = syn::parse_str(&active).map_err(validation)?;
    let named = NamedFunctionText::from_source_tokens(syntax.to_token_stream()).map_err(validation)?;
    if !named.framing_utf8_scan() {
        return Err(validation("source is not the checked named UTF-8 scan"));
    }
    let body = scan();
    let native = super::guarded_byte_read::checked_lowering(package, CONTRACT, &signature.typed, &body)?;
    Ok((body.body_hash().map_err(validation)?, native))
}

/// Compare the original private helper and all retained call obligations.
pub(super) fn compare(package: &Package, bootstrap: &Bootstrap, file: &syn::File) -> Result<(String, String)> {
    check_private(package, bootstrap, OWNER, SCANNER, SCAN_SIGNATURE, 2, 0)?;
    historical(framing_projection::emitted(file, native::source_symbol(SCANNER))?)?;
    let source = package.tables["functions"][SCANNER]["canonical_body"].as_str()
        .ok_or_else(|| validation("missing historical UTF-8 source"))?;
    let (current, _) = candidate(package, source)?;
    Ok((HISTORICAL_BODY_HASH.into(), current))
}

/// Compare the emitted historical function, checked native replacement and
/// a standard UTF-8 oracle on short inputs and Unicode boundary values.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn shipped_utf8_scanner_matches_checked_native_lowering() -> Result<()> {
    use super::{native_projection::PACKAGES, Server};
    use std::{path::Path, process::Command};

    let package = Server::load_snapshot(&Path::new(PACKAGES).join(crate::framing_projection::ARCHIVE))?.0.package();
    let bootstrap = framing_projection::lower_entry(OWNER, &package)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    let symbol = native::source_symbol(SCANNER);
    let item = framing_projection::emitted(&file, symbol.clone())?;
    historical(item)?;
    let source = package.tables["functions"][SCANNER]["canonical_body"].as_str().unwrap();
    let (hash, native) = candidate(&package, source)?;
    assert_eq!(HISTORICAL_BODY_HASH, hash);

    for (before, after) in [("lead >= 194", "lead >= 193"), ("first < 160", "first < 159"),
        ("extra > limit - cursor", "extra >= limit - cursor"), ("byte > 191", "byte > 192")]
    {
        let changed = source.replace(before, after);
        assert_ne!(&changed, source);
        assert!(candidate(&package, &changed).is_err());
        let tokens = |text: &str| text.parse::<proc_macro2::TokenStream>().unwrap().to_string();
        let emitted = item.to_token_stream().to_string();
        let changed = emitted.replace(&tokens(before), &tokens(after));
        assert_ne!(emitted, changed);
        let item: syn::ItemFn = syn::parse_str(&changed).map_err(validation)?;
        assert!(historical(&item).is_err());
    }

    let driver = quote! {
        type Usize = usize;
        #item
        fn checked(input: &[u8]) -> Result<bool, ()> #native
        fn observe(bytes: &[u8]) {
            let expected = std::str::from_utf8(bytes).is_ok();
            assert_eq!(#symbol(bytes), expected, "{bytes:?}");
            assert_eq!(checked(bytes), Ok(expected), "{bytes:?}");
        }
        fn main() {
            observe(&[]);
            for first in 0..=255 {
                observe(&[first]);
                for second in 0..=255 { observe(&[first, second]); }
            }
            for lead in 224..=244 {
                for first in 0..=255 {
                    for tail in [0, 127, 128, 191, 192, 255] {
                        observe(&[lead, first, tail]);
                        observe(&[lead, first, tail, 128]);
                    }
                }
            }
            for point in 0..=0x10ffff {
                if let Some(ch) = char::from_u32(point) {
                    let mut buffer = [0; 4];
                    let bytes = ch.encode_utf8(&mut buffer).as_bytes();
                    observe(bytes);
                    observe(&bytes[..bytes.len() - 1]);
                }
            }
        }
    };
    let directory = super::tests::private_state_directory();
    let driver_path = directory.path().join("utf8-compare.rs");
    let executable = directory.path().join("utf8-compare");
    std::fs::write(&driver_path, driver.to_string())?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for opt in ["opt-level=0", "opt-level=3"] {
        let built = Command::new(&rustc).args(["--edition=2021", "-C", opt])
            .arg(&driver_path).arg("-o").arg(&executable).output()?;
        assert!(built.status.success(), "{opt}: {}", String::from_utf8_lossy(&built.stderr));
        let observed = Command::new(&executable).output()?;
        assert!(observed.status.success(), "{opt}: {}", String::from_utf8_lossy(&observed.stderr));
    }
    Ok(())
}
