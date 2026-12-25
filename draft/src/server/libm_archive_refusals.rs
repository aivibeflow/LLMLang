// Reproduce the exact five archive refusals and replay the two rounder sources.
// The finite Rust fixture does not use the package emitter or issue a BodyHash.

use super::*;
use quote::{format_ident, quote, ToTokens};
use syn::{parse_quote, visit_mut::VisitMut as _, Block, Expr, ItemFn};

mod archived_round_tie_branch {
    include!("libm_round_tie_branch.rs");
}

const SQRT: &str = "077ec430c0ec3bed86fe8dff1c5e39a05c96e60ca9c549beacdb29ed3a92ba3a";
const NARROW: &str = "35260d1187a32458e241c7f07d74e0863109d866ccca20150b16a6d079b1d32c";
const WIDEN: &str = "9b5bc77ce34094ae1a9c7aafb0f25e2f6a7e752f9a4594efc68bfb0f9085372a";
const ROUND32: &str = "cd26e1cc9b30ffa397bc9d3d52a3dadf3e15220ad4ffe93b6bb564dd33e33997";
const ROUND64: &str = "723a019cef460a156b3175fc26736de9e50e24137dead5b3e9f9fba38fc8557a";

fn archive() -> llmlang_spg::Package {
    llmlang_spg::load(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/libm"),
        llmlang_spg::SUPPORTED_LANGUAGE_VERSIONS,
        llmlang_spg::LoadOptions::default(),
    )
    .expect("the stored libm archive loads")
}

fn source<'a>(package: &'a llmlang_spg::Package, implementation: &str) -> &'a str {
    package.tables["functions"][implementation]["canonical_body"]
        .as_str()
        .expect("archived float source")
}

fn resolved(source: &str, calls: &PackageFloatCalls) -> Block {
    let mut body = syn::parse_str(source).expect("archived block parses");
    pin_named_float_calls(&mut body, &calls.pins);
    body
}

/// Isolate each failure without storing or classifying the diagnostic controls.
#[test]
fn five_archived_float_refusals_have_exact_first_obstructions() {
    let package = archive();
    let calls = PackageFloatCalls::build(&package);
    let lower = |source: &str, reader| block(&resolved(source, &calls), Tail::Function, reader);
    for (implementation, assembly) in [
        (SQRT, "vcvtph2ps; sqrtss; vcvtps2ph"),
        (NARROW, "vcvtps2ph"),
        (WIDEN, "vcvtph2ps"),
    ] {
        let archived = source(&package, implementation);
        let named = crate::named_catalog::round_trip(implementation, archived);
        for text in [archived, &named] {
            assert!(lower(text, Reader::ProofFragment).is_none());
            assert!(lower(text, Reader::CanonicalProjection).is_none());
        }
        let feature = archived.replacen("cpu_supports(\"f16c\")", "true", 1);
        assert_ne!(feature, archived);
        assert!(lower(&feature, Reader::ProofFragment).is_none());
        let stripped =
            feature.replacen(&format!("asm_xmm_f16c(\"{assembly}\", value)"), "value", 1);
        assert_ne!(stripped, feature);
        assert!(lower(&stripped, Reader::ProofFragment).is_some());
    }
    for (implementation, spelling, kind) in [(ROUND32, "as i32", "F32"), (ROUND64, "as i64", "F64")]
    {
        let archived = source(&package, implementation);
        let named = crate::named_catalog::round_trip(implementation, archived);
        for text in [archived, &named] {
            assert!(lower(text, Reader::ProofFragment).is_none());
            assert!(lower(text, Reader::CanonicalProjection).is_none());
        }
        let prefix = spelling.strip_prefix("as ").expect("cast spelling");
        let upper = archived.replacen(spelling, &format!("as {}", prefix.to_uppercase()), 1);
        assert_ne!(upper, archived);
        let old = lower(&upper, Reader::ProofFragment).expect("isolated spelling control");
        assert_eq!(
            Some(old.clone()),
            lower(&upper, Reader::CanonicalProjection)
        );
        let (parameters, result) = parse_signature(&format!("(value: {kind}) -> {kind}"))
            .expect("the exact rounder signature");
        let error = llmlang_spg::canonical_ast::project_float_ir_with_calls(
            &parameters,
            result,
            &old,
            &calls.signatures,
        )
        .unwrap_err();
        assert!(
            error
                .to_string()
                .contains("word cast requires an integer word operand"),
            "{error}"
        );
    }
}

