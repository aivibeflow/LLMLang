import Std

namespace LinearCertificate

structure Row where
  x : Int
  y : Int
  upper : Int
  deriving DecidableEq, Repr

inductive Polarity where
  | satisfiability
  | other
  deriving DecidableEq, Repr

structure Query where
  context : String
  polarity : Polarity
  rows : List Row
  deriving DecidableEq, Repr

structure Certificate where
  subject : Query
  weights : List Int
  deriving Repr

/-- Interpret a row on two signed numerators with a shared denominator. -/
def Holds (u v denominator : Int) (row : Row) : Prop :=
  row.x * u + row.y * v ≤ row.upper * denominator

/-- Scale each entry of a bound by the same multiplier. -/
def scale (weight : Int) (row : Row) : Row :=
  ⟨weight * row.x, weight * row.y, weight * row.upper⟩

/-- Form the sum of two affine bounds. -/
def add (a b : Row) : Row := ⟨a.x + b.x, a.y + b.y, a.upper + b.upper⟩

/-- Combine one supplied nonnegative multiplier per ordered premise. -/
def combine : List Row → List Int → Option Row
  | [], [] => some ⟨0, 0, 0⟩
  | row :: rows, w :: weights =>
    if 0 ≤ w then (combine rows weights).map (fun tail => add (scale w row) tail)
    else none
  | _, _ => none

/-- Validate zero variable coefficients and a strictly negative upper bound. -/
def contradiction : Option Row → Bool
  | some row => decide (row.x = 0 ∧ row.y = 0 ∧ row.upper < 0)
  | none => false

/-- Check exact subject, interpretation and contradiction before admitting evidence. -/
def check (q : Query) (cert : Certificate) : Bool :=
  (decide (cert.subject = q) && decide (q.polarity = .satisfiability)) &&
    contradiction (combine q.rows cert.weights)

/-- Nonnegative scaling preserves the row interpretation. -/
theorem holds_scale (u v denominator w : Int) (row : Row)
    (h : Holds u v denominator row) (hw : 0 ≤ w) :
    Holds u v denominator (scale w row) := by
  unfold Holds at h
  simpa only [Holds, scale, Int.mul_add, Int.mul_assoc] using Int.mul_le_mul_of_nonneg_left h hw

/-- Adding satisfied row inequalities preserves their common model. -/
theorem holds_add (u v denominator : Int) (a b : Row)
    (ha : Holds u v denominator a) (hb : Holds u v denominator b) :
    Holds u v denominator (add a b) := by
  simp only [Holds, add, Int.add_mul] at *
  omega

/-- Every produced sum holds for each valuation satisfying the original premises. -/
theorem combination_holds (u v denominator : Int) (rows : List Row) (weights : List Int) (result : Row)
    (combined : combine rows weights = some result)
    (model : ∀ row ∈ rows, Holds u v denominator row) :
    Holds u v denominator result := by
  induction rows generalizing weights result with
  | nil =>
    cases weights with
    | nil =>
      have h : (⟨0, 0, 0⟩ : Row) = result := Option.some.inj combined
      subst result
      simp [Holds]
    | cons => simp [combine] at combined
  | cons row rows ih =>
    cases weights with
    | nil => simp [combine] at combined
    | cons w weights =>
      by_cases hw : 0 ≤ w
      · cases hc : combine rows weights with
        | none => simp [combine, hw, hc] at combined
        | some tail =>
          have h : add (scale w row) tail = result := by simpa [combine, hw, hc] using combined
          subst result
          apply holds_add
          · exact holds_scale u v denominator w row (model row (by simp)) hw
          · exact ih weights tail hc (fun r hr => model r (by simp [hr]))
      · simp [combine, hw] at combined

/-- A checked certificate is bound to exactly this context and ordered formula. -/
theorem exact_binding (q : Query) (cert : Certificate) (accepted : check q cert = true) :
    cert.subject = q ∧ q.polarity = .satisfiability := by
  unfold check at accepted
  exact ⟨of_decide_eq_true (Bool.and_eq_true_iff.mp (Bool.and_eq_true_iff.mp accepted).1).1,
    of_decide_eq_true (Bool.and_eq_true_iff.mp (Bool.and_eq_true_iff.mp accepted).1).2⟩

/-- Acceptance rules out every rational valuation represented by a positive denominator. -/
theorem sound (q : Query) (cert : Certificate) (accepted : check q cert = true)
    (u v denominator : Int) (positive : 0 < denominator) :
    ¬ (∀ r ∈ q.rows, Holds u v denominator r) := by
  intro model
  have h := (Bool.and_eq_true_iff.mp accepted).2
  cases hc : combine q.rows cert.weights with
  | none => simp [contradiction, hc] at h
  | some r =>
    have hr : r.x = 0 ∧ r.y = 0 ∧ r.upper < 0 := by simpa [contradiction, hc] using h
    have total := combination_holds u v denominator q.rows cert.weights r hc model
    have impossible : 0 ≤ r.upper * denominator := by simpa [Holds, hr.1, hr.2.1] using total
    exact (Int.not_lt_of_ge impossible) (Int.mul_neg_of_neg_of_pos hr.2.2 positive)

#print axioms combination_holds
#print axioms exact_binding
#print axioms sound

end LinearCertificate
