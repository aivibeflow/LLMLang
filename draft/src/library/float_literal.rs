//! Canonical floating-point literal encoding for the experimental AST.
//! The identity of a float literal is the canonical bit pattern of its
//! format (ADR-043, ADR-047), never the authored decimal spelling. Every
//! decimal spelling is rounded exactly once, directly to the destination
//! format with round-to-nearest, ties-to-even, gradual underflow and the
//! format's overflow rule. Boundary vectors in the tests were cross-checked
//! with an independent exact-arithmetic Python script.

use crate::{invalid, Result};
use num_bigint::BigUint;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;

/// The six admitted binary floating-point formats, named exactly like the
/// proof signature normalization in the server's floating-point frontend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FloatType {
    #[serde(rename = "f16")]
    F16,
    #[serde(rename = "f32")]
    F32,
    #[serde(rename = "f64")]
    F64,
    #[serde(rename = "f80")]
    F80,
    #[serde(rename = "f8e4m3fn")]
    F8E4M3FN,
    #[serde(rename = "f8e5m2")]
    F8E5M2,
}

impl FloatType {
    /// Parse a source or proof type name. The legacy 0.4.3 spellings
    /// normalize to the canonical prefixed names exactly like the proof
    /// signature; unknown names fail closed.
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "F16" => Some(Self::F16),
            "F32" => Some(Self::F32),
            "F64" => Some(Self::F64),
            "F80" => Some(Self::F80),
            "F8E4M3FN" | "E4M3FN" => Some(Self::F8E4M3FN),
            "F8E5M2" | "E5M2" => Some(Self::F8E5M2),
            _ => None,
        }
    }

    /// The exact lowercase wire spellings of the canonical AST surface.
    /// Alternate source spellings are rejected on the wire.
    pub fn from_wire_name(name: &str) -> Option<Self> {
        match name {
            "f16" => Some(Self::F16),
            "f32" => Some(Self::F32),
            "f64" => Some(Self::F64),
            "f80" => Some(Self::F80),
            "f8e4m3fn" => Some(Self::F8E4M3FN),
            "f8e5m2" => Some(Self::F8E5M2),
            _ => None,
        }
    }

    /// The exact canonical CamelCase annotation spelling. The legacy 0.4.3
    /// shorthand names stay admitted by `parse` for historical annotations
    /// but never appear on the canonical surface of a sum type.
    pub fn canonical_annotation(self) -> &'static str {
        match self {
            Self::F16 => "F16",
            Self::F32 => "F32",
            Self::F64 => "F64",
            Self::F80 => "F80",
            Self::F8E4M3FN => "F8E4M3FN",
            Self::F8E5M2 => "F8E5M2",
        }
    }

    /// Strict canonical parse used inside sum payload spellings: the legacy
    /// shorthand names fail closed there.
    pub fn parse_canonical(name: &str) -> Option<Self> {
        match name {
            "F16" => Some(Self::F16),
            "F32" => Some(Self::F32),
            "F64" => Some(Self::F64),
            "F80" => Some(Self::F80),
            "F8E4M3FN" => Some(Self::F8E4M3FN),
            "F8E5M2" => Some(Self::F8E5M2),
            _ => None,
        }
    }
}

/// Canonical bit representation of one float literal. The encoding is fixed
/// per format: U16 for F16, U32 for F32, U64 for F64, the x87 word pair for
/// F80 and U8 for the two FP8 formats. Decimal spellings never enter identity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FloatLiteralBits {
    U8(u8),
    U16(u16),
    U32(u32),
    U64(u64),
    F80 {
        sign_exponent: u16,
        significand: u64,
    },
}

/// Literal rejection reasons. The F80 renderings double as the historical
/// native-lowering diagnostics.
pub(crate) enum LiteralError {
    Length,
    ExponentSyntax,
    ExponentRange,
    Digits,
    Overflow,
}

