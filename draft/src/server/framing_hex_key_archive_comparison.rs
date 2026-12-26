//! Compare the archived hexadecimal key decoder through its exact comparison boundary.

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
        framing_hex_key_archive::{self, MATCH},
        BOOTSTRAP_LENGTH_CONTRACT as EMPTY,
    },
    semantic_identity::body_hash,
};
use quote::ToTokens;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use syn::{parse_quote, Block, File, ItemFn, Signature, Visibility};

pub(super) const DECODER: &str = "6a0fa31ef87dc43af8c98282f5bf61cbc9839223319c4bca5f3251a914a989b7";
const SIGNATURE: &str = "9e80ddf6f2e12b483bf5526d2e39448adee36ebbee0c56c0e73e8e2d45a922b0";
const MATCH_SIGNATURE: &str = "335aab11bab70ad49d38e2547585f8dab64168b85df2c6503de3559ce8427710";
const PROVIDER_SIGNATURE: &str = "1419039864eeb8cd06b1b1e2370819863117aee84e5ec8f1b69ada72788e22ec";
const MATCH_OBLIGATION: &str = "af9690814e32f41c462e67040ee1e203c53e03dcccca6958511021e3f21f3c02";
const PROVIDER_OBLIGATION: &str =
    "c7dbd72d69fb69ecb97d7663f0fc9f3d35ceccf9a79b835e9690d15bc5a58d86";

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
            "bootstrap_spg_framing.archive_hex_key".into(),
            DECODER.into(),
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
            != BTreeSet::from([DECODER, MATCH, PROVIDER])
        || !output.calls[PROVIDER].is_empty()
    {
        return Err(validation(format!(
            "changed archived hexadecimal key closure: {:?}",
            output.calls.keys()
        )));
    }
    Ok(Bootstrap {
        output,
        linked,
        root: DECODER.into(),
        bindings,
    })
}

fn check_archive(package: &Package, bootstrap: &Bootstrap) -> Result<()> {
    for (implementation, signature) in [
        (DECODER, SIGNATURE),
        (MATCH, MATCH_SIGNATURE),
        (PROVIDER, PROVIDER_SIGNATURE),
    ] {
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
        {
            return Err(validation(format!(
                "changed archived hexadecimal key identity {implementation}"
            )));
        }
    }

    for (caller, callee, obligation) in [
        (DECODER, MATCH, MATCH_OBLIGATION),
        (MATCH, PROVIDER, PROVIDER_OBLIGATION),
    ] {
        let authored = &package.tables["functions"][caller];
        let resolved =
            native::resolved_calls(OWNER, &bootstrap.linked, authored, &bootstrap.bindings)?;
        let expected = obligations::ResolvedCall {
            callee_impl_hash: callee.into(),
            required_contract_hash: EMPTY.into(),
            binding: None,
        };
        let stored = package.tables["verification_obligations"]
            .iter()
            .filter(|(_, row)| {
                row["kind"] == "call_compatibility" && row["caller_impl_hash"] == caller
            })
            .map(|(id, row)| (id.clone(), row.clone()))
            .collect();
        if resolved != BTreeSet::from([expected])
            || bootstrap.output.calls[caller] != resolved
            || !package.tables["verification_obligations"].contains_key(obligation)
            || obligations::rows(
                &bootstrap.linked,
                &BTreeMap::from([(caller.into(), resolved)]),
            )? != stored
        {
            return Err(validation(format!(
                "changed archived hexadecimal key obligation for {caller}"
            )));
        }
    }
    Ok(())
}

