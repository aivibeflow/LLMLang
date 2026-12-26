//! The independent bit-exact float evaluation oracle over the canonical AST
//! (task 018, increment 1). The oracle exists for the equivalence test
//! suite only and never runs in production: it re-derives, from the
//! documented semantics alone (lang.md, ADR-043, ADR-047), the value
//! domain, the rational round-to-nearest-even engine and the evaluation of
//! every float-reader canonical node. It shares no arithmetic code with
//! `float_literal` or `float_conversion`; the bit containers are the only
//! reused shapes.
//!
//! Observations follow the lang.md criterion. F32/F64 NaN payloads are
//! implementation-defined, so a computed NaN in those formats carries only
//! its NaN class with computed-versus-through-bits provenance, while F16,
//! the FP8 formats and F80 pin the positive canonical quiet NaN and keep
//! exact bits. Signed zeros stay signed. The evaluator tracks a branch,
//! match-arm and temporary-join coverage trace so the control-flow fixtures
//! can assert that every admitted path was exercised.

use llmlang_spg::canonical_ast::{
    BodyType, CheckedArithmetic, Comparison, ConversionMode, Expression, FloatLiteralBits, FloatOperator,
    FloatType, F80ConversionMode, MatchArm, Pattern, Place, ScalarError, ScalarType, Statement, WordType,
};
use num_bigint::{BigInt, Sign};
use std::cmp::Ordering;
use std::collections::BTreeMap;

/// Unwrap one evaluation flow into its value; exits and failures
/// propagate to the enclosing statement exactly like the canonical
/// evaluation order requires.
macro_rules! value_of {
    ($flow:expr) => {
        match $flow {
            Flow::Normal(value) => value,
            other => return Ok(other),
        }
    };
}

// ---------------------------------------------------------------------------
// Exact rational core
// ---------------------------------------------------------------------------

/// An exact rational with a positive denominator. The oracle's arithmetic
/// engine: every float operation decodes to an exact magnitude, combines
/// magnitudes exactly and rounds once.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Rational {
    numerator: BigInt,
    denominator: BigInt,
}

impl Rational {
    fn zero() -> Self {
        Self { numerator: BigInt::from(0), denominator: BigInt::from(1) }
    }

    fn new(numerator: BigInt, denominator: BigInt) -> Self {
        assert!(denominator > BigInt::from(0), "the oracle keeps denominators positive");
        let mut value = Self { numerator, denominator };
        value.normalize();
        value
    }

    fn negated(&self) -> Self {
        Rational::new(-&self.numerator, self.denominator.clone())
    }

    /// Reduce the fraction; the sign lives in the numerator.
    fn normalize(&mut self) {
        if self.denominator > BigInt::from(1) {
            let mut rest = self.magnitude_abs();
            let mut divisor = self.denominator.clone();
            while divisor > BigInt::from(0) {
                let next = &rest % &divisor;
                rest = std::mem::replace(&mut divisor, next);
            }
            if rest > BigInt::from(1) {
                self.numerator /= &rest;
                self.denominator /= &rest;
            }
        }
    }

    fn magnitude_abs(&self) -> BigInt {
        match self.numerator.sign() {
            Sign::Minus => -&self.numerator,
            _ => self.numerator.clone(),
        }
    }

    fn is_zero(&self) -> bool {
        self.numerator == BigInt::from(0)
    }

    fn negative(&self) -> bool {
        self.numerator.sign() == Sign::Minus
    }

    fn add(&self, other: &Self) -> Self {
        Rational::new(
            &self.numerator * &other.denominator + &other.numerator * &self.denominator,
            &self.denominator * &other.denominator,
        )
    }

    fn subtract(&self, other: &Self) -> Self {
        Rational::new(
            &self.numerator * &other.denominator - &other.numerator * &self.denominator,
            &self.denominator * &other.denominator,
        )
    }

    fn multiply(&self, other: &Self) -> Self {
        Rational::new(&self.numerator * &other.numerator, &self.denominator * &other.denominator)
    }

    /// Exact division; `None` on a zero divisor for the caller to classify.
    fn divide(&self, other: &Self) -> Option<Self> {
        if other.is_zero() {
            return None;
        }
        let numerator = &self.numerator * &other.denominator;
        let denominator = &self.denominator * &other.numerator;
        if denominator < BigInt::from(0) {
            Some(Rational::new(-numerator, -denominator))
        } else {
            Some(Rational::new(numerator, denominator))
        }
    }

    fn compare(&self, other: &Self) -> Ordering {
        (&self.numerator * &other.denominator).cmp(&(&other.numerator * &self.denominator))
    }
}

// ---------------------------------------------------------------------------
// Formats and rounding
// ---------------------------------------------------------------------------

/// The independent format table: exponent and fraction widths, the normal
/// exponent range, and the overflow rule.
struct Format {
    exponent_bits: u32,
    precision: u32,
    min_exponent: i64,
    max_exponent: i64,
    bias: i64,
    /// F8E4M3FN has no infinities: overflow lands on the canonical NaN.
    overflow_nan: bool,
}

fn format_of(ty: FloatType) -> Format {
    match ty {
        FloatType::F16 => Format { exponent_bits: 5, precision: 11, min_exponent: -14, max_exponent: 15, bias: 15, overflow_nan: false },
        FloatType::F32 => Format { exponent_bits: 8, precision: 24, min_exponent: -126, max_exponent: 127, bias: 127, overflow_nan: false },
        FloatType::F64 => Format { exponent_bits: 11, precision: 53, min_exponent: -1022, max_exponent: 1023, bias: 1023, overflow_nan: false },
        FloatType::F80 => Format { exponent_bits: 15, precision: 64, min_exponent: -16382, max_exponent: 16383, bias: 16383, overflow_nan: false },
        FloatType::F8E4M3FN => Format { exponent_bits: 4, precision: 4, min_exponent: -6, max_exponent: 8, bias: 7, overflow_nan: true },
        FloatType::F8E5M2 => Format { exponent_bits: 5, precision: 3, min_exponent: -14, max_exponent: 15, bias: 15, overflow_nan: false },
    }
}

fn total_bits(ty: FloatType) -> u32 {
    1 + format_of(ty).exponent_bits + format_of(ty).precision - 1
}

/// The positive canonical quiet NaN of each format.
fn canonical_nan(ty: FloatType) -> Bits {
    match ty {
        FloatType::F16 => Bits::Word(0x7e00),
        FloatType::F32 => Bits::Word(0x7fc0_0000),
        FloatType::F64 => Bits::Word(0x7ff8_0000_0000_0000),
        FloatType::F80 => Bits::Wide(0x7fff, 0xc000_0000_0000_0000),
        FloatType::F8E4M3FN => Bits::Word(0x7f),
        FloatType::F8E5M2 => Bits::Word(0x7e),
    }
}

fn positive_infinity(ty: FloatType) -> Bits {
    match ty {
        FloatType::F80 => Bits::Wide(0x7fff, 1 << 63),
        other => {
            let format = format_of(other);
            Bits::Word(((1u64 << format.exponent_bits) - 1) << (format.precision - 1))
        }
    }
}

fn zero_bits(ty: FloatType) -> Bits {
    if ty == FloatType::F80 {
        Bits::Wide(0, 0)
    } else {
        Bits::Word(0)
    }
}

/// The independent result of exact rounding: an unbiased exponent with an
/// including-leading-bit significand, an infinity, or the canonical NaN.
enum Rounded {
    Value(i64, BigInt),
    Infinity,
    CanonicalNan,
}

/// Round one positive exact magnitude to a format's grid with
/// round-to-nearest, ties-to-even, gradual underflow and the format's
/// overflow rule. This is an independent re-derivation; no
/// `float_literal` code participates.
fn round_nearest_even(format: &Format, magnitude: &Rational) -> Rounded {
    if magnitude.is_zero() {
        return Rounded::Value(0, BigInt::from(0));
    }
    let numerator = magnitude.magnitude_abs();
    let denominator = magnitude.denominator.clone();
    // Floor of log2 of the magnitude: a bit-length estimate plus one
    // correction step against exact powers of two.
    let mut exponent = numerator.bits() as i64 - denominator.bits() as i64;
    let below_power = if exponent >= 0 {
        numerator.clone() < (denominator.clone() << exponent as usize)
    } else {
        (numerator.clone() << (-exponent) as usize) < denominator
    };
    exponent -= i64::from(below_power);
    if exponent > format.max_exponent {
        return overflow_of(format);
    }
    // A subnormal shares the smallest normal grid spacing.
    let exponent = exponent.max(format.min_exponent);
    let shift = i64::from(format.precision - 1) - exponent;
    let (scaled, divisor) = if shift >= 0 {
        (numerator << shift as usize, denominator)
    } else {
        (numerator, denominator << (-shift) as usize)
    };
    let mut significand = &scaled / &divisor;
    let remainder = &scaled % &divisor;
    // Ties-to-even: round up on a strict remainder or on an exact tie
    // against an odd significand.
    if (&remainder << 1usize) > divisor
        || (&remainder << 1usize) == divisor && significand.bit(0u64)
    {
        significand += 1;
    }
    let mut exponent = exponent;
    if significand.bits() > u64::from(format.precision) {
        significand >>= 1usize;
        exponent += 1;
    }
    if exponent > format.max_exponent {
        return overflow_of(format);
    }
    // F8E4M3FN has no infinity: the top encoding of the maximum exponent is
    // the reserved NaN slot, so rounding onto it produces NaN while exactly
    // 464 rounds to 448 through the tie rule above.
    if format.overflow_nan
        && exponent == format.max_exponent
        && significand == (BigInt::from(1) << format.precision) - 1
    {
        return Rounded::CanonicalNan;
    }
    Rounded::Value(exponent, significand)
}

fn overflow_of(format: &Format) -> Rounded {
    if format.overflow_nan {
        Rounded::CanonicalNan
    } else {
        Rounded::Infinity
    }
}

/// Encode a rounded positive magnitude with its sign into canonical bits.
/// `reject_f80_overflow` models the cast-into-F80 rule: arithmetic overflow
/// stays IEEE infinity while a cast whose magnitude leaves the F80 finite
/// range is outside defined semantics.
fn encode_rounded(ty: FloatType, rounded: Rounded, negative: bool, reject_f80_overflow: bool) -> Result<Bits, OracleError> {
    let (exponent, significand) = match rounded {
        Rounded::Value(exponent, significand) => (exponent, significand),
        Rounded::Infinity => return Ok(set_sign_bits(ty, positive_infinity(ty), negative)),
        Rounded::CanonicalNan => return Ok(canonical_nan(ty)),
    };
    let format = format_of(ty);
    let exponent_field = if significand < (BigInt::from(1) << (format.precision - 1)) {
        // Subnormal: the biased exponent field stays zero.
        0_i64
    } else {
        exponent + format.bias
    };
    if exponent_field >= (1_i64 << format.exponent_bits) {
        // Overflow past the finite range.
        if ty == FloatType::F80 && reject_f80_overflow {
            return Err(OracleError::Invalid("an F80 cast overflowed the finite range".to_owned()));
        }
        let bits = if format.overflow_nan { canonical_nan(ty) } else { positive_infinity(ty) };
        return Ok(set_sign_bits(ty, bits, negative));
    }
    let fraction = if exponent_field == 0 {
        significand
    } else {
        // F80 keeps the explicit integer bit: its significand word is the
        // full rounded significand, never the fraction without it.
        if ty == FloatType::F80 {
            significand.clone()
        } else {
            &significand - (BigInt::from(1) << (format.precision - 1))
        }
    };
    if ty == FloatType::F80 {
        return Ok(Bits::Wide(
            exponent_field as u16 | if negative { 0x8000 } else { 0 },
            u64::try_from(fraction.magnitude()).expect("an F80 significand fits u64"),
        ));
    }
    let sign = if negative { 1u64 << (total_bits(ty) - 1) } else { 0 };
    let fraction_word = u64::try_from(fraction.magnitude()).expect("a rounded fraction fits its format");
    Ok(Bits::Word(sign | ((exponent_field as u64) << (format.precision - 1)) | fraction_word))
}

/// Set the sign bit on canonical bits whose sign bit is clear.
fn set_sign_bits(ty: FloatType, bits: Bits, negative: bool) -> Bits {
    if !negative {
        return bits;
    }
    match ty {
        FloatType::F80 => {
            let Bits::Wide(field, significand) = bits else { panic!("F80 values carry the word pair") };
            Bits::Wide(field | 0x8000, significand)
        }
        other => {
            let Bits::Word(word) = bits else { panic!("compact formats carry one word") };
            Bits::Word(word | 1 << (total_bits(other) - 1))
        }
    }
}

// ---------------------------------------------------------------------------
// Float values and observations
// ---------------------------------------------------------------------------

/// Canonical bit pattern of one float value. Compact formats keep one word;
/// F80 keeps its canonical word pair.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Bits {
    Word(u64),
    Wide(u16, u64),
}

/// One float value in the oracle domain: its format, canonical bits and the
/// NaN payload observability. `nan_payload_unobserved` is set only for
/// computed NaNs in F32/F64, whose payload is implementation-defined; every
/// other value carries exact bits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FloatVal {
    pub ty: FloatType,
    pub bits: Bits,
    pub nan_payload_unobserved: bool,
}

impl FloatVal {
    pub(crate) fn exact(ty: FloatType, bits: Bits) -> Self {
        Self { ty, bits, nan_payload_unobserved: false }
    }

    /// A computed NaN: the canonical bits are committed for subsequent
    /// exact operations, the payload is flagged unobserved in F32/F64.
    fn computed_nan(ty: FloatType) -> Self {
        Self {
            ty,
            bits: canonical_nan(ty),
            nan_payload_unobserved: matches!(ty, FloatType::F32 | FloatType::F64),
        }
    }

    /// The observation channel: exact bits when they are meaningful, the
    /// quiet-NaN class when only NaN-ness is observable.
    pub(crate) fn observation(&self) -> FloatObservation {
        if self.nan_payload_unobserved {
            FloatObservation::QuietNan
        } else {
            FloatObservation::Exact(self.ty, self.bits.clone())
        }
    }
}

/// The observable projection of one float result across channels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum FloatObservation {
    /// The exact canonical bit pattern is observable.
    Exact(FloatType, Bits),
    /// Only "is NaN" is observable (a computed F32/F64 NaN).
    QuietNan,
}

/// Decoded value class with its sign: the exact classification shared by
/// arithmetic, comparisons and conversions.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Class {
    Zero,
    Finite(i64, BigInt),
    Infinity,
    NotNumber,
}

/// Whether an F80 word pair satisfies the integer-bit rule: the leading
/// integer bit is set exactly when the biased exponent is nonzero.
fn f80_words_canonical(sign_exponent: u16, significand: u64) -> bool {
    let integer_bit = 1u64 << 63;
    ((sign_exponent & 0x7fff) != 0) == (significand & integer_bit != 0)
}

/// Decode canonical bits into a class and sign. The caller keeps every
/// word pair canonical (the integer-bit rule checked at construction).
fn decode_class(ty: FloatType, bits: &Bits) -> (Class, bool) {
    match ty {
        FloatType::F80 => {
            let Bits::Wide(sign_exponent, significand) = bits else {
                panic!("F80 values carry the word pair");
            };
            assert!(f80_words_canonical(*sign_exponent, *significand), "noncanonical F80 word pair");
            let negative = sign_exponent & 0x8000 != 0;
            let biased = sign_exponent & 0x7fff;
            let class = match biased {
                0 => {
                    if *significand == 0 {
                        Class::Zero
                    } else {
                        Class::Finite(1 - 16383 - 63, BigInt::from(*significand))
                    }
                }
                0x7fff => {
                    if *significand == 1u64 << 63 {
                        Class::Infinity
                    } else {
                        Class::NotNumber
                    }
                }
                _ => Class::Finite(i64::from(biased) - 16383 - 63, BigInt::from(*significand)),
            };
            (class, negative)
        }
        _ => {
            let format = format_of(ty);
            let Bits::Word(word) = bits else {
                panic!("compact formats carry one word");
            };
            let negative = (word >> (total_bits(ty) - 1)) & 1 == 1;
            let exponent_mask = (1u64 << format.exponent_bits) - 1;
            let exponent = (word >> (format.precision - 1)) & exponent_mask;
            let fraction = word & ((1u64 << (format.precision - 1)) - 1);
            let class = if exponent == 0 {
                if fraction == 0 {
                    Class::Zero
                } else {
                    Class::Finite(
                        format.min_exponent - i64::from(format.precision - 1),
                        BigInt::from(fraction),
                    )
                }
            } else if exponent == exponent_mask {
                if ty == FloatType::F8E4M3FN {
                    // No infinities: only the all-ones fraction encoding
                    // is NaN, the lower ones stay finite.
                    if fraction == (1u64 << (format.precision - 1)) - 1 {
                        Class::NotNumber
                    } else {
                        Class::Finite(
                            exponent as i64 - format.bias - i64::from(format.precision - 1),
                            BigInt::from(fraction | (1u64 << (format.precision - 1))),
                        )
                    }
                } else if fraction == 0 {
                    Class::Infinity
                } else {
                    Class::NotNumber
                }
            } else {
                Class::Finite(
                    exponent as i64 - format.bias - i64::from(format.precision - 1),
                    BigInt::from(fraction | (1u64 << (format.precision - 1))),
                )
            };
            (class, negative)
        }
    }
}

/// Exact signed value of a finite or zero datum; `None` for specials.
fn exact_value(ty: FloatType, bits: &Bits) -> Option<Rational> {
    let (class, negative) = decode_class(ty, bits);
    match class {
        Class::Zero => Some(Rational::zero()),
        Class::Finite(exponent, significand) => {
            let magnitude = if exponent >= 0 {
                Rational::new(significand << exponent as usize, BigInt::from(1))
            } else {
                Rational::new(significand, BigInt::from(1) << (-exponent) as usize)
            };
            Some(if negative { magnitude.negated() } else { magnitude })
        }
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Oracle domain values
// ---------------------------------------------------------------------------

/// One value in the oracle's typed domain. Integers are exact and
/// range-checked on construction; U128 stays a raw word; sums are tagged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Value {
    Bool(bool),
    Integer(ScalarType, i128),
    Word128(u128),
    Float(FloatVal),
    OptionValue(Option<Box<Value>>),
    ResultValue(std::result::Result<Box<Value>, Box<Value>>),
    Array(Vec<Value>),
    Owner { elements: Vec<Value>, capacity: u64 },
    Unit,
}

/// The result of one oracle evaluation: the body's exit value, an explicit
/// scalar failure, or divergence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Returned(Value),
    Failed(ScalarError),
    /// The body never exits (an unconditional loop without a reachable
    /// break); the oracle reports divergence instead of hanging.
    Diverged,
}

/// Oracle failures. `PrimitiveCall` is the fail-closed refusal of a
/// registered primitive reference with no modeled outcome (the trap
/// boundary, unmodeled source operations); `Unsupported` fails closed on
/// nodes this increment does not evaluate; `Budget` bounds every loop
/// form; `Invalid` marks values outside defined semantics.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum OracleError {
    PrimitiveCall { node: &'static str, reference: String },
    Unsupported { node: &'static str },
    Budget { node: &'static str },
    Invalid(String),
}

/// The modeled outcome of one registered primitive reference. Only the
/// floating outcomes are modeled: the square-root provider model and the
/// floating source operations. Every other reference (the trap boundary,
/// syscalls, non-floating source operations) stays a fail-closed
/// [`OracleError::PrimitiveCall`] refusal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PrimitiveOutcome {
    /// IEEE square root: the one operation the standard defines as
    /// correctly rounded, so the exact rational root rounds once.
    SquareRoot,
    /// Absolute value: the sign bit clears, every other bit (including NaN
    /// payloads) survives.
    Abs,
    /// The NaN predicate over one float operand.
    IsNan,
    /// The finite predicate over one float operand.
    IsFinite,
}

/// The primitive outcome table of one evaluation, keyed by the exact
/// contract reference of each registered primitive.
pub(crate) type PrimitiveModels = BTreeMap<String, PrimitiveOutcome>;

/// Parse the registered primitive models of one verification context (the
/// `floating_models` rows whose outcome carries a `primitive_reference`) into the
/// oracle's outcome table. Non-floating outcomes return nothing and their
/// references stay refused, exactly like the fail-closed inventory.
pub(crate) fn primitive_models(models: &[serde_json::Value]) -> PrimitiveModels {
    let mut table = PrimitiveModels::new();
    for model in models {
        let Some(reference) = model.get("primitive_reference").and_then(serde_json::Value::as_str) else {
            continue;
        };
        let outcome = model.get("outcome");
        let parsed = match outcome.and_then(|outcome| outcome.get("kind")).and_then(serde_json::Value::as_str) {
            Some("floating_square_root") => Some(PrimitiveOutcome::SquareRoot),
            Some("source_operation") => match outcome
                .and_then(|outcome| outcome.get("operation"))
                .and_then(serde_json::Value::as_str)
            {
                Some(operation) if operation.starts_with("abs_") => Some(PrimitiveOutcome::Abs),
                Some(operation) if operation.starts_with("is_nan_") => Some(PrimitiveOutcome::IsNan),
                Some(operation) if operation.starts_with("is_finite_") => Some(PrimitiveOutcome::IsFinite),
                _ => None,
            },
            _ => None,
        };
        if let Some(parsed) = parsed {
            table.insert(reference.to_owned(), parsed);
        }
    }
    table
}

/// The coverage trace of one evaluation: which branches, match arms and
/// temporary joins were exercised.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Coverage {
    pub if_then: u64,
    pub if_else: u64,
    pub match_arms_total: u64,
    pub match_arms_taken: u64,
    /// Value-position If/Match joins whose branches end with one shared
    /// temporary binding, and how many bound it when the statement
    /// completed normally.
    pub join_forms_total: u64,
    pub join_forms_bound: u64,
    pub loop_iterations: u64,
}

const UNROLL_BUDGET: u64 = 4096;

enum Flow {
    Normal(Value),
    Break,
    Continue,
    Exit(Value),
    Fail(ScalarError),
}

/// The canonical bodies of the resolved float direct calls one evaluation
/// may reach, keyed by the exact (implementation, required contract) pin of
/// each call node. The classifier supplies the table over an acyclic
/// resolved closure, so the recursion of a direct-call evaluation
/// terminates.
pub(crate) type FloatCallBodies =
    BTreeMap<(String, String), llmlang_spg::canonical_ast::ScalarBody>;

/// The evaluation environment: the modeled registered primitive outcomes
/// plus the resolved canonical bodies of the float direct calls the body
/// may reach. An unmodeled primitive reference and an unresolved direct
/// call both fail closed.
pub(crate) struct Evaluation<'a> {
    primitives: &'a PrimitiveModels,
    float_callees: &'a FloatCallBodies,
    linux_x86_64_f16c: Option<bool>,
}

/// Evaluate one canonical float body. Parameters bind positionally from 0.
/// `primitives` carries the modeled registered primitive outcomes the body
/// may call; an unmodeled reference fails closed. The body resolves no
/// float direct calls: a `FloatDirectCall` node fails closed.
pub(crate) fn run(
    body: &llmlang_spg::canonical_ast::ScalarBody,
    arguments: &[Value],
    primitives: &PrimitiveModels,
) -> Result<Outcome, OracleError> {
    run_with_float_callees(body, arguments, primitives, &FloatCallBodies::new())
}

/// Evaluate one canonical float body whose `FloatDirectCall` nodes resolve
/// through the supplied callee bodies. The table carries the projected
/// canonical body of every callee the resolved closure reaches.
pub(crate) fn run_with_float_callees(
    body: &llmlang_spg::canonical_ast::ScalarBody,
    arguments: &[Value],
    primitives: &PrimitiveModels,
    float_callees: &FloatCallBodies,
) -> Result<Outcome, OracleError> {
    let environment = Evaluation { primitives, float_callees, linux_x86_64_f16c: None };
    if body.parameters.len() != arguments.len() {
        return Err(OracleError::Invalid("parameter count mismatch".to_owned()));
    }
    let mut bindings = BTreeMap::new();
    for (position, value) in arguments.iter().enumerate() {
        let id = u32::try_from(position).expect("parameter counts fit u32");
        check_type(&body.parameters[position], value)?;
        bindings.insert(id, value.clone());
    }
    run_in(&body.statements, &mut bindings, &environment)
}

/// Evaluate one statement list over explicit bindings.
pub(crate) fn run_statements(
    statements: &[Statement],
    bindings: &mut BTreeMap<u32, Value>,
    primitives: &PrimitiveModels,
) -> Result<Outcome, OracleError> {
    run_with_coverage(statements, bindings, primitives).map(|(outcome, _)| outcome)
}

/// Evaluate with the coverage trace exposed for the fixture assertions.
pub(crate) fn run_with_coverage(
    statements: &[Statement],
    bindings: &mut BTreeMap<u32, Value>,
    primitives: &PrimitiveModels,
) -> Result<(Outcome, Coverage), OracleError> {
    let float_callees = FloatCallBodies::new();
    run_with_coverage_in(
        statements,
        bindings,
        &Evaluation { primitives, float_callees: &float_callees, linux_x86_64_f16c: None },
    )
}

fn run_with_coverage_in(
    statements: &[Statement],
    bindings: &mut BTreeMap<u32, Value>,
    environment: &Evaluation<'_>,
) -> Result<(Outcome, Coverage), OracleError> {
    let mut coverage = Coverage::default();
    let flow = evaluate_flow(statements, bindings, &mut coverage, environment)?;
    let outcome = match flow {
        Flow::Exit(value) => Outcome::Returned(value),
        Flow::Fail(error) => Outcome::Failed(error),
        Flow::Normal(_) | Flow::Break | Flow::Continue => Outcome::Diverged,
    };
    Ok((outcome, coverage))
}

fn run_in(
    statements: &[Statement],
    bindings: &mut BTreeMap<u32, Value>,
    environment: &Evaluation<'_>,
) -> Result<Outcome, OracleError> {
    run_with_coverage_in(statements, bindings, environment).map(|(outcome, _)| outcome)
}

/// Check one argument against its declared parameter surface.
fn check_type(expected: &BodyType, value: &Value) -> Result<(), OracleError> {
    let matches = match (expected, value) {
        (BodyType::Scalar(ScalarType::Bool), Value::Bool(_)) => true,
        (BodyType::Scalar(scalar), Value::Integer(actual, _)) => scalar == actual,
        (BodyType::Float(expected), Value::Float(actual)) => expected == &actual.ty,
        (BodyType::Option(payload), Value::OptionValue(Some(inner))) => check_type(payload, inner).is_ok(),
        (BodyType::Option(_), Value::OptionValue(None)) => true,
        (BodyType::Result(ok, err), Value::ResultValue(inner)) => match inner {
            Ok(value) => check_type(ok, value).is_ok(),
            Err(value) => check_type(err, value).is_ok(),
        },
        (BodyType::U128, Value::Word128(_)) => true,
        (BodyType::Array { .. }, Value::Array(_)) => true,
        (BodyType::Sequence { .. }, Value::Array(_)) => true,
        (BodyType::Owner { .. }, Value::Owner { .. }) => true,
        (BodyType::Unit, Value::Unit) => true,
        _ => false,
    };
    if matches {
        Ok(())
    } else {
        Err(OracleError::Invalid(format!(
            "argument {value:?} does not match the parameter surface {expected:?}"
        )))
    }
}

/// Evaluate one statement list and return its flow.
fn evaluate_flow(
    statements: &[Statement],
    bindings: &mut BTreeMap<u32, Value>,
    coverage: &mut Coverage,
    env: &Evaluation<'_>,
) -> Result<Flow, OracleError> {
    for statement in statements {
        let flow = evaluate_statement(statement, bindings, coverage, env)?;
        let Flow::Normal(_) = flow else { return Ok(flow) };
    }
    Ok(Flow::Normal(Value::Unit))
}

/// The end shape of one branch: the join temporary it binds, an exit, or a
/// fallthrough without a join.
enum BranchEnd {
    Join(u32),
    Exits,
    FallsThrough,
}

fn branch_end(statements: &[Statement]) -> BranchEnd {
    match statements.last() {
        Some(Statement::TempLet { id, .. }) => BranchEnd::Join(*id),
        Some(Statement::Return { .. }) | Some(Statement::Fail { .. }) => BranchEnd::Exits,
        _ => BranchEnd::FallsThrough,
    }
}

/// The join temporary of a value-position If: both branches end with the
/// same temporary binding.
fn if_join(then_branch: &[Statement], else_branch: &[Statement]) -> Option<u32> {
    if let (BranchEnd::Join(then_id), BranchEnd::Join(else_id)) = (branch_end(then_branch), branch_end(else_branch)) {
        (then_id == else_id).then_some(then_id)
    } else {
        None
    }
}

/// The join temporary of a Match: every arm binds the same temporary or
/// exits, and at least one arm binds.
fn match_join(arms: &[MatchArm]) -> Option<u32> {
    let mut join = None;
    for arm in arms {
        match branch_end(&arm.statements) {
            BranchEnd::Join(id) => {
                if let Some(shared) = join {
                    if shared != id {
                        return None;
                    }
                }
                join = Some(id);
            }
            BranchEnd::Exits => {}
            BranchEnd::FallsThrough => return None,
        }
    }
    join
}

fn evaluate_statement(
    statement: &Statement,
    bindings: &mut BTreeMap<u32, Value>,
    coverage: &mut Coverage,
    env: &Evaluation<'_>,
) -> Result<Flow, OracleError> {
    match statement {
        Statement::Let { id, initializer, .. } | Statement::TempLet { id, initializer, .. } => {
            let value = value_of!(evaluate(initializer, bindings, coverage, env)?);
            bindings.insert(*id, value);
            Ok(Flow::Normal(Value::Unit))
        }
        Statement::Block { statements } => {
            // Block locals keep their scope; loop control and exits
            // propagate.
            let mut inner = bindings.clone();
            evaluate_flow(statements, &mut inner, coverage, env)
        }
        Statement::If { condition, then_branch, else_branch } => {
            let taken = boolean_of(value_of!(evaluate(condition, bindings, coverage, env)?))?;
            let (branch, taken_branch) = if taken { (then_branch, true) } else { (else_branch, false) };
            let flow = evaluate_flow(branch, bindings, coverage, env)?;
            if taken_branch {
                coverage.if_then += 1;
            } else {
                coverage.if_else += 1;
            }
            // The join discipline: a completed value-position if leaves its
            // join temporary bound.
            if let Flow::Normal(_) = flow {
                if let Some(join) = if_join(then_branch, else_branch) {
                    coverage.join_forms_total += 1;
                    if !bindings.contains_key(&join) {
                        return Err(OracleError::Invalid(
                            "the join temporary stayed unbound after the owning if".to_owned(),
                        ));
                    }
                    coverage.join_forms_bound += 1;
                }
            }
            Ok(flow)
        }
        Statement::Return { value } => Ok(Flow::Exit(value_of!(evaluate(value, bindings, coverage, env)?))),
        Statement::Fail { error } => Ok(Flow::Fail(*error)),
        Statement::Discard { value } => {
            // An observable discard: exits and failures propagate, the
            // success value drops.
            evaluate(value, bindings, coverage, env)
        }
        Statement::Match { scrutinee, arms, temporary } => {
            let scrutinee = value_of!(evaluate(scrutinee, bindings, coverage, env)?);
            let byte_match = matches!(scrutinee, Value::Integer(ScalarType::U8, 0..=255))
                && temporary.is_none()
                && arms.iter().any(|arm| matches!(arm.pattern, Pattern::ByteRanges { .. }))
                && arms.iter().all(|arm| matches!(arm.pattern, Pattern::ByteRanges { .. } | Pattern::Wildcard));
            if !byte_match && !matches!(scrutinee, Value::OptionValue(_) | Value::ResultValue(_)) {
                return Err(OracleError::Invalid("matches over integers or floats fail closed".to_owned()));
            }
            for arm in arms {
                coverage.match_arms_total += 1;
                let mut arm_bindings = bindings.clone();
                if let Some(id) = temporary {
                    arm_bindings.insert(*id, scrutinee.clone());
                }
                if !match_pattern(&arm.pattern, &scrutinee, &mut arm_bindings) {
                    continue;
                }
                coverage.match_arms_taken += 1;
                let flow = evaluate_flow(&arm.statements, &mut arm_bindings, coverage, env)?;
                match flow {
                    Flow::Normal(_) => {
                        // The arm fell through: its bindings, minus the
                        // scrutinee temporary, stay visible after the match.
                        if let Some(id) = temporary {
                            arm_bindings.remove(id);
                        }
                        *bindings = arm_bindings;
                    }
                    _ => return Ok(flow),
                }
                break;
            }
            // The join discipline of a value-position match.
            if let Some(join) = match_join(arms) {
                coverage.join_forms_total += 1;
                if !bindings.contains_key(&join) {
                    return Err(OracleError::Invalid(
                        "the join temporary stayed unbound after the owning match".to_owned(),
                    ));
                }
                coverage.join_forms_bound += 1;
            }
            Ok(Flow::Normal(Value::Unit))
        }
        Statement::While { condition, body, .. } => {
            // The measure is admission-verified identity; the oracle runs
            // the counted loop under the unroll budget.
            loop {
                coverage.loop_iterations += 1;
                if coverage.loop_iterations > UNROLL_BUDGET {
                    return Err(OracleError::Budget { node: "while" });
                }
                if !boolean_of(value_of!(evaluate(condition, bindings, coverage, env)?))? {
                    break;
                }
                match evaluate_flow(body, bindings, coverage, env)? {
                    Flow::Break => break,
                    Flow::Normal(_) | Flow::Continue => {}
                    flow @ (Flow::Exit(_) | Flow::Fail(_)) => return Ok(flow),
                }
            }
            Ok(Flow::Normal(Value::Unit))
        }
        Statement::Assign { place, value } => {
            let value = value_of!(evaluate(value, bindings, coverage, env)?);
            match place {
                Place::Local { id } => {
                    bindings.insert(*id, value);
                }
                Place::Element { base, index } => {
                    let Expression::Binding { id } = base.as_ref() else {
                        return Err(OracleError::Unsupported { node: "element assignment through a computed base" });
                    };
                    let index = integer_of(value_of!(evaluate(index, bindings, coverage, env)?))?;
                    let index = usize::try_from(index.1)
                        .map_err(|_| OracleError::Invalid("element indices are nonnegative".to_owned()))?;
                    let Some(Value::Array(elements)) = bindings.get_mut(id) else {
                        return Err(OracleError::Invalid("element writes target an array".to_owned()));
                    };
                    if index >= elements.len() {
                        return Err(OracleError::Invalid("element write outside the array bounds".to_owned()));
                    }
                    elements[index] = value;
                }
            }
            Ok(Flow::Normal(Value::Unit))
        }
        Statement::Break => Ok(Flow::Break),
        Statement::Continue => Ok(Flow::Continue),
        Statement::For { iterator, pattern, body } => {
            let elements = match value_of!(evaluate(iterator, bindings, coverage, env)?) {
                Value::Array(elements) => elements,
                Value::Owner { elements, capacity } => {
                    // An owned traversal consumes its owner: the binding
                    // drains after the iterator is evaluated exactly once.
                    if let Expression::Binding { id } = iterator {
                        bindings.insert(*id, Value::Owner { elements: Vec::new(), capacity });
                    }
                    elements
                }
                _ => {
                    return Err(OracleError::Invalid(
                        "for traversals run over arrays, sequences or owners".to_owned(),
                    ));
                }
            };
            for element in elements {
                coverage.loop_iterations += 1;
                if coverage.loop_iterations > UNROLL_BUDGET {
                    return Err(OracleError::Budget { node: "for" });
                }
                if !match_pattern(pattern, &element, bindings) {
                    continue;
                }
                match evaluate_flow(body, bindings, coverage, env)? {
                    Flow::Break => break,
                    Flow::Normal(_) | Flow::Continue => {}
                    flow @ (Flow::Exit(_) | Flow::Fail(_)) => return Ok(flow),
                }
            }
            Ok(Flow::Normal(Value::Unit))
        }
        Statement::Loop { body } => {
            // Termination comes only from a break belonging to this loop;
            // the oracle bounds the divergence with the unroll budget.
            loop {
                coverage.loop_iterations += 1;
                if coverage.loop_iterations > UNROLL_BUDGET {
                    return Err(OracleError::Budget { node: "loop" });
                }
                match evaluate_flow(body, bindings, coverage, env)? {
                    Flow::Break => break,
                    Flow::Normal(_) | Flow::Continue => {}
                    flow @ (Flow::Exit(_) | Flow::Fail(_)) => return Ok(flow),
                }
            }
            Ok(Flow::Normal(Value::Unit))
        }
    }
}