impl LiteralError {
    pub(crate) fn message(self, name: &str) -> String {
        match self {
            Self::Length => format!("{name} literal exceeds 128 characters"),
            Self::ExponentSyntax => format!("invalid {name} literal exponent"),
            Self::ExponentRange => format!("{name} literal exponent is outside -5000..=5000"),
            Self::Digits => format!("invalid {name} literal"),
            Self::Overflow => format!("{name} literal overflows"),
        }
    }

    /// The fixed F80 diagnostics, preserved verbatim for the native path.
    fn f80_static(self) -> &'static str {
        match self {
            Self::Length => "F80 literal exceeds 128 characters",
            Self::ExponentSyntax => "invalid F80 literal exponent",
            Self::ExponentRange => "F80 literal exponent is outside -5000..=5000",
            Self::Digits => "invalid F80 literal",
            Self::Overflow => "F80 literal overflows",
        }
    }
}

pub(crate) struct BinaryFormat {
    pub(crate) name: &'static str,
    /// Significand precision in bits, including the leading bit.
    pub(crate) precision: u32,
    /// Stored exponent field width.
    pub(crate) exponent_bits: u32,
    /// Unbiased minimum normal exponent (subnormal spacing below).
    pub(crate) min_exponent: i64,
    pub(crate) max_exponent: i64,
    pub(crate) bias: i64,
    pub(crate) overflow: Overflow,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Overflow {
    /// IEEE overflow to signed infinity (F16, F8E5M2, F32, F64).
    Infinity,
    /// Overflow past the finite range yields the canonical NaN. This also
    /// covers rounding onto the reserved top encoding of F8E4M3FN: exactly
    /// 464 rounds to 448 (nearest-even) while larger magnitudes become NaN.
    CanonicalNan,
    /// The format rejects overflowing source literals (F80, ADR-047).
    Reject,
}

pub(crate) const F16_FORMAT: BinaryFormat = BinaryFormat {
    name: "F16",
    precision: 11,
    exponent_bits: 5,
    min_exponent: -14,
    max_exponent: 15,
    bias: 15,
    overflow: Overflow::Infinity,
};
pub(crate) const F32_FORMAT: BinaryFormat = BinaryFormat {
    name: "F32",
    precision: 24,
    exponent_bits: 8,
    min_exponent: -126,
    max_exponent: 127,
    bias: 127,
    overflow: Overflow::Infinity,
};
pub(crate) const F64_FORMAT: BinaryFormat = BinaryFormat {
    name: "F64",
    precision: 53,
    exponent_bits: 11,
    min_exponent: -1022,
    max_exponent: 1023,
    bias: 1023,
    overflow: Overflow::Infinity,
};
pub(crate) const F80_FORMAT: BinaryFormat = BinaryFormat {
    name: "F80",
    precision: 64,
    exponent_bits: 15,
    min_exponent: -16382,
    max_exponent: 16383,
    bias: 16383,
    overflow: Overflow::Reject,
};
pub(crate) const F8E4M3FN_FORMAT: BinaryFormat = BinaryFormat {
    name: "F8E4M3FN",
    precision: 4,
    exponent_bits: 4,
    min_exponent: -6,
    max_exponent: 8,
    bias: 7,
    overflow: Overflow::CanonicalNan,
};
pub(crate) const F8E5M2_FORMAT: BinaryFormat = BinaryFormat {
    name: "F8E5M2",
    precision: 3,
    exponent_bits: 5,
    min_exponent: -14,
    max_exponent: 15,
    bias: 15,
    overflow: Overflow::Infinity,
};

/// The result of exactly rounding one positive rational value to a format's
/// grid. `exponent` is unbiased and `significand` includes the leading bit.
pub(crate) enum Rounded {
    Value(i64, BigUint),
    Infinity,
    CanonicalNan,
}

pub(crate) fn exact_round(
    format: &BinaryFormat,
    mut numerator: BigUint,
    denominator: BigUint,
) -> std::result::Result<Rounded, LiteralError> {
    if numerator.bits() == 0 {
        return Ok(Rounded::Value(0, BigUint::from(0u8)));
    }
    let mut exponent = numerator.bits() as i64 - denominator.bits() as i64;
    let below_power_of_two = if exponent >= 0 {
        numerator.clone() < (denominator.clone() << exponent as usize)
    } else {
        (numerator.clone() << (-exponent) as usize) < denominator
    };
    exponent -= i64::from(below_power_of_two);
    if exponent > format.max_exponent {
        return overflow(format);
    }
    // A subnormal uses the same spacing as the smallest normal.
    let mut exponent = exponent.max(format.min_exponent);
    let shift = (format.precision - 1) as i64 - exponent;
    let mut divisor = denominator;
    if shift >= 0 {
        numerator <<= shift as usize;
    } else {
        divisor <<= (-shift) as usize;
    }
    let mut significand = &numerator / &divisor;
    let remainder = numerator % &divisor;
    match (remainder << 1usize).cmp(&divisor) {
        Ordering::Greater => significand += 1u8,
        Ordering::Equal if significand.bit(0) => significand += 1u8,
        _ => {}
    }
    if significand.bits() > u64::from(format.precision) {
        significand >>= 1usize;
        exponent += 1;
    }
    if exponent > format.max_exponent {
        return overflow(format);
    }
    // In F8E4M3FN the top encoding of the maximum exponent is the reserved
    // NaN slot, not a finite value; landing on it or past it overflows.
    if format.overflow == Overflow::CanonicalNan
        && exponent == format.max_exponent
        && significand == (BigUint::from(1u8) << format.precision) - 1u8
    {
        return Ok(Rounded::CanonicalNan);
    }
    Ok(Rounded::Value(exponent, significand))
}

fn overflow(format: &BinaryFormat) -> std::result::Result<Rounded, LiteralError> {
    match format.overflow {
        Overflow::Reject => Err(LiteralError::Overflow),
        Overflow::Infinity => Ok(Rounded::Infinity),
        Overflow::CanonicalNan => Ok(Rounded::CanonicalNan),
    }
}

/// Check the token before syn removes the optional '+' in its exponent.
/// Keep the normalized digits for the proof IR and canonical projection.
pub fn source_digits(literal: &syn::LitFloat) -> Option<&str> {
    let token = literal.to_string();
    spelling_and_exponent(token.strip_suffix(literal.suffix())?).ok()?;
    Some(literal.base10_digits())
}

/// Literal admission bounds shared by every format: at most 128 characters
/// after discarding underscores and a decimal exponent in -5000..=5000.
fn spelling_and_exponent(spelling: &str) -> std::result::Result<(String, i64), LiteralError> {
    let spelling = spelling.replace('_', "");
    if spelling.len() > 128 {
        return Err(LiteralError::Length);
    }
    let (mantissa, exponent) = spelling
        .split_once(['e', 'E'])
        .map_or((spelling.as_str(), "0"), |(head, tail)| (head, tail));
    let exponent: i32 = exponent.parse().map_err(|_| LiteralError::ExponentSyntax)?;
    if !(-5000..=5000).contains(&exponent) {
        return Err(LiteralError::ExponentRange);
    }
    Ok((mantissa.to_owned(), i64::from(exponent)))
}

/// Validate the mantissa grammar and return its unsigned digit value with
/// the number of fractional digits.
fn decimal_parts(mantissa: &str) -> std::result::Result<(BigUint, i64), LiteralError> {
    if !mantissa.bytes().all(|byte| byte.is_ascii_digit() || byte == b'.')
        || mantissa.matches('.').count() > 1
        || !mantissa.bytes().any(|byte| byte.is_ascii_digit())
    {
        return Err(LiteralError::Digits);
    }
    let fractional_digits = mantissa.split_once('.').map_or(0, |(_, tail)| tail.len());
    let digits = mantissa.replace('.', "");
    let numerator: BigUint = digits.parse().map_err(|_| LiteralError::Digits)?;
    Ok((numerator, i64::try_from(fractional_digits).expect("literal length bound")))
}

fn exact_literal(format: &BinaryFormat, spelling: &str) -> std::result::Result<Rounded, LiteralError> {
    let (mantissa, exponent) = spelling_and_exponent(spelling)?;
    let (mut numerator, fractional_digits) = decimal_parts(&mantissa)?;
    let power = exponent - fractional_digits;
    let scale = BigUint::from(10u8).pow(power.unsigned_abs() as u32);
    let denominator = if power < 0 {
        scale
    } else {
        numerator *= scale;
        BigUint::from(1u8)
    };
    exact_round(format, numerator, denominator)
}

pub(crate) fn encode_words(format: &BinaryFormat, rounded: Rounded) -> std::result::Result<(u16, u64), LiteralError> {
    // Only F80 uses this pair encoding: subnormals keep the integer bit
    // clear and zero encodes as the all-zero pair.
    let Rounded::Value(exponent, significand) = rounded else {
        return Err(LiteralError::Overflow);
    };
    let significand = u64::try_from(significand).expect("rounded significand fits the format");
    let biased_exponent = if significand < 1 << (format.precision - 1) {
        0
    } else {
        (exponent + format.bias) as u16
    };
    Ok((biased_exponent, significand))
}

pub(crate) fn encode_compact(format: &BinaryFormat, rounded: Rounded) -> std::result::Result<u64, LiteralError> {
    let leading: u64 = 1 << (format.precision - 1);
    let all_ones_exponent: u64 = (1 << format.exponent_bits) - 1;
    match rounded {
        Rounded::Infinity => Ok(all_ones_exponent << (format.precision - 1)),
        Rounded::CanonicalNan => {
            Ok((all_ones_exponent << (format.precision - 1)) | (leading - 1))
        }
        Rounded::Value(exponent, significand) => {
            let significand = u64::try_from(significand).expect("rounded significand fits");
            Ok(if significand < leading {
                significand
            } else {
                ((exponent + format.bias) as u64) << (format.precision - 1)
                    | (significand - leading)
            })
        }
    }
}

/// Round one nonnegative decimal spelling directly to F80 and return the
/// canonical word pair `(sign_exponent, significand)` (ADR-047). This is the
/// single shared implementation behind the native F80 literal lowering, so
/// the historical diagnostics and admitted spellings are unchanged.
pub fn encode_f80(spelling: &str) -> std::result::Result<(u16, u64), &'static str> {
    let spelling = spelling.replace('_', "");
    if spelling.len() > 128 {
        return Err("F80 literal exceeds 128 characters");
    }
    let (mantissa, exponent) = spelling.split_once(['e', 'E']).unwrap_or((&spelling, "0"));
    let exponent: i32 = exponent.parse().map_err(|_| "invalid F80 literal exponent")?;
    if !(-5000..=5000).contains(&exponent) {
        return Err("F80 literal exponent is outside -5000..=5000");
    }
    let (mut numerator, fractional_digits) =
        decimal_parts(mantissa).map_err(LiteralError::f80_static)?;
    let power = i64::from(exponent) - fractional_digits;
    let scale = BigUint::from(10u8).pow(power.unsigned_abs() as u32);
    let denominator = if power < 0 {
        scale
    } else {
        numerator *= scale;
        BigUint::from(1u8)
    };
    let rounded = exact_round(&F80_FORMAT, numerator, denominator)
        .map_err(LiteralError::f80_static)?;
    encode_words(&F80_FORMAT, rounded).map_err(|_| "F80 literal overflows")
}

