//! U018 evidence for the historical compiler's guarded prefix rewrite.
use super::{
    bootstrap_calls,
    bootstrap_path::{byte_vectors, check_private, literal, slice, vector, EXTEND, TO_VEC},
    bootstrap_tokens::OWNER,
    callable_source,
    framing_projection::{self, Bootstrap},
    native, validation, Package, Result,
};
use llmlang_spg::canonical_ast::{
    BodyType, Comparison, Expression as E, OwnerBorrow, ScalarBody, ScalarType, Statement as S,
};
use quote::ToTokens;

pub(super) const PREFIX_REWRITE: &str = "747fc02618aa2c07932188f96f05a74bb17533af69db641c7905717361ace868";
const HASH: &str = "874765e44454c4511e4cc4dfcc4caf51add974e4ff66a35830c25eec2bfa7f34";

fn check_emission(item: &syn::ItemFn) -> Result<()> {
    let [rewriter, clone, append] = [PREFIX_REWRITE, TO_VEC, EXTEND].map(native::source_symbol);
    let expected: syn::ItemFn = syn::parse_quote! {
        fn #rewriter(source: &[u8], implementation: &[u8], contract: &[u8]) -> Vec<u8> {
            let prefix = b"pub fn scalar";
            let width = <[_]>::len(&(prefix)[..]);
            if <[_]>::len(&(source)[..]) <= width || &source[..width] != prefix {
                return #clone(&(b"")[..]);
            }
            let mut output = #clone(&(b"fn pinned_")[..]);
            #append(&mut (output), &(implementation)[..]);
            #append(&mut (output), &(b"_")[..]);
            #append(&mut (output), &(contract)[..]);
            #append(&mut (output), &(&source[width..])[..]);
            output
        }
    };
    if item.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(format!(
            "changed compiler prefix rewrite emission: {}",
            item.to_token_stream()
        )));
    }
    Ok(())
}

fn historical(bootstrap: &Bootstrap) -> Result<ScalarBody> {
    let ops = byte_vectors(bootstrap, PREFIX_REWRITE)?;
    let var = |id| Box::new(E::Binding { id });
    let width = E::Integer {
        ty: ScalarType::Usize,
        value: "0".into(),
    };
    let comparison = |operator, left, right| E::Compare {
        operator,
        left,
        right,
    };
    let result = vector(OwnerBorrow::Owned);
    let mut statements = vec![
        S::Let {
            id: 3,
            ty: slice(),
            initializer: literal(b"pub fn scalar"),
        },
        S::Let {
            id: 4,
            ty: BodyType::Scalar(ScalarType::Usize),
            initializer: E::SliceLen { operand: var(3) },
        },
        S::If {
            condition: E::LogicalOr {
                left: Box::new(comparison(
                    Comparison::LessOrEqual,
                    Box::new(E::SliceLen { operand: var(0) }),
                    var(4),
                )),
                right: Box::new(comparison(
                    Comparison::NotEqual,
                    Box::new(E::RangeSlice {
                        base: var(0),
                        start: Box::new(width),
                        end: Some(var(4)),
                    }),
                    var(3),
                )),
            },
            then_branch: vec![S::Return {
                value: ops.clone_bytes(literal(b"")),
            }],
            else_branch: vec![],
        },
        S::Let {
            id: 5,
            ty: result.clone(),
            initializer: ops.clone_bytes(literal(b"fn pinned_")),
        },
    ];
    for input in [
        *var(1),
        literal(b"_"),
        *var(2),
        E::RangeSlice {
            base: var(0),
            start: var(4),
            end: None,
        },
    ] {
        statements.push(ops.append(5, input));
    }
    statements.push(S::Return { value: *var(5) });
    Ok(ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: vec![slice(); 3],
        result,
        statements,
    })
}

fn project(package: &Package, source: &str) -> Result<String> {
    let row = &package.tables["functions"][PREFIX_REWRITE];
    let imports = bootstrap_calls::byte_vectors(package)?;
    callable_source::project_with_imports(
        package,
        package.function_signature(row).map_err(validation)?,
        source,
        &imports,
    )?
    .body_hash()
    .map_err(validation)
}

pub(super) fn compare_prefix(
    package: &Package,
    bootstrap: &Bootstrap,
    file: &syn::File,
) -> Result<(String, String)> {
    check_private(
        package,
        bootstrap,
        OWNER,
        PREFIX_REWRITE,
        "(source: ByteSlice, implementation: ByteSlice, contract: ByteSlice) -> ByteVec",
        1,
        2,
    )?;
    check_emission(framing_projection::emitted(
        file,
        native::source_symbol(PREFIX_REWRITE),
    )?)?;
    let old = historical(bootstrap)?.body_hash().map_err(validation)?;
    let source = package.tables["functions"][PREFIX_REWRITE]["canonical_body"]
        .as_str()
        .ok_or_else(|| validation("missing prefix rewrite source"))?;
    let candidate = project(package, source)?;
    assert_eq!(old, HASH);
    assert_eq!(candidate, old);
    Ok((old, candidate))
}

#[test]
fn prefix_rewrite_retains_guard_order_suffix_and_owned_output() -> Result<()> {
    use super::{native_projection::PACKAGES, Server};
    let package = Server::load_snapshot(&std::path::Path::new(PACKAGES).join(OWNER))?
        .0
        .package();
    let source = package.tables["functions"][PREFIX_REWRITE]["canonical_body"]
        .as_str()
        .unwrap();
    assert_eq!(project(&package, source)?, HASH);
    assert_eq!(
        project(&package, &source.replace("source[..width]", "source[0..width]"))?,
        HASH
    );
    for (old, new) in [
        ("pub fn scalar", "pub fn Scalar"),
        ("slice::len(source) <= width", "slice::len(source) < width"),
        ("output, implementation", "output, contract"),
        ("let width = slice::len(prefix);", "let width: Usize = 0;"),
        ("&source[width..]", "&source[width..width]"),
    ] {
        let changed = source.replace(old, new);
        assert_ne!(changed, source);
        assert_ne!(project(&package, &changed)?, HASH);
    }
    for (old, new) in [
        ("let prefix =", "let mut prefix ="),
        ("&source[width..]", "&mut source[width..]"),
        ("&source[width..]", "&source[0..]"),
        ("&source[..width]", "&source[..=width]"),
        ("stdlib::extend_from_slice", "stdlib::push_value"),
    ] {
        let changed = source.replace(old, new);
        assert_ne!(changed, source);
        assert!(project(&package, &changed).is_err(), "{new}");
    }
    Ok(())
}
