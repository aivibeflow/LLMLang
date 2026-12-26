//! U018 comparison of the historical guarded byte-index helper.
use super::{
    bootstrap_path::check_private,
    bootstrap_tokens::OWNER,
    callable_source,
    framing_projection::{self, Bootstrap},
    native, validation, Package, Result,
};
use quote::ToTokens;

pub(super) use llmlang_spg::canonical_ast::ARCHIVED_BOOTSTRAP_SIGNED_READ as INDEX;
const BODY_HASH: &str = "6609de78e235a0667a5a89e1c925f9085cde802f96c01903c2f07c02912b82e8";

fn check_emission(item: &syn::ItemFn) -> Result<()> {
    let index = native::source_symbol(INDEX);
    let expected: syn::ItemFn = syn::parse_quote! {
        fn #index(input: &[u8], offset: I32) -> I32 {
            if offset < 0_i32 { return -1_i32; }
            let index = offset as Usize;
            if index >= <[_]>::len(&(input)[..]) { return -1_i32; }
            return input[index] as i32;
        }
    };
    if expected.to_token_stream().to_string() != item.to_token_stream().to_string() {
        return Err(validation(format!(
            "changed guarded index emission: {}",
            item.to_token_stream()
        )));
    }
    Ok(())
}

pub(super) fn compare_index(
    package: &Package,
    bootstrap: &Bootstrap,
    file: &syn::File,
) -> Result<(String, String)> {
    check_private(
        package,
        bootstrap,
        OWNER,
        INDEX,
        "(input: ByteSlice, offset: I32) -> I32",
        2,
        0,
    )?;
    check_emission(framing_projection::emitted(file, native::source_symbol(INDEX))?)?;
    let row = &package.tables["functions"][INDEX];
    let source = row["canonical_body"]
        .as_str()
        .ok_or_else(|| validation("missing index helper source"))?;
    let hash = project(package, source)?;
    assert_eq!(hash, BODY_HASH);
    Ok((BODY_HASH.into(), hash))
}

fn project(package: &Package, source: &str) -> Result<String> {
    let row = &package.tables["functions"][INDEX];
    callable_source::project_with_imports(
        package,
        package.function_signature(row).map_err(validation)?,
        source,
        &Default::default(),
    )?
    .body_hash()
    .map_err(validation)
}

#[test]
fn guarded_offset_preserves_signed_rejection_and_the_bounds_check() -> Result<()> {
    use super::{native_projection::PACKAGES, Server};
    let package = Server::load_snapshot(&std::path::Path::new(PACKAGES).join(crate::bootstrap_tokens::ARCHIVE))?
        .0
        .package();
    let source = package.tables["functions"][INDEX]["canonical_body"]
        .as_str()
        .unwrap();
    assert_eq!(project(&package, source)?, BODY_HASH);
    for (old, new) in [
        ("index >= slice::len(input)", "index > slice::len(input)"),
        ("return input[index]", "return input[index + 1]"),
        (
            "{ return -1_i32; }\n    return input",
            "{ return -2_i32; }\n    return input",
        ),
    ] {
        let changed = source.replace(old, new);
        assert_ne!(changed, source);
        assert_ne!(project(&package, &changed)?, BODY_HASH);
    }
    for (old, new) in [
        ("if offset < 0_i32 { return -1_i32; }", ""),
        ("offset < 0_i32", "offset > 0_i32"),
        ("offset < 0_i32", "offset < -1_i32"),
        ("offset < 0_i32", "0_i32 < offset"),
        (
            "let index = offset as Usize;",
            "let other = 0_i32; let index = offset as Usize;",
        ),
        (
            "let index = offset as Usize;",
            "let index = (offset + 1_i32) as Usize;",
        ),
        (
            "{ return -1_i32; }\n    let index",
            "{ let ignored = -1_i32; }\n    let index",
        ),
    ] {
        let changed = source.replace(old, new);
        assert_ne!(changed, source);
        assert!(project(&package, &changed).is_err());
    }
    Ok(())
}
