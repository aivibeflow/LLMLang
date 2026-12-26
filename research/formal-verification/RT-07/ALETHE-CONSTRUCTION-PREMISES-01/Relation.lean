/- Oracle for the exact copied-field construction and its integer premise controls. -/

namespace ConstructionPremises

def goal (credit debit : Int) : Prop := credit - debit ≥ -127

theorem from_two_bounds (credit debit : Int) (nonnegative : 0 ≤ credit) (cap : debit ≤ 127) :
    goal credit debit := by
  unfold goal
  omega

theorem credit_lower_needed :
    (-1 : Int) ≤ 255 ∧ -128 ≤ (127 : Int) ∧ (127 : Int) ≤ 127 ∧ ¬ goal (-1) 127 := by
  unfold goal
  omega

theorem debit_upper_needed :
    0 ≤ (0 : Int) ∧ (0 : Int) ≤ 255 ∧ -128 ≤ (128 : Int) ∧ ¬ goal 0 128 := by
  unfold goal
  omega

theorem negation_needed : 0 ≤ (0 : Int) ∧ (0 : Int) ≤ 255 ∧ -128 ≤ (0 : Int) ∧
    (0 : Int) ≤ 127 ∧ goal 0 0 := by
  unfold goal
  omega

theorem ordered_operands_needed : 0 ≤ (255 : Int) ∧ (255 : Int) ≤ 255 ∧
    -128 ≤ (-128 : Int) ∧ (-128 : Int) ≤ 127 ∧ goal 255 (-128) ∧ ¬ goal (-128) 255 := by
  unfold goal
  omega

#print axioms from_two_bounds
#print axioms credit_lower_needed
#print axioms debit_upper_needed
#print axioms negation_needed
#print axioms ordered_operands_needed

end ConstructionPremises
