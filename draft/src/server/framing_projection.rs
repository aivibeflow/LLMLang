//! U018 evidence for private ByteSlice validators and vector helpers.
//! Lower the published entry point with its real dependencies. No
//! synthetic export or binding exposes any helper.
mod program;
mod checked;

use super::{
    changes, native,
    native_projection::{hashes, shipped, PACKAGES},
    obligations, validation, Package, Result, Server,
};
use llmlang_spg::{canonical_ast::ScalarBody, named_function_text::framing_scan_body};
use quote::{quote, ToTokens};
use std::{collections::BTreeMap, path::Path};

/// V15 comparison input, outside the active package catalog.
pub(super) const ARCHIVE: &str = "../build/server/tests/fixtures/bootstrap_spg_framing";
pub(super) const OWNER: &str = "bootstrap_spg_framing";
pub(super) const HEX: &str = "a4a69c6cb551d3c3675afeae00a15f7e6c730d00656da5b21c37ad2bcbbcbf2c";
pub(super) use llmlang_spg::canonical_ast::BOOTSTRAP_IDENTIFIER as IDENT;
const CONTRACT: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";

fn check_edges(package: &Package, calls: &obligations::CallsByCaller) -> Result<()> {
    for id in [HEX, IDENT] {
        let mut incoming = obligations::CallsByCaller::new();
        for (caller, edges) in calls {
            for edge in edges.iter().filter(|edge| edge.callee_impl_hash == id) {
                if edge.binding.is_some() || edge.required_contract_hash != CONTRACT {
                    return Err(validation("unexpected private validator call"));
                }
                incoming.entry(caller.clone()).or_default().insert(edge.clone());
            }
        }
        let stored = package.tables["verification_obligations"]
            .iter()
            .filter(|(_, row)| {
                row["kind"] == "call_compatibility" && (row["callee_impl_hash"] == id || row["caller_impl_hash"] == id)
            })
            .map(|(key, row)| (key.clone(), row.clone()))
            .collect();
        if !calls.get(id).is_some_and(|edges| edges.is_empty())
            || incoming.len() != 3
            || obligations::rows(package, &incoming)? != stored
        {
            return Err(validation(format!("changed private validator edges for {id}")));
        }
    }
    Ok(())
}

fn check_validators(package: &Package, bindings: &native::CallBindings) -> Result<()> {
    for (id, expected) in [(HEX, "(value: ByteSlice) -> Bool"), (IDENT, "(name: ByteSlice, mixed_case: Bool) -> Bool")]
    {
        let row = package.tables["functions"].get(id).ok_or_else(|| validation("missing framing validator"))?;
        let signature = package.function_signature(row).map_err(validation)?;
        let visible = bindings.interfaces.get(id).ok_or_else(|| validation("missing framing catalog"))?;
        if llmlang_spg::function_signature_text(&signature.typed).map_err(validation)? != expected
            || llmlang_spg::target_scope(row).map_err(validation)? != ("", "")
            || row["provided_contract_hash"] != CONTRACT
            || changes::function_identity(&signature.typed, &row["canonical_body"], CONTRACT, ("", ""))? != id
            || package.tables["bindings"].values().any(|row| row["impl_hash"] == id)
            || !native::slice_len_is_intrinsic(&package.manifest.language_version, visible)
        {
            return Err(validation(format!("changed private validator {id}")));
        }
    }
    Ok(())
}

pub(super) struct Bootstrap {
    pub output: native::Output,
    pub linked: Package,
    pub root: String,
    pub bindings: native::CallBindings,
}

pub(super) fn lower_entry(owner: &str, package: &Package) -> Result<Bootstrap> {
    lower_entry_with_probe(owner, package, None)
}

