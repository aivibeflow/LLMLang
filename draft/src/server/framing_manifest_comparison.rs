//! U018 comparison for the archived framing dependency manifest matcher.
use super::{
    bootstrap_path::check_private, callable_source,
    framing_projection::{self, Bootstrap, OWNER},
    native, validation, Package, Result,
};
use quote::ToTokens;
use syn::{Expr, Pat, Stmt};

pub(super) const MANIFEST: &str = "8d269e6f78db99a0ab44be60f9dbf9109d89313141019319ebf0268af0aced67";
const PREFIX: &[u8] = b"{\"profile\":\"llmlang.spg.tables.v15\",\"language_version\":\"2.5.8.1.1\",\"language_component_registry_digest\":\"455f7cd2d2d7a113645df451b5b3bed3ddfe1d98099b71eabae516d4060c11e6\",\"dependencies\":";
const PROFILES: [(u8, &[u8]); 5] = [
    (0, b"{\"builtin\":\"0.4.32\",\"stdlib\":\"0.9.41\"}}\n"),
    (4, b"{\"builtin\":\"0.4.32\",\"stdlib\":\"0.9.42\"}}\n"),
    (1, b"{}}\n"),
    (2, b"{\"builtin\":\"0.4.32\"}}\n"),
    (3, b"{\"builtin\":\"0.4.32\",\"syscalls\":\"39\"}}\n"),
];

/// Match the complete original native function, including every literal byte.
fn historical(item: &syn::ItemFn) -> Result<()> {
    let name = native::source_symbol(MANIFEST);
    let prefix = syn::LitByteStr::new(PREFIX, name.span());
    let arms = PROFILES.map(|(selector, bytes)| {
        let number = syn::LitInt::new(&selector.to_string(), name.span());
        let literal = syn::LitByteStr::new(bytes, name.span());
        quote::quote!(#number => tail == #literal,)
    });
    let expected: syn::ItemFn = syn::parse_quote! {
        fn #name(input: &[u8], profile: u8) -> bool {
            let prefix = #prefix;
            let start = <[_]>::len(&(prefix)[..]);
            if <[_]>::len(&(input)[..]) < start || &input[..start] != prefix {
                return false;
            }
            let tail = &input[start..];
            match profile {
                #(#arms)*
                _ => false,
            }
        }
    };
    if item.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(format!("changed framing dependency manifest emission: {}", item.to_token_stream())));
    }
    Ok(())
}

/// Express the final literal dispatch as ordered early returns for the scalar projector.
fn candidate(package: &Package, source: &str) -> Result<String> {
    let row = &package.tables["functions"][MANIFEST];
    let signature = package.function_signature(row).map_err(validation)?;
    let mut block: syn::Block = syn::parse_str(source).map_err(validation)?;
    let Some(Stmt::Expr(Expr::Match(dispatch), None)) = block.stmts.pop() else {
        return Err(validation("expected terminal framing profile dispatch"));
    };
    if !dispatch.attrs.is_empty() || !matches!(dispatch.expr.as_ref(),
        Expr::Path(path) if path.attrs.is_empty() && path.qself.is_none() && path.path.is_ident("profile"))
    {
        return Err(validation("framing manifest dispatch must read its U8 selector"));
    }
    let mut arms = dispatch.arms;
    let fallback = arms.pop().filter(|arm| arm.attrs.is_empty() && arm.guard.is_none()
        && matches!(&arm.pat, Pat::Wild(pattern) if pattern.attrs.is_empty()))
        .ok_or_else(|| validation("missing final framing manifest default"))?;
    let selector = dispatch.expr;
    let mut seen = std::collections::BTreeSet::new();
    for arm in arms {
        let Pat::Lit(pattern) = arm.pat else {
            return Err(validation("expected U8 literal framing profile"));
        };
        let syn::Lit::Int(number) = pattern.lit else {
            return Err(validation("expected integer framing profile"));
        };
        if !arm.attrs.is_empty() || arm.guard.is_some() || !pattern.attrs.is_empty()
            || !number.suffix().is_empty() || !seen.insert(number.base10_parse::<u8>().map_err(validation)?)
        {
            return Err(validation("changed framing manifest profile arm"));
        }
        let result = arm.body;
        block.stmts.push(syn::parse_quote!(if #selector == #number { return #result; }));
    }
    let default = fallback.body;
    block.stmts.push(syn::parse_quote!(return #default;));
    let body = callable_source::project_with_imports(
        package, signature, &block.to_token_stream().to_string(), &Default::default(),
    )?;
    body.body_hash().map_err(validation)
}

/// Compare both paths under the original private signature and two incoming calls.
pub(super) fn compare(package: &Package, bootstrap: &Bootstrap, file: &syn::File) -> Result<(String, String)> {
    check_private(package, bootstrap, OWNER, MANIFEST, "(input: ByteSlice, profile: U8) -> Bool", 2, 0)?;
    if !native::slice_len_is_intrinsic(&package.manifest.language_version, &bootstrap.bindings.interfaces[MANIFEST]) {
        return Err(validation("changed framing manifest length intrinsic"));
    }
    historical(framing_projection::emitted(file, native::source_symbol(MANIFEST))?)?;
    let source = package.tables["functions"][MANIFEST]["canonical_body"].as_str()
        .ok_or_else(|| validation("missing framing dependency manifest source"))?;
    // Reproduce with tests/framing_manifest_reference.py.
    Ok(("88d970840265f4be31e72fd4edbeb4a6623ff1a02af076587ebc579a2b2694a5".into(), candidate(package, source)?))
}

/// Detect changed selectors, tail bytes and the length guard predicate.
#[test]
fn shipped_manifest_dispatch_keeps_all_profiles_and_length_guard() -> Result<()> {
    use super::{native_projection::PACKAGES, Server};
    let package = Server::load_snapshot(&std::path::Path::new(PACKAGES).join(crate::framing_projection::ARCHIVE))?.0.package();
    let source = package.tables["functions"][MANIFEST]["canonical_body"].as_str()
        .ok_or_else(|| validation("missing framing dependency manifest source"))?;
    let original = candidate(&package, source)?;
    for (before, after) in [
        ("0.9.42", "0.9.43"),
        ("4 =>", "5 =>"),
        ("slice::len(input) < start", "slice::len(input) <= start"),
    ] {
        let variant = source.replace(before, after);
        assert_ne!(source, variant);
        assert_ne!(candidate(&package, &variant)?, original);
    }
    let duplicate = source.replace("4 =>", "0 =>");
    assert!(candidate(&package, &duplicate).is_err());
    Ok(())
}
