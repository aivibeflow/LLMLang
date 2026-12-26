//! U018. Check the exact direct obligations and independently reconstruct
//! the caller from the emitted Rust, before inspecting the candidate hash.
use super::{
    bootstrap_calls,
    bootstrap_decimal::{self, DECIMAL},
    bootstrap_delimiters::{self, DELTA, GUARD},
    bootstrap_path::{
        byte_vectors, check_private, direct, literal, slice, vector, CONTENT, CONTENT_CALLER, CONTRACT, EXTEND,
        TO_VEC,
    },
    bootstrap_tokens::{self, BINARY, EXPECTED, OPERATOR, TOKEN},
    callable_source, changes,
    framing_projection::{self, Bootstrap, OWNER},
    native, validation, Package, Result,
};
use llmlang_spg::canonical_ast::{
    ArgumentRole::Shared, BodyType, DirectCall, DirectCallSignature, Expression as E, OwnerBorrow, ScalarBody,
    ScalarType::Bool, Statement as S,
};
use quote::ToTokens;
use std::collections::{BTreeMap, BTreeSet};

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
mod renderer_remainder;

pub(super) const SIGNATURE: &str = "af32827c4a2dd1904dd9ac1543d6644323cd976dca46fa8792168c944b739bed";
pub(super) const DIGEST: &str = "78367bcb07de8607bcadef57bb8f639ed3b250b47852aac2d0dffc3ccf9d8ee0";
const CHECK: &str = "6a0fa31ef87dc43af8c98282f5bf61cbc9839223319c4bca5f3251a914a989b7";
const PREFIX: &[u8] = b"llmlang-function-signature/v2\0\
    2.5.8.1.1\0sha256:455f7cd2d2d7a113645df451b5b3bed3ddfe1d98099b71eabae516d4060c11e6\0";

// Follow only direct edges with the exact portable requirement. Checking
// the entry point also excludes helpers that have rows but no emitted code.
fn reachable(bootstrap: &Bootstrap, id: &str) -> bool {
    let mut todo = vec![bootstrap.root.as_str()];
    let mut seen = BTreeSet::new();
    while let Some(caller) = todo.pop() {
        if !seen.insert(caller) {
            continue;
        }
        if caller == id {
            return true;
        }
        if let Some(edges) = bootstrap.output.calls.get(caller) {
            todo.extend(
                edges
                    .iter()
                    .filter(|edge| edge.binding.is_none() && edge.required_contract_hash == CONTRACT)
                    .map(|edge| edge.callee_impl_hash.as_str()),
            );
        }
    }
    false
}

