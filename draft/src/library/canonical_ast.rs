//! Initial closed scalar subset for ADR-074. Not yet a production wire profile.
//! The existing frontend must establish types, effects and exact references
//! before projection. Unsupported operations must not be encoded as opaque JSON.
use crate::{invalid, Result};
pub use crate::float_literal::{encode_literal, validate_literal_bits, FloatLiteralBits, FloatType};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

pub(crate) const AST_ENCODING_VERSION: u32 = 1;

pub(crate) fn check_encoding_version(version: u32) -> Result<()> {
    if version != AST_ENCODING_VERSION {
        return Err(invalid("unsupported canonical AST encoding version"));
    }
    Ok(())
}

/// Validate the supported body shape and generate its identity bytes.
pub fn encode_body(ast: &Value) -> Result<Vec<u8>> {
    crate::record::validate_logical_value(ast, 0)?;
    let canonical = if ast.get("foreign").is_some() {
        crate::unified_imports::ForeignDeclaration::from_body(ast)?.canonical_body()?
    } else {
        let envelope: AstEnvelope = serde_json::from_value(ast.clone())?;
        envelope.validate()?;
        serde_json::to_value(envelope)?
    };
    if canonical != *ast {
        return Err(invalid("noncanonical semantic AST"));
    }
    let mut bytes = Vec::new();
    crate::record::canonical_json(&canonical, &mut bytes)?;
    Ok(bytes)
}

/// Admit canonical wire bytes. Alternate JSON spellings are rejected.
pub fn decode_body(bytes: &[u8]) -> Result<Value> {
    let ast = serde_json::from_slice(bytes)?;
    if encode_body(&ast)? != bytes {
        return Err(invalid("noncanonical semantic AST bytes"));
    }
    Ok(ast)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScalarType { Bool, I8, I16, I32, I64, U8, U16, U32, U64 }

impl ScalarType {
    pub(crate) fn integer_bounds(self) -> Option<(i128, i128)> {
        let (signed, width) = match self {
            Self::Bool => return None,
            Self::I8 => (true, 8), Self::I16 => (true, 16),
            Self::I32 => (true, 32), Self::I64 => (true, 64),
            Self::U8 => (false, 8), Self::U16 => (false, 16),
            Self::U32 => (false, 32), Self::U64 => (false, 64),
        };
        let limit = 1_i128 << (if signed { width - 1 } else { width });
        Some((if signed { -limit } else { 0 }, limit - 1))
    }

    fn from_integer_tag(tag: &Value) -> Option<Self> {
        match tag.as_str()? {
            "i8" => Some(Self::I8), "i16" => Some(Self::I16),
            "i32" => Some(Self::I32), "i64" => Some(Self::I64),
            "u8" => Some(Self::U8), "u16" => Some(Self::U16),
            "u32" => Some(Self::U32), "u64" => Some(Self::U64),
            _ => None,
        }
    }

    fn validate_integer(self, value: &str) -> Result<()> {
        // I64 retains its existing unique literal node and encoding.
        if self == Self::I64 {
            return Err(invalid("i64 requires the dedicated literal node"));
        }
        let (low, high) = self.integer_bounds().ok_or_else(|| invalid("expected integer type"))?;
        let number = value.parse::<i128>().map_err(|_| invalid("invalid integer literal"))?;
        if number.to_string() != value || !(low..=high).contains(&number) {
            return Err(invalid("noncanonical or out-of-range integer literal"));
        }
        Ok(())
    }
}

/// A body-surface type. Scalar names keep their historical wire spellings
/// byte for byte; the six floating-point formats extend the surface
/// additively without touching the existing encoding. U128 is word-only:
/// it is admitted solely as the bit word of the float fragment's bit
/// operations, and every arithmetic or comparison use fails closed. The
/// integer-option form is the minimal checked-conversion result: a tag plus
/// one fixed-width integer payload; it is not a general sum type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyType {
    Scalar(ScalarType),
    Float(FloatType),
    U128,
    IntegerOption(ScalarType),
}

impl BodyType {
    fn scalar(self) -> Option<ScalarType> {
        match self {
            Self::Scalar(ty) => Some(ty),
            Self::Float(_) | Self::U128 | Self::IntegerOption(_) => None,
        }
    }

    fn float(self) -> Option<FloatType> {
        match self {
            Self::Float(ty) => Some(ty),
            Self::Scalar(_) | Self::U128 | Self::IntegerOption(_) => None,
        }
    }

    fn integer_bounds(self) -> Option<(i128, i128)> {
        self.scalar()?.integer_bounds()
    }

    /// The bit word of a bit-level operation: the fixed-width integer words
    /// plus the word-only U128. Booleans and floats are not words.
    fn word(self) -> Option<WordType> {
        match self {
            Self::Scalar(ty) => WordType::from_scalar(ty),
            Self::U128 => Some(WordType::U128),
            Self::Float(_) | Self::IntegerOption(_) => None,
        }
    }

    fn from_wire_name(name: &str) -> Option<Self> {
        let scalar = match name {
            "bool" => ScalarType::Bool,
            "i8" => ScalarType::I8,
            "i16" => ScalarType::I16,
            "i32" => ScalarType::I32,
            "i64" => ScalarType::I64,
            "u8" => ScalarType::U8,
            "u16" => ScalarType::U16,
            "u32" => ScalarType::U32,
            "u64" => ScalarType::U64,
            "u128" => return Some(Self::U128),
            _ => {
                return option_payload(name).map(Self::IntegerOption)
                    .or_else(|| FloatType::from_wire_name(name).map(Self::Float))
            }
        };
        Some(Self::Scalar(scalar))
    }

    /// Parse a source or proof type annotation. Signatures spell scalars in
    /// CamelCase and floats per the versioned format names; the integer
    /// option reuses the server proof-signature spelling.
    fn from_annotation(name: &str) -> Option<Self> {
        let scalar = match name {
            "Bool" => ScalarType::Bool,
            "I8" => ScalarType::I8,
            "I16" => ScalarType::I16,
            "I32" => ScalarType::I32,
            "I64" => ScalarType::I64,
            "U8" => ScalarType::U8,
            "U16" => ScalarType::U16,
            "U32" => ScalarType::U32,
            "U64" => ScalarType::U64,
            "U128" => return Some(Self::U128),
            _ => {
                return option_payload(name).map(Self::IntegerOption)
                    .or_else(|| FloatType::parse(name).map(Self::Float))
            }
        };
        Some(Self::Scalar(scalar))
    }

    fn boolean() -> Self {
        Self::Scalar(ScalarType::Bool)
    }
}

/// The exact wire spelling of the minimal integer-option form. It matches the
/// server proof-signature kind, and alternate spellings fail closed.
fn option_wire_name(payload: ScalarType) -> &'static str {
    match payload {
        ScalarType::I8 => "Option<I8>",
        ScalarType::I16 => "Option<I16>",
        ScalarType::I32 => "Option<I32>",
        ScalarType::I64 => "Option<I64>",
        ScalarType::U8 => "Option<U8>",
        ScalarType::U16 => "Option<U16>",
        ScalarType::U32 => "Option<U32>",
        ScalarType::U64 => "Option<U64>",
        ScalarType::Bool => "Option<Bool>",
    }
}

fn option_payload(name: &str) -> Option<ScalarType> {
    let payload = match name {
        "Option<I8>" => ScalarType::I8,
        "Option<I16>" => ScalarType::I16,
        "Option<I32>" => ScalarType::I32,
        "Option<I64>" => ScalarType::I64,
        "Option<U8>" => ScalarType::U8,
        "Option<U16>" => ScalarType::U16,
        "Option<U32>" => ScalarType::U32,
        "Option<U64>" => ScalarType::U64,
        _ => return None,
    };
    Some(payload)
}

/// A bit-word type: the eight fixed-width integer words plus the word-only
/// U128. U128 participates solely in bit reinterpretation; arithmetic and
/// comparisons over it fail closed (owner decision, 2026-12-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WordType { I8, I16, I32, I64, U8, U16, U32, U64, U128 }

impl WordType {
    pub(crate) fn width(self) -> u32 {
        match self {
            Self::I8 | Self::U8 => 8,
            Self::I16 | Self::U16 => 16,
            Self::I32 | Self::U32 => 32,
            Self::I64 | Self::U64 => 64,
            Self::U128 => 128,
        }
    }

    pub(crate) fn signed(self) -> bool {
        matches!(self, Self::I8 | Self::I16 | Self::I32 | Self::I64)
    }

    fn from_scalar(ty: ScalarType) -> Option<Self> {
        match ty {
            ScalarType::Bool => None,
            ScalarType::I8 => Some(Self::I8),
            ScalarType::I16 => Some(Self::I16),
            ScalarType::I32 => Some(Self::I32),
            ScalarType::I64 => Some(Self::I64),
            ScalarType::U8 => Some(Self::U8),
            ScalarType::U16 => Some(Self::U16),
            ScalarType::U32 => Some(Self::U32),
            ScalarType::U64 => Some(Self::U64),
        }
    }

    /// Parse a source or proof annotation (CamelCase spellings).
    fn from_annotation(name: &str) -> Option<Self> {
        Self::from_body(BodyType::from_annotation(name)?)
    }

    fn from_body(ty: BodyType) -> Option<Self> {
        ty.word()
    }

    fn body_type(self) -> BodyType {
        match self.scalar() {
            Some(ty) => BodyType::Scalar(ty),
            None => BodyType::U128,
        }
    }

    fn scalar(self) -> Option<ScalarType> {
        match self {
            Self::I8 => Some(ScalarType::I8),
            Self::I16 => Some(ScalarType::I16),
            Self::I32 => Some(ScalarType::I32),
            Self::I64 => Some(ScalarType::I64),
            Self::U8 => Some(ScalarType::U8),
            Self::U16 => Some(ScalarType::U16),
            Self::U32 => Some(ScalarType::U32),
            Self::U64 => Some(ScalarType::U64),
            Self::U128 => None,
        }
    }

    #[cfg(test)]
    pub(crate) fn from_width(width: u32, signed: bool) -> Option<Self> {
        match (width, signed) {
            (8, true) => Some(Self::I8),
            (16, true) => Some(Self::I16),
            (32, true) => Some(Self::I32),
            (64, true) => Some(Self::I64),
            (8, false) => Some(Self::U8),
            (16, false) => Some(Self::U16),
            (32, false) => Some(Self::U32),
            (64, false) => Some(Self::U64),
            (128, false) => Some(Self::U128),
            _ => None,
        }
    }
}

/// The unsigned bit word of a float format for to_bits/from_bits. F80 has no
/// single unsigned word; its canonical words are the two F80 word operations.
fn bit_word(ty: FloatType) -> Option<ScalarType> {
    match ty {
        FloatType::F8E4M3FN | FloatType::F8E5M2 => Some(ScalarType::U8),
        FloatType::F16 => Some(ScalarType::U16),
        FloatType::F32 => Some(ScalarType::U32),
        FloatType::F64 => Some(ScalarType::U64),
        FloatType::F80 => None,
    }
}

/// F80-to-integer conversion policy, mirroring the integer conversion modes:
/// proof mode relies on the contract's `fits_<kind>` precondition and inserts
/// no runtime check; checked mode returns the minimal integer-option form
/// whose tag the `checked_integral_conversion` contract observes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum F80ConversionMode { Proof, Checked }

impl Serialize for BodyType {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        match self {
            Self::Scalar(ty) => ty.serialize(serializer),
            Self::Float(ty) => ty.serialize(serializer),
            Self::U128 => serializer.serialize_str("u128"),
            Self::IntegerOption(payload) => serializer.serialize_str(option_wire_name(*payload)),
        }
    }
}

impl<'de> Deserialize<'de> for BodyType {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        let name = String::deserialize(deserializer)?;
        Self::from_wire_name(&name)
            .ok_or_else(|| serde::de::Error::custom("unsupported body type"))
    }
}

/// Same-format IEEE floating-point arithmetic. Every operation rounds its
/// result once, to nearest with ties to even, in the operand format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FloatOperator { Add, Subtract, Multiply, Divide }

