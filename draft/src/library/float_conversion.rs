//! Reference conversion semantics for the experimental canonical AST
//! conversion nodes (ADR-043, ADR-047). Every numeric floating-point
//! conversion rounds the exact source value once, directly in the
//! destination format, with round-to-nearest ties-to-even, gradual
//! underflow and the destination's overflow rule: signed infinity for
//! F16, F8E5M2, F32 and F64, and the positive canonical NaN for F8E4M3FN
//! (an exact magnitude of 464 still rounds to 448 with the input sign,
//! larger magnitudes become NaN). Signed zeros keep their sign; a NaN
//! input yields the destination's positive canonical NaN. Bit
//! reinterpretation never rounds: to_bits/from_bits and the F80 word
//! operations preserve patterns exactly, and word casts keep the low
//! bits when narrowing, extend by the source signedness when widening
//! (equal-width casts keep every bit regardless of signedness).
//!
//! This module is the checked reference used by the canonical AST
//! boundary tests and by future replay lowering; it defines no wire
//! format of its own. Boundary expectations in the tests were
//! cross-checked with an independent Python exact-arithmetic script
//! (fractions.Fraction, nearest-even, struct packing for the encodings).

use crate::canonical_ast::{ScalarType, WordType};
use crate::float_literal::{
    encode_compact, encode_words, exact_round, BinaryFormat, FloatLiteralBits, FloatType, LiteralError,
    Overflow, Rounded, F16_FORMAT, F32_FORMAT, F64_FORMAT, F80_FORMAT, F8E4M3FN_FORMAT, F8E5M2_FORMAT,
};
use crate::{invalid, Result};
use num_bigint::BigUint;

fn format_of(ty: FloatType) -> &'static BinaryFormat {
    match ty {
        FloatType::F16 => &F16_FORMAT,
        FloatType::F32 => &F32_FORMAT,
        FloatType::F64 => &F64_FORMAT,
        FloatType::F80 => &F80_FORMAT,
        FloatType::F8E4M3FN => &F8E4M3FN_FORMAT,
        FloatType::F8E5M2 => &F8E5M2_FORMAT,
    }
}

/// The positive canonical NaN of each format. Arithmetic and conversion NaN
/// results use these encodings; their sign bits stay clear (ADR-043, ADR-047).
fn canonical_nan(ty: FloatType) -> FloatLiteralBits {
    match ty {
        FloatType::F16 => FloatLiteralBits::U16(0x7e00),
        FloatType::F32 => FloatLiteralBits::U32(0x7fc0_0000),
        FloatType::F64 => FloatLiteralBits::U64(0x7ff8_0000_0000_0000),
        FloatType::F8E4M3FN => FloatLiteralBits::U8(0x7f),
        FloatType::F8E5M2 => FloatLiteralBits::U8(0x7e),
        FloatType::F80 => FloatLiteralBits::F80 {
            sign_exponent: 0x7fff,
            significand: 0xc000_0000_0000_0000,
        },
    }
}

/// One decoded source value. The finite form carries the exact rational
/// `significand x 2^exponent` together with its sign.
struct Decoded {
    negative: bool,
    class: Class,
}

enum Class {
    Zero,
    Finite(i64, BigUint),
    Infinity,
    NotNumber,
}

