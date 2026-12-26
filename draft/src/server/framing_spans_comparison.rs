//! Compare the archived record span parser and its pure UTF-8 leaf.

use super::{
    bootstrap_projector_equivalence::historical_body,
    changes,
    framing_projection::{emitted, Bootstrap, OWNER},
    native,
    native_projection::shipped,
    obligations, validation, Package, Result, Server,
};
use llmlang_spg::{
    canonical_ast::{
        framing_spans::{self, UTF8},
        BOOTSTRAP_LENGTH_CONTRACT as EMPTY,
    },
    semantic_identity::body_hash,
};
use quote::ToTokens;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use syn::{parse_quote, Block, File, ItemFn, Signature, Visibility};

pub(super) const PARSER: &str = "c0c639f3efcd51dac2606990ede210ead29a16dc080615443f2090f53537acd4";
const SIGNATURE: &str = "1838b0079b251c36af4bb01372ff6ad43a1f635fba34b368f2863f3ea2070448";
const SCAN_SIGNATURE: &str = "fa30fbc4b45e27e48957c5c7dd59542dd441f7230dda417011131eb828e7b01b";
const OBLIGATION: &str = "3aae6d5a5fe914babb6a8019ef354a6e0e55443c040406a91e040201a1851c59";

fn lower(package: &Package) -> Result<Bootstrap> {
    let program = shipped(OWNER, package)?;
    let directory = super::tests::private_state_directory();
    let mut server = Server::open(directory.path())?;
    super::stdio_entry_projection::load_dependencies(&mut server)?;
    let linked = server.combined_package(&program)?;
    let bindings = server.native_catalogs(&program)?;
    let output = native::lower(
        OWNER,
        &linked,
        &BTreeMap::from([("bootstrap_spg_framing.archive_spans".into(), PARSER.into())]),
        &bindings,
        &server.native_owners(&program, &linked)?,
        native::LINUX_X86_64,
        None,
        None,
        None,
    )?;
    if output.executable
        || !output.imports.is_empty()
        || output
            .calls
            .keys()
            .map(String::as_str)
            .collect::<BTreeSet<_>>()
            != BTreeSet::from([PARSER, UTF8])
        || !output.calls[UTF8].is_empty()
    {
        return Err(validation(format!(
            "changed archived span dependency closure: {:?}",
            output.calls.keys()
        )));
    }
    Ok(Bootstrap {
        output,
        linked,
        root: PARSER.into(),
        bindings,
    })
}

fn check_archive(package: &Package, bootstrap: &Bootstrap) -> Result<()> {
    for (implementation, signature) in [(PARSER, SIGNATURE), (UTF8, SCAN_SIGNATURE)] {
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
            || !native::slice_len_is_intrinsic(
                &package.manifest.language_version,
                &bootstrap.bindings.interfaces[implementation],
            )
        {
            return Err(validation(format!(
                "changed archived span identity {implementation}"
            )));
        }
    }

    let archived = &package.tables["functions"][PARSER];
    let resolved = native::resolved_calls(OWNER, &bootstrap.linked, archived, &bootstrap.bindings)?;
    let expected = obligations::ResolvedCall {
        callee_impl_hash: UTF8.into(),
        required_contract_hash: EMPTY.into(),
        binding: None,
    };
    let stored = package.tables["verification_obligations"]
        .iter()
        .filter(|(_, row)| row["kind"] == "call_compatibility" && row["caller_impl_hash"] == PARSER)
        .map(|(id, row)| (id.clone(), row.clone()))
        .collect();
    if resolved != BTreeSet::from([expected])
        || bootstrap.output.calls[PARSER] != resolved
        || !package.tables["verification_obligations"].contains_key(OBLIGATION)
        || obligations::rows(
            &bootstrap.linked,
            &BTreeMap::from([(PARSER.into(), resolved)]),
        )? != stored
    {
        return Err(validation("changed archived span UTF-8 call obligation"));
    }
    Ok(())
}

