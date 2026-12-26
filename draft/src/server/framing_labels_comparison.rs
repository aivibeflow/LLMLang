//! Complete U018 comparison for the archived framing manifest-label reader.
use super::{
    bootstrap_lengths::QUOTED_LENGTH,
    bootstrap_path::{check_private, direct},
    bootstrap_projector_equivalence::historical_body,
    callable_source,
    framing_projection::{emitted, Bootstrap, OWNER},
    native, validation, Package, Result,
};
use quote::{quote, ToTokens};
use syn::{parse_quote, visit_mut::VisitMut, Expr};

pub(super) const LABELS: &str = "8656ec60a7dd5418c57c4a3dcaa9036d859c79ea4b7ebf03d80442bdda9d42c9";
const MAIN: &str = "22859e6a9267a081c41faca9d6fa8d8fe66e7e8a5a9770a4d2cbf691f768f47d";
const CATALOG: &str = "4ed2e20c22700e7f68553dc7c4360d8fc218a4fb8ff84046a30732d891db97bc";

/// Express the two label lengths and immutable comparison view in the typed fragment.
struct LabelSyntax {
    lengths: usize,
    expected: usize,
}

impl VisitMut for LabelSyntax {
    fn visit_expr_mut(&mut self, expr: &mut Expr) {
        if let Expr::Cast(cast) = expr {
            if matches!(cast.ty.as_ref(), syn::Type::Path(path)
                if path.qself.is_none() && (path.path.is_ident("u8") || path.path.is_ident("U8")))
                && matches!(cast.expr.as_ref(), Expr::Path(path)
                    if path.path.is_ident("name_length") || path.path.is_ident("version_length"))
            {
                let length = &cast.expr;
                *expr = parse_quote!((#length as U64) as U8);
                self.lengths += 1;
                return;
            }
        }
        if expr.to_token_stream().to_string() == quote!(expected != declared).to_string() {
            *expr = parse_quote!(expected != &input[next..next + 64]);
            self.expected += 1;
            return;
        }
        syn::visit_mut::visit_expr_mut(self, expr);
    }
}

/// Compare both complete bodies while retaining the quoted scanner and every output write.
pub(super) fn compare(
    package: &Package,
    bootstrap: &Bootstrap,
    file: &syn::File,
) -> Result<(String, String)> {
    check_private(
        package, bootstrap, OWNER, LABELS, "(input: ByteSlice, expected: ByteSlice, labels: \"&mut [U8]\") -> Bool",
        2, 1,
    )?;
    if !direct(bootstrap, MAIN, LABELS) || !direct(bootstrap, CATALOG, LABELS)
        || !direct(bootstrap, LABELS, QUOTED_LENGTH)
    {
        return Err(validation("missing exact manifest-label call edges"));
    }
    let symbol = native::source_symbol(LABELS);
    let item = emitted(file, symbol.clone())?;
    let expected: syn::Signature = parse_quote!(fn #symbol(input: &[u8], expected: &[u8], labels: &mut [u8]) -> bool);
    if item.sig.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(format!("changed archived manifest-label signature: {}", item.sig.to_token_stream())));
    }
    let row = &package.tables["functions"][LABELS];
    let signature = package.function_signature(row).map_err(validation)?;
    let source = row["canonical_body"].as_str()
        .ok_or_else(|| validation("missing archived manifest-label source"))?;
    let archived = historical_body(item, &[(QUOTED_LENGTH, 1)])?;
    let candidate = syn::parse_str(source).map_err(validation)?;
    let hash = |mut block: syn::Block| {
        let declared = quote!(let declared = &input[next..next + 64];);
        if !block.stmts.iter().any(|stmt| stmt.to_token_stream().to_string() == declared.to_string()) {
            return Err(validation("changed archived declared-label view"));
        }
        let mut syntax = LabelSyntax { lengths: 0, expected: 0 };
        syntax.visit_block_mut(&mut block);
        if syntax.lengths != 2 || syntax.expected != 1 {
            return Err(validation("changed archived label lengths or expected-label view"));
        }
        callable_source::project_with_imports(
            package, signature.clone(), &block.to_token_stream().to_string(), &Default::default(),
        )?.body_hash().map_err(validation)
    };
    Ok((hash(archived)?, hash(candidate)?))
}

/// Check the emitted offsets, validation and all observable output bytes.
#[test]
fn archived_manifest_labels_observe_boundaries_and_exact_writes() -> Result<()> {
    use super::{framing_projection, native_projection::PACKAGES, Server};
    use std::{path::Path, process::Command};

    let package = Server::load_snapshot(&Path::new(PACKAGES).join(crate::framing_projection::ARCHIVE))?.0.package();
    let bootstrap = framing_projection::lower_entry(OWNER, &package)?;
    let file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    let (old, candidate) = compare(&package, &bootstrap, &file)?;
    assert_eq!(old, candidate);

    let symbol = native::source_symbol(LABELS);
    let mut changed = file.clone();
    let item = changed.items.iter_mut().find_map(|item| match item {
        syn::Item::Fn(function) if function.sig.ident == symbol => Some(function),
        _ => None,
    }).expect("emitted label reader");
    let body = item.block.to_token_stream().to_string();
    let altered = body.replace("labels [129]", "labels [128]");
    assert_ne!(body, altered);
    item.block = Box::new(syn::parse_str(&altered).map_err(validation)?);
    let (old, candidate) = compare(&package, &bootstrap, &changed)?;
    assert_ne!(old, candidate);

    let mut changed = file.clone();
    let item = changed.items.iter_mut().find_map(|item| match item {
        syn::Item::Fn(function) if function.sig.ident == symbol => Some(function),
        _ => None,
    }).expect("emitted label reader");
    let altered = body.replacen("input [cursor ..]", "input [cursor + 1 ..]", 1);
    assert_ne!(body, altered);
    item.block = Box::new(syn::parse_str(&altered).map_err(validation)?);
    assert!(compare(&package, &bootstrap, &changed).is_err());

    let witness = quote! {
        fn frame(name: &str, version: &str, id: &str) -> Vec<u8> {
            format!("{{\"name\":\"{name}\",\"selection\":{{\"version\":\"{version}\",\"entry_point\":null}},\"snapshot_id\":\"{id}\"}}\n")
                .into_bytes()
        }

        #[test]
        fn manifest_labels() {
            let id = "a".repeat(64);
            let max = "x".repeat(128);
            for (name, version) in [("demo", "v1.2"), (&max, &max)] {
                let mut output = [165u8; 330];
                let mut expected = output;
                expected[0] = name.len() as u8;
                expected[1..1+name.len()].copy_from_slice(name.as_bytes());
                expected[129] = version.len() as u8;
                expected[130..130+version.len()].copy_from_slice(version.as_bytes());
                expected[258..322].copy_from_slice(id.as_bytes());
                assert!(#symbol(&frame(name, version, &id), id.as_bytes(), &mut output));
                assert_eq!(output, expected);
            }
            let valid = frame("demo", "v1.2", &id);
            let mut output = [165u8; 330];
            assert!(#symbol(&valid, b"", &mut output));
            assert_eq!(&output[258..322], id.as_bytes());
            let mut extra = valid.clone();
            extra.push(b'\n');
            let invalid = [
                (frame("", "v1.2", &id), b"".as_slice()),
                (frame(".", "v1.2", &id), b""),
                (frame("demo", "..", &id), b""),
                (frame(&"x".repeat(129), "v1.2", &id), b""),
                (frame("demo", "v1.2", &"A".repeat(64)), b""),
                (frame("demo", "v1.2", &id[..63]), b""),
                (valid[..valid.len()-1].to_vec(), b""),
                (extra, b""),
                (valid, b"different"),
            ];
            for (input, expected) in invalid {
                let mut output = [165u8; 330];
                assert!(!#symbol(&input, expected, &mut output));
                assert_eq!(output, [165u8; 330]);
            }
        }
    };
    let directory = super::tests::private_state_directory();
    let source = directory.path().join("labels.rs");
    let binary = directory.path().join("labels");
    std::fs::write(&source, format!("{}\n{witness}", bootstrap.output.source))?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for opt in ["opt-level=0", "opt-level=3"] {
        let built = Command::new(&rustc).args(["--edition=2021", "--test", "-C", opt])
            .arg(&source).arg("-o").arg(&binary).output()?;
        assert!(built.status.success(), "{opt}: {}", String::from_utf8_lossy(&built.stderr));
        let observed = Command::new(&binary).arg("manifest_labels").output()?;
        assert!(observed.status.success(), "{opt}: {}", String::from_utf8_lossy(&observed.stdout));
    }
    Ok(())
}