impl FloatOperator {
    fn from_symbol(operator: &str) -> Option<Self> {
        match operator {
            "+" => Some(Self::Add),
            "-" => Some(Self::Subtract),
            "*" => Some(Self::Multiply),
            "/" => Some(Self::Divide),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Comparison {
    Equal,
    NotEqual,
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
}

impl Comparison {
    fn from_symbol(operator: &str) -> Result<Self> {
        match operator {
            "==" => Ok(Self::Equal),
            "!=" => Ok(Self::NotEqual),
            "<" => Ok(Self::Less),
            "<=" => Ok(Self::LessOrEqual),
            ">" => Ok(Self::Greater),
            ">=" => Ok(Self::GreaterOrEqual),
            _ => Err(invalid("unsupported scalar comparison operator")),
        }
    }

    fn from_ir(operator: &Value) -> Result<Self> {
        Self::from_symbol(operator.as_str().ok_or_else(|| invalid("unsupported scalar comparison operator"))?)
    }

    fn result_type(self, left: ScalarType, right: ScalarType) -> Result<ScalarType> {
        if left != right || (left == ScalarType::Bool && !matches!(self, Self::Equal | Self::NotEqual)) {
            return Err(invalid("invalid scalar comparison operand types"));
        }
        Ok(ScalarType::Bool)
    }
}

/// Ordinary checked fixed-width integer arithmetic. Other callable forms require separate admission.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckedArithmetic { Add, Subtract, Multiply, Divide }

impl CheckedArithmetic {
    fn from_ir(operator: &Value) -> Option<Self> {
        match operator.as_str()? {
            "+" => Some(Self::Add),
            "-" => Some(Self::Subtract),
            "*" => Some(Self::Multiply),
            "/" => Some(Self::Divide),
            _ => None,
        }
    }

    fn result_type(self, left: ScalarType, right: ScalarType) -> Result<ScalarType> {
        if left != right || left.integer_bounds().is_none() {
            return Err(invalid("checked arithmetic requires matching integer operands"));
        }
        Ok(left)
    }
}

/// Conversion policy is semantic; source coordinates are diagnostic only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversionMode { Proof, Runtime, Disable }

impl ConversionMode {
    fn from_ir(mode: &Value) -> Result<Self> {
        match mode.as_str() {
            Some("proof") => Ok(Self::Proof),
            Some("runtime") => Ok(Self::Runtime),
            Some("disable") => Ok(Self::Disable),
            _ => Err(invalid("unsupported integer conversion mode")),
        }
    }
}

fn conversion_type(source: ScalarType, target: ScalarType) -> Result<ScalarType> {
    if source.integer_bounds().is_none() || target.integer_bounds().is_none() {
        return Err(invalid("conversion requires fixed-width integer types"));
    }
    Ok(target)
}

/// Query kind over an exact record layout. The spelling of the admitted
/// frontend objects fixes the kind; additional kinds require separate admission.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LayoutQueryKind { Size }

/// Exact reference to one record revision's layout. Only the semantic
/// reference and the query kind are identity: the numeric result is derived
/// from the admitted target layout during lowering and never enters BodyHash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExactLayoutQuery {
    pub kind: LayoutQueryKind,
    pub type_hash: String,
}
impl ExactLayoutQuery {
    pub fn validate(&self) -> Result<()> {
        crate::check_hash(&self.type_hash)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Expression {
    Bool { value: bool },
    I64 { value: i64 },
    Integer { ty: ScalarType, value: String },
    /// A floating-point literal. Identity is the canonical bit pattern of
    /// the declared format, never the authored decimal spelling. Only
    /// decimal-reachable patterns are admitted: a clear sign bit, signed
    /// infinities where the format has them, and for F8E4M3FN the reserved
    /// canonical NaN `0x7f` that an overflowing literal produces. A decimal
    /// literal can never produce any other NaN payload, signed zero or a
    /// noncanonical x87 word pair, so those patterns fail closed.
    FloatLiteral { ty: FloatType, bits: FloatLiteralBits },
    Binding { id: u32 },
    DirectCall { reference: DirectCall, signature: ScalarCallSignature, arguments: Vec<Expression> },
    PackageCall { reference: PackageCall, signature: ScalarCallSignature, arguments: Vec<Expression> },
    LayoutQuery { reference: ExactLayoutQuery },
    IntegerConversion { source: ScalarType, target: ScalarType, mode: ConversionMode, operand: Box<Expression> },
    Compare { operator: Comparison, left: Box<Expression>, right: Box<Expression> },
    CheckedArithmetic { operator: CheckedArithmetic, left: Box<Expression>, right: Box<Expression> },
    /// Same-format IEEE arithmetic (`+ - * /`) with one nearest-even rounding
    /// step per operation, in the operand format. Mixed formats fail closed.
    FloatArithmetic { operator: FloatOperator, left: Box<Expression>, right: Box<Expression> },
    /// Unary negation: flips the sign bit and keeps every other bit,
    /// including for rounded zero and NaN inputs.
    FloatNegate { operand: Box<Expression> },
    /// IEEE comparisons: signed zeros compare equal, NaN compares unequal to
    /// every value (including itself) and makes every ordered comparison
    /// false. Operand order is preserved.
    FloatCompare { operator: Comparison, left: Box<Expression>, right: Box<Expression> },
    /// Short-circuit conjunction: the left operand is evaluated first and the
    /// right operand is evaluated only when the left is true.
    LogicalAnd { left: Box<Expression>, right: Box<Expression> },
    /// Short-circuit disjunction: the left operand is evaluated first and the
    /// right operand is evaluated only when the left is false.
    LogicalOr { left: Box<Expression>, right: Box<Expression> },
    /// Boolean negation of its single ordered operand.
    LogicalNot { operand: Box<Expression> },
    /// Numeric float-to-float conversion. The exact source value rounds once,
    /// directly in the target format, with nearest-even rounding, gradual
    /// underflow and the target's overflow rule (ADR-043 `rounds_to`): signed
    /// infinity for F16, F8E5M2, F32 and F64, and the positive canonical NaN
    /// for F8E4M3FN, where an exact magnitude of 464 still rounds to 448 with
    /// the input sign and larger magnitudes become NaN. Signed zeros keep
    /// their sign and every NaN input yields the target's positive canonical
    /// NaN. Same-format casts fail closed.
    #[serde(rename = "float_cast")]
    FloatCast { source: FloatType, target: FloatType, operand: Box<Expression> },
    /// Bit reinterpretation of a float value as its unsigned bit word
    /// (`to_bits`). The pattern is preserved exactly, including NaN payloads
    /// and signed zeros; F80 has no single word and fails closed.
    #[serde(rename = "float_to_bits")]
    FloatToBits { ty: FloatType, operand: Box<Expression> },
    /// Bit reinterpretation of an unsigned bit word as a float value
    /// (`from_bits`). The pattern is preserved exactly; the inverse property
    /// with `float_to_bits` holds for every word pattern.
    #[serde(rename = "float_from_bits")]
    FloatFromBits { ty: FloatType, operand: Box<Expression> },
    /// Assemble an F80 value from its canonical words (ADR-047): the `U16`
    /// sign-and-exponent word and the `U64` significand, in this order.
    /// Canonical encodings are preserved exactly, including the sign of zero
    /// and NaN payloads; a mismatched integer bit yields the positive
    /// canonical quiet NaN.
    #[serde(rename = "f80_from_words")]
    F80FromWords { sign_exponent: Box<Expression>, significand: Box<Expression> },
    /// The `U16` sign-and-exponent word of an F80 value: the high bit is the
    /// sign, the low 15 bits are the biased exponent.
    #[serde(rename = "f80_sign_exponent")]
    F80SignExponent { operand: Box<Expression> },
    /// The `U64` significand of an F80 value: the high bit is the explicit
    /// integer bit, the low 63 bits are the fraction.
    #[serde(rename = "f80_significand")]
    F80Significand { operand: Box<Expression> },
    /// Bit-level word reinterpretation: equal widths keep every bit
    /// regardless of signedness, narrowing keeps the low target bits, and
    /// widening extends by the source signedness. U128 is a word-only type
    /// and participates solely here; a width change with mismatched
    /// signedness fails closed.
    #[serde(rename = "word_cast")]
    WordCast { source: WordType, target: WordType, operand: Box<Expression> },
    /// Canonical word-only U128 literal: a decimal string validated against
    /// the exact U128 range. It is admitted only in bit contexts; arithmetic
    /// and comparisons over U128 fail closed.
    #[serde(rename = "u128")]
    U128 { value: String },
    /// Exact widening of a fixed-width integer to F80. The 64-bit significand
    /// preserves every value, including `U64`'s maximum.
    #[serde(rename = "f80_from_integer")]
    F80FromInteger { ty: ScalarType, operand: Box<Expression> },
    /// F80-to-integer conversion with its policy in identity. Proof mode
    /// relies on the contract's `fits_<kind>` precondition and inserts no
    /// runtime check; checked mode yields the minimal integer-option form
    /// (`Some(payload)` when the predicate holds, `None` otherwise,
    /// including on NaN and infinity).
    #[serde(rename = "f80_to_integer")]
    F80ToInteger { ty: ScalarType, mode: F80ConversionMode, operand: Box<Expression> },
    /// The `Some` form of the minimal integer-option result: a present tag
    /// plus the fixed-width integer payload. No other sum-type construction
    /// exists in this subset.
    #[serde(rename = "some_integer")]
    SomeInteger { payload: ScalarType, operand: Box<Expression> },
    /// The `None` form of the minimal integer-option result: the absent tag.
    #[serde(rename = "option_none")]
    OptionNone { payload: ScalarType },
}

/// Closed set of explicit errors admitted by the existing scalar frontend.
/// Package ownership and contract permission are separate graph obligations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScalarError {
    ArithmeticOverflow,
    DivisionByZero,
    InvalidInput,
}

impl ScalarError {
    fn from_ir(value: &Value) -> Result<Self> {
        match value.as_str() {
            Some("ArithmeticOverflow") => Ok(Self::ArithmeticOverflow),
            Some("DivisionByZero") => Ok(Self::DivisionByZero),
            Some("InvalidInput") => Ok(Self::InvalidInput),
            _ => Err(invalid("unsupported scalar error label")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Statement {
    Let { id: u32, ty: BodyType, initializer: Expression },
    Block { statements: Vec<Statement> },
    If {
        condition: Expression,
        then_branch: Vec<Statement>,
        else_branch: Vec<Statement>,
    },
    Return { value: Expression },
    Fail { error: ScalarError },
}

/// The callable boundary must survive projection to scalar proof IR.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScalarCallableForm {
    #[default]
    Ordinary,
    Total,
    OverflowOption,
}

impl ScalarCallableForm {
    fn is_ordinary(&self) -> bool { *self == Self::Ordinary }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScalarBody {
    #[serde(default, skip_serializing_if = "ScalarCallableForm::is_ordinary")]
    pub callable_form: ScalarCallableForm,
    pub parameters: Vec<BodyType>,
    pub result: BodyType,
    pub statements: Vec<Statement>,
}

/// The authored scalar subset is a projection input, not a second source parser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthoredExpression {
    Bool(bool),
    I64(i64),
    Integer { ty: ScalarType, value: String },
    /// Decimal spelling of one float literal; normalize rounds it once to the
    /// format's canonical bits.
    FloatLiteral { ty: FloatType, value: String },
    Name(String),
    DirectCall { reference: DirectCall, signature: ScalarCallSignature, arguments: Vec<AuthoredExpression> },
    PackageCall { reference: PackageCall, signature: ScalarCallSignature, arguments: Vec<AuthoredExpression> },
    LayoutQuery { reference: ExactLayoutQuery },
    IntegerConversion { source: ScalarType, target: ScalarType, mode: ConversionMode, operand: Box<AuthoredExpression> },
    CheckedArithmetic { operator: CheckedArithmetic, left: Box<AuthoredExpression>, right: Box<AuthoredExpression> },
    FloatArithmetic { operator: FloatOperator, left: Box<AuthoredExpression>, right: Box<AuthoredExpression> },
    FloatNegate { operand: Box<AuthoredExpression> },
    FloatCompare { operator: Comparison, left: Box<AuthoredExpression>, right: Box<AuthoredExpression> },
    FloatCast { source: FloatType, target: FloatType, operand: Box<AuthoredExpression> },
    FloatToBits { ty: FloatType, operand: Box<AuthoredExpression> },
    FloatFromBits { ty: FloatType, operand: Box<AuthoredExpression> },
    F80FromWords { sign_exponent: Box<AuthoredExpression>, significand: Box<AuthoredExpression> },
    F80SignExponent { operand: Box<AuthoredExpression> },
    F80Significand { operand: Box<AuthoredExpression> },
    WordCast { source: WordType, target: WordType, operand: Box<AuthoredExpression> },
    U128 { value: String },
    F80FromInteger { ty: ScalarType, operand: Box<AuthoredExpression> },
    F80ToInteger { ty: ScalarType, mode: F80ConversionMode, operand: Box<AuthoredExpression> },
    SomeInteger { payload: ScalarType, operand: Box<AuthoredExpression> },
    OptionNone { payload: ScalarType },
    LogicalAnd { left: Box<AuthoredExpression>, right: Box<AuthoredExpression> },
    LogicalOr { left: Box<AuthoredExpression>, right: Box<AuthoredExpression> },
    LogicalNot { operand: Box<AuthoredExpression> },
    Compare {
        operator: Comparison,
        left: Box<AuthoredExpression>,
        right: Box<AuthoredExpression>,
    },
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthoredStatement {
    Let { name: String, ty: BodyType, initializer: AuthoredExpression },
    Block(Vec<AuthoredStatement>),
    If {
        condition: AuthoredExpression,
        then_branch: Vec<AuthoredStatement>,
        else_branch: Vec<AuthoredStatement>,
    },
    Return(AuthoredExpression),
    Fail(ScalarError),
}

fn next_id(next: &mut u32) -> Result<u32> {
    let id = *next;
    *next = next.checked_add(1).ok_or_else(|| invalid("too many AST bindings"))?;
    Ok(id)
}

fn normalize_expr(expr: &AuthoredExpression, scopes: &[BTreeMap<String, u32>]) -> Result<Expression> {
    Ok(match expr {
        AuthoredExpression::Bool(value) => Expression::Bool { value: *value },
        AuthoredExpression::I64(value) => Expression::I64 { value: *value },
        AuthoredExpression::Integer { ty, value } => Expression::Integer { ty: *ty, value: value.clone() },
        AuthoredExpression::FloatLiteral { ty, value } => Expression::FloatLiteral {
            ty: *ty,
            bits: encode_literal(*ty, value)?,
        },
        AuthoredExpression::Name(name) => Expression::Binding {
            id: scopes.iter().rev().find_map(|scope| scope.get(name)).copied()
                .ok_or_else(|| invalid("unresolved lexical binding"))?,
        },
        AuthoredExpression::PackageCall { reference, signature, arguments } => Expression::PackageCall {
            reference: reference.clone(),
            signature: signature.clone(),
            arguments: arguments.iter().map(|arg| normalize_expr(arg, scopes)).collect::<Result<Vec<_>>>()?,
        },
        AuthoredExpression::DirectCall { reference, signature, arguments } => Expression::DirectCall {
            reference: reference.clone(),
            signature: signature.clone(),
            arguments: arguments.iter().map(|arg| normalize_expr(arg, scopes)).collect::<Result<Vec<_>>>()?,
        },
        AuthoredExpression::LayoutQuery { reference } => Expression::LayoutQuery { reference: reference.clone() },
        AuthoredExpression::IntegerConversion { source, target, mode, operand } => Expression::IntegerConversion {
            source: *source, target: *target, mode: *mode,
            operand: Box::new(normalize_expr(operand, scopes)?),
        },
        AuthoredExpression::CheckedArithmetic { operator, left, right } => Expression::CheckedArithmetic {
            operator: *operator,
            left: Box::new(normalize_expr(left, scopes)?),
            right: Box::new(normalize_expr(right, scopes)?),
        },
        AuthoredExpression::FloatArithmetic { operator, left, right } => Expression::FloatArithmetic {
            operator: *operator,
            left: Box::new(normalize_expr(left, scopes)?),
            right: Box::new(normalize_expr(right, scopes)?),
        },
        AuthoredExpression::FloatNegate { operand } => Expression::FloatNegate {
            operand: Box::new(normalize_expr(operand, scopes)?),
        },
        AuthoredExpression::FloatCompare { operator, left, right } => Expression::FloatCompare {
            operator: *operator,
            left: Box::new(normalize_expr(left, scopes)?),
            right: Box::new(normalize_expr(right, scopes)?),
        },
        AuthoredExpression::FloatCast { source, target, operand } => Expression::FloatCast {
            source: *source,
            target: *target,
            operand: Box::new(normalize_expr(operand, scopes)?),
        },
        AuthoredExpression::FloatToBits { ty, operand } => Expression::FloatToBits {
            ty: *ty,
            operand: Box::new(normalize_expr(operand, scopes)?),
        },
        AuthoredExpression::FloatFromBits { ty, operand } => Expression::FloatFromBits {
            ty: *ty,
            operand: Box::new(normalize_expr(operand, scopes)?),
        },
        AuthoredExpression::F80FromWords { sign_exponent, significand } => Expression::F80FromWords {
            sign_exponent: Box::new(normalize_expr(sign_exponent, scopes)?),
            significand: Box::new(normalize_expr(significand, scopes)?),
        },
        AuthoredExpression::F80SignExponent { operand } => Expression::F80SignExponent {
            operand: Box::new(normalize_expr(operand, scopes)?),
        },
        AuthoredExpression::F80Significand { operand } => Expression::F80Significand {
            operand: Box::new(normalize_expr(operand, scopes)?),
        },
        AuthoredExpression::WordCast { source, target, operand } => Expression::WordCast {
            source: *source,
            target: *target,
            operand: Box::new(normalize_expr(operand, scopes)?),
        },
        AuthoredExpression::U128 { value } => Expression::U128 { value: value.clone() },
        AuthoredExpression::F80FromInteger { ty, operand } => Expression::F80FromInteger {
            ty: *ty,
            operand: Box::new(normalize_expr(operand, scopes)?),
        },
        AuthoredExpression::F80ToInteger { ty, mode, operand } => Expression::F80ToInteger {
            ty: *ty,
            mode: *mode,
            operand: Box::new(normalize_expr(operand, scopes)?),
        },
        AuthoredExpression::SomeInteger { payload, operand } => Expression::SomeInteger {
            payload: *payload,
            operand: Box::new(normalize_expr(operand, scopes)?),
        },
        AuthoredExpression::OptionNone { payload } => Expression::OptionNone { payload: *payload },
        AuthoredExpression::LogicalAnd { left, right } => Expression::LogicalAnd {
            left: Box::new(normalize_expr(left, scopes)?),
            right: Box::new(normalize_expr(right, scopes)?),
        },
        AuthoredExpression::LogicalOr { left, right } => Expression::LogicalOr {
            left: Box::new(normalize_expr(left, scopes)?),
            right: Box::new(normalize_expr(right, scopes)?),
        },
        AuthoredExpression::LogicalNot { operand } => Expression::LogicalNot {
            operand: Box::new(normalize_expr(operand, scopes)?),
        },
        AuthoredExpression::Compare { operator, left, right } => Expression::Compare {
            operator: *operator,
            left: Box::new(normalize_expr(left, scopes)?),
            right: Box::new(normalize_expr(right, scopes)?),
        },
    })
}

fn normalize_block(input: &[AuthoredStatement], scopes: &mut Vec<BTreeMap<String, u32>>, next: &mut u32)
    -> Result<Vec<Statement>>
{
    scopes.push(BTreeMap::new());
    let mut statements = Vec::new();
    for item in input {
        statements.push(match item {
            AuthoredStatement::Let { name, ty, initializer } => {
                if name.is_empty() { return Err(invalid("empty local name")); }
                let initializer = normalize_expr(initializer, scopes)?;
                let id = next_id(next)?;
                scopes.last_mut().unwrap().insert(name.clone(), id);
                Statement::Let { id, ty: *ty, initializer }
            }
            AuthoredStatement::Block(items) => Statement::Block { statements: normalize_block(items, scopes, next)? },
            AuthoredStatement::If { condition, then_branch, else_branch } => Statement::If {
                condition: normalize_expr(condition, scopes)?,
                then_branch: normalize_block(then_branch, scopes, next)?,
                else_branch: normalize_block(else_branch, scopes, next)?,
            },
            AuthoredStatement::Return(value) => Statement::Return { value: normalize_expr(value, scopes)? },
            AuthoredStatement::Fail(error) => Statement::Fail { error: *error },
        });
    }
    scopes.pop();
    Ok(statements)
}

fn expr_type(expr: &Expression, active: &BTreeMap<u32, BodyType>) -> Result<BodyType> {
    let scalar = |ty| Ok(BodyType::Scalar(ty));
    let float_operand = |ty: BodyType, what: &str| match ty {
        BodyType::Float(ty) => Ok(ty),
        _ => Err(invalid(what)),
    };
    match expr {
        Expression::Bool { .. } => scalar(ScalarType::Bool),
        Expression::I64 { .. } => scalar(ScalarType::I64),
        Expression::Integer { ty, value } => { ty.validate_integer(value)?; scalar(*ty) }
        Expression::FloatLiteral { ty, bits } => {
            validate_literal_bits(*ty, bits)?;
            Ok(BodyType::Float(*ty))
        }
        Expression::Binding { id } => active.get(id).copied().ok_or_else(|| invalid("binding outside lexical scope")),
        Expression::PackageCall { reference, signature, arguments } => {
            reference.validate()?;
            if arguments.len() != signature.parameters.len() {
                return Err(invalid("package call argument count mismatch"));
            }
            for (argument, expected) in arguments.iter().zip(&signature.parameters) {
                if expr_type(argument, active)? != BodyType::Scalar(*expected) {
                    return Err(invalid("package call argument type mismatch"));
                }
            }
            scalar(signature.result)
        }
        Expression::DirectCall { reference, signature, arguments } => {
            reference.validate()?;
            if arguments.len() != signature.parameters.len() {
                return Err(invalid("direct call argument count mismatch"));
            }
            for (argument, expected) in arguments.iter().zip(&signature.parameters) {
                if expr_type(argument, active)? != BodyType::Scalar(*expected) {
                    return Err(invalid("direct call argument type mismatch"));
                }
            }
            scalar(signature.result)
        }
        Expression::LayoutQuery { reference } => {
            reference.validate()?;
            // The admitted target layout is a lowering premise; the query
            // result is an exact unsigned size today.
            scalar(ScalarType::U64)
        }
        Expression::IntegerConversion { source, target, operand, .. } => {
            if expr_type(operand, active)?.scalar() != Some(*source) {
                return Err(invalid("integer conversion source type mismatch"));
            }
            scalar(conversion_type(*source, *target)?)
        }
        Expression::CheckedArithmetic { operator, left, right } => {
            let left = expr_type(left, active)?;
            let right = expr_type(right, active)?;
            // U128 is a word-only type: arithmetic over it fails closed.
            if left == BodyType::U128 || right == BodyType::U128 {
                return Err(invalid(
                    "U128 is a word-only bit type; arithmetic over U128 is not admitted",
                ));
            }
            scalar(operator.result_type(
                left.scalar().ok_or_else(|| invalid("checked arithmetic requires integer operands"))?,
                right.scalar().ok_or_else(|| invalid("checked arithmetic requires integer operands"))?,
            )?)
        }
        Expression::Compare { operator, left, right } => {
            let left = expr_type(left, active)?;
            let right = expr_type(right, active)?;
            // U128 is a word-only type: comparisons over it fail closed.
            if left == BodyType::U128 || right == BodyType::U128 {
                return Err(invalid(
                    "U128 is a word-only bit type; comparisons over U128 are not admitted",
                ));
            }
            scalar(operator.result_type(
                left.scalar().ok_or_else(|| invalid("invalid scalar comparison operand types"))?,
                right.scalar().ok_or_else(|| invalid("invalid scalar comparison operand types"))?,
            )?)
        }
        Expression::FloatArithmetic { operator: _, left, right } => {
            let left = float_operand(expr_type(left, active)?,
                "float arithmetic requires float operands")?;
            let right = float_operand(expr_type(right, active)?,
                "float arithmetic requires float operands")?;
            if left != right {
                return Err(invalid("float arithmetic requires matching formats"));
            }
            Ok(BodyType::Float(left))
        }
        Expression::FloatNegate { operand } => Ok(BodyType::Float(float_operand(
            expr_type(operand, active)?,
            "float negation requires a float operand",
        )?)),
        Expression::FloatCompare { operator: _, left, right } => {
            let left = float_operand(expr_type(left, active)?,
                "float comparison requires float operands")?;
            let right = float_operand(expr_type(right, active)?,
                "float comparison requires float operands")?;
            if left != right {
                return Err(invalid("float comparison requires matching formats"));
            }
            scalar(ScalarType::Bool)
        }
        Expression::LogicalAnd { left, right }
        | Expression::LogicalOr { left, right } => {
            if expr_type(left, active)? != BodyType::boolean()
                || expr_type(right, active)? != BodyType::boolean()
            {
                return Err(invalid("logical operators require boolean operands"));
            }
            scalar(ScalarType::Bool)
        }
        Expression::LogicalNot { operand } => {
            if expr_type(operand, active)? != BodyType::boolean() {
                return Err(invalid("logical not requires a boolean operand"));
            }
            scalar(ScalarType::Bool)
        }
        Expression::FloatCast { source, target, operand } => {
            if expr_type(operand, active)?.float() != Some(*source) {
                return Err(invalid("float cast source type mismatch"));
            }
            if source == target {
                return Err(invalid("float cast requires distinct source and target formats"));
            }
            Ok(BodyType::Float(*target))
        }
        Expression::FloatToBits { ty, operand } => {
            if expr_type(operand, active)?.float() != Some(*ty) {
                return Err(invalid("float to_bits operand type mismatch"));
            }
            let word = bit_word(*ty)
                .ok_or_else(|| invalid("F80 has no single-word bit form; use the F80 word operations"))?;
            scalar(word)
        }
        Expression::FloatFromBits { ty, operand } => {
            let word = bit_word(*ty)
                .ok_or_else(|| invalid("F80 has no single-word bit form; use the F80 word operations"))?;
            if expr_type(operand, active)? != BodyType::Scalar(word) {
                return Err(invalid("float from_bits operand type mismatch"));
            }
            Ok(BodyType::Float(*ty))
        }
        Expression::F80FromWords { sign_exponent, significand } => {
            if expr_type(sign_exponent, active)? != BodyType::Scalar(ScalarType::U16) {
                return Err(invalid("f80::from_words requires a U16 sign-and-exponent word"));
            }
            if expr_type(significand, active)? != BodyType::Scalar(ScalarType::U64) {
                return Err(invalid("f80::from_words requires a U64 significand"));
            }
            Ok(BodyType::Float(FloatType::F80))
        }
        Expression::F80SignExponent { operand } => {
            if expr_type(operand, active)?.float() != Some(FloatType::F80) {
                return Err(invalid("f80::sign_exponent requires an F80 operand"));
            }
            scalar(ScalarType::U16)
        }
        Expression::F80Significand { operand } => {
            if expr_type(operand, active)?.float() != Some(FloatType::F80) {
                return Err(invalid("f80::significand requires an F80 operand"));
            }
            scalar(ScalarType::U64)
        }
        Expression::WordCast { source, target, operand } => {
            let actual = expr_type(operand, active)?
                .word()
                .ok_or_else(|| invalid("word cast requires an integer word operand"))?;
            if actual != *source {
                return Err(invalid("word cast source type mismatch"));
            }
            check_word_cast(*source, *target)?;
            Ok(target.body_type())
        }
        Expression::U128 { value } => {
            validate_u128_literal(value)?;
            Ok(BodyType::U128)
        }
        Expression::F80FromInteger { ty, operand } => {
            if expr_type(operand, active)?.scalar() != Some(*ty) {
                return Err(invalid("F80 integer widening source type mismatch"));
            }
            if ty.integer_bounds().is_none() {
                return Err(invalid("F80 integer widening requires a fixed-width integer source"));
            }
            Ok(BodyType::Float(FloatType::F80))
        }
        Expression::F80ToInteger { ty, mode, operand } => {
            if expr_type(operand, active)?.float() != Some(FloatType::F80) {
                return Err(invalid("F80 integer conversion requires an F80 operand"));
            }
            if ty.integer_bounds().is_none() {
                return Err(invalid("F80 integer conversion requires a fixed-width integer target"));
            }
            match mode {
                F80ConversionMode::Proof => scalar(*ty),
                F80ConversionMode::Checked => Ok(BodyType::IntegerOption(*ty)),
            }
        }
        Expression::SomeInteger { payload, operand } => {
            if expr_type(operand, active)?.scalar() != Some(*payload) {
                return Err(invalid("Some requires a fixed-width integer operand"));
            }
            if payload.integer_bounds().is_none() {
                return Err(invalid("Some requires a fixed-width integer payload"));
            }
            Ok(BodyType::IntegerOption(*payload))
        }
        Expression::OptionNone { payload } => {
            if payload.integer_bounds().is_none() {
                return Err(invalid("None requires a fixed-width integer payload"));
            }
            Ok(BodyType::IntegerOption(*payload))
        }
    }
}

/// The word-cast width rule: equal-width casts keep their bits regardless of
/// signedness; a width change requires matching signedness.
fn check_word_cast(source: WordType, target: WordType) -> Result<()> {
    if source.width() != target.width() && source.signed() != target.signed() {
        return Err(invalid("width-changing word casts require matching signedness"));
    }
    Ok(())
}

/// Canonical decimal form of a U128 literal: the exact u128 value with no
/// leading zeros or sign.
fn validate_u128_literal(value: &str) -> Result<()> {
    let number = value
        .parse::<u128>()
        .map_err(|_| invalid("invalid u128 literal"))?;
    if number.to_string() != value {
        return Err(invalid("noncanonical u128 literal"));
    }
    Ok(())
}

fn validate_block(items: &[Statement], active: &mut BTreeMap<u32, BodyType>, next: &mut u32, result: BodyType) -> Result<bool> {
    let mut local = Vec::new();
    let mut returned = false;
    for item in items {
        if returned { return Err(invalid("statement after unconditional exit in scalar subset")); }
        match item {
            Statement::Let { id, ty, initializer } => {
                if expr_type(initializer, active)? != *ty || *id != next_id(next)? {
                    return Err(invalid("noncanonical or mistyped local binding"));
                }
                active.insert(*id, *ty);
                local.push(*id);
            }
            Statement::Block { statements } => returned = validate_block(statements, active, next, result)?,
            Statement::If { condition, then_branch, else_branch } => {
                if expr_type(condition, active)? != BodyType::boolean() {
                    return Err(invalid("if condition must be boolean"));
                }
                let then_returns = validate_block(then_branch, active, next, result)?;
                let else_returns = validate_block(else_branch, active, next, result)?;
                returned = then_returns && else_returns;
            }
            Statement::Fail { .. } => returned = true,
            Statement::Return { value } => {
                if expr_type(value, active)? != result { return Err(invalid("return type mismatch")); }
                returned = true;
            }
        }
    }
    for id in local { active.remove(&id); }
    Ok(returned)
}

impl ScalarBody {
    pub fn normalize(parameters: &[(String, BodyType)], result: BodyType, statements: &[AuthoredStatement]) -> Result<Self> {
        let mut next = 0;
        let mut names = BTreeMap::new();
        for (name, _) in parameters {
            if name.is_empty() || names.insert(name.clone(), next_id(&mut next)?).is_some() {
                return Err(invalid("empty or duplicate parameter name"));
            }
        }
        let statements = normalize_block(statements, &mut vec![names], &mut next)?;
        let body = Self { callable_form: ScalarCallableForm::Ordinary, parameters: parameters.iter().map(|(_, ty)| *ty).collect(), result, statements };
        body.validate()?;
        Ok(body)
    }

    /// Set the form supplied by the resolved source boundary, not by proof IR.
    pub fn with_callable_form(mut self, form: ScalarCallableForm) -> Result<Self> {
        self.callable_form = form;
        self.validate()?;
        Ok(self)
    }

    pub fn validate(&self) -> Result<()> {
        // The minimal integer-option form exists only as the result of the
        // checked F80-to-integer conversion; it is not a parameter type.
        if self.parameters.iter().any(|ty| matches!(ty, BodyType::IntegerOption(_))) {
            return Err(invalid("integer-option types are not admitted as parameters"));
        }
        if self.callable_form == ScalarCallableForm::OverflowOption {
            fn arithmetic_operand(expr: &Expression) -> bool {
                match expr {
                    Expression::I64 { .. } | Expression::Integer { .. } | Expression::Binding { .. } => true,
                    Expression::CheckedArithmetic { operator, left, right } =>
                        *operator != CheckedArithmetic::Divide && arithmetic_operand(left) && arithmetic_operand(right),
                    _ => false,
                }
            }
            if self.result.integer_bounds().is_none()
                || !matches!(self.statements.as_slice(), [Statement::Return { value }] if arithmetic_operand(value))
            {
                return Err(invalid("overflow-option requires one fixed-width integer arithmetic return"));
            }
        }
        let mut next = 0;
        let mut active = BTreeMap::new();
        for ty in &self.parameters { active.insert(next_id(&mut next)?, *ty); }
        if !validate_block(&self.statements, &mut active, &mut next, self.result)? {
            return Err(invalid("scalar body must exit on every path"));
        }
        Ok(())
    }

    /// Hash through the shared, strictly validated versioned identity path.
    pub fn body_hash(&self) -> Result<String> {
        let ast = AstEnvelope { encoding_version: AST_ENCODING_VERSION, body: self.clone() };
        crate::semantic_identity::body_hash(&serde_json::to_value(ast)?)
    }
}

/// Exact semantic reference, independent of selected provider version.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackageCall {
    pub package_slot: String,
    pub qualified_interface: String,
    pub required_interface_hash: String,
    pub required_contract_hash: String,
    pub function_signature_hash: String,
}
impl PackageCall {
    pub fn validate(&self) -> Result<()> {
        for hash in [&self.required_interface_hash, &self.required_contract_hash, &self.function_signature_hash] {
            crate::check_hash(hash)?;
        }
        let imports = [crate::unified_imports::Import {
            library: self.package_slot.clone(),
            kind: crate::unified_imports::ImportType::NativePackage,
            version: None,
        }];
        let candidates = [(self.package_slot.clone(), self.qualified_interface.clone())];
        crate::unified_imports::resolve_qualified_interface(&self.qualified_interface, &imports, &candidates)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn body(parameter: &str, local: &str) -> ScalarBody {
        ScalarBody::normalize(&[(parameter.into(), BodyType::Scalar(ScalarType::I64))],
            BodyType::Scalar(ScalarType::I64), &[
            AuthoredStatement::Block(vec![AuthoredStatement::Let {
                name: local.into(), ty: BodyType::Scalar(ScalarType::I64),
                initializer: AuthoredExpression::Name(parameter.into()),
            }]),
            AuthoredStatement::Return(AuthoredExpression::Name(parameter.into())),
        ]).unwrap()
    }
    #[test]
    fn renames_and_shadowing_preserve_binding_identity() {
        assert_eq!(body("a", "a").body_hash().unwrap(), body("x", "y").body_hash().unwrap());
        let mut changed = body("a", "b");
        changed.statements[1] = Statement::Return { value: Expression::Binding { id: 1 } };
        assert!(changed.body_hash().is_err());
    }
    #[test]
    fn strict_nodes_and_types() {
        let mut value = serde_json::to_value(body("a", "b")).unwrap();
        value["statements"][1]["extra"] = serde_json::json!(true);
        assert!(serde_json::from_value::<ScalarBody>(value).is_err());
        let mut wrong = body("a", "b");
        wrong.result = BodyType::Scalar(ScalarType::Bool);
        assert!(wrong.validate().is_err());
    }
    #[test]
    fn distinct_bindings_are_not_collapsed() {
        let make = |name: &str| ScalarBody::normalize(
            &[("a".into(), BodyType::Scalar(ScalarType::I64)),
              ("b".into(), BodyType::Scalar(ScalarType::I64))],
            BodyType::Scalar(ScalarType::I64),
            &[AuthoredStatement::Return(AuthoredExpression::Name(name.into()))],
        ).unwrap().body_hash().unwrap();
        assert_ne!(make("a"), make("b"));
    }
}


/// Project the already-lowered scalar IR (server/scalar_source.rs) into the
/// experimental subset. The caller supplies resolved parameter/result types.
/// Calls without an explicitly resolved catalog are rejected.
pub fn project_scalar_ir(
    parameters: &[(String, ScalarType)],
    result: ScalarType,
    ir: &Value,
) -> Result<ScalarBody> {
    project_scalar_ir_with_calls(parameters, result, ir, &BTreeMap::new())
}

/// A resolved ordinary scalar call signature. This is a typed projection,
/// not a substitute for validating the actual immutable callee signature.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScalarCallSignature {
    pub parameters: Vec<ScalarType>,
    pub result: ScalarType,
}

/// Catalog entries must be supplied by an authorized resolver. Key by the
/// exact implementation AND required contract, never a spelling or alias.
pub type ScalarCallCatalog = BTreeMap<(String, String), ScalarCallSignature>;

/// Resolve an exact signature row using its owning manifest and recompute its
/// identity before projecting it. Do not accept caller-supplied scalar types.
pub fn scalar_signature_from_row(
    manifest: &crate::Manifest, hash: &str, signatures: &crate::Rows,
) -> Result<ScalarCallSignature> {
    crate::check_hash(hash)?;
    let row = signatures.get(hash).ok_or_else(|| invalid("missing exact signature row"))?;
    if row.as_object().map(|fields| fields.len()) != Some(2)
        || row["function_signature_hash"].as_str() != Some(hash)
    {
        return Err(invalid("signature row key or shape mismatch"));
    }
    let text = row["function_signature_content"].as_str()
        .ok_or_else(|| invalid("missing signature content"))?;
    let signature = crate::resolve_function_signature(manifest, hash, text)?.into_scalar()?;
    let params = signature.typed["params"].as_array()
        .ok_or_else(|| invalid("missing scalar parameters"))?;
    let parameters = params.iter().map(|param| {
        Ok(serde_json::from_value::<ScalarType>(param[1].clone())?)
    }).collect::<Result<Vec<_>>>()?;
    let result = serde_json::from_value::<ScalarType>(signature.typed["result"].clone())?;
    Ok(ScalarCallSignature { parameters, result })
}

/// Build a conservative direct-call catalog from immutable semantic FUNCTIONS
/// rows and their exact signature rows. Only an identical required/provided
/// contract is admitted here; other compatible contracts need a verified
/// compatibility receipt in the production graph. The input rows must be
/// caller-authorized, and the callback must check exact function-contract
/// admission in the owning graph, not merely hash syntax.
pub fn build_exact_scalar_call_catalog(
    manifest: &crate::Manifest,
    functions: &crate::Rows,
    signatures: &crate::Rows,
    pins: &[(String, String)],
    caller_scope: (&str, &str),
    mut admitted_contract: impl FnMut(&str) -> Result<()>,
) -> Result<ScalarCallCatalog> {
    if !crate::valid_binding_target(caller_scope.0, caller_scope.1) {
        return Err(invalid("invalid caller target scope"));
    }
    let mut catalog = BTreeMap::new();
    for (implementation, required) in pins {
        crate::check_hash(required)?;
        let row = functions.get(implementation).ok_or_else(|| invalid("missing exact implementation row"))?;
        let function = crate::semantic_identity::SemanticFunction::from_row(implementation, row)?;
        if function.provided_contract_hash != *required {
            return Err(invalid("nonidentical required contract needs verified compatibility"));
        }
        admitted_contract(required)?;
        if !crate::BUILD_TARGETS.iter().copied().filter(|target| crate::target_matches(caller_scope, *target))
            .all(|target| crate::target_matches((&function.arch, &function.os), target))
        {
            return Err(invalid("callee does not cover caller target scope"));
        }
        let signature = scalar_signature_from_row(manifest, &function.function_signature_hash, signatures)?;
        let envelope: AstEnvelope = serde_json::from_value(function.canonical_body.clone())?;
        envelope.validate()?;
        let body_parameters: Option<Vec<ScalarType>> =
            envelope.body.parameters.iter().map(|ty| ty.scalar()).collect();
        if envelope.body.callable_form != ScalarCallableForm::Ordinary
            || body_parameters.as_deref() != Some(signature.parameters.as_slice())
            || envelope.body.result.scalar() != Some(signature.result)
        {
            return Err(invalid("callee body does not match ordinary scalar signature"));
        }
        catalog.insert((implementation.clone(), required.clone()), signature);
    }
    Ok(catalog)
}

/// Exact required interface references, independent of provider selections.
/// All keys and signatures must originate in the authorized semantic resolver.
pub type ScalarPackageCallCatalog = BTreeMap<PackageCall, ScalarCallSignature>;

/// Build the caller's exact requirement catalog from retained, authorized
/// interface and signature rows. The interface identity uses the existing
/// server formula; no selected provider row or version enters the projection.
/// The callback must check ownership, visibility, and the semantic association
/// of the required signature and contract with this interface revision. The
/// historical interface row itself commits only to name and public contract.
/// This conservative path accepts only the interface's exact public contract.
pub fn build_exact_scalar_package_catalog(
    manifest: &crate::Manifest,
    imports: &[crate::unified_imports::Import],
    interfaces: &crate::Rows,
    signatures: &crate::Rows,
    requirements: &[PackageCall],
    mut admitted_requirement: impl FnMut(&PackageCall) -> Result<()>,
) -> Result<ScalarPackageCallCatalog> {
    crate::unified_imports::validate_imports(imports, false)?;
    let mut catalog = BTreeMap::new();
    for reference in requirements {
        reference.validate()?;
        if !imports.iter().any(|row| row.library == reference.package_slot
            && row.kind == crate::unified_imports::ImportType::NativePackage)
        {
            return Err(invalid("missing declared native package slot"));
        }
        let row = interfaces.get(&reference.required_interface_hash)
            .ok_or_else(|| invalid("missing exact required interface row"))?;
        if row.as_object().map(|fields| fields.len()) != Some(3)
            || row["interface_hash"].as_str() != Some(reference.required_interface_hash.as_str())
            || row["name"].as_str() != Some(reference.qualified_interface.as_str())
            || row["public_contract_hash"].as_str() != Some(reference.required_contract_hash.as_str())
        {
            return Err(invalid("required interface row does not match exact requirement"));
        }
        let computed = crate::content_hash("llmlang-server-interface-v1",
            &serde_json::json!({"name": reference.qualified_interface,
                "public_contract_hash": reference.required_contract_hash}))?;
        if computed != reference.required_interface_hash {
            return Err(invalid("required interface identity mismatch"));
        }
        let signature = scalar_signature_from_row(manifest, &reference.function_signature_hash, signatures)?;
        admitted_requirement(reference)?;
        catalog.insert(reference.clone(), signature);
    }
    // A qualified source spelling must identify exactly one retained requirement.
    // Reject ambiguity instead of selecting the newest revision or longest slot.
    for reference in catalog.keys() {
        resolve_scalar_package_call(&reference.qualified_interface, imports, &catalog)?;
    }
    Ok(catalog)
}

/// Resolve the authored spelling against declared native imports and authorized
/// interface requirements. Never select a provider or guess a requirement revision.
pub fn resolve_scalar_package_call<'a>(
    authored: &str,
    imports: &[crate::unified_imports::Import],
    packages: &'a ScalarPackageCallCatalog,
) -> Result<&'a PackageCall> {
    let candidates: Vec<_> = packages.keys().map(|reference| {
        reference.validate()?;
        Ok((reference.package_slot.clone(), reference.qualified_interface.clone()))
    }).collect::<Result<Vec<_>>>()?;
    let (slot, interface) = crate::unified_imports::resolve_qualified_interface(authored, imports, &candidates)?;
    let mut matches = packages.keys().filter(|reference|
        reference.package_slot == slot && reference.qualified_interface == interface);
    let reference = matches.next().ok_or_else(|| invalid("missing exact interface requirement"))?;
    if matches.next().is_some() {
        return Err(invalid("ambiguous exact interface requirement"));
    }
    Ok(reference)
}

/// Exact record revisions authorized for layout queries, keyed by the authored
/// record pin. Values originate in the authorized structure rows, never in
/// caller spellings.
pub type ScalarLayoutQueryCatalog = BTreeMap<String, ExactLayoutQuery>;

/// Build the exact layout-query catalog from authorized structure rows,
/// mirroring the historical `size_type_hash` resolution: every queried record
/// pin must resolve to a C record declaration whose row commits to an exact
/// record-revision type hash. A missing row, a variant (non-C) declaration or
/// a missing or malformed type hash fails closed. The callback must establish
/// record-revision admission in its owning graph (identity re-derivation or
/// membership); hash syntax alone is not authorization.
pub fn build_exact_layout_query_catalog(
    structures: &crate::Rows,
    records: &[String],
    mut admitted_record: impl FnMut(&ExactLayoutQuery) -> Result<()>,
) -> Result<ScalarLayoutQueryCatalog> {
    let mut catalog = BTreeMap::new();
    for record in records {
        if !crate::structure::exact_digest(record) {
            return Err(invalid("invalid exact layout query record pin"));
        }
        let row = structures.get(record)
            .ok_or_else(|| invalid("missing exact structure row for layout query"))?;
        let declaration: crate::structure::Declaration =
            serde_json::from_value(row["canonical_declaration"].clone())?;
        if declaration.variants.is_some() {
            return Err(invalid("layout query requires a C record layout"));
        }
        let type_hash = row["type_hash"].as_str()
            .ok_or_else(|| invalid("missing exact record revision type hash"))?;
        crate::check_hash(type_hash)?;
        let reference = ExactLayoutQuery { kind: LayoutQueryKind::Size, type_hash: type_hash.into() };
        admitted_record(&reference)?;
        catalog.insert(record.clone(), reference);
    }
    Ok(catalog)
}

/// Project direct calls before proof lowering introduces temporary aliases.
/// Graph admission must independently verify each catalog entry against its
/// implementation, signature, required contract, target and visibility.
pub fn project_scalar_ir_with_calls(
    parameters: &[(String, ScalarType)],
    result: ScalarType,
    ir: &Value,
    calls: &ScalarCallCatalog,
) -> Result<ScalarBody> {
    project_scalar_ir_with_references(parameters, result, ir, calls, &BTreeMap::new(), &BTreeMap::new())
}

/// Project already-resolved package call objects, never provider-pinned proof IR.
/// The intermediate object has exactly package_call and arguments fields.
/// A source adapter must resolve qualified paths against the caller's imports
/// and authorized interface catalog before constructing these objects.
pub fn project_scalar_ir_with_references(
    parameters: &[(String, ScalarType)],
    result: ScalarType,
    ir: &Value,
    calls: &ScalarCallCatalog,
    packages: &ScalarPackageCallCatalog,
    layouts: &ScalarLayoutQueryCatalog,
) -> Result<ScalarBody> {
    let mut types = BTreeMap::new();
    for (name, ty) in parameters {
        if types.insert(name.clone(), *ty).is_some() {
            return Err(invalid("duplicate parameter"));
        }
    }
    fn expr(value: &Value, types: &BTreeMap<String, ScalarType>, calls: &ScalarCallCatalog, packages: &ScalarPackageCallCatalog, layouts: &ScalarLayoutQueryCatalog) -> Result<(AuthoredExpression, ScalarType)> {
        if let Some(fields) = value.as_object() {
            if let Some(record) = fields.get("exact_layout_size") {
                // The frontend object carries only the authored record pin;
                // the exact revision reference comes from the authorized
                // resolver, never from the spelling.
                if fields.len() != 1 {
                    return Err(invalid("unexpected layout query fields"));
                }
                let pin = record.as_str()
                    .ok_or_else(|| invalid("invalid exact layout query record pin"))?;
                let reference = layouts.get(pin)
                    .ok_or_else(|| invalid("unresolved exact layout query record"))?;
                return Ok((AuthoredExpression::LayoutQuery { reference: reference.clone() }, ScalarType::U64));
            }
            if let Some(required) = fields.get("package_call") {
                if fields.len() != 2 || !fields.contains_key("arguments") {
                    return Err(invalid("unexpected package call fields"));
                }
                let reference: PackageCall = serde_json::from_value(required.clone())?;
                reference.validate()?;
                let signature = packages.get(&reference)
                    .ok_or_else(|| invalid("unresolved exact package interface requirement"))?;
                let args = value["arguments"].as_array().ok_or_else(|| invalid("missing package call arguments"))?;
                if args.len() != signature.parameters.len() {
                    return Err(invalid("package call argument count mismatch"));
                }
                let mut arguments = Vec::new();
                for (arg, expected) in args.iter().zip(&signature.parameters) {
                    let (arg, actual) = expr(arg, types, calls, packages, layouts)?;
                    if actual != *expected { return Err(invalid("package call argument type mismatch")); }
                    arguments.push(arg);
                }
                return Ok((AuthoredExpression::PackageCall {
                    reference, signature: signature.clone(), arguments,
                }, signature.result));
            }
            if fields.len() != 3 {
                return Err(invalid("unexpected direct call fields"));
            }
            let reference = DirectCall {
                impl_hash: value["callee_impl_hash"].as_str().ok_or_else(|| invalid("missing exact implementation"))?.into(),
                required_contract_hash: value["required_contract_hash"].as_str().ok_or_else(|| invalid("missing required contract"))?.into(),
            };
            reference.validate()?;
            let signature = calls.get(&(reference.impl_hash.clone(), reference.required_contract_hash.clone()))
                .ok_or_else(|| invalid("unresolved exact scalar call"))?;
            let args = value["arguments"].as_array().ok_or_else(|| invalid("missing call arguments"))?;
            if args.len() != signature.parameters.len() {
                return Err(invalid("direct call argument count mismatch"));
            }
            let mut arguments = Vec::new();
            for (arg, expected) in args.iter().zip(&signature.parameters) {
                let (arg, actual) = expr(arg, types, calls, packages, layouts)?;
                if actual != *expected { return Err(invalid("direct call argument type mismatch")); }
                arguments.push(arg);
            }
            return Ok((AuthoredExpression::DirectCall {
                reference, signature: signature.clone(), arguments,
            }, signature.result));
        }
        match value.as_array().map(Vec::as_slice) {
            Some([tag, value]) if tag == "bool" => Ok((
                AuthoredExpression::Bool(value.as_bool().ok_or_else(|| invalid("invalid boolean"))?),
                ScalarType::Bool,
            )),
            Some([tag, value]) if tag == "i64" => Ok((
                AuthoredExpression::I64(value.as_i64().ok_or_else(|| invalid("invalid i64"))?),
                ScalarType::I64,
            )),
            Some([tag, value]) if ScalarType::from_integer_tag(tag).is_some() => {
                let ty = ScalarType::from_integer_tag(tag).unwrap();
                let value = if let Some(number) = value.as_i64() {
                    number.to_string()
                } else if let Some(number) = value.as_u64() {
                    number.to_string()
                } else {
                    return Err(invalid("expected exact integer IR literal"));
                };
                ty.validate_integer(&value)?;
                Ok((AuthoredExpression::Integer { ty, value }, ty))
            }
            Some([tag, value]) if tag == "var" => {
                let name = value.as_str().ok_or_else(|| invalid("invalid local reference"))?;
                Ok((AuthoredExpression::Name(name.into()), *types.get(name)
                    .ok_or_else(|| invalid("unresolved local reference"))?))
            }
            Some([tag, target, mode, line, column, operand]) if tag == "integer_conversion" => {
                if !line.as_u64().is_some_and(|n| n > 0) || !column.as_u64().is_some_and(|n| n > 0) {
                    return Err(invalid("invalid integer conversion diagnostic coordinates"));
                }
                let target = ScalarType::from_integer_tag(target)
                    .ok_or_else(|| invalid("invalid integer conversion target"))?;
                let mode = ConversionMode::from_ir(mode)?;
                let (operand, source) = expr(operand, types, calls, packages, layouts)?;
                conversion_type(source, target)?;
                Ok((AuthoredExpression::IntegerConversion {
                    source, target, mode, operand: Box::new(operand),
                }, target))
            }
            Some([tag, operator, left, right]) if tag == "bin" => {
                let (left, left_type) = expr(left, types, calls, packages, layouts)?;
                let (right, right_type) = expr(right, types, calls, packages, layouts)?;
                if let Some(operator) = CheckedArithmetic::from_ir(operator) {
                    let result = operator.result_type(left_type, right_type)?;
                    return Ok((AuthoredExpression::CheckedArithmetic {
                        operator, left: Box::new(left), right: Box::new(right),
                    }, result));
                }
                let operator = Comparison::from_ir(operator)?;
                let result = operator.result_type(left_type, right_type)?;
                Ok((AuthoredExpression::Compare {
                    operator,
                    left: Box::new(left),
                    right: Box::new(right),
                }, result))
            }
            _ => Err(invalid("unsupported scalar IR expression for experimental AST")),
        }
    }
    fn block(
        ir: &Value,
        mut types: BTreeMap<String, ScalarType>,
        calls: &ScalarCallCatalog,
        packages: &ScalarPackageCallCatalog,
        layouts: &ScalarLayoutQueryCatalog,
    ) -> Result<Vec<AuthoredStatement>> {
        let items = ir.as_array().ok_or_else(|| invalid("expected scalar IR statements"))?;
        let mut authored = Vec::with_capacity(items.len());
        for item in items {
            authored.push(match item.as_array().map(Vec::as_slice) {
                Some([tag, name, value]) if tag == "let" => {
                    let name = name.as_str().ok_or_else(|| invalid("invalid local name"))?;
                    let (initializer, ty) = expr(value, &types, calls, packages, layouts)?;
                    types.insert(name.into(), ty);
                    AuthoredStatement::Let { name: name.into(), ty: BodyType::Scalar(ty), initializer }
                }
                Some([tag, value]) if tag == "return" => {
                    AuthoredStatement::Return(expr(value, &types, calls, packages, layouts)?.0)
                }
                Some([tag, error]) if tag == "fail" => AuthoredStatement::Fail(ScalarError::from_ir(error)?),
                Some([tag, condition, then_branch, else_branch]) if tag == "if" => {
                    AuthoredStatement::If {
                        condition: expr(condition, &types, calls, packages, layouts)?.0,
                        then_branch: block(then_branch, types.clone(), calls, packages, layouts)?,
                        else_branch: block(else_branch, types.clone(), calls, packages, layouts)?,
                    }
                }
                _ => return Err(invalid("unsupported scalar IR statement for experimental AST")),
            });
        }
        Ok(authored)
    }
    let authored = block(ir, types, calls, packages, layouts)?;
    let typed = parameters.iter().map(|(name, ty)| (name.clone(), BodyType::Scalar(*ty)))
        .collect::<Vec<_>>();
    ScalarBody::normalize(&typed, BodyType::Scalar(result), &authored)
}

/// Project the checked floating-point proof IR (server/float_verification.rs
/// body shape: `[statements, tail expression]`) into the experimental AST
/// through the same authored-statement infrastructure as the scalar
/// projection. The admitted fragment covers float literals of all six
/// formats, same-format IEEE `+ - * /`, unary negation, IEEE comparisons,
/// short-circuit `&&`, `||`, `not` over booleans, float-to-float casts
/// (`float_cast`), bit reinterpretation (`bitcast`, `f80_words`), word casts
/// including the word-only U128 (`word_cast`, `u128` literals), and the
/// minimal integer-option forms (`some_integer`, `None`) of checked
/// F80-to-integer conversions. Guards and tail if-expressions desugar into
/// statement form with a return on every exit; no expression-if node exists.
/// Observe sites are diagnostic coordinates excluded from identity, exactly
/// like conversion coordinates. Calls (including the `libm::to_*_f80`
/// conversion forms), word shifts, primitives, discarded expressions,
/// nested expression-ifs and non-U128 integer literals are later increments
/// and fail closed here.
pub fn project_float_ir(
    parameters: &[(String, BodyType)],
    result: BodyType,
    ir: &Value,
) -> Result<ScalarBody> {
    let Some([statements, tail]) = ir.as_array().map(Vec::as_slice) else {
        return Err(invalid("expected float proof IR body shape"));
    };
    let mut types = BTreeMap::new();
    for (name, ty) in parameters {
        if types.insert(name.clone(), *ty).is_some() {
            return Err(invalid("duplicate parameter"));
        }
    }
    let mut authored = float_statements(
        statements.as_array().ok_or_else(|| invalid("expected float proof IR statements"))?,
        &mut types,
        result,
    )?;
    authored.extend(float_tail(tail, &types, result)?);
    ScalarBody::normalize(parameters, result, &authored)
}

/// An expression whose type may still be open. Unprefixed decimal literals
/// infer their float format from the other operand, a negation context, an
/// annotation or the body result, mirroring the proof fragment's requirement
/// that every literal become typed before use. The `None` form of the
/// minimal integer-option result infers its payload from the same contexts.
enum FloatDraft {
    Typed(AuthoredExpression, BodyType),
    Inferred(String),
    NoneValue,
}

fn float_literal(ty: FloatType, digits: &str) -> AuthoredExpression {
    AuthoredExpression::FloatLiteral { ty, value: digits.to_owned() }
}

/// Settle one draft against its context type. Unsuffixed float literals need
/// a float context; `None` needs an integer-option context.
fn resolve_float(
    draft: FloatDraft,
    expected: Option<BodyType>,
    what: &str,
) -> Result<(AuthoredExpression, BodyType)> {
    match draft {
        FloatDraft::Typed(expr, ty) => Ok((expr, ty)),
        FloatDraft::Inferred(value) => match expected.and_then(BodyType::float) {
            Some(ty) => Ok((float_literal(ty, &value), BodyType::Float(ty))),
            None => Err(invalid(
                "unsuffixed float literal needs an annotation, an operand or a typed result",
            )),
        },
        FloatDraft::NoneValue => match expected {
            Some(BodyType::IntegerOption(payload)) => {
                Ok((AuthoredExpression::OptionNone { payload }, BodyType::IntegerOption(payload)))
            }
            _ => Err(invalid(format!("{what}: None requires an integer-option context"))),
        },
    }
}

/// Settle the operand formats of one binary float operation: one unsuffixed
/// literal inherits the other operand's format; two unsuffixed literals need
/// an expected format from an annotation or the body result. Options and
/// word-only values are not float operands and fail closed.
fn settle_float_pair(
    left: FloatDraft,
    right: FloatDraft,
    expected: Option<FloatType>,
) -> Result<(AuthoredExpression, FloatType, AuthoredExpression, FloatType)> {
    match (left, right) {
        (FloatDraft::NoneValue, _) | (_, FloatDraft::NoneValue) => {
            Err(invalid("float operations require float operands"))
        }
        (FloatDraft::Inferred(left_value), FloatDraft::Inferred(right_value)) => {
            let ty = expected
                .ok_or_else(|| invalid("two unsuffixed float literals have no inferred format"))?;
            Ok((float_literal(ty, &left_value), ty, float_literal(ty, &right_value), ty))
        }
        (FloatDraft::Inferred(left_value), FloatDraft::Typed(right, ty)) => {
            let ty = ty.float().ok_or_else(|| invalid("float operations require float operands"))?;
            Ok((float_literal(ty, &left_value), ty, right, ty))
        }
        (FloatDraft::Typed(left, ty), FloatDraft::Inferred(right_value)) => {
            let ty = ty.float().ok_or_else(|| invalid("float operations require float operands"))?;
            Ok((left, ty, float_literal(ty, &right_value), ty))
        }
        (FloatDraft::Typed(left, left_type), FloatDraft::Typed(right, right_type)) => {
            let left_ty = left_type.float().ok_or_else(|| invalid("float operations require float operands"))?;
            let right_ty = right_type.float().ok_or_else(|| invalid("float operations require float operands"))?;
            if left_ty != right_ty {
                return Err(invalid("float operations require matching formats"));
            }
            Ok((left, left_ty, right, right_ty))
        }
    }
}

fn float_bool_operand(value: &Value, types: &BTreeMap<String, BodyType>) -> Result<AuthoredExpression> {
    match float_expr(value, types, None)? {
        FloatDraft::Typed(expr, BodyType::Scalar(ScalarType::Bool)) => Ok(expr),
        _ => Err(invalid("logical operators require boolean operands")),
    }
}

fn float_condition(value: &Value, types: &BTreeMap<String, BodyType>) -> Result<AuthoredExpression> {
    match float_expr(value, types, None)? {
        FloatDraft::Typed(expr, BodyType::Scalar(ScalarType::Bool)) => Ok(expr),
        _ => Err(invalid("a float body condition must be boolean")),
    }
}

fn float_return(
    value: &Value,
    types: &BTreeMap<String, BodyType>,
    result: BodyType,
) -> Result<AuthoredExpression> {
    let draft = float_expr(value, types, Some(result))?;
    let (expr, actual) = resolve_float(draft, Some(result), "return")?;
    if actual != result {
        return Err(invalid("return type mismatch"));
    }
    Ok(expr)
}

fn validate_observe_site(site: &Value) -> Result<()> {
    let fields = site.as_object().ok_or_else(|| invalid("invalid observe site"))?;
    if fields.len() != 3
        || !fields["operation"].is_string()
        || !fields["line"].as_u64().is_some_and(|line| line > 0)
        || !fields["column"].as_u64().is_some_and(|column| column > 0)
    {
        return Err(invalid("invalid observe site coordinates"));
    }
    Ok(())
}

fn float_expr(
    value: &Value,
    types: &BTreeMap<String, BodyType>,
    expected: Option<BodyType>,
) -> Result<FloatDraft> {
    if value.is_object() {
        return Err(invalid(
            "calls and primitives are outside the admitted float fragment",
        ));
    }
    let unsupported = || {
        invalid(
            "expression outside the admitted float fragment (literals, same-format \
             arithmetic, comparisons, negation, short-circuit logic, conversions \
             and bit reinterpretation)",
        )
    };
    match value.as_array().map(Vec::as_slice) {
        Some([tag, kind, digits]) if tag == "float" => {
            let digits = digits.as_str().ok_or_else(|| invalid("invalid float literal spelling"))?;
            match kind.as_str() {
                Some("") => match expected.and_then(BodyType::float) {
                    Some(ty) => Ok(FloatDraft::Typed(float_literal(ty, digits), BodyType::Float(ty))),
                    None => Ok(FloatDraft::Inferred(digits.to_owned())),
                },
                Some(name) => {
                    let ty = FloatType::parse(name)
                        .ok_or_else(|| invalid("unsupported float literal format"))?;
                    Ok(FloatDraft::Typed(float_literal(ty, digits), BodyType::Float(ty)))
                }
                None => Err(unsupported()),
            }
        }
        Some([tag, value]) if tag == "bool" => Ok(FloatDraft::Typed(
            AuthoredExpression::Bool(value.as_bool().ok_or_else(|| invalid("invalid boolean"))?),
            BodyType::boolean(),
        )),
        Some([tag, name]) if tag == "name" && name.as_str() == Some("None") => {
            // The absent tag of the minimal integer-option form; its payload
            // comes from the surrounding annotation or body result.
            Ok(FloatDraft::NoneValue)
        }
        Some([tag, name]) if tag == "name" => {
            let name = name.as_str().ok_or_else(|| invalid("invalid local reference"))?;
            Ok(FloatDraft::Typed(
                AuthoredExpression::Name(name.to_owned()),
                *types.get(name).ok_or_else(|| invalid("unresolved local reference"))?,
            ))
        }
        Some([tag, kind, digits]) if tag == "integer" => {
            // Only the word-only U128 literal is admitted in float bodies;
            // other integer literals are a later increment and fail closed.
            let kind = kind.as_str().ok_or_else(unsupported)?;
            if kind != "U128" {
                return Err(invalid(
                    "integer literals in float bodies are outside the admitted fragment \
                     (the word-only U128 literal is admitted)",
                ));
            }
            let digits = digits.as_str().ok_or_else(|| invalid("invalid u128 literal spelling"))?;
            validate_u128_literal(digits)?;
            Ok(FloatDraft::Typed(
                AuthoredExpression::U128 { value: digits.to_owned() },
                BodyType::U128,
            ))
        }
        Some([tag, target, operand]) if tag == "float_cast" => {
            let target = FloatType::parse(target.as_str().ok_or_else(|| invalid("invalid float cast target"))?)
                .ok_or_else(|| invalid("unsupported float cast target"))?;
            let (operand, source) = resolve_float(float_expr(operand, types, None)?, None, "float cast")?;
            let source = source
                .float()
                .ok_or_else(|| invalid("float cast requires a float operand"))?;
            if source == target {
                return Err(invalid("float cast requires distinct source and target formats"));
            }
            Ok(FloatDraft::Typed(
                AuthoredExpression::FloatCast {
                    source,
                    target,
                    operand: Box::new(operand),
                },
                BodyType::Float(target),
            ))
        }
        Some([tag, target, operand]) if tag == "word_cast" => {
            let target = WordType::from_annotation(
                target.as_str().ok_or_else(|| invalid("invalid word cast target"))?,
            )
            .ok_or_else(|| invalid("unsupported word cast target"))?;
            let (operand, source) = resolve_float(float_expr(operand, types, None)?, None, "word cast")?;
            let source = source
                .word()
                .ok_or_else(|| invalid("word cast requires an integer word operand"))?;
            check_word_cast(source, target)?;
            Ok(FloatDraft::Typed(
                AuthoredExpression::WordCast {
                    source,
                    target,
                    operand: Box::new(operand),
                },
                target.body_type(),
            ))
        }
        Some([tag, source, target, operand]) if tag == "bitcast" => {
            let source = source.as_str().ok_or_else(|| invalid("invalid bitcast source"))?;
            let target = target.as_str().ok_or_else(|| invalid("invalid bitcast target"))?;
            let node = match (FloatType::parse(source), FloatType::parse(target)) {
                (Some(ty), None) => {
                    // to_bits: the target must be the format's exact word.
                    let word = bit_word(ty)
                        .ok_or_else(|| invalid("F80 has no single-word bit form; use the F80 word operations"))?;
                    if word_type_annotation(word) != Some(target) {
                        return Err(invalid("bitcast word does not match the float format"));
                    }
                    AuthoredExpression::FloatToBits {
                        ty,
                        operand: Box::new(float_typed_operand(operand, types, BodyType::Float(ty), "bitcast")?),
                    }
                }
                (None, Some(ty)) => {
                    // from_bits: the source must be the format's exact word.
                    let word = bit_word(ty)
                        .ok_or_else(|| invalid("F80 has no single-word bit form; use the F80 word operations"))?;
                    if word_type_annotation(word) != Some(source) {
                        return Err(invalid("bitcast word does not match the float format"));
                    }
                    AuthoredExpression::FloatFromBits {
                        ty,
                        operand: Box::new(float_typed_operand(
                            operand,
                            types,
                            BodyType::Scalar(word),
                            "bitcast",
                        )?),
                    }
                }
                _ => return Err(invalid("unsupported bitcast pair")),
            };
            let ty = match &node {
                AuthoredExpression::FloatToBits { ty, .. } => {
                    BodyType::Scalar(bit_word(*ty).ok_or_else(|| invalid("F80 has no single-word bit form"))?)
                }
                AuthoredExpression::FloatFromBits { ty, .. } => BodyType::Float(*ty),
                _ => unreachable!("bitcast node kinds"),
            };
            Ok(FloatDraft::Typed(node, ty))
        }
        Some([tag, name, args]) if tag == "f80_words" => {
            let name = name.as_str().ok_or_else(|| invalid("invalid F80 word operation"))?;
            let operands = args
                .as_array()
                .ok_or_else(|| invalid("invalid F80 word operation arguments"))?;
            let node = match name {
                "f80::from_words" => {
                    if operands.len() != 2 {
                        return Err(invalid("wrong F80 word operation arity"));
                    }
                    let sign_exponent = float_typed_operand(
                        &operands[0],
                        types,
                        BodyType::Scalar(ScalarType::U16),
                        "f80::from_words",
                    )?;
                    let significand = float_typed_operand(
                        &operands[1],
                        types,
                        BodyType::Scalar(ScalarType::U64),
                        "f80::from_words",
                    )?;
                    AuthoredExpression::F80FromWords {
                        sign_exponent: Box::new(sign_exponent),
                        significand: Box::new(significand),
                    }
                }
                "f80::sign_exponent" => {
                    if operands.len() != 1 {
                        return Err(invalid("wrong F80 word operation arity"));
                    }
                    let operand = float_typed_operand(
                        &operands[0],
                        types,
                        BodyType::Float(FloatType::F80),
                        "f80::sign_exponent",
                    )?;
                    AuthoredExpression::F80SignExponent {
                        operand: Box::new(operand),
                    }
                }
                "f80::significand" => {
                    if operands.len() != 1 {
                        return Err(invalid("wrong F80 word operation arity"));
                    }
                    let operand = float_typed_operand(
                        &operands[0],
                        types,
                        BodyType::Float(FloatType::F80),
                        "f80::significand",
                    )?;
                    AuthoredExpression::F80Significand {
                        operand: Box::new(operand),
                    }
                }
                _ => return Err(invalid("unknown F80 word operation")),
            };
            let ty = match &node {
                AuthoredExpression::F80FromWords { .. } => BodyType::Float(FloatType::F80),
                AuthoredExpression::F80SignExponent { .. } => BodyType::Scalar(ScalarType::U16),
                AuthoredExpression::F80Significand { .. } => BodyType::Scalar(ScalarType::U64),
                _ => unreachable!("F80 word node kinds"),
            };
            Ok(FloatDraft::Typed(node, ty))
        }
        Some([tag, operand]) if tag == "some_integer" => {
            let (operand, payload) = resolve_float(float_expr(operand, types, None)?, None, "Some")?;
            let payload = payload
                .scalar()
                .ok_or_else(|| invalid("Some requires a fixed-width integer operand"))?;
            Ok(FloatDraft::Typed(
                AuthoredExpression::SomeInteger {
                    payload,
                    operand: Box::new(operand),
                },
                BodyType::IntegerOption(payload),
            ))
        }
        Some([tag, operator, left, right]) if tag == "binary" => {
            let operator = operator.as_str().ok_or_else(unsupported)?;
            match operator {
                "and" | "or" => {
                    let left = float_bool_operand(left, types)?;
                    let right = float_bool_operand(right, types)?;
                    let expr = if operator == "and" {
                        AuthoredExpression::LogicalAnd {
                            left: Box::new(left), right: Box::new(right),
                        }
                    } else {
                        AuthoredExpression::LogicalOr {
                            left: Box::new(left), right: Box::new(right),
                        }
                    };
                    Ok(FloatDraft::Typed(expr, BodyType::boolean()))
                }
                "+" | "-" | "*" | "/" | "==" | "!=" | "<" | "<=" | ">" | ">=" => {
                    let left = float_expr(left, types, None)?;
                    let right = float_expr(right, types, None)?;
                    let (left, left_type, right, _) = settle_float_pair(left, right, expected.and_then(BodyType::float))?;
                    if let Some(operator) = FloatOperator::from_symbol(operator) {
                        return Ok(FloatDraft::Typed(AuthoredExpression::FloatArithmetic {
                            operator,
                            left: Box::new(left), right: Box::new(right),
                        }, BodyType::Float(left_type)));
                    }
                    let operator = Comparison::from_symbol(operator)?;
                    Ok(FloatDraft::Typed(AuthoredExpression::FloatCompare {
                        operator,
                        left: Box::new(left), right: Box::new(right),
                    }, BodyType::boolean()))
                }
                _ => Err(unsupported()),
            }
        }
        Some([tag, operand]) if tag == "negate" => {
            let draft = float_expr(operand, types, expected)?;
            let (operand, ty) = resolve_float(draft, expected, "negation")?;
            let ty = ty
                .float()
                .ok_or_else(|| invalid("negation requires float operands"))?;
            Ok(FloatDraft::Typed(
                AuthoredExpression::FloatNegate { operand: Box::new(operand) },
                BodyType::Float(ty),
            ))
        }
        Some([tag, operand]) if tag == "not" => {
            let operand = float_bool_operand(operand, types)?;
            Ok(FloatDraft::Typed(
                AuthoredExpression::LogicalNot { operand: Box::new(operand) },
                BodyType::boolean(),
            ))
        }
        Some([tag, site, inner]) if tag == "observe" => {
            // Observe sites carry diagnostic operator and source coordinates
            // only; they never enter identity, like conversion coordinates.
            validate_observe_site(site)?;
            float_expr(inner, types, expected)
        }
        _ => Err(unsupported()),
    }
}

/// Resolve an already-typed operand and require its exact body type. Bit
/// operations carry no inference context of their own.
fn float_typed_operand(
    value: &Value,
    types: &BTreeMap<String, BodyType>,
    expected: BodyType,
    what: &str,
) -> Result<AuthoredExpression> {
    let (operand, actual) = resolve_float(float_expr(value, types, None)?, None, what)?;
    if actual != expected {
        return Err(invalid(format!("{what} operand type mismatch")));
    }
    Ok(operand)
}

/// The lowercase annotation of a bit word, used to check bitcast pairs.
fn word_type_annotation(word: ScalarType) -> Option<&'static str> {
    match word {
        ScalarType::U8 => Some("U8"),
        ScalarType::U16 => Some("U16"),
        ScalarType::U32 => Some("U32"),
        ScalarType::U64 => Some("U64"),
        _ => None,
    }
}

fn float_statements(
    items: &[Value],
    types: &mut BTreeMap<String, BodyType>,
    result: BodyType,
) -> Result<Vec<AuthoredStatement>> {
    let mut authored = Vec::with_capacity(items.len());
    for item in items {
        match item.as_array().map(Vec::as_slice) {
            Some([tag, name, annotation, initializer]) if tag == "let" => {
                let name = name.as_str().ok_or_else(|| invalid("invalid local name"))?;
                let annotation = match annotation.as_str() {
                    Some(name) => Some(BodyType::from_annotation(name)
                        .ok_or_else(|| invalid("unsupported float body type annotation"))?),
                    None if annotation.is_null() => None,
                    None => return Err(invalid("invalid float body type annotation")),
                };
                let draft = float_expr(initializer, types, annotation)?;
                let (initializer, actual) = match draft {
                    FloatDraft::Typed(initializer, ty) => (initializer, ty),
                    FloatDraft::Inferred(_) => {
                        return Err(invalid(format!(
                            "binding {name} needs a floating-point type annotation"
                        )));
                    }
                    FloatDraft::NoneValue => match annotation {
                        Some(BodyType::IntegerOption(payload)) => (
                            AuthoredExpression::OptionNone { payload },
                            BodyType::IntegerOption(payload),
                        ),
                        _ => {
                            return Err(invalid(format!(
                                "binding {name}: None requires an integer-option annotation"
                            )));
                        }
                    },
                };
                let ty = annotation.unwrap_or(actual);
                types.insert(name.to_owned(), ty);
                authored.push(AuthoredStatement::Let { name: name.to_owned(), ty, initializer });
            }
            Some([tag, condition, body]) if tag == "guard" => {
                // A guard desugars to an if statement with an empty else
                // branch: the taken branch exits, the remaining path falls
                // through to the following statements, and the all-path exit
                // check still covers the whole body.
                let condition = float_condition(condition, types)?;
                let Some([branch_statements, branch_value]) = body.as_array().map(Vec::as_slice)
                else {
                    return Err(invalid("invalid float guard body"));
                };
                let mut branch_types = types.clone();
                let mut then_branch = float_statements(
                    branch_statements.as_array()
                        .ok_or_else(|| invalid("invalid float guard body"))?,
                    &mut branch_types,
                    result,
                )?;                then_branch.push(AuthoredStatement::Return(float_return(branch_value, &branch_types, result)?));
                authored.push(AuthoredStatement::If { condition, then_branch, else_branch: Vec::new() });
            }
            _ => return Err(invalid("unsupported float proof IR statement")),
        }
    }
    Ok(authored)
}

fn float_tail(
    value: &Value,
    types: &BTreeMap<String, BodyType>,
    result: BodyType,
) -> Result<Vec<AuthoredStatement>> {
    let unsupported = || invalid("unsupported float proof IR tail");
    if value.is_object() {
        return Err(unsupported());
    }
    match value.as_array().map(Vec::as_slice) {
        // A tail if-expression desugars into statement form with a return on
        // every exit; nested else-if chains keep their order without any
        // expression-if node.
        Some([tag, condition, then_block, else_expr]) if tag == "if" => {
            let condition = float_condition(condition, types)?;
            let Some([tag, block_body]) = then_block.as_array().map(Vec::as_slice) else {
                return Err(unsupported());
            };
            if tag.as_str() != Some("block") {
                return Err(unsupported());
            }
            let Some([branch_statements, branch_tail]) = block_body.as_array().map(Vec::as_slice)
            else {
                return Err(unsupported());
            };
            let Some(branch_statements) = branch_statements.as_array() else {
                return Err(unsupported());
            };
            let mut branch_types = types.clone();
            let mut then_branch = float_statements(branch_statements, &mut branch_types, result)?;
            then_branch.extend(float_tail(branch_tail, &branch_types, result)?);
            let else_branch = float_tail(else_expr, types, result)?;
            Ok(vec![AuthoredStatement::If { condition, then_branch, else_branch }])
        }
        Some([tag, block_body]) if tag == "block" => {
            let Some([block_statements, block_tail]) = block_body.as_array().map(Vec::as_slice)
            else {
                return Err(unsupported());
            };
            let Some(block_statements) = block_statements.as_array() else {
                return Err(unsupported());
            };
            let mut block_types = types.clone();
            let mut block = float_statements(block_statements, &mut block_types, result)?;
            block.extend(float_tail(block_tail, &block_types, result)?);
            Ok(vec![AuthoredStatement::Block(block)])
        }
        _ => Ok(vec![AuthoredStatement::Return(float_return(value, types, result)?)]),
    }
}

#[cfg(test)]
mod scalar_projection_tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn scalar_ir_projection_rejects_unknown_semantics() {
        let a = project_scalar_ir(&[("a".into(), ScalarType::I64)], ScalarType::I64,
            &json!([["let","b",["var","a"]],["return",["var","b"]]])).unwrap();
        let b = project_scalar_ir(&[("x".into(), ScalarType::I64)], ScalarType::I64,
            &json!([["let","y",["var","x"]],["return",["var","y"]]])).unwrap();
        assert_eq!(a.body_hash().unwrap(), b.body_hash().unwrap());
        assert!(project_scalar_ir(&[], ScalarType::I64,
            &json!([["return",["bin","%",["i64",1],["i64",2]]]])).is_err());
    }

    #[test]
    fn exact_package_catalog_checks_retained_identity_and_ignores_provider_version() {
        use crate::unified_imports::{Import, ImportType};
        let manifest = crate::Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        let mut package = crate::Package::empty(manifest.clone());
        let signature_hash = package.stage_function_signature(&json!({
            "parameters":[{"name":"a","type":"I64"}],"result":"I64"
        })).unwrap();
        let name = "org.pkg.io.read";
        let contract = "cd".repeat(32);
        let interface_hash = crate::content_hash("llmlang-server-interface-v1",
            &json!({"name":name,"public_contract_hash":contract})).unwrap();
        let reference = PackageCall {
            package_slot: "org.pkg".into(), qualified_interface: name.into(),
            required_interface_hash: interface_hash.clone(), required_contract_hash: contract.clone(),
            function_signature_hash: signature_hash.clone(),
        };
        let interfaces = BTreeMap::from([(interface_hash.clone(), json!({
            "interface_hash":interface_hash,"name":name,"public_contract_hash":contract
        }))]);
        let imports = |version: &str| vec![Import {
            library: "org.pkg".into(), kind: ImportType::NativePackage, version: Some(version.into()),
        }];
        let signatures = &package.tables["function_signatures"];
        let requirements = [reference.clone()];
        let build = |version: &str| build_exact_scalar_package_catalog(
            &manifest, &imports(version), &interfaces, signatures, &requirements,
            |actual| if actual == &reference { Ok(()) } else { Err(invalid("unadmitted requirement")) });
        let a = build(&"01".repeat(32)).unwrap();
        let b = build(&"02".repeat(32)).unwrap();
        assert_eq!(a, b);
        assert_eq!(a[&reference], ScalarCallSignature { parameters: vec![ScalarType::I64], result: ScalarType::I64 });
        let valid_imports = imports(&"01".repeat(32));
        assert!(build_exact_scalar_package_catalog(&manifest, &[], &interfaces, signatures,
            &requirements, |_| Ok(())).is_err());
        assert!(build_exact_scalar_package_catalog(&manifest, &valid_imports, &interfaces, signatures,
            &requirements, |_| Err(invalid("unadmitted requirement"))).is_err());
        let mut bad = interfaces.clone();
        bad.get_mut(&interface_hash).unwrap()["name"] = json!("org.pkg.io.other");
        assert!(build_exact_scalar_package_catalog(&manifest, &valid_imports, &bad, signatures,
            &requirements, |_| Ok(())).is_err());
        let mut forged = reference.clone();
        forged.required_interface_hash = "ef".repeat(32);
        let mut row = interfaces[&interface_hash].clone();
        row["interface_hash"] = json!(forged.required_interface_hash);
        let forged_rows = BTreeMap::from([(forged.required_interface_hash.clone(), row)]);
        assert!(build_exact_scalar_package_catalog(&manifest, &valid_imports, &forged_rows, signatures,
            &[forged], |_| Ok(())).is_err());
        let mut bad_signatures = signatures.clone();
        bad_signatures.get_mut(&signature_hash).unwrap()["function_signature_content"] = json!("() -> Bool");
        assert!(build_exact_scalar_package_catalog(&manifest, &valid_imports, &interfaces, &bad_signatures,
            &requirements, |_| Ok(())).is_err());
    }

    #[test]
    fn exact_direct_catalog_rechecks_rows_signatures_contracts_and_scope() {
        let manifest = crate::Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        let mut package = crate::Package::empty(manifest.clone());
        let hash = package.stage_function_signature(&json!({
            "parameters":[{"name":"a","type":"I64"}],"result":"I64"
        })).unwrap();
        let body = project_scalar_ir(&[("a".into(), ScalarType::I64)], ScalarType::I64,
            &json!([["return",["var","a"]]])).unwrap();
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body }).unwrap();
        let contract = "cd".repeat(32);
        let function = crate::semantic_identity::SemanticFunction::new(&hash, ast, &contract, "x86_64", "linux").unwrap();
        let pins = vec![(function.impl_hash.clone(), contract.clone())];
        let rows = BTreeMap::from([(function.impl_hash.clone(), function.to_row().unwrap())]);
        let signatures = &package.tables["function_signatures"];
        let catalog = build_exact_scalar_call_catalog(&manifest, &rows, signatures, &pins,
            ("x86_64","linux"), |key| if key == contract { Ok(()) } else { Err(invalid("missing contract")) }).unwrap();
        assert_eq!(catalog[&pins[0]], ScalarCallSignature { parameters: vec![ScalarType::I64], result: ScalarType::I64 });
        assert!(build_exact_scalar_call_catalog(&manifest, &rows, signatures, &pins,
            ("",""), |_| Ok(())).is_err());
        assert!(build_exact_scalar_call_catalog(&manifest, &rows, signatures, &pins,
            ("x86_64","linux"), |_| Err(invalid("missing contract"))).is_err());
        let other = vec![(function.impl_hash.clone(), "ab".repeat(32))];
        assert!(build_exact_scalar_call_catalog(&manifest, &rows, signatures, &other,
            ("x86_64","linux"), |_| Ok(())).is_err());
        let mut bad = signatures.clone();
        bad.get_mut(&hash).unwrap()["function_signature_content"] = json!("() -> Bool");
        assert!(build_exact_scalar_call_catalog(&manifest, &rows, &bad, &pins,
            ("x86_64","linux"), |_| Ok(())).is_err());
        let mut bad = rows.clone();
        bad.get_mut(&function.impl_hash).unwrap()["body_hash"] = json!("ef".repeat(32));
        assert!(build_exact_scalar_call_catalog(&manifest, &bad, signatures, &pins,
            ("x86_64","linux"), |_| Ok(())).is_err());
    }