/// Lower the released entry, with an optional private root for comparison only.
pub(super) fn lower_entry_with_probe(
    owner: &str,
    package: &Package,
    probe: Option<(&str, &str)>,
) -> Result<Bootstrap> {
    let program = shipped(owner, package)?;
    let dir = super::tests::private_state_directory();
    let mut server = Server::open(dir.path())?;
    for name in ["builtin", "syscalls", "darwin_io", "stdlib"] {
        let (dependency, id) = Server::load_snapshot(&Path::new(PACKAGES).join(name))?;
        server.state.snapshots.insert(id, dependency);
    }
    let linked = server.combined_package(&program)?;
    let bindings = server.native_catalogs(&program)?;
    if owner == OWNER {
        check_validators(package, &bindings)?;
    }
    let main = format!("{owner}.main");
    let catalog = Server::native_catalog(&program)?;
    let (_, root) = catalog
        .get(&main)
        .ok_or_else(|| validation("missing bootstrap entry"))?
        .select(native::LINUX_X86_64, &package.tables["functions"])?;
    let mut roots = BTreeMap::from([(main, root.to_owned())]);
    if let Some((name, pin)) = probe {
        if catalog.contains_key(name) || !package.tables["functions"].contains_key(pin) {
            return Err(validation("invalid private bootstrap comparison root"));
        }
        roots.insert(name.to_owned(), pin.to_owned());
    }
    let output = native::lower(
        owner,
        &linked,
        &roots,
        &bindings,
        &server.native_owners(&program, &linked)?,
        native::LINUX_X86_64,
        None,
        None,
        None,
    )?;
    if !output.executable || !output.calls.contains_key(root) {
        return Err(validation("missing bootstrap entry point"));
    }
    Ok(Bootstrap { output, linked, root: root.to_owned(), bindings })
}

fn lower(package: &Package) -> Result<native::Output> {
    let output = lower_entry(OWNER, package)?.output;
    check_edges(package, &output.calls)?;
    Ok(output)
}

pub(super) fn emitted(file: &syn::File, symbol: syn::Ident) -> Result<&syn::ItemFn> {
    let mut items = file.items.iter().filter_map(|item| match item {
        syn::Item::Fn(item) if item.sig.ident == symbol => Some(item),
        _ => None,
    });
    match (items.next(), items.next()) {
        (Some(item), None) => Ok(item),
        _ => Err(validation(format!("missing or duplicated source function {symbol}"))),
    }
}

fn historical(id: &str, item: &syn::ItemFn) -> Result<ScalarBody> {
    let symbol = native::source_symbol(id);
    let expected: syn::ItemFn = match id {
        HEX => syn::parse_quote! {
            fn #symbol(value: &[u8]) -> bool {
                if <[_]>::len(&(value)[..]) != 64 { return false; }
                let mut i: Usize = 0;
                while i < 64 {
                    let byte = value[i];
                    if !(byte >= b'0' && byte <= b'9') && !(byte >= b'a' && byte <= b'f') { return false; }
                    i += 1;
                }
                true
            }
        },
        IDENT => syn::parse_quote! {
            fn #symbol(name: &[u8], mixed_case: bool) -> bool {
                let length = <[_]>::len(&(name)[..]);
                if length == 0 || length > 64 { return false; }
                let mut i: Usize = 0;
                while i < length {
                    let byte = name[i];
                    if !(byte >= b'A' && byte <= b'Z') && !(mixed_case && byte >= b'a' && byte <= b'z')
                        && byte != b'_' && !(i > 0 && byte >= b'0' && byte <= b'9') {
                        return false;
                    }
                    i += 1;
                }
                true
            }
        },
        _ => return Err(validation("unknown private framing validator")),
    };
    if item.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(format!("changed historical framing validator: {}", item.to_token_stream())));
    }
    Ok(framing_scan_body(id == IDENT))
}

