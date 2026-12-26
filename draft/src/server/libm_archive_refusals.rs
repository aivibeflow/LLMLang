// Compare the five immutable bodies and replay the two rounder sources.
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

#[test]
fn five_archived_float_bodies_match_named_and_proof_projections() {
    let package = archive();
    let calls = PackageFloatCalls::build(&package);
    let lower = |source: &str, reader| block(&resolved(source, &calls), Tail::Function, reader);
    for (implementation, input, output, operation) in [
        (SQRT, "F16", "F16", "f16c_sqrt_through_f32_nearest_even"),
        (NARROW, "F32", "F16", "f16c_narrow_nearest_even"),
        (WIDEN, "F16", "F32", "f16c_widen"),
        (ROUND32, "F32", "F32", "exact_f32_to_i32"),
        (ROUND64, "F64", "F64", "exact_f64_to_i64"),
    ] {
        let archived = source(&package, implementation);
        let named = crate::named_catalog::round_trip(implementation, archived);
        let (parameters, result) = parse_signature(&format!("(value: {input}) -> {output}")).unwrap();
        let mut hashes = BTreeSet::new();
        for text in [archived, &named] {
            for reader in [Reader::ProofFragment, Reader::CanonicalProjection] {
                let ir = lower(text, reader).unwrap();
                let ast = llmlang_spg::canonical_ast::project_float_ir_with_calls(
                    &parameters, result.clone(), &ir, &calls.signatures,
                ).unwrap_or_else(|err| panic!("{implementation}: {err}"));
                assert!(serde_json::to_string(&ast).unwrap().contains(operation));
                hashes.insert(ast.body_hash().unwrap());
            }
        }
        assert_eq!(hashes.len(), 1);
        println!("{implementation} {hashes:?}");
    }
    for (source, input, output) in [
        ("{ value as i32 }", "F64", "I32"),
        ("{ value as i64 }", "F32", "I64"),
        (r#"{ asm_xmm_f16c("vcvtph2ps", value) }"#, "F32", "F32"),
        (r#"{ asm_xmm_f16c("vcvtps2ph", value) }"#, "F16", "F16"),
        ("{ value as i32 & 2147483648 }", "F32", "I32"),
    ] {
        let (parameters, result) = parse_signature(&format!("(value: {input}) -> {output}")).unwrap();
        for reader in [Reader::ProofFragment, Reader::CanonicalProjection] {
            let ir = lower(source, reader).unwrap();
            assert!(llmlang_spg::canonical_ast::project_float_ir(&parameters, result.clone(), &ir).is_err());
        }
    }
    for invalid in [
        r#"{ cpu_supports("avx") }"#,
        r#"{ asm_xmm_f16c("vcvtps2ph; nop", value) }"#,
        r#"{ asm_xmm_f16c("vcvtph2ps", value, value) }"#,
        "{ asm_xmm_f16c(template, value) }",
        "{ value as i16 }",
    ] {
        for reader in [Reader::ProofFragment, Reader::CanonicalProjection] {
            assert!(lower(invalid, reader).is_none());
        }
    }
    for (implementation, spelling, kind) in [(ROUND32, "as i32", "F32"), (ROUND64, "as i64", "F64")]
    {
        let archived = source(&package, implementation);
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

#[test]
fn guarded_float_asts_execute_the_selected_paths() {
    let package = archive();
    let calls = PackageFloatCalls::build(&package);
    let primitives = PrimitiveModels::new();
    for (pin, input, output, cases) in [
        (SQRT, "F16", "F16", &[
            (0x8000, 0x8000), (0x4000, 0x3da8), (0xbc00, 0x7e00),
            (0x0001, 0x0c00), (0x7c00, 0x7c00), (0x7c01, 0x7e00),
        ][..]),
        (NARROW, "F32", "F16", &[
            (0x80000000, 0x8000), (0x33000000, 0), (0x33000001, 1),
            (0x3f801000, 0x3c00), (0x3f803000, 0x3c02),
            (0x477ff000, 0x7c00), (0xff800001, 0x7e00),
        ][..]),
        (WIDEN, "F16", "F32", &[
            (0x8000, 0x80000000), (1, 0x33800000), (0x3c00, 0x3f800000),
            (0xfc00, 0xff800000), (0xfc01, 0xffc00000),
        ][..]),
    ] {
        let source = source(&package, pin);
        let (parameters, result) = parse_signature(&format!("(value: {input}) -> {output}")).unwrap();
        let body = llmlang_spg::canonical_ast::project_float_ir_with_calls(
            &parameters, result, &calls.lower(source).unwrap(), &calls.signatures,
        ).unwrap();
        let callees = calls.closure_for(source).unwrap();
        let value = |name, bits| Value::Float(FloatVal::exact(
            if name == "F16" { FloatType::F16 } else { FloatType::F32 }, Bits::Word(bits),
        ));
        for available in [true, false] {
            let environment = Evaluation {
                primitives: &primitives, float_callees: &callees, linux_x86_64_f16c: Some(available),
            };
            for &(bits, expected) in cases {
                let mut bindings = BTreeMap::from([(0, value(input, bits))]);
                let actual = run_in(&body.statements, &mut bindings, &environment);
                // The portable narrowing helper reads the bits of a computed
                // F64 NaN. The oracle intentionally refuses that observation.
                if !available && pin == NARROW && bits == 0xff800001 {
                    assert!(matches!(actual, Err(OracleError::Invalid(msg)) if msg.contains("NaN is not observable")));
                } else if !available && pin == WIDEN && bits == 0xfc01 {
                    assert_eq!(actual.unwrap(), Outcome::Returned(Value::Float(FloatVal::computed_nan(FloatType::F32))));
                } else {
                    assert_eq!(actual.unwrap(), Outcome::Returned(value(output, expected)), "{pin} {available} {bits:x}");
                }
            }
        }
    }
    for (name, ty) in [
        ("libm::round_ties_even_f32", FloatType::F32),
        ("libm::round_ties_even_f64", FloatType::F64),
    ] {
        let body = calls.project_callee(name).unwrap();
        let callees = calls.closure_for(&calls.sources[&calls.definitions[name]]).unwrap();
        let value = |x: f64| Value::Float(FloatVal::exact(ty, Bits::Word(
            if ty == FloatType::F32 { u64::from((x as f32).to_bits()) } else { x.to_bits() },
        )));
        for x in [-3.5, -2.5, -1.5, -0.5, -0.0, 0.5, 1.5, 2.5, 3.5, 1.0e30, f64::INFINITY] {
            let actual = run_with_float_callees(&body, &[value(x)], &primitives, &callees);
            if x.is_infinite() {
                // abs reads the bits of infinity minus infinity.
                assert!(matches!(actual, Err(OracleError::Invalid(msg)) if msg.contains("NaN is not observable")));
            } else {
                assert_eq!(actual.unwrap(), Outcome::Returned(value(x.round_ties_even())), "{name} {x}");
            }
        }
    }
}

/// Inline the actual callees without substituting a whole-provider model.
/// Check the domain implications separately from postconditions or a receipt.
#[test]
#[ignore = "requires Z3"]
fn guarded_float_domains_over_archived_sources() {
    use crate::floating_body::{Body, Environment, PremiseEvidence};
    use crate::floating_terms::{Formula, Kind};
    use crate::z3_solver::{Outcome as Verdict, Solver};
    use serde_json::json;
    use std::time::{Duration, Instant};

    let package = archive();
    let calls = PackageFloatCalls::build(&package);
    let mut solver = Solver::spawn().unwrap();
    for root in [SQRT, NARROW, WIDEN, ROUND32, ROUND64] {
        let mut job = json!({"functions": {}, "contracts": {}});
        let mut pending = vec![root.to_owned()];
        while let Some(pin) = pending.pop() {
            if !job["functions"][&pin].is_null() {
                continue;
            }
            let row = &package.tables["functions"][&pin];
            let syntax = resolved(source(&package, &pin), &calls);
            let ir = block(&syntax, Tail::Function, Reader::ProofFragment).unwrap();
            let mut edges = BTreeSet::new();
            collect_float_pins(&ir, &mut edges);
            for edge in edges {
                assert!(calls.edges[&pin].contains(&edge));
                pending.push(edge.0);
            }
            let contract = row["provided_contract_hash"].as_str().unwrap();
            let rules = package.tables["contract_rules"].values()
                .filter(|rule| rule["contract_hash"] == contract).collect::<Vec<_>>();
            assert!(rules.iter().all(|rule| rule["kind"] == "ensures"));
            job["contracts"][contract] = json!(rules);
            job["functions"][&pin] = json!({
                "signature": crate::float_verification::signature(&package, row).unwrap(),
                "body": ir, "provided_contract": contract,
                "arch": row["arch"], "os": row["os"],
                "simd": llmlang_spg::supports_simd(&package.manifest.language_version),
            });
        }
        let function = &job["functions"][root];
        let input = Kind::parse(function["signature"]["parameters"][0]["type"].as_str().unwrap()).unwrap();
        job["proof_scope"] = json!({"arch": function["arch"], "os": function["os"]});
        let mut formula = Formula::default();
        let inputs = Environment::from([("value".into(), formula.input(input).unwrap())]);
        let bodies = BTreeMap::new();
        let refinements = BTreeSet::new();
        let evidence = PremiseEvidence {
            bodies: &bodies, public_bodies: &bodies, refinements: &refinements,
            allow_public_contracts: false,
        };
        let deadline = Instant::now() + Duration::from_secs(120);
        let mut body = Body::new(&job, deadline, &evidence);
        let always = formula.boolean(true);
        body.evaluate(&mut formula, root, &inputs, always).unwrap();
        assert!(!body.definedness.is_empty());
        assert!(body.primitive_assumptions.is_empty() && body.preconditions.is_empty());
        for (&path, obligations) in &body.definedness {
            let safe = formula.and(&obligations.iter().copied().collect::<Vec<_>>());
            let violation = formula.not(safe);
            let query = formula.specialize_assertions(body.constraints.iter().copied().chain([path, violation]));
            assert!(matches!(solver.check(&query, &[], false, deadline).unwrap(), Verdict::Unsat(_)), "{root}");
        }
        println!("{root} checked {} reaching paths", body.definedness.len());
    }
}