fn parser_item(file: &File) -> Result<&ItemFn> {
    let symbol = native::source_symbol(PARSER);
    let item = emitted(file, symbol.clone())?;
    let expected: Signature =
        parse_quote!(fn #symbol(record: &[u8], mode: u8, fields: &mut [u8]) -> bool);
    if !matches!(item.vis, Visibility::Public(_))
        || !item.attrs.is_empty()
        || item.sig.to_token_stream().to_string() != expected.to_token_stream().to_string()
    {
        return Err(validation(format!(
            "changed archived span parser prototype: {}",
            item.to_token_stream()
        )));
    }
    Ok(item)
}

fn scan_item<'a>(package: &Package, file: &'a File) -> Result<&'a ItemFn> {
    let symbol = native::source_symbol(UTF8);
    let item = emitted(file, symbol.clone())?;
    let expected: Signature = parse_quote!(fn #symbol(input: &[u8]) -> bool);
    let original: Block = syn::parse_str(
        package.tables["functions"][UTF8]["canonical_body"]
            .as_str()
            .ok_or_else(|| validation("missing archived span scanner source"))?,
    )
    .map_err(validation)?;
    if !matches!(item.vis, Visibility::Inherited)
        || !item.attrs.is_empty()
        || item.sig.to_token_stream().to_string() != expected.to_token_stream().to_string()
        || historical_body(item, &[])?.to_token_stream().to_string()
            != original.to_token_stream().to_string()
    {
        return Err(validation("changed archived span UTF-8 leaf"));
    }
    Ok(item)
}

fn from_native(item: &ItemFn) -> Result<Value> {
    use syn::visit_mut::VisitMut;

    #[derive(Default)]
    struct OriginalTypes {
        byte: usize,
        timestamp: usize,
    }
    impl VisitMut for OriginalTypes {
        fn visit_type_mut(&mut self, kind: &mut syn::Type) {
            if let syn::Type::Path(path) = kind {
                if path.qself.is_none() && path.path.is_ident("u8") {
                    self.byte += 1;
                    *kind = parse_quote!(U8);
                    return;
                }
                if path.qself.is_none() && path.path.is_ident("u128") {
                    self.timestamp += 1;
                    *kind = parse_quote!(U128);
                    return;
                }
            }
            syn::visit_mut::visit_type_mut(self, kind);
        }
    }

    let mut recovered = historical_body(item, &[(UTF8, 1)])?;
    let mut aliases = OriginalTypes::default();
    aliases.visit_block_mut(&mut recovered);
    if (aliases.byte, aliases.timestamp) != (2, 2) {
        return Err(validation(
            "changed archived span parser native numeric types",
        ));
    }
    framing_spans::project(&recovered).map_err(validation)
}

/// Compare the exact ordinary historical and archived source projections.
pub(super) fn compare(package: &Package) -> Result<(String, String)> {
    let bootstrap = lower(package)?;
    check_archive(package, &bootstrap)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    scan_item(package, &file)?;
    let old = from_native(parser_item(&file)?)?;
    let source = package.tables["functions"][PARSER]["canonical_body"]
        .as_str()
        .ok_or_else(|| validation("missing archived span parser source"))?;
    let parsed: Block = syn::parse_str(source).map_err(validation)?;
    let candidate = framing_spans::project(&parsed).map_err(validation)?;
    for (before, after) in [
        ("shift > 14", "shift > 21"),
        (
            "slice::len(fields) < count * 8",
            "slice::len(fields) <= count * 8",
        ),
        ("length > limit - cursor", "length >= limit - cursor"),
        ("start += 2", "start += 1"),
        ("field == 5 && length == 0", "field == 5 && length == 1"),
        ("fields[base + part]", "fields[base + 4 + part]"),
        ("cursor == limit\n}", "cursor <= limit\n}"),
    ] {
        let altered = source.replacen(before, after, 1);
        let parsed: Block = syn::parse_str(&altered).map_err(validation)?;
        if altered == source || framing_spans::project(&parsed).is_ok() {
            return Err(validation(format!(
                "archived span source edit was not rejected: {before}"
            )));
        }
    }
    super::libc_archive_comparison::require_archive_refusal(
        SIGNATURE,
        &candidate,
        "archived record span parser is available only for comparison",
    )?;
    if old != candidate {
        return Err(validation(
            "archived record span projection correspondence differs",
        ));
    }
    Ok((
        body_hash(&old).map_err(validation)?,
        body_hash(&candidate).map_err(validation)?,
    ))
}

