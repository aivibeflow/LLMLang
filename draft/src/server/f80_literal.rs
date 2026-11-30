//! Round decimal source literals directly to the x87 extended format.

use num_bigint::BigUint;
use std::cmp::Ordering;

pub(super) fn encode(spelling: &str) -> Result<(u16, u64), &'static str> {
    const MIN_EXPONENT: i64 = -16382;
    const MAX_EXPONENT: i64 = 16383;
    const BIAS: i64 = 16383;
    const INTEGER_BIT: u64 = 1 << 63;

    let spelling = spelling.replace('_', "");
    if spelling.len() > 128 {
        return Err("F80 literal exceeds 128 characters");
    }
    let (mantissa, exponent) = spelling.split_once(['e', 'E']).unwrap_or((&spelling, "0"));
    let exponent: i32 = exponent
        .parse()
        .map_err(|_| "invalid F80 literal exponent")?;
    if !(-5000..=5000).contains(&exponent) {
        return Err("F80 literal exponent is outside -5000..=5000");
    }
    let fractional_digits = mantissa.split_once('.').map_or(0, |(_, tail)| tail.len());
    let digits = mantissa.replace('.', "");
    let mut numerator: BigUint = digits.parse().map_err(|_| "invalid F80 literal")?;
    if numerator.bits() == 0 {
        return Ok((0, 0));
    }

    let power = i64::from(exponent) - fractional_digits as i64;
    let scale = BigUint::from(10u8).pow(power.unsigned_abs() as u32);
    let denominator = if power < 0 {
        scale
    } else {
        numerator *= scale;
        BigUint::from(1u8)
    };

    let mut exponent = numerator.bits() as i64 - denominator.bits() as i64;
    let below_power_of_two = if exponent >= 0 {
        numerator < (&denominator << exponent as usize)
    } else {
        (&numerator << (-exponent) as usize) < denominator
    };
    exponent -= i64::from(below_power_of_two);
    if exponent > MAX_EXPONENT {
        return Err("F80 literal overflows");
    }

    // A subnormal uses the same spacing as the smallest normal.
    let mut exponent = exponent.max(MIN_EXPONENT);
    let shift = 63 - exponent;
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
    if significand.bits() > 64 {
        significand >>= 1usize;
        exponent += 1;
    }
    if exponent > MAX_EXPONENT {
        return Err("F80 literal overflows");
    }

    let significand = u64::try_from(significand).expect("rounded significand fits in 64 bits");
    let biased_exponent = if significand < INTEGER_BIT {
        0
    } else {
        (exponent + BIAS) as u16
    };
    Ok((biased_exponent, significand))
}
