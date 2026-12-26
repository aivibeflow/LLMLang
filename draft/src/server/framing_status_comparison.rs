//! U018 evidence for the archived framing index parser and status update.
use super::{
    bootstrap_order::ORDER,
    bootstrap_path::{check_private, direct},
    bootstrap_projector_equivalence::historical_body,
    callable_source,
    framing_projection::{emitted, Bootstrap, OWNER},
    native, validation, Package, Result,
};
use llmlang_spg::canonical_ast::framing_index;
use quote::{quote, ToTokens};
use syn::{parse_quote, visit_mut::VisitMut, Expr};

pub(super) const STATUS: &str = "9e616d9252f2494f1b2561072b6d384566c9d45d00009c8f4485ffb5883c0eb8";
const CATALOG: &str = "4ed2e20c22700e7f68553dc7c4360d8fc218a4fb8ff84046a30732d891db97bc";
pub(super) const INDEX: &str = "46bd0af2315651601fa0859970e3cbefad3990fede5eb1760cb040998c5d942f";

/// Recover the legacy primitive spellings without changing the parser body.
struct IndexAliases;

impl VisitMut for IndexAliases {
    fn visit_type_path_mut(&mut self, ty: &mut syn::TypePath) {
        if ty.qself.is_none() {
            if ty.path.is_ident("u64") {
                *ty = parse_quote!(U64);
            } else if ty.path.is_ident("u8") {
                *ty = parse_quote!(U8);
            }
        }
        syn::visit_mut::visit_type_path_mut(self, ty);
    }
}

