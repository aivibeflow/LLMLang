//! U018 comparison for the archived bootstrap LZ4 block decoder.
use super::{
    bootstrap_path::{check_private, direct},
    callable_source,
    framing_projection::{self, Bootstrap, OWNER},
    native, validation, Package, Result,
};
use quote::{quote, ToTokens};
use syn::{Expr, Pat, Stmt};

pub(super) const DECODE: &str = "c1b40fe6f844ade82f62c61c2e140980cca551294bac051a9e42cea871e20491";
const CALLER: &str = "4ed2e20c22700e7f68553dc7c4360d8fc218a4fb8ff84046a30732d891db97bc";
// Reproduce with tests/framing_lz4_reference.py.
const REFERENCE_HASH: &str = "f4612a691035cb946345cefd4f7e3ed603743267b9032e9e3284ac25142717a3";

/// Match the whole historical decoder, including the order of all buffer accesses.
fn historical(item: &syn::ItemFn) -> Result<()> {
    let name = native::source_symbol(DECODE);
    let expected: syn::ItemFn = syn::parse_quote! {
        fn #name(block: &[u8], output: &mut [u8]) -> bool {
            let input_length = <[_]>::len(&(block)[..]);
            let output_length = <[_]>::len(&(output)[..]);
            if input_length == 0 || input_length > 1052704 || output_length == 0 || output_length > 1048576 {
                return false;
            }
            let mut cursor: Usize = 0;
            let mut written: Usize = 0;
            let mut matched = false;
            while cursor < input_length {
                let token = block[cursor];
                cursor += 1;
                let mut literals = (token >> 4) as Usize;
                if literals == 15 {
                    loop {
                        if cursor == input_length { return false; }
                        let extra = block[cursor] as Usize;
                        cursor += 1;
                        literals += extra;
                        if literals > output_length - written { return false; }
                        if extra != 255 { break; }
                    }
                }
                if literals > input_length - cursor || literals > output_length - written { return false; }
                let mut literal: Usize = 0;
                while literal < literals {
                    output[written] = block[cursor];
                    cursor += 1;
                    written += 1;
                    literal += 1;
                }
                if cursor == input_length {
                    return written == output_length && (!matched || literals >= 5);
                }
                if input_length - cursor < 2 || output_length - written < 12 { return false; }
                let distance = (block[cursor] as Usize) | ((block[cursor + 1] as Usize) << 8);
                cursor += 2;
                if distance == 0 || distance > written { return false; }
                let mut length = ((token & 15) as Usize) + 4;
                if length == 19 {
                    loop {
                        if cursor == input_length { return false; }
                        let extra = block[cursor] as Usize;
                        cursor += 1;
                        length += extra;
                        if length > output_length - written { return false; }
                        if extra != 255 { break; }
                    }
                }
                if length > output_length - written { return false; }
                let mut copied: Usize = 0;
                while copied < length {
                    output[written] = output[written - distance];
                    written += 1;
                    copied += 1;
                }
                matched = true;
            }
            false
        }
    };
    if item.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(format!("changed archived LZ4 decoder emission: {}", item.to_token_stream())));
    }
    Ok(())
}

