import Std

namespace LRATMask

/-- Check each of the eight representable valuations for a countermodel. -/
def accepts (premises conclusion : Nat) : Bool :=
  (List.range 8).all fun i => !(decide (premises / 2^i % 2 = 1) && decide (conclusion / 2^i % 2 = 0))

/-- The division-and-subtraction form used by the native scalar body computes the same digit. -/
theorem quotient_digit (value index : Nat) :
    value / 2^index - 2 * (value / 2^(index + 1)) = value / 2^index % 2 := by
  have next : value / 2^(index + 1) = (value / 2^index) / 2 := by
    rw [Nat.pow_succ, Nat.div_div_eq_div_mul]
  rw [next]
  have division := Nat.mod_add_div (value / 2^index) 2
  omega

/-- A single encoded valuation is a countermodel exactly when its premise bit is set and conclusion bit is clear. -/
theorem clear_bit (mask index : Nat) :
    decide (mask / 2^index % 2 = 0) = !(mask.testBit index) := by
  rw [Nat.testBit_eq_decide_div_mod_eq]
  have small := Nat.mod_lt (mask / 2^index) (by decide : 0 < 2)
  have shape : mask / 2^index % 2 = 0 ∨ mask / 2^index % 2 = 1 := by omega
  rcases shape with h | h <;> simp [h]

/-- The accepted row covers exactly all valuations represented by the premise mask. -/
theorem exact (premises conclusion : Nat) :
    accepts premises conclusion = true ↔
      ∀ i < 8, premises.testBit i = true → conclusion.testBit i = true := by
  simp only [accepts, List.all_eq_true, List.mem_range, clear_bit, ← Nat.testBit_eq_decide_div_mod_eq]
  constructor
  · intro valid i h p
    have proof := valid i h
    simpa [p] using proof
  · intro valid i h
    cases p : premises.testBit i with
    | false => simp
    | true => simp [valid i h p]

/-- Accepting an empty conclusion excludes every represented premise valuation. -/
theorem empty_clause (premises : Nat) (accepted : accepts premises 0 = true) :
    ∀ i < 8, premises.testBit i = false := by
  intro i h
  cases p : premises.testBit i with
  | false => rfl
  | true => simpa using (exact premises 0).1 accepted i h p

#print axioms quotient_digit
#print axioms clear_bit
#print axioms exact
#print axioms empty_clause

end LRATMask
