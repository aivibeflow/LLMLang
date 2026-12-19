//! Complete U018 comparison for the archived framing index status update.
use super::{
    bootstrap_order::ORDER,
    bootstrap_path::{check_private, direct},
    bootstrap_projector_equivalence::historical_body,
    callable_source,
    framing_projection::{emitted, Bootstrap, OWNER},
    native, validation, Package, Result,
};
use quote::{quote, ToTokens};
use syn::{parse_quote, visit_mut::VisitMut, Expr};

pub(super) const STATUS: &str = "9e616d9252f2494f1b2561072b6d384566c9d45d00009c8f4485ffb5883c0eb8";
const CATALOG: &str = "4ed2e20c22700e7f68553dc7c4360d8fc218a4fb8ff84046a30732d891db97bc";

/// Restore primitive Rust aliases and make the checked word shift explicit.
#[derive(Default)]
struct StatusSyntax {
    accumulate: usize,
}

impl VisitMut for StatusSyntax {
    fn visit_expr_mut(&mut self, expr: &mut Expr) {
        syn::visit_mut::visit_expr_mut(self, expr);
        let source = expr.to_token_stream().to_string();
        if source == quote!(recorded |= (entries[base + 32 + byte] as U64) << (byte * 8)).to_string() {
            *expr = parse_quote!(recorded = recorded | (((entries[base + 32 + byte] as U64)) << ((byte * 8) as U64)));
            self.accumulate += 1;
        }
    }

    fn visit_type_path_mut(&mut self, ty: &mut syn::TypePath) {
        if ty.qself.is_none() && ty.path.is_ident("u64") {
            *ty = parse_quote!(U64);
        }
    }
}

/// Compare the complete archive and stored bodies under the exact catalog call.
pub(super) fn compare(
    package: &Package,
    bootstrap: &Bootstrap,
    file: &syn::File,
) -> Result<(String, String)> {
    check_private(
        package, bootstrap, OWNER, STATUS,
        "(entries: \"&mut [U8]\", digest: ByteSlice, offset: U64) -> Bool", 1, 1,
    )?;
    if !direct(bootstrap, CATALOG, STATUS) || !direct(bootstrap, STATUS, ORDER) {
        return Err(validation("missing exact archived index status edges"));
    }
    let symbol = native::source_symbol(STATUS);
    let item = emitted(file, symbol.clone())?;
    let expected: syn::Signature = parse_quote!(fn #symbol(entries: &mut [u8], digest: &[u8], offset: u64) -> bool);
    if item.sig.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(format!("changed archived status signature: {}", item.sig.to_token_stream())));
    }
    let row = &package.tables["functions"][STATUS];
    let signature = package.function_signature(row).map_err(validation)?;
    let source = row["canonical_body"].as_str().ok_or_else(|| validation("missing status source"))?;
    let hash = |mut block: syn::Block| {
        let mut syntax = StatusSyntax::default();
        syntax.visit_block_mut(&mut block);
        if syntax.accumulate != 1 {
            return Err(validation("changed archived little-endian offset update"));
        }
        callable_source::project_with_imports(
            package, signature.clone(), &block.to_token_stream().to_string(), &Default::default(),
        )?.body_hash().map_err(validation)
    };
    Ok((
        hash(historical_body(item, &[(ORDER, 2)])?)?,
        hash(syn::parse_str(source).map_err(validation)?)?,
    ))
}

/// Observe binary search, offset endianness and the single status-byte write.
#[test]
fn archived_status_update_observes_exact_loan_and_write() -> Result<()> {
    use super::{framing_projection, native_projection::PACKAGES, Server};
    use std::{path::Path, process::Command};

    let package = Server::load_snapshot(&Path::new(PACKAGES).join(OWNER))?.0.package();
    let bootstrap = framing_projection::lower_entry(OWNER, &package)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    let (old, candidate) = compare(&package, &bootstrap, &file)?;
    assert_eq!(old, candidate);
    let symbol = native::source_symbol(STATUS);
    let mut changed = file.clone();
    let item = changed.items.iter_mut().find_map(|item| match item {
        syn::Item::Fn(function) if function.sig.ident == symbol => Some(function),
        _ => None,
    }).expect("emitted status function");
    let body = item.block.to_token_stream().to_string();
    let altered = body.replacen("base + 32", "base + 31", 1);
    assert_ne!(body, altered);
    item.block = Box::new(syn::parse_str(&altered).map_err(validation)?);
    assert!(compare(&package, &bootstrap, &changed).is_err());

    let witness = quote! {
        #[test]
        fn status_update() {
            let entries = [(0x11u8, 8u64), (0x44, 0x8877665544332211), (0x88, u64::MAX)];
            let mut original = [0xa5u8; 125];
            for (i, &(key, offset)) in entries.iter().enumerate() {
                let start = 41 * i;
                original[start..start + 32].fill(key);
                original[start + 32..start + 40].copy_from_slice(&offset.to_le_bytes());
                original[start + 40] = 0;
            }
            for (i, &(key, offset)) in entries.iter().enumerate() {
                let mut buffer = original;
                let mut expected = original;
                expected[41 * i + 40] = 1;
                assert!(#symbol(&mut buffer, &[key; 32], offset));
                assert_eq!(buffer, expected);
                assert!(!#symbol(&mut buffer, &[key; 32], offset));
                assert_eq!(buffer, expected);
            }
            let mut buffer = original;
            for (key, offset) in [(0x55, 8), (0x11, 9), (0xff, u64::MAX), (0x00, 8)] {
                assert!(!#symbol(&mut buffer, &[key; 32], offset));
                assert_eq!(buffer, original);
            }
            assert!(!#symbol(&mut buffer, &[0x11; 31], 8));
            assert!(!#symbol(&mut buffer[..40], &[0x11; 32], 8));
            assert_eq!(buffer, original);
        }
    };
    let directory = super::tests::private_state_directory();
    let source = directory.path().join("status.rs");
    let binary = directory.path().join("status");
    std::fs::write(&source, format!("{}\n{witness}", bootstrap.output.source))?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for opt in ["opt-level=0", "opt-level=3"] {
        let built = Command::new(&rustc).args(["--edition=2021", "--test", "-C", opt])
            .arg(&source).arg("-o").arg(&binary).output()?;
        assert!(built.status.success(), "{opt}: {}", String::from_utf8_lossy(&built.stderr));
        let observed = Command::new(&binary).arg("status_update").output()?;
        assert!(observed.status.success(), "{opt}: {}", String::from_utf8_lossy(&observed.stdout));
    }
    Ok(())
}
