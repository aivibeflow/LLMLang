//! Compare archived structure material construction under its original dependencies.

use super::{
    bootstrap_calls, bootstrap_path,
    bootstrap_projector_equivalence::historical_body,
    changes,
    framing_projection::{emitted, Bootstrap, OWNER},
    native,
    native_projection::{shipped, PACKAGES},
    obligations,
    stdio_entry_projection::STDLIB,
    validation, Package, Result, Server,
};
use llmlang_spg::{
    canonical_ast::{
        framing_digest_match_archive::PROVIDER as RAW_DIGEST,
        framing_structure_shape_archive::{self, PROVIDER, VECTORS},
        BOOTSTRAP_LENGTH_CONTRACT as EMPTY,
    },
    semantic_identity::body_hash,
};
use quote::ToTokens;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
use syn::{parse_quote, Block, File, ItemFn, Signature, Visibility};

pub(super) const SHAPE: &str = "3043a4251fe920bc498ddd6bcf26ada5b64ddfbcca30211b767f190477c79d72";
const SIGNATURE: &str = "61dda655a5b6b3d70369ede115c10d5d67117b84d5c063fba18e1f3cdbe291c2";
const PROVIDER_SIGNATURE: &str = "37e4287259ada146dcc35ebddcf85f83fc83213cc0ec07a97464fcc408c9b165";
const DIGEST_SIGNATURE: &str = "1419039864eeb8cd06b1b1e2370819863117aee84e5ec8f1b69ada72788e22ec";
const TRAP: &str = "39c2bac38cc6a404e0448efeb1113004c3089fd70c1ea3a3e3e82f9fae774324";
const PROTOTYPES: [&str; 3] = [
    "<T>(value: CloneSequence<T>) -> Vector<T>",
    "<T>(output: MutVector<T>, source: CloneSequence<T>) -> Unit",
    "<T>(output: MutVector<T>, value: T) -> Unit",
];

fn lower(package: &Package) -> Result<(Bootstrap, Package)> {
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
            "bootstrap_spg_framing.archive_structure_shape".into(),
            SHAPE.into(),
        )]),
        &bindings,
        &server.native_owners(&program, &linked)?,
        native::LINUX_X86_64,
        None,
        None,
        None,
    )?;
    let expected: BTreeSet<_> = [SHAPE, PROVIDER, RAW_DIGEST, TRAP]
        .into_iter()
        .chain(VECTORS.map(|(_, implementation, _)| implementation))
        .collect();
    if output.executable
        || !output.imports.is_empty()
        || output
            .calls
            .keys()
            .map(String::as_str)
            .collect::<BTreeSet<_>>()
            != expected
        || ![RAW_DIGEST, TRAP, VECTORS[1].1, VECTORS[2].1]
            .iter()
            .all(|id| output.calls[*id].is_empty())
    {
        return Err(validation(format!(
            "changed archived structure shape closure: {:?}",
            output.calls.keys()
        )));
    }
    let stdlib = server.state.snapshots[STDLIB].package();
    Ok((
        Bootstrap {
            output,
            linked,
            root: SHAPE.into(),
            bindings,
        },
        stdlib,
    ))
}

fn compare_obligations(
    owner: &Package,
    calls: &Package,
    output: &native::Output,
    caller: &str,
) -> Result<()> {
    let stored = owner.tables["verification_obligations"]
        .iter()
        .filter(|(_, row)| row["kind"] == "call_compatibility" && row["caller_impl_hash"] == caller)
        .map(|(id, row)| (id.clone(), row.clone()))
        .collect();
    if obligations::rows(
        calls,
        &BTreeMap::from([(caller.into(), output.calls[caller].clone())]),
    )? != stored
    {
        return Err(validation(format!(
            "changed archived structure shape obligations for {caller}"
        )));
    }
    Ok(())
}