    #[test]
    fn package_requirement_resolution_rejects_ambiguous_revisions_and_slots() {
        use crate::unified_imports::{Import, ImportType};
        let reference = PackageCall {
            package_slot: "org.pkg".into(), qualified_interface: "org.pkg.io.read".into(),
            required_interface_hash: "ab".repeat(32), required_contract_hash: "cd".repeat(32),
            function_signature_hash: "ef".repeat(32),
        };
        let sig = ScalarCallSignature { parameters: vec![], result: ScalarType::I64 };
        let imports = |version: &str| vec![Import {
            library: "org.pkg".into(), kind: ImportType::NativePackage, version: Some(version.into()),
        }];
        let mut catalog = BTreeMap::from([(reference.clone(), sig.clone())]);
        for version in ["01".repeat(32), "02".repeat(32)] {
            for path in ["org.pkg::io::read", "org::pkg::io::read"] {
                assert_eq!(resolve_scalar_package_call(path, &imports(&version), &catalog).unwrap(), &reference);
            }
        }
        assert!(resolve_scalar_package_call("read", &imports(&"01".repeat(32)), &catalog).is_err());
        assert!(resolve_scalar_package_call("org.pkg.io.read", &[], &catalog).is_err());
        let mut revision = reference.clone();
        revision.required_interface_hash = "12".repeat(32);
        catalog.insert(revision.clone(), sig.clone());
        assert!(resolve_scalar_package_call("org.pkg.io.read", &imports(&"01".repeat(32)), &catalog).is_err());
        catalog.remove(&revision);
        let mut other = reference.clone();
        other.package_slot = "org".into();
        catalog.insert(other, sig);
        let mut both = imports(&"01".repeat(32));
        both.push(Import { library: "org".into(), kind: ImportType::NativePackage, version: None });
        assert!(resolve_scalar_package_call("org.pkg.io.read", &both, &catalog).is_err());
    }