/// Apply one match pattern, binding payloads into the arm scope.
fn match_pattern(pattern: &Pattern, value: &Value, bindings: &mut BTreeMap<u32, Value>) -> bool {
    match (pattern, value) {
        (Pattern::Wildcard, _) => true,
        (Pattern::ByteRanges { ranges }, Value::Integer(ScalarType::U8, byte)) => ranges.iter()
            .any(|range| (i128::from(range.start)..=i128::from(range.end)).contains(byte)),
        (Pattern::Binding { id }, value) => {
            bindings.insert(*id, value.clone());
            true
        }
        (Pattern::Some { payload }, Value::OptionValue(Some(inner))) => match_pattern(payload, inner, bindings),
        (Pattern::None, Value::OptionValue(None)) => true,
        (Pattern::Ok { payload }, Value::ResultValue(Ok(inner))) => match_pattern(payload, inner, bindings),
        (Pattern::Err { payload }, Value::ResultValue(Err(inner))) => match_pattern(payload, inner, bindings),
        _ => false,
    }
}

fn boolean_of(value: Value) -> Result<bool, OracleError> {
    match value {
        Value::Bool(value) => Ok(value),
        other => Err(OracleError::Invalid(format!("conditions are Boolean; got {other:?}"))),
    }
}

/// Evaluate one expression: a value, an exit (through `try`), or a scalar
/// failure (through checked arithmetic).
fn evaluate(
    expr: &Expression,
    bindings: &mut BTreeMap<u32, Value>,
    coverage: &mut Coverage,
    env: &Evaluation<'_>,
) -> Result<Flow, OracleError> {
    let value = match expr {
        Expression::Bool { value } => Value::Bool(*value),
        Expression::I64 { value } => Value::Integer(ScalarType::I64, i128::from(*value)),
        Expression::Integer { ty, value } => {
            let number: i128 = value
                .parse()
                .map_err(|_| OracleError::Invalid("invalid integer literal".to_owned()))?;
            if !integer_fits(*ty, number) {
                return Err(OracleError::Invalid(format!("integer literal leaves the {ty:?} range")));
            }
            Value::Integer(*ty, number)
        }
        Expression::FloatLiteral { ty, bits } => Value::Float(FloatVal::exact(*ty, literal_bits(*ty, bits)?)),
        Expression::Binding { id } => bindings
            .get(id)
            .cloned()
            .ok_or_else(|| OracleError::Invalid("binding outside lexical scope".to_owned()))?,
        Expression::FloatArithmetic { operator, left, right } => {
            let left = float_operand(value_of!(evaluate(left, bindings, coverage, env)?), "float arithmetic")?;
            let right = float_operand(value_of!(evaluate(right, bindings, coverage, env)?), "float arithmetic")?;
            Value::Float(float_arithmetic(*operator, &left, &right)?)
        }
        Expression::FloatNegate { operand } => {
            let operand = float_operand(value_of!(evaluate(operand, bindings, coverage, env)?), "float negation")?;
            // Negation flips the sign bit and keeps every other bit,
            // including NaN payloads and rounded zeros.
            let bits = match &operand.bits {
                Bits::Word(word) => Bits::Word(word ^ (1 << (total_bits(operand.ty) - 1))),
                Bits::Wide(field, significand) => Bits::Wide(field ^ 0x8000, *significand),
            };
            Value::Float(FloatVal {
                ty: operand.ty,
                bits,
                nan_payload_unobserved: operand.nan_payload_unobserved,
            })
        }
        Expression::FloatCompare { operator, left, right } => {
            let left = float_operand(value_of!(evaluate(left, bindings, coverage, env)?), "float comparison")?;
            let right = float_operand(value_of!(evaluate(right, bindings, coverage, env)?), "float comparison")?;
            Value::Bool(float_compare(*operator, &left, &right))
        }
        Expression::GuardedFloat { operation, operand } => {
            use llmlang_spg::canonical_ast::GuardedFloat::*;
            let value = float_operand(value_of!(evaluate(operand, bindings, coverage, env)?), "guarded float")?;
            if value.ty != operation.signature().0 {
                return Err(OracleError::Invalid("guarded float type mismatch".into()));
            }
            match operation {
                ExactF32ToI32 | ExactF64ToI64 => {
                    let ty = if *operation == ExactF32ToI32 { ScalarType::I32 } else { ScalarType::I64 };
                    let integer = exact_integral(&value).filter(|v| integer_fits(ty, *v))
                        .ok_or_else(|| OracleError::Invalid("outside exact signed conversion domain".into()))?;
                    Value::Integer(ty, integer)
                }
                _ if env.linux_x86_64_f16c != Some(true) => {
                    return Err(OracleError::Unsupported { node: "f16c" });
                }
                _ if decode_class(value.ty, &value.bits).0 == Class::NotNumber => {
                    return Err(OracleError::Invalid("F16C NaN input".into()));
                }
                F16cWiden => {
                    if matches!(value.bits, Bits::Word(bits) if (1..1024).contains(&(bits & 0x7fff))) {
                        return Err(OracleError::Invalid("F16C subnormal widening".into()));
                    }
                    Value::Float(float_cast(FloatType::F32, &value)?)
                }
                F16cNarrowNearestEven => Value::Float(float_cast(FloatType::F16, &value)?),
                F16cSqrtThroughF32NearestEven => {
                    if matches!(value.bits, Bits::Word(bits) if bits > 0x8000) {
                        return Err(OracleError::Invalid("F16C negative square root".into()));
                    }
                    let root = float_sqrt(&float_cast(FloatType::F32, &value)?)?;
                    Value::Float(float_cast(FloatType::F16, &root)?)
                }
            }
        }
        Expression::FloatCast { source, target, operand } => {
            let operand = float_operand(value_of!(evaluate(operand, bindings, coverage, env)?), "float cast")?;
            if operand.ty != *source {
                return Err(OracleError::Invalid("float cast source type mismatch".to_owned()));
            }
            Value::Float(float_cast(*target, &operand)?)
        }
        Expression::FloatToBits { ty, operand } => {
            let operand = float_operand(value_of!(evaluate(operand, bindings, coverage, env)?), "float to_bits")?;
            if operand.ty != *ty {
                return Err(OracleError::Invalid("float to_bits type mismatch".to_owned()));
            }
            if operand.ty == FloatType::F80 {
                return Err(OracleError::Unsupported { node: "float_to_bits on F80" });
            }
            if operand.nan_payload_unobserved {
                return Err(OracleError::Invalid(
                    "the bit payload of a computed F32/F64 NaN is not observable".to_owned(),
                ));
            }
            let Bits::Word(word) = operand.bits else {
                panic!("compact formats carry one word");
            };
            Value::Integer(bits_word_scalar(*ty), i128::from(word))
        }
        Expression::FloatFromBits { ty, operand } => {
            let word = word_bits_operand(value_of!(evaluate(operand, bindings, coverage, env)?), *ty)?;
            if *ty == FloatType::F80 {
                return Err(OracleError::Unsupported { node: "float_from_bits on F80" });
            }
            Value::Float(FloatVal::exact(*ty, Bits::Word(word)))
        }
        Expression::F80FromWords { sign_exponent, significand } => {
            let sign_exponent = fixed_word_operand(value_of!(evaluate(sign_exponent, bindings, coverage, env)?), ScalarType::U16)?;
            let significand = fixed_word_operand(value_of!(evaluate(significand, bindings, coverage, env)?), ScalarType::U64)?;
            // Canonical words are preserved exactly; a mismatched integer
            // bit yields the positive canonical quiet NaN.
            let bits = if f80_words_canonical(sign_exponent as u16, significand) {
                Bits::Wide(sign_exponent as u16, significand)
            } else {
                canonical_nan(FloatType::F80)
            };
            Value::Float(FloatVal::exact(FloatType::F80, bits))
        }
        Expression::F80SignExponent { operand } => {
            let operand = f80_operand(value_of!(evaluate(operand, bindings, coverage, env)?))?;
            let Bits::Wide(sign_exponent, _) = operand.bits else {
                panic!("F80 values carry the word pair");
            };
            Value::Integer(ScalarType::U16, i128::from(sign_exponent))
        }
        Expression::F80Significand { operand } => {
            let operand = f80_operand(value_of!(evaluate(operand, bindings, coverage, env)?))?;
            let Bits::Wide(_, significand) = operand.bits else {
                panic!("F80 values carry the word pair");
            };
            Value::Integer(ScalarType::U64, significand as i128)
        }
        Expression::WordCast { source, target, operand } => {
            let word = word_operand(value_of!(evaluate(operand, bindings, coverage, env)?))?;
            word_cast(*source, *target, word)?
        }
        Expression::U128 { value } => {
            let word: u128 = value
                .parse()
                .map_err(|_| OracleError::Invalid("invalid U128 literal".to_owned()))?;
            Value::Word128(word)
        }
        Expression::F80FromInteger { ty, operand } => {
            let value = integer_of(value_of!(evaluate(operand, bindings, coverage, env)?))?;
            if value.0 != *ty {
                return Err(OracleError::Invalid("F80 integer widening type mismatch".to_owned()));
            }
            Value::Float(f80_from_integer(*ty, value.1))
        }
        Expression::F80ToInteger { ty, mode, operand } => {
            let operand = f80_operand(value_of!(evaluate(operand, bindings, coverage, env)?))?;
            match mode {
                F80ConversionMode::Proof => {
                    // Proof mode relies on the fits precondition; the
                    // oracle fails closed outside it instead of guessing.
                    let value = exact_integral(&operand).ok_or_else(|| {
                        OracleError::Invalid(
                            "a proof-mode F80 conversion ran outside its fits precondition".to_owned(),
                        )
                    })?;
                    if !integer_fits(*ty, value) {
                        return Err(OracleError::Invalid(
                            "a proof-mode F80 conversion produced an out-of-range value".to_owned(),
                        ));
                    }
                    Value::Integer(*ty, value)
                }
                F80ConversionMode::Checked => {
                    // The minimal integer-option form: Some(payload) when
                    // the fits predicate holds, None otherwise, including
                    // on NaN, infinity and fractions.
                    let value = exact_integral(&operand).filter(|value| integer_fits(*ty, *value));
                    Value::OptionValue(value.map(|value| Box::new(Value::Integer(*ty, value))))
                }
            }
        }
        Expression::SomeInteger { payload, operand } => {
            let value = integer_of(value_of!(evaluate(operand, bindings, coverage, env)?))?;
            if value.0 != *payload {
                return Err(OracleError::Invalid("some_integer payload type mismatch".to_owned()));
            }
            Value::OptionValue(Some(Box::new(Value::Integer(*payload, value.1))))
        }
        Expression::OptionNone { .. } => Value::OptionValue(None),
        Expression::Some { operand } => Value::OptionValue(Some(Box::new(value_of!(evaluate(operand, bindings, coverage, env)?)))),
        Expression::None { .. } => Value::OptionValue(None),
        Expression::Ok { operand } => Value::ResultValue(Ok(Box::new(value_of!(evaluate(operand, bindings, coverage, env)?)))),
        Expression::Err { operand } => Value::ResultValue(Err(Box::new(value_of!(evaluate(operand, bindings, coverage, env)?)))),
        Expression::Try { operand } => {
            return match evaluate(operand, bindings, coverage, env)? {
                Flow::Normal(Value::OptionValue(Some(value))) => Ok(Flow::Normal(*value)),
                Flow::Normal(Value::OptionValue(None)) => Ok(Flow::Exit(Value::OptionValue(None))),
                Flow::Normal(Value::ResultValue(Ok(value))) => Ok(Flow::Normal(*value)),
                Flow::Normal(Value::ResultValue(Err(value))) => Ok(Flow::Exit(Value::ResultValue(Err(value)))),
                Flow::Normal(other) => Err(OracleError::Invalid(format!(
                    "try runs over a closed sum operand; got {other:?}"
                ))),
                Flow::Exit(value) => Ok(Flow::Exit(value)),
                Flow::Fail(error) => Ok(Flow::Fail(error)),
                Flow::Break | Flow::Continue => {
                    Err(OracleError::Invalid("try runs over a closed sum operand".to_owned()))
                }
            };
        }
        Expression::Compare { operator, left, right } => {
            let left = value_of!(evaluate(left, bindings, coverage, env)?);
            let right = value_of!(evaluate(right, bindings, coverage, env)?);
            Value::Bool(compare_values(*operator, &left, &right)?)
        }
        Expression::CheckedArithmetic { operator, left, right } => {
            let left = integer_of(value_of!(evaluate(left, bindings, coverage, env)?))?;
            let right = integer_of(value_of!(evaluate(right, bindings, coverage, env)?))?;
            if left.0 != right.0 {
                return Err(OracleError::Invalid("checked arithmetic operands share their type".to_owned()));
            }
            if left.0 == ScalarType::Bool {
                return Err(OracleError::Invalid("checked arithmetic requires integer operands".to_owned()));
            }
            let checked = match operator {
                CheckedArithmetic::Add => left.1.checked_add(right.1),
                CheckedArithmetic::Subtract => left.1.checked_sub(right.1),
                CheckedArithmetic::Multiply => left.1.checked_mul(right.1),
                CheckedArithmetic::Divide => {
                    if right.1 == 0 {
                        return Ok(Flow::Fail(ScalarError::DivisionByZero));
                    }
                    left.1.checked_div(right.1)
                }
                CheckedArithmetic::Remainder => left.1.checked_rem(right.1),
            };
            let Some(value) = checked.filter(|value| integer_fits(left.0, *value)) else {
                return Ok(Flow::Fail(ScalarError::ArithmeticOverflow));
            };
            Value::Integer(left.0, value)
        }
        Expression::LogicalNot { operand } => Value::Bool(!boolean_of(value_of!(evaluate(operand, bindings, coverage, env)?))?),
        Expression::LogicalAnd { left, right } => {
            // Short-circuit: the right operand evaluates only when the
            // left is true.
            if boolean_of(value_of!(evaluate(left, bindings, coverage, env)?))? {
                Value::Bool(boolean_of(value_of!(evaluate(right, bindings, coverage, env)?))?)
            } else {
                Value::Bool(false)
            }
        }
        Expression::LogicalOr { left, right } => {
            if boolean_of(value_of!(evaluate(left, bindings, coverage, env)?))? {
                Value::Bool(true)
            } else {
                Value::Bool(boolean_of(value_of!(evaluate(right, bindings, coverage, env)?))?)
            }
        }
        Expression::WordShift { left_shift, operand, count } => {
            let word = word_operand(value_of!(evaluate(operand, bindings, coverage, env)?))?;
            if word.is_u128() {
                return Ok(Flow::Normal(Value::Word128(word.shift_u128(*left_shift, u64::from(*count)))));
            }
            if *count >= word.width {
                return Err(OracleError::Invalid("word shift counts stay below the width".to_owned()));
            }
            Value::Integer(word.scalar, word.shift(*left_shift, u64::from(*count)))
        }
        Expression::DynamicWordShift { left_shift, operand, count } => {
            let word = word_operand(value_of!(evaluate(operand, bindings, coverage, env)?))?;
            let count = integer_of(value_of!(evaluate(count, bindings, coverage, env)?))?;
            let count = u64::try_from(count.1)
                .map_err(|_| OracleError::Invalid("dynamic shift counts are nonnegative".to_owned()))?;
            let width = if word.is_u128() { 128 } else { word.width };
            if count >= u64::from(width) {
                return Err(OracleError::Invalid(
                    "dynamic shifts are defined only while the count stays below the width".to_owned(),
                ));
            }
            if word.is_u128() {
                return Ok(Flow::Normal(Value::Word128(word.shift_u128(*left_shift, count))));
            }
            Value::Integer(word.scalar, word.shift(*left_shift, count))
        }
        Expression::BitwiseAnd { left, right } => return bitwise(left, right, bindings, coverage, env, |a, b| a & b),
        Expression::BitwiseOr { left, right } => return bitwise(left, right, bindings, coverage, env, |a, b| a | b),
        Expression::BitwiseXor { left, right } => return bitwise(left, right, bindings, coverage, env, |a, b| a ^ b),
        Expression::BitwiseNot { operand } => {
            let word = word_operand(value_of!(evaluate(operand, bindings, coverage, env)?))?;
            if let Some(bits) = word.u128_bits {
                Value::Word128(!bits)
            } else if word.scalar == ScalarType::Usize {
                return Err(OracleError::Invalid("bitwise not requires a fixed-width word".to_owned()));
            } else {
                let bits = !(word.value as u128);
                Value::Integer(word.scalar, reinterpret_bits(word.scalar, word.width, bits))
            }
        }
        Expression::SliceLen { operand } => {
            let len = match value_of!(evaluate(operand, bindings, coverage, env)?) {
                Value::Array(elements) => elements.len(),
                Value::Owner { elements, .. } => elements.len(),
                _ => return Err(OracleError::Invalid("slice_len reads an array, sequence or owner".to_owned())),
            };
            Value::Integer(ScalarType::Usize, len as i128)
        }
        Expression::Index { base, index } => {
            let base = value_of!(evaluate(base, bindings, coverage, env)?);
            let index = integer_of(value_of!(evaluate(index, bindings, coverage, env)?))?;
            let index = usize::try_from(index.1)
                .map_err(|_| OracleError::Invalid("indices are nonnegative".to_owned()))?;
            match base {
                Value::Array(elements) => elements
                    .get(index)
                    .cloned()
                    .ok_or_else(|| OracleError::Invalid("index outside the array bounds".to_owned()))?,
                Value::Owner { elements, .. } => elements
                    .get(index)
                    .cloned()
                    .ok_or_else(|| OracleError::Invalid("index outside the owner bounds".to_owned()))?,
                _ => return Err(OracleError::Invalid("indexing reads an array, sequence or owner".to_owned())),
            }
        }
        Expression::ArrayLiteral { elements, .. } => {
            let mut values = Vec::with_capacity(elements.len());
            for element in elements {
                values.push(value_of!(evaluate(element, bindings, coverage, env)?));
            }
            Value::Array(values)
        }
        Expression::RangeSlice { base, start, end } => {
            let base = value_of!(evaluate(base, bindings, coverage, env)?);
            let start = integer_of(value_of!(evaluate(start, bindings, coverage, env)?))?.1;
            let end = match end {
                Some(end) => Some(integer_of(value_of!(evaluate(end, bindings, coverage, env)?))?.1),
                None => None,
            };
            let (elements, span) = match &base {
                Value::Array(elements) => (elements, elements.len() as i128),
                Value::Owner { elements, .. } => (elements, elements.len() as i128),
                _ => return Err(OracleError::Invalid("ranges slice an array, sequence or owner".to_owned())),
            };
            let end = end.unwrap_or(span);
            let start = usize::try_from(start)
                .map_err(|_| OracleError::Invalid("range starts are nonnegative".to_owned()))?;
            let end = usize::try_from(end)
                .map_err(|_| OracleError::Invalid("range ends are nonnegative".to_owned()))?;
            if start > end || end as i128 > span {
                return Err(OracleError::Invalid("range bounds leave the element span".to_owned()));
            }
            Value::Array(elements[start..end].to_vec())
        }
        Expression::Values { capacity } => {
            let capacity = integer_of(value_of!(evaluate(capacity, bindings, coverage, env)?))?.1;
            let capacity = u64::try_from(capacity)
                .map_err(|_| OracleError::Invalid("allocation capacities are nonnegative".to_owned()))?;
            Value::Owner { elements: Vec::new(), capacity }
        }
        Expression::Push { owner, value } => {
            let value = value_of!(evaluate(value, bindings, coverage, env)?);
            let Expression::Binding { id } = owner.as_ref() else {
                return Err(OracleError::Unsupported { node: "push through a computed owner" });
            };
            let Some(Value::Owner { elements, capacity }) = bindings.get_mut(id) else {
                return Err(OracleError::Invalid("push borrows an owner".to_owned()));
            };
            if (elements.len() as u64) < *capacity {
                elements.push(value);
                Value::ResultValue(Ok(Box::new(Value::Unit)))
            } else {
                // A full owner rejects the push with the element.
                Value::ResultValue(Err(Box::new(value)))
            }
        }
        Expression::Pop { owner } => {
            let Expression::Binding { id } = owner.as_ref() else {
                return Err(OracleError::Unsupported { node: "pop through a computed owner" });
            };
            let Some(Value::Owner { elements, .. }) = bindings.get_mut(id) else {
                return Err(OracleError::Invalid("pop borrows an owner".to_owned()));
            };
            Value::OptionValue(elements.pop().map(Box::new))
        }
        Expression::Len { owner } => {
            let len = match value_of!(evaluate(owner, bindings, coverage, env)?) {
                Value::Owner { elements, .. } => elements.len(),
                _ => return Err(OracleError::Invalid("len reads an owner".to_owned())),
            };
            Value::Integer(ScalarType::Usize, len as i128)
        }
        Expression::Capacity { owner } => {
            let capacity = match value_of!(evaluate(owner, bindings, coverage, env)?) {
                Value::Owner { capacity, .. } => capacity,
                _ => return Err(OracleError::Invalid("capacity reads an owner".to_owned())),
            };
            Value::Integer(ScalarType::Usize, capacity as i128)
        }
        Expression::IntoUtf8 { .. } => return Err(OracleError::Unsupported { node: "allocation_into_utf8" }),
        Expression::IntoValues { owner } => {
            let (elements, capacity) = match value_of!(evaluate(owner, bindings, coverage, env)?) {
                Value::Owner { elements, capacity } => (elements, capacity),
                _ => return Err(OracleError::Invalid("into_values consumes an owned allocation".to_owned())),
            };
            if let Expression::Binding { id } = owner.as_ref() {
                bindings.insert(*id, Value::Owner { elements: Vec::new(), capacity });
            }
            Value::Array(elements)
        }
        // Registered compiler primitives stay a hard refusal: their
        // outcome and effects come from the primitive contract, which this
        // increment does not model. The owner decision stays open.
        Expression::PrimitiveCall { reference, operand, result, .. } => {
            // The registered primitive models: the operand is computed by
            // the oracle from the node, the outcome comes from the model
            // table and the result follows the outcome's format rule. An
            // unmodeled reference (the trap boundary, syscalls,
            // non-floating source operations) stays the fail-closed
            // refusal.
            let outcome = env.primitives.get(reference.as_str()).ok_or_else(|| {
                OracleError::PrimitiveCall { node: "primitive_call", reference: reference.clone() }
            })?;
            let Some(operand) = operand else {
                return Err(OracleError::Invalid(
                    "the modeled primitive outcomes take one operand".to_owned(),
                ));
            };
            let operand = value_of!(evaluate(operand, bindings, coverage, env)?);
            match outcome {
                PrimitiveOutcome::SquareRoot => {
                    let operand = float_operand(operand, "primitive square root")?;
                    let value = float_sqrt(&operand)?;
                    if *result != BodyType::Float(value.ty) {
                        return Err(OracleError::Invalid(
                            "the square-root result leaves its format".to_owned(),
                        ));
                    }
                    Value::Float(value)
                }
                PrimitiveOutcome::Abs => {
                    let operand = float_operand(operand, "primitive absolute value")?;
                    if *result != BodyType::Float(operand.ty) {
                        return Err(OracleError::Invalid(
                            "the absolute-value result leaves its format".to_owned(),
                        ));
                    }
                    let bits = match &operand.bits {
                        Bits::Word(word) => Bits::Word(word & !(1 << (total_bits(operand.ty) - 1))),
                        Bits::Wide(field, significand) => Bits::Wide(field & 0x7fff, *significand),
                    };
                    Value::Float(FloatVal {
                        ty: operand.ty,
                        bits,
                        nan_payload_unobserved: operand.nan_payload_unobserved,
                    })
                }
                PrimitiveOutcome::IsNan => {
                    let operand = float_operand(operand, "primitive NaN predicate")?;
                    if *result != BodyType::Scalar(ScalarType::Bool) {
                        return Err(OracleError::Invalid(
                            "the NaN predicate result is Boolean".to_owned(),
                        ));
                    }
                    Value::Bool(decode_class(operand.ty, &operand.bits).0 == Class::NotNumber)
                }
                PrimitiveOutcome::IsFinite => {
                    let operand = float_operand(operand, "primitive finite predicate")?;
                    if *result != BodyType::Scalar(ScalarType::Bool) {
                        return Err(OracleError::Invalid(
                            "the finite predicate result is Boolean".to_owned(),
                        ));
                    }
                    Value::Bool(!matches!(
                        decode_class(operand.ty, &operand.bits).0,
                        Class::Infinity | Class::NotNumber
                    ))
                }
            }
        }
        // Every remaining node fails closed in this increment, each under
        // its own wire spelling.
        // The resolved float direct call: the reference-pinned callee body
        // evaluates in its own scope over the projected arguments. The
        // classifier supplies the table over an acyclic resolved closure,
        // so the recursion terminates; an unresolved reference fails closed
        // under the node's own wire spelling.
        Expression::FloatDirectCall { reference, arguments, .. } => {
            let callee = env.float_callees.get(&(
                reference.impl_hash.clone(),
                reference.required_contract_hash.clone(),
            )).ok_or_else(|| OracleError::Unsupported { node: "float_direct_call" })?;
            if callee.parameters.len() != arguments.len() {
                return Err(OracleError::Invalid(
                    "float direct call argument count mismatch".to_owned(),
                ));
            }
            let mut callee_bindings = BTreeMap::new();
            for (position, argument) in arguments.iter().enumerate() {
                let id = u32::try_from(position).expect("argument counts fit u32");
                let value = value_of!(evaluate(argument, bindings, coverage, env)?);
                check_type(&callee.parameters[position], &value)?;
                callee_bindings.insert(id, value);
            }
            match evaluate_flow(&callee.statements, &mut callee_bindings, coverage, env)? {
                Flow::Exit(value) => value,
                Flow::Fail(error) => return Ok(Flow::Fail(error)),
                Flow::Normal(_) | Flow::Break | Flow::Continue => {
                    return Err(OracleError::Invalid(
                        "the float direct call callee diverged".to_owned(),
                    ));
                }
            }
        }
        Expression::DirectCall { .. } => return Err(OracleError::Unsupported { node: "direct_call" }),
        Expression::PackageCall { .. } => return Err(OracleError::Unsupported { node: "package_call" }),
        Expression::ByteString { .. } => return Err(OracleError::Unsupported { node: "byte_string" }),
        Expression::InterfaceCall { .. } => return Err(OracleError::Unsupported { node: "interface_call" }),
        Expression::SharedCStrMatch { .. } | Expression::LiteralCStrMatch { .. } => return Err(OracleError::Unsupported { node: "literal_c_str_match" }),
        Expression::LayoutQuery { .. } => return Err(OracleError::Unsupported { node: "layout_query" }),
        Expression::RecordLiteral { .. } => return Err(OracleError::Unsupported { node: "record_literal" }),
        Expression::FieldAccess { .. } => return Err(OracleError::Unsupported { node: "field_access" }),
        Expression::MethodCall { .. } => return Err(OracleError::Unsupported { node: "method_call" }),
        Expression::IntegerConversion { source, target, mode, operand } => match mode {
            ConversionMode::Proof => {
                // Proof mode relies on the fits precondition; the oracle
                // re-checks it fail closed. The bits keep the source width
                // and are reinterpreted at the target width.
                let value = integer_of(value_of!(evaluate(operand, bindings, coverage, env)?))?;
                if value.0 != *source {
                    return Err(OracleError::Invalid("integer conversion source type mismatch".to_owned()));
                }
                let (_, source_width) = integer_shape(*source)?;
                let (_, target_width) = integer_shape(*target)?;
                let bits = (value.1 as u128) & bits_mask(source_width);
                let converted = reinterpret_bits(*target, target_width, bits);
                if !integer_fits(*target, converted) {
                    return Err(OracleError::Invalid(
                        "a proof-mode integer conversion ran outside its range precondition".to_owned(),
                    ));
                }
                Value::Integer(*target, converted)
            }
            _ => return Err(OracleError::Unsupported { node: "integer_conversion (runtime/disable)" }),
        },
        Expression::Await { .. } => return Err(OracleError::Unsupported { node: "await" }),
        Expression::CallbackCall { .. } => return Err(OracleError::Unsupported { node: "callback_call" }),
        Expression::Closure { .. } => return Err(OracleError::Unsupported { node: "closure" }),
        Expression::FromFn { .. } => return Err(OracleError::Unsupported { node: "from_fn" }),
        Expression::IntoIter { .. } => return Err(OracleError::Unsupported { node: "into_iter" }),
        Expression::TryValues { .. } => return Err(OracleError::Unsupported { node: "allocation_try_values" }),
        // The SIMD family has no oracle models in this increment: the nodes
        // fail closed under their wire spellings, exactly like the other
        // unmodeled forms.
        Expression::SimdLoad { .. } => return Err(OracleError::Unsupported { node: "simd_load" }),
        Expression::SimdAddSat { .. } => return Err(OracleError::Unsupported { node: "simd_add_sat" }),
        Expression::SimdStore { .. } => return Err(OracleError::Unsupported { node: "simd_store" }),
        Expression::VectorFromArray { .. } => return Err(OracleError::Unsupported { node: "vector_from_array" }),
        Expression::VectorToArray { .. } => return Err(OracleError::Unsupported { node: "vector_to_array" }),
        Expression::CpuSupports { feature } if feature == "f16c" => {
            Value::Bool(env.linux_x86_64_f16c.ok_or(OracleError::Unsupported { node: "cpu_supports" })?)
        }
        Expression::CpuSupports { .. } => return Err(OracleError::Unsupported { node: "cpu_supports" }),
        Expression::AsmXmmU64 { .. } => return Err(OracleError::Unsupported { node: "asm_xmm_u64" }),
        Expression::AsmXmmV128 { .. } => return Err(OracleError::Unsupported { node: "asm_xmm_v128" }),
        Expression::AsmRegU32 { .. } => return Err(OracleError::Unsupported { node: "asm_reg_u32" }),
    };
    Ok(Flow::Normal(value))
}

// ---------------------------------------------------------------------------
// Float operation semantics
// ---------------------------------------------------------------------------

/// One same-format IEEE arithmetic operation with a single nearest-even
/// rounding step in the operand format.
fn float_arithmetic(operator: FloatOperator, left: &FloatVal, right: &FloatVal) -> Result<FloatVal, OracleError> {
    let ty = left.ty;
    if ty != right.ty {
        return Err(OracleError::Invalid("mixed float formats fail closed".to_owned()));
    }
    let (left_class, left_negative) = decode_class(ty, &left.bits);
    let (right_class, right_negative) = decode_class(ty, &right.bits);
    // A NaN operand propagates: computed origin, payload unobserved in
    // F32/F64, canonical in the pinned formats.
    if left_class == Class::NotNumber || right_class == Class::NotNumber {
        return Ok(FloatVal::computed_nan(ty));
    }
    let left_value = exact_value(ty, &left.bits);
    let right_value = exact_value(ty, &right.bits);
    let finite_pair = |value: &(Option<Rational>, Option<Rational>)| {
        matches!(value, (Some(_), Some(_)))
    };
    let bits = match operator {
        FloatOperator::Add | FloatOperator::Subtract => {
            if !finite_pair(&(left_value.clone(), right_value.clone())) {
                return Ok(infinite_add_subtract(
                    ty,
                    operator,
                    &left_class,
                    left_negative,
                    &right_class,
                    right_negative,
                ));
            }
            let left_value = left_value.expect("checked finite");
            let right_value = right_value.expect("checked finite");
            let exact = if operator == FloatOperator::Add {
                left_value.add(&right_value)
            } else {
                left_value.subtract(&right_value)
            };
            // The sum of opposite signs is +0; the sum of two negative
            // zeros stays -0 and subtraction negates the right operand.
            let negative = if exact.is_zero() {
                let zero_operands = left_class == Class::Zero && right_class == Class::Zero;
                let right_effective_negative = if operator == FloatOperator::Subtract && zero_operands {
                    !right_negative
                } else {
                    right_negative
                };
                zero_operands && left_negative && right_effective_negative
            } else {
                exact.negative()
            };
            encode_exact(ty, &exact, negative, false)?
        }
        FloatOperator::Multiply => {
            let negative = left_negative != right_negative;
            match (left_value, right_value) {
                (Some(left_value), Some(right_value)) => {
                    let exact = left_value.multiply(&right_value);
                    encode_exact(ty, &exact, negative, false)?
                }
                _ => {
                    // Zero times an infinity is the invalid operation;
                    // every other product with an infinite operand stays
                    // infinite.
                    if left_class == Class::Zero || right_class == Class::Zero {
                        return Ok(FloatVal::computed_nan(ty));
                    }
                    set_sign_bits(ty, positive_infinity(ty), negative)
                }
            }
        }
        FloatOperator::Divide => {
            let negative = left_negative != right_negative;
            match (left_value, right_value) {
                (Some(left_value), Some(right_value)) => {
                    let exact = if right_value.is_zero() {
                        if left_value.is_zero() {
                            // Zero over zero is the invalid operation.
                            return Ok(FloatVal::computed_nan(ty));
                        }
                        // A nonzero dividend over a zero divisor is a
                        // signed infinity.
                        None
                    } else {
                        left_value.divide(&right_value)
                    };
                    match exact {
                        Some(exact) if exact.is_zero() => set_sign_bits(ty, zero_bits(ty), negative),
                        Some(exact) => encode_exact(ty, &exact, negative, false)?,
                        None => set_sign_bits(ty, positive_infinity(ty), negative),
                    }
                }
                _ => {
                    // Infinite over infinite is the invalid operation; a
                    // finite or zero dividend over an infinite divisor is a
                    // signed zero; every other quotient with an infinite
                    // dividend stays infinite.
                    if left_class == Class::Infinity && right_class == Class::Infinity {
                        return Ok(FloatVal::computed_nan(ty));
                    }
                    if right_class == Class::Infinity {
                        set_sign_bits(ty, zero_bits(ty), negative)
                    } else {
                        set_sign_bits(ty, positive_infinity(ty), negative)
                    }
                }
            }
        }
    };
    Ok(FloatVal::exact(ty, bits))
}

