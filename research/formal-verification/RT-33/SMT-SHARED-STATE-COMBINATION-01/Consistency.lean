import Std

/-- Both formula projections refer to the same amount and flag. -/
def leaf (amount : Int) (active : Bool) : Prop :=
  0 ≤ amount ∧ amount ≤ 2 ∧ active = decide (1 ≤ amount)

def root (amount : Int) (active : Bool) : Prop :=
  1 ≤ amount ∧ active = false

theorem individualLeaf : leaf 0 false := by unfold leaf; decide
theorem individualRoot : root 1 false := by unfold root; decide

theorem jointConflict (amount : Int) (active : Bool) :
    leaf amount active → root amount active → False := by
  intro linked chosen
  have equalTrue : active = true := linked.2.2.trans (decide_eq_true chosen.1)
  rw [chosen.2] at equalTrue
  contradiction

theorem dropBooleanHasModel : leaf 1 true ∧ 1 ≤ (1 : Int) := by unfold leaf; decide
theorem relaxArithmeticHasModel : leaf 0 false ∧ 0 ≤ (0 : Int) ∧ false = false := by unfold leaf; decide

#print axioms individualLeaf
#print axioms individualRoot
#print axioms jointConflict
#print axioms dropBooleanHasModel
#print axioms relaxArithmeticHasModel
