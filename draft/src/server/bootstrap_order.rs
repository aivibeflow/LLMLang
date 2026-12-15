//! U018 evidence for the framing byte comparator and the blocked range matches.
use super::{
    bootstrap_path::check_private,
    callable_source,
    framing_projection::{self, Bootstrap},
    native, validation, Package, Result,
};
use quote::ToTokens;

pub(super) const ORDER: &str = "9923e5d411d550274da51ad6103e2cfb84d7798761e446739cbd85813401cdda";
const ORDER_HASH: &str = "0fcb7145e36fcb8dd23b7522fc7da7e2899e579c788e01d196c679e649c3d4ed";

fn check_order_emission(item: &syn::ItemFn) -> Result<()> {
    let cmp = native::source_symbol(ORDER);
    let expected: syn::ItemFn = syn::parse_quote! {
        fn #cmp(left: &[u8], right: &[u8]) -> I32 {
            let a_length = <[_]>::len(&(left)[..]);
            let b_length = <[_]>::len(&(right)[..]);
            let length = if a_length < b_length { a_length } else { b_length };
            let mut at: Usize = 0;
            while at < length {
                if left[at] < right[at] { return -1; }
                if left[at] > right[at] { return 1; }
                at += 1;
            }
            if a_length < b_length { -1 } else if a_length > b_length { 1 } else { 0 }
        }
    };
    if expected.to_token_stream().to_string() != item.to_token_stream().to_string() {
        return Err(validation(format!(
            "changed byte comparator emission: {}",
            item.to_token_stream()
        )));
    }
    Ok(())
}

pub(super) fn compare_order(
    package: &Package,
    bootstrap: &Bootstrap,
    file: &syn::File,
) -> Result<(String, String)> {
    check_private(
        package,
        bootstrap,
        framing_projection::OWNER,
        ORDER,
        "(left: ByteSlice, right: ByteSlice) -> I32",
        4,
        0,
    )?;
    let item = framing_projection::emitted(file, native::source_symbol(ORDER))?;
    check_order_emission(item)?;
    let row = &package.tables["functions"][ORDER];
    let hash = callable_source::project_with_imports(
        package,
        package.function_signature(row).map_err(validation)?,
        row["canonical_body"]
            .as_str()
            .ok_or_else(|| validation("missing byte order source"))?,
        &Default::default(),
    )?
    .body_hash()
    .map_err(validation)?;
    assert_eq!(hash, ORDER_HASH);
    Ok((ORDER_HASH.into(), hash))
}

#[test]
fn byte_order_keeps_signed_results_and_both_length_arms() -> Result<()> {
    use super::{native_projection::PACKAGES, Server};
    let package = Server::load_snapshot(&std::path::Path::new(PACKAGES).join(framing_projection::OWNER))?
        .0
        .package();
    let row = &package.tables["functions"][ORDER];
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
    assert_eq!(project(source)?, ORDER_HASH);
    for (old, new) in [
        ("left[at] < right[at]", "right[at] < left[at]"),
        ("return -1", "return 1"),
        ("return -1", "return -2147483648"),
        ("b_length { 1 } else { 0 }", "b_length { 1 } else { -1 }"),
    ] {
        let changed = source.replace(old, new);
        assert_ne!(source, changed);
        assert_ne!(project(&changed)?, ORDER_HASH);
    }
    assert_eq!(
        ORDER_HASH,
        project(&source.replace("return -1", "return -1_i32"))?
    );
    for (old, new) in [
        ("{ a_length } else { b_length }", "{ b_length } else { a_length }"),
        ("return -1", "return -2147483649"),
        ("return -1", "return -1_u32"),
    ] {
        let changed = source.replace(old, new);
        assert_ne!(source, changed);
        assert!(project(&changed).is_err());
    }
    Ok(())
}