fn check_edges(package: &Package, bootstrap: &Bootstrap, id: &str) -> Result<()> {
    let (owner, signature, incoming, outgoing, targets): (_, _, _, _, &[&str]) = match id {
        SIGNATURE => (OWNER, "(key: ByteSlice, signature: ByteSlice) -> Bool", 1, 3, &[CHECK]),
        DIGEST => (
            OWNER,
            "(domain: ByteSlice, content: ByteSlice, expected: ByteSlice) -> Bool",
            2,
            2,
            &[CONTENT, CHECK],
        ),
        TOKEN => (bootstrap_tokens::OWNER, "(input: ByteSlice, start: Usize, token: ByteSlice) -> Usize", 10, 0, &[]),
        EXPECTED => (
            bootstrap_tokens::OWNER,
            "(input: ByteSlice, start: Usize, expected: ByteSlice) -> Usize",
            3,
            1,
            &[TOKEN],
        ),
        OPERATOR => (bootstrap_tokens::OWNER, "(input: ByteSlice, start: Usize) -> U8", 2, 1, &[TOKEN]),
        BINARY => (bootstrap_tokens::OWNER, "(input: ByteSlice) -> U8", 1, 2, &[TOKEN, OPERATOR]),
        DELTA => (
            bootstrap_tokens::OWNER,
            "(input: ByteSlice, implementation: ByteSlice, contract: ByteSlice, result: \"&mut [U8]\") -> Bool",
            1,
            3,
            &[TOKEN, EXPECTED, OPERATOR],
        ),
        DECIMAL => (
            bootstrap_tokens::OWNER, "(input: ByteSlice, start: Usize, result: \"&mut [U8]\") -> Usize",
            2, 1, &[TOKEN],
        ),
        GUARD => (bootstrap_tokens::OWNER, "(input: ByteSlice, result: \"&mut [U8]\") -> Bool", 1, 1, &[TOKEN]),
        _ => return Err(validation("unknown bootstrap direct caller")),
    };
    check_private(package, bootstrap, owner, id, signature, incoming, outgoing)?;
    if !reachable(bootstrap, id) || (owner == OWNER && !direct(bootstrap, CONTENT_CALLER, id)) {
        return Err(validation("missing bootstrap entry path"));
    }
    changes::check_exact_function_contract(package, CONTRACT)?;
    for &callee in targets {
        let expected = match callee {
            CHECK => "(key: ByteSlice, material: ByteSlice) -> Bool",
            CONTENT => "(key: ByteSlice, content: ByteSlice) -> ByteVec",
            TOKEN => "(input: ByteSlice, start: Usize, token: ByteSlice) -> Usize",
            EXPECTED => "(input: ByteSlice, start: Usize, expected: ByteSlice) -> Usize",
            OPERATOR => "(input: ByteSlice, start: Usize) -> U8",
            _ => return Err(validation("unknown byte callee")),
        };
        let row = package.tables["functions"].get(callee).ok_or_else(|| validation("missing byte callee"))?;
        native::check_direct_target(row)?;
        let signature = package.function_signature(row).map_err(validation)?;
        if !direct(bootstrap, id, callee)
            || row["impl_hash"] != callee
            || row["provided_contract_hash"] != CONTRACT
            || llmlang_spg::function_signature_text(&signature.typed).map_err(validation)? != expected
            || changes::function_identity(&signature.typed, &row["canonical_body"], CONTRACT, ("", ""))? != callee
        {
            return Err(validation("changed direct byte requirement or implementation"));
        }
    }
    Ok(())
}

fn check_framing_emission(id: &str, item: &syn::ItemFn) -> Result<()> {
    let [caller, clone, extend, content, check] = [id, TO_VEC, EXTEND, CONTENT, CHECK].map(native::source_symbol);
    let expected: syn::ItemFn = match id {
        SIGNATURE => syn::parse_quote! {
            fn #caller(key: &[u8], signature: &[u8]) -> bool {
                let mut material: Vec<u8> = #clone(&(&b"llmlang-function-signature/v2\0\
        2.5.8.1.1\0sha256:455f7cd2d2d7a113645df451b5b3bed3ddfe1d98099b71eabae516d4060c11e6\0"[..])[..]);
                #extend(&mut (material), &(signature)[..]);
                #check(key, &material[..])
            }
        },
        DIGEST => syn::parse_quote! {
            fn #caller(domain: &[u8], content: &[u8], expected: &[u8]) -> bool {
                let material = #content(domain, content);
                #check(expected, &material[..])
            }
        },
        _ => return Err(validation("unknown direct framing caller")),
    };
    if item.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(format!("changed direct framing emission: {}", item.to_token_stream())));
    }
    Ok(())
}

fn framing_body(id: &str, bootstrap: &Bootstrap, item: &syn::ItemFn) -> Result<ScalarBody> {
    check_framing_emission(id, item)?;
    let owned = vector(OwnerBorrow::Owned);
    let var = |id| E::Binding { id };
    let call = |callee: &str, a, b, result| E::DirectCall {
        reference: DirectCall { impl_hash: callee.into(), required_contract_hash: CONTRACT.into() },
        signature: DirectCallSignature::Borrowed {
            parameters: vec![slice(), slice()],
            argument_roles: vec![Shared, Shared],
            result,
        },
        arguments: vec![var(a), var(b)],
    };
    let (key, material, mut statements) = if id == SIGNATURE {
        let ops = byte_vectors(bootstrap, id)?;
        (
            0,
            2,
            vec![
                S::Let { id: 2, ty: owned, initializer: ops.clone_bytes(literal(PREFIX)) },
                ops.append(2, var(1)),
            ],
        )
    } else {
        (2, 3, vec![S::Let { id: 3, ty: owned.clone(), initializer: call(CONTENT, 0, 1, owned) }])
    };
    statements.push(S::Return { value: call(CHECK, key, material, BodyType::Scalar(Bool)) });
    Ok(ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters: vec![slice(); material as usize],
        result: BodyType::Scalar(Bool),
        statements,
    })
}