pub(super) fn compare(package: &Package) -> Result<BTreeMap<String, (String, String)>> {
    let bootstrap = lower_entry(OWNER, package)?;
    check_edges(package, &bootstrap.output.calls)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    super::framing_schema_comparison::check(package, &bootstrap, &file)?;
    if !file.items.iter().any(|item| {
        matches!(item, syn::Item::Type(alias)
        if alias.to_token_stream().to_string() == quote!(type Usize = usize;).to_string())
    }) {
        return Err(validation("missing emitted Usize alias"));
    }
    let mut pairs = [HEX, IDENT]
        .into_iter()
        .map(|id| {
            let old = historical(id, emitted(&file, native::source_symbol(id))?)?;
            Ok((id.to_owned(), hashes(package, id, &old)?))
        })
        .collect::<Result<BTreeMap<_, _>>>()?;
    let imports = super::bootstrap_calls::byte_vectors(package)?;
    for id in [super::bootstrap_path::PATH, super::bootstrap_path::CONTENT, super::bootstrap_profile::PROFILE] {
        let item = emitted(&file, native::source_symbol(id))?;
        let old = super::bootstrap_path::historical(package, &bootstrap, id, item)?;
        let row = &package.tables["functions"][id];
        let candidate = super::callable_source::project_with_imports(
            package,
            package.function_signature(row).map_err(validation)?,
            row["canonical_body"].as_str().ok_or_else(|| validation("missing vector helper source"))?,
            &imports,
        )?;
        pairs
            .insert(id.into(), (old.body_hash().map_err(validation)?, candidate.body_hash().map_err(validation)?));
    }
    use super::bootstrap_direct::{self, DIGEST, SIGNATURE};
    pairs.extend(bootstrap_direct::compare(package, &bootstrap, &file, &[SIGNATURE, DIGEST])?);
    let payload = super::framing_payload_comparison::compare(package, &bootstrap, &file)?;
    pairs.insert(super::framing_payload_comparison::PAYLOAD.into(), payload);
    let lz4 = super::framing_lz4_comparison::compare(package, &bootstrap, &file)?;
    pairs.insert(super::framing_lz4_comparison::DECODE.into(), lz4);
    let enumeration = super::framing_enum_comparison::compare(package, &bootstrap, &file)?;
    pairs.insert(super::framing_enum_comparison::ENUM.into(), enumeration);
    let map_entry = super::framing_map_comparison::compare(package, &bootstrap, &file)?;
    pairs.insert(super::framing_map_comparison::ENTRY.into(), map_entry);
    for (implementation, comparison) in super::framing_collection_comparison::compare(package)? {
        if pairs.insert(implementation, comparison).is_some() {
            return Err(validation("duplicate archived framing collection comparison"));
        }
    }
    let shape = super::framing_structure_shape_archive_comparison::compare(package)?;
    if pairs.insert(super::framing_structure_shape_archive_comparison::SHAPE.into(), shape).is_some() {
        return Err(validation("duplicate archived structure shape comparison"));
    }
    let hex_key = super::framing_hex_key_archive_comparison::compare(package)?;
    if pairs.insert(super::framing_hex_key_archive_comparison::DECODER.into(), hex_key).is_some() {
        return Err(validation("duplicate archived hexadecimal key comparison"));
    }
    let digest_match = super::framing_digest_match_archive_comparison::compare(package)?;
    if pairs.insert(super::framing_digest_match_archive_comparison::WRAPPER.into(), digest_match).is_some() {
        return Err(validation("duplicate archived digest verification comparison"));
    }
    let spans = super::framing_spans_comparison::compare(package)?;
    if pairs.insert(super::framing_spans_comparison::PARSER.into(), spans).is_some() {
        return Err(validation("duplicate archived record span comparison"));
    }
    let record = super::framing_record_comparison::compare(package)?;
    if pairs.insert(super::framing_record_comparison::RECORD.into(), record).is_some() {
        return Err(validation("duplicate archived framing record comparison"));
    }
    let stdout = super::framing_stdout_comparison::compare(package)?;
    if pairs.insert(super::framing_stdout_comparison::OUTPUT.into(), stdout).is_some() {
        return Err(validation("duplicate archived framing stdout comparison"));
    }
    let reader = super::framing_read_file_comparison::compare(package)?;
    if pairs.insert(super::framing_read_file_comparison::READ_FILE.into(), reader).is_some() {
        return Err(validation("duplicate archived framing file reader comparison"));
    }
    let literal = super::framing_literal_comparison::compare(package, &bootstrap, &file)?;
    pairs.insert(super::framing_literal_comparison::LITERAL.into(), literal);
    let rendered_type = super::framing_type_comparison::compare(package, &bootstrap, &file)?;
    pairs.insert(super::framing_type_comparison::RENDER.into(), rendered_type);
    let manifest = super::framing_manifest_comparison::compare(package, &bootstrap, &file)?;
    pairs.insert(super::framing_manifest_comparison::MANIFEST.into(), manifest);
    let header = super::bootstrap_lengths::compare_header(package, &bootstrap, &file)?;
    pairs.insert(super::bootstrap_lengths::HEADER.into(), header);
    let span = super::bootstrap_lengths::compare_span(package, &bootstrap, &file)?;
    pairs.insert(super::bootstrap_lengths::SPAN.into(), span);
    let varint = super::bootstrap_lengths::compare_varint(package, &bootstrap, &file)?;
    pairs.insert(super::bootstrap_lengths::VARINT.into(), varint);
    let wire_field = super::bootstrap_lengths::compare_wire_field(package, &bootstrap, &file)?;
    pairs.insert(super::bootstrap_lengths::WIRE_FIELD.into(), wire_field);
    let wire_span = super::bootstrap_lengths::compare_wire_span(package, &bootstrap, &file)?;
    pairs.insert(super::bootstrap_lengths::WIRE_SPAN.into(), wire_span);
    let quoted = super::bootstrap_lengths::compare_quoted_length(package, &bootstrap, &file)?;
    pairs.insert(super::bootstrap_lengths::QUOTED_LENGTH.into(), quoted);
    let labels = super::framing_labels_comparison::compare(package, &bootstrap, &file)?;
    pairs.insert(super::framing_labels_comparison::LABELS.into(), labels);
    let status = super::framing_status_comparison::compare(package, &bootstrap, &file)?;
    pairs.insert(super::framing_status_comparison::STATUS.into(), status);
    let index = super::framing_status_comparison::compare_index(package, &bootstrap, &file)?;
    pairs.insert(super::framing_status_comparison::INDEX.into(), index);
    let field_bytes = super::bootstrap_path::compare_field_bytes(package, &bootstrap, &file)?;
    pairs.insert(super::bootstrap_path::FIELD_BYTES.into(), field_bytes);
    let json = super::framing_json_comparison::compare(package, &bootstrap, &file)?;
    pairs.insert(super::framing_json_comparison::EMITTER.into(), json);
    let decimal = super::framing_decimal_comparison::compare(package, &bootstrap, &file)?;
    pairs.insert(super::framing_decimal_comparison::EMITTER.into(), decimal);
    let utf8 = super::bootstrap_utf8_comparison::compare(package, &bootstrap, &file)?;
    pairs.insert(super::bootstrap_utf8_comparison::SCANNER.into(), utf8);
    let verification_record = super::bootstrap_path::compare_verification_record(package, &bootstrap, &file)?;
    pairs.insert(super::bootstrap_path::VERIFICATION_RECORD.into(), verification_record);
    let order = super::bootstrap_order::compare_order(package, &bootstrap, &file)?;
    pairs.insert(super::bootstrap_order::ORDER.into(), order);
    let search = super::bootstrap_order::compare_search(package, &bootstrap, &file)?;
    pairs.insert(super::bootstrap_order::SEARCH.into(), search);
    for (id, pair) in audit(package, &bootstrap, &file)? {
        assert!(pairs.insert(id, pair).is_none());
    }
    Ok(pairs)
}

