//! Test-only evaluation of the supported canonical float AST nodes.
//! The oracle derives its value domain and rational round-to-nearest-even
//! engine from lang.md, ADR-043 and ADR-047. It shares no arithmetic with
//! `float_literal` or `float_conversion`.
//!
//! Observations follow the lang.md criterion. F32/F64 NaN payloads are
//! implementation-defined, so a computed NaN in those formats carries only
//! its NaN class with computed-versus-through-bits provenance, while F16,
//! the FP8 formats and F80 pin the positive canonical quiet NaN and keep
//! exact bits. Signed zeros stay signed. The evaluator tracks a branch,
//! match-arm and temporary-join coverage trace so the control-flow fixtures
//! can check the paths exercised by their inputs.

use llmlang_spg::canonical_ast::{
    BodyType, CheckedArithmetic, Comparison, ConversionMode, Expression, FloatLiteralBits, FloatOperator,
    FloatType, MatchArm, Pattern, Place, ScalarError, ScalarType, Statement, WordType,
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
        // The resolved float direct call: the reference-pinned callee body
        // evaluates in its own scope over the projected arguments. The
        // classifier supplies the table over an acyclic resolved closure,
        // so the recursion terminates; an unresolved reference fails closed
        // under the node's own wire spelling.
        Expression::FloatDirectCall { reference, signature, arguments } => {
            let callee = env.float_callees.get(&(
                reference.impl_hash.clone(),
                reference.required_contract_hash.clone(),
            )).ok_or_else(|| OracleError::Unsupported { node: "float_direct_call" })?;
            if signature.parameters != callee.parameters || signature.result != callee.result {
                return Err(OracleError::Invalid("float direct call signature mismatch".to_owned()));
            }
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
        Expression::Constant { .. } => return Err(OracleError::Unsupported { node: "constant" }),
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
        project_float_ir_with_calls, AstEnvelope, AuthoredExpression as Ax, AuthoredStatement as Ast,
        FloatCallCatalog, FloatCallSignature, ScalarBody,
    };
    use crate::unified_float::conversion_call;
    use serde_json::{json, Value as Json};

    // The runtime small-float types of the hosted profile, included under
    // test exactly like the native translation unit includes them
    // (precedent: native_local_tasks).
    include!("native_small_float.rs");

    // The x87 F80 runtime type; the asm path exists on x86-64 hosts.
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

    fn parse_compact(text: &str) -> Bits {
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
            Json::String(text) => FloatVal::exact(fmt, parse_compact(text)),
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

    /// Only the pinned libm functions participate. Some widening providers
    /// delegate to other providers, so keep their exact call closure.
    fn conversion_bodies() -> FloatCallBodies {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/libm");
        let program = crate::Server::load_snapshot(&path).unwrap().0;
        let package = program.package();
        let mut bodies = FloatCallBodies::new();
        for interface in package.tables["interfaces"].values() {
            let Some([pin, contract]) = interface["name"].as_str()
                .and_then(|name| name.strip_prefix("libm.")).and_then(conversion_call)
            else { continue };
            let row = &package.tables["functions"][pin];
            assert_eq!(interface["public_contract_hash"], contract.as_str());
            assert_eq!(row["provided_contract_hash"], contract.as_str());
            let ast: AstEnvelope = serde_json::from_value(row["canonical_body"].clone()).unwrap();
            ast.validate().unwrap();
            bodies.insert((pin.clone(), contract.clone()), ast.body);
        }
        assert_eq!(bodies.len(), 25);
        bodies
    }

    /// These vectors exercise the arithmetic of the provider itself. In
    /// particular, a checked provider must reject a fractional input. The
    /// mandatory rounding step in a source call is checked separately.
    fn run_conversion_vector(vector: &Json, bodies: &FloatCallBodies) -> Outcome {
        let kind = vector["kind"].as_str().unwrap();
        let tag = vector["payload"].as_str().unwrap();
        let ty = scalar_of_word_spelling(tag);
        let operand = &vector["operands"][0];
        let (name, argument, expected) = if kind == "f80_from_integer" {
            let value: i128 = operand["value"].as_str().unwrap().parse().unwrap();
            let expected = Value::Float(f80_from_integer(ty, value));
            let mut argument = Value::Integer(ty, value);
            let source = if ty == ScalarType::Usize {
                // Usize is distinct from U64 and has no libm conversion.
                // Use the ordinary explicit cast for this 64-bit vector.
                let cast = ScalarBody::normalize(
                    &[("n".into(), scalar_surface(ty))],
                    scalar_surface(ScalarType::U64),
                    &[Ast::Return(Ax::IntegerConversion {
                        source: ty, target: ScalarType::U64, mode: ConversionMode::Proof,
                        operand: Box::new(Ax::Name("n".into())),
                    })],
                ).unwrap();
                let Outcome::Returned(converted) = run(&cast, &[argument], &PrimitiveModels::new()).unwrap()
                else { panic!("Usize value must fit U64") };
                assert_eq!(converted, Value::Integer(ScalarType::U64, value));
                argument = converted;
                "U64"
            } else { tag };
            (format!("from_{}_f80", source.to_ascii_lowercase()), argument, expected)
        } else {
            let value = parse_float_operand(FloatType::F80, operand);
            let integral = exact_integral(&value).filter(|n| integer_fits(ty, *n));
            let (prefix, expected) = if kind == "f80_to_integer_checked" {
                ("try_to", Value::OptionValue(integral.map(|n| Box::new(Value::Integer(ty, n)))))
            } else {
                ("to", Value::Integer(ty, integral.expect("proof vector must satisfy fits")))
            };
            (format!("{prefix}_{}_f80", tag.to_ascii_lowercase()), Value::Float(value), expected)
        };
        let [pin, required] = conversion_call(&name).unwrap();
        let provider = &bodies[&(pin.clone(), required.clone())];
        assert_eq!(provider.result, result_surface_of(vector));
        let actual = run_with_float_callees(provider, &[argument], &PrimitiveModels::new(), bodies)
            .unwrap_or_else(|error| panic!("vector {} evaluates: {error:?}", vector["id"]));
        assert_eq!(actual, Outcome::Returned(expected), "vector {}", vector["id"]);
        actual
    }

    /// Build and normalize one primitive body from a vector, then evaluate
    /// it with the oracle.
    fn run_vector(vector: &Json, bodies: &FloatCallBodies) -> Outcome {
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
            "f80_from_integer" | "f80_to_integer_checked" | "f80_to_integer_proof" => {
                return run_conversion_vector(vector, bodies);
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
        run(&body, &arguments, &PrimitiveModels::new())
            .unwrap_or_else(|error| panic!("vector {} evaluates: {error:?}", vector["id"]))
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

    fn core_vectors() -> Vec<Json> {
        #[derive(serde::Deserialize)]
        struct Fixture {
            vectors: Vec<Json>,
        }
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/float_equivalence_core.json");
        let input = std::fs::read(path).expect("the float equivalence vectors");
        let Fixture { vectors } = serde_json::from_slice(&input).expect("a JSON vector document");
        assert_eq!(vectors.len(), 1091);
        vectors
    }

    /// O = P: the independent oracle agrees with the exact-rational
    /// vector set on every core primitive.
    #[test]
    fn canonical_float_primitives_agree_with_exact_rational_vectors() {
        let bodies = conversion_bodies();
        for vector in &core_vectors() {
            let outcome = run_vector(vector, &bodies);
            let expected = expect_outcome(vector);
            assert!(
                outcomes_agree(&outcome, &expected, vector["id"].as_str().unwrap()),
                "vector {} diverged",
                vector["id"].as_str().unwrap()
            );
        }

        // Both fractions are rejected by the bare checked provider above.
        // Through the named projection the inner call truncates first.
        let mut catalog = FloatCallCatalog::new();
        catalog.signatures = bodies.iter().map(|(pin, body)| {
            (pin.clone(), FloatCallSignature {
                parameters: body.parameters.clone(), result: body.result.clone(),
            })
        }).collect();
        for name in ["try_to_i32_f80", "trunc_f80"] {
            let [pin, required] = conversion_call(name).unwrap();
            catalog.locals.insert(format!("libm::{name}"), llmlang_spg::canonical_ast::DirectCall {
                impl_hash: pin.clone(), required_contract_hash: required.clone(),
            });
            if name == "try_to_i32_f80" {
                catalog.integral.insert((pin.clone(), required.clone()));
            }
        }
        for (literal, expected) in [("0.5", 0), ("2.5", 2)] {
            let body = project_float_ir_with_calls(
                &[], BodyType::Option(Box::new(scalar_surface(ScalarType::I32))),
                &json!([[], ["call", "libm::try_to_i32_f80", [
                    ["call", "libm::trunc_f80", [["float", "F80", literal]], null]
                ], null]]), &catalog,
            ).unwrap();
            let actual = run_with_float_callees(&body, &[], &PrimitiveModels::new(), &bodies).unwrap();
            assert_eq!(actual, Outcome::Returned(Value::OptionValue(Some(Box::new(
                Value::Integer(ScalarType::I32, expected),
            )))));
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

    /// Compare hosted types with the same expectations as the oracle.
    /// The x87 runtime can exercise 161 additional F80 vectors.
    #[test]
    fn canonical_float_primitives_agree_with_runtime_types() {
        let mut checked = 0usize;
        let mut skipped = 0usize;
        for vector in &core_vectors() {
            let id = vector["id"].as_str().unwrap().to_owned();
            let Some((observation, expected)) = runtime_run(vector) else {
                skipped += 1;
                continue;
            };
            rt_observation_agrees(&expected, observation, &id);
            checked += 1;
        }
        let coverage = if cfg!(target_arch = "x86_64") { (937, 154) } else { (776, 315) };
        assert_eq!((checked, skipped), coverage, "runtime vector coverage changed");
    }

    #[cfg(target_arch = "x86_64")]
    fn runtime_f80(vector: &Json, operands: &[Json]) -> RuntimeObservation {
        let input = |value: &Json| F80::from_words(
            parse_bits(value["sign_exponent"].as_str().unwrap()) as u16,
            parse_bits(value["significand"].as_str().unwrap()) as u64,
        );
        let value = match vector["kind"].as_str().unwrap() {
            "f80_words" => F80::from_canonical_words(
                parse_bits(operands[0]["sign_exponent"].as_str().unwrap()) as u16,
                parse_bits(operands[0]["significand"].as_str().unwrap()) as u64,
            ),
            "cast" => {
                let raw = parse_bits(operands[0].as_str().unwrap());
                match vector["source"].as_str().unwrap() {
                    "F64" => F80::from_f64(f64::from_bits(raw as u64)),
                    "F32" => F80::from_f32(f32::from_bits(raw as u32)),
                    "F16" => F80::from_f64(F16::from_bits(raw as u16).to_f64()),
                    "F8E4M3FN" => F80::from_f64(F8E4M3FN::from_bits(raw as u8).to_f64()),
                    "F8E5M2" => F80::from_f64(F8E5M2::from_bits(raw as u8).to_f64()),
                    other => panic!("unexpected cast source {other}"),
                }
            }
            "arithmetic" => arithmetic_runtime(
                vector["operator"].as_str().unwrap(), input(&operands[0]), input(&operands[1]),
            ),
            "negate" => -input(&operands[0]),
            "compare" => return RuntimeObservation::Boolean(compare_runtime(
                vector["operator"].as_str().unwrap(), input(&operands[0]), input(&operands[1]),
            )),
            other => panic!("unexpected F80 operation {other}"),
        };
        let (se, sig) = value.words();
        RuntimeObservation::WideWords(se, sig)
    }

    fn runtime_run(vector: &Json) -> Option<(RuntimeObservation, Json)> {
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
        if kind == "cast" && vector["source"] == "F80" {
            // This channel has no narrowing operation from F80.
            return None;
        }
        let operands = vector["operands"].as_array().unwrap();
        if kind == "f80_words" || vector["format"] == "F80" || vector["target"] == "F80" {
            #[cfg(target_arch = "x86_64")]
            return Some((runtime_f80(vector, operands), expected));
            #[cfg(not(target_arch = "x86_64"))]
            return None;
        }
        match kind {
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
                let left = parse_bits(operands[0].as_str().unwrap());
                let right = parse_bits(operands[1].as_str().unwrap());
                let word = match fmt {
                    "F32" => arithmetic_runtime(operator,
                        f32::from_bits(left as u32), f32::from_bits(right as u32)).to_bits() as u64,
                    "F64" => arithmetic_runtime(operator,
                        f64::from_bits(left as u64), f64::from_bits(right as u64)).to_bits(),
                    "F16" => arithmetic_runtime(operator,
                        F16::from_bits(left as u16), F16::from_bits(right as u16)).to_bits() as u64,
                    "F8E4M3FN" => arithmetic_runtime(operator,
                        F8E4M3FN::from_bits(left as u8), F8E4M3FN::from_bits(right as u8)).to_bits() as u64,
                    "F8E5M2" => arithmetic_runtime(operator,
                        F8E5M2::from_bits(left as u8), F8E5M2::from_bits(right as u8)).to_bits() as u64,
                    other => panic!("unexpected format {other}"),
                };
                let observation = rt_float_observation(fmt, word, &expected);
                Some((observation, expected))
            }
            "negate" => {
                let fmt = vector["format"].as_str().unwrap();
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
            "compare" => {
                let fmt = vector["format"].as_str().unwrap();
                let operator = vector["operator"].as_str().unwrap();
                let raw_left = parse_bits(operands[0].as_str().unwrap());
                let raw_right = parse_bits(operands[1].as_str().unwrap());
                let result = match fmt {
                    "F32" => compare_runtime(operator, f32::from_bits(raw_left as u32), f32::from_bits(raw_right as u32)),
                    "F64" => compare_runtime(operator, f64::from_bits(raw_left as u64), f64::from_bits(raw_right as u64)),
                    "F16" => compare_runtime(operator,
                        F16::from_bits(raw_left as u16), F16::from_bits(raw_right as u16)),
                    "F8E4M3FN" => compare_runtime(operator,
                        F8E4M3FN::from_bits(raw_left as u8), F8E4M3FN::from_bits(raw_right as u8)),
                    "F8E5M2" => compare_runtime(operator,
                        F8E5M2::from_bits(raw_left as u8), F8E5M2::from_bits(raw_right as u8)),
                    other => panic!("unexpected format {other}"),
                };
                Some((RuntimeObservation::Boolean(result), expected))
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

    fn arithmetic_runtime<T>(operator: &str, left: T, right: T) -> T
    where
        T: std::ops::Add<Output = T> + std::ops::Sub<Output = T>
            + std::ops::Mul<Output = T> + std::ops::Div<Output = T>,
    {
        match operator {
            "add" => left + right,
            "subtract" => left - right,
            "multiply" => left * right,
            "divide" => left / right,
            other => panic!("unknown operator {other}"),
        }
    }

    fn compare_runtime<T: PartialOrd + PartialEq>(operator: &str, left: T, right: T) -> bool {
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

/// Compare projected and directly authored fixture bodies with Rust
/// references. The trace records branches, match arms and joins.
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
        let run = |body: &ScalarBody, arguments: &[Value], coverage: &mut Coverage| {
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

#[cfg(test)]
mod projection_tests {
    use super::*;
    use crate::float_verification::{block, Reader, Tail};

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
    fn float_proof_and_source_projections_require_the_same_body_hash() {
        use llmlang_spg::canonical_ast::project_float_ir;
        let project = |source: &str, reader, result| {
            let syntax = syn::parse_str::<syn::Block>(source).unwrap();
            let ir = block(&syntax, Tail::Function, reader).unwrap();
            project_float_ir(&[("x".into(), BodyType::Float(FloatType::F64))], result, &ir)
        };
        let float = BodyType::Float(FloatType::F64);
        let hash = |source, reader| {
            project(source, reader, float.clone()).unwrap().body_hash().unwrap()
        };
        let source = "{ return x; }";
        let proof = hash(source, Reader::ProofFragment);
        assert_eq!(proof, hash(source, Reader::CanonicalProjection));
        assert_ne!(proof, hash("{ return x + 1.0; }", Reader::CanonicalProjection));

        // A source projection alone cannot supply a proof for a float payload.
        let option = BodyType::Option(Box::new(float));
        let source = "{ return Some(x); }";
        project(source, Reader::CanonicalProjection, option.clone()).unwrap().body_hash().unwrap();
        assert!(project(source, Reader::ProofFragment, option).is_err());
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
