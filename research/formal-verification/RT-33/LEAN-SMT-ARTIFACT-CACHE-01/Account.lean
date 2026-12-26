namespace AccountCache

/-- The exact U64 construction has no counterexample to nonnegative balance. -/
theorem unsigned (amount : Int) :
    ¬ (0 ≤ amount ∧ amount ≤ 18446744073709551615 ∧ ¬ 0 ≤ amount) :=
  fun assumptions => assumptions.2.2 assumptions.1

/-- The exact I64 construction admits the explicitly supplied negative amount. -/
theorem signedWitness :
    (-9223372036854775808 : Int) ≤ -1 ∧ (-1 : Int) ≤ 9223372036854775807 ∧
    ¬ (0 : Int) ≤ -1 := by decide

#print axioms unsigned
#print axioms signedWitness

end AccountCache
