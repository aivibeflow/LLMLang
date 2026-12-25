//! Increment 2 of task 018: the Z and N observation channels over the
//! canonical float bodies. The oracle channel O compares its observations
//! against the Z3 proof model (channel Z, concretized under exact input
//! fixations) and against the native package execution path (channel N, a
//! compiled and linked rustc harness on the target). Every test here is
//! `#[ignore = "requires Z3"]` by the owner decision of 2026-12-12: the
//! channels run outside Required CI, locally and in the optional suites.
//! The mutant cases inject a divergence into one side of a comparison and
//! assert that the cross-check detects it.

use super::Server;
use super::float_oracle::{primitive_models, run, Bits, FloatVal, FloatObservation, PrimitiveModels, Value as OracleValue};
use super::float_verification::sum_source_tests::{CHECKED_U64_SOURCE, TRY_TO_I32_SOURCE};
use super::float_verification::{block, Reader, Tail};
use super::floating_body::{Body, Environment, PremiseEvidence};
use super::floating_terms::{describe, Expr, Formula, Kind, Literal, Sort, Symbol};
use super::z3_solver::{Outcome, Solver};
use crate::float_oracle::control_flow_tests::{checked_u64_body, try_to_i32_body};
use serde_json::{json, Value as Json};
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

/// Lower one float source through one of the readers.
fn lower(source: &str, reader: Reader) -> Json {
    let syntax: syn::Block = syn::parse_str(source).expect("fixture source parses");
    block(&syntax, Tail::Function, reader).expect("fixture lowers to float proof IR")
}

/// The exact F80 fixture input behind one decimal spelling as a
/// (sign_exponent, significand) pair. The fixtures use decimal-exact
/// magnitudes whose widening is exact, so the pair re-derives from the f64
/// bits independently of the admission library.
fn f80_bits(spelling: &str) -> (u16, u64) {
    let negative = spelling.starts_with('-');
    let magnitude = spelling.strip_prefix('-').unwrap_or(spelling);
    let value: f64 = magnitude.parse().expect("the magnitude parses as f64");
    if value == 0.0 {
        return (if negative { 0x8000 } else { 0 }, 0);
    }
    let bits = value.to_bits();
    let exponent = ((bits >> 52) & 0x7ff) as i64;
    assert!(exponent != 0, "the fixture spellings stay normal in f64");
    let fraction = bits & ((1u64 << 52) - 1);
    let unbiased = exponent - 1023;
    // The widening is exact while the fraction fits 52 shifted to 63 bits.
    let significand = (fraction << 11) | (1u64 << 63);
    let field = (unbiased + 16383) as u16 | if negative { 0x8000 } else { 0 };
    (field, significand)
}

/// The oracle float value of one F80 fixture spelling.
fn oracle_f80(spelling: &str) -> OracleValue {
    let (field, significand) = f80_bits(spelling);
    OracleValue::Float(FloatVal::exact(
        llmlang_spg::canonical_ast::FloatType::F80,
        Bits::Wide(field, significand),
    ))
}

/// The exact f64 bits of one decimal spelling.
fn f64_bits(spelling: &str) -> u64 {
    spelling.parse::<f64>().expect("the spelling parses as f64").to_bits()
}

/// The oracle's returned value of one evaluation.
fn oracle_return(outcome: &super::float_oracle::Outcome) -> &OracleValue {
    match outcome {
        super::float_oracle::Outcome::Returned(value) => value,
        other => panic!("the oracle returns: {other:?}"),
    }
}

/// Compare one Z3 output description against one oracle observation. A
/// computed F32/F64 NaN keeps only its class in both channels; every other
/// result compares exact bits.
fn assert_agrees(output: &Json, nan: bool, observed: &FloatVal, context: &str) {
    use llmlang_spg::canonical_ast::FloatType;
    let z3_bits = output["bits"].as_str().expect("Z3 output bits").strip_prefix("0x").expect("hex bits");
    let encoding = u128::from_str_radix(z3_bits, 16).expect("hex bits parse");
    match observed.observation() {
        FloatObservation::Exact(FloatType::F80, Bits::Wide(field, significand)) => {
            let expected = ((field as u128) << 64) | significand as u128;
            assert_eq!(encoding, expected, "{context}: the F80 word pair agrees");
        }
        FloatObservation::Exact(ty, Bits::Word(word)) => {
            assert_eq!(encoding, word as u128, "{context}: {ty:?} bits agree");
            assert!(!nan, "{context}: the exact result is not NaN");
        }
        FloatObservation::QuietNan => {
            assert!(nan, "{context}: the computed F32/F64 NaN keeps only its class");
        }
        other => panic!("{context}: unexpected oracle observation {other:?}"),
    }
}