/// The infinite-operand rule for addition and subtraction: opposite
/// infinities produce NaN, matching infinities and infinity-finite pairs
/// stay infinite.
fn infinite_add_subtract(
    ty: FloatType,
    operator: FloatOperator,
    left_class: &Class,
    left_negative: bool,
    right_class: &Class,
    right_negative: bool,
) -> FloatVal {
    let right_effective_negative =
        if operator == FloatOperator::Subtract { !right_negative } else { right_negative };
    if *left_class == Class::Infinity && *right_class == Class::Infinity && left_negative != right_effective_negative
    {
        return FloatVal::computed_nan(ty);
    }
    let negative = if *left_class == Class::Infinity { left_negative } else { right_effective_negative };
    FloatVal::exact(ty, set_sign_bits(ty, positive_infinity(ty), negative))
}

/// One numeric float-to-float conversion: the exact source value rounds
/// once, directly in the target format, with gradual underflow and the
/// target's overflow rule.
fn float_cast(target: FloatType, operand: &FloatVal) -> Result<FloatVal, OracleError> {
    let (class, negative) = decode_class(operand.ty, &operand.bits);
    match class {
        // Every NaN input yields the destination's positive canonical NaN;
        // in F32/F64 only the class is observable.
        Class::NotNumber => Ok(FloatVal::computed_nan(target)),
        Class::Infinity => {
            if format_of(target).overflow_nan {
                Ok(FloatVal::exact(target, canonical_nan(target)))
            } else {
                Ok(FloatVal::exact(target, set_sign_bits(target, positive_infinity(target), negative)))
            }
        }
        Class::Zero => Ok(FloatVal::exact(target, set_sign_bits(target, zero_bits(target), negative))),
        Class::Finite(..) => {
            let value = exact_value(operand.ty, &operand.bits).expect("a finite class decodes");
            let bits = encode_exact(target, &value, negative, true)?;
            Ok(FloatVal::exact(target, bits))
        }
    }
}

/// IEEE square root: the one operation the standard defines as correctly
/// rounded, so the exact rational root rounds once through the same
/// nearest-even engine. The exact value `s = sqrt(p/q)` is bracketed by an
/// integer square root with guard bits: `t = floor(sqrt(p*q*4^g))` gives
/// `t ≤ s*q*2^g < t+1`, so the approximation `t/(q*2^g)` stays within
/// `2^-g` of `s` — far below the distance between any irrational `s` and
/// the nearest dyadic rounding midpoint (`|s - m| ≥ 1/(q*(s+m))`), while an
/// exactly representable root keeps the approximation exact and lets the
/// tie rule decide.
fn float_sqrt(operand: &FloatVal) -> Result<FloatVal, OracleError> {
    let ty = operand.ty;
    let (class, negative) = decode_class(ty, &operand.bits);
    match class {
        Class::NotNumber => Ok(FloatVal::computed_nan(ty)),
        // sqrt(-0) is -0; every other zero keeps its sign.
        Class::Zero => Ok(FloatVal::exact(ty, set_sign_bits(ty, zero_bits(ty), negative))),
        Class::Infinity => {
            if negative {
                // A negative infinity operand is the invalid operation.
                Ok(FloatVal::computed_nan(ty))
            } else {
                Ok(FloatVal::exact(ty, positive_infinity(ty)))
            }
        }
        Class::Finite(..) => {
            let value = exact_value(ty, &operand.bits).expect("a finite class decodes");
            if value.negative() {
                // A negative finite operand is the invalid operation.
                return Ok(FloatVal::computed_nan(ty));
            }
            let format = format_of(ty);
            let guard = u64::from(format.precision)
                + 2 * u64::try_from(format.max_exponent - format.min_exponent)
                    .expect("the exponent span fits u64")
                + 32;
            let product = &value.numerator * &value.denominator << (2 * guard as usize);
            let root = integer_sqrt(&product);
            let approx = Rational::new(root, &value.denominator << guard as usize);
            let rounded = round_nearest_even(&format, &approx);
            let bits = encode_rounded(ty, rounded, false, false)?;
            Ok(FloatVal::exact(ty, bits))
        }
    }
}

/// Floor square root of a nonnegative integer by Newton iteration on the
/// exact integer domain; the oracle carries no float math anywhere.
fn integer_sqrt(value: &BigInt) -> BigInt {
    debug_assert!(value.sign() != Sign::Minus, "the integer square root runs over nonnegative values");
    if *value < BigInt::from(2) {
        return value.clone();
    }
    // An overestimate above the true root: Newton then decreases to the
    // floor root and stops at the first non-decreasing step.
    let mut guess = BigInt::from(1) << (value.bits() / 2 + 1);
    loop {
        let next = (&guess + value / &guess) >> 1u32;
        if next >= guess {
            break;
        }
        guess = next;
    }
    guess
}

/// Encode one exact signed rational into canonical bits with one
/// nearest-even rounding step.
fn encode_exact(ty: FloatType, value: &Rational, negative: bool, reject_f80_overflow: bool) -> Result<Bits, OracleError> {
    if value.is_zero() {
        return Ok(set_sign_bits(ty, zero_bits(ty), negative));
    }
    let rounded = round_nearest_even(&format_of(ty), value);
    encode_rounded(ty, rounded, negative, reject_f80_overflow)
}

/// IEEE comparisons: signed zeros compare equal, NaN compares unequal to
/// every value and makes every ordered comparison false.
fn float_compare(operator: Comparison, left: &FloatVal, right: &FloatVal) -> bool {
    let (left_class, _) = decode_class(left.ty, &left.bits);
    let (right_class, _) = decode_class(right.ty, &right.bits);
    if left_class == Class::NotNumber || right_class == Class::NotNumber {
        return operator == Comparison::NotEqual;
    }
    if left.ty != right.ty {
        // Mixed formats fail closed at admission; comparisons never see
        // them.
        panic!("mixed float formats fail closed");
    }
    let order = if left_class == Class::Zero && right_class == Class::Zero {
        Ordering::Equal
    } else {
        match (exact_value(left.ty, &left.bits), exact_value(right.ty, &right.bits)) {
            (Some(left_value), Some(right_value)) => left_value.compare(&right_value),
            (finite_left, finite_right) => {
                // At least one operand is infinite: infinities order by
                // sign; matching infinities compare equal.
                let left_negative = left_is_negative(left);
                let right_negative = right_is_negative(right);
                match (finite_left.is_some(), finite_right.is_some()) {
                    (false, false) => {
                        if left_negative == right_negative {
                            Ordering::Equal
                        } else if left_negative {
                            Ordering::Less
                        } else {
                            Ordering::Greater
                        }
                    }
                    (false, true) => {
                        if left_negative {
                            Ordering::Less
                        } else {
                            Ordering::Greater
                        }
                    }
                    (true, false) => {
                        if right_negative {
                            Ordering::Greater
                        } else {
                            Ordering::Less
                        }
                    }
                    (true, true) => unreachable!("the exact pair case returned"),
                }
            }
        }
    };
    match operator {
        Comparison::Equal => order == Ordering::Equal,
        Comparison::NotEqual => order != Ordering::Equal,
        Comparison::Less => order == Ordering::Less,
        Comparison::LessOrEqual => order != Ordering::Greater,
        Comparison::Greater => order == Ordering::Greater,
        Comparison::GreaterOrEqual => order != Ordering::Less,
    }
}

/// Exact widening of a fixed-width integer to F80. Every value up to 64
/// bits widens exactly.
fn f80_from_integer(ty: ScalarType, value: i128) -> FloatVal {
    if !integer_fits(ty, value) {
        panic!("F80 integer widening runs over an in-range value");
    }
    if value == 0 {
        return FloatVal::exact(FloatType::F80, zero_bits(FloatType::F80));
    }
    let negative = value < 0;
    let magnitude = value.unsigned_abs();
    let exponent = 127 - u32::from(magnitude.leading_zeros());
    let significand = magnitude << (63 - exponent);
    let significand = u64::try_from(significand).expect("a widened integer fits the 64-bit significand");
    let field = u16::try_from(i64::from(exponent) + 16383).expect("integer widening stays in the exponent range");
    FloatVal::exact(
        FloatType::F80,
        Bits::Wide(field | if negative { 0x8000 } else { 0 }, significand),
    )
}

/// The integral value of a floating operand: finite, exact and representable,
/// or `None` for specials, fractions and out-of-range magnitudes. Both
/// zeros are the integral zero.
fn exact_integral(operand: &FloatVal) -> Option<i128> {
    let (class, negative) = decode_class(operand.ty, &operand.bits);
    if class == Class::Zero {
        return Some(0);
    }
    let Class::Finite(exponent, significand) = class else {
        return None;
    };
    let magnitude = if exponent >= 0 {
        significand << exponent as usize
    } else {
        let drop = (-exponent) as usize;
        if &significand % &(BigInt::from(1) << drop) != BigInt::from(0) {
            return None;
        }
        significand >> drop
    };
    let Ok(value) = i128::try_from(magnitude) else {
        return None;
    };
    Some(if negative { -value } else { value })
}

// ---------------------------------------------------------------------------
// Word semantics
// ---------------------------------------------------------------------------

/// One word operand: a scalar integer word or the word-only U128 surface.
struct WordTerm {
    scalar: ScalarType,
    width: u32,
    signed: bool,
    value: i128,
    u128_bits: Option<u128>,
}

impl WordTerm {
    fn is_u128(&self) -> bool {
        self.u128_bits.is_some()
    }

    /// The logical value reinterpreted from the low width bits.
    fn shift(&self, left_shift: bool, count: u64) -> i128 {
        let count = u32::try_from(count).expect("shift counts stay below 128");
        let bits = (self.value as u128) & bits_mask(self.width);
        let shifted = if left_shift {
            bits << count
        } else if self.signed {
            // Sign-fill: arithmetic shift over the sign-extended value.
            (sign_extend(bits, self.width) >> count) as u128
        } else {
            bits >> count
        };
        reinterpret_bits(self.scalar, self.width, shifted)
    }

    fn shift_u128(&self, left_shift: bool, count: u64) -> u128 {
        let bits = self.u128_bits.expect("the U128 word surface");
        if left_shift {
            bits << count
        } else {
            bits >> count
        }
    }
}

fn bits_mask(width: u32) -> u128 {
    if width >= 128 {
        u128::MAX
    } else {
        (1u128 << width) - 1
    }
}

fn sign_extend(bits: u128, width: u32) -> i128 {
    if width >= 128 {
        return bits as i128;
    }
    let shift = 128 - width;
    ((bits << shift) as i128) >> shift
}

fn reinterpret_bits(scalar: ScalarType, width: u32, bits: u128) -> i128 {
    let low = bits & bits_mask(width);
    if !matches!(scalar, ScalarType::I8 | ScalarType::I16 | ScalarType::I32 | ScalarType::I64) || width >= 128 {
        return low as i128;
    }
    let sign_bit = 1u128 << (width - 1);
    if low & sign_bit != 0 {
        (low as i128) - (1i128 << width)
    } else {
        low as i128
    }
}

fn word_operand(value: Value) -> Result<WordTerm, OracleError> {
    match value {
        Value::Integer(ty, number) => {
            if !integer_fits(ty, number) {
                return Err(OracleError::Invalid("word operands stay in their range".to_owned()));
            }
            let (signed, width) = integer_shape(ty)?;
            Ok(WordTerm { scalar: ty, width, signed, value: number, u128_bits: None })
        }
        Value::Word128(bits) => Ok(WordTerm {
            scalar: ScalarType::U64,
            width: 128,
            signed: false,
            value: 0,
            u128_bits: Some(bits),
        }),
        _ => Err(OracleError::Invalid("word operations run over integer words".to_owned())),
    }
}

/// Bit-level word reinterpretation: equal widths keep every bit, narrowing
/// keeps the low target bits, widening extends by the source signedness,
/// and a width change with mismatched signedness fails closed.
fn word_cast(source: WordType, target: WordType, word: WordTerm) -> Result<Value, OracleError> {
    let source_width = word_width(source);
    let target_width = word_width(target);
    if source_width != word.width {
        return Err(OracleError::Invalid("word cast source width mismatch".to_owned()));
    }
    if source_width != target_width && word.signed != word_signed(source) {
        return Err(OracleError::Invalid("word cast source signedness mismatch".to_owned()));
    }
    let bits = word.u128_bits.unwrap_or((word.value as u128) & bits_mask(source_width));
    let extended = if source_width == target_width {
        bits
    } else if source_width > target_width {
        bits & bits_mask(target_width)
    } else if word.signed && (bits >> (source_width - 1)) & 1 == 1 {
        // Widening extends by the source signedness: the span between the
        // source width and the target width fills with sign ones while the
        // low source bits stay.
        bits | (bits_mask(target_width) & !bits_mask(source_width))
    } else {
        bits
    };
    if target == WordType::U128 {
        return Ok(Value::Word128(extended));
    }
    let scalar = scalar_of_word(target);
    Ok(Value::Integer(scalar, reinterpret_bits(scalar, target_width, extended)))
}

fn word_width(word: WordType) -> u32 {
    match word {
        WordType::I8 | WordType::U8 => 8,
        WordType::I16 | WordType::U16 => 16,
        WordType::I32 | WordType::U32 => 32,
        WordType::I64 | WordType::U64 => 64,
        WordType::U128 => 128,
    }
}

fn word_signed(word: WordType) -> bool {
    matches!(word, WordType::I8 | WordType::I16 | WordType::I32 | WordType::I64)
}

fn scalar_of_word(word: WordType) -> ScalarType {
    match word {
        WordType::I8 => ScalarType::I8,
        WordType::I16 => ScalarType::I16,
        WordType::I32 => ScalarType::I32,
        WordType::I64 => ScalarType::I64,
        WordType::U8 => ScalarType::U8,
        WordType::U16 => ScalarType::U16,
        WordType::U32 => ScalarType::U32,
        WordType::U64 => ScalarType::U64,
        WordType::U128 => ScalarType::U64,
    }
}

fn bits_word_scalar(ty: FloatType) -> ScalarType {
    match ty {
        FloatType::F16 => ScalarType::U16,
        FloatType::F32 => ScalarType::U32,
        FloatType::F64 => ScalarType::U64,
        FloatType::F8E4M3FN | FloatType::F8E5M2 => ScalarType::U8,
        FloatType::F80 => ScalarType::U64,
    }
}

/// The unsigned word operand of a bit reinterpretation, checked against
/// the float format's word width.
fn word_bits_operand(value: Value, ty: FloatType) -> Result<u64, OracleError> {
    let expected = bits_word_scalar(ty);
    match value {
        Value::Integer(scalar, number) if scalar == expected && number >= 0 => {
            u64::try_from(number).map_err(|_| OracleError::Invalid("bit words are unsigned".to_owned()))
        }
        _ => Err(OracleError::Invalid("float from_bits carries the format's unsigned word".to_owned())),
    }
}

fn fixed_word_operand(value: Value, expected: ScalarType) -> Result<u64, OracleError> {
    match value {
        Value::Integer(scalar, number) if scalar == expected && number >= 0 => {
            u64::try_from(number).map_err(|_| OracleError::Invalid("F80 words are unsigned".to_owned()))
        }
        _ => Err(OracleError::Invalid(format!("F80 words carry {expected:?} operands"))),
    }
}

fn bitwise(
    left: &Expression,
    right: &Expression,
    bindings: &mut BTreeMap<u32, Value>,
    coverage: &mut Coverage,
    env: &Evaluation<'_>,
    combine: impl Fn(u128, u128) -> u128,
) -> Result<Flow, OracleError> {
    let left = match evaluate(left, bindings, coverage, env)? {
        Flow::Normal(value) => value,
        other => return Ok(other),
    };
    let right = match evaluate(right, bindings, coverage, env)? {
        Flow::Normal(value) => value,
        other => return Ok(other),
    };
    let left = word_operand(left)?;
    let right = word_operand(right)?;
    if left.is_u128() || right.is_u128() {
        // The word-only U128 joins bit operations.
        if !left.is_u128() || !right.is_u128() {
            return Err(OracleError::Invalid("bitwise operands share their word type".to_owned()));
        }
        return Ok(Flow::Normal(Value::Word128(combine(
            left.u128_bits.expect("checked U128"),
            right.u128_bits.expect("checked U128"),
        ))));
    }
    if left.scalar != right.scalar {
        return Err(OracleError::Invalid("bitwise operands share their word type".to_owned()));
    }
    let combined = combine(
        (left.value as u128) & bits_mask(left.width),
        (right.value as u128) & bits_mask(right.width),
    );
    Ok(Flow::Normal(Value::Integer(left.scalar, reinterpret_bits(left.scalar, left.width, combined))))
}

/// Literal bits in canonical word form. F80 keeps its pair; the integer-bit
/// rule is re-checked fail closed.
fn literal_bits(ty: FloatType, bits: &FloatLiteralBits) -> Result<Bits, OracleError> {
    let decoded = match (ty, bits) {
        (FloatType::F16, FloatLiteralBits::U16(word)) => Bits::Word(u64::from(*word)),
        (FloatType::F32, FloatLiteralBits::U32(word)) => Bits::Word(u64::from(*word)),
        (FloatType::F64, FloatLiteralBits::U64(word)) => Bits::Word(*word),
        (FloatType::F8E4M3FN | FloatType::F8E5M2, FloatLiteralBits::U8(word)) => Bits::Word(u64::from(*word)),
        (FloatType::F80, FloatLiteralBits::F80 { sign_exponent, significand }) => {
            if !f80_words_canonical(*sign_exponent, *significand) {
                return Err(OracleError::Invalid("noncanonical F80 word pair in a literal".to_owned()));
            }
            Bits::Wide(*sign_exponent, *significand)
        }
        _ => return Err(OracleError::Invalid("float literal bits do not match the format".to_owned())),
    };
    decode_class(ty, &decoded);
    Ok(decoded)
}

/// Integer and Boolean comparisons over oracle values.
fn compare_values(operator: Comparison, left: &Value, right: &Value) -> Result<bool, OracleError> {
    match (left, right) {
        (Value::Integer(left_ty, left_value), Value::Integer(right_ty, right_value)) => {
            if !left_ty.is_integer() || !right_ty.is_integer() {
                return Err(OracleError::Invalid("comparisons share their scalar type".to_owned()));
            }
            // Word comparisons order the logical values; mixed widths
            // compare exactly.
            Ok(match operator {
                Comparison::Equal => left_value == right_value,
                Comparison::NotEqual => left_value != right_value,
                Comparison::Less => left_value < right_value,
                Comparison::LessOrEqual => left_value <= right_value,
                Comparison::Greater => left_value > right_value,
                Comparison::GreaterOrEqual => left_value >= right_value,
            })
        }
        (Value::Bool(left), Value::Bool(right)) => Ok(match operator {
            Comparison::Equal => left == right,
            Comparison::NotEqual => left != right,
            _ => return Err(OracleError::Invalid("ordered comparisons over booleans fail closed".to_owned())),
        }),
        _ => Err(OracleError::Invalid("comparisons share their scalar type".to_owned())),
    }
}

// ---------------------------------------------------------------------------
// Integer helpers
// ---------------------------------------------------------------------------

/// This oracle has no target ABI and can only interpret fixed-width integers.
fn integer_shape(ty: ScalarType) -> Result<(bool, u32), OracleError> {
    Ok(match ty {
        ScalarType::Bool | ScalarType::IWord | ScalarType::UWord => {
            return Err(OracleError::Invalid("expected a fixed-width integer".to_owned()))
        }
        ScalarType::I8 => (true, 8),
        ScalarType::I16 => (true, 16),
        ScalarType::I32 => (true, 32),
        ScalarType::I64 => (true, 64),
        ScalarType::U8 => (false, 8),
        ScalarType::U16 => (false, 16),
        ScalarType::U32 => (false, 32),
        ScalarType::U64 => (false, 64),
        ScalarType::Usize => (false, 64),
    })
}

fn integer_bounds(ty: ScalarType) -> Option<(i128, i128)> {
    let (signed, width) = integer_shape(ty).ok()?;
    let limit = 1_i128 << (if signed { width - 1 } else { width });
    Some((if signed { -limit } else { 0 }, limit - 1))
}

fn left_is_negative(value: &FloatVal) -> bool {
    decode_class(value.ty, &value.bits).1
}

fn right_is_negative(value: &FloatVal) -> bool {
    decode_class(value.ty, &value.bits).1
}

fn integer_fits(ty: ScalarType, value: i128) -> bool {
    integer_bounds(ty).is_some_and(|(low, high)| value >= low && value <= high)
}

#[test]
fn floating_oracle_refuses_unresolved_machine_words() {
    for ty in [ScalarType::IWord, ScalarType::UWord] {
        assert!(integer_shape(ty).is_err());
        assert!(!integer_fits(ty, 0));
        assert!(integer_of(Value::Integer(ty, 0)).is_err());
        assert!(word_operand(Value::Integer(ty, 0)).is_err());
    }
}

fn integer_of(value: Value) -> Result<(ScalarType, i128), OracleError> {
    match value {
        Value::Integer(ty, number) => {
            integer_shape(ty)?;
            Ok((ty, number))
        }
        other => Err(OracleError::Invalid(format!("expected an integer operand; got {other:?}"))),
    }
}

fn float_operand(value: Value, what: &'static str) -> Result<FloatVal, OracleError> {
    match value {
        Value::Float(value) => Ok(value),
        other => Err(OracleError::Invalid(format!("{what} requires float operands; got {other:?}"))),
    }
}

fn f80_operand(value: Value) -> Result<FloatVal, OracleError> {
    let value = float_operand(value, "the F80 word operation")?;
    if value.ty == FloatType::F80 {
        Ok(value)
    } else {
        Err(OracleError::Invalid("the operation requires an F80 operand".to_owned()))
    }
}