/// Round a decimal spelling to its format's canonical bits. The spelling is
/// the literal's digit text (the sign is excluded; signs are separate
/// operations) with an optional decimal point and exponent. Overflow follows
/// the format: infinity for F16 and F8E5M2, the canonical NaN for F8E4M3FN
/// (exactly 464 still rounds to 448), and an error for F80. F32 and F64 use
/// the correctly rounded native parsers after an exact grammar check.
pub fn encode_literal(ty: FloatType, spelling: &str) -> Result<FloatLiteralBits> {
    let bits = encode_bits(ty, spelling)
        .map_err(|error| invalid(error.message(format_name(ty))))?;
    validate_literal_bits(ty, &bits)?;
    Ok(bits)
}

fn format_name(ty: FloatType) -> &'static str {
    match ty {
        FloatType::F16 => F16_FORMAT.name,
        FloatType::F32 => "F32",
        FloatType::F64 => "F64",
        FloatType::F80 => F80_FORMAT.name,
        FloatType::F8E4M3FN => F8E4M3FN_FORMAT.name,
        FloatType::F8E5M2 => F8E5M2_FORMAT.name,
    }
}

fn encode_bits(
    ty: FloatType,
    spelling: &str,
) -> std::result::Result<FloatLiteralBits, LiteralError> {
    let bits = match ty {
        FloatType::F32 => FloatLiteralBits::U32(parse_native::<f32>(spelling)?.to_bits()),
        FloatType::F64 => FloatLiteralBits::U64(parse_native::<f64>(spelling)?.to_bits()),
        FloatType::F16 => FloatLiteralBits::U16(
            encode_compact(&F16_FORMAT, exact_literal(&F16_FORMAT, spelling)?)? as u16,
        ),
        FloatType::F8E4M3FN => FloatLiteralBits::U8(
            encode_compact(&F8E4M3FN_FORMAT, exact_literal(&F8E4M3FN_FORMAT, spelling)?)? as u8,
        ),
        FloatType::F8E5M2 => FloatLiteralBits::U8(
            encode_compact(&F8E5M2_FORMAT, exact_literal(&F8E5M2_FORMAT, spelling)?)? as u8,
        ),
        FloatType::F80 => {
            let (sign_exponent, significand) =
                encode_words(&F80_FORMAT, exact_literal(&F80_FORMAT, spelling)?)?;
            FloatLiteralBits::F80 { sign_exponent, significand }
        }
    };
    Ok(bits)
}

