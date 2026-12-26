//! U018 comparison of the bootstrap decimal parser and its exact token calls.
use super::{bootstrap_tokens::TOKEN, native, validation, Result};
use quote::ToTokens;

pub(super) const DECIMAL: &str = "cf609c00ca8770b2ad99ed9e0e00bbac91232ba58301ac35c69749160df75ce1";
// Reproduce with tests/bootstrap_decimal_reference.py.
pub(super) const BODY_HASH: &str = "7c117f0321ef54ea22816c577a0d31997939e0f69d8b51d22014c1bd82e02ec4";

pub(super) fn check_emission(item: &syn::ItemFn) -> Result<()> {
    let [decimal, token] = [DECIMAL, TOKEN].map(native::source_symbol);
    let expected: syn::ItemFn = syn::parse_quote! {
        fn #decimal(input: &[u8], start: Usize, result: &mut [u8]) -> Usize {
            let length = <[_]>::len(&(input)[..]);
            if <[_]>::len(&(result)[..]) != 4 { return length + 1; }
            let first = #token(input, start, b"");
            let mut at = first;
            let mut value = 0_u64;
            while at < length {
                let byte = input[at];
                if byte < b'0' || byte > b'9' { break; }
                value = value * 10 + ((byte - b'0') as u64);
                if value > 2_147_483_647 { return length + 1; }
                at += 1;
            }
            if at == first || (at - first > 1 && input[first] == b'0') { return length + 1; }
            let end = #token(input, at, b"_i32");
            if end > length || end != at + 4 { return length + 1; }
            result[0] = (value >> 24) as u8;
            result[1] = (value >> 16) as u8;
            result[2] = (value >> 8) as u8;
            result[3] = value as u8;
            end
        }
    };
    if item.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation("changed bootstrap decimal parser emission"));
    }
    Ok(())
}

#[test]
fn decimal_parser_controls_preserve_width_order_and_bounds() -> Result<()> {
    use super::{
        bootstrap_calls, bootstrap_tokens::OWNER, callable_source, framing_projection,
        native_projection::PACKAGES, Server,
    };
    let package = Server::load_snapshot(&std::path::Path::new(PACKAGES).join(crate::bootstrap_tokens::ARCHIVE))?
        .0
        .package();
    let imports = bootstrap_calls::byte_vectors(&package)?;
    let row = &package.tables["functions"][DECIMAL];
    let source = row["canonical_body"].as_str().unwrap();
    let project = |source: &str| {
        let signature = package.function_signature(row).map_err(validation)?;
        callable_source::project_with_imports(&package, signature, source, &imports)?
            .body_hash()
            .map_err(validation)
    };
    assert_eq!(project(source)?, BODY_HASH);
    for (old, new) in [
        (">> 24", ">> 0"),
        (">> 24", ">> 63"),
        (">> 24", "<< 24"),
        ("result[0] =", "result[3] ="),
        ("2_147_483_647", "2_147_483_648"),
        ("(byte - b'0')", "(byte - b'1')"),
    ] {
        let changed = source.replace(old, new);
        assert_ne!(source, changed);
        assert_ne!(project(&changed)?, BODY_HASH);
    }
    for (old, new) in [
        (">> 24", ">> 64"),
        (">> 24", ">> at"),
        (" as U64", " as I64"),
        (" as U8", " as I8"),
        ("0_u64", "0_i64"),
        ("value * 10", "value * 10_u8"),
    ] {
        let changed = source.replace(old, new);
        assert_ne!(source, changed);
        assert!(project(&changed).is_err(), "{changed}");
    }
    let bootstrap = framing_projection::lower_entry(OWNER, &package)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    let item = framing_projection::emitted(&file, native::source_symbol(DECIMAL))?;
    check_emission(item)?;
    let emitted = item.to_token_stream().to_string();
    for (old, new) in [
        (">> 24", ">> 16"),
        ("as u8", "as i8"),
        ("2_147_483_647", "2_147_483_648"),
    ] {
        let changed = emitted.replace(old, new);
        assert_ne!(emitted, changed);
        assert!(check_emission(&syn::parse_str(&changed).map_err(validation)?).is_err());
    }
    Ok(())
}

#[test]
fn historical_zero_array_initializers_preserve_elements_and_length() -> Result<()> {
    use super::{
        bootstrap_calls, bootstrap_tokens::OWNER, callable_source, framing_projection,
        native_projection::PACKAGES, Server,
    };
    use quote::quote;
    let package = Server::load_snapshot(&std::path::Path::new(PACKAGES).join(crate::bootstrap_tokens::ARCHIVE))?
        .0
        .package();
    let bootstrap = framing_projection::lower_entry(OWNER, &package)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    let imports = bootstrap_calls::byte_vectors(&package)?;
    let project = |source: &str| {
        let row = &package.tables["functions"][DECIMAL];
        let signature = package.function_signature(row).map_err(validation)?;
        callable_source::project_with_imports(&package, signature, source, &imports)?
            .body_hash()
            .map_err(validation)
    };
    for (caller, first, count, hash) in [
        (
            "3f6971a5ebc9e96b7cc94b585a44592ab9b6feea39e5c503915f3ecedaae50d5",
            1,
            8,
            "6ea7e210531abc18f7aa27642497f395a2141af287afa919f6b04db8b83f9124",
        ),
        (
            "64e3911b7d6c8311a51622eae824ff5afd55ba5dd795e55428dd510db9013bd0",
            1,
            14,
            "9c5a5238730af14031bb2c1aeada0d4fb43e9fd7bedbb05c0dedc22e760af2dd",
        ),
        (
            "557e374a4116e4ea642faab3c1331f35a464d8e485bd735aaa5701b08bcf66b0",
            2,
            8,
            "6ea7e210531abc18f7aa27642497f395a2141af287afa919f6b04db8b83f9124",
        ),
    ] {
        let item = framing_projection::emitted(&file, native::source_symbol(caller))?;
        let n = syn::LitInt::new(&count.to_string(), proc_macro2::Span::call_site());
        let source = package.tables["functions"][caller]["canonical_body"]
            .as_str()
            .unwrap();
        let body: syn::Block = syn::parse_str(source).map_err(validation)?;
        for (idx, name) in ["starts", "ends"].into_iter().enumerate() {
            let ident = syn::Ident::new(name, proc_macro2::Span::call_site());
            let stmt = &body.stmts[idx + first];
            assert_eq!(
                stmt.to_token_stream().to_string(),
                quote!(let mut #ident = [0 as Usize; #n];).to_string()
            );
            assert_eq!(
                item.block.stmts[idx + first].to_token_stream().to_string(),
                quote!(let mut #ident = [0 as Usize; #n];).to_string()
            );
            assert_eq!(
                project(&format!("{{ {} {name}[start] }}", stmt.to_token_stream()))?,
                hash
            );
        }
        for invalid in ["1 as Usize", "0 as I64", "start as Usize", "0_i64 as Usize"] {
            assert!(project(&format!("{{ let starts = [{invalid}; {count}]; starts[start] }}")).is_err());
        }
    }
    assert!(project("{ let starts = [0 as Usize; 7]; starts[start] }").is_err());
    Ok(())
}
