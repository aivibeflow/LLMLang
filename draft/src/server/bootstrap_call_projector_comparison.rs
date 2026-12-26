//! Complete archive correspondence for the scalar compiler's project-call path.

use super::{
    bootstrap_calls,
    bootstrap_path::{byte_vectors, check_private, direct},
    bootstrap_projector_equivalence::historical_body,
    bootstrap_tokens::OWNER,
    framing_projection::{emitted, Bootstrap},
    native, validation, Package, Result,
};
use llmlang_spg::named_function_text::NamedFunctionText;
use quote::ToTokens;
use syn::{parse_quote, visit_mut::VisitMut, Block, File, TypePath};

pub(super) const IMPLEMENTATION: &str =
    "64e3911b7d6c8311a51622eae824ff5afd55ba5dd795e55428dd510db9013bd0";
const LAUNCHER: &str = "217293a4911d3d5bcfe8c4a41fb16c094b2bee96d389962f8b321f7a29d733ac";
const FIELD: &str = "d74cc35d3f9fd456f7b22395c5c273a73a082250aef8b1162da4ff2199bb75bc";
const RECOGNIZER: &str = "a1109f16d71323ca0097f4150f6e8d7a6996835a260b3af8344a8ad4ae68e2d9";
const WRITER: &str = "407de3000b6f5a0a1e18bc79a6453c7e61b51da63f3b01ddefb746bebfcc6690";
const CALLS: [(&str, usize); 3] = [(FIELD, 2), (RECOGNIZER, 1), (WRITER, 4)];

/// Undo just the native emitter's spelling of the tuple's byte type.
struct RestoreByteAlias;

impl VisitMut for RestoreByteAlias {
    fn visit_type_path_mut(&mut self, ty: &mut TypePath) {
        if ty.qself.is_none() && ty.path.is_ident("u8") {
            *ty = parse_quote!(U8);
        }
        syn::visit_mut::visit_type_path_mut(self, ty);
    }
}

/// Feed the current named reader only changes to the old Usize type spelling.
struct CanonicalSizeAlias;

impl VisitMut for CanonicalSizeAlias {
    fn visit_type_path_mut(&mut self, ty: &mut TypePath) {
        if ty.qself.is_none() && ty.path.is_ident("Usize") {
            *ty = parse_quote!(USize);
        }
        syn::visit_mut::visit_type_path_mut(self, ty);
    }
}