const TRUNC32: &str = "6e0e8ec9156d6158484c30d33e2a08256cd0d955d33ffc9b624e01750305c05e";
const ABS32: &str = "8784cfa6c6a954ec9aa233f162b9458b026ae4b6309fe88496ea8588fa3be319";
const TO32: &str = "b24a4e4ce731004da1191abadeb139f9cd57327002385527dad61059a225b48a";
const FROM32: &str = "3e1c114f1b552c1d033faf8aab5cd806d80c25289958363d1f8aacc9dc1a0ead";
const TRUNC64: &str = "070e89208dccb337fd2b880264ddc976775969027a19a4d51876ae9a7d7053b2";
const ABS64: &str = "766263b3af88720bb74492afeae2a8a4bdaeec1dfefa4be3d48f4bebba11e0bb";
const TO64: &str = "74a32d523a265ccde785bb8482af97a859804c2b9e2b5c73127ebe6ebd8e39dd";
const FROM64: &str = "88768cbf5fcc807e06d5d88e190bee9509cf96306ab10a8ebf0a1d601c031b85";
const PLAIN: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";
const TO_BITS: &str = "b0ebe7c62b44cd19309ebf7dd39ea34bca2ce176151ad328edd7ba5258fdff7b";
const FROM_BITS: &str = "59403a9846ea731c9cadc041b02686009da8ee5c2d9002c8fb7fa74ce7952e46";

/// Verify the fixture's exported spelling and exact archived local providers.
fn fixture_item(
    package: &llmlang_spg::Package,
    calls: &PackageFloatCalls,
    name: &str,
    implementation: &str,
    native_name: &str,
    kind: &str,
    edges: &[(&str, &str)],
) -> ItemFn {
    let symbol = format_ident!("{native_name}");
    let kind = format_ident!("{kind}");
    let body = source(package, implementation);
    assert_eq!(calls.pins[&format!("libm::{name}")].0, implementation);
    let named = crate::named_catalog::round_trip(implementation, body);
    let payload = resolved(&named, calls);
    assert_eq!(payload.to_token_stream().to_string(), resolved(body, calls).to_token_stream().to_string());
    let expected = edges
        .iter()
        .map(|(callee, contract)| ((*callee).to_owned(), (*contract).to_owned()))
        .collect::<BTreeSet<_>>();
    assert_eq!(calls.edges[implementation], expected);
    // Recover all syntactic calls even when a cast prevents the old proof reader.
    let mut actual = BTreeSet::new();
    struct Calls<'a>(&'a mut BTreeSet<FloatPin>);
    impl syn::visit_mut::VisitMut for Calls<'_> {
        fn visit_expr_call_mut(&mut self, call: &mut syn::ExprCall) {
            let Expr::Path(path) = call.func.as_ref() else {
                panic!("expected a direct fixture call");
            };
            assert!(path.path.is_ident("call"));
            let pin = |position| match &call.args[position] {
                Expr::Lit(literal) => match &literal.lit {
                    syn::Lit::Str(text) => text.value(),
                    _ => panic!("expected a literal pin"),
                },
                _ => panic!("expected a literal pin"),
            };
            self.0.insert((pin(0), pin(1)));
            syn::visit_mut::visit_expr_call_mut(self, call);
        }
    }
    Calls(&mut actual).visit_block_mut(&mut payload.clone());
    assert_eq!(actual, expected);
    let body: Block = syn::parse_str(&named).expect("whole named archive replay");
    parse_quote!(pub(super) fn #symbol(value:#kind)->#kind #body)
}