// ---------------------------------------------------------------------------
// Equivalence tests (task 018, increment 1)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod equivalence_tests {
    use super::*;
    use llmlang_spg::canonical_ast::{
        project_float_ir, AuthoredExpression as Ax, AuthoredMatchArm, AuthoredPattern as Ap,
        AuthoredPlace as APlace, AuthoredStatement as Ast, OwnerBorrow, OwnerKind, ScalarBody,
    };
    use crate::float_verification::{block, Reader, Tail};
    use serde_json::Value as Json;

    /// The runtime small-float types of the hosted profile, included under
    /// test exactly like the native translation unit includes them
    /// (precedent: native_local_tasks).
    include!("native_small_float.rs");

    /// The x87 F80 runtime type; the asm path exists on x86-64 hosts.
    #[cfg(target_arch = "x86_64")]
    include!("native_f80.rs");

    fn float_surface(ty: FloatType) -> BodyType {
        BodyType::Float(ty)
    }

    fn scalar_surface(ty: ScalarType) -> BodyType {
        BodyType::Scalar(ty)
    }

    fn word_body_type(word: &str) -> BodyType {
        if word == "U128" {
            BodyType::U128
        } else {
            BodyType::Scalar(scalar_of_word_spelling(word))
        }
    }

    fn scalar_of_word_spelling(word: &str) -> ScalarType {
        match word {
            "I8" => ScalarType::I8,
            "I16" => ScalarType::I16,
            "I32" => ScalarType::I32,
            "I64" => ScalarType::I64,
            "U8" => ScalarType::U8,
            "U16" => ScalarType::U16,
            "U32" => ScalarType::U32,
            "U64" => ScalarType::U64,
            "Usize" => ScalarType::Usize,
            other => panic!("unknown word spelling {other}"),
        }
    }

    fn parse_bits(text: &str) -> u128 {
        u128::from_str_radix(text, 16).expect("vector bits are hexadecimal")
    }

    fn parse_compact(fmt: FloatType, text: &str) -> Bits {
        Bits::Word(parse_bits(text) as u64)
    }

    /// Reinterpret one unsigned bit pattern at a signedness/width.
    fn reinterpret_for_test(scalar: ScalarType, width: u32, bits: u128) -> i128 {
        let low = bits & bits_mask(width);
        if !matches!(scalar, ScalarType::I8 | ScalarType::I16 | ScalarType::I32 | ScalarType::I64) {
            return low as i128;
        }
        let sign_bit = 1u128 << (width - 1);
        if low & sign_bit != 0 {
            (low as i128) - (1i128 << width)
        } else {
            low as i128
        }
    }

    fn signedness_of(scalar: ScalarType) -> (u32, bool) {
        match scalar {
            ScalarType::I8 => (8, true),
            ScalarType::I16 => (16, true),
            ScalarType::I32 => (32, true),
            ScalarType::I64 => (64, true),
            ScalarType::U8 => (8, false),
            ScalarType::U16 => (16, false),
            ScalarType::U32 => (32, false),
            ScalarType::U64 => (64, false),
            ScalarType::Usize => (64, false),
            ScalarType::Bool | ScalarType::IWord | ScalarType::UWord => {
                panic!("word vectors require fixed-width integers")
            }
        }
    }

    fn parse_float_operand(fmt: FloatType, operand: &Json) -> FloatVal {
        match operand {
            Json::Object(fields) => {
                assert_eq!(fmt, FloatType::F80, "word-pair operands belong to F80");
                let se = parse_bits(fields["sign_exponent"].as_str().unwrap()) as u16;
                let sig = parse_bits(fields["significand"].as_str().unwrap()) as u64;
                assert!(f80_words_canonical(se, sig), "vector F80 operands stay canonical");
                FloatVal::exact(fmt, Bits::Wide(se, sig))
            }
            Json::String(text) => FloatVal::exact(fmt, parse_compact(fmt, text)),
            other => panic!("unexpected operand encoding: {other:?}"),
        }
    }

    fn parse_word_operand(ty: &str, operand: &Json) -> Value {
        let bits = parse_bits(operand.as_str().unwrap());
        if ty == "U128" {
            return Value::Word128(bits);
        }
        let scalar = scalar_of_word_spelling(ty);
        let (width, _) = signedness_of(scalar);
        Value::Integer(scalar, reinterpret_for_test(scalar, width, bits))
    }

    fn float_literal_name(name: &str) -> Ax {
        Ax::Name(name.to_owned())
    }

    fn integer_literal(ty: ScalarType, value: i128) -> Ax {
        Ax::Integer { ty, value: value.to_string() }
    }

    /// Build and normalize one primitive body from a vector, then evaluate
    /// it with the oracle.
    fn run_vector(vector: &Json) -> (Outcome, Coverage) {
        let kind = vector["kind"].as_str().unwrap();
        let arguments = |names: &[(&str, BodyType)], values: Vec<Value>| {
            assert_eq!(names.len(), values.len(), "vector argument count");
            let parameters = names
                .iter()
                .map(|(name, ty)| ((*name).to_owned(), ty.clone()))
                .collect::<Vec<(String, BodyType)>>();
            (parameters, values)
        };
        let (parameters, arguments, body) = match kind {
            "arithmetic" => {
                let fmt = FloatType::parse(vector["format"].as_str().unwrap()).unwrap();
                let operator = match vector["operator"].as_str().unwrap() {
                    "add" => FloatOperator::Add,
                    "subtract" => FloatOperator::Subtract,
                    "multiply" => FloatOperator::Multiply,
                    "divide" => FloatOperator::Divide,
                    other => panic!("unknown operator {other}"),
                };
                let operands = vector["operands"].as_array().unwrap();
                let values = vec![
                    Value::Float(parse_float_operand(fmt, &operands[0])),
                    Value::Float(parse_float_operand(fmt, &operands[1])),
                ];
                let (parameters, arguments) =
                    arguments(&[("a", float_surface(fmt)), ("b", float_surface(fmt))], values);
                let body = Ast::Return(Ax::FloatArithmetic {
                    operator,
                    left: Box::new(float_literal_name("a")),
                    right: Box::new(float_literal_name("b")),
                });
                (parameters, arguments, vec![body])
            }
            "negate" => {
                let fmt = FloatType::parse(vector["format"].as_str().unwrap()).unwrap();
                let operands = vector["operands"].as_array().unwrap();
                let values = vec![Value::Float(parse_float_operand(fmt, &operands[0]))];
                let (parameters, arguments) = arguments(&[("x", float_surface(fmt))], values);
                let body = Ast::Return(Ax::FloatNegate { operand: Box::new(float_literal_name("x")) });
                (parameters, arguments, vec![body])
            }
            "cast" => {
                let source = FloatType::parse(vector["source"].as_str().unwrap()).unwrap();
                let target = FloatType::parse(vector["target"].as_str().unwrap()).unwrap();
                let operands = vector["operands"].as_array().unwrap();
                let values = vec![Value::Float(parse_float_operand(source, &operands[0]))];
                let (parameters, arguments) =
                    arguments(&[("x", float_surface(source))], values);
                let body = Ast::Return(Ax::FloatCast {
                    source,
                    target,
                    operand: Box::new(float_literal_name("x")),
                });
                (parameters, arguments, vec![body])
            }
            "compare" => {
                let fmt = FloatType::parse(vector["format"].as_str().unwrap()).unwrap();
                let operator = match vector["operator"].as_str().unwrap() {
                    "eq" => Comparison::Equal,
                    "ne" => Comparison::NotEqual,
                    "lt" => Comparison::Less,
                    "gt" => Comparison::Greater,
                    other => panic!("unknown comparison {other}"),
                };
                let operands = vector["operands"].as_array().unwrap();
                let values = vec![
                    Value::Float(parse_float_operand(fmt, &operands[0])),
                    Value::Float(parse_float_operand(fmt, &operands[1])),
                ];
                let (parameters, arguments) =
                    arguments(&[("a", float_surface(fmt)), ("b", float_surface(fmt))], values);
                let body = Ast::Return(Ax::FloatCompare {
                    operator,
                    left: Box::new(float_literal_name("a")),
                    right: Box::new(float_literal_name("b")),
                });
                (parameters, arguments, vec![body])
            }
            "to_bits" => {
                let fmt = FloatType::parse(vector["format"].as_str().unwrap()).unwrap();
                let operands = vector["operands"].as_array().unwrap();
                let values = vec![Value::Float(parse_float_operand(fmt, &operands[0]))];
                let (parameters, arguments) = arguments(&[("x", float_surface(fmt))], values);
                let body = Ast::Return(Ax::FloatToBits { ty: fmt, operand: Box::new(float_literal_name("x")) });
                (parameters, arguments, vec![body])
            }
            "from_bits" => {
                let fmt = FloatType::parse(vector["format"].as_str().unwrap()).unwrap();
                let word = match fmt {
                    FloatType::F16 => ScalarType::U16,
                    FloatType::F32 => ScalarType::U32,
                    FloatType::F64 => ScalarType::U64,
                    FloatType::F8E4M3FN | FloatType::F8E5M2 => ScalarType::U8,
                    FloatType::F80 => panic!("F80 has no single word"),
                };
                let values = vec![parse_word_operand(
                    match word {
                        ScalarType::U16 => "U16",
                        ScalarType::U32 => "U32",
                        ScalarType::U64 => "U64",
                        _ => "U8",
                    },
                    &vector["operands"][0],
                )];
                let (parameters, arguments) = arguments(&[("w", scalar_surface(word))], values);
                let body = Ast::Return(Ax::FloatFromBits { ty: fmt, operand: Box::new(float_literal_name("w")) });
                (parameters, arguments, vec![body])
            }
            "f80_words" => {
                let operand = &vector["operands"][0];
                let se = parse_bits(operand["sign_exponent"].as_str().unwrap()) as u16;
                let sig = parse_bits(operand["significand"].as_str().unwrap()) as u64;
                let values = vec![
                    Value::Integer(ScalarType::U16, i128::from(se)),
                    Value::Integer(ScalarType::U64, sig as i128),
                ];
                let (parameters, arguments) = arguments(
                    &[("se", scalar_surface(ScalarType::U16)), ("sig", scalar_surface(ScalarType::U64))],
                    values,
                );
                let body = Ast::Return(Ax::F80FromWords {
                    sign_exponent: Box::new(float_literal_name("se")),
                    significand: Box::new(float_literal_name("sig")),
                });
                (parameters, arguments, vec![body])
            }
            "f80_extract" => {
                let operand = &vector["operands"][0];
                let se = parse_bits(operand["sign_exponent"].as_str().unwrap()) as u16;
                let sig = parse_bits(operand["significand"].as_str().unwrap()) as u64;
                let values = vec![Value::Float(FloatVal::exact(FloatType::F80, Bits::Wide(se, sig)))];
                let (parameters, arguments) = arguments(&[("x", float_surface(FloatType::F80))], values);
                let extraction = if vector["field"].as_str().unwrap() == "sign_exponent" {
                    Ax::F80SignExponent { operand: Box::new(float_literal_name("x")) }
                } else {
                    Ax::F80Significand { operand: Box::new(float_literal_name("x")) }
                };
                (parameters, arguments, vec![Ast::Return(extraction)])
            }
            "f80_from_integer" => {
                let payload = scalar_of_word_spelling(vector["payload"].as_str().unwrap());
                let value: i128 = vector["operands"][0]["value"].as_str().unwrap().parse().unwrap();
                let (parameters, arguments) =
                    arguments(&[("v", scalar_surface(payload))], vec![Value::Integer(payload, value)]);
                let body = Ast::Return(Ax::F80FromInteger { ty: payload, operand: Box::new(float_literal_name("v")) });
                (parameters, arguments, vec![body])
            }
            "f80_to_integer_checked" | "f80_to_integer_proof" => {
                let payload = scalar_of_word_spelling(vector["payload"].as_str().unwrap());
                let operand = &vector["operands"][0];
                let se = parse_bits(operand["sign_exponent"].as_str().unwrap()) as u16;
                let sig = parse_bits(operand["significand"].as_str().unwrap()) as u64;
                let values = vec![Value::Float(FloatVal::exact(FloatType::F80, Bits::Wide(se, sig)))];
                let (parameters, arguments) = arguments(&[("x", float_surface(FloatType::F80))], values);
                let mode = if kind == "f80_to_integer_checked" {
                    F80ConversionMode::Checked
                } else {
                    F80ConversionMode::Proof
                };
                let body = Ast::Return(Ax::F80ToInteger { ty: payload, mode, operand: Box::new(float_literal_name("x")) });
                (parameters, arguments, vec![body])
            }
            "word_cast" => {
                let source = vector["source"].as_str().unwrap().to_owned();
                let target = vector["target"].as_str().unwrap().to_owned();
                let values = vec![parse_word_operand(&source, &vector["operands"][0])];
                let (parameters, arguments) =
                    arguments(&[("w", word_body_type(&source))], values);
                let body = Ast::Return(Ax::WordCast {
                    source: word_type_of(&source),
                    target: word_type_of(&target),
                    operand: Box::new(float_literal_name("w")),
                });
                (parameters, arguments, vec![body])
            }
            "word_shift" => {
                let ty = vector["format"].as_str().unwrap().to_owned();
                let values = vec![parse_word_operand(&ty, &vector["operands"][0])];
                let (parameters, arguments) = arguments(&[("w", word_body_type(&ty))], values);
                let body = Ast::Return(Ax::WordShift {
                    left_shift: vector["left"].as_bool().unwrap(),
                    operand: Box::new(float_literal_name("w")),
                    count: vector["count"].as_u64().unwrap() as u32,
                });
                (parameters, arguments, vec![body])
            }
            "bitwise" => {
                let ty = vector["format"].as_str().unwrap().to_owned();
                let operands = vector["operands"].as_array().unwrap();
                let values = vec![
                    parse_word_operand(&ty, &operands[0]),
                    parse_word_operand(&ty, &operands[1]),
                ];
                let (parameters, arguments) =
                    arguments(&[("a", word_body_type(&ty)), ("b", word_body_type(&ty))], values);
                let combine = match vector["operator"].as_str().unwrap() {
                    "and" => Ax::BitwiseAnd { left: Box::new(float_literal_name("a")), right: Box::new(float_literal_name("b")) },
                    "or" => Ax::BitwiseOr { left: Box::new(float_literal_name("a")), right: Box::new(float_literal_name("b")) },
                    "xor" => Ax::BitwiseXor { left: Box::new(float_literal_name("a")), right: Box::new(float_literal_name("b")) },
                    other => panic!("unknown bitwise operator {other}"),
                };
                (parameters, arguments, vec![Ast::Return(combine)])
            }
            other => panic!("unknown vector kind {other}"),
        };
        let result = result_surface_of(vector);
        let body = ScalarBody::normalize(&parameters, result, &body)
            .unwrap_or_else(|error| panic!("vector {} normalizes: {error}", vector["id"]));
        let mut bindings = BTreeMap::new();
        for (position, value) in arguments.iter().enumerate() {
            bindings.insert(position as u32, value.clone());
        }
        let (outcome, coverage) = run_with_coverage(&body.statements, &mut bindings, &PrimitiveModels::new())
            .unwrap_or_else(|error| panic!("vector {} evaluates: {error:?}", vector["id"]));
        (outcome, coverage)
    }

    fn word_type_of(spelling: &str) -> WordType {
        match spelling {
            "I8" => WordType::I8,
            "I16" => WordType::I16,
            "I32" => WordType::I32,
            "I64" => WordType::I64,
            "U8" => WordType::U8,
            "U16" => WordType::U16,
            "U32" => WordType::U32,
            "U64" => WordType::U64,
            "U128" => WordType::U128,
            other => panic!("unknown word type {other}"),
        }
    }

    fn result_surface_of(vector: &Json) -> BodyType {
        match vector["kind"].as_str().unwrap() {
            "arithmetic" | "negate" | "cast" | "from_bits" => {
                let ty = vector["format"].as_str().unwrap_or_else(|| vector["target"].as_str().unwrap());
                float_surface(FloatType::parse(ty).unwrap())
            }
            "f80_words" | "f80_from_integer" => float_surface(FloatType::F80),
            "compare" => scalar_surface(ScalarType::Bool),
            "to_bits" => scalar_surface(match vector["format"].as_str().unwrap() {
                "F16" => ScalarType::U16,
                "F32" => ScalarType::U32,
                "F64" => ScalarType::U64,
                "F8E4M3FN" | "F8E5M2" => ScalarType::U8,
                other => panic!("unexpected to_bits format {other}"),
            }),
            "f80_extract" => scalar_surface(match vector["field"].as_str().unwrap() {
                "sign_exponent" => ScalarType::U16,
                _ => ScalarType::U64,
            }),
            "f80_to_integer_checked" => BodyType::Option(Box::new(scalar_surface(
                scalar_of_word_spelling(vector["payload"].as_str().unwrap()),
            ))),
            "f80_to_integer_proof" => {
                scalar_surface(scalar_of_word_spelling(vector["payload"].as_str().unwrap()))
            }
            "word_cast" => word_body_type(vector["target"].as_str().unwrap()),
            "word_shift" | "bitwise" => word_body_type(vector["format"].as_str().unwrap()),
            other => panic!("unexpected vector kind {other}"),
        }
    }


    /// The expected observation of one vector for the oracle channel.
    fn expect_outcome(vector: &Json) -> Outcome {
        let expected = &vector["expected"];
        match expected["kind"].as_str().unwrap() {
            "bits" => {
                if let Some(se) = expected["sign_exponent"].as_str() {
                    let se = parse_bits(se) as u16;
                    let sig = parse_bits(expected["significand"].as_str().unwrap()) as u64;
                    let fmt = result_float_type(vector);
                    return Outcome::Returned(Value::Float(FloatVal::exact(fmt, Bits::Wide(se, sig))));
                }
                let bits = parse_bits(expected["bits"].as_str().unwrap());
                match vector["kind"].as_str().unwrap() {
                    "cast" | "arithmetic" | "negate" | "from_bits" => {
                        let ty = result_float_type(vector);
                        Outcome::Returned(Value::Float(FloatVal::exact(ty, Bits::Word(bits as u64))))
                    }
                    _ => Outcome::Returned(expected_word_value(
                        expected["ty"].as_str().unwrap(),
                        bits,
                    )),
                }
            }
            "nan" => {
                let ty = result_float_type(vector);
                if expected["class"].as_str().unwrap() == "computed" {
                    // Only the quiet-NaN class is observable; the oracle
                    // must flag the payload as unobserved.
                    Outcome::Returned(Value::Float(FloatVal {
                        ty,
                        bits: Bits::Word(0),
                        nan_payload_unobserved: true,
                    }))
                } else if let Some(bits) = expected["bits"].as_str() {
                    Outcome::Returned(Value::Float(FloatVal::exact(
                        ty,
                        Bits::Word(parse_bits(bits) as u64),
                    )))
                } else {
                    Outcome::Returned(Value::Float(FloatVal::exact(
                        ty,
                        Bits::Wide(
                            parse_bits(expected["sign_exponent"].as_str().unwrap()) as u16,
                            parse_bits(expected["significand"].as_str().unwrap()) as u64,
                        ),
                    )))
                }
            }
            "infinity" => {
                let ty = result_float_type(vector);
                let bits = parse_bits(expected["bits"].as_str().unwrap()) as u64;
                Outcome::Returned(Value::Float(FloatVal::exact(ty, Bits::Word(bits))))
            }
            "boolean" => Outcome::Returned(Value::Bool(expected["value"].as_bool().unwrap())),
            "word" => Outcome::Returned(expected_word_value(
                expected["ty"].as_str().unwrap(),
                parse_bits(expected["bits"].as_str().unwrap()),
            )),
            "option" => match expected["value"].as_object() {
                None => Outcome::Returned(Value::OptionValue(None)),
                Some(payload) => {
                    let scalar = scalar_of_word_spelling(payload["ty"].as_str().unwrap());
                    let value: i128 = payload["value"].as_str().unwrap().parse().unwrap();
                    Outcome::Returned(Value::OptionValue(Some(Box::new(Value::Integer(scalar, value)))))
                }
            },
            "integer" => {
                let scalar = scalar_of_word_spelling(expected["ty"].as_str().unwrap());
                let value: i128 = expected["value"].as_str().unwrap().parse().unwrap();
                Outcome::Returned(Value::Integer(scalar, value))
            }
            other => panic!("unknown expected kind {other}"),
        }
    }

    fn result_float_type(vector: &Json) -> FloatType {
        let ty = match vector["kind"].as_str().unwrap() {
            "f80_words" | "f80_from_integer" => "F80",
            other => vector["format"]
                .as_str()
                .unwrap_or_else(|| vector["target"].as_str().unwrap_or_else(|| other)),
        };
        FloatType::parse(ty).unwrap()
    }

    fn expected_word_value(ty: &str, bits: u128) -> Value {
        if ty == "U128" {
            return Value::Word128(bits);
        }
        let scalar = scalar_of_word_spelling(ty);
        let (width, _) = signedness_of(scalar);
        Value::Integer(scalar, reinterpret_for_test(scalar, width, bits))
    }

    /// Two NaN-class observations agree when both flag the payload as
    /// unobserved; everything else compares exactly.
    fn outcomes_agree(actual: &Outcome, expected: &Outcome, vector_id: &str) -> bool {
        match (actual, expected) {
            (Outcome::Returned(Value::Float(actual)), Outcome::Returned(Value::Float(expected))) => {
                if actual.nan_payload_unobserved || expected.nan_payload_unobserved {
                    actual.nan_payload_unobserved == expected.nan_payload_unobserved
                        && actual.ty == expected.ty
                } else {
                    actual == expected
                }
            }
            (actual, expected) => {
                if actual != expected {
                    panic!("vector {vector_id}: oracle returned {actual:?}, expected {expected:?}");
                }
                true
            }
        }
    }

    /// O = P: the independent oracle agrees with the exact-rational
    /// vector set on every core primitive.
    #[test]
    fn canonical_float_primitives_agree_with_exact_rational_vectors() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/float_equivalence_core.json");
        let document: Json = serde_json::from_str(
            &std::fs::read_to_string(&path).expect("the float equivalence vectors"),
        )
        .expect("a JSON vector document");
        let vectors = document["vectors"].as_array().expect("a vector array");
        assert!(vectors.len() >= 1000, "the core vector set stays at the 10^3 scale");
        for vector in vectors {
            let (outcome, _) = run_vector(vector);
            let expected = expect_outcome(vector);
            assert!(
                outcomes_agree(&outcome, &expected, vector["id"].as_str().unwrap()),
                "vector {} diverged",
                vector["id"].as_str().unwrap()
            );
        }
    }

    // -- Runtime channel ----------------------------------------------------

    /// The bits of one runtime observation: exact words, the F80 pair, a
    /// NaN marker, or a Boolean comparison result.
    #[derive(Debug)]
    enum RuntimeObservation {
        CompactWord(u64),
        WideWords(u16, u64),
        NotANumber,
        Boolean(bool),
    }

    fn rt_observation_agrees(expected: &Json, observed: RuntimeObservation, vector_id: &str) {
        match expected["kind"].as_str().unwrap() {
            "boolean" => {
                let RuntimeObservation::Boolean(value) = observed else {
                    panic!("vector {vector_id}: expected a Boolean runtime result");
                };
                assert_eq!(value, expected["value"].as_bool().unwrap(), "vector {vector_id}");
            }
            "nan" => {
                if expected["class"].as_str().unwrap() == "computed" {
                    assert!(
                        matches!(observed, RuntimeObservation::NotANumber),
                        "vector {vector_id}: the runtime result must be NaN, got {observed:?}"
                    );
                } else if let Some(bits) = expected["bits"].as_str() {
                    let RuntimeObservation::CompactWord(word) = observed else {
                        panic!("vector {vector_id}: expected compact canonical NaN bits");
                    };
                    assert_eq!(word, parse_bits(bits) as u64, "vector {vector_id}: canonical NaN bits");
                } else {
                    let RuntimeObservation::WideWords(se, sig) = observed else {
                        panic!("vector {vector_id}: expected the F80 canonical NaN pair");
                    };
                    assert_eq!((se, sig), (0x7fff, 0xc000_0000_0000_0000), "vector {vector_id}");
                }
            }
            _ => {
                // bits and infinity compare exactly.
                if let Some(se) = expected["sign_exponent"].as_str() {
                    let RuntimeObservation::WideWords(word_se, word_sig) = observed else {
                        panic!("vector {vector_id}: expected the F80 word pair");
                    };
                    assert_eq!(
                        (word_se, word_sig),
                        (
                            parse_bits(se) as u16,
                            parse_bits(expected["significand"].as_str().unwrap()) as u64
                        ),
                        "vector {vector_id}"
                    );
                } else {
                    let RuntimeObservation::CompactWord(word) = observed else {
                        panic!("vector {vector_id}: expected one runtime word, got {observed:?}");
                    };
                    assert_eq!(
                        word,
                        parse_bits(expected["bits"].as_str().unwrap()) as u64,
                        "vector {vector_id}"
                    );
                }
            }
        }
    }

    /// O = RT: the oracle agrees with the hosted runtime types on the
    /// vector subset the runtimes cover. F80 narrowing casts have no
    /// runtime form here and are skipped explicitly.
    #[test]
    fn canonical_float_primitives_agree_with_runtime_types() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/float_equivalence_core.json");
        let document: Json = serde_json::from_str(
            &std::fs::read_to_string(&path).expect("the float equivalence vectors"),
        )
        .expect("a JSON vector document");
        let vectors = document["vectors"].as_array().expect("a vector array");
        let f80_runtime = cfg!(target_arch = "x86_64");
        let mut checked = 0usize;
        let mut skipped = 0usize;
        for vector in vectors {
            let id = vector["id"].as_str().unwrap().to_owned();
            let Some((observation, expected)) = runtime_run(vector, f80_runtime) else {
                skipped += 1;
                continue;
            };
            rt_observation_agrees(&expected, observation, &id);
            checked += 1;
        }
        assert!(checked >= 800, "the runtime channel covers most vectors ({checked})");
        // Honest gaps: F80 narrowing casts and integer/word results have no
        // runtime form in this channel.
        assert!(skipped > 0, "the recorded runtime gaps stay visible ({skipped})");
        if !f80_runtime {
            eprintln!("F80 runtime types are absent on this target; the F80 vectors ran oracle-only");
        }
    }

    fn runtime_run(vector: &Json, f80_runtime: bool) -> Option<(RuntimeObservation, Json)> {
        let kind = vector["kind"].as_str().unwrap();
        let expected = vector["expected"].clone();
        let no_runtime = matches!(
            kind,
            "f80_extract" | "f80_from_integer" | "f80_to_integer_checked"
                | "f80_to_integer_proof" | "word_cast" | "word_shift" | "bitwise"
        ) || matches!(expected["kind"].as_str(), Some("word" | "option" | "integer"));
        if no_runtime {
            return None;
        }
        match kind {
            "arithmetic" | "negate" | "compare" | "cast" | "to_bits" | "from_bits" | "f80_words" => {}
            other => return None,
        }
        let operands = vector["operands"].as_array().unwrap();
        match kind {
            "f80_words" => {
                if !f80_runtime {
                    return None;
                }
                let se = parse_bits(operands[0]["sign_exponent"].as_str().unwrap()) as u16;
                let sig = parse_bits(operands[0]["significand"].as_str().unwrap()) as u64;
                let value = F80::from_canonical_words(se, sig);
                let (word_se, word_sig) = value.words();
                Some((RuntimeObservation::WideWords(word_se, word_sig), expected))
            }
            "cast" if vector["source"].as_str().unwrap() == "F80" && vector["target"].as_str().unwrap() != "F80" => {
                // F80 narrowing has no runtime form in this channel.
                None
            }
            "cast" if vector["target"].as_str().unwrap() == "F80" => {
                if !f80_runtime {
                    return None;
                }
                let source = vector["source"].as_str().unwrap();
                let value = match source {
                    "F64" => F80::from_f64(f64::from_bits(parse_bits(operands[0].as_str().unwrap()) as u64)),
                    "F32" => F80::from_f32(f32::from_bits(parse_bits(operands[0].as_str().unwrap()) as u32)),
                    "F16" => F80::from_f64(F16::from_bits(parse_bits(operands[0].as_str().unwrap()) as u16).to_f64()),
                    "F8E4M3FN" => {
                        F80::from_f64(F8E4M3FN::from_bits(parse_bits(operands[0].as_str().unwrap()) as u8).to_f64())
                    }
                    "F8E5M2" => {
                        F80::from_f64(F8E5M2::from_bits(parse_bits(operands[0].as_str().unwrap()) as u8).to_f64())
                    }
                    other => panic!("unexpected cast source {other}"),
                };
                let (se, sig) = value.words();
                Some((RuntimeObservation::WideWords(se, sig), expected))
            }
            "cast" => {
                let source = vector["source"].as_str().unwrap();
                let target = vector["target"].as_str().unwrap();
                let raw = parse_bits(operands[0].as_str().unwrap());
                // The runtime value of the source operand as f64 (exact for
                // every small format).
                let widen = |format: &str| -> f64 {
                    match format {
                        "F64" => f64::from_bits(raw as u64),
                        "F32" => f64::from(f32::from_bits(raw as u32)),
                        "F16" => F16::from_bits(raw as u16).to_f64(),
                        "F8E4M3FN" => F8E4M3FN::from_bits(raw as u8).to_f64(),
                        "F8E5M2" => F8E5M2::from_bits(raw as u8).to_f64(),
                        other => panic!("unexpected format {other}"),
                    }
                };
                let bits = match target {
                    "F64" => (widen(source) as f64).to_bits(),
                    "F32" => (widen(source) as f32).to_bits() as u64,
                    "F16" => F16::from_f64(widen(source)).to_bits() as u64,
                    "F8E4M3FN" => F8E4M3FN::from_f64(widen(source)).to_bits() as u64,
                    "F8E5M2" => F8E5M2::from_f64(widen(source)).to_bits() as u64,
                    other => panic!("unexpected cast target {other}"),
                };
                Some((rt_float_observation(target, bits, &expected), expected))
            }
            "arithmetic" => {
                let fmt = vector["format"].as_str().unwrap();
                let operator = vector["operator"].as_str().unwrap();
                if fmt == "F80" {
                    if !f80_runtime {
                        return None;
                    }
                    let left = F80::from_words(
                        parse_bits(operands[0]["sign_exponent"].as_str().unwrap()) as u16,
                        parse_bits(operands[0]["significand"].as_str().unwrap()) as u64,
                    );
                    let right = F80::from_words(
                        parse_bits(operands[1]["sign_exponent"].as_str().unwrap()) as u16,
                        parse_bits(operands[1]["significand"].as_str().unwrap()) as u64,
                    );
                    let value = match operator {
                        "add" => left + right,
                        "subtract" => left - right,
                        "multiply" => left * right,
                        "divide" => left / right,
                        other => panic!("unknown operator {other}"),
                    };
                    let (se, sig) = value.words();
                    Some((RuntimeObservation::WideWords(se, sig), expected))
                } else {
                    let run = || -> u64 {
                        match fmt {
                            "F32" => {
                                let left = f32::from_bits(parse_bits(operands[0].as_str().unwrap()) as u32);
                                let right = f32::from_bits(parse_bits(operands[1].as_str().unwrap()) as u32);
                                apply_f32(operator, left, right).to_bits() as u64
                            }
                            "F64" => {
                                let left = f64::from_bits(parse_bits(operands[0].as_str().unwrap()) as u64);
                                let right = f64::from_bits(parse_bits(operands[1].as_str().unwrap()) as u64);
                                apply_f64(operator, left, right).to_bits()
                            }
                            "F16" => {
                                let left = F16::from_bits(parse_bits(operands[0].as_str().unwrap()) as u16);
                                let right = F16::from_bits(parse_bits(operands[1].as_str().unwrap()) as u16);
                                match operator {
                                    "add" => (left + right).to_bits() as u64,
                                    "subtract" => (left - right).to_bits() as u64,
                                    "multiply" => (left * right).to_bits() as u64,
                                    "divide" => (left / right).to_bits() as u64,
                                    other => panic!("unknown operator {other}"),
                                }
                            }
                            "F8E4M3FN" => {
                                let left = F8E4M3FN::from_bits(parse_bits(operands[0].as_str().unwrap()) as u8);
                                let right = F8E4M3FN::from_bits(parse_bits(operands[1].as_str().unwrap()) as u8);
                                match operator {
                                    "add" => (left + right).to_bits() as u64,
                                    "subtract" => (left - right).to_bits() as u64,
                                    "multiply" => (left * right).to_bits() as u64,
                                    "divide" => (left / right).to_bits() as u64,
                                    other => panic!("unknown operator {other}"),
                                }
                            }
                            "F8E5M2" => {
                                let left = F8E5M2::from_bits(parse_bits(operands[0].as_str().unwrap()) as u8);
                                let right = F8E5M2::from_bits(parse_bits(operands[1].as_str().unwrap()) as u8);
                                match operator {
                                    "add" => (left + right).to_bits() as u64,
                                    "subtract" => (left - right).to_bits() as u64,
                                    "multiply" => (left * right).to_bits() as u64,
                                    "divide" => (left / right).to_bits() as u64,
                                    other => panic!("unknown operator {other}"),
                                }
                            }
                            other => panic!("unexpected format {other}"),
                        }
                    };
                    let word = run();
                    let observation = rt_float_observation(fmt, word, &expected);
                    Some((observation, expected))
                }
            }
            "negate" => {
                let fmt = vector["format"].as_str().unwrap();
                if fmt == "F80" {
                    if !f80_runtime {
                        return None;
                    }
                    let value = F80::from_words(
                        parse_bits(operands[0]["sign_exponent"].as_str().unwrap()) as u16,
                        parse_bits(operands[0]["significand"].as_str().unwrap()) as u64,
                    );
                    let (se, sig) = (-value).words();
                    Some((RuntimeObservation::WideWords(se, sig), expected))
                } else {
                    let raw = parse_bits(operands[0].as_str().unwrap());
                    let word = match fmt {
                        "F32" => (-f32::from_bits(raw as u32)).to_bits() as u64,
                        "F64" => (-f64::from_bits(raw as u64)).to_bits(),
                        "F16" => (-F16::from_bits(raw as u16)).to_bits() as u64,
                        "F8E4M3FN" => (-F8E4M3FN::from_bits(raw as u8)).to_bits() as u64,
                        "F8E5M2" => (-F8E5M2::from_bits(raw as u8)).to_bits() as u64,
                        other => panic!("unexpected format {other}"),
                    };
                    let observation = rt_float_observation(fmt, word, &expected);
                    Some((observation, expected))
                }
            }
            "compare" => {
                let fmt = vector["format"].as_str().unwrap();
                let operator = vector["operator"].as_str().unwrap();
                let result = if fmt == "F80" {
                    if !f80_runtime {
                        return None;
                    }
                    let left = F80::from_words(
                        parse_bits(operands[0]["sign_exponent"].as_str().unwrap()) as u16,
                        parse_bits(operands[0]["significand"].as_str().unwrap()) as u64,
                    );
                    let right = F80::from_words(
                        parse_bits(operands[1]["sign_exponent"].as_str().unwrap()) as u16,
                        parse_bits(operands[1]["significand"].as_str().unwrap()) as u64,
                    );
                    match operator {
                        "eq" => left == right,
                        "ne" => left != right,
                        "lt" => left < right,
                        "gt" => left > right,
                        other => panic!("unknown comparison {other}"),
                    }
                } else {
                    let raw_left = parse_bits(operands[0].as_str().unwrap());
                    let raw_right = parse_bits(operands[1].as_str().unwrap());
                    match fmt {
                        "F32" => compare_f32(operator, f32::from_bits(raw_left as u32), f32::from_bits(raw_right as u32)),
                        "F64" => compare_f64(operator, f64::from_bits(raw_left as u64), f64::from_bits(raw_right as u64)),
                        "F16" => compare_small(operator,
                            F16::from_bits(raw_left as u16), F16::from_bits(raw_right as u16)),
                        "F8E4M3FN" => compare_small(operator,
                            F8E4M3FN::from_bits(raw_left as u8), F8E4M3FN::from_bits(raw_right as u8)),
                        "F8E5M2" => compare_small(operator,
                            F8E5M2::from_bits(raw_left as u8), F8E5M2::from_bits(raw_right as u8)),
                        other => panic!("unexpected format {other}"),
                    }
                };
                Some((RuntimeObservation::Boolean(result), expected))
            }
            "to_bits" => {
                let fmt = vector["format"].as_str().unwrap();
                let raw = parse_bits(operands[0].as_str().unwrap());
                let word = match fmt {
                    "F16" => F16::from_bits(raw as u16).to_bits() as u64,
                    "F32" => f32::from_bits(raw as u32).to_bits() as u64,
                    "F64" => f64::from_bits(raw as u64).to_bits(),
                    "F8E4M3FN" => F8E4M3FN::from_bits(raw as u8).to_bits() as u64,
                    "F8E5M2" => F8E5M2::from_bits(raw as u8).to_bits() as u64,
                    other => panic!("unexpected format {other}"),
                };
                Some((RuntimeObservation::CompactWord(word), expected))
            }
            "from_bits" => {
                let fmt = vector["format"].as_str().unwrap();
                let raw = parse_bits(operands[0].as_str().unwrap());
                let word = match fmt {
                    "F16" => F16::from_bits(raw as u16).to_bits() as u64,
                    "F32" => f32::from_bits(raw as u32).to_bits() as u64,
                    "F64" => f64::from_bits(raw as u64).to_bits(),
                    "F8E4M3FN" => F8E4M3FN::from_bits(raw as u8).to_bits() as u64,
                    "F8E5M2" => F8E5M2::from_bits(raw as u8).to_bits() as u64,
                    other => panic!("unexpected format {other}"),
                };
                Some((RuntimeObservation::CompactWord(word), expected))
            }
            _ => None,
        }
    }

    fn apply_f32(operator: &str, left: f32, right: f32) -> f32 {
        match operator {
            "add" => left + right,
            "subtract" => left - right,
            "multiply" => left * right,
            "divide" => left / right,
            other => panic!("unknown operator {other}"),
        }
    }

    fn apply_f64(operator: &str, left: f64, right: f64) -> f64 {
        match operator {
            "add" => left + right,
            "subtract" => left - right,
            "multiply" => left * right,
            "divide" => left / right,
            other => panic!("unknown operator {other}"),
        }
    }

    fn compare_f32(operator: &str, left: f32, right: f32) -> bool {
        match operator {
            "eq" => left == right,
            "ne" => left != right,
            "lt" => left < right,
            "gt" => left > right,
            other => panic!("unknown comparison {other}"),
        }
    }

    fn compare_f64(operator: &str, left: f64, right: f64) -> bool {
        match operator {
            "eq" => left == right,
            "ne" => left != right,
            "lt" => left < right,
            "gt" => left > right,
            other => panic!("unknown comparison {other}"),
        }
    }

    fn compare_small<T: PartialOrd + PartialEq>(operator: &str, left: T, right: T) -> bool {
        match operator {
            "eq" => left == right,
            "ne" => left != right,
            "lt" => left < right,
            "gt" => left > right,
            other => panic!("unknown comparison {other}"),
        }
    }

    /// The runtime observation of one compact-format result word: a NaN
    /// marker only where the expected class leaves the payload unobserved.
    fn rt_float_observation(fmt: &str, word: u64, expected: &Json) -> RuntimeObservation {
        if expected["kind"].as_str() == Some("nan")
            && expected["class"].as_str() == Some("computed")
        {
            if word_nan(fmt, word) {
                RuntimeObservation::NotANumber
            } else {
                RuntimeObservation::CompactWord(word)
            }
        } else {
            RuntimeObservation::CompactWord(word)
        }
    }

    fn word_nan(fmt: &str, word: u64) -> bool {
        match fmt {
            "F32" => f32::from_bits(word as u32).is_nan(),
            "F64" => f64::from_bits(word).is_nan(),
            "F16" => F16::from_bits(word as u16).to_f64().is_nan(),
            "F8E4M3FN" => F8E4M3FN::from_bits(word as u8).to_f64().is_nan(),
            "F8E5M2" => F8E5M2::from_bits(word as u8).to_f64().is_nan(),
            other => panic!("unexpected format {other}"),
        }
    }
}

/// The control-flow equivalence fixtures (task 018, increment 1): the
/// oracle evaluates canonical bodies through the reader, the authored
/// surface and the published-row forms, and every result agrees with a
/// hand-written Rust reference. The aggregated coverage trace proves both
/// if branches, every reached match arm and every temporary join ran.
#[cfg(test)]
pub(crate) mod control_flow_tests {
    use super::*;
    use llmlang_spg::canonical_ast::{
        project_float_ir, AuthoredExpression as Ax, AuthoredPattern as Ap, AuthoredPlace as APlace,
        AuthoredStatement as Ast, BodyType, BorrowRole, CheckedArithmetic, Comparison, FloatOperator,
        FloatType, OwnerBorrow, OwnerKind, ScalarBody,
    };
    use crate::float_verification::{block, Reader, Tail};

    fn project(
        source: &str,
        parameters: &[(String, BodyType)],
        result: BodyType,
    ) -> ScalarBody {
        let syntax: syn::Block = syn::parse_str(source).expect("fixture source parses");
        let ir = block(&syntax, Tail::Function, Reader::CanonicalProjection)
            .expect("fixture lowers to float proof IR");
        project_float_ir(parameters, result, &ir).expect("fixture projects canonically")
    }

    fn scalar(ty: ScalarType) -> BodyType {
        BodyType::Scalar(ty)
    }

    fn float_surface(ty: FloatType) -> BodyType {
        BodyType::Float(ty)
    }

    fn name(named: &str) -> Ax {
        Ax::Name(named.to_owned())
    }

    fn int(ty: ScalarType, value: i128) -> Ax {
        Ax::Integer { ty, value: value.to_string() }
    }

    fn f64_value(x: f64) -> Value {
        Value::Float(FloatVal::exact(FloatType::F64, Bits::Word(x.to_bits())))
    }

    fn f32_value(x: f32) -> Value {
        Value::Float(FloatVal::exact(FloatType::F32, Bits::Word(u64::from(x.to_bits()))))
    }

    fn expect_returned(outcome: Outcome, expected: Value, what: &str) {
        assert_eq!(outcome, Outcome::Returned(expected), "{what}");
    }

    #[test]
    fn byte_value_match_uses_the_first_covering_arm() {
        use llmlang_spg::canonical_ast::{AuthoredValueArm, ByteRange};

        let range = |start, end, value| AuthoredValueArm {
            pattern: Ap::ByteRanges(vec![ByteRange { start, end }]),
            guard: None,
            statements: Vec::new(),
            value: Ax::Bool(value),
        };
        let arms = [
            range(b'a', b'z', true),
            range(b'm', 128, false),
            AuthoredValueArm {
                pattern: Ap::Wildcard,
                guard: None,
                statements: Vec::new(),
                value: Ax::Bool(true),
            },
        ];
        let make = |arms| ScalarBody::normalize(
            &[("byte".into(), scalar(ScalarType::U8))],
            scalar(ScalarType::Bool),
            &[Ast::Return(Ax::ValueMatch {
                scrutinee: Box::new(name("byte")),
                ty: scalar(ScalarType::Bool),
                arms,
            })],
        );
        let original = make(arms.to_vec()).unwrap();
        let reordered = make(vec![arms[1].clone(), arms[0].clone(), arms[2].clone()]).unwrap();
        assert_ne!(original.body_hash().unwrap(), reordered.body_hash().unwrap());
        assert!(make(arms[..2].to_vec()).is_err());

        for byte in 0..=u8::MAX {
            for (body, expected) in [
                (&original, !(b'm'..=128).contains(&byte) || byte <= b'z'),
                (&reordered, !(b'm'..=128).contains(&byte)),
            ] {
                let mut bindings = BTreeMap::from([(0, Value::Integer(ScalarType::U8, byte.into()))]);
                let (outcome, _) = run_with_coverage(&body.statements, &mut bindings, &PrimitiveModels::new()).unwrap();
                expect_returned(outcome, Value::Bool(expected), &format!("byte {byte}"));
            }
        }
    }

    #[test]
    fn canonical_float_control_flow_agrees_with_reference() {
        let mut coverage = Coverage::default();
        let mut run = |body: &ScalarBody, arguments: &[Value], coverage: &mut Coverage| {
            let mut bindings = BTreeMap::new();
            for (position, value) in arguments.iter().enumerate() {
                bindings.insert(position as u32, value.clone());
            }
            let (outcome, trace) = run_with_coverage(&body.statements, &mut bindings, &PrimitiveModels::new())
                .unwrap_or_else(|error| panic!("the oracle evaluates the fixture: {error:?}"));
            coverage.if_then += trace.if_then;
            coverage.if_else += trace.if_else;
            coverage.match_arms_total += trace.match_arms_total;
            coverage.match_arms_taken += trace.match_arms_taken;
            coverage.join_forms_total += trace.join_forms_total;
            coverage.join_forms_bound += trace.join_forms_bound;
            coverage.loop_iterations += trace.loop_iterations;
            outcome
        };

        // The reader channel: guard, let-else, value-position if join and
        // tail if over F64 parameters and an option flag.
        let parameters = [
            ("x".to_owned(), float_surface(FloatType::F64)),
            ("flag".to_owned(), BodyType::Option(Box::new(scalar(ScalarType::Bool)))),
        ];
        let guard_fixture = project(
            r#"{
                let y: F64 = x + 1.0;
                if y > 2.0 { return 4.0; }
                let Some(t) = flag else { return 0.25; };
                let z: F64 = if t { y * 2.0 } else { y * 3.0 };
                if y < 1.0 { 0.5 } else { z }
            }"#,
            &parameters,
            float_surface(FloatType::F64),
        );
        let reference = |x: f64, flag: Option<bool>| -> f64 {
            let y = x + 1.0;
            if y > 2.0 {
                return 4.0;
            }
            let Some(t) = flag else { return 0.25 };
            let z = if t { y * 2.0 } else { y * 3.0 };
            if y < 1.0 { 0.5 } else { z }
        };
        for (x, flag) in [
            (0.0, Some(true)), (0.0, Some(false)), (0.0, None), (2.0, Some(true)),
            (-1.0, Some(true)), (-2.0, Some(false)),
        ] {
            let arguments = vec![
                f64_value(x),
                Value::OptionValue(flag.map(|t| Box::new(Value::Bool(t)))),
            ];
            let outcome = run(&guard_fixture, &arguments, &mut coverage);
            expect_returned(outcome, f64_value(reference(x, flag)), "the guard fixture");
        }

