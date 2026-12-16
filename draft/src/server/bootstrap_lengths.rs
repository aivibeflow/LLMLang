//! U018 evidence for the pinned length call and the framing header reader.
use super::{
    bootstrap_calls,
    bootstrap_path::{check_private, CONTRACT},
    callable_source,
    framing_projection::{self, Bootstrap},
    native, validation, Package, Result,
};
pub(super) use llmlang_spg::canonical_ast::BOOTSTRAP_LENGTH_FIELD as LENGTH_FIELD;
use quote::ToTokens;

pub(super) const HEADER: &str = "29f94a3a42a2441fc0587a5fc365f719cf00c968b373dfb19b6a7ac832d636e3";
const HEADER_HASH: &str = "09487f7ca1bee673e0825e600d0f1442ed34fab0ef1f36673d50c992410b6ea3";
const CALL_HASH: &str = "7f861cc056e508575dcc919f9042f834de9cfb71c958c39063d75045b5177548";
const FIELD_HASH: &str = "04be7ddec148ce3928f8d9b121f36eb0a54b848060818a47c40f9d6de1661fdc";

pub(super) fn compare_field(
    package: &Package, bootstrap: &Bootstrap, file: &syn::File,
) -> Result<(String, String)> {
    check_private(
        package, bootstrap, super::bootstrap_tokens::OWNER, LENGTH_FIELD,
        "(input: ByteSlice, start: Usize) -> Usize", 5, 0,
    )?;
    let field = native::source_symbol(LENGTH_FIELD);
    let item = framing_projection::emitted(file, field.clone())?;
    let expected: syn::ItemFn = syn::parse_quote! {
        fn #field(input: &[u8], start: Usize) -> Usize {
            let length = <[_]>::len(&(input)[..]);
            if start > length || length - start < 4 { return length + 1; }
            let count = (input[start] as Usize) + ((input[start + 1] as Usize) << 8)
                + ((input[start + 2] as Usize) << 16) + ((input[start + 3] as Usize) << 24);
            if count > length - start - 4 { return length + 1; }
            start + 4 + count
        }
    };
    if expected.to_token_stream().to_string() != item.to_token_stream().to_string() {
        return Err(validation(format!("changed length-field emission: {}", item.to_token_stream())));
    }

    let row = &package.tables["functions"][LENGTH_FIELD];
    let candidate = callable_source::project_with_imports(
        package, package.function_signature(row).map_err(validation)?,
        row["canonical_body"].as_str().ok_or_else(|| validation("missing length-field source"))?,
        &Default::default(),
    )?;
    let canonical = candidate.body_hash().map_err(validation)?;
    let native_shape = llmlang_spg::named_function_text::field_end_body().body_hash().map_err(validation)?;
    assert_eq!(native_shape, FIELD_HASH, "independently encoded length reader");
    assert_eq!(canonical, FIELD_HASH, "complete historical length reader");
    Ok((native_shape, canonical))
}

fn check_header_emission(item: &syn::ItemFn) -> Result<()> {
    let header = native::source_symbol(HEADER);
    let expected: syn::ItemFn = syn::parse_quote! {
        fn #header(header: &[u8]) -> u64 {
            if <[_]>::len(&(header)[..]) != 40 { return 0; }
            let compressed = (header[0] as u64) | ((header[1] as u64) << 8)
                | ((header[2] as u64) << 16) | ((header[3] as u64) << 24);
            let raw = (header[4] as u64) | ((header[5] as u64) << 8)
                | ((header[6] as u64) << 16) | ((header[7] as u64) << 24);
            if compressed == 0 || compressed > 1052704 || raw == 0 || raw > 1048576 {
                return 0;
            }
            (raw << 32) | compressed
        }
    };
    if expected.to_token_stream().to_string() != item.to_token_stream().to_string() {
        return Err(validation(format!(
            "changed framing header emission: {}",
            item.to_token_stream()
        )));
    }
    Ok(())
}

pub(super) fn compare_header(
    package: &Package,
    bootstrap: &Bootstrap,
    file: &syn::File,
) -> Result<(String, String)> {
    check_private(
        package,
        bootstrap,
        framing_projection::OWNER,
        HEADER,
        "(header: ByteSlice) -> U64",
        1,
        0,
    )?;
    let item = framing_projection::emitted(file, native::source_symbol(HEADER))?;
    check_header_emission(item)?;
    let row = &package.tables["functions"][HEADER];
    let candidate = callable_source::project_with_imports(
        package,
        package.function_signature(row).map_err(validation)?,
        row["canonical_body"]
            .as_str()
            .ok_or_else(|| validation("missing header source"))?,
        &Default::default(),
    )?;
    assert_eq!(candidate, llmlang_spg::named_function_text::framing_header_body());
    let hash = candidate.body_hash().map_err(validation)?;
    assert_eq!(hash, HEADER_HASH, "independently encoded header");
    Ok((HEADER_HASH.into(), hash))
}

