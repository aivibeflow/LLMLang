import Lean

theorem sharedConflict
    (read : Int → Int) (x y p q : Int)
    (forward : x ≤ y) (reverse : y ≤ x)
    (first : p = read x) (second : q = read y) (increase : p + 1 ≤ q) : False := by
  have points : x = y := Int.le_antisymm forward reverse
  have replies : p = q := first.trans ((congrArg read points).trans second.symm)
  omega

theorem removeReverse : ∃ read : Int → Int,
    (0 : Int) ≤ 1 ∧ read 0 = 0 ∧ read 1 = 1 ∧ read 0 + 1 ≤ read 1 := by
  exact ⟨id, by decide, rfl, rfl, by decide⟩

theorem removeBridge : ∃ read : Int → Int,
    read 0 = 0 ∧ (0 : Int) + 1 ≤ 1 ∧ read 0 ≠ 1 := by
  exact ⟨fun _ => 0, rfl, by decide, by decide⟩

theorem noninjective : ∃ read : Int → Int,
    (0 : Int) < 1 ∧ read 0 = read 1 := by
  exact ⟨fun _ => 0, by decide, rfl⟩

#print axioms sharedConflict
#print axioms removeReverse
#print axioms removeBridge
#print axioms noninjective