    #[test]
    fn package_calls_preserve_exact_requirements_without_provider_identity() {
        let reference = PackageCall {
            package_slot: "org.pkg".into(),
            qualified_interface: "org.pkg.io.read".into(),
            required_interface_hash: "ab".repeat(32),
            required_contract_hash: "cd".repeat(32),
            function_signature_hash: "ef".repeat(32),
        };
        let signature = ScalarCallSignature {
            parameters: vec![ScalarType::I64, ScalarType::I64], result: ScalarType::I64,
        };
        let params = [("a".into(), ScalarType::I64), ("b".into(), ScalarType::I64)];
        let args = json!([["var","a"],["var","b"]]);
        let ir = |reference: &PackageCall, arguments: Value| json!([["return", {
            "package_call":reference, "arguments":arguments
        }]]);
        let original = ir(&reference, args.clone());
        let direct = BTreeMap::new();
        let packages = BTreeMap::from([(reference.clone(), signature.clone())]);
        let project = |value: &Value| project_scalar_ir_with_references(&params, ScalarType::I64, value, &direct, &packages, &BTreeMap::new());
        assert!(project_scalar_ir(&params, ScalarType::I64, &original).is_err());
        let body = project(&original).unwrap();
        assert_ne!(body.body_hash().unwrap(), project(&ir(&reference, json!([["var","b"],["var","a"]]))).unwrap().body_hash().unwrap());
        assert!(project(&ir(&reference, json!([["bool",true],["var","b"]]))).is_err());
        assert!(project(&ir(&reference, json!([["var","a"]]))).is_err());
        for field in ["required_interface_hash", "required_contract_hash", "function_signature_hash"] {
            let mut changed = serde_json::to_value(&reference).unwrap();
            changed[field] = json!("12".repeat(32));
            let changed: PackageCall = serde_json::from_value(changed).unwrap();
            let changed_ir = ir(&changed, args.clone());
            assert!(project(&changed_ir).is_err());
            let catalog = BTreeMap::from([(changed, signature.clone())]);
            let resolved = project_scalar_ir_with_references(&params, ScalarType::I64, &changed_ir, &direct, &catalog, &BTreeMap::new()).unwrap();
            assert_ne!(body.body_hash().unwrap(), resolved.body_hash().unwrap());
        }
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body }).unwrap();
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        for field in ["version", "snapshot_id", "selected_impl_hash"] {
            let mut bad = original.clone();
            bad[0][1]["package_call"][field] = json!("34".repeat(32));
            assert!(project(&bad).is_err());
            let mut bad = ast.clone();
            bad["body"]["statements"][0]["value"]["reference"][field] = json!("34".repeat(32));
            assert!(encode_body(&bad).is_err());
        }
    }

    #[test]
    fn direct_calls_require_exact_resolution_and_preserve_order() {
        let implementation = "ab".repeat(32);
        let contract = "cd".repeat(32);
        let other_contract = "ef".repeat(32);
        let signature = ScalarCallSignature { parameters: vec![ScalarType::I64, ScalarType::I64], result: ScalarType::I64 };
        let calls = BTreeMap::from([
            ((implementation.clone(), contract.clone()), signature.clone()),
            ((implementation.clone(), other_contract.clone()), signature),
        ]);
        let params = [("a".into(), ScalarType::I64), ("b".into(), ScalarType::I64)];
        let ir = |required: &str, args: Value| json!([["return", {
            "callee_impl_hash":implementation, "required_contract_hash":required, "arguments":args
        }]]);
        let args = json!([["var","a"],["var","b"]]);
        let original = ir(&contract, args.clone());
        assert!(project_scalar_ir(&params, ScalarType::I64, &original).is_err());
        let project = |value: &Value| project_scalar_ir_with_calls(&params, ScalarType::I64, value, &calls);
        let body = project(&original).unwrap();
        assert_ne!(body.body_hash().unwrap(), project(&ir(&contract, json!([["var","b"],["var","a"]]))).unwrap().body_hash().unwrap());
        assert_ne!(body.body_hash().unwrap(), project(&ir(&other_contract, args.clone())).unwrap().body_hash().unwrap());
        assert!(project(&ir(&"12".repeat(32), args)).is_err());
        assert!(project(&ir(&contract, json!([["bool",true],["var","b"]]))).is_err());
        assert!(project(&ir(&contract, json!([["var","a"]]))).is_err());
        let mut bad = original;
        bad[0][1]["alias"] = json!("replacement");
        assert!(project(&bad).is_err());
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body }).unwrap();
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        let mut bad = ast;
        bad["body"]["statements"][0]["value"]["signature"]["parameters"][0] = json!("bool");
        assert!(encode_body(&bad).is_err());
    }

    #[test]
    fn explicit_failures_preserve_error_identity_and_complete_control_flow() {
        let project = |ir: Value| project_scalar_ir(&[("flag".into(), ScalarType::Bool)], ScalarType::I64, &ir);
        let hashes: std::collections::BTreeSet<_> = ["ArithmeticOverflow", "DivisionByZero", "InvalidInput"].iter()
            .map(|error| project(json!([["fail", error]])).unwrap().body_hash().unwrap()).collect();
        assert_eq!(hashes.len(), 3);
        let body = project(json!([["if", ["var","flag"], [["fail","InvalidInput"]], [["return",["i64",1]]]]])).unwrap();
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body }).unwrap();
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        let mut bad = ast;
        bad["body"]["statements"][0]["then_branch"][0]["error"] = json!("Unknown");
        assert!(encode_body(&bad).is_err());
        assert!(project(json!([["fail","Unknown"]])).is_err());
        assert!(project(json!([["fail","InvalidInput"],["return",["i64",1]]])).is_err());
        assert!(project(json!([["if",["var","flag"],[["fail","InvalidInput"]],[]]])).is_err());
        assert!(project(json!([["if",["var","flag"],[["fail","InvalidInput"]],[["fail","DivisionByZero"]]]])).is_ok());
        assert!(project(json!([["fail","ArithmeticOverflow"]])).unwrap()
            .with_callable_form(ScalarCallableForm::OverflowOption).is_err());
    }

    #[test]
    fn callable_form_preserves_boundary_and_rejects_unsupported_option_bodies() {
        let parameters = [("a".into(), ScalarType::I64)];
        let ordinary = project_scalar_ir(&parameters, ScalarType::I64,
            &json!([["return", ["bin", "+", ["var", "a"], ["i64", 1]]]])).unwrap();
        let total = ordinary.clone().with_callable_form(ScalarCallableForm::Total).unwrap();
        let option = ordinary.clone().with_callable_form(ScalarCallableForm::OverflowOption).unwrap();
        let hashes: std::collections::BTreeSet<_> = [&ordinary, &total, &option].iter()
            .map(|body| body.body_hash().unwrap()).collect();
        assert_eq!(hashes.len(), 3);
        for body in [ordinary.clone(), total, option] {
            let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body }).unwrap();
            assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        }
        let mut ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: ordinary }).unwrap();
        assert!(ast["body"].get("callable_form").is_none());
        ast["body"]["callable_form"] = json!("ordinary");
        assert!(encode_body(&ast).is_err());
        ast["body"]["callable_form"] = json!("unsupported");
        assert!(encode_body(&ast).is_err());
        for ir in [
            json!([["return", ["bin", "/", ["var", "a"], ["i64", 1]]]]),
            json!([["let", "x", ["var", "a"]], ["return", ["var", "x"]]]),
            json!([["return", ["integer_conversion", "i64", "proof", 1, 1, ["var", "a"]]]]),
        ] {
            assert!(project_scalar_ir(&parameters, ScalarType::I64, &ir).unwrap()
                .with_callable_form(ScalarCallableForm::OverflowOption).is_err());
        }
        assert!(project_scalar_ir(&[], ScalarType::Bool, &json!([["return", ["bool", true]]])).unwrap()
            .with_callable_form(ScalarCallableForm::OverflowOption).is_err());
    }

    #[test]
    fn integer_conversion_hash_preserves_policy_and_types_not_coordinates() {
        let project = |mode: &str, line: u64, column: u64, source: Value| {
            project_scalar_ir(&[], ScalarType::U8, &json!([
                ["return", ["integer_conversion", "u8", mode, line, column, source]]
            ]))
        };
        let hashes: std::collections::BTreeSet<_> = ["proof", "runtime", "disable"].iter()
            .map(|mode| project(mode, 1, 1, json!(["i64", 256])).unwrap().body_hash().unwrap())
            .collect();
        assert_eq!(hashes.len(), 3);
        let body = project("proof", 1, 1, json!(["i64", 256])).unwrap();
        assert_eq!(body.body_hash().unwrap(),
            project("proof", 100, 25, json!(["i64", 256])).unwrap().body_hash().unwrap());
        assert_ne!(body.body_hash().unwrap(),
            project("proof", 1, 1, json!(["u64", 256])).unwrap().body_hash().unwrap());
        assert!(project("unknown", 1, 1, json!(["i64", 1])).is_err());
        assert!(project("proof", 0, 1, json!(["i64", 1])).is_err());
        assert!(project("proof", 1, 1, json!(["bool", true])).is_err());
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body }).unwrap();
        let bytes = encode_body(&ast).unwrap();
        assert_eq!(decode_body(&bytes).unwrap(), ast);
        for (field, value) in [("source", json!("u64")), ("target", json!("bool")),
            ("mode", json!("unknown")), ("line", json!(1))] {
            let mut bad = ast.clone();
            bad["body"]["statements"][0]["value"][field] = value;
            assert!(encode_body(&bad).is_err());
        }
    }

    #[test]
    fn fixed_width_integer_literals_are_exact_and_unique() {
        let cases = [
            ("i8", ScalarType::I8, json!(-128), json!(127), json!(128)),
            ("i16", ScalarType::I16, json!(-32768), json!(32767), json!(32768)),
            ("i32", ScalarType::I32, json!(i32::MIN), json!(i32::MAX), json!(2147483648_u64)),
            ("u8", ScalarType::U8, json!(0), json!(255), json!(256)),
            ("u16", ScalarType::U16, json!(0), json!(65535), json!(65536)),
            ("u32", ScalarType::U32, json!(0), json!(u32::MAX), json!(4294967296_u64)),
            ("u64", ScalarType::U64, json!(0), json!(u64::MAX), json!(-1)),
        ];
        for (tag, ty, low, high, invalid_value) in cases {
            let project = |value: Value| project_scalar_ir(&[], ty, &json!([["return", [tag, value]]]));
            let low_body = project(low.clone()).unwrap();
            let high_body = project(high.clone()).unwrap();
            assert_ne!(low_body.body_hash().unwrap(), high_body.body_hash().unwrap());
            assert!(project(invalid_value).is_err());
            assert!(project(json!(1.5)).is_err());
            assert!(project(json!("1")).is_err());
            let mut ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: high_body }).unwrap();
            let bytes = encode_body(&ast).unwrap();
            assert_eq!(decode_body(&bytes).unwrap(), ast);
            assert_eq!(ast["body"]["statements"][0]["value"]["value"], json!(high.to_string()));
            ast["body"]["statements"][0]["value"]["value"] = json!("01");
            assert!(encode_body(&ast).is_err());
        }
        for ty in [ScalarType::Bool, ScalarType::I64] {
            assert!(ty.validate_integer("1").is_err());
        }
        let max = project_scalar_ir(&[], ScalarType::U64,
            &json!([["return", ["u64", u64::MAX]]])).unwrap();
        let adjacent = project_scalar_ir(&[], ScalarType::U64,
            &json!([["return", ["u64", u64::MAX - 1]]])).unwrap();
        assert_ne!(max.body_hash().unwrap(), adjacent.body_hash().unwrap());
        assert!(project_scalar_ir(&[], ScalarType::U8,
            &json!([["return", ["bin", "+", ["u8", 1], ["u16", 1]]]])).is_err());
        assert!(project_scalar_ir(&[], ScalarType::U8,
            &json!([["return", ["bin", "+", ["u8", 1], ["u8", 2]]]])).is_ok());
    }

    #[test]
    fn checked_arithmetic_preserves_operator_order_and_nesting() {
        let project = |value: Value| project_scalar_ir(&[], ScalarType::I64,
            &json!([["return", value]]));
        let hash = |value| project(value).unwrap().body_hash().unwrap();
        let hashes: std::collections::BTreeSet<_> = ["+", "-", "*", "/"].iter()
            .map(|op| hash(json!(["bin", op, ["i64", 7], ["i64", 2]]))).collect();
        assert_eq!(hashes.len(), 4);
        assert_ne!(hash(json!(["bin", "-", ["i64", 7], ["i64", 2]])),
                   hash(json!(["bin", "-", ["i64", 2], ["i64", 7]])));
        assert_ne!(hash(json!(["bin", "+", ["bin", "+", ["i64", 1], ["i64", 2]], ["i64", 3]])),
                   hash(json!(["bin", "+", ["i64", 1], ["bin", "+", ["i64", 2], ["i64", 3]]])));
        assert!(project(json!(["bin", "+", ["bool", true], ["i64", 2]])).is_err());
        let body = project(json!(["bin", "/", ["i64", i64::MIN], ["i64", -1]])).unwrap();
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body }).unwrap();
        let bytes = encode_body(&ast).unwrap();
        assert_eq!(decode_body(&bytes).unwrap(), ast);
        let mut bad = ast;
        bad["body"]["statements"][0]["value"]["left"] = json!({"kind":"bool","value":true});
        assert!(encode_body(&bad).is_err());
    }

    #[test]
    fn scalar_branches_preserve_order_scope_and_return_paths() {
        let parameters = [("flag".into(), ScalarType::Bool), ("value".into(), ScalarType::I64)];
        let project = |ir: &serde_json::Value| project_scalar_ir(&parameters, ScalarType::I64, ir);
        let mut ir = json!([
            ["if", ["var", "flag"],
                [["let", "value", ["bool", false]], ["let", "only_then", ["i64", 1]],
                    ["return", ["var", "only_then"]]],
                [["return", ["var", "value"]]]]
        ]);
        let body = project(&ir).unwrap();
        let Statement::If { then_branch, else_branch, .. } = &body.statements[0] else {
            panic!("expected an if statement");
        };
        assert_eq!(
            then_branch[2],
            Statement::Return { value: Expression::Binding { id: 3 } },
        );
        assert_eq!(
            else_branch[0],
            Statement::Return { value: Expression::Binding { id: 1 } },
        );

        ir[0].as_array_mut().unwrap().swap(2, 3);
        assert_ne!(body.body_hash().unwrap(), project(&ir).unwrap().body_hash().unwrap());

        ir[0][2] = json!([["return", ["var", "only_then"]]]);
        assert!(project(&ir).is_err());

        ir[0][2] = json!([]);
        assert!(project(&ir).is_err());
        ir.as_array_mut().unwrap().push(json!(["return", ["var", "value"]]));
        assert!(project(&ir).is_ok());

        ir[0][1] = json!(["var", "value"]);
        assert!(project(&ir).is_err());
    }

    #[test]
    fn comparisons_check_operand_types_and_preserve_order() {
        let project = |operator, left: Value, right: Value| {
            project_scalar_ir(&[], ScalarType::Bool, &json!([
                ["return", ["bin", operator, left, right]],
            ]))
        };
        let smaller = json!(["i64", -1]);
        let larger = json!(["i64", 0]);
        let forward = project("<", smaller.clone(), larger.clone()).unwrap();
        let reversed = project("<", larger, smaller.clone()).unwrap();
        assert_ne!(forward.body_hash().unwrap(), reversed.body_hash().unwrap());
        assert!(project("<", json!(["bool", false]), json!(["bool", true])).is_err());
        assert!(project("==", smaller, json!(["bool", false])).is_err());
        assert!(project("==", json!(["bool", false]), json!(["bool", true])).is_ok());
    }

    #[test]
    fn exact_layout_queries_keep_revision_identity_without_numeric_size() {
        let pin = "ab".repeat(32);
        let query = |type_hash: String| ExactLayoutQuery { kind: LayoutQueryKind::Size, type_hash };
        let layouts = |reference: &ExactLayoutQuery| BTreeMap::from([(pin.clone(), reference.clone())]);
        let project = |result: ScalarType, reference: &ExactLayoutQuery| project_scalar_ir_with_references(
            &[], result, &json!([["return", {"exact_layout_size": &pin}]]),
            &BTreeMap::new(), &BTreeMap::new(), &layouts(reference),
        );
        // Different record revisions hash differently even at an equal numeric
        // size: the query result number never enters the canonical node.
        let first = project(ScalarType::U64, &query("11".repeat(32))).unwrap();
        let second = project(ScalarType::U64, &query("22".repeat(32))).unwrap();
        assert_ne!(first.body_hash().unwrap(), second.body_hash().unwrap());
        // Renaming bindings around the query does not change identity.
        let around = |parameter: &str, local: &str| project_scalar_ir_with_references(
            &[(parameter.into(), ScalarType::I64)], ScalarType::U64,
            &json!([["let", local, ["var", parameter]], ["return", {"exact_layout_size": &pin}]]),
            &BTreeMap::new(), &BTreeMap::new(), &layouts(&query("11".repeat(32))),
        ).unwrap();
        assert_eq!(around("value", "copy").body_hash().unwrap(), around("seed", "kept").body_hash().unwrap());
        // The query result is an exact unsigned size.
        assert!(project(ScalarType::U64, &query("11".repeat(32))).is_ok());
        assert!(project(ScalarType::I64, &query("11".repeat(32))).is_err());
        // An unresolvable record pin fails closed at projection.
        assert!(project_scalar_ir_with_references(
            &[], ScalarType::U64, &json!([["return", {"exact_layout_size": &pin}]]),
            &BTreeMap::new(), &BTreeMap::new(), &BTreeMap::new(),
        ).is_err());
        assert!(project_scalar_ir_with_references(
            &[], ScalarType::U64, &json!([["return", {"exact_layout_size": "short"}]]),
            &BTreeMap::new(), &BTreeMap::new(), &layouts(&query("11".repeat(32))),
        ).is_err());
        // Codec round-trip and strict validation of the exact reference.
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: first }).unwrap();
        assert_eq!(ast["body"]["statements"][0]["value"],
            json!({"kind":"layout_query","reference":{"kind":"size","type_hash":"11".repeat(32)}}));
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        for (field, value) in [("type_hash", json!("zz")), ("kind", json!("alignment")), ("extra", json!(1))] {
            let mut bad = ast.clone();
            bad["body"]["statements"][0]["value"]["reference"][field] = value;
            assert!(encode_body(&bad).is_err());
        }
    }

    #[test]
    fn exact_layout_query_catalog_resolves_authorized_rows_fail_closed() {
        let manifest = crate::Manifest {
            language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: crate::language_component_registry_digest(),
            dependencies: Default::default(),
        };
        let mut package = crate::Package::empty(manifest.clone());
        let wide = package.stage_structure(&serde_json::from_value(json!({
            "name": "records.Wide", "parents": [], "copy_policy": "forbidden",
            "fields": [{"name": "value", "type": "I64"}],
        })).unwrap()).unwrap();
        let split = package.stage_structure(&serde_json::from_value(json!({
            "name": "records.Split", "parents": [], "copy_policy": "forbidden",
            "fields": [{"name": "low", "type": "I32"}, {"name": "high", "type": "I32"}],
        })).unwrap()).unwrap();
        // Both revisions carry the same numeric size under distinct identities.
        let graph = crate::Graph::from_package(&package).unwrap();
        let structures = &package.tables["structures"];
        let wide_hash = structures[&wide]["type_hash"].as_str().unwrap().to_owned();
        let split_hash = structures[&split]["type_hash"].as_str().unwrap().to_owned();
        assert_ne!(wide_hash, split_hash);
        assert_eq!(graph.c_structure_layout(&wide_hash).unwrap().size, 8);
        assert_eq!(graph.c_structure_layout(&split_hash).unwrap().size, 8);
        let catalog = build_exact_layout_query_catalog(structures, &[wide.clone(), split.clone()],
            |_| Ok(())).unwrap();
        assert_eq!(catalog[&wide], ExactLayoutQuery { kind: LayoutQueryKind::Size, type_hash: wide_hash });
        assert_eq!(catalog[&split], ExactLayoutQuery { kind: LayoutQueryKind::Size, type_hash: split_hash });
        let mut enum_records = structures.clone();
        enum_records.insert("ff".repeat(32), json!({"type_hash": "aa".repeat(32),
            "canonical_declaration": {"name": "records.Choice", "parents": [], "copy_policy": "forbidden",
                "fields": [], "variants": [{"name": "Some", "payload": ["I64"]}]}}));
        for (rows, records) in [
            (structures.clone(), vec!["ee".repeat(32)]),
            (enum_records, vec!["ff".repeat(32)]),
            (structures.clone(), vec!["short".to_owned()]),
            (structures.clone(), vec!["12".repeat(32)]),
        ] {
            assert!(build_exact_layout_query_catalog(&rows, &records, |_| Ok(())).is_err(),
                "{records:?}");
        }
        let mut tampered = structures.clone();
        tampered.get_mut(&wide).unwrap()["type_hash"] = json!("zz".repeat(32));
        assert!(build_exact_layout_query_catalog(&tampered, &[wide.clone()], |_| Ok(())).is_err());
        assert!(build_exact_layout_query_catalog(structures, &[wide.clone()],
            |_| Err(invalid("unadmitted record revision"))).is_err());
    }
}