/// Validate and decode any encoding of the declared format, including the
/// signed zeros, signed infinities and NaN payloads that a conversion result
/// of another format can carry. Only noncanonical F80 word pairs are invalid.
fn decode(ty: FloatType, bits: &FloatLiteralBits) -> Result<Decoded> {
    let mismatch = || invalid("float conversion bits do not match the declared format");
    let noncanonical = || invalid("noncanonical float encoding in a conversion source");
    let finite = |negative: bool, exponent: i64, significand: u64| Decoded {
        negative,
        class: Class::Finite(exponent, BigUint::from(significand)),
    };
    let unsigned = |negative: bool, class: Class| Decoded { negative, class };
    let decoded = match (ty, bits) {
        (FloatType::F16, FloatLiteralBits::U16(word)) => {
            let (negative, exponent, fraction) = (*word & 0x8000 != 0, (word >> 10) & 0x1f, u64::from(word & 0x3ff));
            match (exponent, fraction) {
                (0, 0) => unsigned(negative, Class::Zero),
                (0, f) => finite(negative, 1 - 15 - 10, f),
                (31, 0) => unsigned(negative, Class::Infinity),
                (31, _) => unsigned(negative, Class::NotNumber),
                (e, f) => finite(negative, i64::from(e) - 15 - 10, f | (1 << 10)),
            }
        }
        (FloatType::F32, FloatLiteralBits::U32(word)) => {
            let (negative, exponent, fraction) =
                (*word & 0x8000_0000 != 0, (word >> 23) & 0xff, u64::from(word & 0x007f_ffff));
            match (exponent, fraction) {
                (0, 0) => unsigned(negative, Class::Zero),
                (0, f) => finite(negative, 1 - 127 - 23, f),
                (255, 0) => unsigned(negative, Class::Infinity),
                (255, _) => unsigned(negative, Class::NotNumber),
                (e, f) => finite(negative, i64::from(e) - 127 - 23, f | (1 << 23)),
            }
        }
        (FloatType::F64, FloatLiteralBits::U64(word)) => {
            let (negative, exponent, fraction) = (
                *word & 0x8000_0000_0000_0000 != 0,
                (word >> 52) & 0x7ff,
                word & 0x000f_ffff_ffff_ffff,
            );
            match (exponent, fraction) {
                (0, 0) => unsigned(negative, Class::Zero),
                (0, f) => finite(negative, 1 - 1023 - 52, f),
                (2047, 0) => unsigned(negative, Class::Infinity),
                (2047, _) => unsigned(negative, Class::NotNumber),
                (e, f) => finite(negative, e as i64 - 1023 - 52, f | (1 << 52)),
            }
        }
        (FloatType::F8E4M3FN, FloatLiteralBits::U8(word)) => {
            let (negative, exponent, fraction) = (*word & 0x80 != 0, (word >> 3) & 0xf, u64::from(word & 0x7));
            // F8E4M3FN has no infinities: both reserved top encodings are NaN.
            match (exponent, fraction) {
                (0, 0) => unsigned(negative, Class::Zero),
                (0, f) => finite(negative, 1 - 7 - 3, f),
                (15, _) => unsigned(negative, Class::NotNumber),
                (e, f) => finite(negative, i64::from(e) - 7 - 3, f | (1 << 3)),
            }
        }
        (FloatType::F8E5M2, FloatLiteralBits::U8(word)) => {
            let (negative, exponent, fraction) = (*word & 0x80 != 0, (word >> 2) & 0x1f, u64::from(word & 0x3));
            match (exponent, fraction) {
                (0, 0) => unsigned(negative, Class::Zero),
                (0, f) => finite(negative, 1 - 15 - 2, f),
                (31, 0) => unsigned(negative, Class::Infinity),
                (31, _) => unsigned(negative, Class::NotNumber),
                (e, f) => finite(negative, i64::from(e) - 15 - 2, f | (1 << 2)),
            }
        }
        (
            FloatType::F80,
            FloatLiteralBits::F80 {
                sign_exponent,
                significand,
            },
        ) => {
            let (negative, biased) = (*sign_exponent & 0x8000 != 0, *sign_exponent & 0x7fff);
            let integer_bit = 1u64 << 63;
            match biased {
                0 => {
                    if significand & integer_bit != 0 {
                        return Err(noncanonical());
                    }
                    if *significand == 0 {
                        unsigned(negative, Class::Zero)
                    } else {
                        finite(negative, 1 - 16383 - 63, *significand)
                    }
                }
                0x7fff => {
                    if significand & integer_bit == 0 {
                        return Err(noncanonical());
                    }
                    if *significand == integer_bit {
                        unsigned(negative, Class::Infinity)
                    } else {
                        unsigned(negative, Class::NotNumber)
                    }
                }
                1..=0x7ffe => {
                    if significand & integer_bit == 0 {
                        return Err(noncanonical());
                    }
                    finite(negative, i64::from(biased) - 16383 - 63, *significand)
                }
                _ => return Err(noncanonical()),
            }
        }
        _ => return Err(mismatch()),
    };
    Ok(decoded)
}