        // The guarded match: the guard falls through to the next arm in the
        // authored order, and every arm runs across the inputs.
        let match_fixture = project(
            r#"{
                match o {
                    Some(v) if v > 1.0 => 10.0,
                    Some(v) => v * 2.0,
                    None => 0.5,
                }
            }"#,
            &[("o".to_owned(), BodyType::Option(Box::new(float_surface(FloatType::F64))))],
            float_surface(FloatType::F64),
        );
        let match_reference = |o: Option<f64>| -> f64 {
            match o {
                Some(v) if v > 1.0 => 10.0,
                Some(v) => v * 2.0,
                None => 0.5,
            }
        };
        for o in [Some(2.0), Some(0.5), None] {
            let arguments = vec![Value::OptionValue(
                o.map(|v| Box::new(f64_value(v))),
            )];
            let outcome = run(&match_fixture, &arguments, &mut coverage);
            expect_returned(outcome, f64_value(match_reference(o)), "the guarded match fixture");
        }

        // The discard-try: the failure propagates the body result and the
        // success payload flows onward (or drops in the discard form).
        let try_fixture = project(
            r#"{ let v: F64 = r?; Ok(v * 2.0) }"#,
            &[("r".to_owned(), BodyType::Result(
                Box::new(float_surface(FloatType::F64)),
                Box::new(scalar(ScalarType::I64)),
            ))],
            BodyType::Result(
                Box::new(float_surface(FloatType::F64)),
                Box::new(scalar(ScalarType::I64)),
            ),
        );
        let discard_fixture = project(
            r#"{ r?; Ok(1.0) }"#,
            &[("r".to_owned(), BodyType::Result(
                Box::new(float_surface(FloatType::F64)),
                Box::new(scalar(ScalarType::I64)),
            ))],
            BodyType::Result(
                Box::new(float_surface(FloatType::F64)),
                Box::new(scalar(ScalarType::I64)),
            ),
        );
        let ok_value = |x: f64| Value::ResultValue(Ok(Box::new(f64_value(x))));
        let err_value = |x: i128| Value::ResultValue(Err(Box::new(Value::Integer(ScalarType::I64, x))));
        let outcome = run(&try_fixture, &[ok_value(3.0)], &mut coverage);
        expect_returned(outcome, ok_value(6.0), "the try fixture ok path");
        let outcome = run(&try_fixture, &[err_value(-5)], &mut coverage);
        expect_returned(outcome, err_value(-5), "the try fixture err path");
        let outcome = run(&discard_fixture, &[ok_value(9.0)], &mut coverage);
        expect_returned(outcome, ok_value(1.0), "the discard fixture ok path");
        let outcome = run(&discard_fixture, &[err_value(7)], &mut coverage);
        expect_returned(outcome, err_value(7), "the discard fixture err path");

        // The authored counted while: the measure derives structurally and
        // the oracle unrolls under the budget.
        let while_body = ScalarBody::normalize(
            &[("n".to_owned(), scalar(ScalarType::U64))],
            float_surface(FloatType::F32),
            &[
                Ast::Let {
                    name: "acc".to_owned(),
                    ty: float_surface(FloatType::F32),
                    initializer: Ax::FloatLiteral { ty: FloatType::F32, value: "0.0".to_owned() },
                },
                Ast::Let {
                    name: "i".to_owned(),
                    ty: scalar(ScalarType::U64),
                    initializer: int(ScalarType::U64, 0),
                },
                Ast::While {
                    condition: Ax::Compare {
                        operator: Comparison::Less,
                        left: Box::new(name("i")),
                        right: Box::new(name("n")),
                    },
                    body: vec![
                        Ast::Assign {
                            place: APlace::Local("acc".to_owned()),
                            compound: None,
                            value: Ax::FloatArithmetic {
                                operator: FloatOperator::Add,
                                left: Box::new(name("acc")),
                                right: Box::new(Ax::FloatLiteral {
                                    ty: FloatType::F32,
                                    value: "0.5".to_owned(),
                                }),
                            },
                        },
                        Ast::Assign {
                            place: APlace::Local("i".to_owned()),
                            compound: Some(CheckedArithmetic::Add),
                            value: int(ScalarType::U64, 1),
                        },
                    ],
                },
                Ast::Return(name("acc")),
            ],
        )
        .expect("the counted while normalizes");
        for (n, expected) in [(0u64, 0.0f32), (1, 0.5), (4, 2.0)] {
            let outcome = run(&while_body, &[Value::Integer(ScalarType::U64, i128::from(n))], &mut coverage);
            expect_returned(outcome, f32_value(expected), "the counted while fixture");
        }

        // The array family: literal, range view, traversal, length and
        // indexed read. Sequence elements stay fixed-width scalars, so the
        // fixture accumulates bytes.
        let array_body = ScalarBody::normalize(
            &[],
            scalar(ScalarType::U8),
            &[
                Ast::Let {
                    name: "arr".to_owned(),
                    ty: BodyType::Array {
                        element: Box::new(scalar(ScalarType::U8)),
                        length: 3,
                    },
                    initializer: Ax::ArrayLiteral {
                        elements: vec![
                            int(ScalarType::U8, 1),
                            int(ScalarType::U8, 2),
                            int(ScalarType::U8, 3),
                        ],
                    },
                },
                Ast::Let {
                    name: "view".to_owned(),
                    ty: BodyType::Sequence {
                        element: Box::new(scalar(ScalarType::U8)),
                        role: BorrowRole::Shared,
                    },
                    initializer: Ax::RangeSlice {
                        base: Box::new(name("arr")),
                        start: Box::new(int(ScalarType::Usize, 1)),
                        end: None,
                    },
                },
                Ast::Let {
                    name: "total".to_owned(),
                    ty: scalar(ScalarType::U8),
                    initializer: int(ScalarType::U8, 0),
                },
                Ast::For {
                    iterator: name("view"),
                    pattern: Ap::Binding("e".to_owned()),
                    body: vec![Ast::Assign {
                        place: APlace::Local("total".to_owned()),
                        compound: Some(CheckedArithmetic::Add),
                        value: name("e"),
                    }],
                },
                Ast::Let {
                    name: "first".to_owned(),
                    ty: scalar(ScalarType::U8),
                    initializer: Ax::Index {
                        base: Box::new(name("arr")),
                        index: Box::new(int(ScalarType::Usize, 0)),
                    },
                },
                Ast::Return(Ax::CheckedArithmetic {
                    operator: CheckedArithmetic::Add,
                    left: Box::new(name("total")),
                    right: Box::new(name("first")),
                }),
            ],
        )
        .expect("the array fixture normalizes");
        let outcome = run(&array_body, &[], &mut coverage);
        // The view sums 2 + 3 = 5 and the index reads 1.
        expect_returned(outcome, Value::Integer(ScalarType::U8, 6), "the array fixture");

        // The loop family: an unconditional loop whose break binds to it,
        // over an allocation owner with push, len and capacity reads.
        let loop_body = ScalarBody::normalize(
            &[],
            scalar(ScalarType::U64),
            &[
                Ast::Let {
                    name: "store".to_owned(),
                    ty: BodyType::Owner {
                        element: Box::new(scalar(ScalarType::U8)),
                        kind: OwnerKind::Allocation,
                        borrow: OwnerBorrow::Owned,
                    },
                    initializer: Ax::Values { capacity: Box::new(int(ScalarType::Usize, 4)) },
                },
                Ast::Let {
                    name: "count".to_owned(),
                    ty: scalar(ScalarType::U64),
                    initializer: int(ScalarType::U64, 0),
                },
                Ast::Loop {
                    body: vec![
                        Ast::If {
                            condition: Ax::Compare {
                                operator: Comparison::Equal,
                                left: Box::new(Ax::Len { owner: Box::new(name("store")) }),
                                right: Box::new(Ax::Capacity { owner: Box::new(name("store")) }),
                            },
                            then_branch: vec![Ast::Break],
                            else_branch: vec![],
                        },
                        Ast::Discard(Ax::Push {
                            owner: Box::new(name("store")),
                            value: Box::new(int(ScalarType::U8, 1)),
                        }),
                        Ast::Assign {
                            place: APlace::Local("count".to_owned()),
                            compound: Some(CheckedArithmetic::Add),
                            value: int(ScalarType::U64, 1),
                        },
                    ],
                },
                Ast::Return(name("count")),
            ],
        )
        .expect("the loop fixture normalizes");
        let outcome = run(&loop_body, &[], &mut coverage);
        expect_returned(outcome, Value::Integer(ScalarType::U64, 4), "the loop fixture");

        // The published checked F80-to-U64 body, authored over the
        // canonical word nodes, against a hand-written reference of the
        // same algorithm.
        let checked_body = checked_u64_body();
        let checked_reference = |se: u16, sig: u64| -> Option<u64> {
            if sig == 0 {
                return Some(0);
            }
            if se & 0x8000 != 0 {
                return None;
            }
            let exponent = se & 0x7fff;
            if !(0x3fff..=0x403e).contains(&exponent) {
                return None;
            }
            let shift = 0x403e - exponent;
            let mut right = sig;
            for bit in [32u16, 16, 8, 4, 2, 1] {
                if shift & bit != 0 {
                    right >>= bit;
                }
            }
            let mut left = right;
            for bit in [32u16, 16, 8, 4, 2, 1] {
                if shift & bit != 0 {
                    left <<= bit;
                }
            }
            if left != sig {
                None
            } else {
                Some(right)
            }
        };
        let checked_inputs = [
            (0x3FFF, 1u64 << 63),
            (0x4005, 0xC000_0000_0000_0000),
            (0x3FFF, 0x8000_0000_0000_0001),
            (0x7FFF, 0xC000_0000_0000_0000),
            (0x0000, 0),
            (0xBFFF, 1 << 63),
            (0x403E, 1 << 63),
            (0x4027, 1 << 63),
            (0x4000, 0xC000_0000_0000_0000),
        ];
        for (se, sig) in checked_inputs {
            let arguments = vec![Value::Float(FloatVal::exact(FloatType::F80, Bits::Wide(se, sig)))];
            let outcome = run(&checked_body, &arguments, &mut coverage);
            let expected = checked_reference(se, sig)
                .map(|value| Value::OptionValue(Some(Box::new(Value::Integer(ScalarType::U64, i128::from(value))))))
                .unwrap_or_else(|| Value::OptionValue(None));
            expect_returned(outcome, expected, "the checked F80 body");
        }

        // The published try-to-i32 body against its hand-written reference.
        let try_body = try_to_i32_body();
        let try_reference = |se: u16, sig: u64| -> Option<i32> {
            if sig == 0 {
                return Some(0);
            }
            let negative = se & 0x8000 != 0;
            let exponent = se & 0x7fff;
            if !(0x3fff..=0x403e).contains(&exponent) {
                return None;
            }
            let shift = 0x403e - exponent;
            let magnitude = sig >> shift;
            if magnitude << shift != sig {
                return None;
            }
            if negative {
                if magnitude > 2147483648 {
                    return None;
                }
                let encoded = (magnitude ^ u64::MAX) + 1;
                return Some((encoded as u32) as i32);
            }
            if magnitude >= 2147483648 {
                return None;
            }
            Some(magnitude as u32 as i32)
        };
        let try_inputs = [
            (0x3FFF, 1u64 << 63),
            (0xBFFF, 1 << 63),
            (0xC01E, 1 << 63),
            (0x403E, 1 << 63),
            (0x4000, 0xC000_0000_0000_0000),
            (0x7FFF, 0xC000_0000_0000_0000),
            (0x4000, 0xA000_0000_0000_0000),
            (0x4027, 1 << 63),
            (0x0000, 0),
            (0x4004, 0xE000_0000_0000_0000),
        ];
        for (se, sig) in try_inputs {
            let arguments = vec![Value::Float(FloatVal::exact(FloatType::F80, Bits::Wide(se, sig)))];
            let outcome = run(&try_body, &arguments, &mut coverage);
            let expected = try_reference(se, sig)
                .map(|value| Value::OptionValue(Some(Box::new(Value::Integer(ScalarType::I32, i128::from(value))))))
                .unwrap_or_else(|| Value::OptionValue(None));
            expect_returned(outcome, expected, "the try-to-i32 body");
        }

        // The coverage assertion: both if branches, every authored match
        // arm, every temporary join and the loop forms ran. The guarded
        // match lowers into nested fallthrough matches whose repeated arms
        // duplicate the outer ones, so structural arm entries stay above
        // the authored arm count while the three per-arm outcomes above
        // prove each authored arm's semantics ran.
        assert!(coverage.if_then > 0 && coverage.if_else > 0, "both if branches ran: {coverage:?}");
        assert!(
            coverage.match_arms_total >= coverage.match_arms_taken && coverage.match_arms_taken >= 3,
            "every authored match arm ran: {coverage:?}"
        );
        assert!(
            coverage.join_forms_bound == coverage.join_forms_total && coverage.join_forms_total >= 2,
            "every temporary join bound: {coverage:?}"
        );
        assert!(coverage.loop_iterations > 0, "the loops iterated: {coverage:?}");
    }

    /// The canonical form of the published
    /// `f80_integer_option_target.checked_u64_source` body.
    pub(crate) fn checked_u64_body() -> ScalarBody {
        let word_shift = |operand: Ax, count: u32| Ax::WordShift {
            left_shift: false,
            operand: Box::new(operand),
            count,
        };
        let word_shift_left = |operand: Ax, count: u32| Ax::WordShift {
            left_shift: true,
            operand: Box::new(operand),
            count,
        };
        let band = |left: Ax, right: Ax| Ax::BitwiseAnd { left: Box::new(left), right: Box::new(right) };
        let cmp = |operator: Comparison, left: Ax, right: Ax| Ax::Compare {
            operator,
            left: Box::new(left),
            right: Box::new(right),
        };
        let none = || Ast::Return(Ax::OptionNone { payload: ScalarType::U64 });
        let select = |bit: u32, shifted: Ax, plain: Ax| Ax::ValueIf {
            ty: BodyType::Scalar(ScalarType::U64),
            condition: Box::new(cmp(
                Comparison::NotEqual,
                band(name("shift"), int(ScalarType::U16, i128::from(bit))),
                int(ScalarType::U16, 0),
            )),
            then_statements: vec![],
            then_value: Box::new(shifted),
            else_statements: vec![],
            else_value: Box::new(plain),
        };
        let mut statements = vec![
            Ast::Let {
                name: "significand".to_owned(),
                ty: scalar(ScalarType::U64),
                initializer: Ax::F80Significand { operand: Box::new(name("value")) },
            },
            Ast::If {
                condition: cmp(Comparison::Equal, name("significand"), int(ScalarType::U64, 0)),
                then_branch: vec![Ast::Return(Ax::SomeInteger {
                    payload: ScalarType::U64,
                    operand: Box::new(int(ScalarType::U64, 0)),
                })],
                else_branch: vec![],
            },
            Ast::Let {
                name: "head".to_owned(),
                ty: scalar(ScalarType::U16),
                initializer: Ax::F80SignExponent { operand: Box::new(name("value")) },
            },
            Ast::If {
                condition: cmp(
                    Comparison::NotEqual,
                    band(name("head"), int(ScalarType::U16, 32768)),
                    int(ScalarType::U16, 0),
                ),
                then_branch: vec![none()],
                else_branch: vec![],
            },
            Ast::Let {
                name: "exponent".to_owned(),
                ty: scalar(ScalarType::U16),
                initializer: band(name("head"), int(ScalarType::U16, 32767)),
            },
            Ast::If {
                condition: Ax::LogicalOr {
                    left: Box::new(cmp(Comparison::Less, name("exponent"), int(ScalarType::U16, 16383))),
                    right: Box::new(cmp(Comparison::Greater, name("exponent"), int(ScalarType::U16, 16446))),
                },
                then_branch: vec![none()],
                else_branch: vec![],
            },
            Ast::Let {
                name: "shift".to_owned(),
                ty: scalar(ScalarType::U16),
                initializer: Ax::CheckedArithmetic {
                    operator: CheckedArithmetic::Subtract,
                    left: Box::new(int(ScalarType::U16, 16446)),
                    right: Box::new(name("exponent")),
                },
            },
        ];
        let mut previous = name("significand");
        for bit in [32u32, 16, 8, 4, 2, 1] {
            let binding = format!("right_{bit}");
            statements.push(Ast::Let {
                name: binding.clone(),
                ty: scalar(ScalarType::U64),
                initializer: select(bit, word_shift(previous.clone(), bit), previous.clone()),
            });
            previous = name(&binding);
        }
        for bit in [32u32, 16, 8, 4, 2, 1] {
            let binding = format!("left_{bit}");
            statements.push(Ast::Let {
                name: binding.clone(),
                ty: scalar(ScalarType::U64),
                initializer: select(bit, word_shift_left(previous.clone(), bit), previous.clone()),
            });
            previous = name(&binding);
        }
        statements.push(Ast::If {
            condition: cmp(Comparison::NotEqual, previous, name("significand")),
            then_branch: vec![none()],
            else_branch: vec![],
        });
        statements.push(Ast::Return(Ax::SomeInteger {
            payload: ScalarType::U64,
            operand: Box::new(name("right_1")),
        }));
        ScalarBody::normalize(
            &[("value".to_owned(), float_surface(FloatType::F80))],
            BodyType::Option(Box::new(scalar(ScalarType::U64))),
            &statements,
        )
        .expect("the checked F80 body normalizes")
    }

    /// The canonical form of the published `libm::try_to_i32_f80` body.
    pub(crate) fn try_to_i32_body() -> ScalarBody {
        let band = |left: Ax, right: Ax| Ax::BitwiseAnd { left: Box::new(left), right: Box::new(right) };
        let cmp = |operator: Comparison, left: Ax, right: Ax| Ax::Compare {
            operator,
            left: Box::new(left),
            right: Box::new(right),
        };
        let none = || Ast::Return(Ax::OptionNone { payload: ScalarType::I32 });
        let widen = |operand: Ax| Ax::IntegerConversion {
            source: ScalarType::U64,
            target: ScalarType::U32,
            mode: llmlang_spg::canonical_ast::ConversionMode::Proof,
            operand: Box::new(operand),
        };
        let signed = |operand: Ax| Ax::IntegerConversion {
            source: ScalarType::U32,
            target: ScalarType::I32,
            mode: llmlang_spg::canonical_ast::ConversionMode::Proof,
            operand: Box::new(operand),
        };
        let statements = vec![
            Ast::Let {
                name: "significand".to_owned(),
                ty: scalar(ScalarType::U64),
                initializer: Ax::F80Significand { operand: Box::new(name("value")) },
            },
            Ast::If {
                condition: cmp(Comparison::Equal, name("significand"), int(ScalarType::U64, 0)),
                then_branch: vec![Ast::Return(Ax::SomeInteger {
                    payload: ScalarType::I32,
                    operand: Box::new(int(ScalarType::I32, 0)),
                })],
                else_branch: vec![],
            },
            Ast::Let {
                name: "head".to_owned(),
                ty: scalar(ScalarType::U16),
                initializer: Ax::F80SignExponent { operand: Box::new(name("value")) },
            },
            Ast::Let {
                name: "negative".to_owned(),
                ty: scalar(ScalarType::Bool),
                initializer: cmp(
                    Comparison::NotEqual,
                    band(name("head"), int(ScalarType::U16, 32768)),
                    int(ScalarType::U16, 0),
                ),
            },
            Ast::Let {
                name: "exponent".to_owned(),
                ty: scalar(ScalarType::U16),
                initializer: band(name("head"), int(ScalarType::U16, 32767)),
            },
            Ast::If {
                condition: Ax::LogicalOr {
                    left: Box::new(cmp(Comparison::Less, name("exponent"), int(ScalarType::U16, 16383))),
                    right: Box::new(cmp(Comparison::Greater, name("exponent"), int(ScalarType::U16, 16446))),
                },
                then_branch: vec![none()],
                else_branch: vec![],
            },
            Ast::Let {
                name: "shift".to_owned(),
                ty: scalar(ScalarType::U16),
                initializer: Ax::CheckedArithmetic {
                    operator: CheckedArithmetic::Subtract,
                    left: Box::new(int(ScalarType::U16, 16446)),
                    right: Box::new(name("exponent")),
                },
            },
            Ast::Let {
                name: "magnitude".to_owned(),
                ty: scalar(ScalarType::U64),
                initializer: Ax::DynamicWordShift {
                    left_shift: false,
                    operand: Box::new(name("significand")),
                    count: Box::new(name("shift")),
                },
            },
            Ast::If {
                condition: cmp(
                    Comparison::NotEqual,
                    Ax::DynamicWordShift {
                        left_shift: true,
                        operand: Box::new(name("magnitude")),
                        count: Box::new(name("shift")),
                    },
                    name("significand"),
                ),
                then_branch: vec![none()],
                else_branch: vec![],
            },
            Ast::If {
                condition: name("negative"),
                then_branch: vec![
                    Ast::If {
                        condition: cmp(Comparison::Greater, name("magnitude"), int(ScalarType::U64, 2147483648)),
                        then_branch: vec![none()],
                        else_branch: vec![],
                    },
                    Ast::Let {
                        name: "encoded".to_owned(),
                        ty: scalar(ScalarType::U64),
                        initializer: Ax::CheckedArithmetic {
                            operator: CheckedArithmetic::Add,
                            left: Box::new(Ax::BitwiseXor {
                                left: Box::new(name("magnitude")),
                                right: Box::new(int(ScalarType::U64, 18446744073709551615)),
                            }),
                            right: Box::new(int(ScalarType::U64, 1)),
                        },
                    },
                    Ast::Let {
                        name: "narrowed".to_owned(),
                        ty: scalar(ScalarType::U32),
                        initializer: widen(name("encoded")),
                    },
                    Ast::Return(Ax::SomeInteger {
                        payload: ScalarType::I32,
                        operand: Box::new(signed(name("narrowed"))),
                    }),
                ],
                else_branch: vec![],
            },
            Ast::If {
                condition: cmp(Comparison::GreaterOrEqual, name("magnitude"), int(ScalarType::U64, 2147483648)),
                then_branch: vec![none()],
                else_branch: vec![],
            },
            Ast::Let {
                name: "narrowed".to_owned(),
                ty: scalar(ScalarType::U32),
                initializer: widen(name("magnitude")),
            },
            Ast::Return(Ax::SomeInteger {
                payload: ScalarType::I32,
                operand: Box::new(signed(name("narrowed"))),
            }),
        ];
        ScalarBody::normalize(
            &[("value".to_owned(), float_surface(FloatType::F80))],
            BodyType::Option(Box::new(scalar(ScalarType::I32))),
            &statements,
        )
        .expect("the try-to-i32 body normalizes")
    }
}

/// The published-row inventory (task 018, increment 1): every float row of
/// the libm package carries an explicit equivalence status, pinned by its
/// implementation hash. The test re-derives every status mechanically —
/// proof-fragment lowering, canonical projection, BodyHash comparison — and
/// fails closed on any new, changed or reclassified row.
#[cfg(test)]
mod published_rows_tests {
    use super::*;
    use crate::float_verification::{block, Reader, Tail};
    use serde_json::Value as Json;
    use std::collections::BTreeSet;
    use syn::visit_mut::VisitMut as _;

    mod archived_float_refusals {
        include!("libm_archive_refusals.rs");
    }

    // -------------------------------------------------------------------
    // The named float call resolution (task 018, the AG-3 closure of the
    // named-call group). A same-package qualified call spelling resolves
    // through the package's own interface and binding rows exactly like the
    // production interface-call resolution, pins to the exact (callee
    // implementation, required contract) pair, and rewrites into the exact
    // direct-call spelling that both float readers already lower into the
    // canonical `FloatDirectCall` node. The rewrite runs on the parsed body
    // before both lowerings, so the two paths see the identical resolved
    // source and the BodyHash comparison keeps comparing their canonical
    // ASTs of the same body.
    // -------------------------------------------------------------------

    /// The `libm::to_X_f80`, `libm::try_to_X_f80` and `libm::from_X_f80`
    /// spellings over the fixed-width integers: the float projection
    /// consumes them as the dedicated conversion nodes, so the resolution
    /// never rewrites them.
    fn f80_integer_conversion_spelling(name: &str) -> bool {
        let Some(rest) = name.strip_prefix("libm::").and_then(|rest| rest.strip_suffix("_f80")) else { return false };
        let Some((direction, kind)) = rest.rsplit_once('_') else { return false };
        let integer = matches!(kind, "i8" | "i16" | "i32" | "i64" | "u8" | "u16" | "u32" | "u64");
        integer && matches!(direction, "to" | "try_to" | "from")
    }

    type FloatPin = (String, String);

    /// Read edges from the lowered expression tree after resolving names.
    /// This also visits nested arguments and already-pinned private helpers.
    fn collect_float_pins(ir: &Json, pins: &mut BTreeSet<FloatPin>) {
        if let Some(items) = ir.as_array() {
            if let [tag, Json::String(implementation), Json::String(required), _, _] = items.as_slice() {
                if tag == "direct_call" {
                    pins.insert((implementation.clone(), required.clone()));
                }
            }
            for item in items {
                collect_float_pins(item, pins);
            }
        }
    }