#[test]
fn shipped_private_validators_agree() -> Result<()> {
    let package = Server::load_snapshot(&Path::new(PACKAGES).join(crate::framing_projection::ARCHIVE))?.0.package();
    let pairs = compare(&package)?;
    assert_eq!(pairs.len(), 50);
    assert_eq!(
        pairs[super::framing_structure_shape_archive_comparison::SHAPE].0,
        "8c674988bb53b2c25159a03e10f7aae4395e22719bf4dbd83415c72f04cc7510"
    );
    assert_eq!(
        pairs[super::framing_hex_key_archive_comparison::DECODER].0,
        "04dae832400417491a3f302a3212ceedffaa81f80071a7ba61ed525716f99f89"
    );
    assert_eq!(
        pairs[super::framing_digest_match_archive_comparison::WRAPPER].0,
        "162c5792ee4a84b465552198eb88bdfeacadbd250bec73f274ab779737af42d7"
    );
    assert_eq!(
        pairs[super::framing_spans_comparison::PARSER].0,
        "f3323c7f3bf434ae22c65e14fc89608f2e440968bdb88d7f2b7b14a7495e8da2"
    );
    assert_eq!(
        pairs[super::framing_record_comparison::RECORD].0,
        "d7d6efe085eeb9c0023ce54b41d25e677b421396b21195c2a30e81ed0a480831"
    );
    assert_eq!(
        pairs[super::framing_status_comparison::STATUS].0,
        "6b45ed751c31525a1047b77499b225e27fec491f1e86559cb41c8631ae9e8498"
    );
    assert_eq!(
        pairs[super::framing_labels_comparison::LABELS].0,
        "bd288e6a93a053a151ae36a22066de6dc2d35edaad12c880c73995c3555904d0"
    );
    assert_eq!(
        pairs[super::bootstrap_profile::PROFILE].0,
        "8db1894597ab92c895d80ac4c2d43d615e4a1d151e5f07a905a77d7c57d2568b"
    );
    assert_eq!(
        pairs[super::bootstrap_path::CONTENT].0,
        "8f948f5a36f751ca308de597fe10a099518cd11189ae01645269e1c76eb5a02e"
    );
    for (id, (old, new)) in pairs {
        assert_eq!(old, new, "{id}");
        println!("framing helper {id} historical {old} candidate {new}");
    }
    Ok(())
}

