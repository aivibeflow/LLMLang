//! Compare the archived Boolean digest-verification caller and its stored requirement.

use super::{
    bootstrap_projector_equivalence::historical_body,
    changes,
    framing_projection::{emitted, Bootstrap, OWNER},
    native,
    native_projection::shipped,
    obligations, validation, Package, Result, Server,
};
use llmlang_spg::{
    canonical_ast::{
        framing_digest_match_archive::{self, PROVIDER},
        BOOTSTRAP_LENGTH_CONTRACT as EMPTY,
    },
    semantic_identity::body_hash,
};
use quote::ToTokens;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use syn::{parse_quote, Block, File, ItemFn, Signature, Visibility};

pub(super) const WRAPPER: &str = "1d23ce4385dd38b417f0e9eafba160795775a5b08b5d83d806a765d562a63ba7";
const SIGNATURE: &str = "335aab11bab70ad49d38e2547585f8dab64168b85df2c6503de3559ce8427710";
const PROVIDER_SIGNATURE: &str = "1419039864eeb8cd06b1b1e2370819863117aee84e5ec8f1b69ada72788e22ec";
const OBLIGATION: &str = "c7dbd72d69fb69ecb97d7663f0fc9f3d35ceccf9a79b835e9690d15bc5a58d86";

fn lower(package: &Package) -> Result<Bootstrap> {
    let program = shipped(OWNER, package)?;
    let directory = super::tests::private_state_directory();
    let mut server = Server::open(directory.path())?;
    super::stdio_entry_projection::load_dependencies(&mut server)?;
    let linked = server.combined_package(&program)?;
    let bindings = server.native_catalogs(&program)?;
    let output = native::lower(
        OWNER,
        &linked,
        &BTreeMap::from([(
            "bootstrap_spg_framing.archive_digest_match".into(),
            WRAPPER.into(),
        )]),
        &bindings,
        &server.native_owners(&program, &linked)?,
        native::LINUX_X86_64,
        None,
        None,
        None,
    )?;
    if output.executable
        || !output.imports.is_empty()
        || output
            .calls
            .keys()
            .map(String::as_str)
            .collect::<BTreeSet<_>>()
            != BTreeSet::from([WRAPPER, PROVIDER])
        || !output.calls[PROVIDER].is_empty()
    {
        return Err(validation(format!(
            "changed archived digest verification dependency closure: {:?}",
            output.calls.keys()
        )));
    }
    Ok(Bootstrap {
        output,
        linked,
        root: WRAPPER.into(),
        bindings,
    })
}

fn check_archive(package: &Package, bootstrap: &Bootstrap) -> Result<()> {
    for (implementation, signature) in [(WRAPPER, SIGNATURE), (PROVIDER, PROVIDER_SIGNATURE)] {
        let row = &package.tables["functions"][implementation];
        let typed = package.function_signature(row).map_err(validation)?.typed;
        if llmlang_spg::target_scope(row).map_err(validation)? != ("", "")
            || row["function_signature_hash"] != signature
            || row["provided_contract_hash"] != EMPTY
            || package.tables["bindings"]
                .values()
                .any(|binding| binding["impl_hash"] == implementation)
            || changes::function_identity(&typed, &row["canonical_body"], EMPTY, ("", ""))?
                != implementation
            || (implementation == PROVIDER
                && !native::slice_len_is_intrinsic(
                    &package.manifest.language_version,
                    &bootstrap.bindings.interfaces[implementation],
                ))
        {
            return Err(validation(format!(
                "changed archived digest verification identity {implementation}"
            )));
        }
    }

    let archived = &package.tables["functions"][WRAPPER];
    let resolved = native::resolved_calls(OWNER, &bootstrap.linked, archived, &bootstrap.bindings)?;
    let expected = obligations::ResolvedCall {
        callee_impl_hash: PROVIDER.into(),
        required_contract_hash: EMPTY.into(),
        binding: None,
    };
    let stored = package.tables["verification_obligations"]
        .iter()
        .filter(|(_, row)| {
            row["kind"] == "call_compatibility" && row["caller_impl_hash"] == WRAPPER
        })
        .map(|(id, row)| (id.clone(), row.clone()))
        .collect();
    if resolved != BTreeSet::from([expected])
        || bootstrap.output.calls[WRAPPER] != resolved
        || !package.tables["verification_obligations"].contains_key(OBLIGATION)
        || obligations::rows(
            &bootstrap.linked,
            &BTreeMap::from([(WRAPPER.into(), resolved)]),
        )? != stored
    {
        return Err(validation(
            "changed archived digest verification call obligation",
        ));
    }
    Ok(())
}