    /// Rewrite the resolved named float calls of one lowered body into the
    /// exact direct-call spelling: the callee pin enters as the two leading
    /// string arguments of the `call(implementation, contract, ...)` form,
    /// exactly like the scalar source adapter's resolved-call precedent.
    fn pin_named_float_calls(syntax: &mut syn::Block, pins: &BTreeMap<String, (String, String)>) {
        struct PinCalls<'a>(&'a BTreeMap<String, (String, String)>);
        impl syn::visit_mut::VisitMut for PinCalls<'_> {
            fn visit_expr_call_mut(&mut self, call: &mut syn::ExprCall) {
                syn::visit_mut::visit_expr_call_mut(self, call);
                let syn::Expr::Path(path) = call.func.as_ref() else { return };
                if !call.attrs.is_empty()
                    || !path.attrs.is_empty()
                    || path.qself.is_some()
                    || path.path.leading_colon.is_some()
                    || path.path.segments.iter().any(|part| !matches!(part.arguments, syn::PathArguments::None))
                {
                    return;
                }
                let spelling = path.path.segments.iter()
                    .map(|part| part.ident.to_string())
                    .collect::<Vec<_>>()
                    .join("::");
                let Some((implementation, required)) = self.0.get(&spelling) else { return };
                if f80_integer_conversion_spelling(&spelling) {
                    return;
                }
                call.func = Box::new(syn::parse_quote!(call));
                call.args.insert(0, syn::parse_quote!(#required));
                call.args.insert(0, syn::parse_quote!(#implementation));
            }
        }
        PinCalls(pins).visit_block_mut(syntax);
    }

    /// The package is already loaded and validated. Private helpers have
    /// exact identities but no public spelling. Keep the two namespaces
    /// separate, and never infer a required contract for an explicit call.
    struct PackageFloatCalls {
        // A named caller retains the interface requirement. Projecting
        // the body of that implementation uses its own provided contract.
        pins: BTreeMap<String, FloatPin>,
        definitions: BTreeMap<String, FloatPin>,
        edges: BTreeMap<String, BTreeSet<FloatPin>>,
        signatures: llmlang_spg::canonical_ast::FloatCallCatalog,
        surfaces: BTreeMap<FloatPin, (Vec<(String, BodyType)>, BodyType)>,
        sources: BTreeMap<FloatPin, String>,
        bodies: std::cell::RefCell<BTreeMap<FloatPin, Result<llmlang_spg::canonical_ast::ScalarBody, String>>>,
    }

    const ABS_F80: &str = "e6f3fa4496d157f847686950371e47503eecb1056807e99703c8b71268e69556";
    const COPYSIGN_F80: &str = "d7eb7986f85cc8dc85bdbf15c9709595bb553b520036f108d3ea7e55158b013a";
    const PUBLIC_F80: &str = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";
    const PROVIDED_F80: &str = "ddcedde493c036497aeb51252c6e9b596cce8c8a4c7b6410064faa89dd46d7f9";
    const ABS_CALL: &str = "b18a51757f6fe132d17cd34ea4dd3c9eb1fd969f93f1c41eb0f5d16ca29133ad";

    impl PackageFloatCalls {
        // Replay the exact historical call edge for this comparison. The
        // provided contract has only a postcondition and the public
        // contract has no rules. The stored call stays pinned to the
        // public contract even when the oracle executes the provider.
        fn admit_abs_edge(&mut self, package: &llmlang_spg::Package) -> bool {
            let required = (COPYSIGN_F80.into(), PUBLIC_F80.into());
            let provided = (COPYSIGN_F80.into(), PROVIDED_F80.into());
            let obligation = package.tables["verification_obligations"].get(ABS_CALL);
            let rules = &package.tables["contract_rules"];
            if self.pins.get("libm::copysign_f80") != Some(&required)
                || self.definitions.get("libm::copysign_f80") != Some(&provided)
                || !obligation.is_some_and(|edge| {
                    edge["kind"] == "call_compatibility" && edge["caller_impl_hash"] == ABS_F80
                        && edge["callee_impl_hash"] == COPYSIGN_F80
                        && edge["caller_required_contract_hash"] == PUBLIC_F80
                })
                || !package.tables["verification_runs"].values().any(|run| {
                    run["obligation_hash"] == ABS_CALL && run["status"] == "VERIFIED"
                })
                || rules.values().any(|rule| {
                    rule["contract_hash"] == PUBLIC_F80
                        || (rule["contract_hash"] == PROVIDED_F80 && rule["kind"] != "ensures")
                })
            {
                return false;
            }
            self.signatures.insert(required.clone(), self.signatures[&provided].clone());
            self.surfaces.insert(required.clone(), self.surfaces[&provided].clone());
            self.sources.insert(required, self.sources[&provided].clone());
            true
        }

        fn build(package: &llmlang_spg::Package) -> Self {
            let mut pins = BTreeMap::new();
            let mut definitions = BTreeMap::new();
            let mut edges = BTreeMap::<String, BTreeSet<FloatPin>>::new();
            for obligation in package.tables["verification_obligations"].values() {
                if obligation["kind"] == "call_compatibility" {
                    let caller = obligation["caller_impl_hash"].as_str().expect("validated caller");
                    let callee = obligation["callee_impl_hash"].as_str().expect("validated callee");
                    let required = obligation["caller_required_contract_hash"].as_str().expect("validated contract");
                    edges.entry(caller.into()).or_default().insert((callee.into(), required.into()));
                }
            }
            let mut signatures = llmlang_spg::canonical_ast::FloatCallCatalog::new();
            let mut surfaces = BTreeMap::new();
            let mut sources = BTreeMap::new();
            // The inventory is target-independent. A target-only callee
            // cannot be assumed available to every caller in that inventory.
            for (implementation, callee) in &package.tables["functions"] {
                if callee["arch"] != "" || callee["os"] != "" {
                    continue;
                }
                let Some(source) = callee["canonical_body"].as_str() else { continue };
                let Some(provided) = callee["provided_contract_hash"].as_str() else { continue };
                if !package.tables["contracts"].contains_key(provided) {
                    continue;
                }
                let Ok(signature) = package.function_signature(callee) else { continue };
                if signature.callable_kind() != llmlang_spg::CallableKind::Synchronous
                    || signature.typed.get("type_parameters").is_some()
                    || signature.typed.get("safety").is_some()
                {
                    continue;
                }
                let Some(items) = signature.typed["parameters"].as_array() else { continue };
                let mut parameters = Vec::with_capacity(items.len());
                let mut body_parameters = Vec::with_capacity(items.len());
                let mut resolved = true;
                for item in items {
                    let (Ok(name), Ok(ty)) = (
                        item["name"].as_str().ok_or(()),
                        item["type"].as_str().ok_or(())
                            .and_then(|spelling| llmlang_spg::canonical_ast::parse_body_type_annotation(spelling).map_err(|_| ())),
                    ) else {
                        resolved = false;
                        break;
                    };
                    parameters.push(ty.clone());
                    body_parameters.push((name.to_owned(), ty));
                }
                let Ok(result) = signature.typed["result"].as_str().ok_or(())
                    .and_then(|spelling| llmlang_spg::canonical_ast::parse_body_type_annotation(spelling).map_err(|_| ()))
                else { continue };
                if !resolved {
                    continue;
                }
                let pin = (implementation.to_owned(), provided.to_owned());
                signatures.insert(
                    pin.clone(),
                    llmlang_spg::canonical_ast::FloatCallSignature { parameters, result: result.clone() },
                );
                surfaces.insert(pin.clone(), (body_parameters, result));
                sources.insert(pin, source.to_owned());
            }
            for (interface_hash, row) in &package.tables["interfaces"] {
                let Some(name) = row["name"].as_str() else { continue };
                let spelling = name.replace('.', "::");
                if f80_integer_conversion_spelling(&spelling) {
                    continue;
                }
                let binding = package.tables["bindings"].values().find(|binding| {
                    binding["interface_hash"].as_str() == Some(interface_hash.as_str())
                        && binding["arch"] == "" && binding["os"] == ""
                });
                let Some(implementation) = binding.and_then(|binding| binding["impl_hash"].as_str()) else { continue };
                let Some(callee) = package.tables["functions"].get(implementation) else { continue };
                let Some(provided) = callee["provided_contract_hash"].as_str() else { continue };
                let Some(required) = row["public_contract_hash"].as_str() else { continue };
                let definition = (implementation.to_owned(), provided.to_owned());
                if signatures.contains_key(&definition) && package.tables["contracts"].contains_key(required) {
                    definitions.insert(spelling.clone(), definition);
                    pins.insert(spelling, (implementation.to_owned(), required.to_owned()));
                }
            }
            Self { pins, definitions, edges, signatures, surfaces, sources, bodies: std::cell::RefCell::new(BTreeMap::new()) }
        }

        fn lower(&self, source: &str) -> Result<Json, String> {
            let mut syntax: syn::Block = syn::parse_str(source)
                .map_err(|error| format!("the callee body does not parse: {error}"))?;
            pin_named_float_calls(&mut syntax, &self.pins);
            block(&syntax, Tail::Function, Reader::CanonicalProjection)
                .ok_or_else(|| "the canonical reader cannot lower the float body".to_owned())
        }

        fn project_callee(&self, spelling: &str) -> Result<llmlang_spg::canonical_ast::ScalarBody, String> {
            self.project_pin(&self.definitions[spelling])
        }

        fn project_pin(&self, pin: &FloatPin) -> Result<llmlang_spg::canonical_ast::ScalarBody, String> {
            let (parameters, result) = &self.surfaces[pin];
            let ir = self.lower(&self.sources[pin])?;
            llmlang_spg::canonical_ast::project_float_ir_with_calls(
                parameters, result.clone(), &ir, &self.signatures,
            ).map_err(|error| format!(
                "the float fragment does not admit the callee body: {}",
                error,
            ))
        }

        /// Runtime evaluation requires every transitively reached pin.
        /// BodyHash comparison remains per row, including when a helper
        /// has no executable projection yet.
        fn closure_for(&self, source: &str) -> Result<FloatCallBodies, String> {
            let mut bodies = FloatCallBodies::new();
            self.visit_closure(source, &mut bodies, &mut BTreeSet::new())?;
            Ok(bodies)
        }

        fn visit_closure(
            &self,
            source: &str,
            bodies: &mut FloatCallBodies,
            visiting: &mut BTreeSet<FloatPin>,
        ) -> Result<(), String> {
            let mut callees = BTreeSet::new();
            collect_float_pins(&self.lower(source)?, &mut callees);
            for pin in callees {
                if bodies.contains_key(&pin) {
                    continue;
                }
                let callee = self.sources.get(&pin)
                    .ok_or_else(|| format!("unresolved exact float call {pin:?}"))?;
                if !visiting.insert(pin.clone()) {
                    return Err(format!("the resolved float call closure is cyclic through {pin:?}"));
                }
                self.visit_closure(callee, bodies, visiting)?;
                visiting.remove(&pin);
                let body = self.bodies.borrow_mut()
                    .entry(pin.clone())
                    .or_insert_with(|| self.project_pin(&pin))
                    .clone()
                    .map_err(|reason| format!("cannot project float callee {pin:?}: {reason}"))?;
                bodies.insert(pin, body);
            }
            Ok(())
        }
    }

    /// The explicit equivalence status of one published float row.
    #[derive(Clone, Debug, PartialEq, Eq)]
    enum RowStatus {
        /// Both lowerings produce the same canonical BodyHash.
        Equivalent(String),
        /// At least one projection cannot produce a validated hash.
        NotRepresentable(String),
        /// The old frontend has no form for the body.
        UnsupportedByOldFrontend(String),
    }

    impl RowStatus {
        fn code(&self) -> &'static str {
            match self {
                Self::Equivalent(_) => "EQUIVALENT",
                Self::NotRepresentable(_) => "NOT_REPRESENTABLE",
                Self::UnsupportedByOldFrontend(_) => "UNSUPPORTED_BY_OLD_FRONTEND",
            }
        }

        fn reason(&self) -> &str {
            match self {
                Self::Equivalent(_) => "",
                Self::NotRepresentable(reason) | Self::UnsupportedByOldFrontend(reason) => reason,
            }
        }
    }

    /// The pinned inventory: (implementation hash, status, reason). Every
    /// float row of `draft/packages/libm/functions.json` must appear here
    /// exactly once; a row whose hash changes fails this test until it is
    /// reclassified explicitly.
    const INVENTORY: &[(&str, &str, &str)] = &[
    ("00bc4640f1dd9fccd2440d7d7896606d5b505c82aed5d0cd376eea6493dbc5e8", "EQUIVALENT", ""),
    ("070e89208dccb337fd2b880264ddc976775969027a19a4d51876ae9a7d7053b2", "EQUIVALENT", ""),
    ("0756e862e9a37b17a7c71094d5c7d71418faa34c8c61fe7945f4c12868631418", "EQUIVALENT", ""),
    ("077ec430c0ec3bed86fe8dff1c5e39a05c96e60ca9c549beacdb29ed3a92ba3a", "EQUIVALENT", ""),
    ("08d2131c70f04f48ae20b6e63e3b889e979312b764668db6dd4b04d5d64b6036", "EQUIVALENT", ""),
    ("09142780503d94654cc4e200819157a570a23e9fc3a42b84e816c71699bfd5ec", "EQUIVALENT", ""),
    ("101523a1897bf87ecfbafdc2fa70a6b4f74d9a8e1142f7ae405dfe7694b85056", "EQUIVALENT", ""),
    ("12385841dc1056e8ef9af84574457f30ed858f81d5742660f2996b7ce38ba72b", "EQUIVALENT", ""),
    ("18b42045a1bb03a0978047a7309cc97c331e7daf4597991c86328f5e83403b32", "EQUIVALENT", ""),
    ("1c133b59f19e99eed0291eec9668cba8930f2e08a1f4a4bdf57d6c7f27508943", "EQUIVALENT", ""),
    ("1cb431f5dd37a76f25b7e9003e58facfb03aeeb3ceb17440e01ff220ccf0e4d1", "EQUIVALENT", ""),
    ("20c1a37ebe60c912f629d0409c56067e0a45678ef0d734471bcc73a6bab589ce", "EQUIVALENT", ""),
    ("2350a2a519a28d1d1ad290cf4d95ba8099c9f4cc66311c50777d17b456eda951", "EQUIVALENT", ""),
    ("23ebfa60544ce9b86b9ae5fee6660c0bd9967e3ac0525b5fd4f0b8092f64fc0d", "EQUIVALENT", ""),
    ("2506377b750c6173760ae88560301af1bc3c2e4f30f2cd4179e0ab24dce80e03", "EQUIVALENT", ""),
    ("2b6784bf194eb33efd7f1801b6f1bf6b3e2354362345fbcd9ad086f1995340e7", "EQUIVALENT", ""),
    ("33aec9e9c8845ed5f23713f094a232f252bfe37974e21671bd589021a1779bf4", "EQUIVALENT", ""),
    ("3455cc15cc594aac7fa435fedb68c9faef710f9322c21420a268d29c7363c356", "EQUIVALENT", ""),
    ("35260d1187a32458e241c7f07d74e0863109d866ccca20150b16a6d079b1d32c", "EQUIVALENT", ""),
    ("39a7c6d62db2386a1f21887b507656f270135f330675c3963ea34eb795acd6e7", "EQUIVALENT", ""),
    ("3e1c114f1b552c1d033faf8aab5cd806d80c25289958363d1f8aacc9dc1a0ead", "EQUIVALENT", ""),
    ("402379ae65f2410e483ca0bcd42214783b0b43573fe9a7920b57b6a3901c59a2", "EQUIVALENT", ""),
    ("40994a976899e427ee46dc66252b9b38e4e644f43b1746a19dad692f86496c8a", "EQUIVALENT", ""),
    ("41002c669fd70e489f66c4027b9ff241206cf232098e3482b1601aae7e60a9e7", "EQUIVALENT", ""),
    ("41c6960e24b69be4dd7eb030ae55aa25d2b8be26a8d86b0f8e87438f25112b1d", "EQUIVALENT", ""),
    ("439ef23460b69d840dfa4a7f26c5e2b16532d3686f5332f5b26a2cb33710254e", "EQUIVALENT", ""),
    ("43fcdefbac4e4f5b1693fa69fa4ce0a630a3707fde526b7b9d3d3ac401c1ffa6", "EQUIVALENT", ""),
    ("45ede43999693e5eaedb4dcd6ff9615dd0ba39fcda04c144a130dc12b617c889", "EQUIVALENT", ""),
    ("46487e6708ebf6fc11a153930c90a8546567a9a46efa7eae58eaed50bdfc85de", "EQUIVALENT", ""),
    ("488f713798256ad71d9ac7c7b3c7f0010b0b796abea3a0e58e744ae14193b668", "EQUIVALENT", ""),
    ("4a004859c7e05761a297df87e479e8b2eb73d9d3f20ba9e93ccc191a11df575c", "EQUIVALENT", ""),
    ("4edea0972554a6fd32e023458300dbaa1fd3bfacfd3860a24914cb4d8da1ea6b", "EQUIVALENT", ""),
    ("5666c8ce8de24d590135a0277872ae1b756a4c3147b632987e58b06eb69b4147", "EQUIVALENT", ""),
    ("56802f5b2f4dc573935965c193f04d39a2936ff53d19c5c3cb17977eaf1bf954", "EQUIVALENT", ""),
    ("56ff62f55d392d4be77edec3e89fa487cff530ef7aa198042c6a698ce4bc3052", "EQUIVALENT", ""),
    ("583d42cf0693ac2db82f3cb8bfb64a7404b926bf63238cf8e0f1305128836e6e", "EQUIVALENT", ""),
    ("5841bb8a8c4ac00d0d36b920e68772574f0e2dab352f20d926681fb5cffa5495", "EQUIVALENT", ""),
    ("61b56c9fc9c4b3f1b2d6c05833f8c3569c2ebd4844b5133b59cd5cf978c042bd", "EQUIVALENT", ""),
    ("621056b1c8ffc32f7a60ed2ef42d138057f725a20baa8165f018b91bd6e93e2e", "EQUIVALENT", ""),
    ("623aaba259121ba05c1bebf54628862d7b2739d3ca44d3eebc44feee37a7d24e", "EQUIVALENT", ""),
    ("62c20b6a3dbc5e47b76639caa92d9b2c4726ff62d96bf3fbb75f21d633a51415", "EQUIVALENT", ""),
    ("62e184006595d511e96196fd22a262c542e3c014bbf8f4fcff144e72b95a57da", "EQUIVALENT", ""),
    ("651773c85c255987cebb397d4af7219ac9ef5dc6988d39fef1409cc230a12fc1", "EQUIVALENT", ""),
    ("65c4527afdd16d7aa815089597f0683e7d02ab76df4b3b0db4ec81777ad647a2", "EQUIVALENT", ""),
    ("669521851295104897aa4389aff48d830b7224c774c14e827e1e6a874db1875b", "EQUIVALENT", ""),
    ("684966313a46a300cb4bb5ee49ba2885c483ad659d0065198dce03281d45876f", "EQUIVALENT", ""),
    ("689caad2cee30394a4b7ca2855e1d18cae3e53f2b561f20f0aedce7d0409bcd0", "EQUIVALENT", ""),
    ("6e0e8ec9156d6158484c30d33e2a08256cd0d955d33ffc9b624e01750305c05e", "EQUIVALENT", ""),
    ("6ea29c4a6ec35e769430ecaa2e74ff1c8b0a93865d23525e2cd8cbdc92751606", "EQUIVALENT", ""),
    ("723a019cef460a156b3175fc26736de9e50e24137dead5b3e9f9fba38fc8557a", "EQUIVALENT", ""),
    ("73e4e2a03f9f13aa1d37d480db4b6f2c27fdeeb939da7213eda6032977c34be1", "EQUIVALENT", ""),
    ("74a32d523a265ccde785bb8482af97a859804c2b9e2b5c73127ebe6ebd8e39dd", "EQUIVALENT", ""),
    ("74c06c8302e64fb1da909ca652ac11746cbfe80fc6ab0f7bb5f2345a1d151470", "EQUIVALENT", ""),
    ("766263b3af88720bb74492afeae2a8a4bdaeec1dfefa4be3d48f4bebba11e0bb", "EQUIVALENT", ""),
    ("79522bd2d17f84b046b1a8295a2a4d3fcf33dc176162de2bdad76253149a8d22", "EQUIVALENT", ""),
    ("7b6c69717cdb2a7aed06b7d705e5bace8cb7955bd6759b420862cb4ede3de44f", "EQUIVALENT", ""),
    ("811dc30a11c420355d3d7e646177b3f668c095f6a9143c976922da27574d5441", "EQUIVALENT", ""),
    ("86236ceac52aaed6abee75067dd9f35245deecdfa8f74689fc80ad378571e729", "EQUIVALENT", ""),
    ("8739a785637f3f8786c9ea374dcb181a1d0cdc7628a5b60ddfac97e61bcf39a9", "EQUIVALENT", ""),
    ("8761a8f981e3eed82196084f4ecad4cca488517bdc29c723f72afbb80bad9884", "EQUIVALENT", ""),
    ("8784cfa6c6a954ec9aa233f162b9458b026ae4b6309fe88496ea8588fa3be319", "EQUIVALENT", ""),
    ("88768cbf5fcc807e06d5d88e190bee9509cf96306ab10a8ebf0a1d601c031b85", "EQUIVALENT", ""),
    ("89cc7fecca1707ff9238c5a54cd75762fff68acc2138d1ed21794b9adbf79cb9", "EQUIVALENT", ""),
    ("904d336b4c9d83afe69b4a89ffd3303e1eed1d8cf7c06d2e23529f42e6a59a6b", "EQUIVALENT", ""),
    ("93f07ee013bb9a986ecb0d22c83588fc4c8264a3c20651b1897717c5d3a370c0", "EQUIVALENT", ""),
    ("97dc9d7d3a2e4b22490b616ac7eb0fd04532dd4a8bc7eb389ea9ed2ba6bc331f", "EQUIVALENT", ""),
    ("99667d8dc3f47f333791a6b8de8e7920dcab0561e3258ced77aed74f0a030678", "EQUIVALENT", ""),
    ("9b5bc77ce34094ae1a9c7aafb0f25e2f6a7e752f9a4594efc68bfb0f9085372a", "EQUIVALENT", ""),
    ("9b8cf65f99e93d1d011085dad1bd9d1e6a8c6a510d262b2a10634e5d36188926", "EQUIVALENT", ""),
    ("9c9715458c8d1f15126f981e65c4e5391388bd8f6caf3f9110a58aefaec6057a", "EQUIVALENT", ""),
    ("a4f3579d09b2ce3014c1eede75225a2e76b6356095abf08da33562b02d19e4d2", "EQUIVALENT", ""),
    ("a7e9b1f7461c518243e2a8387423f201e7812aedbc6d87f9f53ef9131b739073", "EQUIVALENT", ""),
    ("af2167ff3e68136ed5bc78359721f8ae2309715d455251050553675bfd9a0ddc", "EQUIVALENT", ""),
    ("b145316b23862d39f67c4828469747d8ea42b863b095b6dd72ae26b4f12d9cc0", "EQUIVALENT", ""),
    ("b2088197fdc28a4ded5759721cc0142b17b1cd24031b7c94c09be52da19a355c", "EQUIVALENT", ""),
    ("b24a4e4ce731004da1191abadeb139f9cd57327002385527dad61059a225b48a", "EQUIVALENT", ""),
    ("b51ec7d387fbd1e536231db41f23f931ac3c7d9092ee6aa91d3e00422d5b1550", "EQUIVALENT", ""),
    ("b6bbedd557bab576f08eaeb904ddfe8338bf49512b8e25eb85245012f76bc7ae", "EQUIVALENT", ""),
    ("b7e5c0b2eda1476dee4ad82567ad75412048dba6e3a46d78761efa20724b8b1b", "EQUIVALENT", ""),
    ("b87b0802c8a7949268b8305f66534b4324fd58f52815dcc7f72a4f580a45b95e", "EQUIVALENT", ""),
    ("bd6d2f027caeeb3defc1accd509e250a00055137eff428e0892c86cc61344761", "EQUIVALENT", ""),
    ("bd6f5293bc506b2ce2cf238fffcc9dd05c599a43126afe85303a4597b1e844a1", "EQUIVALENT", ""),
    ("bfe991a602a11e4599508f6753dae6d64ddf59611899de38b43aafaec67c098f", "EQUIVALENT", ""),
    ("c07f29fb78a6eed87faad4ddd6e07958c36730d5bc8e6fe4d3b2d406985286dc", "EQUIVALENT", ""),
    ("c5a6873725661f6a12fe6a4c99f2c78a6c6b06e7937a549f9882f5296b122d13", "EQUIVALENT", ""),
    ("caaf1217b1fbb63214a03c64bfc0b2b7193b8bbe8ab8e860ea3f3b86be739fcc", "EQUIVALENT", ""),
    ("cc3de1096efdaff8cfe1677fbec5b9103b33be654b38031f0503a2527cd62ec4", "EQUIVALENT", ""),
    ("cd1fc4b42b7003e0e244e8458c0a35459870d7cfa01ef8287a12c7184d672a1c", "EQUIVALENT", ""),
    ("cd26e1cc9b30ffa397bc9d3d52a3dadf3e15220ad4ffe93b6bb564dd33e33997", "EQUIVALENT", ""),
    ("d416ae873ff61a4ceb9ced6e3484974ac482343ebd9e8d50411c3132c6cc75b6", "EQUIVALENT", ""),
    ("d42a47defe9464c2a2f413f2bd24f6299bfc39b40d2b0a633fbb757ebd5cf4b2", "EQUIVALENT", ""),
    ("d49498276c8f0cac582cb1970ad8f2c9cf78e2188dee23bb0d267f4f52152214", "EQUIVALENT", ""),
    ("d59ab4c6f82f621cb2e0ce0e9c0b78178f7e9f117738ff9d66e67c3ff76a54cb", "EQUIVALENT", ""),
    ("d7eb7986f85cc8dc85bdbf15c9709595bb553b520036f108d3ea7e55158b013a", "EQUIVALENT", ""),
    ("d846fd96e6557af5c970aeae297b1f7406c944c7c9718b988c8e787daf33e662", "EQUIVALENT", ""),
    ("db4c776fb8e3fe4766996fb852706050b68d292557909a53282cd5d1057bee38", "EQUIVALENT", ""),
    ("df7a7a72a46ceff169466c8edd311da3da6a392c833757d31126bb467de5a072", "EQUIVALENT", ""),
    ("e0551e8974a2fed32a1955dab591c269a34ad6eb4f8f3484b24210743a4038e9", "EQUIVALENT", ""),
    (ABS_F80, "EQUIVALENT", ""),
    ("e8f017830ba31cd92a24fa3fae7f66de7b904158809c98757afddaf0f2510b06", "EQUIVALENT", ""),
    ("e9a75b321f93e7be6230a213eed018d64a3e1cde6fa55a1a32cd720d2eac4a26", "EQUIVALENT", ""),
    ("ea5f5609649bf5809fa6d9a9f356c18460cc38fd1d97326d902638ddf02cf912", "EQUIVALENT", ""),
    ("ec7d43f58a2d09574da087121311f90c623f875bfc4799d72cf3c4df966b0edd", "EQUIVALENT", ""),
    ("f22e0804575ef5580ba2bb28e6e34dfd9dfb14a404dc6d5c47f72c73242e4504", "EQUIVALENT", ""),
    ("f417776c7f74a19b2e71c3d1554e14dacdf7f9e58b3a1daf3dcc2ceb8528c36b", "EQUIVALENT", ""),
    ("f68e951a37dc079ba329c99ea05cb45a24a49439b4ac697d8d8057e3625f6e57", "EQUIVALENT", ""),
    ("f79b3f7568cdeca2b2e3563f0e8510d242a8db27868832fc12dd88d800ecc078", "EQUIVALENT", ""),
    ("f79babb2005d1b4e598bdf57fdc84273e119f44d4941475d1492256960ec4130", "EQUIVALENT", ""),
    ("f817e90400d7a197f0c03727814b4c67d8b01620dd1ba968f229bfce9d0f8321", "EQUIVALENT", ""),
    ("f992d7dfb371f92769929603842f36f7ef46eccb8d163ed5eb6ec4f5271b4af2", "EQUIVALENT", ""),
    ("fa63d5a6d86aa364261c2cc0c272322ffcb0219d0046211f5d234cde1b401e67", "EQUIVALENT", ""),
    ("fdb2039d510c5c2aacb436ef4cd008212e46136a658034950446a3e56ac895b8", "EQUIVALENT", ""),
    ("ffcf42e4a6fa67823971037d22c4d8cb9da8d556fb25dce1114cb7835d8df956", "EQUIVALENT", ""),
    ];

    #[test]
    fn published_float_rows_have_explicit_equivalence_status() {
        let package_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/libm");
        let rows: Vec<Json> = serde_json::from_str(
            &std::fs::read_to_string(package_path.join("functions.json")).expect("the libm functions"),
        )
        .expect("a JSON array of function rows");
        let signatures: Vec<Json> = serde_json::from_str(
            &std::fs::read_to_string(package_path.join("function_signatures.json"))
                .expect("the libm signatures"),
        )
        .expect("a JSON array of signature rows");
        let signature_of = |hash: &str| -> String {
            signatures
                .iter()
                .find(|row| row["functionSignatureHash"].as_str() == Some(hash))
                .map(|row| row["functionSignatureContent"].as_str().unwrap_or_default().to_owned())
                .unwrap_or_default()
        };
        let float_markers = ["F16", "F32", "F64", "F80", "E4M3FN", "E5M2"];
        let float_rows: Vec<&Json> = rows
            .iter()
            .filter(|row| {
                let signature = signature_of(row["functionSignatureHash"].as_str().unwrap_or_default());
                float_markers.iter().any(|marker| signature.contains(marker))
            })
            .collect();
        assert_eq!(
            float_rows.len(),
            INVENTORY.len(),
            "the float-row inventory covers every row exactly once ({} rows, {} entries)",
            float_rows.len(),
            INVENTORY.len()
        );
        // The named float call resolution runs over the loaded package: the
        // same mechanism the package-wide classifier uses.
        let package = llmlang_spg::load(
            &package_path,
            llmlang_spg::SUPPORTED_LANGUAGE_VERSIONS,
            llmlang_spg::LoadOptions::default(),
        ).expect("the libm package loads");
        let mut package_calls = PackageFloatCalls::build(&package);
        assert!(package_calls.admit_abs_edge(&package));
        let mut archived_sqrt = crate::f80_sqrt_archive_comparison::compare(&package)
            .expect("archived F80 square-root comparisons");
        let mut statuses = std::collections::BTreeMap::new();
        for row in &float_rows {
            let hash = row["implHash"].as_str().expect("an implementation hash").to_owned();
            let body = row["canonicalBody"].as_str().expect("a canonical body").to_owned();
            let signature = signature_of(row["functionSignatureHash"].as_str().unwrap_or_default());
            let derived = derive_status_with_calls(&body, &signature, Some((&package_calls, &hash)));
            let derived = match archived_sqrt.remove(&hash) {
                Some((historical, candidate)) => {
                    assert_eq!(derived.code(), "NOT_REPRESENTABLE", "ordinary U128 projection changed for {hash}");
                    classify_hashes(Ok(historical), Ok(candidate))
                }
                None => derived,
            };
            statuses.insert(hash, derived);
        }
        assert!(archived_sqrt.is_empty(), "missing archived F80 square-root inventory rows");
        for (hash, status, reason) in INVENTORY {
            let derived = statuses
                .get(*hash)
                .unwrap_or_else(|| panic!("inventory hash {hash} is not a current libm float row"));
            assert_eq!(derived.code(), *status, "row {hash} changed status to {derived:?}");
            assert_eq!(derived.reason(), *reason, "row {hash} changed reason");
        }
        // Every row is inventoried exactly once: the map has one entry per
        // row and the loop above matched all of them.
        assert_eq!(statuses.len(), INVENTORY.len());
    }

    /// Every EQUIVALENT inventory row carries matching BodyHash values from
    /// both lowering paths: the historical lowering and the canonical
    /// projection produce the same canonical AST under the same schema and
    /// edition, compared explicitly for each row.
    #[test]
    fn equivalent_float_rows_match_body_hashes_across_both_paths() {
        let package = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/libm");
        let rows: Vec<Json> = serde_json::from_str(
            &std::fs::read_to_string(package.join("functions.json")).expect("the libm functions"),
        ).expect("a JSON array of function rows");
        let signatures: Vec<Json> = serde_json::from_str(
            &std::fs::read_to_string(package.join("function_signatures.json"))
                .expect("the libm signatures"),
        ).expect("a JSON array of signature rows");
        let signature_text = |hash: &str| signatures.iter()
            .find(|row| row["functionSignatureHash"].as_str() == Some(hash))
            .map(|row| row["functionSignatureContent"].as_str().unwrap_or_default().to_owned())
            .unwrap_or_default();
        let compared = INVENTORY.iter()
            .filter(|(_, status, _)| *status == "EQUIVALENT")
            .count();
        let package = llmlang_spg::load(
            &package,
            llmlang_spg::SUPPORTED_LANGUAGE_VERSIONS,
            llmlang_spg::LoadOptions::default(),
        ).expect("the libm package loads");
        let mut package_calls = PackageFloatCalls::build(&package);
        assert!(package_calls.admit_abs_edge(&package));
        let mut archived_sqrt = crate::f80_sqrt_archive_comparison::compare(&package)
            .expect("archived F80 square-root comparisons");
        let mut matched = 0;
        for row in &rows {
            let hash = row["implHash"].as_str().expect("an implementation hash");
            let Some((_, status, _)) = INVENTORY.iter().copied().find(|(pinned, _, _)| *pinned == hash)
            else {
                continue;
            };
            if status != "EQUIVALENT" {
                continue;
            }
            matched += 1;
            if let Some((historical, candidate)) = archived_sqrt.remove(hash) {
                assert_eq!(historical, candidate, "archived F80 square-root body changed for {hash}");
                continue;
            }
            let body = row["canonicalBody"].as_str().expect("a canonical body");
            let signature = signature_text(row["functionSignatureHash"].as_str().expect("a signature hash"));
            let (parameters, result) = parse_signature(&signature)
                .unwrap_or_else(|| panic!("the inventory signature {signature} parses"));
            // The named float call resolution applies exactly like the
            // derivation: the resolved body pins into the exact direct-call
            // form before both lowerings, and both paths project over the
            // same exact float call catalog.
            let mut syntax = syn::parse_str::<syn::Block>(body).expect("the stored body parses");
            pin_named_float_calls(&mut syntax, &package_calls.pins);
            let historical_ir = block(&syntax, Tail::Function, Reader::ProofFragment)
                .unwrap_or_else(|| panic!("the historical lowering lowers row {hash}"));
            let historical = llmlang_spg::canonical_ast::project_float_ir_with_calls(
                    &parameters, result.clone(), &historical_ir, &package_calls.signatures)
                .unwrap_or_else(|error| panic!("the historical path projects row {hash}: {error}"));
            let canonical_ir = block(&syntax, Tail::Function, Reader::CanonicalProjection)
                .unwrap_or_else(|| panic!("the canonical projection lowers row {hash}"));
            let canonical = llmlang_spg::canonical_ast::project_float_ir_with_calls(
                    &parameters, result.clone(), &canonical_ir, &package_calls.signatures)
                .unwrap_or_else(|error| panic!("the canonical path projects row {hash}: {error}"));
            let historical_hash = historical.body_hash().expect("the historical hash");
            let canonical_hash = canonical.body_hash().expect("the canonical hash");
            assert_eq!(historical_hash, canonical_hash,
                "row {hash} diverges between the historical lowering and the canonical projection");
            let derived = derive_status_with_calls(body, &signature, Some((&package_calls, hash)));
            assert_eq!(derived, RowStatus::Equivalent(historical_hash), "row {hash} changed status");
        }
        assert!(archived_sqrt.is_empty(), "missing archived F80 square-root inventory rows");
        assert_eq!(matched, compared, "every inventory EQUIVALENT row is compared explicitly");
    }

    #[test]
    fn word_complement_matches_native_signed_unsigned_and_wide_words() {
        use llmlang_spg::canonical_ast::project_float_ir;
        let ir = serde_json::json!([[], ["not", ["name", "x"]]]);
        let check = |ty: BodyType, input, expected| {
            let body = project_float_ir(&[("x".into(), ty.clone())], ty, &ir).unwrap();
            assert_eq!(run(&body, &[input], &PrimitiveModels::new()).unwrap(), Outcome::Returned(expected));
        };
        macro_rules! word {
            ($kind:ident, $bits:expr) => {{
                let ty = ScalarType::$kind;
                check(BodyType::Scalar(ty), Value::Integer(ty, i128::from($bits)),
                      Value::Integer(ty, i128::from(!$bits)));
            }};
        }
        // Every possible byte, plus inputs that distinguish inversion within
        // the operand's width from inversion in the host accumulator.
        for byte in u8::MIN..=u8::MAX {
            word!(U8, byte);
            word!(I8, byte as i8);
        }
        word!(U16, 0x8001_u16);
        word!(U32, 0_u32);
        word!(U64, 0x8000_0000_0000_0000_u64);
        word!(I16, i16::MIN);
        word!(I32, i32::MAX);
        word!(I64, -1_i64);
        let wide = 1_u128 << 127;
        check(BodyType::U128, Value::Word128(wide), Value::Word128(!wide));
        check(BodyType::Scalar(ScalarType::Bool), Value::Bool(false), Value::Bool(true));
    }

    #[test]
    fn published_truncations_match_native_bits_at_word_boundaries() {
        let package = llmlang_spg::load(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/libm"),
            llmlang_spg::SUPPORTED_LANGUAGE_VERSIONS,
            llmlang_spg::LoadOptions::default(),
        ).unwrap();
        let calls = PackageFloatCalls::build(&package);
        for (name, ty) in [("libm::trunc_f32", FloatType::F32), ("libm::trunc_f64", FloatType::F64)] {
            let body = calls.project_callee(name).unwrap();
            let callees = calls.closure_for(&calls.sources[&calls.definitions[name]]).unwrap();
            let value = |bits| Value::Float(FloatVal::exact(ty, Bits::Word(bits)));
            for input in [-0.0_f64, -0.75, 1.0, -1.5, 127.75, 8388608.0, 4503599627370496.0] {
                let (bits, expected) = if ty == FloatType::F32 {
                    let x = input as f32;
                    (u64::from(x.to_bits()), u64::from(x.trunc().to_bits()))
                } else {
                    (input.to_bits(), input.trunc().to_bits())
                };
                let actual = run_with_float_callees(
                    &body, &[value(bits)], &PrimitiveModels::new(), &callees,
                ).unwrap();
                assert_eq!(actual, Outcome::Returned(value(expected)), "{name}({input})");
            }
        }
    }

    #[test]
    fn published_word_complements_preserve_sign_payloads_and_rounding() {
        use llmlang_spg::canonical_ast::{
            AuthoredExpression as Expr, AuthoredStatement as Stmt, DirectCall, ScalarBody,
        };
        let package = llmlang_spg::load(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/libm"),
            llmlang_spg::SUPPORTED_LANGUAGE_VERSIONS,
            llmlang_spg::LoadOptions::default(),
        ).unwrap();
        let calls = PackageFloatCalls::build(&package);
        for (format, ty, word, negative, nan) in [
            ("f32", FloatType::F32, ScalarType::U32, 1_u64 << 31, 0x7fc0_1307),
            ("f64", FloatType::F64, ScalarType::U64, 1_u64 << 63, 0x7ff8_0000_0000_1307),
        ] {
            let name = format!("libm::copysign_{format}");
            let actual = calls.project_callee(&name).unwrap();
            // Derive the expected semantic tree directly from the two
            // published pins. This path uses neither reader nor float IR.
            let (params, result) = &calls.surfaces[&calls.definitions[&name]];
            let direct = |operation: &str, argument| {
                let key = &calls.pins[&format!("libm::{operation}_{format}")];
                Expr::FloatDirectCall {
                    reference: DirectCall { impl_hash: key.0.clone(), required_contract_hash: key.1.clone() },
                    signature: calls.signatures[key].clone(),
                    arguments: vec![argument],
                }
            };
            let masked = |input: &str, mask| Box::new(Expr::BitwiseAnd {
                left: Box::new(direct("to_bits", Expr::Name(input.into()))),
                right: Box::new(mask),
            });
            let expected = ScalarBody::normalize(params, result.clone(), &[
                Stmt::Let {
                    name: "mask".into(),
                    ty: BodyType::Scalar(word),
                    initializer: Expr::Integer { ty: word, value: negative.to_string() },
                },
                Stmt::Return(direct("from_bits", Expr::BitwiseOr {
                    left: masked("magnitude", Expr::BitwiseNot { operand: Box::new(Expr::Name("mask".into())) }),
                    right: masked("sign", Expr::Name("mask".into())),
                })),
            ]).unwrap();
            assert_eq!(
                require_matching_body_hashes(&expected, &actual),
                RowStatus::Equivalent(expected.body_hash().unwrap()),
            );
            let callees = calls.closure_for(&calls.sources[&calls.definitions[&name]]).unwrap();
            let float = |bits| Value::Float(FloatVal::exact(ty, Bits::Word(bits)));
            for (magnitude, sign, output) in [
                (0, negative, negative), (negative, 0, 0),
                (nan, negative, nan | negative), (nan | negative, 1, nan),
            ] {
                let outcome = run_with_float_callees(
                    &actual, &[float(magnitude), float(sign)], &PrimitiveModels::new(), &callees,
                ).unwrap();
                assert_eq!(outcome, Outcome::Returned(float(output)), "{name}");
            }
        }

        // At +/-1.5 the complement clears fractional bits and the rounding
        // carry crosses into the next exponent. All four modes exercise it.
        for (mode, positive, negative) in [
            ("round_ties_even", 0x4000, 0xc000),
            ("floor", 0x3fff, 0xc000),
            ("ceil", 0x4000, 0xbfff),
            ("trunc", 0x3fff, 0xbfff),
        ] {
            let body = calls.project_callee(&format!("libm::{mode}_f80")).unwrap();
            let wide = |head, significand| Value::Float(FloatVal::exact(FloatType::F80, Bits::Wide(head, significand)));
            for (input, expected) in [(0x3fff, positive), (0xbfff, negative)] {
                let outcome = run(&body, &[wide(input, 0xc000_0000_0000_0000)], &PrimitiveModels::new()).unwrap();
                assert_eq!(outcome, Outcome::Returned(wide(expected, 1 << 63)), "{mode}, {input:x}");
            }
        }
    }

    #[test]
    fn published_binding_keeps_the_caller_requirement_even_when_both_readers_share_a_resolver() {
        let package = llmlang_spg::load(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/libm"),
            llmlang_spg::SUPPORTED_LANGUAGE_VERSIONS,
            llmlang_spg::LoadOptions::default(),
        ).unwrap();
        let mut calls = PackageFloatCalls::build(&package);
        let caller = &calls.definitions["libm::abs_f80"];
        let source = calls.sources[caller].clone();
        let hash = caller.0.clone();
        let named = "libm::copysign_f80";
        let required = calls.pins[named].clone();
        let provided = calls.definitions[named].clone();
        assert_eq!(required.0, provided.0);
        assert_ne!(required.1, provided.1);
        assert_eq!(calls.edges[&hash], BTreeSet::from([required.clone()]));
        let mut lowered = BTreeSet::new();
        collect_float_pins(&calls.lower(&source).unwrap(), &mut lowered);
        assert_eq!(lowered, calls.edges[&hash]);
        assert!(!calls.signatures.contains_key(&required));
        assert!(calls.project_callee("libm::abs_f80").unwrap_err().contains("unresolved exact float call"));
        assert!(calls.closure_for(&source).is_err());

        let mut no_proof = package.clone();
        no_proof.tables.get_mut("verification_runs").unwrap().clear();
        assert!(!PackageFloatCalls::build(&no_proof).admit_abs_edge(&no_proof));
        let mut wrong_edge = package.clone();
        wrong_edge.tables.get_mut("verification_obligations").unwrap()
            .get_mut(ABS_CALL).unwrap()["caller_required_contract_hash"] = PROVIDED_F80.into();
        assert!(!PackageFloatCalls::build(&wrong_edge).admit_abs_edge(&wrong_edge));
        let mut precondition = package.clone();
        let rule = precondition.tables.get_mut("contract_rules").unwrap().values_mut()
            .find(|rule| rule["contract_hash"] == PROVIDED_F80).unwrap();
        rule["kind"] = "requires".into();
        assert!(!PackageFloatCalls::build(&precondition).admit_abs_edge(&precondition));

        assert!(calls.admit_abs_edge(&package));
        use llmlang_spg::canonical_ast::{DirectCall, FloatCallSignature, ScalarBody};
        let f80 = BodyType::Float(FloatType::F80);
        let historical = ScalarBody {
            callable_form: Default::default(),
            callable_kind: Default::default(),
            parameters: vec![f80.clone()],
            result: f80.clone(),
            statements: vec![Statement::Return {
                value: Expression::FloatDirectCall {
                    reference: DirectCall { impl_hash: COPYSIGN_F80.into(), required_contract_hash: PUBLIC_F80.into() },
                    signature: FloatCallSignature { parameters: vec![f80.clone(), f80.clone()], result: f80 },
                    arguments: vec![
                        Expression::Binding { id: 0 },
                        Expression::FloatLiteral { ty: FloatType::F80,
                            bits: FloatLiteralBits::F80 { sign_exponent: 0, significand: 0 } },
                    ],
                },
            }],
        };
        let projected = calls.project_callee("libm::abs_f80").unwrap();
        // Independent canonical JSON for the F80 binding, positive zero,
        // and the retained public-contract reference.
        let fingerprint = "df236b464de6c856e81d6c318164453869124b7968088a8421c261ae39542271";
        assert_eq!(historical.body_hash().unwrap(), fingerprint);
        assert_eq!(projected.body_hash().unwrap(), fingerprint);
        let callees = calls.closure_for(&source).unwrap();
        assert_eq!(callees.len(), 1);
        let provider = &callees[&required];
        assert_eq!(provider.body_hash().unwrap(), calls.project_pin(&provided).unwrap().body_hash().unwrap());
        let wide = |se, sig| Value::Float(FloatVal::exact(FloatType::F80, Bits::Wide(se, sig)));
        for (sign_exponent, significand) in [(0u16, 0), (0, 1), (0x3fff, 0xdead_beef_0000_0000),
            (0x7ffe, u64::MAX), (0x7fff, 1 << 63)]
        {
            for sign in [0, 0x8000] {
                let result = run_with_float_callees(&projected, &[wide(sign_exponent | sign, significand)],
                    &PrimitiveModels::new(), &callees).unwrap();
                assert_eq!(result, Outcome::Returned(wide(sign_exponent, significand)));
            }
        }

        // Recreate the bad resolver. Even though the two readers now agree
        // on a valid implementation, its contract is not the stored edge.
        calls.pins.insert(named.into(), provided);
        let status = derive_status_with_calls(&source, "(value: F80) -> F80", Some((&calls, &hash)));
        assert!(matches!(status, RowStatus::NotRepresentable(ref reason)
            if reason.contains("missing exact caller")), "{status:?}");

        let sqrt = &calls.definitions["libm::sqrt_f64"];
        let source = &calls.sources[sqrt];
        let status = |calls: &PackageFloatCalls| {
            derive_status_with_calls(source, "(value: F64) -> F64", Some((calls, &sqrt.0)))
        };
        assert!(matches!(status(&calls), RowStatus::Equivalent(_)));
        calls.edges.get_mut(&sqrt.0).unwrap().pop_first().unwrap();
        assert!(matches!(status(&calls), RowStatus::NotRepresentable(reason)
            if reason.contains("missing exact caller")));
    }

    #[test]
    fn exact_private_float_calls_require_the_local_pair_and_an_acyclic_runtime_closure() {
        let mut package = llmlang_spg::load(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/libm"),
            llmlang_spg::SUPPORTED_LANGUAGE_VERSIONS,
            llmlang_spg::LoadOptions::default(),
        ).unwrap();
        let mut calls = PackageFloatCalls::build(&package);
        let source = calls.sources[&calls.definitions["libm::sqrt_f64"]].clone();
        let bodies = calls.closure_for(&source).unwrap();
        assert_eq!(bodies.len(), 4);
        for pin in bodies.keys() {
            assert!(!calls.definitions.values().any(|published| published == pin));
        }
        let pin = bodies.keys().next().unwrap();
        let wrong_contract = &calls.definitions["libm::sqrt_f64"].1;
        for forged in [source.replace(&pin.1, wrong_contract), source.replace(&pin.0, &"0".repeat(64))] {
            let status = derive_status_with_calls(&forged, "(value: F64) -> F64", Some((&calls, &calls.definitions["libm::sqrt_f64"].0)));
            assert!(matches!(status, RowStatus::NotRepresentable(ref reason)
                if reason.contains("unresolved exact float call")), "{status:?}");
            assert!(calls.closure_for(&forged).unwrap_err().contains("unresolved exact float call"));
        }
        // A projected caller can still reach a helper outside the supported
        // arithmetic fragment. The runtime cannot substitute a host sqrt.
        let wide = "libm::sqrt_f80";
        calls.project_callee(wide).unwrap();
        assert!(calls.closure_for(&calls.sources[&calls.definitions[wide]]).unwrap_err().contains("U128"));
        calls.sources.insert(pin.clone(), source.clone());
        assert!(calls.closure_for(&source).unwrap_err().contains("cyclic"));

        // A missing contract or a target-only implementation cannot enter
        // the portable exact catalog even if the spelling is well formed.
        let functions = package.tables.get_mut("functions").unwrap();
        functions.get_mut(&pin.0).unwrap()["arch"] = Json::from("x86_64");
        assert!(!PackageFloatCalls::build(&package).signatures.contains_key(pin));
        package.tables.get_mut("functions").unwrap().get_mut(&pin.0).unwrap()["arch"] = Json::from("");
        package.tables.get_mut("contracts").unwrap().remove(&pin.1).unwrap();
        assert!(!PackageFloatCalls::build(&package).signatures.contains_key(pin));
    }

    #[test]
    fn published_square_roots_and_half_conversion_match_boundary_bits() {
        let package = llmlang_spg::load(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/libm"),
            llmlang_spg::SUPPORTED_LANGUAGE_VERSIONS,
            llmlang_spg::LoadOptions::default(),
        ).unwrap();
        let calls = PackageFloatCalls::build(&package);
        let evaluate = |name: &str| {
            let body = calls.project_callee(name).unwrap();
            let callees = calls.closure_for(&calls.sources[&calls.definitions[name]]).unwrap();
            move |input: FloatVal| {
                let result = run_with_float_callees(
                    &body, &[Value::Float(input)], &PrimitiveModels::new(), &callees,
                ).unwrap();
                let Outcome::Returned(Value::Float(observed)) = result else {
                    panic!("expected a float result, got {result:?}");
                };
                observed.bits
            }
        };
        let sqrt64 = evaluate("libm::sqrt_f64");
        for value in [0.0_f64, -0.0, f64::from_bits(1), f64::MIN_POSITIVE, 0.5, 1.0, 2.0,
                      3.0, 4.0, f64::MAX, f64::INFINITY] {
            let input = FloatVal::exact(FloatType::F64, Bits::Word(value.to_bits()));
            assert_eq!(sqrt64(input), Bits::Word(value.sqrt().to_bits()), "{value:?}");
        }
        let sqrt16 = evaluate("libm::sqrt_f16");
        for bits in [0, 0x8000, 1, 0x03ff, 0x0400, 0x3800, 0x3c00, 0x4000, 0x4400,
                     0x7bff, 0x7c00, 0xbc00, 0x7d01] {
            let input = FloatVal::exact(FloatType::F16, Bits::Word(bits));
            let expected = float_sqrt(&input).unwrap();
            assert_eq!(sqrt16(input), expected.bits, "{bits:#x}");
        }
        let narrow = evaluate("libm::from_f64_f16");
        for value in [0.0_f64, -0.0, 2f64.powi(-25), 2f64.powi(-24), 2f64.powi(-14),
                      1.0 + 2f64.powi(-11), 1.0 + 3.0 * 2f64.powi(-11), -1.5,
                      65504.0, 65520.0, f64::INFINITY, f64::NAN] {
            let input = FloatVal::exact(FloatType::F64, Bits::Word(value.to_bits()));
            let expected = float_cast(FloatType::F16, &input).unwrap();
            assert_eq!(narrow(input), expected.bits, "{value:?}");
        }
    }

    /// The named float call resolution of the closed group: a resolved
    /// qualified call pins into the exact direct-call node with the callee's
    /// float call signature, and the oracle evaluates the node through the
    /// pinned callee body over both lowering paths' agreeing BodyHash.
    #[test]
    fn named_float_calls_project_and_evaluate_through_the_resolved_catalog() {
        let package_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/libm");
        let package = llmlang_spg::load(
            &package_path,
            llmlang_spg::SUPPORTED_LANGUAGE_VERSIONS,
            llmlang_spg::LoadOptions::default(),
        ).expect("the libm package loads");
        let package_calls = PackageFloatCalls::build(&package);
        // The absolute-value row calls two resolved callees; both pin into
        // exact direct-call nodes carrying the callee signatures.
        let body = "{ libm::from_bits_f64(libm::to_bits_f64(value) & 0x7fff_ffff_ffff_ffffu64) }";
        let (parameters, result) = parse_signature("(value: F64) -> F64").expect("the signature parses");
        let bodies = package_calls.closure_for(body).expect("the abs closure resolves");
        assert_eq!(bodies.len(), 2, "the abs closure reaches to_bits and from_bits");
        let mut syntax = syn::parse_str::<syn::Block>(body).expect("the body parses");
        pin_named_float_calls(&mut syntax, &package_calls.pins);
        let ir = block(&syntax, Tail::Function, Reader::CanonicalProjection).expect("the body lowers");
        let canonical = llmlang_spg::canonical_ast::project_float_ir_with_calls(
            &parameters, result.clone(), &ir, &package_calls.signatures,
        ).expect("the resolved body projects");
        assert!(matches!(
            canonical.statements.as_slice(),
            [llmlang_spg::canonical_ast::Statement::Return {
                value: llmlang_spg::canonical_ast::Expression::FloatDirectCall { arguments, .. },
            }] if arguments.len() == 1
        ), "the outer call pins into the direct-call node");
        // Both lowering paths agree on the resolved body, and the oracle
        // evaluates the direct calls through the pinned callee bodies: the
        // absolute value of a negative finite word clears the sign bit.
        let historical_ir = block(&syntax, Tail::Function, Reader::ProofFragment).expect("the body lowers");
        let historical = llmlang_spg::canonical_ast::project_float_ir_with_calls(
            &parameters, result, &historical_ir, &package_calls.signatures,
        ).expect("the resolved body projects on the historical path");
        assert_eq!(
            historical.body_hash().expect("the historical hash"),
            canonical.body_hash().expect("the canonical hash"),
            "the resolved body agrees across both lowering paths",
        );
        let input = Value::Float(FloatVal::exact(FloatType::F64, Bits::Word(0xc000000000000000)));
        let outcome = run_with_float_callees(&canonical, &[input], &PrimitiveModels::new(), &bodies)
            .expect("the oracle evaluates the resolved direct calls");
        match outcome {
            Outcome::Returned(Value::Float(value)) => {
                assert_eq!(value.bits, Bits::Word(0x4000000000000000), "the sign bit cleared: {value:?}");
            }
            other => panic!("the abs callee evaluated through its body: {other:?}"),
        }
        // An unresolved qualified spelling keeps the projection's own
        // fail-closed refusal: no resolution, no node, no evaluation.
        let unresolved = derive_status(
            "{ libm::not_a_resolved_call(value) }",
            "(value: F64) -> F64",
        );
        let RowStatus::NotRepresentable(reason) = unresolved else {
            panic!("an unresolved spelling must fail closed: {unresolved:?}");
        };
        assert!(reason.contains("named float calls outside"), "{reason}");
    }

    /// A supported construct whose historical path has no canonical AST
    /// blocks the EQUIVALENT classification: the float-option `Some` payload
    /// projects through the canonical reader, but the historical lowering's
    /// `some_integer` form does not admit a float payload, so the hash
    /// comparison cannot complete and the row fails closed with the missing
    /// AST coverage as the reason.
    #[test]
    fn missing_historical_ast_coverage_blocks_equivalent() {
        let derived = derive_status("{ return Some(x); }", "(x: F64) -> Option<F64>");
        let RowStatus::NotRepresentable(reason) = &derived else {
            panic!("the missing historical coverage must not be EQUIVALENT: {derived:?}");
        };
        assert!(reason.contains("missing AST coverage on the historical path"), "{reason}");
        // The canonical path alone admits the body: the historical path is
        // the blocker, not the construct.
        let syntax = syn::parse_str::<syn::Block>("{ return Some(x); }").expect("the body parses");
        let ir = block(&syntax, Tail::Function, Reader::CanonicalProjection)
            .expect("the canonical projection lowers the body");
        let (parameters, result) = parse_signature("(x: F64) -> Option<F64>")
            .expect("the signature parses");
        assert!(llmlang_spg::canonical_ast::project_float_ir(&parameters, result, &ir).is_ok(),
            "the canonical path projects the float-option payload");
    }

    /// A hash mismatch between the two paths fails the equivalence check
    /// instead of assigning EQUIVALENT: two canonical ASTs from different
    /// bodies never pass the comparison, and identical ASTs do.
    #[test]
    #[should_panic(expected = "BodyHash mismatch")]
    fn body_hash_mismatch_fails_the_equivalence_check() {
        let (parameters, result) = parse_signature("(x: F64) -> F64").expect("the signature parses");
        let project = |source: &str| {
            let syntax = syn::parse_str::<syn::Block>(source).expect("the mutant parses");
            let ir = block(&syntax, Tail::Function, Reader::CanonicalProjection)
                .expect("the canonical projection lowers the body");
            llmlang_spg::canonical_ast::project_float_ir(&parameters, result.clone(), &ir)
                .expect("the mutant projects")
        };
        let base = project("{ return x; }");
        let mutant = project("{ return x + 1.0; }");
        assert_eq!(
            require_matching_body_hashes(&base, &base),
            RowStatus::Equivalent(base.body_hash().unwrap()),
        );
        // The same classifier feeds snapshot regeneration. A mismatch
        // must never return a status that could enter a new snapshot.
        let _ = require_matching_body_hashes(&base, &mutant);
    }

    /// The scalar channel compares the canonical ASTs of both lowering
    /// paths: the historical lowering and the canonical projection produce
    /// the same BodyHash for an admitted body across the ordinary, total and
    /// overflow-option callable forms.
    #[test]
    fn scalar_channel_matches_body_hashes_across_both_paths() {
        let signature = |result: &str| llmlang_spg::FunctionSignature {
            typed: serde_json::json!({"parameters": [{"name": "a", "type": "I64"}], "result": result}),
        };
        let edition = llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION;
        let ordinary = "{ let b = a + 1; return b; }";
        let canonical = crate::scalar_source::project_canonical_source(
            signature("I64"), ordinary, edition).unwrap();
        let historical = crate::scalar_source::project_historical_scalar_source(
            signature("I64"), ordinary, edition).unwrap();
        assert_eq!(canonical.body_hash().unwrap(), historical.body_hash().unwrap());
        assert_eq!(
            require_matching_body_hashes(&historical, &canonical),
            RowStatus::Equivalent(historical.body_hash().unwrap()),
        );

        let total_source = "{ total_scalar({ return a + 1; }) }";
        let canonical_total = crate::scalar_source::project_canonical_source(
            signature("I64"), total_source, edition).unwrap();
        let historical_total = crate::scalar_source::project_historical_scalar_source(
            signature("I64"), total_source, edition).unwrap();
        assert_eq!(canonical_total.body_hash().unwrap(), historical_total.body_hash().unwrap());
        assert_eq!(
            require_matching_body_hashes(&historical_total, &canonical_total),
            RowStatus::Equivalent(historical_total.body_hash().unwrap()),
        );

        let option_source = "{ return try_arithmetic(a + 1); }";
        let canonical_option = crate::scalar_source::project_canonical_source(
            signature("Option<I64>"), option_source, edition).unwrap();
        let historical_option = crate::scalar_source::project_historical_scalar_source(
            signature("Option<I64>"), option_source, edition).unwrap();
        assert_eq!(canonical_option.body_hash().unwrap(), historical_option.body_hash().unwrap());
        assert_eq!(
            require_matching_body_hashes(&historical_option, &canonical_option),
            RowStatus::Equivalent(historical_option.body_hash().unwrap()),
        );
    }


    /// All executable families use this gate before any snapshot can be
    /// compared or regenerated. Missing projections are coverage gaps.
    /// Two valid but different hashes expose a semantic disagreement.
    fn classify_hashes(
        historical: llmlang_spg::Result<String>,
        canonical: llmlang_spg::Result<String>,
    ) -> RowStatus {
        match (historical, canonical) {
            (Ok(left), Ok(right)) => {
                assert_eq!(left, right, "BodyHash mismatch between historical and canonical projections");
                RowStatus::Equivalent(left)
            }
            (Err(error), _) | (_, Err(error)) => RowStatus::NotRepresentable(format!(
                "the canonical AST hash of one path is unavailable: {error}"
            )),
        }
    }

    fn require_matching_body_hashes(
        historical: &llmlang_spg::canonical_ast::ScalarBody,
        canonical: &llmlang_spg::canonical_ast::ScalarBody,
    ) -> RowStatus {
        classify_hashes(historical.body_hash(), canonical.body_hash())
    }

    /// Compare the two projections for this row in the same edition. Each
    /// resolved callee has its own inventory row and completeness check.
    fn derive_status(body: &str, signature: &str) -> RowStatus {
        derive_status_with_calls(body, signature, None)
    }

    /// The same derivation over the named float call resolution: the body's
    /// resolvable qualified calls pin into the exact direct-call form before
    /// both lowerings. Each resolved callee is compared in its own row.
    /// A `None` resolution lowers the stored body unchanged.
    fn derive_status_with_calls(body: &str, signature: &str, calls: Option<(&PackageFloatCalls, &str)>) -> RowStatus {
        let Some((parameters, result)) = parse_signature(signature) else {
            return RowStatus::NotRepresentable("the signature spellings stay outside the parsed surface".to_owned());
        };
        let mut syntax = syn::parse_str::<syn::Block>(body).expect("the stored body parses");
        if let Some((calls, _)) = calls {
            pin_named_float_calls(&mut syntax, &calls.pins);
        }
        let project = |ir: &Json| match calls {
            Some((calls, _)) => llmlang_spg::canonical_ast::project_float_ir_with_calls(
                &parameters, result.clone(), ir, &calls.signatures,
            ),
            None => llmlang_spg::canonical_ast::project_float_ir(&parameters, result.clone(), ir),
        };
        // The old frontend's verdict comes first: a body the proof fragment
        // does not lower stays UNSUPPORTED_BY_OLD_FRONTEND regardless of the
        // resolved call closure, exactly like the state machine's decision
        // order.
        let historical_ir = match block(&syntax, Tail::Function, Reader::ProofFragment) {
            Some(ir) => ir,
            None => return RowStatus::UnsupportedByOldFrontend(
                "the proof fragment does not lower the stored body".to_owned(),
            ),
        };
        let canonical = match block(&syntax, Tail::Function, Reader::CanonicalProjection) {
            Some(ir) => match project(&ir) {
                Ok(body) => body,
                Err(error) => {
                    return RowStatus::NotRepresentable(format!(
                        "the canonical projection rejects the body: {}",
                        error,
                    ));
                }
            },
            None => {
                return RowStatus::NotRepresentable(
                    "the canonical projection does not lower the stored body".to_owned(),
                );
            }
        };
        let historical_body = match project(&historical_ir) {
            Ok(body) => body,
            Err(error) => {
                return RowStatus::NotRepresentable(format!(
                    "missing AST coverage on the historical path: the historical lowering does not project into the canonical AST: {}",
                    error,
                ));
            }
        };
        let status = require_matching_body_hashes(&historical_body, &canonical);
        // Both readers share the name resolver. Independently check the
        // resulting exact pins against the stored caller obligations.
        if !matches!(status, RowStatus::Equivalent(_)) {
            return status;
        }
        if let Some((calls, caller)) = calls {
            let mut pins = BTreeSet::new();
            collect_float_pins(&historical_ir, &mut pins);
            if pins.iter().any(|pin| !calls.edges.get(caller).is_some_and(|edges| edges.contains(pin))) {
                return RowStatus::NotRepresentable(
                    "missing exact caller, implementation and required contract obligation".into(),
                );
            }
        }
        status
    }

    /// Parse a flat signature `(name: Type, ...) -> Type`; the explicit
    /// `safe` and `unsafe` callable-safety spellings are stripped first.
    fn parse_signature(signature: &str) -> Option<(Vec<(String, BodyType)>, BodyType)> {
        let (parameters_text, result_text) = signature.split_once("->")?;
        let mut parameters_text = parameters_text.trim();
        if let Some(rest) = parameters_text.strip_prefix("safe ") {
            parameters_text = rest.trim_start();
        }
        if let Some(rest) = parameters_text.strip_prefix("unsafe ") {
            parameters_text = rest.trim_start();
        }
        let inner = parameters_text.strip_prefix('(')?.strip_suffix(')')?;
        let mut parameters = Vec::new();
        if !inner.trim().is_empty() {
            for part in inner.split(',') {
                let (name, ty) = part.trim().split_once(':')?;
                parameters.push((name.trim().to_owned(), parse_body_type(ty.trim())?));
            }
        }
        Some((parameters, parse_body_type(result_text.trim())?))
    }

    fn parse_body_type(text: &str) -> Option<BodyType> {
        if let Some(float) = llmlang_spg::canonical_ast::FloatType::parse(text) {
            return Some(BodyType::Float(float));
        }
        if text == "Unit" {
            return Some(BodyType::Unit);
        }
        if let Some(rest) = text.strip_prefix("Option<").and_then(|rest| rest.strip_suffix('>')) {
            return Some(BodyType::Option(Box::new(parse_body_type(rest)?)));
        }
        if let Some(rest) = text.strip_prefix("Result<").and_then(|rest| rest.strip_suffix('>')) {
            let (ok, err) = rest.split_once(", ")?;
            return Some(BodyType::Result(
                Box::new(parse_body_type(ok.trim())?),
                Box::new(parse_body_type(err.trim())?),
            ));
        }
        let scalar = match text {
            "Bool" => ScalarType::Bool,
            "I8" => ScalarType::I8,
            "I16" => ScalarType::I16,
            "I32" => ScalarType::I32,
            "I64" => ScalarType::I64,
            "U8" => ScalarType::U8,
            "U16" => ScalarType::U16,
            "U32" => ScalarType::U32,
            "U64" => ScalarType::U64,
            "Usize" => ScalarType::Usize,
            // The float proof mapping of the process exit surface.
            "ExitStatus" => ScalarType::I32,
            _ => return None,
        };
        Some(BodyType::Scalar(scalar))
    }

    // -------------------------------------------------------------------
    // The package-wide state machine (task 018, package-wide increment).
    // Every shipped function row of the published packages and the
    // examples carries an explicit equivalence classification; the
    // committed snapshot pins (implementation hash, status, reason) for
    // each row, so any drift forces an explicit reclassification.
    // -------------------------------------------------------------------

    /// The explicit equivalence status of one shipped row, package-wide.
    /// Only a declaration without a body can bypass the AST comparison.
    #[derive(Clone, Debug, PartialEq, Eq)]
    enum ShippedStatus {
        /// Both lowerings produce the same canonical BodyHash.
        Equivalent(String),
        /// At least one projection cannot produce a validated hash.
        NotRepresentable(String),
        /// The old frontend has no form for the stored body.
        UnsupportedByOldFrontend(String),
        /// A bodyless foreign declaration has a separate ABI check.
        Declaration(String),
    }

    impl From<RowStatus> for ShippedStatus {
        fn from(status: RowStatus) -> Self {
            match status {
                RowStatus::Equivalent(hash) => Self::Equivalent(hash),
                RowStatus::NotRepresentable(reason) => Self::NotRepresentable(reason),
                RowStatus::UnsupportedByOldFrontend(reason) => Self::UnsupportedByOldFrontend(reason),
            }
        }
    }

    impl ShippedStatus {
        fn code(&self) -> &'static str {
            match self {
                Self::Equivalent(_) => "EQUIVALENT",
                Self::NotRepresentable(_) => "NOT_REPRESENTABLE",
                Self::UnsupportedByOldFrontend(_) => "UNSUPPORTED_BY_OLD_FRONTEND",
                Self::Declaration(_) => "DECLARATION",
            }
        }

        fn reason(&self) -> &str {
            match self {
                Self::Equivalent(_) => "",
                Self::NotRepresentable(reason)
                | Self::UnsupportedByOldFrontend(reason)
                | Self::Declaration(reason) => reason,
            }
        }
    }