pub(super) fn compare(
    package: &Package,
    bootstrap: &Bootstrap,
    file: &syn::File,
    ids: &[&str],
) -> Result<BTreeMap<String, (String, String)>> {
    let imports = bootstrap_calls::byte_vectors(package)?;
    let mut pairs = BTreeMap::new();
    for &id in ids {
        check_edges(package, bootstrap, id)?;
        let item = framing_projection::emitted(file, native::source_symbol(id))?;
        let historical = match id {
            SIGNATURE | DIGEST => Some(framing_body(id, bootstrap, item)?),
            DELTA | GUARD => Some(bootstrap_delimiters::historical(id, item)?),
            DECIMAL => { bootstrap_decimal::check_emission(item)?; None }
            TOKEN => { bootstrap_tokens::check_token_emission(item)?; None }
            EXPECTED | OPERATOR | BINARY => Some(bootstrap_tokens::historical(id, item)?),
            _ => unreachable!(),
        };
        let row = &package.tables["functions"][id];
        let candidate = callable_source::project_with_imports(
            package,
            package.function_signature(row).map_err(validation)?,
            row["canonical_body"].as_str().ok_or_else(|| validation("missing direct caller source"))?,
            &imports,
        )?;
        let new = candidate.body_hash().map_err(validation)?;
        let fixed = match id {
            SIGNATURE => "4623aab417870d894a0707d148c69294ec66a1139d1af5ff4c53031422b11e0a",
            DIGEST => "53ab3d27bcd8fd412b8b9857aa671f1fb93eed1f511ad1fe5c20f0497362c86b",
            TOKEN => bootstrap_tokens::TOKEN_BODY,
            EXPECTED => "f1edac8ed5bd1bf12abea6d23a41c6ebf6d4682a9f638f65f410b11735063cfb",
            OPERATOR => "aa3aa53a9d4c7bd7d56bc90d8f9607c43d3148308adc4a6fb9ec2b0143335c65",
            BINARY => "2635bdd106da5b73f0c18f7d7dab11e250cebba864e8266460211fec15de59c5",
            DELTA => "1ec27f59f18c0186b85f55ceec5b292e00b95b2b3ed1f39f46f77ce493c2570f",
            DECIMAL => bootstrap_decimal::BODY_HASH,
            GUARD => "73838ffaa0ee83adb4d4775e273ee5d5b9c840cf88e2de35ed755b62c1035a94",
            _ => unreachable!(),
        };
        let old = match historical {
            Some(body) => body.body_hash().map_err(validation)?,
            None => fixed.to_owned(),
        };
        assert_eq!(old, fixed, "{id}: independently encoded body");
        assert_eq!(old, new, "{id}: direct caller");
        pairs.insert(id.into(), (old, new));
    }
    Ok(pairs)
}

