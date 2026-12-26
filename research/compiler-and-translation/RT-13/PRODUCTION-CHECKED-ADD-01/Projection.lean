/- An abstract projection theorem, independent of the compiler and machine code. -/

namespace CheckedAddProjection

structure Snapshot where
  status : Nat
  finalSlot : Nat
  effects : List Nat
  slotsAtCallbacks : List Nat
deriving DecidableEq

def original (overflow : Bool) (initial left value : Nat) : Snapshot :=
  if overflow then ⟨1, initial, [left], [initial]⟩
  else ⟨0, value, [left, value], [initial, initial]⟩

def earlyStore (overflow : Bool) (initial left value : Nat) : Snapshot :=
  if overflow then ⟨1, initial, [left], [initial]⟩
  else ⟨0, value, [left, value], [initial, value]⟩

def previousProjection (outcome : Snapshot) : Nat × Nat × List Nat :=
  (outcome.status, outcome.finalSlot, outcome.effects)

theorem earlyStore_preserves_previousProjection
    (overflow : Bool) (initial left value : Nat) :
    previousProjection (earlyStore overflow initial left value) =
      previousProjection (original overflow initial left value) := by
  cases overflow <;> rfl

theorem earlyStore_changes_callback_visibility
    (initial left value : Nat) (changed : value ≠ initial) :
    earlyStore false initial left value ≠ original false initial left value := by
  intro equal
  have observed := congrArg Snapshot.slotsAtCallbacks equal
  simp [earlyStore, original] at observed
  exact changed observed

#print axioms earlyStore_preserves_previousProjection
#print axioms earlyStore_changes_callback_visibility

end CheckedAddProjection