    /// The shipped packages of the package-wide classification, in their
    /// published order.
    const SHIPPED_PACKAGES: &[&str] = &[
        "builtin", "syscalls", "darwin_io", "stdlib", "libc", "linux_net", "libm",
        "bootstrap_rust_compiller", "bootstrap_scalar_stdio", "bootstrap_spg_framing",
    ];

    /// The committed snapshot of the package-wide classification.
    const SNAPSHOT_PATH: &str = "tests/fixtures/package_equivalence_snapshot.json";

    /// Reconstruct the historical wrapper from its declared signature and
    /// resolved operation, independently of the source projection under test.
    fn wrapper_status(package: &llmlang_spg::Package, row: &Json, source: &str) -> Result<RowStatus, String> {
        use llmlang_spg::semantic_identity::body_hash;
        const AST_ENCODING_VERSION: u32 = 1;
        let signature = package.function_signature(row).map_err(|e| e.to_string())?;
        let contract = row["provided_contract_hash"].as_str().ok_or("missing primitive contract")?;
        let name = crate::builtin::referenced_builtin(source).map_err(|e| e.to_string())?
            .ok_or("missing builtin operation")?;
        let mut typed = signature.typed.clone();
        if name == crate::builtin::SYSCALL && typed["result"] == "AbiResult" {
            typed["result"] = serde_json::json!("I64");
            for parameter in typed["parameters"].as_array_mut().ok_or("missing syscall parameters")? {
                if parameter["type"] != "Usize" {
                    return Err("wrong historical syscall operand type".into());
                }
                parameter["type"] = serde_json::json!("USize");
            }
        }
        let projected = crate::unified_source::project_primitive(source, &typed, contract)
            .map_err(|e| e.to_string())?.ok_or("unsupported builtin wrapper")?;
        let reference = llmlang_spg::primitive::reference(&name, contract).map_err(|e| e.to_string())?;
        let result = match typed["result"].as_str().ok_or("missing primitive result")? {
            "I64" => "i64",
            result => result,
        };
        let params = signature.typed["parameters"].as_array().ok_or("missing primitive parameters")?;
        let mut call = serde_json::json!({"kind":"primitive_call", "reference":reference,
            "result":if result == "Never" { "Unit" } else { result }});
        let mut parameters = Vec::new();
        let mut arguments = Vec::new();
        for (index, parameter) in params.iter().enumerate() {
            if parameter["type"] != "Usize" {
                return Err("unsupported primitive operand type".into());
            }
            parameters.push("usize");
            arguments.push(serde_json::json!({"kind":"binding", "id":index}));
        }
        if !arguments.is_empty() {
            call["arguments"] = Json::Array(arguments);
        }
        let historical = serde_json::json!({"encoding_version": AST_ENCODING_VERSION,
            "body":{"parameters":parameters,"result":result,"statements":[{
                "kind":if result == "Never" { "discard" } else { "return" }, "value":call
            }]}});
        Ok(classify_hashes(body_hash(&historical), body_hash(&projected)))
    }

    /// Classify one shipped row through the package-wide state machine.
    /// The decision order follows the admission mechanisms: the float
    /// proof mechanism, the checked scalar mechanism, the native families,
    /// then the recorded AG-3 debts for the surfaces outside both
    /// fragments.
    fn classify_shipped_row(
        owner: &str,
        package: &llmlang_spg::Package,
        package_calls: &PackageFloatCalls,
        impl_hash: &str,
        row: &Json,
        signature_text: &str,
    ) -> ShippedStatus {
        if row["c_import"].is_object() {
            return ShippedStatus::Declaration(
                "C import declaration without an executable body"
                    .to_owned(),
            );
        }
        let Some(source) = row["canonical_body"].as_str() else {
            if row["canonical_body"].get("foreign").is_some() {
                return ShippedStatus::Declaration(
                    "foreign declaration without an executable body"
                        .to_owned(),
                );
            }
            panic!("row {impl_hash} carries neither stored source, a foreign declaration nor a C import");
        };
        if owner == "packages/builtin" {
            return wrapper_status(package, row, source)
                .unwrap_or_else(RowStatus::NotRepresentable).into();
        }
        let parses = syn::parse_str::<syn::Block>(source).is_ok();
        // The float family: the float proof mechanism selects the row, and
        // the increment-1 machinery derives the status exactly like the
        // published libm inventory, over the package's own named float call
        // resolution.
        if crate::float_verification::signature(package, row).is_some() {
            if !parses {
                return ShippedStatus::UnsupportedByOldFrontend(
                    "the stored body does not parse as a function block".to_owned(),
                );
            }
            return derive_status_with_calls(source, signature_text, Some((package_calls, impl_hash))).into();
        }
        // Source-bearing native operations still require a canonical projection.
        let version = package.manifest.language_version.as_str();
        if crate::native::uses_native_operation(source, version)
            || crate::builtin::uses_source_primitive(source)
        {
            return ShippedStatus::NotRepresentable(
                "missing canonical AST coverage for native operation"
                    .to_owned(),
            );
        }
        if crate::builtin::primitive_references(source).is_ok_and(|names| !names.is_empty()) {
            return ShippedStatus::NotRepresentable(
                "missing canonical AST coverage for builtin runtime primitive"
                    .to_owned(),
            );
        }
        let signature = package.function_signature(row).ok();
        if signature.as_ref().and_then(|typed| typed.typed.get("safety")).and_then(Json::as_str)
            == Some("unsafe")
        {
            return ShippedStatus::NotRepresentable(
                "missing canonical AST coverage for unsafe foreign boundary"
                    .to_owned(),
            );
        }
        // Every remaining family needs a parseable block: a stored body the
        // old frontend cannot even parse fails closed here.
        if !parses {
            return ShippedStatus::UnsupportedByOldFrontend(
                "the stored body does not parse as a function block".to_owned(),
            );
        }
        // The scalar family: the checked scalar mechanism selects the row.
        if crate::scalar_source::supported_signature(package, row) {
            return classify_scalar_row(package, row, source);
        }
        // Outside both fragments: the recorded AG-3 completeness debts.
        if signature.as_ref().is_some_and(|typed| typed.typed.get("type_parameters").is_some()) {
            return ShippedStatus::NotRepresentable(
                "generic bodies: the canonical AST admits the declared type variables and the callable-source fragment owns their projection; this float channel evaluates float-fragment bodies only (AG-3)"
                    .to_owned(),
            );
        }
        if source.contains("size_of") {
            return ShippedStatus::NotRepresentable(
                "exact layout queries project through the authorized record catalog, which this classifier does not supply (AG-3)"
                    .to_owned(),
            );
        }
        if signature
            .as_ref()
            .is_some_and(|typed| typed.typed["result"].is_object())
        {
            return ShippedStatus::NotRepresentable(
                "record surfaces project through the authorized record fragment, which this classifier does not supply (AG-3)"
                    .to_owned(),
            );
        }
        let body_sniff: String = source.chars().take(80).collect();
        ShippedStatus::NotRepresentable(format!(
            "no admission mechanism selects the row: the signature surface {signature_text} and the body {body_sniff:?} stay outside the scalar and float fragments (AG-3)"
        ))
    }

    /// The scalar channel uses the same canonical equality criterion.
    fn classify_scalar_row(
        package: &llmlang_spg::Package,
        row: &Json,
        source: &str,
    ) -> ShippedStatus {
        let Ok(signature) = package.function_signature(row) else {
            return ShippedStatus::UnsupportedByOldFrontend(
                "the stored signature does not resolve in the package tables".to_owned(),
            );
        };
        let body = match crate::scalar_source::project_canonical_source(
            signature.clone(),
            source,
            &package.manifest.language_version,
        ) {
            Ok(body) => body,
            Err(error) => {
                return ShippedStatus::NotRepresentable(format!(
                    "the canonical scalar projection does not admit the body: {error}"
                ));
            }
        };
        let historical_body = match crate::scalar_source::project_historical_scalar_source(
            signature,
            source,
            &package.manifest.language_version,
        ) {
            Ok(body) => body,
            Err(error) => {
                return ShippedStatus::NotRepresentable(format!(
                    "missing AST coverage on the historical path: the historical lowering does not project into the canonical AST: {error}"
                ));
            }
        };
        require_matching_body_hashes(&historical_body, &body).into()
    }

    // Keep the first observable callable-reader result separate from the
    // historical classification. A one-sided hash is useful for finding
    // the next comparison but cannot establish equality on its own.
    fn bootstrap_probe(
        package: &llmlang_spg::Package, row: &Json,
        imports: &BTreeMap<String, llmlang_spg::canonical_ast::PackageCall>,
    ) -> Json {
        let source = row["canonical_body"].as_str().expect("bootstrap source");
        let result = package.function_signature(row).map_err(crate::validation)
            .and_then(|signature| crate::callable_source::project_with_imports(package, signature, source, imports))
            .and_then(|body| body.body_hash().map_err(crate::validation));
        match result {
            Ok(hash) => serde_json::json!({"body_hash":hash}),
            Err(error) => serde_json::json!({"diagnostic":error.message}),
        }
    }

