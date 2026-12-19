/-- A linear unit charge fits the square budget on every natural size. -/
theorem linear_le_square (n : Nat) : n ≤ n * n := by
  cases n with
  | zero => exact Nat.le_refl 0
  | succ k =>
    have h : 1 ≤ k + 1 := by omega
    simpa using Nat.mul_le_mul_left (k + 1) h

/-- The constant budget passes a size-64 sample and fails at size 71. -/
theorem late_square_violation : 5000 < (71 : Nat) * 71 := by decide

#print axioms linear_le_square
#print axioms late_square_violation
