theorem mixed (amount : Int) (armed confirmed : Bool)
    (same : armed = confirmed) (lower : 0 ≤ amount) :
    armed = confirmed ∧ 0 ≤ amount :=
  ⟨same, lower⟩

theorem lowerNeeded : true = true ∧ ¬ (0 ≤ (-1 : Int)) := by decide

theorem booleanCopyNeeded : 0 ≤ (0 : Int) ∧ ¬ (true = false) := by decide

#print axioms mixed
#print axioms lowerNeeded
#print axioms booleanCopyNeeded