/// Keep byte nibbles in U8 and compute the two-byte distance in a fixed-width word.
fn candidate(package: &Package, source: &str) -> Result<String> {
    let mut block: syn::Block = syn::parse_str(source).map_err(validation)?;
    let [head @ .., Stmt::Expr(Expr::While(sequences), None), result] = block.stmts.as_mut_slice() else {
        return Err(validation("missing archived LZ4 sequence loop"));
    };
    if !sequences.attrs.is_empty() || sequences.label.is_some() {
        return Err(validation("changed archived LZ4 sequence loop scope"));
    }
    // Only these three archived expressions need explicit limb widths on x86-64.
    let mut adjusted = 0;
    for statement in &mut sequences.body.stmts {
        let Stmt::Local(local) = statement else { continue };
        let Pat::Ident(name) = &local.pat else { continue };
        let (original, replacement): (_, Expr) = if name.ident == "literals" {
            (quote!((token >> 4) as Usize), syn::parse_quote!((token >> 4u8) as Usize))
        } else if name.ident == "distance" {
            (quote!((block[cursor] as Usize) | ((block[cursor + 1] as Usize) << 8)),
                syn::parse_quote!(((block[cursor] as U64) | ((block[cursor + 1] as U64) << 8)) as Usize))
        } else if name.ident == "length" {
            (quote!(((token & 15) as Usize) + 4), syn::parse_quote!(((token & 15u8) as Usize) + 4))
        } else {
            continue;
        };
        let init = local.init.as_mut().ok_or_else(|| validation("missing archived LZ4 word initializer"))?;
        if init.expr.to_token_stream().to_string() != original.to_string() {
            return Err(validation("changed archived LZ4 word operands"));
        }
        init.expr = Box::new(replacement);
        adjusted += 1;
    }
    if adjusted != 3 {
        return Err(validation("missing archived LZ4 word expressions"));
    }
    // The cursor advances by a variable number of bytes per sequence.
    let condition = &sequences.cond;
    let body = &sequences.body.stmts;
    let normalized = quote!({
        #(#head)*
        loop {
            if !(#condition) { break; }
            #(#body)*
        }
        #result
    });
    let signature = package.function_signature(&package.tables["functions"][DECODE]).map_err(validation)?;
    callable_source::project_with_imports(package, signature, &normalized.to_string(), &Default::default())?
        .body_hash().map_err(validation)
}

/// Check the reachable private decoder, its single caller and both comparison paths.
pub(super) fn compare(package: &Package, bootstrap: &Bootstrap, file: &syn::File) -> Result<(String, String)> {
    check_private(package, bootstrap, OWNER, DECODE, r#"(block: ByteSlice, output: "&mut [U8]") -> Bool"#, 1, 0)?;
    if !direct(bootstrap, CALLER, DECODE)
        || !native::slice_len_is_intrinsic(&package.manifest.language_version, &bootstrap.bindings.interfaces[DECODE])
    {
        return Err(validation("changed archived LZ4 caller or slice length intrinsic"));
    }
    historical(framing_projection::emitted(file, native::source_symbol(DECODE))?)?;
    let source = package.tables["functions"][DECODE]["canonical_body"].as_str()
        .ok_or_else(|| validation("missing archived LZ4 source"))?;
    Ok((REFERENCE_HASH.into(), candidate(package, source)?))
}

/// Distinguish changed termination, length extensions, limits and overlap semantics.
#[test]
fn archived_lz4_preserves_copy_order_and_bounds() -> Result<()> {
    use super::{native_projection::PACKAGES, Server};
    let package = Server::load_snapshot(&std::path::Path::new(PACKAGES).join(crate::framing_projection::ARCHIVE))?.0.package();
    let bootstrap = framing_projection::lower_entry(OWNER, &package)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    let (old, new) = compare(&package, &bootstrap, &file)?;
    assert_eq!(old, new);
    let source = package.tables["functions"][DECODE]["canonical_body"].as_str().unwrap();
    for (before, after) in [
        ("literals >= 5", "literals >= 6"),
        ("extra != 255", "extra != 254"),
        ("output[written - distance]", "output[written - distance + 1]"),
        ("output_length > 1048576", "output_length > 1048575"),
    ] {
        let changed = source.replacen(before, after, 1);
        assert_ne!(changed, source);
        assert_ne!(candidate(&package, &changed)?, old);
    }
    Ok(())
}

/// Observe decoded bytes, match overlap, both kinds of length extension and exact completion.
#[test]
fn archived_lz4_observes_literal_and_match_sequences() -> Result<()> {
    use super::{native_projection::PACKAGES, Server};
    use std::{path::Path, process::Command};
    let package = Server::load_snapshot(&Path::new(PACKAGES).join(crate::framing_projection::ARCHIVE))?.0.package();
    let bootstrap = framing_projection::lower_entry(OWNER, &package)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    historical(framing_projection::emitted(&file, native::source_symbol(DECODE))?)?;
    let decode = native::source_symbol(DECODE);
    let harness = quote! {
        fn round_trip(block: &[u8], plain: &[u8]) {
            let mut output = vec![0xff; plain.len()];
            assert!(#decode(block, &mut output), "{block:?}");
            assert_eq!(output, plain);
            assert!(!#decode(block, &mut vec![0; plain.len() - 1]));
            assert!(!#decode(block, &mut vec![0; plain.len() + 1]));
        }

        #[test]
        fn lz4_observations() {
            round_trip(b"\x30abc", b"abc");
            round_trip(b"\x13a\x01\x00\x50bcdef", b"aaaaaaaabcdef");

            let literal: Vec<_> = (0..271).map(|i| (i * 17 % 253) as u8).collect();
            let block = [&[0xf0, 255, 1][..], &literal].concat();
            round_trip(&block, &literal);

            let prefix: Vec<_> = (0..260).map(|i| (i * 17 % 253) as u8).collect();
            let block = [&[0xf3, 245][..], &prefix, b"\x00\x01\x50abcde"].concat();
            let plain = [&prefix[..], &prefix[4..11], b"abcde"].concat();
            round_trip(&block, &plain);

            let plain = [vec![b'a'; 276], b"bcdef".to_vec()].concat();
            round_trip(b"\x1fa\x01\x00\xff\x01\x50bcdef", &plain);

            for incomplete in [&b""[..], &b"\xf0"[..], &b"\x30ab"[..], &b"\x13a\x01"[..]] {
                assert!(!#decode(incomplete, &mut [0; 13]));
            }
            assert!(!#decode(b"\x30abc", &mut []));
            assert!(!#decode(b"\x13a\x00\x00\x50bcdef", &mut [0; 13]));
            assert!(!#decode(b"\x14a\x01\x00\x40bcde", &mut [0; 13]));
        }
    };
    let dir = super::tests::private_state_directory();
    let source = dir.path().join("framing-lz4.rs");
    let binary = dir.path().join("framing-lz4");
    std::fs::write(&source, format!("{}\n{harness}", bootstrap.output.source))?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for opt in ["opt-level=0", "opt-level=3"] {
        let built = Command::new(&rustc).args(["--edition=2021", "--test", "-C", opt])
            .arg(&source).arg("-o").arg(&binary).output()?;
        assert!(built.status.success(), "{opt}: {}", String::from_utf8_lossy(&built.stderr));
        let observed = Command::new(&binary).arg("lz4_observations").output()?;
        assert!(observed.status.success(), "{opt}: {}", String::from_utf8_lossy(&observed.stdout));
    }
    Ok(())
}
