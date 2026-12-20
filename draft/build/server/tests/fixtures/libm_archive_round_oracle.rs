/// Round a binary IEEE encoding by clearing fraction bits and comparing the discarded field.
fn oracle(word: u64, fraction_bits: u32, exponent_bits: u32) -> u64 {
    let sign = word & (1 << (fraction_bits + exponent_bits));
    let fraction_mask = (1 << fraction_bits) - 1;
    let exponent_mask = (1 << exponent_bits) - 1;
    let exponent = (word >> fraction_bits) & exponent_mask;
    let magnitude = word ^ sign;
    let bias = (exponent_mask >> 1) as i64;
    let unbiased = exponent as i64 - bias;
    if exponent == exponent_mask || unbiased >= i64::from(fraction_bits) {
        return word;
    }
    if unbiased < -1 {
        return sign;
    }
    if unbiased == -1 {
        let beyond_half = word & fraction_mask != 0;
        return sign | (if beyond_half { bias as u64 } else { 0 }) << fraction_bits;
    }
    let unit = 1 << (fraction_bits - unbiased as u32);
    let retained = magnitude & !(unit - 1);
    let removed = magnitude & (unit - 1);
    let halfway = unit >> 1;
    let odd = unbiased == 0 || retained & unit != 0;
    sign | if removed > halfway || (removed == halfway && odd) {
        retained + unit
    } else {
        retained
    }
}
fn main() {
    let mut checked32 = 0;
    let mut checked64 = 0;
    let mut visit = |word, p, q| {
        let expected = oracle(word, p, q);
        if p == 23 {
            assert_eq!(
                u64::from(round32(f32::from_bits(word as u32)).to_bits()),
                expected,
                "F32 {word:#x}"
            );
            checked32 += 1;
        } else {
            assert_eq!(
                round64(f64::from_bits(word)).to_bits(),
                expected,
                "F64 {word:#x}"
            );
            checked64 += 1;
        }
    };
    for (p, q) in [(23, 8), (52, 11)] {
        let frac = (1_u64 << p) - 1;
        let bias = (1_i64 << (q - 1)) - 1;
        for raw in 0..(1_u64 << q) {
            let exponent = raw as i64 - bias;
            let mut fractions = vec![0, 1, frac >> 1, 1 << (p - 1), frac - 1, frac];
            if (0..i64::from(p)).contains(&exponent) {
                let half = 1 << (p - 1 - exponent as u32);
                fractions.extend([
                    half - 1,
                    half,
                    half + 1,
                    3 * half - 1,
                    3 * half,
                    3 * half + 1,
                ]);
            }
            for f in fractions.into_iter().filter(|f| *f <= frac) {
                for sign in [0, 1_u64 << (p + q)] {
                    visit(sign | raw << p | f, p, q);
                }
            }
        }
        let word_mask = if p == 23 {
            u64::from(u32::MAX)
        } else {
            u64::MAX
        };
        let mut state = 0x3481ba62c0997342_u64;
        for _ in 0..4096 {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            visit(state & word_mask, p, q);
        }
    }
    for value in [-2.5_f32, -1.5, -0.5, 0.5, 1.5, 2.5] {
        assert_ne!(
            u64::from(odd32(value).to_bits()),
            oracle(u64::from(value.to_bits()), 23, 8)
        );
    }
    println!("F32 {checked32}, F64 {checked64}; six reversed-parity mutations discriminated");
}