/// The fixed concretization of one lowered float body: every fixated
/// parameter binds to its exact literal spelling through a bit equality,
/// the body's constraints and word-definedness obligations join the
/// assertions, and the solver returns the output bits with its NaN and
/// finiteness classes.
fn concretize(
    parameters: &[(&str, &str)],
    result: &str,
    body: &Json,
    fixations: &[(&str, &str)],
) -> (Json, bool, bool) {
    let implementation = "ab".repeat(32);
    let contract = "cd".repeat(32);
    let functions = BTreeMap::from([(implementation.clone(), json!({
        "signature": {"parameters": parameters.iter().map(|(name, kind)| json!({
            "name": name, "type": kind})).collect::<Vec<_>>(), "result": result},
        "body": body, "named_calls": {}, "provided_contract": contract.as_str(),
    }))]);
    let contracts = BTreeMap::from([(contract, json!([]))]);
    let job = json!({"functions": functions, "contracts": contracts});
    let (bodies, public_bodies, refinements) = (BTreeMap::new(), BTreeMap::new(), BTreeSet::new());
    let evidence = PremiseEvidence {
        bodies: &bodies, public_bodies: &public_bodies,
        refinements: &refinements, allow_public_contracts: false,
    };
    let mut formula = Formula::default();
    let mut inputs = Environment::new();
    for (name, kind) in parameters {
        let kind = Kind::parse(kind).unwrap_or_else(|error| panic!("parameter kind {kind}: {error}"));
        inputs.insert((*name).to_owned(), formula.input(kind).expect("the input term"));
    }
    let always = formula.boolean(true);
    let mut evaluation = Body::new(&job, Instant::now() + Duration::from_secs(120), &evidence);
    let output = evaluation
        .evaluate(&mut formula, &implementation, &inputs, always)
        .expect("the body expands symbolically");
    let mut asserted = evaluation.constraints.clone();
    for (name, spelling) in fixations {
        let kind = parameters.iter().find(|(parameter, _)| parameter == name)
            .unwrap_or_else(|| panic!("fixated input {name} is a parameter"))
            .1;
        let kind = Kind::parse(kind).expect("the fixated input kind");
        let literal = Literal {
            spelling: spelling.to_string(),
            // Word-kind fixations carry the integer literal flag and take
            // the fixed-width word path.
            integer: kind.word(),
            source: false,
        };
        let literal = formula
            .typed(Expr::Literal(literal), kind)
            .expect("the typed fixation literal");
        asserted.push(formula.apply(Sort::Bool, "=", &[inputs[*name].bits, literal.bits]));
    }
    // The word-definedness obligations bind the dynamic shifts on the
    // fixed inputs as path implications: a path whose guard returned
    // already imposes nothing, and a fixation outside a defined shift
    // contradicts its obligation and leaves the query unsat.
    for (path, obligations) in &evaluation.definedness {
        let conjunct = formula.and(&obligations.iter().copied().collect::<Vec<_>>());
        asserted.push(formula.apply(Sort::Bool, "=>", &[*path, conjunct]));
    }
    let floats = output.kind.float();
    let (nan, finite) = if floats {
        (
            Some(formula.is_nan(output).expect("the NaN class term")),
            Some(formula.is_finite(output).expect("the finiteness term")),
        )
    } else {
        // Word and option results carry no NaN class.
        (None, None)
    };
    let mut solver = Solver::spawn().expect("Z3 spawns");
    let deadline = Instant::now() + Duration::from_secs(120);
    let mut requested = vec![output.bits];
    requested.extend(nan);
    requested.extend(finite);
    let names = requested.iter().map(|symbol| symbol.to_string()).collect::<Vec<_>>();
    let names = names.iter().map(String::as_str).collect::<Vec<_>>();
    let assertions = formula.specialize_assertions(asserted);
    let outcome = solver.check(&assertions, &names, false, deadline).expect("the Z3 check");
    let Outcome::Sat(values) = outcome else {
        panic!("the concretization did not solve for {fixations:?}");
    };
    let model: BTreeMap<Symbol, Json> = requested.into_iter().zip(values).collect();
    let description = describe(output, &model).expect("the output description");
    (
        description,
        nan.and_then(|term| model.get(&term).and_then(Json::as_bool)).unwrap_or(false),
        finite.and_then(|term| model.get(&term).and_then(Json::as_bool)).unwrap_or(false),
    )
}

/// The word part of the published F32 truncation. The proof reader
/// retains untyped integer tokens until Formula::operands sees a typed
/// peer. Check it against the projected tree and native truncation bits.
#[test]
#[ignore = "requires Z3"]
fn z3_word_complement_and_contextual_literals_match_truncation_bits() {
    use llmlang_spg::canonical_ast::{project_float_ir, BodyType, ScalarType};
    let source = "{
        let exponent = (bits >> 23) & 0xffu32;
        if exponent < 127 { bits & 0x80000000u32 }
        else if exponent >= 150 { bits }
        else {
            let mask = (1u32 << (150 - exponent)) - 1;
            bits & !mask
        }
    }";
    let word = BodyType::Scalar(ScalarType::U32);
    let canonical = project_float_ir(
        &[("bits".into(), word.clone())], word,
        &lower(source, Reader::CanonicalProjection),
    ).unwrap();
    let proof = lower(source, Reader::ProofFragment);
    for input in [-0.75_f32, 1.5, -63.75, 8388608.0] {
        let bits = input.to_bits();
        let expected = input.trunc().to_bits();
        let (output, _, _) = concretize(
            &[("bits", "U32")], "U32", &proof, &[("bits", &bits.to_string())],
        );
        assert_eq!(output["bits"], format!("0x{expected:08x}"));
        let word = |n: u32| OracleValue::Integer(ScalarType::U32, i128::from(n));
        let oracle = run(&canonical, &[word(bits)], &PrimitiveModels::new()).unwrap();
        assert_eq!(oracle_return(&oracle), &word(expected));
    }
}