/// Compare the archived source under fixed-width Rust bitcasts with a separate bit oracle.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn archived_rounder_sources_match_independent_bit_oracle() -> crate::Result<()> {
    use std::{fs, process::Command};

    let package = archive();
    let calls = PackageFloatCalls::build(&package);
    let trunc32 = fixture_item(
        &package,
        &calls,
        "trunc_f32",
        TRUNC32,
        "trunc_f32",
        "F32",
        &[(TO32, TO_BITS), (FROM32, FROM_BITS)],
    );
    let abs32 = fixture_item(
        &package,
        &calls,
        "abs_f32",
        ABS32,
        "abs_f32",
        "F32",
        &[(TO32, TO_BITS), (FROM32, FROM_BITS)],
    );
    let trunc64 = fixture_item(
        &package,
        &calls,
        "trunc",
        TRUNC64,
        "trunc",
        "F64",
        &[(TO64, TO_BITS), (FROM64, FROM_BITS)],
    );
    let abs64 = fixture_item(
        &package,
        &calls,
        "abs_f64",
        ABS64,
        "abs_f64",
        "F64",
        &[(TO64, TO_BITS), (FROM64, FROM_BITS)],
    );
    let round32 = fixture_item(
        &package,
        &calls,
        "round_ties_even_f32",
        ROUND32,
        "round32",
        "F32",
        &[(TRUNC32, PLAIN), (ABS32, PLAIN), (TO32, TO_BITS)],
    );
    let round64 = fixture_item(
        &package,
        &calls,
        "round_ties_even_f64",
        ROUND64,
        "round64",
        "F64",
        &[(TRUNC64, PLAIN), (ABS64, PLAIN), (TO64, TO_BITS)],
    );
    for (implementation, expected) in [
        (TO32, "{ bitcast::<F32, U32>(value) }"),
        (FROM32, "{ bitcast::<U32, F32>(value) }"),
        (TO64, "{ bitcast::<F64, U64>(value) }"),
        (FROM64, "{ bitcast::<U64, F64>(value) }"),
    ] {
        let archived: Block =
            syn::parse_str(source(&package, implementation)).map_err(crate::validation)?;
        let expected: Block = syn::parse_str(expected).map_err(crate::validation)?;
        assert_eq!(
            archived.to_token_stream().to_string(),
            expected.to_token_stream().to_string()
        );
        assert!(!calls.edges.contains_key(implementation));
    }
    let exact = source(&package, ROUND32);
    let changed = exact.replacen(
        "(integral as i32 & 1) != 0",
        "(integral as i32 & 1) == 0",
        1,
    );
    assert_ne!(changed, exact);
    let mutant: Block = syn::parse_str(&changed).map_err(crate::validation)?;
    let generated = quote! {
        type F32 = f32;
        type F64 = f64;
        mod libm {
            use super::{libm, F32, F64};
            pub(super) fn to_bits_f32(value: F32) -> u32 { value.to_bits() }
            pub(super) fn from_bits_f32(value: u32) -> F32 { f32::from_bits(value) }
            pub(super) fn to_bits_f64(value: F64) -> u64 { value.to_bits() }
            pub(super) fn from_bits_f64(value: u64) -> F64 { f64::from_bits(value) }
            #trunc32 #abs32 #trunc64 #abs64
        }
        mod rounders {
            use super::{libm, F32, F64};
            #round32 #round64
            pub(super) fn odd32(value: F32) -> F32 #mutant
        }
        use rounders::{round32, round64, odd32};
    };
    let fixture = include_str!("../../build/server/tests/fixtures/libm_archive_round_oracle.rs");
    let directory = crate::tests::private_state_directory();
    let rust_file = directory.path().join("rounders.rs");
    let executable = directory.path().join("rounders");
    fs::write(&rust_file, format!("{generated}\n{fixture}"))?;
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    for level in ["opt-level=0", "opt-level=3"] {
        let compiled = Command::new(&rustc)
            .args(["--edition=2021", "-C", "overflow-checks=yes", "-C", level])
            .arg(&rust_file)
            .arg("-o")
            .arg(&executable)
            .output()?;
        assert!(
            compiled.status.success(),
            "{}",
            String::from_utf8_lossy(&compiled.stderr)
        );
        let observed = Command::new(&executable).output()?;
        assert!(
            observed.status.success(),
            "{}",
            String::from_utf8_lossy(&observed.stderr)
        );
        assert_eq!(
            String::from_utf8_lossy(&observed.stdout),
            "F32 7438, F64 29290; six reversed-parity mutations discriminated\n"
        );
    }
    Ok(())
}