/// Validate, then parse a native binary32/binary64 literal from its exact
/// decimal text. The grammar check must run before `parse` so that
/// non-numeric spellings never reach the parser.
fn parse_native<T: NativeParse>(spelling: &str) -> std::result::Result<T, LiteralError> {
    let (mantissa, exponent) = spelling_and_exponent(spelling)?;
    let (digits, fractional_digits) = decimal_parts(&mantissa)?;
    let mut text = digits.to_string();
    if fractional_digits > 0 {
        // BigUint normalization can drop leading zeros, so restore the
        // integer part before inserting the decimal point.
        while text.len() <= fractional_digits as usize {
            text.insert(0, '0');
        }
        text.insert(text.len() - fractional_digits as usize, '.');
    }
    if exponent != 0 {
        text.push('e');
        text.push_str(&exponent.to_string());
    }
    T::parse(&text).ok_or(LiteralError::Digits)
}

trait NativeParse: Sized {
    fn parse(text: &str) -> Option<Self>;
}

impl NativeParse for f32 {
    fn parse(text: &str) -> Option<Self> {
        text.parse::<f32>().ok().filter(|value| !value.is_nan())
    }
}

impl NativeParse for f64 {
    fn parse(text: &str) -> Option<Self> {
        text.parse::<f64>().ok().filter(|value| !value.is_nan())
    }
}