    /// Classify every shipped row and compare against the committed
    /// snapshot. The test does not require 100% EQUIVALENT (that is the
    /// AG-2/AG-3 program); it requires that no row is left without an
    /// explicit classification and that no classification drifts silently.
    #[test]
    fn every_shipped_row_has_an_explicit_equivalence_classification() {
        let repository = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut directories: Vec<(String, std::path::PathBuf)> = SHIPPED_PACKAGES
            .iter()
            .map(|name| (format!("packages/{name}"), crate::native_projection::archive_path(name)))
            .collect();
        let mut examples = std::fs::read_dir(repository.join("examples"))
            .expect("the example directories")
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.path())
            // The profiles directory contains alternate unified selections,
            // outside the historical ten-example equivalence snapshot.
            .filter(|path| path.is_dir() && !path.ends_with("profiles"))
            .collect::<Vec<_>>();
        examples.sort();
        for path in &examples {
            let name = path.file_name().and_then(|name| name.to_str()).expect("an example name");
            directories.push((format!("examples/{name}"), path.clone()));
        }
        let mut classified = BTreeMap::new();
        let mut named = BTreeMap::<&str, usize>::new();
        let mut counts: BTreeMap<&str, BTreeMap<&str, BTreeMap<String, usize>>> = BTreeMap::new();
        let mut libm_signature_texts: BTreeMap<String, String> = BTreeMap::new();
        let mut probes = BTreeMap::new();
        for (label, path) in &directories {
            let package = llmlang_spg::load(
                path,
                llmlang_spg::SUPPORTED_LANGUAGE_VERSIONS,
                llmlang_spg::LoadOptions::default(),
            )
            .expect("the shipped package loads");
            let mut package_calls = PackageFloatCalls::build(&package);
            if label == "packages/libm" {
                assert!(package_calls.admit_abs_edge(&package));
            }
            let imports = if label.starts_with("packages/bootstrap_") {
                crate::bootstrap_calls::byte_vectors(&package).expect("exact bootstrap stdlib bindings")
            } else {
                BTreeMap::new()
            };
            // Compare selected native families before the generic fallback.
            // Missing evidence aborts even during snapshot regeneration.
            let compare_native = || match label.as_str() {
                "packages/syscalls" => crate::syscall_projection::evaluate(&package)
                    .expect("typed comparison against the trusted syscall catalog").hashes,
                "packages/libm" => {
                    let mut comparisons = crate::simd_projection::compare(&package)
                        .expect("published SIMD additions and splats");
                    for (id, comparison) in crate::f80_sqrt_archive_comparison::compare(&package)
                        .expect("archived F80 square-root comparisons")
                    {
                        assert!(comparisons.insert(id, comparison).is_none(), "duplicate libm comparison");
                    }
                    for (id, comparison) in crate::libm_crc32c_archive::compare(&package)
                        .expect("archived CRC-32C source and native projections")
                    {
                        assert!(comparisons.insert(id, comparison).is_none(), "duplicate libm comparison");
                    }
                    for (id, comparison) in crate::libm_extrq_archive::compare(&package)
                        .expect("archived EXTRQ source and native projections")
                    {
                        assert!(comparisons.insert(id, comparison).is_none(), "duplicate libm comparison");
                    }
                    comparisons
                }
                "packages/stdlib" => crate::stdlib_projection::compare(&package)
                    .expect("published stdlib sequence operations"),
                "packages/libc" => {
                    let mut comparisons = crate::errno_framing_comparison::compare(&package)
                        .expect("published signed decimal diagnostic");
                    for (id, comparison) in crate::errno_access_archive_comparison::compare(&package)
                        .expect("archived errno access comparison")
                    {
                        assert!(comparisons.insert(id, comparison).is_none(), "duplicate libc comparison");
                    }
                    for (id, comparison) in crate::libc_archive_comparison::compare(&package)
                        .expect("archived libc C veneer comparisons")
                    {
                        assert!(comparisons.insert(id, comparison).is_none(), "duplicate libc comparison");
                    }
                    for (id, comparison) in crate::libc_pthread_archive_comparison::compare(&package)
                        .expect("archived libc hosted pthread comparisons")
                    {
                        assert!(comparisons.insert(id, comparison).is_none(), "duplicate libc comparison");
                    }
                    comparisons
                }
                "packages/linux_net" => crate::layout_projection::compare(&package)
                    .expect("published exact layout query and record construction"),
                "packages/bootstrap_rust_compiller" => crate::bootstrap_direct::compiler(&package)
                    .expect("published bootstrap token consumers"),
                "packages/bootstrap_scalar_stdio" => crate::bootstrap_stdio_comparison::compare(&package)
                    .expect("published bootstrap stdio forwards"),
                "packages/bootstrap_spg_framing" => crate::framing_projection::compare(&package)
                    .expect("published bootstrap validators"),
                "examples/0001-hello-world" => crate::stdio_entry_projection::compare(&package)
                    .expect("published hosted stdout entry under its archived Linux pins"),
                "examples/0002-echo" => crate::argv_echo_archive_comparison::compare(&package)
                    .expect("archived raw argument echo through the owned stdout closure"),
                "examples/0003-calculator" => crate::calculator_archive_comparison::compare(&package)
                    .expect("archived calculator under the original Linux stream and arithmetic pins"),
                "examples/0004-syscall-echo" => crate::raw_echo_archive_comparison::compare(&package)
                    .expect("archived Linux raw echo and its exact read, write and diagnostic closure"),
                "examples/0005-syscall-copy" => crate::raw_copy_archive_comparison::compare(&package)
                    .expect("archived raw file copy under its original path, byte transfer, and cleanup pins"),
                "examples/0006-syscall-pipe-poll" => crate::pipe_poll_archive_comparison::compare(&package)
                    .expect("archived pipe readiness, byte transfer and ordered close under the original pins"),
                "examples/0007-syscall-child" => crate::child_process_archive_comparison::compare(&package)
                    .expect("archived child process and wait status under the original pins"),
                "examples/0008-syscall-tcp-echo" => crate::tcp_echo_archive_comparison::compare(&package)
                    .expect("archived TCP loopback transfer and descriptor release under the original pins"),
                "examples/0009-syscall-hello-world" => crate::raw_hello_archive_comparison::compare(&package)
                    .expect("archived Linux raw hello entry and write closure"),
                "examples/0010-balance-transfer" => {
                    let mut comparisons = crate::balance_projection::compare(&package)
                        .expect("published scalar balance caller");
                    for (id, comparison) in crate::balance_entry_archive_comparison::compare(&package)
                        .expect("exact archived hosted balance entry and its selected dependencies")
                    {
                        assert!(comparisons.insert(id, comparison).is_none(), "duplicate balance comparison");
                    }
                    comparisons
                }
                _ => BTreeMap::new(),
            };
            let mut native_hashes = compare_native();
            let replayed = if native_hashes.is_empty() || label == "packages/syscalls" {
                BTreeSet::new()
            } else {
                let (pairs, lowered) = crate::named_catalog::replay_native(
                    &package, native_hashes.keys().cloned(), compare_native,
                );
                assert_eq!(pairs, native_hashes, "changed native comparison for {label}");
                println!("{label} named comparison replay {} of {}", lowered.len(), pairs.len());
                lowered
            };
            for (impl_hash, row) in package
                .tables
                .get("functions")
                .expect("a functions table")
                .iter()
            {
                let signature_text = package.tables["function_signatures"]
                    .get(row["function_signature_hash"].as_str().expect("a signature hash"))
                    .map(|signature| {
                        signature["function_signature_content"]
                            .as_str()
                            .unwrap_or_default()
                            .to_owned()
                    })
                    .unwrap_or_default();
                let native_pair = native_hashes.remove(impl_hash);
                let separate_projection = native_pair.is_some();
                let status = if let Some((old, candidate)) = native_pair {
                    ShippedStatus::from(classify_hashes(Ok(old), Ok(candidate)))
                } else {
                    assert_ne!(label, "packages/syscalls", "missing syscall comparison");
                    classify_shipped_row(label, &package, &package_calls, impl_hash, row, &signature_text)
                };
                // Keep named syntax coverage separate from historical equality.
                // Native comparisons authenticate original source bytes. Never
                // substitute rendered text under those implementation hashes.
                let outcome = if matches!(status, ShippedStatus::Declaration(_)) {
                    "declaration"
                } else if label == "packages/syscalls" {
                    // evaluate() checks the dedicated SyscallTail parser and
                    // both adapter hashes, including LLMLang keyword operands.
                    "syscall_replay"
                } else {
                    let source = row["canonical_body"].as_str().unwrap();
                    let rendered = crate::named_catalog::round_trip(impl_hash, source);
                    if !separate_projection {
                        let mut restored = row.clone();
                        restored["canonical_body"] = Json::String(rendered);
                        let replay = classify_shipped_row(
                            label, &package, &package_calls, impl_hash, &restored, &signature_text,
                        );
                        assert_eq!(status, replay, "changed named projection for {impl_hash}");
                        match status {
                            ShippedStatus::Equivalent(_) => "classifier_hash_replay",
                            ShippedStatus::UnsupportedByOldFrontend(_) => "historical_refusal",
                            _ => "missing_projection",
                        }
                    } else {
                        let project = |text| crate::callable_source::project_with_imports(
                            &package, package.function_signature(row).unwrap(), text, &imports,
                        );
                        match (project(source), project(&rendered)) {
                            (Ok(before), Ok(after)) => {
                                assert_eq!(before, after, "changed typed body for {impl_hash}");
                                let digest = before.body_hash().unwrap();
                                assert_eq!(digest, after.body_hash().unwrap(), "{impl_hash}");
                                if status == ShippedStatus::Equivalent(digest) {
                                    "callable_pair_replay"
                                } else {
                                    "callable_replay_other_projection"
                                }
                            }
                            (Err(_), Err(_)) if replayed.contains(impl_hash) => "native_comparison_replay",
                            (Err(_), Err(_)) => panic!("missing named comparison for {label} {impl_hash}"),
                            _ => panic!("changed callable acceptance for {impl_hash}"),
                        }
                    }
                };
                *named.entry(outcome).or_default() += 1;
                if label.starts_with("packages/bootstrap_")
                    && matches!(status, ShippedStatus::NotRepresentable(_) | ShippedStatus::UnsupportedByOldFrontend(_))
                {
                    probes.insert(impl_hash.clone(), bootstrap_probe(&package, row, &imports));
                }
                *counts
                    .entry(label)
                    .or_default()
                    .entry(status.code())
                    .or_default()
                    .entry(status.reason().to_owned())
                    .or_insert(0) += 1;
                let previous = classified.insert(
                    impl_hash.clone(),
                    (label.clone(), status),
                );
                assert!(
                    previous.is_none(),
                    "implementation hash {impl_hash} labels two shipped rows"
                );
                if label == "packages/libm" {
                    libm_signature_texts.insert(impl_hash.clone(), signature_text);
                }
            }
            assert!(native_hashes.is_empty(), "comparison for a missing implementation");
        }
        eprintln!("named catalog replay: {named:?}");
        for (impl_hash, (_, status)) in &classified {
            if !matches!(status, ShippedStatus::Equivalent(_)) {
                assert!(!status.reason().is_empty(), "row {impl_hash} carries no reason");
            }
        }
        // The increment-1 cross-check: every libm float row keeps its
        // inventory status under the package-wide classifier.
        let markers = ["F16", "F32", "F64", "F80", "E4M3FN", "E5M2"];
        let mut float_rows = 0;
        for (impl_hash, signature_text) in &libm_signature_texts {
            if !markers.iter().any(|marker| signature_text.contains(marker)) {
                continue;
            }
            float_rows += 1;
            let (label, status) = classified
                .get(impl_hash)
                .expect("the libm float row is classified");
            assert_eq!(label, "packages/libm");
            let inventory = INVENTORY
                .iter()
                .copied()
                .find(|(hash, _, _)| *hash == impl_hash.as_str())
                .unwrap_or_else(|| panic!("libm float row {impl_hash} left the pinned inventory"));
            assert_eq!(
                status.code(), inventory.1,
                "libm float row {impl_hash} changed status under the package-wide classifier"
            );
            assert_eq!(
                status.reason(), inventory.2,
                "libm float row {impl_hash} changed reason under the package-wide classifier"
            );
        }
        assert_eq!(
            float_rows,
            INVENTORY.len(),
            "the libm float-row set matches the pinned inventory size"
        );
        // The committed snapshot pins the whole classification.
        let snapshot_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(SNAPSHOT_PATH);
        let snapshot_rows: Vec<Json> = classified
            .iter()
            .map(|(impl_hash, (label, status))| {
                let mut row = serde_json::json!({
                    "package": label,
                    "impl_hash": impl_hash,
                    "status": status.code(),
                    "reason": status.reason(),
                });
                if let ShippedStatus::Equivalent(hash) = status {
                    row["body_hash"] = serde_json::json!(hash);
                }
                if let Some(probe) = probes.get(impl_hash) {
                    row["callable_probe"] = probe.clone();
                }
                row
            })
            .collect();
        if std::env::var_os("LLMLANG_EQUIVALENCE_SNAPSHOT_REGENERATE").is_some() {
            let snapshot = serde_json::json!({
                "generator": "every_shipped_row_has_an_explicit_equivalence_classification",
                "state_machine": "draft/adr/implementation-073-075-float-equivalence-oracle.md, the package-wide state machine section",
                "rows": snapshot_rows,
            });
            std::fs::write(
                &snapshot_path,
                format!("{}\n", serde_json::to_string_pretty(&snapshot).expect("the snapshot serializes")),
            )
            .expect("the snapshot writes");
            println!(
                "regenerated {} with {} rows",
                snapshot_path.display(),
                classified.len()
            );
            return;
        }
        let snapshot: Json = serde_json::from_str(
            &std::fs::read_to_string(&snapshot_path).expect("the committed snapshot"),
        )
        .expect("a JSON snapshot");
        let pinned = snapshot["rows"].as_array().expect("snapshot rows");
        assert_eq!(snapshot_rows.len(), pinned.len(), "the snapshot covers every row exactly once");
        for (actual, expected) in snapshot_rows.iter().zip(pinned) {
            assert_eq!(
                actual, expected,
                "row {}/{} changed its equivalence evidence; review the drift before regenerating",
                actual["package"], actual["impl_hash"],
            );
        }
        for (label, statuses) in &counts {
            let summary: Vec<String> = statuses
                .iter()
                .map(|(code, reasons)| {
                    let total: usize = reasons.values().sum();
                    format!("{code}={total}")
                })
                .collect();
            println!("{label}: {} rows ({})", {
                let total: usize = statuses.values().map(|reasons| reasons.values().sum::<usize>()).sum();
                total
            }, summary.join(", "));
        }
    }
}

#[cfg(test)]
mod primitive_call_tests {
    use super::*;
    use llmlang_spg::canonical_ast::{
        project_float_ir, AuthoredExpression as Ax, AuthoredStatement as Ast, ScalarBody,
    };
    use serde_json::{json, Value as Json};

    /// The square-root provider model of one exact reference over one
    /// parameter, shaped exactly like the verification context rows.
    fn sqrt_model(reference: &str, parameter: &str) -> Json {
        json!({
            "outcome": {"kind": "floating_square_root", "parameter": parameter},
            "primitive_reference": reference,
        })
    }

    /// The source-operation model of one exact reference (abs, the NaN and
    /// the finite predicates), shaped exactly like the registry outcomes.
    fn source_operation_model(reference: &str, operation: &str) -> Json {
        json!({
            "outcome": {"kind": "source_operation", "operation": operation},
            "primitive_reference": reference,
        })
    }

    /// The projected square-root body over one float parameter.
    fn sqrt_body(ty: FloatType, parameter: &str, reference: &str) -> ScalarBody {
        let ir = json!([
            [],
            ["primitive", sqrt_model(reference, parameter), {"line": 1, "column": 1}],
        ]);
        project_float_ir(&[(parameter.to_owned(), BodyType::Float(ty))], BodyType::Float(ty), &ir)
            .expect("the square-root body projects")
    }

    /// A directly authored primitive body over one float parameter: the
    /// shape the source-operation primitives take, whose models name no
    /// parameter and whose operand comes from the authored source.
    fn authored_primitive_body(
        ty: FloatType, reference: &str, result: BodyType,
    ) -> ScalarBody {
        ScalarBody::normalize(
            &[("x".to_owned(), BodyType::Float(ty))], result.clone(),
            &[Ast::Return(Ax::PrimitiveCall {
                reference: reference.to_owned(),
                operand: Some(Box::new(Ax::Name("x".to_owned()))),
                result: result.clone(),
            })],
        ).expect("the authored primitive body normalizes")
    }

    fn returned_value(outcome: Outcome) -> Value {
        match outcome {
            Outcome::Returned(value) => value,
            other => panic!("the primitive body returns a value: {other:?}"),
        }
    }

    fn returned_float(outcome: Outcome) -> FloatVal {
        match returned_value(outcome) {
            Value::Float(value) => value,
            other => panic!("the primitive body returns a float: {other:?}"),
        }
    }

    /// The host result's observation: the exact bits when defined, the
    /// quiet-NaN class on a NaN result (a computed NaN payload stays
    /// implementation-defined in F32/F64, matching the oracle criterion).
    fn host_f64_sqrt_observation(host: f64) -> FloatObservation {
        if host.is_nan() {
            FloatObservation::QuietNan
        } else {
            FloatObservation::Exact(FloatType::F64, Bits::Word(host.to_bits()))
        }
    }

    fn host_f32_sqrt_observation(host: f32) -> FloatObservation {
        if host.is_nan() {
            FloatObservation::QuietNan
        } else {
            FloatObservation::Exact(FloatType::F32, Bits::Word(u64::from(host.to_bits())))
        }
    }

    /// The F64 square root agrees with the host `f64::sqrt` bit for bit on
    /// every defined input, and both classify the invalid inputs as NaN.
    #[test]
    fn oracle_sqrt_agrees_with_the_host_f64_sqrt() {
        let reference = format!("sha256:{}", "11".repeat(32));
        let body = sqrt_body(FloatType::F64, "x", &reference);
        let models = primitive_models(&[sqrt_model(&reference, "x")]);
        let cases = [
            0.0_f64, -0.0, 1.0, 0.25, 0.5, 2.0, 4.0, 1e300, 1e-300, 5e-324,
            f64::MIN_POSITIVE, f64::INFINITY, f64::MAX, -1.0, -4.0, f64::NEG_INFINITY, f64::NAN,
        ];
        for value in cases {
            let outcome = run(
                &body,
                &[Value::Float(FloatVal::exact(FloatType::F64, Bits::Word(u64::from(value.to_bits()))))],
                &models,
            ).unwrap_or_else(|error| panic!("f64 sqrt({value}) evaluates: {error:?}"));
            let observed = returned_float(outcome);
            let expected = f64::sqrt(value);
            assert_eq!(
                observed.observation(),
                host_f64_sqrt_observation(expected),
                "f64 sqrt({value})",
            );
        }
    }

    /// The F32 square root agrees with the host `f32::sqrt` bit for bit.
    #[test]
    fn oracle_sqrt_agrees_with_the_host_f32_sqrt() {
        let reference = format!("sha256:{}", "22".repeat(32));
        let body = sqrt_body(FloatType::F32, "x", &reference);
        let models = primitive_models(&[sqrt_model(&reference, "x")]);
        let cases = [
            0.0_f32, -0.0, 1.0, 0.5, 2.0, 4.0, 1e30, 1e-30, f32::MIN_POSITIVE,
            f32::INFINITY, f32::MAX, -1.0, f32::NEG_INFINITY, f32::NAN,
        ];
        for value in cases {
            let outcome = run(
                &body,
                &[Value::Float(FloatVal::exact(FloatType::F32, Bits::Word(u64::from(value.to_bits()))))],
                &models,
            ).unwrap_or_else(|error| panic!("f32 sqrt({value}) evaluates: {error:?}"));
            let observed = returned_float(outcome);
            let expected = f32::sqrt(value);
            assert_eq!(
                observed.observation(),
                host_f32_sqrt_observation(expected),
                "f32 sqrt({value})",
            );
        }
    }

    /// The small formats pin their canonical NaN and keep the exact grid
    /// values: every case below is exact in its format, so the expected
    /// bits follow from the definition of the square root.
    #[test]
    fn oracle_sqrt_keeps_the_small_formats_exact() {
        let reference = format!("sha256:{}", "33".repeat(32));
        let cases: [(FloatType, u64, u64); 8] = [
            // F16: sqrt(4)=2, sqrt(0.25)=0.5, sqrt(2.25)=1.5, sqrt(1)=1.
            (FloatType::F16, 0x4400, 0x4000),
            (FloatType::F16, 0x3400, 0x3800),
            (FloatType::F16, 0x4080, 0x3e00),
            (FloatType::F16, 0x3c00, 0x3c00),
            // F8E5M2: sqrt(4)=2, sqrt(1)=1.
            (FloatType::F8E5M2, 0x44, 0x40),
            (FloatType::F8E5M2, 0x3c, 0x3c),
            // F8E4M3FN: sqrt(4)=2, sqrt(1)=1.
            (FloatType::F8E4M3FN, 0x48, 0x40),
            (FloatType::F8E4M3FN, 0x38, 0x38),
        ];
        for (ty, input_bits, expected_bits) in cases {
            let body = sqrt_body(ty, "x", &reference);
            let models = primitive_models(&[sqrt_model(&reference, "x")]);
            let input = match ty {
                FloatType::F80 => Bits::Wide((input_bits >> 48) as u16, input_bits & !(u64::from(u16::MAX) << 48)),
                _ => Bits::Word(input_bits),
            };
            let outcome = run(
                &body, &[Value::Float(FloatVal::exact(ty, input))], &models,
            ).unwrap_or_else(|error| panic!("{ty:?} sqrt({input_bits:#x}) evaluates: {error:?}"));
            let observed = returned_float(outcome);
            let expected = match ty {
                FloatType::F80 => Bits::Wide((expected_bits >> 48) as u16, expected_bits & !(u64::from(u16::MAX) << 48)),
                _ => Bits::Word(expected_bits),
            };
            assert_eq!(observed.bits, expected, "{ty:?} sqrt({input_bits:#x})");
            assert!(!observed.nan_payload_unobserved);
        }
        // F80: sqrt(4)=2, sqrt(1)=1; the canonical word pair stays exact.
        let body = sqrt_body(FloatType::F80, "x", &reference);
        let models = primitive_models(&[sqrt_model(&reference, "x")]);
        for (input, expected) in [
            (Bits::Wide(0x4001, 1 << 63), Bits::Wide(0x4000, 1 << 63)),
            (Bits::Wide(0x3fff, 1 << 63), Bits::Wide(0x3fff, 1 << 63)),
        ] {
            let outcome = run(
                &body, &[Value::Float(FloatVal::exact(FloatType::F80, input.clone()))], &models,
            ).unwrap_or_else(|error| panic!("F80 sqrt evaluates: {error:?}"));
            let observed = returned_float(outcome);
            assert_eq!(observed.bits, expected, "F80 sqrt({input:?})");
            assert!(!observed.nan_payload_unobserved);
        }
    }

    /// The special-value rules: signed zeros keep the sign, negative
    /// operands yield the format's computed NaN, an infinite root follows
    /// the format's overflow rule, and a NaN propagates.
    #[test]
    fn oracle_sqrt_keeps_the_special_value_rules() {
        let reference = format!("sha256:{}", "44".repeat(32));
        let models = primitive_models(&[sqrt_model(&reference, "x")]);
        let run_sqrt = |ty: FloatType, bits: Bits| {
            let body = sqrt_body(ty, "x", &reference);
            let outcome = run(&body, &[Value::Float(FloatVal::exact(ty, bits))], &models)
                .unwrap_or_else(|error| panic!("{ty:?} sqrt evaluates: {error:?}"));
            returned_float(outcome)
        };
        // Signed zeros: sqrt(+0) = +0, sqrt(-0) = -0.
        assert_eq!(run_sqrt(FloatType::F64, Bits::Word(0)).bits, Bits::Word(0));
        assert_eq!(
            run_sqrt(FloatType::F64, Bits::Word(1 << 63)).bits,
            Bits::Word(1 << 63),
        );
        assert_eq!(run_sqrt(FloatType::F80, Bits::Wide(0, 0)).bits, Bits::Wide(0, 0));
        assert_eq!(
            run_sqrt(FloatType::F80, Bits::Wide(0x8000, 0)).bits,
            Bits::Wide(0x8000, 0),
        );
        // Negative operands: the computed NaN of the format. F32/F64 carry
        // only the class; the pinned formats commit the canonical NaN.
        assert_eq!(
            run_sqrt(FloatType::F64, Bits::Word(0xc000_0000_0000_0000)).observation(),
            FloatObservation::QuietNan,
        );
        assert_eq!(
            run_sqrt(FloatType::F16, Bits::Word(0xc400)).bits,
            canonical_nan(FloatType::F16),
        );
        assert_eq!(
            run_sqrt(FloatType::F8E4M3FN, Bits::Word(0xc4)).bits,
            canonical_nan(FloatType::F8E4M3FN),
        );
        assert_eq!(
            run_sqrt(FloatType::F80, Bits::Wide(0xc000, 1 << 63)).bits,
            canonical_nan(FloatType::F80),
        );
        // Infinite roots: the signed infinity where the format has one, the
        // reserved canonical NaN where it has none.
        assert_eq!(
            run_sqrt(FloatType::F64, Bits::Word(0x7ff0_0000_0000_0000)).bits,
            positive_infinity(FloatType::F64),
        );
        assert_eq!(
            run_sqrt(FloatType::F80, Bits::Wide(0x7fff, 1 << 63)).bits,
            positive_infinity(FloatType::F80),
        );
        assert_eq!(
            run_sqrt(FloatType::F8E5M2, Bits::Word(0x7c)).bits,
            positive_infinity(FloatType::F8E5M2),
            "the infinite root keeps the signed infinity where the format has one",
        );
        // A NaN operand propagates through the pinned formats' canonical NaN.
        assert_eq!(
            run_sqrt(FloatType::F16, Bits::Word(0x7e00)).bits,
            canonical_nan(FloatType::F16),
        );
    }

    /// The floating source operations: the absolute value clears the sign
    /// bit and keeps every other bit (the payload of a NaN survives), the
    /// predicates agree with the host, and a computed F32/F64 NaN keeps its
    /// unobserved payload through the absolute value.
    #[test]
    fn oracle_source_operations_agree_with_the_host() {
        let abs_reference = format!("sha256:{}", "55".repeat(32));
        let nan_reference = format!("sha256:{}", "66".repeat(32));
        let finite_reference = format!("sha256:{}", "77".repeat(32));
        let models = primitive_models(&[
            source_operation_model(&abs_reference, "abs_f32"),
            source_operation_model(&nan_reference, "is_nan_f32"),
            source_operation_model(&finite_reference, "is_finite_f32"),
        ]);
        let abs_body = authored_primitive_body(
            FloatType::F32, &abs_reference, BodyType::Float(FloatType::F32),
        );
        let nan_body = authored_primitive_body(
            FloatType::F32, &nan_reference, BodyType::Scalar(ScalarType::Bool),
        );
        let finite_body = authored_primitive_body(
            FloatType::F32, &finite_reference, BodyType::Scalar(ScalarType::Bool),
        );
        let cases = [1.5_f32, -1.5, 0.0, -0.0, f32::INFINITY, f32::NEG_INFINITY];
        for value in cases {
            let input = Value::Float(FloatVal::exact(FloatType::F32, Bits::Word(u64::from(value.to_bits()))));
            let abs = returned_float(run(&abs_body, &[input.clone()], &models).unwrap());
            let expected_abs = value.abs();
            assert_eq!(abs.bits, Bits::Word(u64::from(expected_abs.to_bits())), "f32 abs({value})");
            assert_eq!(
                returned_value(run(&nan_body, &[input.clone()], &models).unwrap()),
                Value::Bool(value.is_nan()),
                "f32 is_nan({value})",
            );
            assert_eq!(
                returned_value(run(&finite_body, &[input], &models).unwrap()),
                Value::Bool(value.is_finite()),
                "f32 is_finite({value})",
            );
        }
        // A NaN payload survives the absolute value exactly.
        let payload_nan = 0x7fc0_0001_u32;
        let input = Value::Float(FloatVal::exact(FloatType::F32, Bits::Word(u64::from(payload_nan))));
        let abs = returned_float(run(&abs_body, &[input.clone()], &models).unwrap());
        assert_eq!(abs.bits, Bits::Word(u64::from(payload_nan)));
        assert_eq!(
            returned_value(run(&nan_body, &[input], &models).unwrap()),
            Value::Bool(true),
        );
        // A computed NaN stays payload-unobserved through the absolute value.
        let computed_nan = returned_float(run(
            &sqrt_body(FloatType::F32, "x", &abs_reference), // reuse any modeled body shape below
            &[Value::Float(FloatVal::exact(FloatType::F32, Bits::Word(u64::from((-1.0_f32).to_bits()))))],
            &primitive_models(&[sqrt_model(&abs_reference, "x")]),
        ).unwrap());
        assert!(computed_nan.nan_payload_unobserved);
        let abs = returned_float(run(
            &abs_body,
            &[Value::Float(computed_nan.clone())],
            &models,
        ).unwrap());
        assert!(abs.nan_payload_unobserved, "the unobserved payload survives the absolute value");
        assert_eq!(abs.observation(), FloatObservation::QuietNan);
    }

    /// The fail-closed paths: an unmodeled reference keeps the primitive
    /// refusal, a modeled reference without an operand fails closed, and a
    /// result surface that disagrees with the outcome fails closed.
    #[test]
    fn oracle_primitive_calls_fail_closed_outside_the_models() {
        let reference = format!("sha256:{}", "88".repeat(32));
        let sqrt_body = sqrt_body(FloatType::F64, "x", &reference);
        // An unmodeled reference (the empty table) keeps the refusal.
        let error = run(
            &sqrt_body,
            &[Value::Float(FloatVal::exact(FloatType::F64, Bits::Word(4.0_f64.to_bits())))],
            &PrimitiveModels::new(),
        ).expect_err("the unmodeled reference refuses");
        assert_eq!(
            error,
            OracleError::PrimitiveCall { node: "primitive_call", reference: reference.clone() },
        );
        // The trap boundary outcome parses into no model and stays refused.
        let trap_models = primitive_models(&[json!({
            "outcome": {"kind": "aborts_process"},
            "primitive_reference": reference,
        })]);
        assert!(trap_models.is_empty(), "the trap boundary models nothing");
        // A modeled reference without an operand fails closed.
        let operandless = ScalarBody::normalize(
            &[], BodyType::Float(FloatType::F64),
            &[Ast::Return(Ax::PrimitiveCall {
                reference: reference.clone(), operand: None,
                result: BodyType::Float(FloatType::F64),
            })],
        ).unwrap();
        let error = run(
            &operandless,
            &[],
            &primitive_models(&[sqrt_model(&reference, "x")]),
        ).expect_err("the operandless modeled call fails closed");
        assert!(matches!(error, OracleError::Invalid(_)), "{error:?}");
        // A Boolean result over the square-root model disagrees with the
        // outcome and fails closed.
        let boolean_sqrt = ScalarBody::normalize(
            &[("x".to_owned(), BodyType::Float(FloatType::F64))],
            BodyType::Scalar(ScalarType::Bool),
            &[Ast::Return(Ax::PrimitiveCall {
                reference: reference.clone(),
                operand: Some(Box::new(Ax::Name("x".to_owned()))),
                result: BodyType::Scalar(ScalarType::Bool),
            })],
        ).unwrap();
        let error = run(
            &boolean_sqrt,
            &[Value::Float(FloatVal::exact(FloatType::F64, Bits::Word(4.0_f64.to_bits())))],
            &primitive_models(&[sqrt_model(&reference, "x")]),
        ).expect_err("the disagreeing result fails closed");
        assert!(matches!(error, OracleError::Invalid(_)), "{error:?}");
        // The parser keeps exactly the modeled floating outcomes.
        let models = primitive_models(&[
            sqrt_model(&reference, "x"),
            source_operation_model(&format!("sha256:{}", "99".repeat(32)), "abs_f16"),
            source_operation_model(&format!("sha256:{}", "aa".repeat(32)), "is_nan_f64"),
            source_operation_model(&format!("sha256:{}", "bb".repeat(32)), "is_finite_f64"),
            source_operation_model(&format!("sha256:{}", "cc".repeat(32)), "is_empty"),
            json!({"outcome": {"kind": "raw_linux_syscall_result", "continuation_calls": [],
                "continuation_result": 0}, "primitive_reference": format!("sha256:{}", "dd".repeat(32))}),
        ]);
        assert_eq!(models.len(), 4, "only the floating outcomes model");
        assert_eq!(models[&reference], PrimitiveOutcome::SquareRoot);
    }
}

#[cfg(test)]
mod simd_node_tests {
    use super::*;
    use llmlang_spg::canonical_ast::{
        BodyType, Expression, ScalarBody, ScalarCallableForm, ScalarCallableKind, ScalarType,
        Statement,
    };

    /// The SIMD family has no oracle models in this increment: every node
    /// fails closed under its own wire spelling, with the node name the
    /// verification report shows.
    #[test]
    fn simd_nodes_fail_closed_with_their_node_names() {
        let word = || BodyType::Scalar(ScalarType::U64);
        let body = |statements| ScalarBody {
            callable_form: ScalarCallableForm::Ordinary,
            callable_kind: ScalarCallableKind::Synchronous,
            parameters: vec![word(), word()],
            result: word(),
            statements,
        };
        let binds = || (Box::new(Expression::Binding { id: 0 }), Box::new(Expression::Binding { id: 1 }));
        let (dst, src) = binds();
        let cases: [(Statement, &str); 3] = [
            (Statement::Return { value: Expression::CpuSupports { feature: "sse3".into() } }, "cpu_supports"),
            (Statement::Return { value: Expression::AsmXmmU64 {
                template: "pxor {dst}, {src}".into(), dst, src,
            } }, "asm_xmm_u64"),
            (Statement::Return { value: Expression::SimdLoad {
                ty: BodyType::Vector {
                    element: Box::new(BodyType::Scalar(ScalarType::U8)), length: 16,
                },
                operand: Box::new(Expression::Binding { id: 0 }),
            } }, "simd_load"),
        ];
        for (statement, node) in cases {
            let error = run(&body(vec![statement]), &[
                Value::Integer(ScalarType::U64, 0), Value::Integer(ScalarType::U64, 0),
            ], &PrimitiveModels::new()).unwrap_err();
            let OracleError::Unsupported { node: named } = error else {
                panic!("expected the unsupported node error for {node}");
            };
            assert_eq!(named, node);
        }
    }
}