pub(super) fn compiler(package: &Package) -> Result<BTreeMap<String, (String, String)>> {
    use super::bootstrap_projector_equivalence::{DETACHED_REWRITE, DETACHED_REWRITE_PROBE};
    let bootstrap = framing_projection::lower_entry_with_probe(
        bootstrap_tokens::OWNER, package, Some((DETACHED_REWRITE_PROBE, DETACHED_REWRITE)),
    )?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    let mut pairs = compare(package, &bootstrap, &file, &[TOKEN, EXPECTED, OPERATOR, BINARY, DELTA, GUARD, DECIMAL])?;
    pairs.insert(
        super::bootstrap_call_projector_comparison::IMPLEMENTATION.into(),
        super::bootstrap_call_projector_comparison::compare(package, &bootstrap, &file)?,
    );
    pairs.insert(
        super::bootstrap_launcher_comparison::IMPLEMENTATION.into(),
        super::bootstrap_launcher_comparison::compare(package, &bootstrap, &file)?,
    );
    pairs.insert(
        super::bootstrap_run_frame_comparison::IMPLEMENTATION.into(),
        super::bootstrap_run_frame_comparison::compare(package, &bootstrap, &file)?,
    );
    pairs.insert(
        super::bootstrap_validator_comparison::IMPLEMENTATION.into(),
        super::bootstrap_validator_comparison::compare(package, &bootstrap, &file)?,
    );
    let index = super::bootstrap_index::compare_index(package, &bootstrap, &file)?;
    pairs.insert(super::bootstrap_index::INDEX.into(), index);
    let layout = super::bootstrap_layout_comparison::compare(package, &bootstrap, &file)?;
    pairs.insert(super::bootstrap_layout_comparison::LAYOUT.into(), layout);
    for id in [super::bootstrap_prefix::PREFIX_REWRITE, super::bootstrap_prefix::PINNED_RENDERER] {
        let comparison = super::bootstrap_prefix::compare_prefix(package, &bootstrap, &file, id)?;
        pairs.insert(id.into(), comparison);
    }
    let field = super::bootstrap_lengths::compare_field(package, &bootstrap, &file)?;
    pairs.insert(super::bootstrap_lengths::LENGTH_FIELD.into(), field);
    pairs.extend(super::bootstrap_rewrite_equivalence::compare(package, &bootstrap, &file)?);
    pairs.extend(super::bootstrap_projector_equivalence::compare(package, &bootstrap, &file)?);
    pairs.insert(RENDERER.into(), compare_renderer(package, &bootstrap, &file)?);
    Ok(pairs)
}


const RENDERER: &str = llmlang_spg::canonical_ast::BOOTSTRAP_SCALAR_FRAME_RENDERER;