/// Encode a rounded positive magnitude together with its sign. The canonical
/// NaN keeps a clear sign bit; zero and infinity preserve the input sign.
fn encode_target(ty: FloatType, rounded: Rounded, negative: bool) -> Result<FloatLiteralBits> {
    match ty {
        FloatType::F80 => {
            // F80 rounding itself rejects overflow, but an infinite source
            // (and only it) reaches the F80 target as infinity; a canonical
            // NaN never reaches an F80 target because the format has no
            // reserved finite slot to round onto.
            let (sign_exponent, significand) = match rounded {
                Rounded::Infinity => (0x7fff, 1u64 << 63),
                Rounded::CanonicalNan => return Ok(canonical_nan(FloatType::F80)),
                Rounded::Value(..) => encode_words(&F80_FORMAT, rounded)
                    .map_err(|error: LiteralError| invalid(error.message("F80")))?,
            };
            Ok(FloatLiteralBits::F80 {
                sign_exponent: if negative { sign_exponent | 0x8000 } else { sign_exponent },
                significand,
            })
        }
        other => {
            let keep_sign = !matches!(rounded, Rounded::CanonicalNan);
            let format = format_of(other);
            let pattern = encode_compact(format, rounded)
                .map_err(|error: LiteralError| invalid(error.message(format.name)))?;
            let sign_bit = 1u64 << (format.precision + format.exponent_bits - 1);
            let pattern = if negative && keep_sign { pattern | sign_bit } else { pattern };
            Ok(match other {
                FloatType::F16 => FloatLiteralBits::U16(pattern as u16),
                FloatType::F32 => FloatLiteralBits::U32(pattern as u32),
                FloatType::F64 => FloatLiteralBits::U64(pattern),
                FloatType::F8E4M3FN | FloatType::F8E5M2 => FloatLiteralBits::U8(pattern as u8),
                FloatType::F80 => unreachable!("F80 uses the word pair encoding"),
            })
        }
    }
}

/// Convert one exact float encoding to another format. The source value is
/// rounded once, directly in the destination format (roundTiesToEven, with
/// gradual underflow and the destination overflow rule). Signed zeros keep
/// their sign, infinities map to the destination infinity where the format
/// has one (F8E4M3FN has none and yields the canonical NaN), and every NaN
/// input yields the destination's positive canonical NaN. This is the
/// reference behind the `float_cast` node and the `rounds_to` contract
/// semantics.
pub fn convert_bits(source: FloatType, bits: &FloatLiteralBits, target: FloatType) -> Result<FloatLiteralBits> {
    let decoded = decode(source, bits)?;
    match decoded.class {
        Class::NotNumber => Ok(canonical_nan(target)),
        Class::Infinity => {
            if format_of(target).overflow == Overflow::CanonicalNan {
                Ok(canonical_nan(target))
            } else {
                encode_target(target, Rounded::Infinity, decoded.negative)
            }
        }
        Class::Zero => encode_target(target, Rounded::Value(0, BigUint::from(0u8)), decoded.negative),
        Class::Finite(exponent, significand) => {
            let (numerator, denominator) = if exponent >= 0 {
                (significand << exponent as usize, BigUint::from(1u8))
            } else {
                (significand, BigUint::from(1u8) << (-exponent) as usize)
            };
            let rounded = exact_round(format_of(target), numerator, denominator)
                .map_err(|error: LiteralError| invalid(error.message(format_of(target).name)))?;
            encode_target(target, rounded, decoded.negative)
        }
    }
}

fn payload_width(payload: ScalarType) -> Result<(u32, bool)> {
    let (width, signed) = match payload {
        ScalarType::I8 => (8, true),
        ScalarType::I16 => (16, true),
        ScalarType::I32 => (32, true),
        ScalarType::I64 => (64, true),
        ScalarType::U8 => (8, false),
        ScalarType::U16 => (16, false),
        ScalarType::U32 => (32, false),
        ScalarType::Usize => (64, false),
        ScalarType::U64 => (64, false),
        ScalarType::Bool | ScalarType::IWord | ScalarType::UWord => {
            return Err(invalid("F80 integer conversions require a fixed-width integer target"))
        }
    };
    Ok((width, signed))
}

