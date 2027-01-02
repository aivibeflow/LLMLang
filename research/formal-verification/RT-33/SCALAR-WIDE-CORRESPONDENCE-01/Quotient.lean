import Lean

namespace ScalarWide

/-- Signed quotient by three, expressed by the residual interval. -/
def residual (n q : Int) : Prop :=
  (n < 0 ∧ -3 < n - 3 * q ∧ n - 3 * q ≤ 0) ∨
  (0 ≤ n ∧ 0 ≤ n - 3 * q ∧ n - 3 * q < 3)

/-- The residual interval denotes at most one value for each dividend. -/
theorem unique (n q first : Int) (left : residual n q) (right : residual n first) :
    q = first := by
  unfold residual at left right
  omega

/-- Nonnegative quotient construction, with the sign applied after division. -/
def truncated (n : Int) : Int :=
  if n < 0 then -((-n) / 3) else n / 3

/-- The independent residual specification is inhabited for every dividend. -/
theorem truncation_residual (n : Int) : residual n (truncated n) := by
  unfold residual truncated
  split <;> omega

/-- The residual specification describes precisely the intended result. -/
theorem specification (n q : Int) :
    residual n q ↔ q = truncated n := by
  constructor
  · intro valid
    exact unique n q (truncated n) valid (truncation_residual n)
  · rintro rfl
    exact truncation_residual n

#print axioms ScalarWide.specification
end ScalarWide