fn check_archive(package: &Package, stdlib: &Package, bootstrap: &Bootstrap) -> Result<()> {
    for (implementation, signature) in [
        (SHAPE, SIGNATURE),
        (PROVIDER, PROVIDER_SIGNATURE),
        (RAW_DIGEST, DIGEST_SIGNATURE),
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
                "changed archived structure shape identity {implementation}"
            )));
        }
    }
    let expected = bootstrap_calls::verification_vectors(package)?;
    for (caller, callee) in [(SHAPE, PROVIDER), (PROVIDER, RAW_DIGEST)] {
        let actual = &bootstrap.output.calls[caller];
        let authored = native::resolved_calls(
            OWNER,
            &bootstrap.linked,
            &package.tables["functions"][caller],
            &bootstrap.bindings,
        )?;
        if actual != &authored
            || authored.len() != VECTORS.len() + 1
            || !authored.contains(&obligations::ResolvedCall {
                callee_impl_hash: callee.into(),
                required_contract_hash: EMPTY.into(),
                binding: None,
            })
        {
            return Err(validation(format!(
                "changed archived structure shape dependency for {caller}"
            )));
        }
        compare_obligations(package, &bootstrap.linked, &bootstrap.output, caller)?;
        for ((name, implementation, contract), prototype) in VECTORS.into_iter().zip(PROTOTYPES) {
            let required =
                bootstrap_path::requirement(bootstrap, caller, implementation, name, prototype)?;
            if required != expected[name] || required.required_contract_hash != contract {
                return Err(validation(format!(
                    "changed archived {name} binding for {caller}"
                )));
            }
        }
    }
    let to_vec = VECTORS[0].1;
    let edges = &bootstrap.output.calls[to_vec];
    if edges.len() != 1
        || !edges.first().is_some_and(|edge| {
            edge.callee_impl_hash == TRAP
                && edge.required_contract_hash == EMPTY
                && edge
                    .binding
                    .as_ref()
                    .is_some_and(|binding| binding.interface.name == "builtin.trap")
        })
    {
        return Err(validation(
            "changed archived structure allocation dependency",
        ));
    }
    let mut linked = bootstrap.linked.clone();
    linked.manifest = stdlib.manifest.clone();
    compare_obligations(stdlib, &linked, &bootstrap.output, to_vec)
}