/// The magnitude of one decoded F80 value as an exact integer, or `None` for
/// specials and fractional values. Zero decodes as the integral zero.
fn f80_integral_magnitude(sign_exponent: u16, significand: u64) -> Result<Option<(bool, BigUint)>> {
    let decoded = decode(
        FloatType::F80,
        &FloatLiteralBits::F80 {
            sign_exponent,
            significand,
        },
    )?;
    let (exponent, magnitude) = match decoded.class {
        Class::Finite(exponent, significand) => (exponent, significand),
        Class::Zero => return Ok(Some((decoded.negative, BigUint::from(0u8)))),
        _ => return Ok(None),
    };
    let magnitude = if exponent >= 0 {
        magnitude << exponent as usize
    } else {
        let drop = (-exponent) as usize;
        if &magnitude % &(BigUint::from(1u8) << drop) != BigUint::from(0u8) {
            return Ok(None);
        }
        magnitude >> drop
    };
    Ok(Some((decoded.negative, magnitude)))
}

fn magnitude_word(magnitude: &BigUint) -> u128 {
    let mut word = 0u128;
    for (index, byte) in magnitude.to_bytes_le().iter().enumerate().take(16) {
        word |= u128::from(*byte) << (8 * index);
    }
    word
}

/// The `fits_<integer>` precondition of the proof-only F80-to-integer
/// conversion: the truncated operand must be a finite integral value in the
/// destination range `[-2^(W-1), 2^(W-1))` signed or `[0, 2^W)` unsigned
/// (ADR-047). NaN, infinity, fractional values and out-of-range magnitudes
/// do not fit; the proof mode inserts no runtime range check.
pub fn f80_fits_integer(payload: ScalarType, sign_exponent: u16, significand: u64) -> Result<bool> {
    Ok(f80_checked_integer(payload, sign_exponent, significand)?.is_some())
}

/// The checked F80-to-integer conversion: `Some(value)` exactly when the
/// `fits_<integer>` predicate holds, `None` otherwise, including on NaN and
/// infinity. The runtime check is ordinary LLMLang and the
/// `checked_integral_conversion(value, result)` contract observes both the
/// tag and the integer payload (ADR-047).
pub fn f80_checked_integer(payload: ScalarType, sign_exponent: u16, significand: u64) -> Result<Option<i128>> {
    let (width, signed) = payload_width(payload)?;
    let Some((negative, magnitude)) = f80_integral_magnitude(sign_exponent, significand)? else {
        return Ok(None);
    };
    if negative {
        if magnitude == BigUint::from(0u8) {
            // Both F80 zeros equal integer zero.
            return Ok(Some(0));
        }
        if !signed {
            return Ok(None);
        }
        let minimum_magnitude = BigUint::from(1u8) << (width - 1);
        if magnitude > minimum_magnitude {
            return Ok(None);
        }
        return Ok(Some(-(magnitude_word(&magnitude) as i128)));
    }
    let limit = if signed {
        BigUint::from(1u8) << (width - 1)
    } else {
        BigUint::from(1u8) << width
    };
    if magnitude >= limit {
        return Ok(None);
    }
    Ok(Some(magnitude_word(&magnitude) as i128))
}

/// Widen one fixed-width integer exactly to F80. The 64-bit significand
/// preserves every value of the eight fixed-width integer types, including
/// `U64`'s maximum (ADR-047).
pub fn widen_integer_to_f80(payload: ScalarType, value: i128) -> Result<(u16, u64)> {
    let (width, signed) = payload_width(payload)?;
    let (low, high) = if signed {
        (-(1_i128 << (width - 1)), (1_i128 << (width - 1)) - 1)
    } else {
        (0, (1_i128 << width) - 1)
    };
    if !(low..=high).contains(&value) {
        return Err(invalid("integer value is outside the declared payload range"));
    }
    let magnitude = value.unsigned_abs();
    if magnitude == 0 {
        return Ok((0, 0));
    }
    let bits = 128 - magnitude.leading_zeros();
    let significand = u64::try_from(magnitude << (64 - bits))
        .map_err(|_| invalid("integer magnitude does not fit the F80 significand"))?;
    let sign_exponent = ((bits - 1 + 16383) as u16) | if value < 0 { 0x8000 } else { 0 };
    Ok((sign_exponent, significand))
}