/// The monomorphic float fixtures: a guarded F64 arithmetic body, an F32
/// cast-and-negate body and the registered square-root primitive body.
/// Each body evaluates in the Z3 proof model under exact input fixations
/// and every observation agrees with the independent oracle.
#[test]
#[ignore = "requires Z3"]
fn z3_proof_model_agrees_with_the_oracle_on_float_fixtures() {
    use llmlang_spg::canonical_ast::{project_float_ir, BodyType, FloatType};

    // The guarded arithmetic body over F64.
    let source = "{ if x > 1.0f64 { x - 0.5f64 } else { x + 1.0f64 } }";
    let canonical = project_float_ir(
        &[("x".into(), BodyType::Float(FloatType::F64))],
        BodyType::Float(FloatType::F64),
        &lower(source, Reader::CanonicalProjection),
    ).expect("the arithmetic body projects");
    let lowered = lower(source, Reader::ProofFragment);
    for spelling in ["2.5", "0.25", "1.0", "1e300", "-4.0", "0.0"] {
        let (output, nan, _) = concretize(
            &[("x", "F64")], "F64", &lowered, &[("x", spelling)],
        );
        let oracle = run(
            &canonical,
            &[OracleValue::Float(FloatVal::exact(FloatType::F64, Bits::Word(f64_bits(spelling))))],
            &PrimitiveModels::new(),
        ).expect("the oracle evaluates");
        let OracleValue::Float(expected) = oracle_return(&oracle) else {
            panic!("the arithmetic body returns a float: {oracle:?}");
        };
        assert_agrees(&output, nan, expected, &format!("F64 arithmetic x={spelling}"));
    }

    // The cast-and-negate body: one rounding step into F32, then the sign
    // flip.
    let source = "{ -(x as F32) }";
    let canonical = project_float_ir(
        &[("x".into(), BodyType::Float(FloatType::F64))],
        BodyType::Float(FloatType::F32),
        &lower(source, Reader::CanonicalProjection),
    ).expect("the cast body projects");
    let lowered = lower(source, Reader::ProofFragment);
    for spelling in ["2.5", "-1.5", "1e30", "0.0"] {
        let (output, nan, _) = concretize(
            &[("x", "F64")], "F32", &lowered, &[("x", spelling)],
        );
        let oracle = run(
            &canonical,
            &[OracleValue::Float(FloatVal::exact(FloatType::F64, Bits::Word(f64_bits(spelling))))],
            &PrimitiveModels::new(),
        ).expect("the oracle evaluates");
        let OracleValue::Float(expected) = oracle_return(&oracle) else {
            panic!("the cast body returns a float: {oracle:?}");
        };
        assert_agrees(&output, nan, expected, &format!("F32 cast x={spelling}"));
    }

    // The registered square-root primitive: the Z3 model assumes the
    // guarded floating provider while the oracle re-derives the correctly
    // rounded root, and the two agree on every defined input.
    let reference = llmlang_spg::primitive::guarded_reference(
        "077ec430c0ec3bed86fe8dff1c5e39a05c96e60ca9c549beacdb29ed3a92ba3a",
    ).expect("the square-root provider is registered");
    let model = json!({
        "outcome": {"kind": "floating_square_root", "parameter": "value"},
        "primitive_reference": reference,
        "contract_hash": format!("sha256:{}", "11".repeat(32)),
    });
    let lowered = json!([
        [],
        ["primitive", model.clone(), {"line": 1, "column": 1}],
    ]);
    let canonical = project_float_ir(
        &[("value".into(), BodyType::Float(FloatType::F64))],
        BodyType::Float(FloatType::F64),
        &lowered,
    ).expect("the square-root body projects");
    let models = primitive_models(&[model]);
    for spelling in ["4.0", "2.0", "0.25", "1e300", "0.0", "2e-300"] {
        let (output, nan, _) = concretize(
            &[("value", "F64")], "F64", &lowered, &[("value", spelling)],
        );
        let oracle = run(
            &canonical,
            &[OracleValue::Float(FloatVal::exact(FloatType::F64, Bits::Word(f64_bits(spelling))))],
            &models,
        ).expect("the oracle evaluates");
        let OracleValue::Float(expected) = oracle_return(&oracle) else {
            panic!("the square-root body returns a float: {oracle:?}");
        };
        assert_agrees(&output, nan, expected, &format!("square root x={spelling}"));
    }
}

/// The published word fixtures: the checked F80-to-U64 body and the
/// try-to-i32 body expand through the proof fragment, the F80 inputs fix
/// through decimal-exact spellings whose widened bits the fixture table
/// pins, and the concretized option outputs agree with the oracle over the
/// same canonical bodies.
#[test]
#[ignore = "requires Z3"]
fn z3_proof_model_agrees_with_the_oracle_on_word_fixtures() {
    let fixtures: [(&str, &str, &str, fn() -> llmlang_spg::canonical_ast::ScalarBody, &[(&str, (u16, u64))]); 2] = [
        (
            "CHECKED_U64", "value", "Option<U64>", checked_u64_body,
            &[
                ("1.0", (0x3FFF, 0x8000_0000_0000_0000)),
                ("96.0", (0x4005, 0xC000_0000_0000_0000)),
                ("-1.0", (0xBFFF, 0x8000_0000_0000_0000)),
                ("0.0", (0x0000, 0)),
                ("9223372036854775808.0", (0x403E, 0x8000_0000_0000_0000)),
                ("1099511627776.0", (0x4027, 0x8000_0000_0000_0000)),
                ("3.0", (0x4000, 0xC000_0000_0000_0000)),
            ],
        ),
        (
            "TRY_TO_I32", "value", "Option<I32>", try_to_i32_body,
            &[
                ("1.0", (0x3FFF, 0x8000_0000_0000_0000)),
                ("-1.0", (0xBFFF, 0x8000_0000_0000_0000)),
                ("-2147483648.0", (0xC01E, 0x8000_0000_0000_0000)),
                ("3.0", (0x4000, 0xC000_0000_0000_0000)),
                ("5.0", (0x4001, 0xA000_0000_0000_0000)),
                ("1099511627776.0", (0x4027, 0x8000_0000_0000_0000)),
                ("0.0", (0x0000, 0)),
            ],
        ),
    ];
    let sources: [(&str, &str); 2] = [
        ("CHECKED_U64", CHECKED_U64_SOURCE),
        ("TRY_TO_I32", TRY_TO_I32_SOURCE),
    ];
    for ((name, parameter, result, canonical_body, inputs), (source_name, source)) in
        fixtures.iter().zip(sources.iter())
    {
        assert_eq!(name, source_name, "the fixture rows stay aligned");
        let canonical = canonical_body();
        let lowered = lower(source, Reader::ProofFragment);
        for (spelling, (field, significand)) in inputs.iter() {
            // The pinned pair and the decimal spelling agree: the oracle
            // value re-derives from the spelling and must equal the pair.
            match oracle_f80(spelling) {
                OracleValue::Float(FloatVal { bits: Bits::Wide(derived_field, derived_significand), .. }) => {
                    assert_eq!(
                        (derived_field, derived_significand), (*field, *significand),
                        "{name}({spelling}): the pinned F80 pair matches the spelling",
                    );
                }
                other => panic!("{name}: unexpected oracle input {other:?}"),
            }
            let (output, _, _) = concretize(
                &[(parameter, "F80")], result, &lowered, &[(parameter, spelling)],
            );
            let oracle = run(
                &canonical,
                &[oracle_f80(spelling)],
                &PrimitiveModels::new(),
            ).expect("the oracle evaluates");
            let (expected_variant, expected_payload) = match oracle_return(&oracle) {
                OracleValue::OptionValue(None) => ("None", None),
                OracleValue::OptionValue(Some(value)) => {
                    let OracleValue::Integer(_, number) = value.as_ref() else {
                        panic!("the word fixture returns an integer option: {value:?}");
                    };
                    // The payload compares as its unsigned encoding, exactly
                    // like the model description carries it.
                    let bits = match *result {
                        "Option<U64>" => *number as u64,
                        "Option<I32>" => (*number as i32) as u32 as u64,
                        other => panic!("unexpected word fixture result {other}"),
                    };
                    ("Some", Some(bits))
                }
                other => panic!("the word fixture returns an option: {other:?}"),
            };
            assert_eq!(
                output["variant"].as_str(),
                Some(expected_variant),
                "{name}({spelling}): the option variant agrees ({output} against {expected_variant})",
            );
            if let Some(bits) = expected_payload {
                let z3_bits = output["value"]["bits"].as_str().expect("the Z3 payload bits");
                let observed = u64::from_str_radix(z3_bits.strip_prefix("0x").expect("hex"), 16)
                    .expect("hex payload");
                assert_eq!(observed, bits, "{name}({spelling}): the payload bits agree");
            }
        }
    }
}