fn items(file: &File) -> Result<&ItemFn> {
    let shape = native::source_symbol(SHAPE);
    let identity = native::source_symbol(PROVIDER);
    let digest = native::source_symbol(RAW_DIGEST);
    let item = emitted(file, shape.clone())?;
    let expected: [(Signature, &ItemFn, bool); 3] = [
        (
            parse_quote!(fn #shape(members: &[u8], expected_type: &[u8]) -> Vec<u8>),
            item,
            true,
        ),
        (
            parse_quote!(fn #identity(domain: &[u8], material: &[u8]) -> Vec<u8>),
            emitted(file, identity.clone())?,
            false,
        ),
        (
            parse_quote!(fn #digest(input: &[u8], output: &mut [u8]) -> bool),
            emitted(file, digest.clone())?,
            false,
        ),
    ];
    for (prototype, actual, root) in expected {
        let visibility = if root {
            matches!(actual.vis, Visibility::Public(_))
        } else {
            matches!(actual.vis, Visibility::Inherited)
        };
        if !visibility
            || !actual.attrs.is_empty()
            || actual.sig.to_token_stream().to_string() != prototype.to_token_stream().to_string()
        {
            return Err(validation("changed archived structure shape prototype"));
        }
    }
    Ok(item)
}

fn from_native(item: &ItemFn) -> Result<Value> {
    framing_structure_shape_archive::project(&historical_body(item, &[(PROVIDER, 2)])?)
        .map_err(validation)
}

/// Compare only the material builder. Treat the selected provider as an immutable dependency.
pub(super) fn compare(package: &Package) -> Result<(String, String)> {
    let (bootstrap, stdlib) = lower(package)?;
    check_archive(package, &stdlib, &bootstrap)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    let old = from_native(items(&file)?)?;
    let source = package.tables["functions"][SHAPE]["canonical_body"]
        .as_str()
        .ok_or_else(|| validation("missing archived structure shape source"))?;
    let parsed: Block = syn::parse_str(source).map_err(validation)?;
    let canonical = framing_structure_shape_archive::project(&parsed).map_err(validation)?;
    for (before, after) in [
        ("llmlang-structure-shape/v1", "llmlang-structure-shape/v2"),
        ("llmlang-structure-type/v2", "llmlang-structure-type/v1"),
        (
            "extend_from_slice(material, members)",
            "extend_from_slice(material, expected_type)",
        ),
        (
            "extend_from_slice(material, &shape[..])",
            "extend_from_slice(material, &shape[1..])",
        ),
        (
            "&type_hash[..] != expected_type",
            "&type_hash[..] == expected_type",
        ),
        ("    shape\n}", "    type_hash\n}"),
    ] {
        let altered = source.replacen(before, after, 1);
        let parsed: Block = syn::parse_str(&altered).map_err(validation)?;
        if altered == source || framing_structure_shape_archive::project(&parsed).is_ok() {
            return Err(validation(format!(
                "archived structure shape edit was not rejected: {before}"
            )));
        }
    }
    super::libc_archive_comparison::require_archive_refusal(
        SIGNATURE,
        &canonical,
        "archived structure shape builder is available only for comparison",
    )?;
    if old != canonical {
        return Err(validation(
            "archived structure shape correspondence differs",
        ));
    }
    Ok((
        body_hash(&old).map_err(validation)?,
        body_hash(&canonical).map_err(validation)?,
    ))
}

/// Check both material byte sequences independently and replay fixed functional receipts.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn archived_structure_shape_preserves_material_and_expected_type() -> Result<()> {
    use quote::quote;
    use std::{fs, process::Command};

    let package = Server::load_snapshot(&Path::new(PACKAGES).join(crate::framing_projection::ARCHIVE))?
        .0
        .package();
    compare(&package)?;
    let (bootstrap, _) = lower(&package)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    let builder = items(&file)?;
    let mut altered = builder.clone();
    let original = altered.block.to_token_stream().to_string();
    let edit = original.replacen("& (members) [..]", "& (expected_type) [..]", 1);
    assert_ne!(original, edit);
    altered.block = Box::new(syn::parse_str(&edit).map_err(validation)?);
    assert!(from_native(&altered).is_err());
    let mut body = from_native(builder)?;
    body["body"]["provider"]["impl_hash"] = serde_json::json!(SHAPE);
    assert!(body_hash(&body).is_err());

    let name = &builder.sig.ident;
    let provider = native::source_symbol(PROVIDER);
    let [clone, append, push] = VECTORS.map(|(_, id, _)| native::source_symbol(id));
    let scripted = quote! {
        use std::{cell::RefCell, collections::VecDeque};
        type Call = (&'static [u8], Vec<u8>, &'static [u8]);
        thread_local! { static CALLS: RefCell<VecDeque<Call>> = RefCell::new(VecDeque::new()); }

        fn #clone(input: &[u8]) -> Vec<u8> { input.to_vec() }
        fn #append(output: &mut Vec<u8>, input: &[u8]) { output.extend_from_slice(input); }
        fn #push(output: &mut Vec<u8>, input: u8) { output.push(input); }

        fn #provider(domain: &[u8], material: &[u8]) -> Vec<u8> {
            let (expected_domain, expected_material, result) = CALLS.with_borrow_mut(|calls| {
                calls.pop_front().expect("unexpected extra provider call")
            });
            assert_eq!(domain, expected_domain);
            assert_eq!(material, expected_material);
            result.to_vec()
        }

        #builder

        fn main() {
            const SHAPE_BYTES: &[u8] = &[b'a'; 64];
            const TYPE_BYTES: &[u8] = &[b'b'; 64];
            for (members, first) in [
                (br#"["U64"]"#.as_slice(), br#"["struct",["U64"]]"#.as_slice()),
                (br#"["U64","Bool"]"#.as_slice(), br#"["struct",["U64","Bool"]]"#.as_slice()),
            ] {
                let encoded = std::str::from_utf8(members).unwrap();
                let second = format!("[\"{}\",{encoded}]", "a".repeat(64)).into_bytes();
                for (required, result) in [(TYPE_BYTES, SHAPE_BYTES), (SHAPE_BYTES, b"".as_slice())] {
                    CALLS.set(VecDeque::from([
                        (b"llmlang-structure-shape/v1".as_slice(), first.to_vec(), SHAPE_BYTES),
                        (b"llmlang-structure-type/v2".as_slice(), second.clone(), TYPE_BYTES),
                    ]));
                    assert_eq!(#name(members, required).as_slice(), result);
                    assert!(CALLS.with_borrow(VecDeque::is_empty));
                }
            }
        }
    };
    let ordinary_driver = quote! {
        fn main() {
            let single = br#"["U64"]"#;
            let pair = br#"["U64","Bool"]"#;
            let single_shape = b"a10b030dcb90c05b7c9e386a2eb1613ae898903e5b46d5a346e00bd0578dd129";
            let single_type = b"0036fee528f1075df3039f97ecf6e91a75a6e54d5c006411815d8f1af8c3fca6";
            let pair_shape = b"f64bcb8959c13b6cf21553e4a5a6259436896da324eb677b9cd19fb1d168cbd2";
            let pair_type = b"1e5783be989b618d1b88b5477b583a380d3ae96f7980dfc1c340f1307cb40d8f";
            assert_eq!(#name(single, single_type).as_slice(), single_shape);
            assert_eq!(#name(pair, pair_type).as_slice(), pair_shape);
            assert!(#name(pair, single_type).is_empty());
        }
    };
    let ordinary = format!("{}\n{ordinary_driver}", bootstrap.output.source);
    let directory = super::tests::private_state_directory();
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for (case, code) in [("material", scripted.to_string()), ("ordinary", ordinary)] {
        let source = directory.path().join(format!("{case}.rs"));
        fs::write(&source, code)?;
        for level in ["0", "3"] {
            let executable = directory.path().join(format!("{case}-o{level}"));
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

/// Additional U018 evidence independent of the historical inventory file.
/// Keep the selected raw digest opaque, including its failure result.
#[test]
fn archived_identity_named_replay_matches_native() -> Result<()> {
    use llmlang_spg::canonical_ast::framing_identity_archive::project;
    let package = Server::load_snapshot(&Path::new(PACKAGES).join(crate::framing_projection::ARCHIVE))?.0.package();
    let (bootstrap, stdlib) = lower(&package)?;
    check_archive(&package, &stdlib, &bootstrap)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    items(&file)?;
    let provider = emitted(&file, native::source_symbol(PROVIDER))?;
    let native = historical_body(provider, &[(RAW_DIGEST, 2)])?;
    let historical = project(&native).map_err(|error| validation(format!(
        "{error}: {}", native.to_token_stream()
    )))?;
    let source = package.tables["functions"][PROVIDER]["canonical_body"].as_str().unwrap();
    let named = super::named_catalog::round_trip(PROVIDER, source);
    let parse = |text: &str| syn::parse_str::<Block>(text).map_err(validation);
    let original = project(&parse(source)?).map_err(validation)?;
    let restored = project(&parse(&named)?).map_err(validation)?;
    assert_eq!(original, historical);
    assert_eq!(restored, original);
    let digest = body_hash(&historical).map_err(validation)?;
    assert_eq!(body_hash(&restored).map_err(validation)?, digest);
    // Reproduce with tests/framing_identity_reference.py.
    assert_eq!(digest, "16fba1fe7a9431349118c54c5786eb3bf66cd260363d0f64db1165a118d5ca74");
    super::libc_archive_comparison::require_archive_refusal(
        PROVIDER_SIGNATURE, &restored,
        "archived identity builder is available only for comparison",
    )?;
    for (before, after) in [
        ("2.5.8.1.1", "2.5.8.1.2"),
        ("input, material", "input, domain"),
        (RAW_DIGEST, SHAPE),
        (EMPTY, PROVIDER_SIGNATURE),
        ("&mut digest[..]", "&mut digest[1..]"),
        ("!call", "call"),
        ("0123456789abcdef", "0123456789ABCDEF"),
        ("i < 32", "i < 31"),
        (">> 4", ">> 3"),
        ("& 15", "& 14"),
        ("i += 1", "i += 2"),
    ] {
        let changed = named.replacen(before, after, 1);
        assert_ne!(changed, named, "{before}");
        assert!(project(&parse(&changed)?).is_err(), "{before}");
    }
    let mut changed = restored;
    changed["body"]["call"]["reference"]["impl_hash"] = serde_json::json!(SHAPE);
    assert!(body_hash(&changed).is_err());
    Ok(())
}