/// The word-cast semantics: equal widths keep every bit (regardless of
/// signedness), narrowing keeps the low target bits, and widening extends by
/// the source signedness. A width change with mismatched signedness is
/// rejected, mirroring the node admission.
pub fn convert_word(source: WordType, bits: u128, target: WordType) -> Result<u128> {
    let source_width = source.width() as usize;
    if source_width < 128 && bits >= (1u128 << source_width) {
        return Err(invalid("word cast bits do not fit the declared source width"));
    }
    let target_width = target.width() as usize;
    match target_width.cmp(&source_width) {
        std::cmp::Ordering::Equal => Ok(bits),
        std::cmp::Ordering::Less => Ok(bits & ((1u128 << target_width) - 1)),
        std::cmp::Ordering::Greater => {
            if source.signed() != target.signed() {
                return Err(invalid("width-changing word casts require matching signedness"));
            }
            if !source.signed() || bits >> (source_width - 1) == 0 {
                return Ok(bits);
            }
            // Sign-extend within the target width: shift the sign bit to the
            // top and arithmetic-shift it back down, then keep the target's
            // low bits. The signed target is at most 64 bits wide, so the
            // final mask never shifts past the u128 width.
            let shift = 128 - source_width;
            Ok(((((bits << shift) as i128) >> shift) as u128) & ((1u128 << target_width) - 1))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Independent exact-arithmetic verification: every expected value in
    /// this module was produced by a Python script using `fractions.Fraction`
    /// with explicit nearest-even rounding over the exact rational value of
    /// the source encoding, then repacked into the destination encoding.
    fn bits_of(ty: FloatType, spelling: &str) -> FloatLiteralBits {
        crate::float_literal::encode_literal(ty, spelling).unwrap()
    }

    fn convert(ty: FloatType, spelling: &str, target: FloatType) -> FloatLiteralBits {
        convert_bits(ty, &bits_of(ty, spelling), target).unwrap()
    }

    fn words(ty: FloatType, spelling: &str) -> (u16, u64) {
        match convert(ty, spelling, FloatType::F80) {
            FloatLiteralBits::F80 {
                sign_exponent,
                significand,
            } => (sign_exponent, significand),
            other => panic!("expected F80 words: {other:?}"),
        }
    }

    #[test]
    fn float_cast_rounds_once_in_destination() {
        // Python: Fraction("464") rounds exactly onto 448 in F8E4M3FN
        // (nearest-even across the reserved slot boundary) -> 0x7e, and
        // -464 keeps the input sign -> 0xfe; Fraction("465") rounds past
        // the finite range -> the positive canonical NaN 0x7f.
        assert_eq!(convert(FloatType::F64, "464", FloatType::F8E4M3FN), FloatLiteralBits::U8(0x7e));
        assert_eq!(convert(FloatType::F64, "465", FloatType::F8E4M3FN), FloatLiteralBits::U8(0x7f));
        assert_eq!(convert(FloatType::F32, "480", FloatType::F8E4M3FN), FloatLiteralBits::U8(0x7f));
        assert_eq!(convert(FloatType::F64, "416", FloatType::F8E4M3FN), FloatLiteralBits::U8(0x7d));
        let negative_464 = FloatLiteralBits::U64((1u64 << 63) | 0x407d_0000_0000_0000);
        assert_eq!(
            convert_bits(FloatType::F64, &negative_464, FloatType::F8E4M3FN).unwrap(),
            FloatLiteralBits::U8(0xfe),
            "exactly -464 rounds to -448"
        );
        // F16 overflow boundary: magnitudes at or above 65520 become signed
        // infinity; the source sign is preserved.
        assert_eq!(convert(FloatType::F64, "65519", FloatType::F16), FloatLiteralBits::U16(0x7bff));
        assert_eq!(convert(FloatType::F64, "65520", FloatType::F16), FloatLiteralBits::U16(0x7c00));
        assert_eq!(convert(FloatType::F64, "65521", FloatType::F16), FloatLiteralBits::U16(0x7c00));
        let negative_infinity = FloatLiteralBits::U32((1u32 << 31) | 0x7f80_0000);
        assert_eq!(
            convert_bits(FloatType::F32, &negative_infinity, FloatType::F16).unwrap(),
            FloatLiteralBits::U16(0xfc00)
        );
        // F8E5M2 overflow: magnitudes at or above 61440 become signed infinity.
        assert_eq!(convert(FloatType::F64, "61439", FloatType::F8E5M2), FloatLiteralBits::U8(0x7b));
        assert_eq!(convert(FloatType::F64, "61440", FloatType::F8E5M2), FloatLiteralBits::U8(0x7c));
        // F32 overflow rounds once, directly to signed infinity in F16.
        assert_eq!(convert(FloatType::F32, "1e39", FloatType::F16), FloatLiteralBits::U16(0x7c00));
        // Widening keeps finite values exact (Python: struct repacking).
        assert_eq!(convert(FloatType::F16, "1", FloatType::F32), FloatLiteralBits::U32(0x3f80_0000));
        assert_eq!(convert(FloatType::F32, "1.5", FloatType::F64), FloatLiteralBits::U64(0x3ff8_0000_0000_0000));
        assert_eq!(
            convert(FloatType::F64, "1.5", FloatType::F80),
            FloatLiteralBits::F80 {
                sign_exponent: 16383,
                significand: 0xc000_0000_0000_0000
            }
        );
        // Narrowing rounds once: F80 1e4932 overflows F64 to +infinity.
        assert_eq!(convert(FloatType::F80, "1e4932", FloatType::F64), FloatLiteralBits::U64(0x7ff0_0000_0000_0000));
        // F80 subnormal narrowing into F16 gradual underflow (Python: the
        // exact value of the 5e-4932 encoding sits far below 2^-25).
        assert_eq!(convert(FloatType::F80, "5e-4932", FloatType::F16), FloatLiteralBits::U16(0));
        // A F32 tie rounds to even in F16 (Python: 16392 lies exactly between
        // 16384 and 16400; 16384 has the even significand 1024).
        assert_eq!(convert(FloatType::F32, "16392", FloatType::F16), FloatLiteralBits::U16(0x7400));
        assert_eq!(convert(FloatType::F32, "16396", FloatType::F16), FloatLiteralBits::U16(0x7401));
        // NaN inputs map to the destination's positive canonical NaN.
        for (source, word) in [
            (FloatType::F16, FloatLiteralBits::U16(0x7e01)),
            (FloatType::F32, FloatLiteralBits::U32(0x7f80_0001)),
            (FloatType::F64, FloatLiteralBits::U64(0x7ff0_0000_0000_0001)),
            (FloatType::F8E4M3FN, FloatLiteralBits::U8(0x7f)),
        ] {
            let targets = [
                (FloatType::F16, FloatLiteralBits::U16(0x7e00)),
                (FloatType::F8E4M3FN, FloatLiteralBits::U8(0x7f)),
                (FloatType::F8E5M2, FloatLiteralBits::U8(0x7e)),
                (FloatType::F32, FloatLiteralBits::U32(0x7fc0_0000)),
                (FloatType::F64, FloatLiteralBits::U64(0x7ff8_0000_0000_0000)),
                (
                    FloatType::F80,
                    FloatLiteralBits::F80 {
                        sign_exponent: 0x7fff,
                        significand: 0xc000_0000_0000_0000
                    },
                ),
            ];
            for (target, expected) in targets {
                let nan = convert_bits(source, &word, target).unwrap();
                assert_eq!(nan, expected, "{source:?} -> {target:?}");
            }
        }
        // Signed zeros keep their sign across formats.
        assert_eq!(
            convert_bits(FloatType::F32, &FloatLiteralBits::U32(0x8000_0000), FloatType::F16).unwrap(),
            FloatLiteralBits::U16(0x8000)
        );
        assert_eq!(
            convert_bits(FloatType::F64, &FloatLiteralBits::U64(1u64 << 63), FloatType::F8E4M3FN).unwrap(),
            FloatLiteralBits::U8(0x80)
        );
        assert_eq!(
            convert_bits(
                FloatType::F16,
                &FloatLiteralBits::U16(0x8000),
                FloatType::F80
            )
            .unwrap(),
            FloatLiteralBits::F80 {
                sign_exponent: 0x8000,
                significand: 0
            }
        );
        // A negative F80 value converts with its sign (Python: -1.5).
        let negative_one_and_half = FloatLiteralBits::F80 {
            sign_exponent: 0x8000 | 16383,
            significand: 0xc000_0000_0000_0000,
        };
        assert_eq!(
            convert_bits(FloatType::F80, &negative_one_and_half, FloatType::F64).unwrap(),
            FloatLiteralBits::U64(0xbff8_0000_0000_0000)
        );
        // Infinity into F8E4M3FN (a format without infinities) becomes the
        // positive canonical NaN, and negative infinity becomes +NaN too.
        assert_eq!(
            convert_bits(FloatType::F16, &FloatLiteralBits::U16(0x7c00), FloatType::F8E4M3FN).unwrap(),
            FloatLiteralBits::U8(0x7f)
        );
        assert_eq!(
            convert_bits(FloatType::F16, &FloatLiteralBits::U16(0xfc00), FloatType::F8E4M3FN).unwrap(),
            FloatLiteralBits::U8(0x7f)
        );
        // Noncanonical F80 words fail closed. A negative subnormal
        // ({sign_exponent: 0x8000, significand: 1}) is a valid encoding.
        for words in [
            FloatLiteralBits::F80 {
                sign_exponent: 0,
                significand: 1 << 63
            },
            FloatLiteralBits::F80 {
                sign_exponent: 1,
                significand: 1
            },
        ] {
            assert!(convert_bits(FloatType::F80, &words, FloatType::F64).is_err());
        }
        // Bits must match the declared source format.
        assert!(convert_bits(FloatType::F16, &FloatLiteralBits::U32(1), FloatType::F32).is_err());
    }

    #[test]
    fn f80_integer_conversions_follow_fits_and_checked_semantics() {
        // Python: exact integer magnitudes decoded from the word pairs and
        // checked against [-2^63, 2^63) and [0, 2^64).
        assert_eq!(widen_integer_to_f80(ScalarType::I64, 1).unwrap(), (16383, 1u64 << 63));
        assert_eq!(
            widen_integer_to_f80(ScalarType::I64, -1).unwrap(),
            (0x8000 | 16383, 1u64 << 63)
        );
        assert_eq!(widen_integer_to_f80(ScalarType::U64, 0).unwrap(), (0, 0));
        assert_eq!(
            widen_integer_to_f80(ScalarType::U64, u64::MAX as i128).unwrap(),
            (16446, u64::MAX)
        );
        assert_eq!(
            widen_integer_to_f80(ScalarType::I64, i64::MIN as i128).unwrap(),
            (0x8000 | 16446, 1u64 << 63)
        );
        assert!(widen_integer_to_f80(ScalarType::U8, 256).is_err());
        assert!(widen_integer_to_f80(ScalarType::I8, -129).is_err());
        // Bool is not an integer payload.
        assert!(widen_integer_to_f80(ScalarType::Bool, 1).is_err());
        assert!(f80_fits_integer(ScalarType::Bool, 0, 0).is_err());

        // The maximum in-range values fit; the first magnitudes past the
        // exclusive upper bounds do not.
        let max_i64 = widen_integer_to_f80(ScalarType::I64, i64::MAX as i128).unwrap();
        assert!(f80_fits_integer(ScalarType::I64, max_i64.0, max_i64.1).unwrap());
        let (sign_exponent, significand) = words(FloatType::F80, "9223372036854775808");
        assert!(!f80_fits_integer(ScalarType::I64, sign_exponent, significand).unwrap());
        assert!(f80_fits_integer(ScalarType::U64, sign_exponent, significand).unwrap());
        assert_eq!(
            f80_checked_integer(ScalarType::U64, sign_exponent, significand).unwrap(),
            Some(9223372036854775808_i128)
        );
        let min_i64 = widen_integer_to_f80(ScalarType::I64, i64::MIN as i128).unwrap();
        assert!(f80_fits_integer(ScalarType::I64, min_i64.0, min_i64.1).unwrap());
        assert_eq!(f80_checked_integer(ScalarType::I64, min_i64.0, min_i64.1).unwrap(), Some(i64::MIN as i128));
        let max_u64 = widen_integer_to_f80(ScalarType::U64, u64::MAX as i128).unwrap();
        assert!(f80_fits_integer(ScalarType::U64, max_u64.0, max_u64.1).unwrap());
        let (sign_exponent, significand) = words(FloatType::F80, "18446744073709551616");
        assert!(!f80_fits_integer(ScalarType::U64, sign_exponent, significand).unwrap());
        // Fractional values and specials do not fit.
        let (sign_exponent, significand) = words(FloatType::F80, "1.5");
        assert!(!f80_fits_integer(ScalarType::I64, sign_exponent, significand).unwrap());
        assert_eq!(f80_checked_integer(ScalarType::I64, sign_exponent, significand).unwrap(), None);
        assert_eq!(f80_checked_integer(ScalarType::I64, 0x7fff, 0xc000_0000_0000_0000).unwrap(), None);
        let (sign_exponent, significand) = words(FloatType::F64, "1e309");
        assert!(!f80_fits_integer(ScalarType::I32, sign_exponent, significand).unwrap());
        // Zero fits every payload, including from the negative encoding.
        assert!(f80_fits_integer(ScalarType::U8, 0, 0).unwrap());
        assert_eq!(f80_checked_integer(ScalarType::U8, 0, 0).unwrap(), Some(0));
        assert_eq!(f80_checked_integer(ScalarType::I64, 0x8000, 0).unwrap(), Some(0));
        // A negative integer value fits signed payloads only.
        let (sign_exponent, significand) = widen_integer_to_f80(ScalarType::I64, -5).unwrap();
        assert!(f80_fits_integer(ScalarType::I64, sign_exponent, significand).unwrap());
        assert_eq!(f80_checked_integer(ScalarType::I64, sign_exponent, significand).unwrap(), Some(-5));
        assert_eq!(f80_checked_integer(ScalarType::U64, sign_exponent, significand).unwrap(), None);
        // The exact widening back from an integer is identity on the value.
        for (payload, value) in [
            (ScalarType::I8, -128_i128),
            (ScalarType::U8, 255),
            (ScalarType::I32, i32::MIN as i128),
            (ScalarType::I64, i64::MIN as i128),
            (ScalarType::U64, u64::MAX as i128),
        ] {
            let (sign_exponent, significand) = widen_integer_to_f80(payload, value).unwrap();
            assert_eq!(f80_checked_integer(payload, sign_exponent, significand).unwrap(), Some(value));
        }
    }

    #[test]
    fn f80_conversions_refuse_target_dependent_integer_widths() {
        for payload in [ScalarType::IWord, ScalarType::UWord] {
            assert!(f80_fits_integer(payload, 0, 0).is_err());
            assert!(f80_checked_integer(payload, 0, 0).is_err());
            assert!(widen_integer_to_f80(payload, 0).is_err());
        }
    }

    #[test]
    fn word_casts_keep_bits_with_signedness_rules() {
        // Python: bit masks over the declared widths; signed extension
        // replicates the top bit.
        assert_eq!(convert_word(WordType::U64, u64::MAX as u128, WordType::U8).unwrap(), 255);
        assert_eq!(convert_word(WordType::U8, 255, WordType::U16).unwrap(), 255);
        assert_eq!(convert_word(WordType::I8, 0x80, WordType::I16).unwrap(), 0xff80);
        assert_eq!(convert_word(WordType::I8, 0x7f, WordType::I16).unwrap(), 0x7f);
        assert_eq!(convert_word(WordType::U32, 0xdead_beef, WordType::I32).unwrap(), 0xdead_beef);
        assert_eq!(convert_word(WordType::I32, 0xffff_ffff, WordType::U32).unwrap(), 0xffff_ffff);
        assert_eq!(convert_word(WordType::U64, 1, WordType::U128).unwrap(), 1);
        assert_eq!(convert_word(WordType::U128, u64::MAX as u128, WordType::U64).unwrap(), u64::MAX as u128);
        assert_eq!(
            convert_word(WordType::I64, 0x8000_0000_0000_0001, WordType::I64).unwrap(),
            0x8000_0000_0000_0001
        );
        assert!(convert_word(WordType::I32, 1, WordType::U64).is_err());
        assert!(convert_word(WordType::U32, 1, WordType::I64).is_err());
        assert!(convert_word(WordType::I64, 1, WordType::U128).is_err());
        assert!(convert_word(WordType::U64, 1u128 << 64, WordType::U8).is_err());
        // A round trip through widening and narrowing restores the input.
        for (source, value) in [
            (WordType::U8, 0xa5u128),
            (WordType::I16, 0x8123),
            (WordType::U32, 0xdead_beef),
            (WordType::U64, 0x8000_0000_0000_0001),
        ] {
            let wide = WordType::from_width(source.width() * 2, source.signed()).unwrap();
            let widened = convert_word(source, value, wide).unwrap();
            assert_eq!(convert_word(wide, widened, source).unwrap(), value, "{source:?}");
        }
    }
}