/// Strict validation of literal bits against the declared format. Only
/// canonical, decimal-reachable patterns are admitted: the sign bit is clear,
/// NaN payloads are rejected where a decimal literal cannot produce them and
/// F80 words follow the canonical x87 integer-bit rule.
pub fn validate_literal_bits(ty: FloatType, bits: &FloatLiteralBits) -> Result<()> {
    let mismatch = || invalid("float literal bits do not match the declared format");
    let noncanonical = || invalid("noncanonical float literal bit pattern");
    match (ty, bits) {
        (FloatType::F16, FloatLiteralBits::U16(word)) => {
            if word & 0x8000 != 0 {
                return Err(noncanonical());
            }
            if word & 0x7C00 == 0x7C00 && *word != 0x7C00 {
                return Err(noncanonical());
            }
        }
        (FloatType::F32, FloatLiteralBits::U32(word)) => {
            if word & 0x8000_0000 != 0 {
                return Err(noncanonical());
            }
            if word & 0x7F80_0000 == 0x7F80_0000 && *word != 0x7F80_0000 {
                return Err(noncanonical());
            }
        }
        (FloatType::F64, FloatLiteralBits::U64(word)) => {
            if word & 0x8000_0000_0000_0000 != 0 {
                return Err(noncanonical());
            }
            if word & 0x7FF0_0000_0000_0000 == 0x7FF0_0000_0000_0000
                && *word != 0x7FF0_0000_0000_0000
            {
                return Err(noncanonical());
            }
        }
        (FloatType::F8E4M3FN, FloatLiteralBits::U8(word)) => {
            if word & 0x80 != 0 {
                return Err(noncanonical());
            }
        }
        (FloatType::F8E5M2, FloatLiteralBits::U8(word)) => {
            if word & 0x80 != 0 {
                return Err(noncanonical());
            }
            if word & 0x7C == 0x7C && *word != 0x7C {
                return Err(noncanonical());
            }
        }
        (FloatType::F80, FloatLiteralBits::F80 { sign_exponent, significand }) => {
            if sign_exponent & 0x8000 != 0 {
                return Err(noncanonical());
            }
            let integer_bit = 1u64 << 63;
            match *sign_exponent {
                0 => {
                    if significand & integer_bit != 0 {
                        return Err(noncanonical());
                    }
                }
                1..=32766 => {
                    if significand & integer_bit == 0 {
                        return Err(noncanonical());
                    }
                }
                _ => return Err(noncanonical()),
            }
        }
        _ => return Err(mismatch()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Independent exact-arithmetic verification: every expected value in
    /// this module was produced by a Python script using `fractions.Fraction`
    /// with explicit nearest-even rounding, written independently of this
    /// implementation.
    #[test]
    fn f80_words_match_documented_boundaries() {
        // Python: Fraction("1") rounds to exponent 0, significand 2**63.
        assert_eq!(encode_f80("1.0").unwrap(), (16383, 0x8000_0000_0000_0000));
        assert_eq!(encode_f80("0").unwrap(), (0, 0));
        assert_eq!(encode_f80("0.5").unwrap(), (16382, 0x8000_0000_0000_0000));
        assert_eq!(encode_f80("-1.0"), Err("invalid F80 literal"));
        assert_eq!(
            encode_f80("1e5001"),
            Err("F80 literal exponent is outside -5000..=5000")
        );
        assert_eq!(encode_f80("1e5000"), Err("F80 literal overflows"));
        assert_eq!(encode_f80("2e4932"), Err("F80 literal overflows"));
        // Subnormals through short spellings; the exact decimal of the
        // smallest subnormal 2**-16445 exceeds the 128-character bound.
        assert_eq!(encode_f80("5e-4932").unwrap(), (1, 13_716_670_257_054_136_241));
        assert_eq!(encode_f80("3e-4932").unwrap(), (0, 8_230_002_154_232_481_745));
        assert_eq!(encode_f80("2e-4951").unwrap(), (0, 1));
        assert_eq!(encode_f80("1e-4951").unwrap(), (0, 0));
        assert_eq!(encode_f80("1e4932").unwrap(), (32766, 15_504_964_057_600_816_845));
    }

    #[test]
    fn compact_formats_match_python_verified_boundaries() {
        let bits = |ty, spelling| match encode_literal(ty, spelling).unwrap() {
            FloatLiteralBits::U8(word) => word as u64,
            FloatLiteralBits::U16(word) => u64::from(word),
            FloatLiteralBits::U32(word) => u64::from(word),
            FloatLiteralBits::U64(word) => word,
            other => panic!("unexpected bits {other:?}"),
        };
        // F16: max finite, nearest-even overflow tie, exact subnormals.
        assert_eq!(bits(FloatType::F16, "65504"), 0x7bff);
        assert_eq!(bits(FloatType::F16, "65519"), 0x7bff);
        assert_eq!(bits(FloatType::F16, "65520"), 0x7c00);
        assert_eq!(bits(FloatType::F16, "1e999"), 0x7c00);
        assert_eq!(bits(FloatType::F16, "0.000000059604644775390625"), 1);
        assert_eq!(bits(FloatType::F16, "0.0000000298023223876953125"), 0);
        assert_eq!(bits(FloatType::F16, "0.0000000894069671636276152587890625"), 2);
        assert_eq!(bits(FloatType::F16, "0.5"), 0x3800);
        // F8E4M3FN: exactly 464 rounds to 448, larger magnitudes become the
        // canonical NaN, ties round to even.
        assert_eq!(bits(FloatType::F8E4M3FN, "448"), 0x7e);
        assert_eq!(bits(FloatType::F8E4M3FN, "464"), 0x7e);
        assert_eq!(bits(FloatType::F8E4M3FN, "465"), 0x7f);
        assert_eq!(bits(FloatType::F8E4M3FN, "480"), 0x7f);
        assert_eq!(bits(FloatType::F8E4M3FN, "1e99"), 0x7f);
        assert_eq!(bits(FloatType::F8E4M3FN, "416"), 0x7d);
        assert_eq!(bits(FloatType::F8E4M3FN, "0.001953125"), 1);
        assert_eq!(bits(FloatType::F8E4M3FN, "0.0009765625"), 0);
        assert_eq!(bits(FloatType::F8E4M3FN, "0.0029296875"), 2);
        assert_eq!(bits(FloatType::F8E4M3FN, "0.5"), 0x30);
        // F8E5M2: nearest-even overflow to infinity.
        assert_eq!(bits(FloatType::F8E5M2, "57344"), 0x7b);
        assert_eq!(bits(FloatType::F8E5M2, "61439"), 0x7b);
        assert_eq!(bits(FloatType::F8E5M2, "61440"), 0x7c);
        assert_eq!(bits(FloatType::F8E5M2, "49152"), 0x7a);
        assert_eq!(bits(FloatType::F8E5M2, "1e99"), 0x7c);
        assert_eq!(bits(FloatType::F8E5M2, "0.0000152587890625"), 1);
        // F32 and F64: the native parsers are correctly rounded; Python
        // Fraction rounding confirms the sampled boundaries.
        assert_eq!(bits(FloatType::F32, "0.5"), 0x3f00_0000);
        assert_eq!(bits(FloatType::F32, "1.5"), 0x3fc0_0000);
        assert_eq!(bits(FloatType::F32, "1e-45"), 1);
        assert_eq!(bits(FloatType::F32, "1e39"), 0x7f80_0000);
        assert_eq!(bits(FloatType::F32, "3.4028235e38"), 0x7f7f_ffff);
        assert_eq!(bits(FloatType::F64, "1"), 0x3ff0_0000_0000_0000);
        assert_eq!(bits(FloatType::F64, "5e-324"), 1);
        assert_eq!(bits(FloatType::F64, "1e309"), 0x7ff0_0000_0000_0000);
        assert_eq!(bits(FloatType::F64, "1.7976931348623157e308"), 0x7fef_ffff_ffff_ffff);
        assert_eq!(bits(FloatType::F64, "2.2250738585072011e-308"), 0x000f_ffff_ffff_ffff);
        assert_eq!(bits(FloatType::F64, "2.2250738585072014e-308"), 0x0010_0000_0000_0000);
        // Invalid spellings fail closed for every format.
        for (ty, name) in [
            (FloatType::F16, "F16"),
            (FloatType::F32, "F32"),
            (FloatType::F64, "F64"),
            (FloatType::F80, "F80"),
            (FloatType::F8E4M3FN, "F8E4M3FN"),
            (FloatType::F8E5M2, "F8E5M2"),
        ] {
            assert!(encode_literal(ty, "-1").is_err(), "{name}");
            assert!(encode_literal(ty, "1e5001").is_err(), "{name}");
            assert!(encode_literal(ty, "").is_err(), "{name}");
            assert!(encode_literal(ty, "nan").is_err(), "{name}");
        }
        for (digits, valid) in [(125, true), (126, false)] {
            let token = format!("1e+{}f80", "_0".repeat(digits));
            let literal = syn::parse_str::<syn::LitFloat>(&token).unwrap();
            assert_eq!(source_digits(&literal).is_some(), valid);
        }
        assert!(encode_literal(FloatType::F80, "2e4932").is_err());
        assert!(encode_literal(FloatType::F80, "1e5000").is_err());
        assert!(encode_literal(FloatType::F8E4M3FN, "1e5000").is_ok());
        assert!(encode_literal(FloatType::F16, "1e5000").is_ok());
    }

    #[test]
    fn same_value_spellings_agree_across_all_formats() {
        for ty in [
            FloatType::F16,
            FloatType::F32,
            FloatType::F64,
            FloatType::F80,
            FloatType::F8E4M3FN,
            FloatType::F8E5M2,
        ] {
            let first = encode_literal(ty, "1").unwrap();
            for spelling in ["1.0", "1e0", "10e-1", "0.1e1", "1_0e-1"] {
                assert_eq!(encode_literal(ty, spelling).unwrap(), first, "{ty:?} {spelling}");
            }
            let zero = encode_literal(ty, "0").unwrap();
            for spelling in ["0.0", "0e10", "0.000e-5"] {
                assert_eq!(encode_literal(ty, spelling).unwrap(), zero, "{ty:?} {spelling}");
            }
            assert_ne!(first, zero);
        }
    }

    #[test]
    fn literal_bits_validate_canonical_patterns_only() {
        assert!(validate_literal_bits(FloatType::F16, &FloatLiteralBits::U16(0x7C00)).is_ok());
        assert!(validate_literal_bits(FloatType::F16, &FloatLiteralBits::U16(0x7E00)).is_err());
        assert!(validate_literal_bits(FloatType::F16, &FloatLiteralBits::U16(0xFC00)).is_err());
        assert!(validate_literal_bits(FloatType::F8E4M3FN, &FloatLiteralBits::U8(0x7F)).is_ok());
        assert!(validate_literal_bits(FloatType::F8E4M3FN, &FloatLiteralBits::U8(0xFF)).is_err());
        assert!(validate_literal_bits(FloatType::F8E5M2, &FloatLiteralBits::U8(0x7C)).is_ok());
        assert!(validate_literal_bits(FloatType::F8E5M2, &FloatLiteralBits::U8(0x7E)).is_err());
        assert!(validate_literal_bits(
            FloatType::F80,
            &FloatLiteralBits::F80 { sign_exponent: 0x7FFF, significand: 0xC000_0000_0000_0000 }
        )
        .is_err());
        assert!(validate_literal_bits(
            FloatType::F80,
            &FloatLiteralBits::F80 { sign_exponent: 0, significand: 1 << 63 }
        )
        .is_err());
        assert!(validate_literal_bits(
            FloatType::F80,
            &FloatLiteralBits::F80 { sign_exponent: 1, significand: 1 }
        )
        .is_err());
        assert!(validate_literal_bits(FloatType::F16, &FloatLiteralBits::U32(1)).is_err());
    }
}