/// Independently recover the complete function from its exact emitted Rust item.
fn archived(file: &File) -> Result<Block> {
    let symbol = native::source_symbol(IMPLEMENTATION);
    let expected: syn::Signature = parse_quote!(fn #symbol(input: &[u8]) -> Vec<u8>);
    let emitted = emitted(file, symbol)?;
    if !emitted.attrs.is_empty()
        || !matches!(emitted.vis, syn::Visibility::Inherited)
        || emitted.sig.to_token_stream().to_string() != expected.to_token_stream().to_string()
    {
        return Err(validation(
            "changed archived project-call signature or scope",
        ));
    }
    let mut body = historical_body(emitted, &CALLS)?;
    RestoreByteAlias.visit_block_mut(&mut body);
    Ok(body)
}

/// Compare all typed statements under the original five unique dependency edges.
pub(super) fn compare(
    package: &Package,
    bootstrap: &Bootstrap,
    file: &File,
) -> Result<(String, String)> {
    check_private(
        package,
        bootstrap,
        OWNER,
        IMPLEMENTATION,
        "(input: ByteSlice) -> ByteVec",
        1,
        5,
    )?;
    if !direct(bootstrap, LAUNCHER, IMPLEMENTATION)
        || CALLS
            .iter()
            .any(|&(callee, _)| !direct(bootstrap, IMPLEMENTATION, callee))
        || !native::slice_len_is_intrinsic(
            &package.manifest.language_version,
            &bootstrap.bindings.interfaces[IMPLEMENTATION],
        )
    {
        return Err(validation(
            "changed archived project-call edge or intrinsic",
        ));
    }

    let row = &package.tables["functions"][IMPLEMENTATION];
    let signature = package.function_signature(row).map_err(validation)?;
    let source = row["canonical_body"]
        .as_str()
        .ok_or_else(|| validation("missing archived project-call source"))?;
    let mut stored: Block = syn::parse_str(source).map_err(validation)?;
    let mut historical = archived(file)?;
    if stored.to_token_stream().to_string() != historical.to_token_stream().to_string() {
        return Err(validation(
            "archived project-call emission differs from the complete stored source",
        ));
    }
    CanonicalSizeAlias.visit_block_mut(&mut stored);
    CanonicalSizeAlias.visit_block_mut(&mut historical);

    let (clone, append) = byte_vectors(bootstrap, IMPLEMENTATION)?.into_requirements();
    let (text, old) = NamedFunctionText::from_bootstrap_emitter(
        historical.to_token_stream(),
        &signature,
        clone,
        append,
    )
    .map_err(validation)?;
    let calls = text
        .call_projector_calls()
        .map_err(validation)?
        .ok_or_else(|| validation("missing archived project-call named reference list"))?;
    if calls.iter().zip(CALLS).any(|(actual, (expected, _))| {
        actual.impl_hash != expected
            || actual.required_contract_hash != super::bootstrap_path::CONTRACT
    }) {
        return Err(validation("changed archived project-call named reference"));
    }

    let imports = bootstrap_calls::byte_vectors(package)?;
    let (_, candidate) = NamedFunctionText::from_bootstrap_emitter(
        stored.to_token_stream(),
        &signature,
        imports["stdlib.to_vec"].clone(),
        imports["stdlib.extend_from_slice"].clone(),
    )
    .map_err(validation)?;
    Ok((
        old.body.body_hash().map_err(validation)?,
        candidate.body.body_hash().map_err(validation)?,
    ))
}

#[test]
fn archived_project_call_preserves_field_roles_calls_and_frames() -> Result<()> {
    use super::{
        bootstrap_projector_equivalence::{DETACHED_REWRITE, DETACHED_REWRITE_PROBE},
        framing_projection::lower_entry_with_probe,
        native_projection::PACKAGES,
        Server,
    };
    use quote::quote;
    use std::path::Path;

    let package = Server::load_snapshot(&Path::new(PACKAGES).join(crate::bootstrap_tokens::ARCHIVE))?
        .0
        .package();
    let bootstrap = lower_entry_with_probe(
        OWNER,
        &package,
        Some((DETACHED_REWRITE_PROBE, DETACHED_REWRITE)),
    )?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    let (old, candidate) = compare(&package, &bootstrap, &file)?;
    assert_eq!(old, candidate);
    let symbol = native::source_symbol(IMPLEMENTATION);
    let writer = native::source_symbol(WRITER);
    let recognizer = native::source_symbol(RECOGNIZER);
    for (before, after) in [
        (quote!(offset += 4), quote!(offset += 3)),
        (quote!(#writer), quote!(#recognizer)),
        (quote!(&mut operands[..]), quote!(&mut operands[..2])),
        (quote!(b"LSC\x00\x13LSW\x02"), quote!(b"LSC\x00\x12LSW\x02")),
    ] {
        let mut changed = file.clone();
        let item = changed
            .items
            .iter_mut()
            .find_map(|item| match item {
                syn::Item::Fn(function) if function.sig.ident == symbol => Some(function),
                _ => None,
            })
            .expect("archived project-call emission");
        let original = item.block.to_token_stream().to_string();
        let mutated = original.replacen(&before.to_string(), &after.to_string(), 1);
        assert_ne!(original, mutated, "{before}");
        item.block = Box::new(syn::parse_str(&mutated).map_err(validation)?);
        assert!(compare(&package, &bootstrap, &changed).is_err(), "{before}");
    }
    Ok(())
}