fn items(file: &File) -> Result<(&ItemFn, &ItemFn)> {
    let wrapper_name = native::source_symbol(WRAPPER);
    let provider_name = native::source_symbol(PROVIDER);
    let wrapper = emitted(file, wrapper_name.clone())?;
    let provider = emitted(file, provider_name.clone())?;
    let wrapper_signature: Signature =
        parse_quote!(fn #wrapper_name(input: &[u8], expected: &[u8]) -> bool);
    let provider_signature: Signature =
        parse_quote!(fn #provider_name(input: &[u8], output: &mut [u8]) -> bool);
    if !matches!(wrapper.vis, Visibility::Public(_))
        || !wrapper.attrs.is_empty()
        || wrapper.sig.to_token_stream().to_string()
            != wrapper_signature.to_token_stream().to_string()
        || !matches!(provider.vis, Visibility::Inherited)
        || !provider.attrs.is_empty()
        || provider.sig.to_token_stream().to_string()
            != provider_signature.to_token_stream().to_string()
    {
        return Err(validation(
            "changed archived digest verification prototypes",
        ));
    }
    Ok((wrapper, provider))
}

fn from_native(wrapper: &ItemFn) -> Result<Value> {
    let source = historical_body(wrapper, &[(PROVIDER, 2)])?;
    framing_digest_match_archive::project(&source).map_err(validation)
}

/// Compare the caller without adding canonical coverage for the selected provider body.
pub(super) fn compare(package: &Package) -> Result<(String, String)> {
    let bootstrap = lower(package)?;
    check_archive(package, &bootstrap)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    let (wrapper, _) = items(&file)?;
    let old = from_native(wrapper)?;
    let source = package.tables["functions"][WRAPPER]["canonical_body"]
        .as_str()
        .ok_or_else(|| validation("missing archived digest verification source"))?;
    let parsed: Block = syn::parse_str(source).map_err(validation)?;
    let canonical = framing_digest_match_archive::project(&parsed).map_err(validation)?;
    for (before, after) in [
        ("[0_u8; 32]", "[0_u8; 31]"),
        ("&mut actual[..]", "&mut actual[1..]"),
        ("&& &actual[..] == expected", "|| &actual[..] == expected"),
        ("&actual[..] == expected", "&actual[..31] == expected"),
    ] {
        let altered = source.replacen(before, after, 1);
        let parsed: Block = syn::parse_str(&altered).map_err(validation)?;
        if altered == source || framing_digest_match_archive::project(&parsed).is_ok() {
            return Err(validation(format!(
                "archived digest verification edit was not rejected: {before}"
            )));
        }
    }
    super::libc_archive_comparison::require_archive_refusal(
        SIGNATURE,
        &canonical,
        "archived digest verification caller is available only for comparison",
    )?;
    if old != canonical {
        return Err(validation(
            "archived digest verification correspondence differs",
        ));
    }
    Ok((
        body_hash(&old).map_err(validation)?,
        body_hash(&canonical).map_err(validation)?,
    ))
}

/// Observe standard function results with the exact retained provider and a separate failure control.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn archived_digest_match_checks_provider_success_and_all_bytes() -> Result<()> {
    use super::native_projection::PACKAGES;
    use quote::quote;
    use std::{fs, path::Path, process::Command};

    let package = Server::load_snapshot(&Path::new(PACKAGES).join(crate::framing_projection::ARCHIVE))?
        .0
        .package();
    compare(&package)?;
    let bootstrap = lower(&package)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    let (wrapper, provider) = items(&file)?;
    let mut changed = wrapper.clone();
    let original = changed.block.to_token_stream().to_string();
    let altered = original.replacen("&& & actual [..]", "|| & actual [..]", 1);
    assert_ne!(original, altered);
    changed.block = Box::new(syn::parse_str(&altered).map_err(validation)?);
    assert!(from_native(&changed).is_err());
    let mut body = from_native(wrapper)?;
    body["body"]["call"]["reference"]["impl_hash"] = serde_json::json!(WRAPPER);
    assert!(body_hash(&body).is_err());

    let check = &wrapper.sig.ident;
    let digest = &provider.sig.ident;
    let driver = quote! {
        type Usize = usize;
        #provider
        #wrapper
        fn known_answer(hex: &str) -> Vec<u8> {
            hex.as_bytes().chunks_exact(2).map(|pair| {
                u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap()
            }).collect()
        }
        fn main() {
            let empty = known_answer("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
            let abc = known_answer("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
            assert!(#check(b"", &empty));
            assert!(#check(b"abc", &abc));
            assert!(!#check(b"abc", &empty));
            assert!(!#check(b"abc", &abc[..31]));
            let mut longer = abc;
            longer.push(0);
            assert!(!#check(b"abc", &longer));
        }
    };
    let failed = quote! {
        #wrapper
        fn #digest(input: &[u8], output: &mut [u8]) -> bool {
            assert_eq!(input, b"fixture");
            assert_eq!(output, &[0; 32]);
            false
        }
        fn main() { assert!(!#check(b"fixture", &[0; 32])); }
    };
    let directory = super::tests::private_state_directory();
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for (name, code) in [("known-answer", driver), ("failed-provider", failed)] {
        let source = directory.path().join(format!("{name}.rs"));
        fs::write(&source, code.to_string())?;
        for level in ["0", "3"] {
            let executable = directory.path().join(format!("{name}-o{level}"));
            let build = Command::new(&rustc)
                .args([
                    "--edition=2021",
                    "-C",
                    "overflow-checks=yes",
                    "-C",
                    &format!("opt-level={level}"),
                ])
                .arg(&source)
                .arg("-o")
                .arg(&executable)
                .output()?;
            assert!(
                build.status.success(),
                "{}",
                String::from_utf8_lossy(&build.stderr)
            );
            let result = Command::new(&executable).output()?;
            assert!(
                result.status.success(),
                "{}",
                String::from_utf8_lossy(&result.stderr)
            );
        }
    }
    Ok(())
}