/// Match the full parser emission and its original catalog and comparator edges.
fn index_bodies(
    package: &Package, bootstrap: &Bootstrap, file: &syn::File,
) -> Result<(syn::Block, syn::Block)> {
    check_private(
        package, bootstrap, OWNER, INDEX,
        "(input: ByteSlice, entries: \"&mut [U8]\") -> Usize", 1, 1,
    )?;
    if !direct(bootstrap, CATALOG, INDEX) || !direct(bootstrap, INDEX, ORDER)
        || !native::slice_len_is_intrinsic(&package.manifest.language_version, &bootstrap.bindings.interfaces[INDEX])
    {
        return Err(validation("missing exact archived index parser edges"));
    }
    let symbol = native::source_symbol(INDEX);
    let item = emitted(file, symbol.clone())?;
    let expected: syn::Signature = parse_quote!(fn #symbol(input: &[u8], entries: &mut [u8]) -> Usize);
    if item.sig.to_token_stream().to_string() != expected.to_token_stream().to_string() {
        return Err(validation(format!("changed archived index parser signature: {}", item.sig.to_token_stream())));
    }
    let row = &package.tables["functions"][INDEX];
    let source = row["canonical_body"].as_str().ok_or_else(|| validation("missing index parser source"))?;
    let stored: syn::Block = syn::parse_str(source).map_err(validation)?;
    let mut archived = historical_body(item, &[(ORDER, 2)])?;
    IndexAliases.visit_block_mut(&mut archived);
    Ok((archived, stored))
}

/// Derive complete canonical comparison bodies from the two parser representations.
pub(super) fn compare_index(
    package: &Package, bootstrap: &Bootstrap, file: &syn::File,
) -> Result<(String, String)> {
    let (archived, stored) = index_bodies(package, bootstrap, file)?;
    let hash = |body: syn::Block| {
        let ast = framing_index::project(&body.to_token_stream().to_string()).map_err(validation)?;
        llmlang_spg::semantic_identity::body_hash(&ast).map_err(validation)
    };
    Ok((hash(archived)?, hash(stored)?))
}

/// Extract the decimal transition with its digit and overflow conditions.
fn project_offset_step(package: &Package, block: &syn::Block) -> Result<llmlang_spg::canonical_ast::ScalarBody> {
    let Some(syn::Stmt::Expr(Expr::While(records), None)) = block.stmts.get(5) else {
        return Err(validation("missing archived index traversal"));
    };
    let Some(syn::Stmt::Expr(Expr::While(decimal), None)) = records.body.stmts.get(8) else {
        return Err(validation("missing archived index decimal scan"));
    };
    let Expr::Binary(test) = decimal.cond.as_ref() else {
        return Err(validation("missing archived decimal upper digit bound"));
    };
    let Expr::Binary(prior) = test.left.as_ref() else {
        return Err(validation("missing archived decimal position and lower digit bounds"));
    };
    let (position, lower, upper) = (&prior.left, &prior.right, &test.right);
    let [value, overflow, advance, cursor] = decimal.body.stmts.as_slice() else {
        return Err(validation("changed archived decimal transition statements"));
    };
    if !matches!(test.op, syn::BinOp::And(_)) || !matches!(prior.op, syn::BinOp::And(_))
        || position.to_token_stream().to_string() != quote!(cursor < end).to_string()
        || cursor.to_token_stream().to_string() != quote!(cursor += 1;).to_string()
    {
        return Err(validation("changed archived decimal loop progress"));
    }
    let syn::Stmt::Expr(Expr::If(guard), None) = overflow else {
        return Err(validation("missing archived decimal overflow guard"));
    };
    if !guard.attrs.is_empty() || guard.else_branch.is_some()
        || guard.then_branch.to_token_stream().to_string() != quote!({ return 0; }).to_string()
    {
        return Err(validation("changed archived decimal overflow exit"));
    }
    let condition = &guard.cond;
    let mut step: syn::Block = parse_quote!({
        let mut offset = offset;
        if !(#lower && #upper) { return None; }
        #value
        if #condition { return None; }
        #advance
        Some(offset)
    });
    struct DigitRead;
    impl VisitMut for DigitRead {
        fn visit_expr_mut(&mut self, expr: &mut Expr) {
            if expr.to_token_stream().to_string() == quote!(input[cursor]).to_string() {
                *expr = parse_quote!(digit);
            }
            syn::visit_mut::visit_expr_mut(self, expr);
        }
    }
    DigitRead.visit_block_mut(&mut step);
    let signature = llmlang_spg::parse_function_signature(
        &package.manifest, "(offset: U64, digit: U8) -> Option<U64>",
    ).map_err(validation)?;
    callable_source::project_with_imports(
        package, signature, &step.to_token_stream().to_string(), &Default::default(),
    )
}

/// Evaluate the extracted step using checked Rust decimal arithmetic as oracle.
fn check_offset_step(package: &Package, archive: &syn::Block, stored: &syn::Block) -> Result<()> {
    use super::float_oracle::{run, Outcome, Value};
    use llmlang_spg::canonical_ast::ScalarType::{U64, U8};

    let historical = project_offset_step(package, archive)?;
    let candidate = project_offset_step(package, stored)?;
    assert_eq!(historical.body_hash().map_err(validation)?, candidate.body_hash().map_err(validation)?);
    for offset in [0, 1, 7, 8, u64::MAX / 10 - 1, u64::MAX / 10, u64::MAX / 10 + 1, u64::MAX] {
        for digit in 0u8..=255 {
            let expected = if digit.is_ascii_digit() {
                offset.checked_mul(10).and_then(|value| value.checked_add(u64::from(digit - b'0')))
            } else {
                None
            };
            let args = [Value::Integer(U64, i128::from(offset)), Value::Integer(U8, i128::from(digit))];
            let found = run(&candidate, &args, &Default::default())
                .map_err(|error| validation(format!("archived decimal evaluation: {error:?}")))?;
            let expected = Value::OptionValue(expected.map(|value|
                Box::new(Value::Integer(U64, i128::from(value)))));
            assert_eq!(found, Outcome::Returned(expected), "decimal step {offset}, {digit}");
        }
    }
    Ok(())
}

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
    use std::path::Path;

    let package = Server::load_snapshot(&Path::new(PACKAGES).join(crate::framing_projection::ARCHIVE))?.0.package();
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
    run_index_witness(&bootstrap, witness)
}

/// Check the packed output with an independent fixture and then consume it.
#[test]
fn archived_index_parser_preserves_entries_and_rejection_writes() -> Result<()> {
    use super::{framing_projection, native_projection::PACKAGES, Server};
    use std::path::Path;

    let package = Server::load_snapshot(&Path::new(PACKAGES).join(crate::framing_projection::ARCHIVE))?.0.package();
    let bootstrap = framing_projection::lower_entry(OWNER, &package)?;
    let mut file = syn::parse_file(&bootstrap.output.source).map_err(validation)?;
    let (archived, stored) = index_bodies(&package, &bootstrap, &file)?;
    check_offset_step(&package, &archived, &stored)?;
    let (historical, projected) = compare_index(&package, &bootstrap, &file)?;
    assert_eq!(historical, projected);
    let stored = stored.to_token_stream().to_string();
    let canonical = framing_index::project(&stored).map_err(validation)?;
    for (before, after) in [
        (quote!(base - 41..base - 9), quote!(base - 40..base - 9)),
        (quote!(base..base + 32), quote!(base..base + 31)),
        (quote!(entries[base + digit / 2] |= nibble), quote!(entries[base + digit / 2] = nibble)),
        (quote!(offset < 8), quote!(offset < 7)),
        (quote!(entries[base + 40] = 0), quote!(entries[base + 40] = 1)),
        (quote!(cursor + 1 == end), quote!(cursor + 2 == end)),
    ] {
        let changed = stored.replacen(&before.to_string(), &after.to_string(), 1);
        assert_ne!(stored, changed, "{before}");
        assert!(framing_index::project(&changed).is_err(), "{before}");
    }
    let row = &package.tables["functions"][INDEX];
    let comparison = llmlang_spg::semantic_identity::SemanticFunction::new(
        row["function_signature_hash"].as_str().unwrap(),
        canonical,
        row["provided_contract_hash"].as_str().unwrap(),
        "", "",
    ).map_err(validation)?;
    let refusal = llmlang_spg::unified_record_proto_json(
        &package.manifest, "functions", &comparison.impl_hash, &comparison.to_row().map_err(validation)?,
    ).expect_err("the archived framing parser is comparison-only");
    assert!(refusal.to_string().contains("archived framing indexes are available only for comparison"));
    let parse = native::source_symbol(INDEX);
    let update = native::source_symbol(STATUS);
    let item = file.items.iter_mut().find_map(|item| match item {
        syn::Item::Fn(function) if function.sig.ident == parse => Some(function),
        _ => None,
    }).expect("emitted index parser");
    let body = item.block.to_token_stream().to_string();
    let altered = body.replacen("offset < 8", "offset < 7", 1);
    assert_ne!(body, altered);
    item.block = Box::new(syn::parse_str(&altered).map_err(validation)?);
    assert!(compare_index(&package, &bootstrap, &file).is_err());

    let witness = quote! {
        fn index(entries: &[(&str, &str)]) -> String {
            let fields: Vec<String> = entries.iter()
                .map(|(key, offset)| format!("\"{key}\":{offset}"))
                .collect();
            format!("{{{}}}\n", fields.join(","))
        }

        #[test]
        fn packed_index() {
            let low = "12".repeat(32);
            let high = "ab".repeat(32);
            let initial = [0xa5; 85];
            let mut output = initial;
            assert_eq!(#parse(b"{}\n", &mut output), 1);
            assert_eq!(output, initial);
            let input = index(&[(&low, "8"), (&high, "18446744073709551615")]);
            assert_eq!(#parse(input.as_bytes(), &mut output), 3);
            let mut expected = initial;
            expected[..32].fill(0x12);
            expected[32..40].copy_from_slice(&8u64.to_le_bytes());
            expected[40] = 0;
            expected[41..73].fill(0xab);
            expected[73..81].copy_from_slice(&u64::MAX.to_le_bytes());
            expected[81] = 0;
            assert_eq!(output, expected);
            assert!(#update(&mut output, &[0xab; 32], u64::MAX));
            expected[81] = 1;
            assert_eq!(output, expected);

            for (key, offset) in [
                (&low, "7"), (&low, "0"), (&low, "18446744073709551616"),
            ] {
                let mut output = initial;
                assert_eq!(#parse(index(&[(key, offset)]).as_bytes(), &mut output), 0);
                // Rejection happens after decoding the key, but before writing its offset.
                let mut expected = initial;
                expected[..32].fill(0x12);
                assert_eq!(output, expected);
            }
            for second in [&high, &low] {
                let mut output = initial;
                let input = index(&[(&high, "8"), (second, "9")]);
                assert_eq!(#parse(input.as_bytes(), &mut output), 0);
                let mut expected = initial;
                expected[..32].fill(0xab);
                expected[32..40].copy_from_slice(&8u64.to_le_bytes());
                expected[40] = 0;
                expected[41..73].fill(if second == &high { 0xab } else { 0x12 });
                assert_eq!(output, expected);
            }
            let mut output = initial;
            assert_eq!(#parse(input.as_bytes(), &mut output[..40]), 0);
            assert_eq!(output, initial);
            assert_eq!(#parse(b"{}!", &mut output), 0);
            assert_eq!(output, initial);

            for at in [0, 1, 63] {
                let mut input = index(&[(&low, "8")]).into_bytes();
                for byte in 0u8..=255 {
                    input[2 + at] = byte;
                    let mut output = initial;
                    let mut expected = initial;
                    let value = b"0123456789abcdef".iter().position(|&digit| digit == byte);
                    if let Some(value) = value {
                        let mut key = [0x12; 32];
                        let value = value as u8;
                        key[at / 2] = if at % 2 == 0 { (value << 4) | 2 } else { 0x10 | value };
                        expected[..32].copy_from_slice(&key);
                        expected[32..40].copy_from_slice(&8u64.to_le_bytes());
                        expected[40] = 0;
                        assert_eq!(#parse(&input, &mut output), 2);
                    } else {
                        expected[..at / 2].fill(0x12);
                        if at % 2 != 0 {
                            expected[at / 2] = 0x10;
                        }
                        assert_eq!(#parse(&input, &mut output), 0);
                    }
                    assert_eq!(output, expected, "key byte {byte} at digit {at}");
                }
            }

            let trailing = format!("{{\"{low}\":8,}}\n");
            let mut output = initial;
            assert_eq!(#parse(trailing.as_bytes(), &mut output), 0);
            let mut expected = initial;
            expected[..32].fill(0x12);
            expected[32..40].copy_from_slice(&8u64.to_le_bytes());
            expected[40] = 0;
            assert_eq!(output, expected);
        }
    };
    run_index_witness(&bootstrap, witness)
}

/// Compile and execute the exact archived framing source with its native witness.
fn run_index_witness(bootstrap: &Bootstrap, witness: proc_macro2::TokenStream) -> Result<()> {
    use std::process::Command;

    let directory = super::tests::private_state_directory();
    let source = directory.path().join("index.rs");
    let binary = directory.path().join("index");
    std::fs::write(&source, format!("{}\n{witness}", bootstrap.output.source))?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for opt in ["opt-level=0", "opt-level=3"] {
        let built = Command::new(&rustc).args(["--edition=2021", "--test", "-C", opt])
            .arg(&source).arg("-o").arg(&binary).output()?;
        assert!(built.status.success(), "{opt}: {}", String::from_utf8_lossy(&built.stderr));
        let observed = Command::new(&binary).output()?;
        assert!(observed.status.success(), "{opt}: {}", String::from_utf8_lossy(&observed.stdout));
    }
    Ok(())
}