/// Strict version envelope for the currently supported subset. This is not
/// the production wire profile; unsupported versions and bodies fail closed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AstEnvelope {
    pub encoding_version: u32,
    pub body: ScalarBody,
}

impl AstEnvelope {
    pub fn validate(&self) -> Result<()> {
        check_encoding_version(self.encoding_version)?;
        self.body.validate()
    }

    /// Parse and validate a scalar envelope prior to canonical encoding.
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        let value: Self = serde_json::from_slice(bytes)?;
        value.validate()?;
        Ok(value)
    }
}

/// A direct implementation reference is never substituted by a name lookup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DirectCall {
    pub impl_hash: String,
    pub required_contract_hash: String,
}
impl DirectCall {
    pub fn validate(&self) -> Result<()> {
        crate::check_hash(&self.impl_hash)?;
        crate::check_hash(&self.required_contract_hash)
    }
}

#[cfg(test)]
mod reference_and_encoding_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn exact_reference_excludes_provider_selection() {
        let reference = PackageCall {
            package_slot: "org.pkg".into(),
            qualified_interface: "org.pkg.io.read".into(),
            required_interface_hash: "ab".repeat(32),
            required_contract_hash: "cd".repeat(32),
            function_signature_hash: "ef".repeat(32),
        };
        reference.validate().unwrap();
        let mut row = serde_json::to_value(&reference).unwrap();
        row["version"] = json!("01".repeat(32));
        assert!(serde_json::from_value::<PackageCall>(row).is_err());
        let mut bad = reference.clone();
        bad.qualified_interface = "other.io.read".into();
        assert!(bad.validate().is_err());
        let direct = DirectCall { impl_hash: "ab".repeat(32), required_contract_hash: "cd".repeat(32) };
        direct.validate().unwrap();
        let mut row = serde_json::to_value(&direct).unwrap();
        row["name"] = json!("replacement");
        assert!(serde_json::from_value::<DirectCall>(row).is_err());
    }

    #[test]
    fn envelope_rejects_unknown_versions_and_fields() {
        let body = ScalarBody::normalize(&[], BodyType::Scalar(ScalarType::Bool),
            &[AuthoredStatement::Return(AuthoredExpression::Bool(true))]).unwrap();
        let envelope = AstEnvelope { encoding_version: 1, body };
        let mut value = serde_json::to_value(&envelope).unwrap();
        assert_eq!(AstEnvelope::decode(&serde_json::to_vec(&value).unwrap()).unwrap(), envelope);
        value["encoding_version"] = json!(2);
        assert!(AstEnvelope::decode(&serde_json::to_vec(&value).unwrap()).is_err());
        value["encoding_version"] = json!(1);
        value["unknown"] = json!(true);
        assert!(AstEnvelope::decode(&serde_json::to_vec(&value).unwrap()).is_err());
    }

    #[test]
    fn body_codec_rejects_alternate_bytes_and_duplicate_keys() {
        let canonical = br#"{"body":{"parameters":[],"result":"bool","statements":[{"kind":"return","value":{"kind":"bool","value":true}}]},"encoding_version":1}"#;
        let ast = decode_body(canonical).unwrap();
        assert_eq!(encode_body(&ast).unwrap(), canonical);
        assert!(decode_body(&serde_json::to_vec_pretty(&ast).unwrap()).is_err());

        let mut duplicate = b"{\"encoding_version\":1,".to_vec();
        duplicate.extend_from_slice(&canonical[1..]);
        assert!(decode_body(&duplicate).is_err());
    }
}