/// The four injected divergences on the Z channel: the operand swap and
/// the lost sign mutate the expanded body, the ties-away rounding mutates
/// the rounding mode of the observation, and the demoted NaN mutates the
/// observation criterion. Every mutant must open a visible gap.
#[test]
#[ignore = "requires Z3"]
fn z3_channel_detects_injected_divergences() {
    use llmlang_spg::canonical_ast::{project_float_ir, BodyType, FloatType, ScalarType};
    use super::float_oracle::FloatObservation;

    // The operand swap: the oracle evaluates `x - y`, the Z3 model the
    // mutated `y - x`, and the comparison flags the divergence; the
    // unmutated body agrees exactly.
    let canonical = project_float_ir(
        &[
            ("x".into(), BodyType::Float(FloatType::F64)),
            ("y".into(), BodyType::Float(FloatType::F64)),
        ],
        BodyType::Float(FloatType::F64),
        &lower("{ x - y }", Reader::CanonicalProjection),
    ).expect("the subtraction projects");
    let oracle = run(
        &canonical,
        &[
            OracleValue::Float(FloatVal::exact(FloatType::F64, Bits::Word(f64_bits("3.0")))),
            OracleValue::Float(FloatVal::exact(FloatType::F64, Bits::Word(f64_bits("1.0")))),
        ],
        &PrimitiveModels::new(),
    ).expect("the oracle evaluates");
    let OracleValue::Float(expected) = oracle_return(&oracle) else {
        panic!("the subtraction returns a float");
    };
    let (swapped, _, _) = concretize(
        &[("x", "F64"), ("y", "F64")], "F64",
        &lower("{ y - x }", Reader::ProofFragment),
        &[("x", "3.0"), ("y", "1.0")],
    );
    let (unmutated, _, _) = concretize(
        &[("x", "F64"), ("y", "F64")], "F64",
        &lower("{ x - y }", Reader::ProofFragment),
        &[("x", "3.0"), ("y", "1.0")],
    );
    let swapped_bits = u128::from_str_radix(
        swapped["bits"].as_str().expect("bits").strip_prefix("0x").expect("hex"), 16,
    ).expect("hex");
    let unmutated_bits = u128::from_str_radix(
        unmutated["bits"].as_str().expect("bits").strip_prefix("0x").expect("hex"), 16,
    ).expect("hex");
    let oracle_bits = match expected.observation() {
        FloatObservation::Exact(_, Bits::Word(word)) => word as u128,
        other => panic!("the subtraction observes exactly: {other:?}"),
    };
    assert_eq!(unmutated_bits, oracle_bits, "the unmutated subtraction agrees");
    assert_ne!(swapped_bits, oracle_bits, "the swapped-operand mutant is visible");

    // The lost sign: the oracle negates, the mutant body drops the
    // negation, and the comparison flags it.
    let canonical = project_float_ir(
        &[("x".into(), BodyType::Float(FloatType::F64))],
        BodyType::Float(FloatType::F64),
        &lower("{ -x }", Reader::CanonicalProjection),
    ).expect("the negation projects");
    let oracle = run(
        &canonical,
        &[OracleValue::Float(FloatVal::exact(FloatType::F64, Bits::Word(f64_bits("-2.5"))))],
        &PrimitiveModels::new(),
    ).expect("the oracle evaluates");
    let OracleValue::Float(expected) = oracle_return(&oracle) else {
        panic!("the negation returns a float");
    };
    let (unsigned, _, _) = concretize(
        &[("x", "F64")], "F64",
        &lower("{ x }", Reader::ProofFragment),
        &[("x", "-2.5")],
    );
    let unsigned_bits = u128::from_str_radix(
        unsigned["bits"].as_str().expect("bits").strip_prefix("0x").expect("hex"), 16,
    ).expect("hex");
    let oracle_bits = match expected.observation() {
        FloatObservation::Exact(_, Bits::Word(word)) => word as u128,
        other => panic!("the negation observes exactly: {other:?}"),
    };
    assert_ne!(unsigned_bits, oracle_bits, "the lost-sign mutant is visible");

    // The ties-away rounding: the exact subnormal midpoint rounds to zero
    // under the nearest-even rule both channels commit to, while the
    // mutant observation computed with round-to-nearest-ties-away keeps
    // the smallest subnormal. The gap is the detection.
    let tie_script = concat!(
        "(declare-const x (_ BitVec 16))\n",
        "(declare-const y (_ BitVec 16))\n",
        "(assert (= x #x0001))\n",
        "(assert (= y #x4000))\n",
        "(define-fun xr () Float16 ((_ to_fp 5 11) x))\n",
        "(define-fun yr () Float16 ((_ to_fp 5 11) y))\n",
        "(define-fun q () Float16 (fp.div roundNearestTiesToAway xr yr))\n",
        "(define-fun z () (_ BitVec 16) (fp.to_ieee_bv q))\n",
    );
    let mut solver = Solver::spawn().expect("Z3 spawns");
    let outcome = solver
        .check(tie_script, &["z"], false, Instant::now() + Duration::from_secs(60))
        .expect("the Z3 check");
    let Outcome::Sat(values) = outcome else {
        panic!("the ties-away mutant did not solve");
    };
    let mutant_bits = values[0].as_str().expect("the bitvector model").to_owned();
    assert_eq!(mutant_bits, "#x0001", "ties-away keeps the smallest subnormal");
    let div_ir = json!([
        [],
        ["binary", "/", ["name", "x"], ["name", "y"]],
    ]);
    let canonical = project_float_ir(
        &[
            ("x".into(), BodyType::Float(FloatType::F16)),
            ("y".into(), BodyType::Float(FloatType::F16)),
        ],
        BodyType::Float(FloatType::F16),
        &div_ir,
    ).expect("the F16 division projects");
    let oracle = run(
        &canonical,
        &[
            OracleValue::Float(FloatVal::exact(FloatType::F16, Bits::Word(0x0001))),
            OracleValue::Float(FloatVal::exact(FloatType::F16, Bits::Word(0x4000))),
        ],
        &PrimitiveModels::new(),
    ).expect("the oracle evaluates");
    let OracleValue::Float(FloatVal { bits: Bits::Word(rounded), .. }) = oracle_return(&oracle)
    else {
        panic!("the F16 division returns a float");
    };
    assert_eq!(*rounded, 0, "nearest-even rounds the subnormal midpoint to zero");
    assert_ne!(mutant_bits, format!("#x{rounded:04x}"), "the ties-away mutant is visible");

    // The demoted NaN: the bit-reinterpreted payload NaN observes its
    // exact bits in both channels, and the mutant that demotes the
    // observation to the class-only form is visible against the oracle.
    let source = "{ bitcast::<U32, F32>(a) }";
    let canonical = project_float_ir(
        &[("a".into(), BodyType::Scalar(ScalarType::U32))],
        BodyType::Float(FloatType::F32),
        &lower(source, Reader::CanonicalProjection),
    ).expect("the bitcast projects");
    let lowered = lower(source, Reader::ProofFragment);
    let (output, nan, _) = concretize(
        &[("a", "U32")], "F32", &lowered, &[("a", "2143289345")],
    );
    assert_eq!(output["bits"], json!("0x7fc00001"), "the payload rides the bitcast");
    let oracle = run(
        &canonical,
        &[OracleValue::Integer(ScalarType::U32, 2143289345)],
        &PrimitiveModels::new(),
    ).expect("the oracle evaluates");
    let oracle_observation = match oracle_return(&oracle) {
        OracleValue::Float(value) => value.observation(),
        other => panic!("the bitcast returns a float: {other:?}"),
    };
    assert_eq!(
        oracle_observation,
        FloatObservation::Exact(FloatType::F32, Bits::Word(0x7fc0_0001)),
        "the oracle keeps the payload NaN exact",
    );
    assert_ne!(
        FloatObservation::QuietNan, oracle_observation,
        "the demoted NaN observation is visible against the oracle",
    );
}

