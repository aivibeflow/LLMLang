//! U018 evidence for the historical compiler's guarded prefix rewrite.
use super::{
    bootstrap_calls,
    bootstrap_path::{byte_vectors, check_private, direct, literal, slice, vector, CONTRACT, EXTEND, TO_VEC},
    bootstrap_tokens::OWNER,
    callable_source,
    framing_projection::{self, Bootstrap},
    native, validation, Package, Result,
};
use llmlang_spg::canonical_ast::{
    BodyType, Comparison, DirectCall, DirectCallSignature, Expression as E, OwnerBorrow, ScalarBody, ScalarType, Statement as S,
    BOOTSTRAP_SCALAR_FRAME_RENDERER, BOOTSTRAP_SCALAR_FRAME_VALIDATOR,
};
use quote::ToTokens;

pub(super) const PREFIX_REWRITE: &str = "747fc02618aa2c07932188f96f05a74bb17533af69db641c7905717361ace868";
pub(super) const PINNED_RENDERER: &str = "71620684a07e5aabc463499b09c4048c1665ab6b8ad08e82ab0d4312a60bf2e0";
const HASH: &str = "874765e44454c4511e4cc4dfcc4caf51add974e4ff66a35830c25eec2bfa7f34";

fn check_emission(item: &syn::ItemFn, id: &str) -> Result<()> {
    let [rewriter, clone, append] = [id, TO_VEC, EXTEND].map(native::source_symbol);
    let (input, prepare, length_operand) = if id == PINNED_RENDERER {
        let [validate, render] = [BOOTSTRAP_SCALAR_FRAME_VALIDATOR, BOOTSTRAP_SCALAR_FRAME_RENDERER].map(native::source_symbol);
        (quote::format_ident!("frame"), quote::quote! {
            let no_callee = 255_u8;
            if !#validate(frame, no_callee) {
                return #clone(&(b"")[..]);
            }
            let source = #render(frame, false, no_callee);
        }, quote::quote!(&source[..]))
    } else {
        (quote::format_ident!("source"), quote::quote! {}, quote::quote!(source))
    };
    let expected: syn::ItemFn = syn::parse_quote! {
        fn #rewriter(#input: &[u8], implementation: &[u8], contract: &[u8]) -> Vec<u8> {
            #prepare
            let prefix = b"pub fn scalar";
            let width = <[_]>::len(&(prefix)[..]);
            if <[_]>::len(&(#length_operand)[..]) <= width || &source[..width] != prefix {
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

fn historical(bootstrap: &Bootstrap, id: &str) -> Result<ScalarBody> {
    let ops = byte_vectors(bootstrap, id)?;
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
    let mut statements = Vec::new();
    let source = if id == PINNED_RENDERER {
        let tag = BodyType::Scalar(ScalarType::U8);
        let call = |impl_hash: &str, arguments, parameters, result| -> Result<E> {
            Ok(E::DirectCall {
                reference: DirectCall { impl_hash: impl_hash.into(), required_contract_hash: CONTRACT.into() },
                signature: DirectCallSignature::borrowed(parameters, result).map_err(validation)?,
                arguments,
            })
        };
        statements.extend([
            S::Let {
                id: 3, ty: tag.clone(),
                initializer: E::Integer { ty: ScalarType::U8, value: "255".into() },
            },
            S::If {
                condition: E::LogicalNot { operand: Box::new(call(
                    BOOTSTRAP_SCALAR_FRAME_VALIDATOR, vec![*var(0), *var(3)],
                    vec![slice(), tag.clone()], BodyType::Scalar(ScalarType::Bool),
                )?) },
                then_branch: vec![S::Return { value: ops.clone_bytes(literal(b"")) }],
                else_branch: vec![],
            },
            S::Let {
                id: 4, ty: result.clone(),
                initializer: call(BOOTSTRAP_SCALAR_FRAME_RENDERER, vec![*var(0), E::Bool { value: false }, *var(3)],
                    vec![slice(), BodyType::Scalar(ScalarType::Bool), tag], result.clone())?,
            },
        ]);
        4
    } else {
        0
    };
    let prefix = if id == PINNED_RENDERER { 5 } else { 3 };
    let width_id = prefix + 1;
    let output = prefix + 2;
    statements.extend([
        S::Let {
            id: prefix,
            ty: slice(),
            initializer: literal(b"pub fn scalar"),
        },
        S::Let {
            id: width_id,
            ty: BodyType::Scalar(ScalarType::Usize),
            initializer: E::SliceLen { operand: var(prefix) },
        },
        S::If {
            condition: E::LogicalOr {
                left: Box::new(comparison(
                    Comparison::LessOrEqual,
                    Box::new(E::SliceLen { operand: var(source) }),
                    var(width_id),
                )),
                right: Box::new(comparison(
                    Comparison::NotEqual,
                    Box::new(E::RangeSlice {
                        base: var(source),
                        start: Box::new(width),
                        end: Some(var(width_id)),
                    }),
                    var(prefix),
                )),
            },
            then_branch: vec![S::Return {
                value: ops.clone_bytes(literal(b"")),
            }],
            else_branch: vec![],
        },
        S::Let {
            id: output,
            ty: result.clone(),
            initializer: ops.clone_bytes(literal(b"fn pinned_")),
        },
    ]);
    for input in [
        *var(1),
        literal(b"_"),
        *var(2),
        E::RangeSlice {
            base: var(source),
            start: var(width_id),
            end: None,
        },
    ] {
        statements.push(ops.append(output, input));
    }
    statements.push(S::Return { value: *var(output) });
    Ok(ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: vec![slice(); 3],
        result,
        statements,
    })
}

fn project(package: &Package, id: &str, source: &str) -> Result<String> {
    let row = &package.tables["functions"][id];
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
    id: &str,
) -> Result<(String, String)> {
    let (signature, outgoing) = if id == PINNED_RENDERER {
        if ![BOOTSTRAP_SCALAR_FRAME_VALIDATOR, BOOTSTRAP_SCALAR_FRAME_RENDERER]
            .into_iter().all(|callee| direct(bootstrap, id, callee))
            || !direct(bootstrap, &bootstrap.root, id)
        {
            return Err(validation("missing exact archived scalar renderer edge"));
        }
        ("(frame: ByteSlice, implementation: ByteSlice, contract: ByteSlice) -> ByteVec", 4)
    } else {
        ("(source: ByteSlice, implementation: ByteSlice, contract: ByteSlice) -> ByteVec", 2)
    };
    check_private(
        package,
        bootstrap,
        OWNER,
        id,
        signature,
        1,
        outgoing,
    )?;
    check_emission(framing_projection::emitted(
        file,
        native::source_symbol(id),
    )?, id)?;
    let old = historical(bootstrap, id)?.body_hash().map_err(validation)?;
    let source = package.tables["functions"][id]["canonical_body"]
        .as_str()
        .ok_or_else(|| validation("missing prefix rewrite source"))?;
    let candidate = project(package, id, source)?;
    if id == PREFIX_REWRITE {
        assert_eq!(old, HASH);
    }
    assert_eq!(candidate, old);
    Ok((old, candidate))
}

#[test]
fn prefix_rewrite_retains_guard_order_suffix_and_owned_output() -> Result<()> {
    use super::{native_projection::PACKAGES, Server};
    let package = Server::load_snapshot(&std::path::Path::new(PACKAGES).join(crate::bootstrap_tokens::ARCHIVE))?
        .0
        .package();
    let source = package.tables["functions"][PREFIX_REWRITE]["canonical_body"]
        .as_str()
        .unwrap();
    assert_eq!(project(&package, PREFIX_REWRITE, source)?, HASH);
    assert_eq!(
        project(&package, PREFIX_REWRITE, &source.replace("source[..width]", "source[0..width]"))?,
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
        assert_ne!(project(&package, PREFIX_REWRITE, &changed)?, HASH);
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
        assert!(project(&package, PREFIX_REWRITE, &changed).is_err(), "{new}");
    }
    Ok(())
}

#[test]
fn pinned_renderer_preserves_provider_pins_flag_and_borrowed_suffix() -> Result<()> {
    use super::{native_projection::PACKAGES, Server};
    let package = Server::load_snapshot(&std::path::Path::new(PACKAGES).join(crate::bootstrap_tokens::ARCHIVE))?
        .0
        .package();
    let source = package.tables["functions"][PINNED_RENDERER]["canonical_body"]
        .as_str()
        .unwrap();
    let body_hash = project(&package, PINNED_RENDERER, source)?;
    let renamed = source.replace("no_callee", "arity").replace("source", "rendered");
    assert_eq!(project(&package, PINNED_RENDERER, &renamed)?, body_hash);
    for (from, to) in [
        ("frame, false", "frame, true"),
        ("255_u8", "254_u8"),
        ("<= width", "< width"),
        ("source[..width]", "source[width..width]"),
        ("source[width..]", "source[width..width]"),
        ("output, implementation", "output, contract"),
    ] {
        let altered = source.replace(from, to);
        assert_ne!(altered, source);
        assert_ne!(project(&package, PINNED_RENDERER, &altered)?, body_hash);
    }
    for (from, to) in [
        (BOOTSTRAP_SCALAR_FRAME_VALIDATOR, BOOTSTRAP_SCALAR_FRAME_RENDERER),
        (BOOTSTRAP_SCALAR_FRAME_RENDERER, PREFIX_REWRITE),
        ("&source[width..]", "&mut source[width..]"),
        ("&source[width..]", "&source[..=width]"),
    ] {
        let altered = source.replace(from, to);
        assert_ne!(altered, source);
        assert!(project(&package, PINNED_RENDERER, &altered).is_err());
    }
    Ok(())
}