#[cfg(test)]
mod float_ast_tests {
    use super::*;
    use serde_json::json;

    fn single_literal_body(ty: FloatType, suffix: &str, spelling: &str) -> Result<ScalarBody> {
        project_float_ir(
            &[],
            BodyType::Float(ty),
            &json!([[], ["float", suffix, spelling]]),
        )
    }

    fn literal_bits(ty: FloatType, suffix: &str, spelling: &str) -> FloatLiteralBits {
        let body = single_literal_body(ty, suffix, spelling).unwrap();
        let Statement::Return { value } = body.statements.first()
            .unwrap_or_else(|| panic!("expected a return statement")) else {
            panic!("expected a return statement");
        };
        let Expression::FloatLiteral { bits, .. } = value else {
            panic!("expected a float literal");
        };
        bits.clone()
    }

    #[test]
    fn float_literals_cover_all_six_formats_with_boundaries() {
        // Boundary expectations were verified with an independent Python
        // exact-arithmetic script (fractions.Fraction, nearest-even).
        assert_eq!(literal_bits(FloatType::F16, "", "65504"), FloatLiteralBits::U16(0x7bff));
        assert_eq!(literal_bits(FloatType::F16, "", "65519"), FloatLiteralBits::U16(0x7bff));
        assert_eq!(literal_bits(FloatType::F16, "", "65520"), FloatLiteralBits::U16(0x7c00));
        assert_eq!(literal_bits(FloatType::F16, "", "0.000000059604644775390625"),
            FloatLiteralBits::U16(1));
        assert_eq!(literal_bits(FloatType::F32, "F32", "1e39"), FloatLiteralBits::U32(0x7f80_0000));
        assert_eq!(literal_bits(FloatType::F64, "F64", "5e-324"), FloatLiteralBits::U64(1));
        assert_eq!(literal_bits(FloatType::F64, "F64", "1e309"),
            FloatLiteralBits::U64(0x7ff0_0000_0000_0000));
        assert_eq!(literal_bits(FloatType::F8E4M3FN, "", "464"), FloatLiteralBits::U8(0x7e));
        assert_eq!(literal_bits(FloatType::F8E4M3FN, "", "465"), FloatLiteralBits::U8(0x7f));
        assert_eq!(literal_bits(FloatType::F8E4M3FN, "", "448"), FloatLiteralBits::U8(0x7e));
        assert_eq!(literal_bits(FloatType::F8E4M3FN, "", "0.001953125"), FloatLiteralBits::U8(1));
        assert_eq!(literal_bits(FloatType::F8E5M2, "", "57344"), FloatLiteralBits::U8(0x7b));
        assert_eq!(literal_bits(FloatType::F8E5M2, "", "61440"), FloatLiteralBits::U8(0x7c));
        assert_eq!(literal_bits(FloatType::F8E5M2, "", "0.0000152587890625"), FloatLiteralBits::U8(1));
        assert_eq!(
            literal_bits(FloatType::F80, "F80", "5e-4932"),
            FloatLiteralBits::F80 { sign_exponent: 1, significand: 13_716_670_257_054_136_241 }
        );
        assert_eq!(
            literal_bits(FloatType::F80, "F80", "2e-4951"),
            FloatLiteralBits::F80 { sign_exponent: 0, significand: 1 }
        );
        assert_eq!(
            literal_bits(FloatType::F80, "F80", "0"),
            FloatLiteralBits::F80 { sign_exponent: 0, significand: 0 }
        );
        assert!(single_literal_body(FloatType::F80, "F80", "2e4932").is_err());
        // The E4M3FN overflow NaN payload is the only NaN pattern a decimal
        // literal can produce and the only one the codec admits.
        assert_eq!(literal_bits(FloatType::F8E4M3FN, "", "1e99"), FloatLiteralBits::U8(0x7f));
        // Unsuffixed literals infer their format from the body result.
        assert!(single_literal_body(FloatType::F16, "", "65504").is_ok());
    }

    #[test]
    fn spellings_of_one_value_share_identity_across_formats() {
        let hash = |ty, suffix, spelling| single_literal_body(ty, suffix, spelling)
            .unwrap()
            .body_hash()
            .unwrap();
        let first = hash(FloatType::F64, "F64", "1");
        for spelling in ["1.0", "1e0", "10e-1", "0.1e1"] {
            assert_eq!(hash(FloatType::F64, "F64", spelling), first, "{spelling}");
        }
        assert_ne!(first, hash(FloatType::F64, "F64", "2"));
        // The same decimal in a different format is a different identity.
        for ty in [FloatType::F16, FloatType::F32, FloatType::F80,
                   FloatType::F8E4M3FN, FloatType::F8E5M2] {
            assert_ne!(first, hash(ty, "", "1"), "{ty:?}");
        }
        // Negation is an operation, not a literal spelling: signed zero
        // differs from positive zero through the negate node.
        let positive = project_float_ir(&[], BodyType::Float(FloatType::F64),
            &json!([[], ["float", "", "0"]])).unwrap();
        let negative = project_float_ir(&[], BodyType::Float(FloatType::F64),
            &json!([[], ["negate", ["float", "", "0"]]])).unwrap();
        assert_ne!(positive.body_hash().unwrap(), negative.body_hash().unwrap());
        match negative.statements.as_slice() {
            [Statement::Return { value: Expression::FloatNegate { operand } }] => match **operand {
                Expression::FloatLiteral { bits: FloatLiteralBits::U64(0), ty: FloatType::F64 } => {}
                ref other => panic!("expected the positive zero literal: {other:?}"),
            },
            other => panic!("expected a negated return: {other:?}"),
        }
    }

    #[test]
    fn float_arithmetic_preserves_order_and_rejects_mixed_formats() {
        let typed: [(String, BodyType); 1] = [("x".into(), BodyType::Float(FloatType::F64))];
        let arithmetic = |operator: &str| project_float_ir(
            &typed,
            BodyType::Float(FloatType::F64),
            &json!([[], ["binary", operator, ["name", "x"], ["float", "", "1"]]]),
        ).unwrap();
        let hashes: std::collections::BTreeSet<_> = ["+", "-", "*", "/"].iter()
            .map(|operator| arithmetic(operator).body_hash().unwrap()).collect();
        assert_eq!(hashes.len(), 4);
        let reversed = project_float_ir(
            &typed,
            BodyType::Float(FloatType::F64),
            &json!([[], ["binary", "-", ["float", "", "1"], ["name", "x"]]]),
        ).unwrap();
        assert_ne!(arithmetic("-").body_hash().unwrap(), reversed.body_hash().unwrap());
        // Mixed formats fail closed at admission.
        assert!(project_float_ir(
            &[("a".into(), BodyType::Float(FloatType::F64)),
              ("b".into(), BodyType::Float(FloatType::F32))],
            BodyType::Float(FloatType::F64),
            &json!([[], ["binary", "+", ["name", "a"], ["name", "b"]]]),
        ).is_err());
        assert!(project_float_ir(
            &[("a".into(), BodyType::Float(FloatType::F64))],
            BodyType::Float(FloatType::F64),
            &json!([[], ["binary", "+", ["name", "a"], ["float", "F32", "1"]]]),
        ).is_err());
        // Floats never mix with integers in this increment.
        assert!(project_float_ir(
            &[("a".into(), BodyType::Float(FloatType::F64))],
            BodyType::Float(FloatType::F64),
            &json!([[], ["binary", "+", ["name", "a"], ["integer", "I64", "1"]]]),
        ).is_err());
        // Comparisons keep operand order and produce Boolean results.
        let compared = [("a".into(), BodyType::Float(FloatType::F64)),
                        ("b".into(), BodyType::Float(FloatType::F64))];
        let forward = project_float_ir(
            &compared,
            BodyType::boolean(),
            &json!([[], ["binary", "<", ["name", "a"], ["name", "b"]]]),
        ).unwrap();
        let backward = project_float_ir(
            &compared,
            BodyType::boolean(),
            &json!([[], ["binary", ">", ["name", "a"], ["name", "b"]]]),
        ).unwrap();
        assert_ne!(forward.body_hash().unwrap(), backward.body_hash().unwrap());
        let operators: std::collections::BTreeSet<_> = ["==", "!=", "<", "<=", ">", ">="].iter()
            .map(|operator| project_float_ir(
                &compared,
                BodyType::boolean(),
                &json!([[], ["binary", operator, ["name", "a"], ["name", "b"]]]),
            ).unwrap().body_hash().unwrap()).collect();
        assert_eq!(operators.len(), 6);
        // A comparison against a scalar parameter fails closed.
        assert!(project_float_ir(
            &[("a".into(), BodyType::Float(FloatType::F64)),
              ("b".into(), BodyType::Scalar(ScalarType::I64))],
            BodyType::boolean(),
            &json!([[], ["binary", "<", ["name", "a"], ["name", "b"]]]),
        ).is_err());
    }

