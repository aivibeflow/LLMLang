import Lean

/-- The signed transfer direction encodes the independently modeled serial step. -/
def step (a b delta : Int) : Int × Int :=
  if 0 ≤ a - delta ∧ a - delta ≤ 5 ∧ 0 ≤ b + delta ∧ b + delta ≤ 5
  then (a - delta, b + delta) else (a, b)

/-- Both a posted transfer and a refusal retain the sum. -/
theorem step_preserves_sum (a b delta : Int) :
    (step a b delta).1 + (step a b delta).2 = a + b := by
  unfold step
  split <;> simp <;> omega

/-- Y can post B to A. X's old refusal would retain Y's new state. -/
theorem stale_refusal_preserves_sum_but_differs :
    step 0 1 (-1) = (1, 0) ∧ step 0 1 1 = (0, 1) ∧
    step 1 0 1 = (0, 1) ∧ (1 : Int) + 0 = 0 + 1 ∧ (1, 0) ≠ step 1 0 1 := by
  decide

#print axioms step_preserves_sum
#print axioms stale_refusal_preserves_sum_but_differs