#[test]
fn changed_bounds_alphabet_case_or_call_edges_are_rejected() -> Result<()> {
    let package = Server::load_snapshot(&Path::new(PACKAGES).join(crate::framing_projection::ARCHIVE))?.0.package();
    let mut output = lower(&package)?;
    let file = syn::parse_file(&output.source).map_err(validation)?;
    for (id, from, to) in [
        (HEX, quote!(!= 64), quote!(< 64)),
        (HEX, quote!(i < 64), quote!(i <= 64)),
        (HEX, quote!(b'f'), quote!(b'g')),
        (HEX, quote!(i += 1), quote!(i += 2)),
        (IDENT, quote!(length > 64), quote!(length >= 64)),
        (IDENT, quote!(mixed_case &&), quote!(mixed_case ||)),
        (IDENT, quote!(b'_'), quote!(b'-')),
        (IDENT, quote!(i > 0), quote!(i >= 0)),
        (IDENT, quote!(name[i]), quote!(name[0])),
    ] {
        let source = emitted(&file, native::source_symbol(id))?.to_token_stream().to_string();
        let changed = source.replace(&from.to_string(), &to.to_string());
        assert_ne!(source, changed, "{from}");
        let item = syn::parse_str(&changed).map_err(validation)?;
        assert!(historical(id, &item).is_err(), "{from}");
    }
    let (caller, edge) = output
        .calls
        .iter()
        .find_map(|(caller, edges)| {
            edges.iter().find(|edge| edge.callee_impl_hash == HEX).map(|edge| (caller.clone(), edge.clone()))
        })
        .unwrap();
    output.calls.get_mut(&caller).unwrap().remove(&edge);
    assert!(check_edges(&package, &output.calls).is_err());
    output.calls.get_mut(&caller).unwrap().insert(edge.clone());
    output.calls.get_mut(IDENT).unwrap().insert(edge);
    assert!(check_edges(&package, &output.calls).is_err());
    Ok(())
}