#[test]
fn length_call_keeps_the_exact_pin_contract_and_roles() -> Result<()> {
    use super::{bootstrap_tokens::OWNER, native_projection::PACKAGES, Server};
    use quote::quote;
    let package = Server::load_snapshot(&std::path::Path::new(PACKAGES).join(OWNER))?
        .0
        .package();
    let bootstrap = framing_projection::lower_entry(OWNER, &package)?;
    check_private(
        &package,
        &bootstrap,
        OWNER,
        LENGTH_FIELD,
        "(input: ByteSlice, start: Usize) -> Usize",
        5,
        0,
    )?;
    super::changes::check_exact_function_contract(&package, CONTRACT)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    let token = native::source_symbol(LENGTH_FIELD);
    for caller in [
        "3f6971a5ebc9e96b7cc94b585a44592ab9b6feea39e5c503915f3ecedaae50d5",
        "557e374a4116e4ea642faab3c1331f35a464d8e485bd735aaa5701b08bcf66b0",
        "64e3911b7d6c8311a51622eae824ff5afd55ba5dd795e55428dd510db9013bd0",
    ] {
        let item = framing_projection::emitted(&file, native::source_symbol(caller))?;
        assert_eq!(
            item.to_token_stream()
                .to_string()
                .matches(&quote!(#token(input, offset)).to_string())
                .count(),
            1
        );
    }
    let row = &package.tables["functions"][LENGTH_FIELD];
    let imports = bootstrap_calls::byte_vectors(&package)?;
    let project = |package: &Package, source: &str| {
        let signature = package.function_signature(row).map_err(validation)?;
        callable_source::project_with_imports(package, signature, source, &imports)?
            .body_hash()
            .map_err(validation)
    };
    let source = format!(r#"{{ call("{LENGTH_FIELD}", "{CONTRACT}", input, start) }}"#);
    assert_eq!(project(&package, &source)?, CALL_HASH);
    assert_ne!(
        project(&package, &source.replace("input, start", "input, 0"))?,
        CALL_HASH
    );
    for (before, after) in [
        ("input, start", "start, input"),
        ("input, start", "&input[1..], start"),
        ("input, start", "&mut input[..], start"),
        ("input, start", "input, 0_i64"),
        ("input, start", "input"),
        (LENGTH_FIELD, super::bootstrap_tokens::OPERATOR),
    ] {
        assert!(
            project(&package, &source.replace(before, after)).is_err(),
            "{after}"
        );
    }
    assert!(project(&package, &source.replace(CONTRACT, &"ab".repeat(32))).is_err());
    let mut changed = package.clone();
    changed
        .tables
        .get_mut("functions")
        .unwrap()
        .get_mut(LENGTH_FIELD)
        .unwrap()["canonical_body"] = serde_json::json!("{ start }");
    assert!(project(&changed, &source).is_err());
    Ok(())
}

#[test]
fn header_rejects_unbounded_shifts_and_distinguishes_byte_order() -> Result<()> {
    use super::{native_projection::PACKAGES, Server};
    let package = Server::load_snapshot(&std::path::Path::new(PACKAGES).join(framing_projection::OWNER))?
        .0
        .package();
    let row = &package.tables["functions"][HEADER];
    let source = row["canonical_body"].as_str().unwrap();
    let project = |source: &str| {
        callable_source::project_with_imports(
            &package,
            package.function_signature(row).map_err(validation)?,
            source,
            &Default::default(),
        )?
        .body_hash()
        .map_err(validation)
    };
    assert_eq!(project(source)?, HEADER_HASH);
    for (old, new) in [
        ("<< 32", ">> 32"),
        ("<< 32", "<< 63"),
        ("header[1]", "header[2]"),
        ("1052704", "1052705"),
        ("| compressed", "| raw"),
    ] {
        let changed = source.replace(old, new);
        assert_ne!(changed, source);
        assert_ne!(project(&changed)?, HEADER_HASH);
    }
    for (old, new) in [
        ("<< 32", "<< 64"),
        ("<< 32", "<< raw"),
        ("<< 32", "<< 32_i64"),
        ("as U64", "as Usize"),
    ] {
        let changed = source.replace(old, new);
        assert_ne!(changed, source);
        assert!(project(&changed).is_err());
    }
    Ok(())
}