    #[test]
    fn guard_and_tail_if_desugar_to_equivalent_statement_form() {
        // The guard's BodyHash must equal the statement form a source author
        // would have written: if with the taken branch returning and an empty
        // else branch.
        let guard_ir = json!([
            [["guard", ["binary", "<", ["float", "F64", "1.0"], ["float", "F64", "2.0"]],
                [[], ["float", "", "3.5"]]]],
            ["float", "", "4.0"],
        ]);
        let projected = project_float_ir(&[], BodyType::Float(FloatType::F64), &guard_ir).unwrap();
        let manual = ScalarBody::normalize(&[], BodyType::Float(FloatType::F64), &[
            AuthoredStatement::If {
                condition: AuthoredExpression::FloatCompare {
                    operator: Comparison::Less,
                    left: Box::new(AuthoredExpression::FloatLiteral {
                        ty: FloatType::F64, value: "1.0".into() }),
                    right: Box::new(AuthoredExpression::FloatLiteral {
                        ty: FloatType::F64, value: "2.0".into() }),
                },
                then_branch: vec![AuthoredStatement::Return(AuthoredExpression::FloatLiteral {
                    ty: FloatType::F64, value: "3.5".into() })],
                else_branch: Vec::new(),
            },
            AuthoredStatement::Return(AuthoredExpression::FloatLiteral {
                ty: FloatType::F64, value: "4.0".into() }),
        ]).unwrap();
        assert_eq!(projected, manual);
        assert_eq!(projected.body_hash().unwrap(), manual.body_hash().unwrap());

        // A tail if-expression desugars with a return on every exit; an
        // else-if chain stays nested in statement form.
        let tail_ir = json!([
            [],
            ["if", ["name", "flag"], ["block", [[], ["float", "", "1.0"]]],
                ["if", ["name", "other"], ["block", [[], ["float", "", "2.0"]]],
                    ["float", "", "3.0"]]],
        ]);
        let parameters = [("flag".into(), BodyType::boolean()),
                          ("other".into(), BodyType::boolean())];
        let desugared = project_float_ir(&parameters, BodyType::Float(FloatType::F64), &tail_ir)
            .unwrap();
        let expected = ScalarBody::normalize(&parameters, BodyType::Float(FloatType::F64), &[
            AuthoredStatement::If {
                condition: AuthoredExpression::Name("flag".into()),
                then_branch: vec![AuthoredStatement::Return(AuthoredExpression::FloatLiteral {
                    ty: FloatType::F64, value: "1.0".into() })],
                else_branch: vec![AuthoredStatement::If {
                    condition: AuthoredExpression::Name("other".into()),
                    then_branch: vec![AuthoredStatement::Return(AuthoredExpression::FloatLiteral {
                        ty: FloatType::F64, value: "2.0".into() })],
                    else_branch: vec![AuthoredStatement::Return(AuthoredExpression::FloatLiteral {
                        ty: FloatType::F64, value: "3.0".into() })],
                }],
            },
        ]).unwrap();
        assert_eq!(desugared, expected);
        // Branch order changes identity.
        let swapped = json!([
            [],
            ["if", ["name", "flag"], ["block", [[], ["float", "", "2.0"]]],
                ["block", [[], ["float", "", "1.0"]]]],
        ]);
        assert_ne!(desugared.body_hash().unwrap(),
            project_float_ir(&parameters, BodyType::Float(FloatType::F64), &swapped)
                .unwrap().body_hash().unwrap());
    }

    #[test]
    fn observe_sites_are_diagnostic_and_outside_identity() {
        let with = json!([
            [["let", "y", "F64", ["observe", {"operation": "+", "line": 3, "column": 9},
                ["binary", "+", ["float", "", "1.0"], ["float", "", "2.0"]]]]],
            ["name", "y"],
        ]);
        let without = json!([
            [["let", "y", "F64", ["binary", "+", ["float", "", "1.0"], ["float", "", "2.0"]]]],
            ["name", "y"],
        ]);
        let project = |ir: &Value| project_float_ir(&[], BodyType::Float(FloatType::F64), ir);
        assert_eq!(project(&with).unwrap().body_hash().unwrap(),
            project(&without).unwrap().body_hash().unwrap());
        for site in [
            json!({"operation": "+", "line": 0, "column": 9}),
            json!({"operation": "+", "line": 3}),
            json!({"operation": 4, "line": 3, "column": 9}),
        ] {
            let bad = json!([[], ["observe", site, ["float", "", "1.0"]]]);
            assert!(project(&bad).is_err());
        }
    }

    #[test]
    fn logical_operators_are_separate_short_circuit_nodes() {
        let parameters: [(String, BodyType); 2] = [("flag".into(), BodyType::boolean()),
                                                   ("other".into(), BodyType::boolean())];
        let project = |ir: Value| project_float_ir(&parameters, BodyType::boolean(),
            &json!([[], ir]));
        let and = project(json!(["binary", "and", ["name", "flag"], ["name", "other"]])).unwrap();
        let or = project(json!(["binary", "or", ["name", "flag"], ["name", "other"]])).unwrap();
        let not = project(json!(["not", ["name", "flag"]])).unwrap();
        // Operand order is part of identity.
        let swapped = project(json!(["binary", "and", ["name", "other"], ["name", "flag"]])).unwrap();
        let hashes: std::collections::BTreeSet<_> =
            [&and, &or, &not, &swapped].iter().map(|body| body.body_hash().unwrap()).collect();
        assert_eq!(hashes.len(), 4);
        match and.statements.as_slice() {
            [Statement::Return { value: Expression::LogicalAnd { left, right } }] => {
                assert_eq!(**left, Expression::Binding { id: 0 });
                assert_eq!(**right, Expression::Binding { id: 1 });
            }
            other => panic!("expected a logical and node: {other:?}"),
        }
        // Non-boolean operands fail closed.
        assert!(project(json!(["binary", "and", ["float", "F64", "1"], ["name", "flag"]])).is_err());
        assert!(project(json!(["not", ["float", "F64", "1"]])).is_err());
    }

    #[test]
    fn float_codec_round_trips_and_rejects_noncanonical_bits() {
        let body = project_float_ir(
            &[("x".into(), BodyType::Float(FloatType::F64))],
            BodyType::Float(FloatType::F64),
            &json!([[], ["binary", "*", ["name", "x"], ["float", "", "2"]]]),
        ).unwrap();
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body }).unwrap();
        let bytes = encode_body(&ast).unwrap();
        assert_eq!(decode_body(&bytes).unwrap(), ast);
        assert_eq!(ast["body"]["statements"][0]["value"],
            json!({"kind": "float_arithmetic", "left": {"id": 0, "kind": "binding"},
                "operator": "multiply",
                "right": {"bits": {"u64": 4611686018427387904u64},
                          "kind": "float_literal", "ty": "f64"}}));

        let reject = |value: Value| {
            let mut bad = ast.clone();
            bad["body"]["statements"][0]["value"] = value;
            encode_body(&bad).is_err()
        };
        // A NaN payload no decimal literal can produce.
        assert!(reject(json!({"bits": {"u16": 0x7e00}, "kind": "float_literal", "ty": "f16"})));
        assert!(reject(json!({"bits": {"u16": 0xfe00}, "kind": "float_literal", "ty": "f16"})));
        // Signed-zero literal bits are unreachable through the projection.
        assert!(reject(json!({"bits": {"u16": 0x8000}, "kind": "float_literal", "ty": "f16"})));
        // Noncanonical x87 words fail closed.
        assert!(reject(json!({"bits": {"f80": {"sign_exponent": 0, "significand": 9223372036854775808u64}},
            "kind": "float_literal", "ty": "f80"})));
        assert!(reject(json!({"bits": {"f80": {"sign_exponent": 1, "significand": 1}},
            "kind": "float_literal", "ty": "f80"})));
        assert!(reject(json!({"bits": {"f80": {"sign_exponent": 0x7fff, "significand": 0xC000000000000000u64}},
            "kind": "float_literal", "ty": "f80"})));
        // Bits must match the declared format.
        assert!(reject(json!({"bits": {"u32": 0x3f800000}, "kind": "float_literal", "ty": "f64"})));
        // Unknown fields and formats stay rejected.
        let mut extra = ast.clone();
        extra["body"]["statements"][0]["value"]["decimal"] = json!("2.0");
        assert!(encode_body(&extra).is_err());
        assert!(reject(json!({"bits": {"u8": 1}, "kind": "float_literal", "ty": "f9"})));
        // Float surface type names are exact on the wire.
        let mut bad_type = ast.clone();
        bad_type["body"]["result"] = json!("F64");
        assert!(encode_body(&bad_type).is_err());
    }

    #[test]
    fn float_fragment_rejects_forms_reserved_for_later_increments() {
        let project = |ir: Value| project_float_ir(
            &[("x".into(), BodyType::Float(FloatType::F64))],
            BodyType::Float(FloatType::F64), &json!([[], ir]));
        // Calls, word shifts and primitives are later increments and fail
        // closed here; casts and bit reinterpretation are admitted above.
        assert!(project(json!(["call", "f", [], {"line": 1, "column": 1}])).is_err());
        assert!(project(json!(["direct_call", "ab".repeat(32), "cd".repeat(32), [],
            {"line": 1, "column": 1}])).is_err());
        assert!(project(json!(["word_shift", true, ["name", "x"], 1])).is_err());
        assert!(project(json!(["dynamic_word_shift", true, ["name", "x"], ["name", "x"]])).is_err());
        assert!(project(json!(["primitive", {"outcome": {"kind": "floating_square_root"}}, {"line": 1, "column": 1}])).is_err());
        // Only the word-only U128 literal is admitted; other integer
        // literals in float bodies are a later increment.
        assert!(project(json!(["integer", "I64", "1"])).is_err());
        assert!(project(json!(["integer", "U64", "1"])).is_err());
        assert!(project(json!(["integer", "", "1"])).is_err());
        // A nested expression-if has no node and no temporary scheme yet.
        assert!(project(json!(["binary", "+", ["name", "x"],
            ["if", ["bool", true], ["block", [[], ["float", "", "1"]]], ["float", "", "2"]]])).is_err());
        assert!(project_float_ir(
            &[],
            BodyType::Float(FloatType::F64),
            &json!([["let", "y", ["if", ["bool", true], ["block", [[], ["float", "", "1"]]],
                ["float", "", "2"]]], ["name", "y"]]),
        ).is_err());
        // Discarded expressions have no observable float form.
        assert!(project_float_ir(
            &[],
            BodyType::Float(FloatType::F64),
            &json!([[["discard", ["float", "", "1"]]], ["float", "", "1"]]),
        ).is_err());
        // Two unsuffixed literals infer through the body result type...
        let inferred = project_float_ir(
            &[],
            BodyType::Float(FloatType::F64),
            &json!([[], ["binary", "+", ["float", "", "1"], ["float", "", "2"]]]),
        ).unwrap();
        match inferred.statements.as_slice() {
            [Statement::Return { value: Expression::FloatArithmetic { left, right, .. } }] => {
                let literal = |operand: &Expression| match operand {
                    Expression::FloatLiteral { ty, bits } => (*ty, bits.clone()),
                    other => panic!("expected a resolved literal: {other:?}"),
                };
                assert_eq!(literal(left), (FloatType::F64,
                    FloatLiteralBits::U64(0x3ff0_0000_0000_0000)));
                assert_eq!(literal(right), (FloatType::F64,
                    FloatLiteralBits::U64(0x4000_0000_0000_0000)));
            }
            other => panic!("expected an arithmetic return: {other:?}"),
        }
        // ...but a Boolean context gives them no format to infer.
        assert!(project_float_ir(
            &[],
            BodyType::boolean(),
            &json!([[], ["binary", "<", ["float", "", "1"], ["float", "", "2"]]]),
        ).is_err());
        // An unannotated let of a bare unsuffixed literal fails closed.
        assert!(project_float_ir(
            &[],
            BodyType::Float(FloatType::F64),
            &json!([[["let", "y", ["float", "", "1"]]], ["name", "y"]]),
        ).is_err());
        // A let annotated with another format mismatches its initializer.
        assert!(project_float_ir(
            &[],
            BodyType::Float(FloatType::F64),
            &json!([[["let", "y", "F32", ["float", "", "1"]]], ["name", "y"]]),
        ).is_err());
        // Scalar integer operations stay in the scalar projection.
        assert!(project(json!(["binary", "+", ["integer", "I64", "1"], ["integer", "I64", "2"]]))
            .is_err());
    }

    #[test]
    fn float_body_hash_vectors_match_independent_sha256() {
        // The canonical bytes were reconstructed and hashed independently of
        // Rust with the following Python script (canonical JSON with sorted
        // keys over the exact serde structure, domain-separated BodyHash):
        //
        //   import hashlib, json
        //   def canon(v): return json.dumps(v, sort_keys=True, separators=(",", ":"))
        //   def bh(e): return hashlib.sha256(
        //       b"llmlang-semantic-ast/v1\x00" + canon(e).encode()).hexdigest()
        //   lit = lambda b: {"bits": {"u64": b}, "kind": "float_literal", "ty": "f64"}
        //   bind = lambda i: {"id": i, "kind": "binding"}
        //   e = {"body": {"parameters": ["f64"], "result": "f64", "statements": [
        //       {"id": 1, "initializer": {"kind": "float_arithmetic", "left": bind(0),
        //           "operator": "add", "right": lit(4609434218613702656)}, "kind": "let",
        //           "ty": "f64"},
        //       {"condition": {"kind": "logical_and", "left": {"kind": "bool", "value": True},
        //           "right": {"kind": "float_compare", "left": bind(1), "operator": "less",
        //               "right": lit(4611686018427387904)}},
        //           "else_branch": [], "kind": "if",
        //           "then_branch": [{"kind": "return", "value": lit(4602678819172646912)}]},
        //       {"kind": "return", "value": {"kind": "float_arithmetic", "left": bind(1),
        //           "operator": "multiply", "right": lit(4616189618054758400)}}]},
        //       "encoding_version": 1}
        //   assert bh(e) == "8dd235eb0af3443d4e83c7de2b02b7717583d2e4d583e873d29683e03e9d7b5f"
        let vector_a = project_float_ir(
            &[("x".into(), BodyType::Float(FloatType::F64))],
            BodyType::Float(FloatType::F64),
            &json!([
                [["let", "y", "F64", ["observe", {"operation": "+", "line": 3, "column": 9},
                    ["binary", "+", ["name", "x"], ["float", "", "1.5"]]]],
                 ["guard", ["binary", "and", ["bool", true],
                     ["binary", "<", ["name", "y"], ["float", "", "2.0"]]],
                     [[], ["float", "", "0.5"]]]],
                ["binary", "*", ["name", "y"], ["float", "", "4.0"]],
            ]),
        ).unwrap();
        assert_eq!(vector_a.body_hash().unwrap(),
            "8dd235eb0af3443d4e83c7de2b02b7717583d2e4d583e873d29683e03e9d7b5f");

        //   f80 = lambda se, sig: {"bits": {"f80": {"sign_exponent": se,
        //       "significand": sig}}, "kind": "float_literal", "ty": "f80"}
        //   e = {"body": {"parameters": [], "result": "f80", "statements": [
        //       {"id": 0, "initializer": f80(16383, 13835058055282163712),
        //           "kind": "let", "ty": "f80"},
        //       {"id": 1, "initializer": f80(16382, 9223372036854775808),
        //           "kind": "let", "ty": "f80"},
        //       {"kind": "return", "value": {"kind": "float_arithmetic", "left": {"id": 0},
        //           "operator": "add", "right": {"id": 1}}}]}, "encoding_version": 1}
        //   assert bh(e) == "18fc8f25148afd5d73c8ec6c139a3bd281b8c25e5965a5b8b802b27515a64eff"
        let vector_b = project_float_ir(
            &[],
            BodyType::Float(FloatType::F80),
            &json!([
                [["let", "a", "F80", ["float", "", "1.5"]],
                 ["let", "b", "F80", ["float", "", "0.5"]]],
                ["binary", "+", ["name", "a"], ["name", "b"]],
            ]),
        ).unwrap();
        assert_eq!(vector_b.body_hash().unwrap(),
            "18fc8f25148afd5d73c8ec6c139a3bd281b8c25e5965a5b8b802b27515a64eff");

        // Historical scalar identities are unchanged by the surface extension.
        let scalar = project_scalar_ir(&[], ScalarType::I64,
            &json!([["return", ["bin", "+", ["i64", 1], ["i64", 2]]]])).unwrap();
        assert_eq!(scalar.body_hash().unwrap(),
            crate::semantic_identity::body_hash(&serde_json::to_value(AstEnvelope {
                encoding_version: 1, body: scalar.clone(),
            }).unwrap()).unwrap());
        let bytes = encode_body(&serde_json::to_value(AstEnvelope {
            encoding_version: 1, body: scalar,
        }).unwrap()).unwrap();
        assert_eq!(decode_body(&bytes).unwrap()["body"]["parameters"], json!([]));
    }
}


#[cfg(test)]
mod float_conversion_tests {
    use super::*;
    use serde_json::json;

    /// A float body over the checked proof-IR fragment with the conversion
    /// and bit-reinterpretation forms of this increment.
    fn project_body(parameters: &[(String, BodyType)], result: BodyType, ir: Value)
        -> Result<ScalarBody>
    {
        let mut types = BTreeMap::new();
        for (name, ty) in parameters {
            types.insert(name.clone(), *ty);
        }
        let Some([statements, tail]) = ir.as_array().map(Vec::as_slice) else {
            return Err(invalid("expected float proof IR body shape"));
        };
        let mut authored = float_statements(
            statements.as_array().ok_or_else(|| invalid("expected statements"))?,
            &mut types,
            result,
        )?;
        authored.extend(float_tail(tail, &types, result)?);
        ScalarBody::normalize(parameters, result, &authored)
    }

    fn ir(statements: Value, tail: Value) -> Value {
        json!([statements, tail])
    }