#[test]
fn historical_byte_range_matches_still_fail_closed() -> Result<()> {
    use super::{
        bootstrap_calls, bootstrap_path::TO_VEC, bootstrap_tokens::OWNER, native_projection::PACKAGES, Server,
    };
    use quote::quote;
    use syn::visit_mut::{self, VisitMut};

    struct Matches(Vec<syn::ExprMatch>);
    impl VisitMut for Matches {
        fn visit_expr_match_mut(&mut self, branch: &mut syn::ExprMatch) {
            self.0.push(branch.clone());
            visit_mut::visit_expr_match_mut(self, branch);
        }
    }
    let package = Server::load_snapshot(&std::path::Path::new(PACKAGES).join(OWNER))?
        .0
        .package();
    let boot = framing_projection::lower_entry(OWNER, &package)?;
    let file = syn::parse_file(&boot.output.source).map_err(validation)?;
    let imports = bootstrap_calls::byte_vectors(&package)?;
    let to_vec = native::source_symbol(TO_VEC);
    for (caller, scrutinee) in [
        (
            "3f6971a5ebc9e96b7cc94b585a44592ab9b6feea39e5c503915f3ecedaae50d5",
            quote!(input[byte]),
        ),
        (
            "557e374a4116e4ea642faab3c1331f35a464d8e485bd735aaa5701b08bcf66b0",
            quote!(input[byte]),
        ),
        (
            "64e3911b7d6c8311a51622eae824ff5afd55ba5dd795e55428dd510db9013bd0",
            quote!(input[offset + byte]),
        ),
    ] {
        let mut emitted = framing_projection::emitted(&file, native::source_symbol(caller))?.clone();
        let mut observed = Matches(Vec::new());
        observed.visit_item_fn_mut(&mut emitted);
        let mut matching = observed
            .0
            .iter()
            .filter(|branch| branch.expr.to_token_stream().to_string() == scrutinee.to_string());
        let branch = matching
            .next()
            .ok_or_else(|| validation("missing historical byte match"))?;
        assert!(matching.next().is_none());
        let [accept, fallback] = branch.arms.as_slice() else {
            return Err(validation("changed historical byte match arm count"));
        };
        assert!(accept.guard.is_none() && fallback.guard.is_none());
        assert_eq!(
            accept.pat.to_token_stream().to_string(),
            quote!(b'0'..=b'9' | b'a'..=b'f').to_string()
        );
        assert_eq!(accept.body.to_token_stream().to_string(), quote!(()).to_string());
        assert!(matches!(fallback.pat, syn::Pat::Wild(_)));
        assert!(matches!(&*fallback.body, syn::Expr::Return(ret)
            if ret.expr.as_ref().is_some_and(|expr| matches!(&**expr, syn::Expr::Call(call)
                if call.func.to_token_stream().to_string() == to_vec.to_string()
                && call.args.len() == 1 && call.args[0].to_token_stream().to_string().contains("b\"\"")))));

        let row = &package.tables["functions"][caller];
        let source = row["canonical_body"].as_str().unwrap();
        // A synthetic overlap must remain outside the supported frontend,
        // just like the original disjoint alternatives.
        for (from, to) in [
            ("b'a'..=b'f'", "b'a'..=b'f'"),
            ("b'a'..=b'f'", "b'5'..=b'f'"),
            ("b'a'..=b'f'", "b'a'..b'f'"),
        ] {
            let changed = source.replacen(from, to, 1);
            assert_eq!(changed == source, from == to);
            let error = callable_source::project_with_imports(
                &package,
                package.function_signature(row).map_err(validation)?,
                &changed,
                &imports,
            )
            .unwrap_err();
            assert!(
                error
                    .message
                    .ends_with("general match statements are outside this projection"),
                "{}",
                error.message
            );
        }
    }

    for byte in 0_u8..=255 {
        let accepted = match byte {
            b'0'..=b'9' | b'a'..=b'f' => true,
            _ => false,
        };
        assert_eq!(accepted, b"0123456789abcdef".contains(&byte));
    }
    let overlapping = |byte| match byte {
        b'0'..=b'9' => 1,
        b'5'..=b'f' => 2,
        _ => 3,
    };
    for (byte, expected) in [
        (b'/', 3),
        (b'0', 1),
        (b'5', 1),
        (b'9', 1),
        (b':', 2),
        (b'f', 2),
        (b'g', 3),
    ] {
        assert_eq!(overlapping(byte), expected);
    }
    Ok(())
}

#[test]
fn proposed_range_if_preserves_single_read_and_fallback_in_the_byte_domain() {
    use std::cell::Cell;

    // A comparison experiment only. The canonical source reader still
    // rejects the historical match syntax.
    fn run(byte: u8, use_if: bool) -> (bool, u8, u8) {
        let reads = Cell::new(0_u8);
        let rejects = Cell::new(0_u8);
        let read = || {
            reads.set(reads.get() + 1);
            byte
        };
        let fallback = || {
            rejects.set(rejects.get() + 1);
            false
        };
        let result = if use_if {
            let value: u8 = read();
            if (value >= b'0' && value <= b'9') || (value >= b'a' && value <= b'f') {
                true
            } else {
                fallback()
            }
        } else {
            match read() {
                b'0'..=b'9' | b'a'..=b'f' => true,
                _ => fallback(),
            }
        };
        (result, reads.get(), rejects.get())
    }

    for byte in 0..=u8::MAX {
        let allowed = b"0123456789abcdef".contains(&byte);
        let expected = (allowed, 1, u8::from(!allowed));
        assert_eq!(run(byte, false), expected, "historical byte {byte}");
        assert_eq!(run(byte, true), expected, "proposed byte {byte}");
    }
}