/// Bind the archived renderer's stored source to the exact emitted body and call graph.
fn check_archived_renderer(package: &Package, bootstrap: &Bootstrap, file: &syn::File) -> Result<()> {
    use super::{bootstrap_prefix::PINNED_RENDERER, bootstrap_projector_equivalence::historical_body};
    const RUN_FRAME: &str = "55968948544817feadaeddee8153768c8cfa004bdd3e35ba8aefce0b8b4d9c45";
    let owner = bootstrap_tokens::OWNER;
    let symbol = native::source_symbol(RENDERER);
    let expected: syn::Signature =
        syn::parse_quote!(fn #symbol(input: &[u8], helper: bool, callee_arity: u8) -> Vec<u8>);
    let stored: syn::Block = syn::parse_str(
        package.tables["functions"][RENDERER]["canonical_body"]
            .as_str()
            .ok_or_else(|| validation("missing archived scalar renderer source"))?,
    ).map_err(validation)?;
    check_private(
        package, bootstrap, owner, RENDERER,
        "(input: ByteSlice, helper: Bool, callee_arity: U8) -> ByteVec", 2, 2,
    )?;
    if !direct(bootstrap, RUN_FRAME, RENDERER)
        || !direct(bootstrap, PINNED_RENDERER, RENDERER)
        || !reachable(bootstrap, RENDERER)
        || !bootstrap.bindings.interfaces.get(RENDERER).is_some_and(|interfaces| {
            native::slice_len_is_intrinsic(&package.manifest.language_version, interfaces)
        })
    {
        return Err(validation("changed archived scalar renderer call graph"));
    }
    byte_vectors(bootstrap, RENDERER)?;
    let item = framing_projection::emitted(file, symbol)?;
    if !item.attrs.is_empty()
        || !matches!(item.vis, syn::Visibility::Inherited)
        || item.sig.to_token_stream().to_string() != expected.to_token_stream().to_string()
    {
        return Err(validation("changed archived scalar renderer signature"));
    }
    let restored = historical_body(item, &[])?;
    if restored.to_token_stream().to_string() != stored.to_token_stream().to_string() {
        return Err(validation("archived scalar renderer emission differs from stored source"));
    }
    Ok(())
}

/// Match the independently assembled renderer against the typed source projection.
fn compare_renderer(package: &Package, bootstrap: &Bootstrap, file: &syn::File) -> Result<(String, String)> {
    check_archived_renderer(package, bootstrap, file)?;
    let row = &package.tables["functions"][RENDERER];
    let imports = bootstrap_calls::byte_vectors(package)?;
    let reference = super::bootstrap_renderer_reference::body(
        imports["stdlib.to_vec"].clone(), imports["stdlib.extend_from_slice"].clone(),
    )?;
    let projected = callable_source::project_with_imports(
        package, package.function_signature(row).map_err(validation)?,
        row["canonical_body"].as_str().ok_or_else(|| validation("missing archived scalar renderer source"))?,
        &imports,
    )?;
    let old = reference.body_hash().map_err(validation)?;
    let new = projected.body_hash().map_err(validation)?;
    assert_eq!(old, new, "independent complete renderer BodyHash");
    Ok((old, new))
}

/// Check archived native correspondence for the complete scalar renderer.
#[test]
fn archived_scalar_renderer_preserves_body_and_exact_calls() -> Result<()> {
    use super::{
        bootstrap_prefix::PINNED_RENDERER,
        bootstrap_projector_equivalence::{DETACHED_REWRITE, DETACHED_REWRITE_PROBE},
        native_projection::PACKAGES,
        Server,
    };
    use quote::quote;
    use std::path::Path;
    use syn::{File, Item};

    let owner = bootstrap_tokens::OWNER;
    let package = Server::load_snapshot(&Path::new(PACKAGES).join(crate::bootstrap_tokens::ARCHIVE))?
        .0
        .package();
    let mut bootstrap = framing_projection::lower_entry_with_probe(
        owner,
        &package,
        Some((DETACHED_REWRITE_PROBE, DETACHED_REWRITE)),
    )?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    let symbol = native::source_symbol(RENDERER);
    let check = |bootstrap: &Bootstrap, file: &File| check_archived_renderer(&package, bootstrap, file);
    check(&bootstrap, &file)?;
    compare_renderer(&package, &bootstrap, &file)?;
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        let row = &package.tables["functions"][RENDERER];
        let typed = callable_source::project_with_imports(
            &package, package.function_signature(row).map_err(validation)?,
            row["canonical_body"].as_str().expect("archived renderer"),
            &bootstrap_calls::byte_vectors(&package)?,
        )?;
        renderer_remainder::check(&typed, framing_projection::emitted(&file, symbol.clone())?)?;
    }

    let work = tempfile::tempdir().map_err(validation)?;
    let emitted = work.path().join("archived_renderer.rs");
    std::fs::write(&emitted, &bootstrap.output.source).map_err(validation)?;
    let reference = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/bootstrap_renderer_reference.py");
    let replay = std::process::Command::new("python3")
        .arg("-B").arg(reference).arg("--native-source").arg(emitted)
        .output().map_err(validation)?;
    assert!(replay.status.success(), "{}\n{}",
        String::from_utf8_lossy(&replay.stdout), String::from_utf8_lossy(&replay.stderr));
    print!("{}", String::from_utf8_lossy(&replay.stdout));

    for (before, after) in [
        (quote!(offset += 5), quote!(offset += 4)),
        (quote!(&(header)[..]), quote!(&(header)[..1])),
    ] {
        let mut changed = file.clone();
        let item = changed
            .items
            .iter_mut()
            .find_map(|item| match item {
                Item::Fn(function) if function.sig.ident == symbol => Some(function),
                _ => None,
            })
            .expect("emitted scalar renderer");
        let body = item.block.to_token_stream().to_string();
        let altered = body.replacen(&before.to_string(), &after.to_string(), 1);
        assert_ne!(altered, body, "{before}");
        item.block = Box::new(syn::parse_str(&altered).map_err(validation)?);
        assert!(check(&bootstrap, &changed).is_err(), "{before}");
    }

    let callers = bootstrap
        .output
        .calls
        .remove(PINNED_RENDERER)
        .expect("archived pinned caller");
    assert!(check(&bootstrap, &file).is_err());
    bootstrap.output.calls.insert(PINNED_RENDERER.into(), callers);
    bootstrap
        .output
        .calls
        .get_mut(RENDERER)
        .expect("renderer call edges")
        .retain(|edge| edge.callee_impl_hash != EXTEND);
    assert!(check(&bootstrap, &file).is_err());
    Ok(())
}