    #[test]
    fn float_cast_preserves_source_target_and_operand_order() {
        let parameters = [("x".into(), BodyType::Float(FloatType::F64))];
        let cast = |target: &str, tail_value: Value| project_body(
            &parameters,
            BodyType::Float(FloatType::F32),
            ir(json!([]), json!(["observe", {"operation": "as", "line": 7, "column": 3},
                ["float_cast", target, tail_value]])),
        );
        let from_parameter = cast("F32", json!(["name", "x"])).unwrap();
        // A cast operand must already be typed: an unsuffixed literal has no
        // source format and fails closed.
        let from_literal = cast("F32", json!(["float", "F64", "1.5"])).unwrap();
        // Operand order and target are identity; the diagnostic observe
        // coordinates around the cast are not.
        assert_ne!(from_parameter.body_hash().unwrap(), from_literal.body_hash().unwrap());
        let moved = project_body(
            &parameters,
            BodyType::Float(FloatType::F32),
            ir(json!([]), json!(["observe", {"operation": "as", "line": 99, "column": 88},
                ["float_cast", "F32", ["name", "x"]]])),
        ).unwrap();
        assert_eq!(from_parameter.body_hash().unwrap(), moved.body_hash().unwrap());
        // A different target format is a different identity at the same
        // body shape.
        let f32_target = project_body(
            &parameters,
            BodyType::Float(FloatType::F32),
            ir(json!([]), json!(["binary", "+", ["float_cast", "F32", ["name", "x"]],
                ["float", "F32", "0"]])),
        ).unwrap();
        let f16_target = project_body(
            &[("x".into(), BodyType::Float(FloatType::F16))],
            BodyType::Float(FloatType::F32),
            ir(json!([]), json!(["binary", "+", ["float_cast", "F32", ["name", "x"]],
                ["float", "F32", "0"]])),
        ).unwrap();
        assert_ne!(f32_target.body_hash().unwrap(), f16_target.body_hash().unwrap());
        // The cast flows through a binding under a matching annotation; a
        // rename of that binding keeps the identity (the let statement
        // itself is a real node, so binding and inlining are distinct).
        let bound = project_body(
            &parameters,
            BodyType::Float(FloatType::F32),
            ir(
                json!([["let", "y", "F32", ["float_cast", "F32", ["name", "x"]]]]),
                json!(["binary", "+", ["name", "y"], ["float", "F32", "0"]])),
        ).unwrap();
        let renamed = project_body(
            &parameters,
            BodyType::Float(FloatType::F32),
            ir(
                json!([["let", "z", "F32", ["float_cast", "F32", ["name", "x"]]]]),
                json!(["binary", "+", ["name", "z"], ["float", "F32", "0"]])),
        ).unwrap();
        assert_eq!(bound.body_hash().unwrap(), renamed.body_hash().unwrap());
        match bound.statements.as_slice() {
            [Statement::Let { initializer: Expression::FloatCast { source, target, .. }, .. },
             Statement::Return { value: Expression::FloatArithmetic { left, .. } }] => {
                assert_eq!((*source, *target), (FloatType::F64, FloatType::F32));
                assert_eq!(**left, Expression::Binding { id: 1 });
            }
            other => panic!("unexpected cast body: {other:?}"),
        }
        // A cast to the source format and a non-float operand fail closed.
        assert!(cast("F64", json!(["name", "x"])).is_err());
        let words = [("w".into(), BodyType::U128)];
        assert!(project_body(
            &words,
            BodyType::Float(FloatType::F32),
            ir(json!([]), json!(["float_cast", "F32", ["name", "w"]])),
        ).is_err());
        // An unknown target format fails closed.
        assert!(cast("F48", json!(["name", "x"])).is_err());
        // The cast node round-trips through the strict codec.
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: from_parameter }).unwrap();
        assert_eq!(ast["body"]["statements"][0]["value"],
            json!({"kind": "float_cast", "operand": {"id": 0, "kind": "binding"},
                "source": "f64", "target": "f32"}));
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        let mut bad = ast;
        bad["body"]["statements"][0]["value"]["source"] = json!("f32");
        assert!(encode_body(&bad).is_err(), "same-format casts fail closed");
    }

    #[test]
    fn bit_reinterpretation_is_typed_and_pattern_exact() {
        // to_bits/from_bits keep the exact word types of the formats; F80 has
        // no single word and fails closed.
        let parameters = [("x".into(), BodyType::Float(FloatType::F64))];
        let bits = project_body(
            &parameters,
            BodyType::Scalar(ScalarType::U64),
            ir(json!([]), json!(["bitcast", "F64", "U64", ["name", "x"]])),
        ).unwrap();
        match bits.statements.as_slice() {
            [Statement::Return { value: Expression::FloatToBits { ty, operand } }] => {
                assert_eq!(*ty, FloatType::F64);
                assert_eq!(**operand, Expression::Binding { id: 0 });
            }
            other => panic!("expected a to_bits return: {other:?}"),
        }
        let round_trip = project_body(
            &parameters,
            BodyType::Float(FloatType::F64),
            ir(json!([]), json!(["bitcast", "U64", "F64",
                ["bitcast", "F64", "U64", ["name", "x"]]])),
        ).unwrap();
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: round_trip }).unwrap();
        assert_eq!(ast["body"]["statements"][0]["value"],
            json!({"kind": "float_from_bits", "operand": {"kind": "float_to_bits",
                "operand": {"id": 0, "kind": "binding"}, "ty": "f64"}, "ty": "f64"}));
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        // The FP8 formats reinterpret through U8 words.
        let small = [("b".into(), BodyType::Float(FloatType::F8E4M3FN))];
        assert!(project_body(
            &small,
            BodyType::Scalar(ScalarType::U8),
            ir(json!([]), json!(["bitcast", "F8E4M3FN", "U8", ["name", "b"]])),
        ).is_ok());
        // The bitcast word must match the format exactly.
        assert!(project_body(
            &small,
            BodyType::Scalar(ScalarType::U16),
            ir(json!([]), json!(["bitcast", "F8E4M3FN", "U16", ["name", "b"]])),
        ).is_err());
        // F80 uses the word operations instead of a single word.
        let f80 = [("z".into(), BodyType::Float(FloatType::F80))];
        for ir_value in [
            json!(["bitcast", "F80", "U64", ["name", "z"]]),
            json!(["bitcast", "U128", "F80", ["name", "z"]]),
        ] {
            assert!(project_body(&f80, BodyType::Scalar(ScalarType::U64), ir(json!([]), ir_value)).is_err());
        }
        // The two canonical F80 words are separate typed nodes.
        let se = project_body(
            &f80,
            BodyType::Scalar(ScalarType::U16),
            ir(json!([]), json!(["f80_words", "f80::sign_exponent", [["name", "z"]]])),
        ).unwrap();
        let sig = project_body(
            &f80,
            BodyType::Scalar(ScalarType::U64),
            ir(json!([]), json!(["f80_words", "f80::significand", [["name", "z"]]])),
        ).unwrap();
        let rebuilt = project_body(
            &f80,
            BodyType::Float(FloatType::F80),
            ir(json!([]), json!(["f80_words", "f80::from_words",
                [["f80_words", "f80::sign_exponent", [["name", "z"]]],
                 ["f80_words", "f80::significand", [["name", "z"]]]]])),
        ).unwrap();
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: rebuilt }).unwrap();
        assert_eq!(ast["body"]["statements"][0]["value"],
            json!({"kind": "f80_from_words",
                "sign_exponent": {"kind": "f80_sign_exponent", "operand": {"id": 0, "kind": "binding"}},
                "significand": {"kind": "f80_significand", "operand": {"id": 0, "kind": "binding"}}}));
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        // Swapping the word order is not admitted: the words are typed.
        assert!(project_body(
            &f80,
            BodyType::Float(FloatType::F80),
            ir(json!([]), json!(["f80_words", "f80::from_words",
                [["f80_words", "f80::significand", [["name", "z"]]],
                 ["f80_words", "f80::sign_exponent", [["name", "z"]]]]])),
        ).is_err());
        assert!(project_body(
            &f80,
            BodyType::Float(FloatType::F80),
            ir(json!([]), json!(["f80_words", "f80::from_words", [["name", "z"]]])),
        ).is_err(), "wrong arity fails closed");
        assert!(project_body(
            &f80,
            BodyType::Float(FloatType::F80),
            ir(json!([]), json!(["f80_words", "f80::words", [["name", "z"]]])),
        ).is_err(), "unknown word operations fail closed");
        // sign_exponent on a non-F80 operand fails closed.
        assert!(project_body(
            &parameters,
            BodyType::Scalar(ScalarType::U16),
            ir(json!([]), json!(["f80_words", "f80::sign_exponent", [["name", "x"]]])),
        ).is_err());
        // Bit identities are distinct per node kind and direction.
        let hashes: std::collections::BTreeSet<_> = [&bits, &se, &sig]
            .iter().map(|body| body.body_hash().unwrap()).collect();
        assert_eq!(hashes.len(), 3);
    }

    #[test]
    fn word_casts_follow_width_and_signedness_rules() {
        let wide = [("w".into(), BodyType::U128)];
        // Word-only U128 narrows into every fixed-width word.
        let narrowed = project_body(
            &wide,
            BodyType::Scalar(ScalarType::U64),
            ir(json!([]), json!(["word_cast", "U64", ["name", "w"]])),
        ).unwrap();
        match narrowed.statements.as_slice() {
            [Statement::Return { value: Expression::WordCast { source, target, operand } }] => {
                assert_eq!((*source, *target), (WordType::U128, WordType::U64));
                assert_eq!(**operand, Expression::Binding { id: 0 });
            }
            other => panic!("expected a word cast return: {other:?}"),
        }
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: narrowed }).unwrap();
        assert_eq!(ast["body"]["statements"][0]["value"],
            json!({"kind": "word_cast", "operand": {"id": 0, "kind": "binding"},
                "source": "u128", "target": "u64"}));
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        // Signed widening from U128 is rejected (word-only, unsigned).
        assert!(project_body(
            &wide,
            BodyType::Scalar(ScalarType::I64),
            ir(json!([]), json!(["word_cast", "I64", ["name", "w"]])),
        ).is_err());
        // Equal-width casts keep their bits regardless of signedness.
        let signed = [("s".into(), BodyType::Scalar(ScalarType::I32))];
        assert!(project_body(
            &signed,
            BodyType::Scalar(ScalarType::U32),
            ir(json!([]), json!(["word_cast", "U32", ["name", "s"]])),
        ).is_ok());
        // Width changes with matching signedness extend; mismatched
        // signedness fails closed.
        let unsigned = [("u".into(), BodyType::Scalar(ScalarType::U32))];
        for (parameters, result, target, admitted) in [
            (signed.clone(), BodyType::Scalar(ScalarType::I64), "I64", true),
            (signed.clone(), BodyType::Scalar(ScalarType::U64), "U64", false),
            (unsigned.clone(), BodyType::Scalar(ScalarType::U64), "U64", true),
            (unsigned.clone(), BodyType::Scalar(ScalarType::I64), "I64", false),
        ] {
            let projected = project_body(
                &parameters,
                result,
                ir(json!([]), json!(["word_cast", target, ["name", "s"]])),
            );
            // The unsigned fixture binds a different parameter name, so its
            // projection fails on the unresolved name before the cast rule.
            let expected = if parameters[0].1 == BodyType::Scalar(ScalarType::I32) {
                admitted
            } else {
                false
            };
            assert_eq!(projected.is_ok(), expected, "{target} over {:?}", parameters[0].1);
        }
        let unsigned_projection = project_body(
            &unsigned,
            BodyType::Scalar(ScalarType::U64),
            ir(json!([]), json!(["word_cast", "U64", ["name", "u"]])),
        ).unwrap();
        // Widening casts of equal width and direction stay distinct
        // identities when the source signedness differs.
        let signed_projection = project_body(
            &signed,
            BodyType::Scalar(ScalarType::I64),
            ir(json!([]), json!(["word_cast", "I64", ["name", "s"]])),
        ).unwrap();
        assert_ne!(unsigned_projection.body_hash().unwrap(), signed_projection.body_hash().unwrap());
        assert!(project_body(
            &unsigned,
            BodyType::Scalar(ScalarType::I64),
            ir(json!([]), json!(["word_cast", "I64", ["name", "u"]])),
        ).is_err(), "U32 into I64 changes width and signedness");
        // A float operand is not a word.
        let float = [("x".into(), BodyType::Float(FloatType::F64))];
        assert!(project_body(
            &float,
            BodyType::Scalar(ScalarType::U64),
            ir(json!([]), json!(["word_cast", "U64", ["name", "x"]])),
        ).is_err());
        // Word-cast identity distinguishes source, target and operand.
        let base = project_body(
            &wide,
            BodyType::Scalar(ScalarType::U32),
            ir(json!([]), json!(["word_cast", "U32", ["name", "w"]])),
        ).unwrap();
        let other = project_body(
            &wide,
            BodyType::Scalar(ScalarType::U16),
            ir(json!([]), json!(["word_cast", "U16", ["name", "w"]])),
        ).unwrap();
        assert_ne!(base.body_hash().unwrap(), other.body_hash().unwrap());
    }

    #[test]
    fn u128_is_word_only_and_literals_are_canonical() {
        let wide = [("w".into(), BodyType::U128)];
        let maximum = "340282366920938463463374607431768211455";
        let literal = project_body(
            &wide,
            BodyType::U128,
            ir(json!([["let", "c", "U128", ["integer", "U128", maximum]]]), json!(["name", "c"])),
        ).unwrap();
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: literal }).unwrap();
        assert_eq!(ast["body"]["statements"][0]["initializer"],
            json!({"kind": "u128", "value": maximum}));
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        // Noncanonical decimal spellings and out-of-range values fail closed.
        for value in ["01", "1_0", "+1", "-1",
            "340282366920938463463374607431768211456"] {
            assert!(project_body(
                &wide,
                BodyType::U128,
                ir(json!([["let", "c", "U128", ["integer", "U128", value]]]), json!(["name", "c"])),
            ).is_err(), "{value}");
        }
        // Arithmetic and comparisons over U128 fail closed with a clear
        // diagnostic; the word-only type is not an arithmetic type.
        for tail in [
            json!(["binary", "+", ["integer", "U128", "1"], ["integer", "U128", "1"]]),
            json!(["binary", "==", ["name", "w"], ["integer", "U128", "1"]]),
            json!(["binary", "<", ["integer", "U128", "1"], ["integer", "U128", "2"]]),
        ] {
            assert!(project_body(&wide, BodyType::boolean(), ir(json!([]), tail)).is_err());
        }
        // Integer conversions and scalar arithmetic reject the word-only type.
        assert!(project_body(
            &wide,
            BodyType::Scalar(ScalarType::U8),
            ir(json!([]), json!(["integer_conversion", "u8", "proof", 1, 1, ["name", "w"]])),
        ).is_err());
        // Float operations are not admitted over U128 either.
        assert!(project_body(
            &wide,
            BodyType::U128,
            ir(json!([]), json!(["negate", ["name", "w"]])),
        ).is_err());
        // A U128 parameter surface is admitted and hash-stable.
        let explicit = project_body(
            &[("w".into(), BodyType::U128)],
            BodyType::Scalar(ScalarType::U8),
            ir(json!([]), json!(["word_cast", "U8", ["name", "w"]])),
        ).unwrap();
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: explicit }).unwrap();
        assert_eq!(ast["body"]["parameters"], json!(["u128"]));
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        // A scalar U128 wire spelling is rejected: the wire name is exact.
        let mut bad = ast;
        bad["body"]["parameters"] = json!(["U128"]);
        assert!(encode_body(&bad).is_err());
    }

    #[test]
    fn f80_integer_modes_are_identity_distinct_with_option_result() {
        // The F80-to-integer conversion node has no proof-IR form yet (the
        // libm conversion calls are a later increment), so the typed nodes
        // are constructed through the authored interface directly.
        let authored = |payload: ScalarType, mode: F80ConversionMode| {
            let result = match mode {
                F80ConversionMode::Proof => BodyType::Scalar(payload),
                F80ConversionMode::Checked => BodyType::IntegerOption(payload),
            };
            ScalarBody::normalize(
                &[("x".into(), BodyType::Float(FloatType::F80))],
                result,
                &[AuthoredStatement::Return(AuthoredExpression::F80ToInteger {
                    ty: payload,
                    mode,
                    operand: Box::new(AuthoredExpression::Name("x".into())),
                })],
            )
        };
        // Proof mode yields the plain integer and checked mode the option:
        // they are distinct identities with distinct result types.
        let proof = authored(ScalarType::U64, F80ConversionMode::Proof).unwrap();
        let checked = authored(ScalarType::U64, F80ConversionMode::Checked).unwrap();
        let checked_i32 = authored(ScalarType::I32, F80ConversionMode::Checked).unwrap();
        let hashes: std::collections::BTreeSet<_> = [&proof, &checked, &checked_i32]
            .iter().map(|body| body.body_hash().unwrap()).collect();
        assert_eq!(hashes.len(), 3);
        // The checked result is the minimal option form: tag plus payload.
        match checked.statements.as_slice() {
            [Statement::Return { value: Expression::F80ToInteger { ty, mode, operand } }] => {
                assert_eq!(*ty, ScalarType::U64);
                assert_eq!(*mode, F80ConversionMode::Checked);
                assert_eq!(**operand, Expression::Binding { id: 0 });
            }
            other => panic!("expected a checked conversion return: {other:?}"),
        }
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: checked }).unwrap();
        assert_eq!(ast["body"]["result"], json!("Option<U64>"));
        assert_eq!(ast["body"]["statements"][0]["value"],
            json!({"kind": "f80_to_integer", "mode": "checked",
                "operand": {"id": 0, "kind": "binding"}, "ty": "u64"}));
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        // The option type is rejected as a parameter and in wire alternate
        // spellings.
        let parameters = [("o".into(), BodyType::from_annotation("Option<U64>").unwrap())];
        assert!(ScalarBody::normalize(
            &parameters,
            BodyType::from_annotation("Option<U64>").unwrap(),
            &[AuthoredStatement::Return(AuthoredExpression::OptionNone { payload: ScalarType::U64 })],
        ).is_err());
        let mut bad = ast;
        bad["body"]["result"] = json!("option<u64>");
        assert!(encode_body(&bad).is_err());
        // Word-only U128 and booleans are not integer targets.
        assert!(ScalarBody::normalize(
            &[("x".into(), BodyType::Float(FloatType::F80))],
            BodyType::U128,
            &[AuthoredStatement::Return(AuthoredExpression::F80ToInteger {
                ty: ScalarType::U64,
                mode: F80ConversionMode::Proof,
                operand: Box::new(AuthoredExpression::Name("x".into())),
            })],
        ).is_err());
        // Exact widening from integers is its own typed node.
        let widened = ScalarBody::normalize(
            &[("n".into(), BodyType::Scalar(ScalarType::I64))],
            BodyType::Float(FloatType::F80),
            &[AuthoredStatement::Return(AuthoredExpression::F80FromInteger {
                ty: ScalarType::I64,
                operand: Box::new(AuthoredExpression::Name("n".into())),
            })],
        ).unwrap();
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: widened }).unwrap();
        assert_eq!(ast["body"]["statements"][0]["value"],
            json!({"kind": "f80_from_integer", "operand": {"id": 0, "kind": "binding"}, "ty": "i64"}));
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        // A return type that disagrees with the mode fails closed.
        assert!(ScalarBody::normalize(
            &[("x".into(), BodyType::Float(FloatType::F80))],
            BodyType::IntegerOption(ScalarType::U64),
            &[AuthoredStatement::Return(AuthoredExpression::F80ToInteger {
                ty: ScalarType::U64,
                mode: F80ConversionMode::Proof,
                operand: Box::new(AuthoredExpression::Name("x".into())),
            })],
        ).is_err());
    }

    #[test]
    fn option_forms_are_minimal_tag_payload_nodes() {
        let f80 = [("x".into(), BodyType::Float(FloatType::F80))];
        let option = BodyType::from_annotation("Option<U64>").unwrap();
        // The None form infers its payload from the body result; a float
        // result gives it no context and fails closed.
        let none = project_body(
            &f80,
            option,
            ir(json!([]), json!(["name", "None"])),
        ).unwrap();
        match none.statements.as_slice() {
            [Statement::Return { value: Expression::OptionNone { payload } }] => {
                assert_eq!(*payload, ScalarType::U64);
            }
            other => panic!("expected an option none return: {other:?}"),
        }
        assert!(project_body(
            &f80,
            BodyType::Float(FloatType::F80),
            ir(json!([]), json!(["name", "None"])),
        ).is_err());
        // The Some form carries the payload of its integer operand.
        let some = project_body(
            &[("n".into(), BodyType::Scalar(ScalarType::U32))],
            BodyType::from_annotation("Option<U32>").unwrap(),
            ir(json!([]), json!(["some_integer", ["name", "n"]])),
        ).unwrap();
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: some }).unwrap();
        assert_eq!(ast["body"]["statements"][0]["value"],
            json!({"kind": "some_integer", "operand": {"id": 0, "kind": "binding"},
                "payload": "u32"}));
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        // A float or word-only operand has no integer payload.
        assert!(project_body(
            &f80,
            BodyType::from_annotation("Option<U64>").unwrap(),
            ir(json!([]), json!(["some_integer", ["name", "x"]])),
        ).is_err());
        assert!(project_body(
            &[("w".into(), BodyType::U128)],
            BodyType::from_annotation("Option<U64>").unwrap(),
            ir(json!([]), json!(["some_integer", ["name", "w"]])),
        ).is_err());
        // Option values bind under an option annotation and return, but no
        // arithmetic or comparison consumes the tag outside the contract.
        let bound = project_body(
            &f80,
            option,
            ir(json!([["let", "r", "Option<U64>", ["name", "None"]]]), json!(["name", "r"])),
        ).unwrap();
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: bound }).unwrap();
        assert_eq!(ast["body"]["statements"][0]["ty"], json!("Option<U64>"));
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
        assert!(project_body(
            &f80,
            BodyType::boolean(),
            ir(json!([]), json!(["binary", "==", ["name", "None"], ["name", "None"]])),
        ).is_err());
        // A guard can return None on the taken path of a checked conversion.
        // The conversion tail has no proof-IR form yet, so the desugared
        // statement body is constructed through the authored interface.
        let option = BodyType::from_annotation("Option<U64>").unwrap();
        let guarded = ScalarBody::normalize(
            &[("x".into(), BodyType::Float(FloatType::F80))],
            option,
            &[
                AuthoredStatement::If {
                    condition: AuthoredExpression::FloatCompare {
                        operator: Comparison::Less,
                        left: Box::new(AuthoredExpression::Name("x".into())),
                        right: Box::new(AuthoredExpression::FloatLiteral {
                            ty: FloatType::F80,
                            value: "0".into(),
                        }),
                    },
                    then_branch: vec![AuthoredStatement::Return(AuthoredExpression::OptionNone {
                        payload: ScalarType::U64,
                    })],
                    else_branch: Vec::new(),
                },
                AuthoredStatement::Return(AuthoredExpression::F80ToInteger {
                    ty: ScalarType::U64,
                    mode: F80ConversionMode::Checked,
                    operand: Box::new(AuthoredExpression::Name("x".into())),
                }),
            ],
        ).unwrap();
        let ast = serde_json::to_value(AstEnvelope { encoding_version: 1, body: guarded }).unwrap();
        assert_eq!(ast["body"]["statements"][0]["then_branch"][0]["value"],
            json!({"kind": "option_none", "payload": "u64"}));
        assert_eq!(decode_body(&encode_body(&ast).unwrap()).unwrap(), ast);
    }

    #[test]
    fn conversion_body_hash_vectors_match_independent_sha256() {
        // The canonical bytes were reconstructed and hashed independently of
        // Rust with the following Python script (canonical JSON with sorted
        // keys over the exact serde structure, domain-separated BodyHash):
        //
        //   import hashlib, json
        //   def canon(v): return json.dumps(v, sort_keys=True, separators=(",", ":"))
        //   def bh(e): return hashlib.sha256(
        //       b"llmlang-semantic-ast/v1\x00" + canon(e).encode()).hexdigest()
        //   bind = lambda i: {"id": i, "kind": "binding"}
        //   e = {"body": {"parameters": ["f64"], "result": "u16", "statements": [
        //       {"kind": "return", "value": {"kind": "float_to_bits",
        //           "operand": {"kind": "float_cast", "operand": bind(0),
        //               "source": "f64", "target": "f16"}, "ty": "f16"}}]},
        //       "encoding_version": 1}
        //   assert bh(e) == "20a5091f053c6c385ea444610a5d8014fbefe86606a9c61116ef4aa11faee552"
        let vector_a = project_body(
            &[("x".into(), BodyType::Float(FloatType::F64))],
            BodyType::Scalar(ScalarType::U16),
            ir(json!([]), json!(["bitcast", "F16", "U16",
                ["float_cast", "F16", ["name", "x"]]])),
        ).unwrap();
        assert_eq!(vector_a.body_hash().unwrap(),
            "20a5091f053c6c385ea444610a5d8014fbefe86606a9c61116ef4aa11faee552");

        //   lit = lambda ty, w: {"bits": {ty: w}, "kind": "float_literal", "ty": ty}
        //   e = {"body": {"parameters": ["f80"], "result": "Option<U64>",
        //       "statements": [
        //       {"condition": {"kind": "float_compare", "left": bind(0),
        //           "operator": "less", "right": lit("f80", {"sign_exponent": 0,
        //               "significand": 0})}, "else_branch": [], "kind": "if",
        //           "then_branch": [{"kind": "return",
        //               "value": {"kind": "option_none", "payload": "u64"}}]},
        //       {"kind": "return", "value": {"kind": "f80_to_integer",
        //           "mode": "checked", "operand": bind(0), "ty": "u64"}}]},
        //       "encoding_version": 1}
        //   assert bh(e) == "9fce53d9c0215dd17b39b0acd2e6c60623030e9c51ac7d0b3476b6da1d9d4a1e"
        // The conversion tail has no proof-IR form yet (the libm conversion
        // calls are a later increment), so the desugared statement body is
        // constructed through the authored interface.
        let vector_b = ScalarBody::normalize(
            &[("x".into(), BodyType::Float(FloatType::F80))],
            BodyType::from_annotation("Option<U64>").unwrap(),
            &[
                AuthoredStatement::If {
                    condition: AuthoredExpression::FloatCompare {
                        operator: Comparison::Less,
                        left: Box::new(AuthoredExpression::Name("x".into())),
                        right: Box::new(AuthoredExpression::FloatLiteral {
                            ty: FloatType::F80,
                            value: "0".into(),
                        }),
                    },
                    then_branch: vec![AuthoredStatement::Return(AuthoredExpression::OptionNone {
                        payload: ScalarType::U64,
                    })],
                    else_branch: Vec::new(),
                },
                AuthoredStatement::Return(AuthoredExpression::F80ToInteger {
                    ty: ScalarType::U64,
                    mode: F80ConversionMode::Checked,
                    operand: Box::new(AuthoredExpression::Name("x".into())),
                }),
            ],
        ).unwrap();
        assert_eq!(vector_b.body_hash().unwrap(),
            "9fce53d9c0215dd17b39b0acd2e6c60623030e9c51ac7d0b3476b6da1d9d4a1e");

        // Historical scalar identities are unchanged by the surface extension.
        let scalar = project_scalar_ir(&[], ScalarType::I64,
            &json!([["return", ["bin", "+", ["i64", 1], ["i64", 2]]]])).unwrap();
        let bytes = encode_body(&serde_json::to_value(AstEnvelope {
            encoding_version: 1, body: scalar,
        }).unwrap()).unwrap();
        assert_eq!(decode_body(&bytes).unwrap()["body"]["parameters"], json!([]));
    }
}