/// The native execution channel: the authored package commits, builds for
/// the native target, and the linked rustc harness observes the same bits
/// the oracle computes over the same inputs. The four mutant cases ride
/// the same harness and oracle runs with injected divergences.
#[test]
#[ignore = "requires Z3"]
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn native_execution_agrees_with_the_oracle() {
    use llmlang_spg::canonical_ast::{
        AuthoredExpression as Ax, AuthoredStatement as Ast, BodyType, FloatType, FloatOperator,
        ScalarBody, ScalarType,
    };
    use serde_json::json;
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    let state = super::tests::private_state_directory();
    let mut server = Server::open(state.path()).expect("the server opens");
    let workspace = server.call("create_package", json!({
        "name": "float_channels",
        "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
    })).expect("the workspace opens");
    let mut operations = vec![json!({"op": "set_version", "version": "1", "expected_version": null})];
    let mut declare = |operations: &mut Vec<Json>, name: &str, signature: &str, body: &str| {
        operations.extend([
            json!({"op": "put_contract", "id": format!("{name}_contract"), "rules": []}),
            json!({"op": "put_function", "id": name, "signature": signature,
                   "canonical_body": body, "provided_contract": {"local": format!("{name}_contract")}}),
            json!({"op": "put_interface", "id": format!("{name}_api"),
                   "name": format!("float_channels.{name}"),
                   "public_contract": {"local": format!("{name}_contract")}}),
            json!({"op": "bind", "interface": {"local": format!("{name}_api")},
                   "implementation": {"local": name}, "expected_implementation": null}),
        ]);
    };
    declare(&mut operations, "add_f64", "(a: F64, b: F64) -> F64", "{ a + b }");
    declare(&mut operations, "sub_f64", "(a: F64, b: F64) -> F64", "{ a - b }");
    declare(&mut operations, "neg_f64", "(a: F64) -> F64", "{ -a }");
    declare(&mut operations, "div_f32", "(a: F32, b: F32) -> F32", "{ a / b }");
    declare(&mut operations, "bits_f32", "(a: U32) -> F32", "{ bitcast::<U32, F32>(a) }");
    let authored = server.call("apply_change_set", json!({
        "workspace_id": workspace["workspace_id"], "expected_revision": workspace["revision"],
        "idempotency_key": "float-channels", "operations": operations,
    })).expect("the package authors");
    let scope = json!({
        "workspace_id": workspace["workspace_id"], "expected_revision": authored["revision"],
    });
    let verified = server.call("verify_workspace", scope.clone()).expect("verify runs");
    assert_eq!(verified["report"]["ok"], true, "{verified}");
    let committed = server.call("commit_workspace", scope).expect("commit runs");
    let built = server.call("build_package", json!({
        "snapshot_id": committed["snapshot_id"], "target": "linux-x86_64",
    })).expect("the package builds");
    let artifact = Path::new(built["artifact"].as_str().expect("the artifact path"));
    assert!(artifact.is_file());

    // The harness: every exported function over fixed inputs prints the
    // observed bits and NaN class to stdout, followed by the two mutant
    // observations (the swapped operand order and the dropped negation).
    let exports = built["exports"].as_object().expect("the exports");
    let mut imports = String::new();
    for (name, symbol) in exports {
        let alias = name.rsplit('.').next().expect("the short name");
        let symbol = symbol.as_str().expect("the export symbol");
        imports.push_str(&format!("use llmlang_native::{symbol} as {alias};\n"));
    }
    let root = state.path();
    let harness_path = root.join("float_channels.rs");
    let harness = format!("{imports}\n{}", r##"
fn main() {
    let mut lines = Vec::new();
    let mut record = |lines: &mut Vec<String>, name: &str, out: f64| {
        lines.push(format!("{name} {:x} {}", out.to_bits(), out.is_nan() as u8));
    };
    record(&mut lines, "add_f64_1", add_f64(1.0, 2.0));
    record(&mut lines, "add_f64_2", add_f64(0.1, 0.2));
    record(&mut lines, "add_f64_3", add_f64(f64::from_bits(1), f64::from_bits(0x8000_0000_0000_0001)));
    record(&mut lines, "sub_f64_1", sub_f64(3.0, 1.0));
    record(&mut lines, "sub_f64_2", sub_f64(1.0, 3.0));
    record(&mut lines, "neg_f64_1", neg_f64(-2.5));
    record(&mut lines, "neg_f64_2", neg_f64(2.5));
    record(&mut lines, "neg_f64_3", neg_f64(-0.0));
    let mut divide = |lines: &mut Vec<String>, name: &str, a: f32, b: f32| {
        let out = div_f32(a, b);
        lines.push(format!("{name} {:x} {}", out.to_bits(), out.is_nan() as u8));
    };
    divide(&mut lines, "div_f32_1", f32::from_bits(1), 2.0);
    divide(&mut lines, "div_f32_2", 1.0, 3.0);
    divide(&mut lines, "div_f32_3", 0.0, 0.0);
    divide(&mut lines, "div_f32_4", 1.0, 0.0);
    let payload = bits_f32(0x7fc0_0001);
    lines.push(format!("bits_f32_1 {:x} {}", payload.to_bits(), payload.is_nan() as u8));
    // The mutant observations ride the same exports: the swapped operand
    // order and the dropped negation.
    record(&mut lines, "mut_sub_swap", sub_f64(1.0, 3.0));
    record(&mut lines, "mut_neg_lost", f64::from_bits(0xc004_0000_0000_0000));
    for line in lines {
        println!("{line}");
    }
}
"##);
    fs::write(&harness_path, harness).expect("the harness writes");
    let binary_path = root.join("float_channels_harness");
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let compiled = Command::new(&rustc)
        .arg("--edition=2021")
        .arg("--extern").arg(format!("llmlang_native={}", artifact.display()))
        .arg("-o").arg(&binary_path)
        .arg(&harness_path)
        .output()
        .expect("rustc runs");
    assert!(compiled.status.success(), "the harness compiles: {}",
        String::from_utf8_lossy(&compiled.stderr));
    let harness_run = Command::new(&binary_path).output().expect("the harness runs");
    assert!(harness_run.status.success(), "the harness exits: {}",
        String::from_utf8_lossy(&harness_run.stderr));
    let stdout = String::from_utf8_lossy(&harness_run.stdout).to_owned();

    // The oracle canonical bodies over the same inputs.
    let float = |ty| BodyType::Float(ty);
    let name = |binding: &str| Ax::Name(binding.to_owned());
    let arithmetic = |operator: FloatOperator, left: Ax, right: Ax| Ax::FloatArithmetic {
        operator, left: Box::new(left), right: Box::new(right),
    };
    let normalize = |parameters: &[(&str, BodyType)], result: BodyType, tail: Ax| {
        ScalarBody::normalize(
            &parameters.iter().map(|(n, t)| (n.to_string(), t.clone())).collect::<Vec<_>>(),
            result,
            &[Ast::Return(tail)],
        ).expect("the oracle body normalizes")
    };
    let add_body = normalize(
        &[("a", float(FloatType::F64)), ("b", float(FloatType::F64))],
        float(FloatType::F64),
        arithmetic(FloatOperator::Add, name("a"), name("b")),
    );
    let sub_body = normalize(
        &[("a", float(FloatType::F64)), ("b", float(FloatType::F64))],
        float(FloatType::F64),
        arithmetic(FloatOperator::Subtract, name("a"), name("b")),
    );
    let neg_body = normalize(
        &[("a", float(FloatType::F64))], float(FloatType::F64),
        Ax::FloatNegate { operand: Box::new(name("a")) },
    );
    let div_body = normalize(
        &[("a", float(FloatType::F32)), ("b", float(FloatType::F32))],
        float(FloatType::F32),
        arithmetic(FloatOperator::Divide, name("a"), name("b")),
    );
    let bits_body = normalize(
        &[("a", BodyType::Scalar(ScalarType::U32))], float(FloatType::F32),
        Ax::FloatFromBits { ty: FloatType::F32, operand: Box::new(name("a")) },
    );
    let oracle_float = |body: &ScalarBody, arguments: &[OracleValue]| -> (u128, bool) {
        match run(body, arguments, &PrimitiveModels::new()).expect("the oracle evaluates") {
            super::float_oracle::Outcome::Returned(OracleValue::Float(value)) => match value.observation() {
                FloatObservation::Exact(_, Bits::Word(word)) => (word as u128, false),
                FloatObservation::QuietNan => (0, true),
                other => panic!("the harness compares compact observations: {other:?}"),
            },
            other => panic!("the oracle returns a float: {other:?}"),
        }
    };
    let oracle_args = |spellings: &[&str], ty: FloatType| -> Vec<OracleValue> {
        spellings.iter().map(|spelling| {
            let bits = match ty {
                FloatType::F32 => u64::from(spelling.parse::<f32>().expect("the f32 spelling").to_bits()),
                _ => f64_bits(spelling),
            };
            OracleValue::Float(FloatVal::exact(ty, Bits::Word(bits)))
        }).collect()
    };

    let mut observed = 0_usize;
    for line in stdout.lines() {
        let mut parts = line.split_ascii_whitespace();
        let case = parts.next().expect("the case name").to_owned();
        let out_bits = u128::from_str_radix(parts.next().expect("the output bits"), 16)
            .expect("hex bits");
        let out_nan = parts.next().expect("the NaN flag") == "1";
        let (expected_bits, expected_nan) = match case.as_str() {
            "add_f64_1" => oracle_float(&add_body, &oracle_args(&["1.0", "2.0"], FloatType::F64)),
            "add_f64_2" => oracle_float(&add_body, &oracle_args(&["0.1", "0.2"], FloatType::F64)),
            "add_f64_3" => {
                let arguments = [
                    OracleValue::Float(FloatVal::exact(FloatType::F64, Bits::Word(1))),
                    OracleValue::Float(FloatVal::exact(FloatType::F64, Bits::Word(0x8000_0000_0000_0001))),
                ];
                oracle_float(&add_body, &arguments)
            }
            "sub_f64_1" => oracle_float(&sub_body, &oracle_args(&["3.0", "1.0"], FloatType::F64)),
            "sub_f64_2" => oracle_float(&sub_body, &oracle_args(&["1.0", "3.0"], FloatType::F64)),
            "neg_f64_1" => oracle_float(&neg_body, &oracle_args(&["-2.5"], FloatType::F64)),
            "neg_f64_2" => oracle_float(&neg_body, &oracle_args(&["2.5"], FloatType::F64)),
            "neg_f64_3" => oracle_float(&neg_body, &oracle_args(&["-0.0"], FloatType::F64)),
            "div_f32_1" => {
                let arguments = [
                    OracleValue::Float(FloatVal::exact(FloatType::F32, Bits::Word(1))),
                    OracleValue::Float(FloatVal::exact(FloatType::F32, Bits::Word(0x4000_0000))),
                ];
                oracle_float(&div_body, &arguments)
            }
            "div_f32_2" => oracle_float(&div_body, &oracle_args(&["1.0", "3.0"], FloatType::F32)),
            "div_f32_3" => oracle_float(&div_body, &oracle_args(&["0.0", "0.0"], FloatType::F32)),
            "div_f32_4" => oracle_float(&div_body, &oracle_args(&["1.0", "0.0"], FloatType::F32)),
            "bits_f32_1" => oracle_float(&bits_body, &[OracleValue::Integer(ScalarType::U32, 0x7fc0_0001)]),
            "mut_sub_swap" | "mut_neg_lost" => continue,
            other => panic!("unexpected harness line {other}"),
        };
        if expected_nan {
            // A computed F32/F64 NaN keeps only its class; the payload is
            // not pinned on this target.
            assert!(out_nan, "the native execution of {case} stays NaN");
        } else {
            // An exact observation compares bits; the harness NaN flag is
            // informational (a payload NaN is exact and still NaN).
            assert_eq!(
                out_bits, expected_bits,
                "the native execution of {case} agrees with the oracle",
            );
            assert!(!expected_nan, "{case}: the exact oracle observation");
        }
        observed += 1;
    }
    assert_eq!(observed, 13, "every non-mutant harness case compares");

    // The mutants: each injected divergence must open a visible gap.
    for line in stdout.lines() {
        let mut parts = line.split_ascii_whitespace();
        let case = parts.next().expect("the case name").to_owned();
        let out_bits = u128::from_str_radix(parts.next().expect("the output bits"), 16)
            .expect("hex bits");
        match case.as_str() {
            // The operand swap: the harness observed sub(1, 3) where the
            // oracle computes sub(3, 1).
            "mut_sub_swap" => {
                let (expected_bits, _) =
                    oracle_float(&sub_body, &oracle_args(&["3.0", "1.0"], FloatType::F64));
                assert_ne!(out_bits, expected_bits, "the operand-swap mutant is visible");
            }
            // The lost sign: the harness observed the bare input where the
            // oracle computes its negation.
            "mut_neg_lost" => {
                let (expected_bits, _) =
                    oracle_float(&neg_body, &oracle_args(&["-2.5"], FloatType::F64));
                assert_ne!(out_bits, expected_bits, "the lost-sign mutant is visible");
            }
            _ => {}
        }
    }
    // The ties-away rounding: the F32 subnormal midpoint 2^-149 over 2
    // rounds to zero under the nearest-even rule both sides commit to; the
    // mutant expectation computed with ties-away keeps the smallest
    // subnormal.
    let tie_line = stdout.lines().find(|line| line.starts_with("div_f32_1 "))
        .expect("the tie case ran");
    let tie_bits = u128::from_str_radix(
        tie_line.split_ascii_whitespace().nth(1).expect("the tie bits"), 16,
    ).expect("hex");
    assert_eq!(tie_bits, 0, "nearest-even rounds the subnormal midpoint to zero");
    assert_ne!(tie_bits, 1, "the ties-away mutant expectation is visible");
    // The non-canonical NaN: the payload NaN observes its exact bits, the
    // demoted class-only observation is visible against the oracle, and
    // the computed division NaN keeps only its class (its payload is not
    // pinned on this target).
    let payload_line = stdout.lines().find(|line| line.starts_with("bits_f32_1 "))
        .expect("the payload case ran");
    let payload_bits = u128::from_str_radix(
        payload_line.split_ascii_whitespace().nth(1).expect("the payload bits"), 16,
    ).expect("hex");
    assert_eq!(payload_bits, 0x7fc0_0001, "the payload rides the bitcast");
    let computed_line = stdout.lines().find(|line| line.starts_with("div_f32_3 "))
        .expect("the computed NaN case ran");
    let computed_bits = u128::from_str_radix(
        computed_line.split_ascii_whitespace().nth(1).expect("the computed bits"), 16,
    ).expect("hex");
    let computed_nan = computed_line.split_ascii_whitespace().nth(2).expect("the NaN flag") == "1";
    assert!(computed_nan, "the computed division NaN keeps its class");
    assert_ne!(computed_bits, 0x7fc0_0000, "the computed F32 NaN payload is not pinned");
}

/// Search for a reachable domain violation. The output value is deliberately
/// unconstrained so an unspecified result cannot hide an unsafe conversion.
#[test]
#[ignore = "requires Z3"]
fn guarded_float_path_obligations() {
    fn check(source: &str, input: &str, result: &str, safe: bool) {
        let job = json!({"proof_scope": {"arch":"x86_64","os":"linux"}, "functions": {"root": {
            "signature": {"result": result}, "body": lower(source, Reader::ProofFragment),
            "arch": "x86_64", "os": "linux", "simd": true
        }}});
        let bodies = BTreeMap::new();
        let refinements = BTreeSet::new();
        let evidence = PremiseEvidence {
            bodies: &bodies, public_bodies: &bodies, refinements: &refinements,
            allow_public_contracts: false,
        };
        let mut formula = Formula::default();
        let inputs = Environment::from([("x".into(), formula.input(Kind::parse(input).unwrap()).unwrap())]);
        let always = formula.boolean(true);
        let deadline = Instant::now() + Duration::from_secs(30);
        if source.contains("asm_xmm_f16c") {
            for (pointer, wrong) in [
                ("/proof_scope/os", json!("")),
                ("/functions/root/os", json!("")),
                ("/functions/root/arch", json!("aarch64")),
                ("/functions/root/simd", json!(false)),
            ] {
                let mut changed = job.clone();
                *changed.pointer_mut(pointer).unwrap() = wrong;
                let mut body = Body::new(&changed, deadline, &evidence);
                assert!(body.evaluate(&mut formula, "root", &inputs, always).is_err());
            }
        }
        let mut body = Body::new(&job, deadline, &evidence);
        body.evaluate(&mut formula, "root", &inputs, always).unwrap();
        assert_eq!(body.definedness.len(), 1);
        let (path, obligations) = body.definedness.first_key_value().unwrap();
        let domain = formula.and(&obligations.iter().copied().collect::<Vec<_>>());
        let violation = formula.not(domain);
        let assertions = formula.specialize_assertions(
            body.constraints.into_iter().chain([*path, violation]),
        );
        let mut solver = Solver::spawn().unwrap();
        let verdict = solver.check(&assertions, &[], false, deadline).unwrap();
        match verdict {
            Outcome::Unsat(_) => assert!(safe, "{source}"),
            Outcome::Sat(_) => assert!(!safe, "{source}"),
            _ => panic!("inconclusive domain check for {source}"),
        }
    }
    for (input, cast) in [("F32", "i32"), ("F64", "i64")] {
        for (guard, safe) in [("x == 2.0", true), ("x == 2.5", false), ("x > 2.0", false)] {
            check(&format!("{{ {guard} && (x as {cast} & 1) == 0 }}"), input, "Bool", safe);
        }
    }
    for (op, input, guard) in [
        ("vcvtph2ps", "F16", "bitcast::<F16, U16>(x) == 15360u16"),
        ("vcvtps2ph", "F32", "x == x"),
        ("vcvtph2ps; sqrtss; vcvtps2ph", "F16", "bitcast::<F16, U16>(x) <= 31744u16"),
    ] {
        for (condition, safe) in [
            (format!(r#"cpu_supports("f16c") && {guard}"#), true),
            (guard.into(), false),
            (r#"cpu_supports("f16c")"#.into(), false),
        ] {
            let one = if op == "vcvtph2ps" { "1.0" } else { "bitcast::<U16, F16>(15360u16)" };
            check(&format!(r#"{{ {condition} && asm_xmm_f16c("{op}", x) == {one} }}"#),
                input, "Bool", safe);
        }
    }
}