#[test]
fn exact_byte_calls_preserve_the_target_roles_and_argument_order() -> Result<()> {
    use super::{native_projection::PACKAGES, Server};
    use serde_json::json;
    let package = Server::load_snapshot(&std::path::Path::new(PACKAGES).join(crate::framing_projection::ARCHIVE))?.0.package();
    let imports = bootstrap_calls::byte_vectors(&package)?;
    let project = |input: &Package, id: &str, source: &str| {
        let signature = input.function_signature(&input.tables["functions"][id]).map_err(validation)?;
        callable_source::project_with_imports(input, signature, source, &imports)?.body_hash().map_err(validation)
    };
    let source = package.tables["functions"][SIGNATURE]["canonical_body"].as_str().unwrap();
    let hash = project(&package, SIGNATURE, source)?;
    // A different implementation with the same type and contract is
    // still a different exact call. A nonexistent implementation fails.
    let other = "1d23ce4385dd38b417f0e9eafba160795775a5b08b5d83d806a765d562a63ba7";
    assert_eq!(hash, project(&package, SIGNATURE, &source.replace("material", "bytes"))?);
    assert_eq!(hash, project(&package, SIGNATURE, &source.replace("key, &material", "&key[..], &material"))?);
    for changed in [
        source.replace(CHECK, other),
        source.replace("key, &material[..]", "&material[..], key"),
        source.replace("key, &material", "signature, &material"),
    ] {
        assert_ne!(hash, project(&package, SIGNATURE, &changed)?);
    }
    for changed in [
        source.replace(CHECK, &"ab".repeat(32)),
        source.replace(CONTRACT, &"ab".repeat(32)),
        source.replace(&format!("\"{CHECK}\""), &format!("\"{CHECK}\"u8")),
        source.replace("&material[..]", "material"),
        source.replace("&material[..]", "&mut material[..]"),
        source.replace("&material[..]", "&material[1..]"),
        source.replace("&material[..]", "&material[..=1]"),
        source.replace("&material[..]", "b'x'"),
        source.replace("key, &material", "&material"),
    ] {
        assert_ne!(changed, source);
        assert!(project(&package, SIGNATURE, &changed).is_err(), "{changed}");
    }
    let digest = package.tables["functions"][DIGEST]["canonical_body"].as_str().unwrap();
    assert_ne!(
        project(&package, DIGEST, digest)?,
        project(&package, DIGEST, &digest.replace("domain, content", "content, domain"))?
    );
    for (field, replacement) in [
        ("impl_hash", json!(other)),
        ("function_signature_hash", package.tables["functions"][CONTENT]["function_signature_hash"].clone()),
        ("canonical_body", json!("{ false }")),
        ("provided_contract_hash", json!("ac".repeat(32))),
        ("arch", json!("x86_64")),
    ] {
        let mut changed = package.clone();
        changed.tables.get_mut("functions").unwrap().get_mut(CHECK).unwrap()[field] = replacement;
        assert!(project(&changed, SIGNATURE, source).is_err(), "{field}");
    }
    let mut missing = package.clone();
    missing.tables.get_mut("contracts").unwrap().remove(CONTRACT);
    assert!(project(&missing, SIGNATURE, source).is_err());
    let mut boot = framing_projection::lower_entry(OWNER, &package)?;
    let file = syn::parse_file(&boot.output.source).map_err(validation)?;
    for (id, old, new) in [
        (SIGNATURE, quote::quote!(key, &material[..]), quote::quote!(&material[..], key)),
        (SIGNATURE, quote::quote!(&material[..]), quote::quote!(material)),
        (DIGEST, quote::quote!(domain, content), quote::quote!(content, domain)),
    ] {
        let item = framing_projection::emitted(&file, native::source_symbol(id))?;
        let text = item.to_token_stream().to_string();
        let altered = text.replace(&old.to_string(), &new.to_string());
        assert_ne!(text, altered);
        assert!(check_framing_emission(id, &syn::parse_str(&altered).map_err(validation)?).is_err());
    }
    let mut missing = package.clone();
    missing
        .tables
        .get_mut("verification_obligations")
        .unwrap()
        .retain(|_, edge| edge["caller_impl_hash"] != SIGNATURE || edge["callee_impl_hash"] != CHECK);
    assert!(check_edges(&missing, &boot, SIGNATURE).is_err());
    boot.output.calls.get_mut(SIGNATURE).unwrap().retain(|e| e.callee_impl_hash != CHECK);
    assert!(check_edges(&package, &boot, SIGNATURE).is_err());
    Ok(())
}
