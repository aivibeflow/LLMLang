//! Check nonnegative sums of three-variable integer inequalities.

#[derive(Clone, Copy, serde::Serialize)]
pub(super) struct Inequality {
    pub coefficients: [i8; 3],
    pub upper: i128,
}

/// Check that the listed premises sum to a bound at least as strong as the goal.
pub(super) fn implies(premises: &[Inequality], terms: &[usize], goal: Inequality) -> bool {
    let mut coefficients = [0_i128; 3];
    let mut upper = 0_i128;
    for index in terms {
        let Some(term) = premises.get(*index) else {
            return false;
        };
        for (sum, coefficient) in coefficients.iter_mut().zip(term.coefficients) {
            *sum += i128::from(coefficient);
        }
        upper += term.upper;
    }
    coefficients == goal.coefficients.map(i128::from) && upper <= goal.upper
}
