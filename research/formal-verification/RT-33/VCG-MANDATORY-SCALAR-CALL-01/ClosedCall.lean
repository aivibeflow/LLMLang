import Lean

namespace MandatoryScalarCall

abbrev lo : Int := -9223372036854775808
abbrev hi : Int := 9223372036854775807

/-- The result lies within signed I64. -/
def machine (v : Int) : Prop := lo ≤ v ∧ v ≤ hi

/-- The exact value contract admits one successful result and zero error tag. -/
def guarantee (wanted value error : Int) : Prop :=
  machine value ∧ error = 0 ∧ value = wanted

/-- Forward a successful value and retain a nonzero error tag on error. -/
def forwardValue (value error : Int) : Int := if error = 0 then value else 0

/-- An equality guarantee is inhabited by the stated value and success tag. -/
theorem inhabited (wanted : Int) (safe : machine wanted) : guarantee wanted wanted 0 :=
  ⟨safe, rfl, rfl⟩

/-- The exact constant body conforms precisely when its value equals the provided promise. -/
theorem body_iff (actual promise : Int) (safe : machine actual) :
    guarantee promise actual 0 ↔ actual = promise := by
  constructor
  · exact fun h => h.2.2
  · intro h
    exact ⟨safe, rfl, h⟩

/-- For exact inhabited guarantees, implication is equality of their result promises. -/
theorem refinement_iff (provided required : Int) (safe : machine provided) :
    (∀ v e, guarantee provided v e → guarantee required v e) ↔ provided = required := by
  constructor
  · intro implication
    exact (implication provided 0 (inhabited provided safe)).2.2
  · intro eq v e holds
    simpa only [← eq] using holds

/-- A forwarded modular outcome must satisfy the caller promise for every required outcome. -/
theorem caller_iff (required caller : Int) (safe : machine required) :
    (∀ v e, guarantee required v e → guarantee caller (forwardValue v e) e) ↔ required = caller := by
  constructor
  · intro implication
    have h := (implication required 0 (inhabited required safe)).2.2
    simpa [forwardValue] using h
  · intro eq v e h
    simpa [forwardValue, h.2.1, ← eq] using h

/-- Admission composes provider conformance, call refinement, forwarding and public refinement. -/
theorem compose (actual provided required caller publicResult : Int)
    (providerBody : guarantee provided actual 0)
    (providerRefinement : ∀ v e, guarantee provided v e → guarantee required v e)
    (callerBody : ∀ v e, guarantee required v e → guarantee caller (forwardValue v e) e)
    (publicRefinement : ∀ v e, guarantee caller v e → guarantee publicResult v e) :
    guarantee publicResult (forwardValue actual 0) 0 :=
  publicRefinement _ _ (callerBody _ _ (providerRefinement _ _ providerBody))

#print axioms inhabited
#print axioms body_iff
#print axioms refinement_iff
#print axioms caller_iff
#print axioms compose

end MandatoryScalarCall