/// Compare the emitted two-body closure with an independent field encoder and span oracle.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn archived_record_spans_preserve_schema_offsets_and_partial_output() -> Result<()> {
    use super::native_projection::PACKAGES;
    use quote::quote;
    use std::{fs, path::Path, process::Command};

    let package = Server::load_snapshot(&Path::new(PACKAGES).join(crate::framing_projection::ARCHIVE))?
        .0
        .package();
    compare(&package)?;
    let bootstrap = lower(&package)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    let parser = parser_item(&file)?;
    let scanner = scan_item(&package, &file)?;
    let mut changed = parser.clone();
    let original = changed.block.to_token_stream().to_string();
    let edit = original.replacen("field * 8", "field * 7", 1);
    assert_ne!(original, edit);
    changed.block = Box::new(syn::parse_str(&edit).map_err(validation)?);
    assert!(from_native(&changed).is_err());
    let mut body = from_native(parser)?;
    body["body"]["payload_validation"]["text"]["call"]["impl_hash"] = serde_json::json!(PARSER);
    assert!(body_hash(&body).is_err());

    let name = &parser.sig.ident;
    let driver = quote! {
        type Usize = usize;
        #scanner
        #parser

        const ID: &[u8] = &[b'a'; 64];
        const MARKER: u8 = 0xcc;
        type Span = (usize, usize);

        fn encode(fields: &[(u8, &[u8])]) -> (Vec<u8>, Vec<Span>) {
            let mut wire = Vec::new();
            let mut spans = Vec::new();
            for &(key, payload) in fields {
                wire.push(key);
                let mut length = payload.len();
                while length >= 128 {
                    wire.push((length % 128) as u8 + 128);
                    length /= 128;
                }
                wire.push(length as u8);
                spans.push((wire.len(), payload.len()));
                wire.extend(payload);
            }
            (wire, spans)
        }

        fn expected(width: usize, mode: u8, clear_tail: bool, spans: &[Span]) -> Vec<u8> {
            let mut bytes = vec![MARKER; width];
            if clear_tail {
                match mode {
                    8 => bytes[24..40].fill(0),
                    18 => bytes[40..48].fill(0),
                    _ => {}
                }
            }
            for (position, &(start, length)) in bytes.chunks_exact_mut(8).zip(spans) {
                position[..4].copy_from_slice(&(start as u32).to_le_bytes());
                position[4..].copy_from_slice(&(length as u32).to_le_bytes());
            }
            bytes
        }

        fn accepts(mode: u8, capacity: usize, fields: &[(u8, &[u8])], nested_trim: usize) {
            let (wire, mut spans) = encode(fields);
            if nested_trim != 0 {
                let (offset, length) = spans.last_mut().unwrap();
                *offset += nested_trim;
                *length -= nested_trim;
            }
            for width in [capacity, capacity + 9] {
                let mut output = vec![MARKER; width];
                assert!(#name(&wire, mode, &mut output), "mode {mode}");
                assert_eq!(output, expected(width, mode, true, &spans), "mode {mode}");
            }
        }

        fn rejects(mode: u8, input: &[u8], width: usize, clear_tail: bool, spans: &[Span]) {
            let mut output = vec![MARKER; width];
            assert!(!#name(input, mode, &mut output), "mode {mode}");
            assert_eq!(output, expected(width, mode, clear_tail, spans), "mode {mode}");
        }

        fn main() {
            accepts(1, 48, &[(18, ID), (34, b"source"), (42, ID), (50, ID), (58, b""), (66, b"")], 0);
            accepts(2, 16, &[(10, ID), (18, "κόσμος".as_bytes())], 0);
            accepts(3, 24, &[(18, ID), (26, b"1"), (34, ID)], 0);
            accepts(4, 24, &[(18, ID), (26, b"export"), (34, ID)], 0);
            accepts(5, 40, &[(18, ID), (26, ID), (34, ID), (50, b""), (58, b"")], 0);
            accepts(6, 16, &[(18, ID), (26, b"function")], 0);
            accepts(7, 32, &[(18, ID), (26, ID), (34, b"requires"), (50, b"\x12\x03x>0")], 2);
            let portable: &[(u8, &[u8])] = &[(18, ID), (26, b"stdlib.Name_2"), (34, ID)];
            accepts(8, 40, portable, 0);
            let mut specialized = portable.to_vec();
            specialized.extend([(42, b"x86_64".as_slice()), (50, b"linux".as_slice())]);
            accepts(8, 40, &specialized, 0);
            accepts(10, 24, &[(18, ID), (26, b"name"), (42, b"\xff\x00")], 0);
            let compatibility: &[(u8, &[u8])] =
                &[(18, ID), (26, b"call_compatibility"), (34, ID), (42, ID), (66, ID), (74, ID)];
            let body: &[(u8, &[u8])] = &[(18, ID), (26, b"body_conformance"), (34, ID), (74, ID)];
            accepts(14, 48, compatibility, 0);
            accepts(14, 32, body, 0);
            accepts(17, 48, compatibility, 0);
            accepts(17, 32, body, 0);
            accepts(17, 40, &[(18, ID), (26, b"public_refinement"), (34, ID), (58, ID), (74, ID)], 0);
            let run: &[(u8, &[u8])] = &[(18, ID), (26, ID), (34, b"VERIFIED"),
                (42, ID), (58, b"340282366920938463463374607431768211455")];
            accepts(15, 40, run, 0);
            accepts(16, 32, &[(18, ID), (26, ID), (34, b"syscall_boundary"), (50, b"\xff\x00")], 0);
            accepts(18, 48, run, 0);
            let mut certificate = run.to_vec();
            certificate.push((66, b"\xff\x00"));
            accepts(18, 48, &certificate, 0);
            for status in [b"PROVED_UNDER_ASSUMPTION".as_slice(), b"ASSUMED"] {
                let mut allowed = run.to_vec();
                allowed[2].1 = status;
                allowed[4].1 = b"0";
                accepts(15, 40, &allowed, 0);
            }

            let (valid, spans) = encode(&[(10, ID), (18, b"text")]);
            rejects(2, &valid, 15, false, &[]);
            rejects(0, &valid, 24, false, &[]);
            rejects(8, &[], 40, true, &[]);
            rejects(18, &[], 48, true, &[]);
            let mut swapped = valid.clone();
            swapped[0] = 18;
            rejects(2, &swapped, 16, false, &[]);
            let mut malformed = valid[..66].to_vec();
            malformed.extend([18, 0x80, 0]);
            rejects(2, &malformed, 16, false, &spans[..1]);
            malformed.truncate(66);
            malformed.extend([18, 0x80, 0x80, 0x80, 1]);
            rejects(2, &malformed, 16, false, &spans[..1]);
            rejects(2, &valid[..valid.len() - 1], 16, false, &spans[..1]);
            let mut trailing = valid.clone();
            trailing.push(0);
            rejects(2, &trailing, 16, false, &spans);
            let (utf8, prefix) = encode(&[(10, ID), (18, b"\xff")]);
            rejects(2, &utf8, 16, false, &prefix[..1]);
            let (uppercase, _) = encode(&[(10, &[b'A'; 64]), (18, b"text")]);
            rejects(2, &uppercase, 16, false, &[]);
            let (invalid_nested, prefix) = encode(&[(18, ID), (26, ID), (34, b"requires"), (50, b"\x12\x02x>0")]);
            rejects(7, &invalid_nested, 32, false, &prefix[..3]);
            let (invalid_target, prefix) = encode(&specialized[..4]);
            rejects(8, &invalid_target, 40, true, &prefix);
            for invalid in [b"00".as_slice(), b"340282366920938463463374607431768211456"] {
                let mut values = run.to_vec();
                values[4].1 = invalid;
                let (record, prefix) = encode(&values);
                rejects(15, &record, 40, false, &prefix[..4]);
            }
            certificate[5].1 = b"";
            let (record, prefix) = encode(&certificate);
            rejects(18, &record, 48, true, &prefix[..5]);

            let long = vec![b'x'; 16_384];
            accepts(2, 16, &[(10, ID), (18, &long)], 0);
            let bound = vec![b'x'; 1_048_576 - 70];
            let (full, _) = encode(&[(10, ID), (18, &bound)]);
            assert_eq!(full.len(), 1_048_576);
            accepts(2, 16, &[(10, ID), (18, &bound)], 0);
            let mut too_large = full;
            too_large.push(0);
            rejects(2, &too_large, 16, false, &[]);
        }
    };
    let directory = super::tests::private_state_directory();
    let source = directory.path().join("framing-spans.rs");
    fs::write(&source, driver.to_string())?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for level in ["0", "3"] {
        let executable = directory.path().join(format!("framing-spans-o{level}"));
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
    Ok(())
}