fn items(file: &File) -> Result<(&ItemFn, &ItemFn, &ItemFn)> {
    let decode_name = native::source_symbol(DECODER);
    let match_name = native::source_symbol(MATCH);
    let provider_name = native::source_symbol(PROVIDER);
    let decoder = emitted(file, decode_name.clone())?;
    let matches = emitted(file, match_name.clone())?;
    let provider = emitted(file, provider_name.clone())?;
    let wanted: [(Signature, &ItemFn, bool); 3] = [
        (
            parse_quote!(fn #decode_name(key: &[u8], material: &[u8]) -> bool),
            decoder,
            true,
        ),
        (
            parse_quote!(fn #match_name(input: &[u8], expected: &[u8]) -> bool),
            matches,
            false,
        ),
        (
            parse_quote!(fn #provider_name(input: &[u8], output: &mut [u8]) -> bool),
            provider,
            false,
        ),
    ];
    for (expected, actual, is_root) in wanted {
        let visible = if is_root {
            matches!(actual.vis, Visibility::Public(_))
        } else {
            matches!(actual.vis, Visibility::Inherited)
        };
        if !visible
            || !actual.attrs.is_empty()
            || actual.sig.to_token_stream().to_string() != expected.to_token_stream().to_string()
        {
            return Err(validation("changed archived hexadecimal key prototype"));
        }
    }
    Ok((decoder, matches, provider))
}

fn from_native(decoder: &ItemFn) -> Result<Value> {
    let source = historical_body(decoder, &[(MATCH, 2)])?;
    framing_hex_key_archive::project(&source).map_err(validation)
}

/// Compare only the decoder and retain the previously checked delegated wrapper.
pub(super) fn compare(package: &Package) -> Result<(String, String)> {
    let bootstrap = lower(package)?;
    check_archive(package, &bootstrap)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    let (decoder, matches, _) = items(&file)?;
    framing_digest_match_archive::project(&historical_body(matches, &[(PROVIDER, 2)])?)
        .map_err(validation)?;
    let old = from_native(decoder)?;
    let source = package.tables["functions"][DECODER]["canonical_body"]
        .as_str()
        .ok_or_else(|| validation("missing archived hexadecimal key source"))?;
    let parsed: Block = syn::parse_str(source).map_err(validation)?;
    let canonical = framing_hex_key_archive::project(&parsed).map_err(validation)?;
    for (before, after) in [
        ("digit < 64", "digit < 62"),
        ("b'a' + 10", "b'a' + 11"),
        ("digit % 2 == 0", "digit % 2 != 0"),
        ("nibble << 4", "nibble << 3"),
        ("binary[digit / 2] |= nibble", "binary[digit / 2] = nibble"),
        ("material, &binary[..]", "material, &binary[1..]"),
    ] {
        let altered = source.replacen(before, after, 1);
        let parsed: Block = syn::parse_str(&altered).map_err(validation)?;
        if altered == source || framing_hex_key_archive::project(&parsed).is_ok() {
            return Err(validation(format!(
                "archived hexadecimal key edit was not rejected: {before}"
            )));
        }
    }
    super::libc_archive_comparison::require_archive_refusal(
        SIGNATURE,
        &canonical,
        "archived hexadecimal key decoder is available only for comparison",
    )?;
    if old != canonical {
        return Err(validation(
            "archived hexadecimal key correspondence differs",
        ));
    }
    Ok((
        body_hash(&old).map_err(validation)?,
        body_hash(&canonical).map_err(validation)?,
    ))
}

/// Check byte decoding independently and verify only standard functional results of the untouched closure.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn archived_hexadecimal_key_decodes_every_byte_in_order() -> Result<()> {
    use super::native_projection::PACKAGES;
    use quote::quote;
    use std::{fs, path::Path, process::Command};

    let package = Server::load_snapshot(&Path::new(PACKAGES).join(crate::framing_projection::ARCHIVE))?
        .0
        .package();
    compare(&package)?;
    let bootstrap = lower(&package)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    let (decoder, matches, provider) = items(&file)?;
    let mut changed = decoder.clone();
    let original = changed.block.to_token_stream().to_string();
    let altered = original.replacen("nibble << 4", "nibble << 3", 1);
    assert_ne!(original, altered);
    changed.block = Box::new(syn::parse_str(&altered).map_err(validation)?);
    assert!(from_native(&changed).is_err());
    let mut body = from_native(decoder)?;
    body["body"]["result"]["call"]["impl_hash"] = serde_json::json!(DECODER);
    assert!(body_hash(&body).is_err());

    let decode = &decoder.sig.ident;
    let check = &matches.sig.ident;
    let decoding = quote! {
        use std::cell::RefCell;
        type Usize = usize;
        thread_local! {
            static EXPECTED: RefCell<Option<([u8; 32], bool)>> = const { RefCell::new(None) };
        }
        #decoder
        fn #check(material: &[u8], expected: &[u8]) -> bool {
            assert_eq!(material, b"fixed material");
            EXPECTED.with_borrow_mut(|state| {
                let (bytes, outcome) = state.take().expect("one delegated call");
                assert_eq!(expected, bytes);
                outcome
            })
        }
        fn main() {
            for position in 0..32 {
                for value in 0..=255_u8 {
                    let mut bytes = std::array::from_fn(|index| (index * 7 + 17) as u8);
                    bytes[position] = value;
                    let key: String = bytes.iter().map(|value| format!("{value:02x}")).collect();
                    let delegated = value % 2 == 0;
                    EXPECTED.set(Some((bytes, delegated)));
                    assert_eq!(#decode(key.as_bytes(), b"fixed material"), delegated);
                    assert!(EXPECTED.with_borrow(Option::is_none));
                }
            }
        }
    };
    let known_answers = quote! {
        type Usize = usize;
        #provider
        #matches
        #decoder
        fn main() {
            let empty = b"e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
            let abc = b"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
            assert!(#decode(empty, b""));
            assert!(#decode(abc, b"abc"));
            assert!(!#decode(empty, b"abc"));
        }
    };
    let directory = super::tests::private_state_directory();
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for (name, code) in [("decode", decoding), ("known-answer", known_answers)] {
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