/// Replay the eight historical gaps with the original package bindings.
#[test]
fn named_framing_gap_references_match_stored_obligations() -> Result<()> {
    let package = Server::load_snapshot(&Path::new(PACKAGES).join(crate::framing_projection::ARCHIVE))?.0.package();
    let bootstrap = lower_entry(OWNER, &package)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    let pairs = audit(&package, &bootstrap, &file)?;
    assert_eq!(pairs.len(), 3);
    for (id, hash) in [
        ("22859e6a9267a081c41faca9d6fa8d8fe66e7e8a5a9770a4d2cbf691f768f47d", "674ba26523d54f3c7ce37299bbdc00363b0e7199c899f14931266160271813b7"),
        ("ac8883388387438586d43ffdf1d6ab50231e77fefd8ca85e1fad7252c553d65c", "7bf99ccb9e161a771dc74ba061f731f3bdda889d3fb198c7cd3a70912dc9f02f"),
        ("b137446b62f21a9bb3cc3685db4ca68ac279238d0839abf611e5cf5e8ec929e9", "5e7b58221b8c51756ada095f0315a4b91274cffa63ee50cd66c441903c9a42d5"),
    ] {
        assert_eq!(pairs[id], (hash.into(), hash.into()));
    }
    Ok(())
}

fn audit(package: &Package, bootstrap: &Bootstrap, file: &syn::File) -> Result<BTreeMap<String, (String, String)>> {
    let mut pairs = BTreeMap::new();
    for (id, count) in [
        ("22859e6a9267a081c41faca9d6fa8d8fe66e7e8a5a9770a4d2cbf691f768f47d", 7),
        ("4ed2e20c22700e7f68553dc7c4360d8fc218a4fb8ff84046a30732d891db97bc", 32),
        ("ac8883388387438586d43ffdf1d6ab50231e77fefd8ca85e1fad7252c553d65c", 4),
        ("b137446b62f21a9bb3cc3685db4ca68ac279238d0839abf611e5cf5e8ec929e9", 0),
        ("b287925062b745c4d4f740d8f0e40c9a8d2299cfa66fd24a1ceb0371e59851d8", 8),
        ("b8c5dde532656b215296d3a723dc23e79da411f3a7c0120250274e8c43185498", 6),
        ("dcba8f545356617dc53d8d631976fdd9ccb253e58e0bc81ba1e3c11504fd0e34", 9),
        ("fec6b6e4fc4d076f9e72daa5041ebb57e326df4a528ab3c55953ac160fcf7aef", 7),
    ] {
        let row = &package.tables["functions"][id];
        let signature = package.function_signature(row).map_err(validation)?;
        let scope = llmlang_spg::target_scope(row).map_err(validation)?;
        assert_eq!(row["provided_contract_hash"], CONTRACT);
        assert_eq!(changes::function_identity(&signature.typed, &row["canonical_body"], CONTRACT, scope)?, id);
        let source = row["canonical_body"].as_str().unwrap();
        let mut candidate = row.clone();
        candidate["canonical_body"] = super::named_catalog::round_trip(id, source).into();
        let resolve = |row| native::resolved_calls(OWNER, &bootstrap.linked, row, &bootstrap.bindings);
        let expected = resolve(row)?;
        assert_eq!(resolve(&candidate)?, expected, "{id}");
        assert_eq!(expected.len(), count, "{id}");
        let stored = package.tables["verification_obligations"].iter()
            .filter(|(_, edge)| edge["kind"] == "call_compatibility" && edge["caller_impl_hash"] == id)
            .map(|(key, edge)| (key.clone(), edge.clone()))
            .collect();
        assert_eq!(bootstrap.output.calls[id], expected);
        let printed = candidate["canonical_body"].as_str().unwrap();
        let native = if id == llmlang_spg::canonical_ast::framing_structure_shape_archive::PROVIDER {
            let raw = llmlang_spg::canonical_ast::framing_digest_match_archive::PROVIDER;
            crate::bootstrap_projector_equivalence::historical_body(
                emitted(file, native::source_symbol(id))?, &[(raw, 2)])?
        } else {
            program::compare(bootstrap, file, id, &signature.typed, source, printed)?
        };
        if let Some(pair) = checked::compare(package, bootstrap, id, &native, source, printed)? {
            pairs.insert(id.into(), pair);
        }
        let calls = BTreeMap::from([(id.to_owned(), expected)]);
        assert_eq!(obligations::rows(&bootstrap.linked, &calls)?, stored, "{id}");
    }
    Ok(pairs)
}
