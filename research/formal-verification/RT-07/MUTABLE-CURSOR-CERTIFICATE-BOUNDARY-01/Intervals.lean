import Lean

theorem cursorWithin (cursor len : Int) (low : 0 ≤ cursor) (inside : cursor < len) :
    0 ≤ cursor ∧ cursor + 1 ≤ len := by omega

theorem earlierDisjoint (earlier cursor : Int) (order : earlier < cursor) :
    earlier + 1 ≤ cursor := by omega

theorem tailDisjoint (cursor tail : Int) (restored : tail = cursor + 1) :
    cursor + 1 ≤ tail := by omega

theorem omittedOrderOverlap : ∃ earlier cursor : Int,
    0 ≤ earlier ∧ 0 ≤ cursor ∧ earlier + 1 > cursor :=
  ⟨0, 0, by decide, by decide, by decide⟩

theorem singletonTailEnd : (0 : Int) + 1 = 1 := by decide
theorem twoElementTailLost : (0 : Int) + 1 < 2 := by decide

#print axioms cursorWithin
#print axioms earlierDisjoint
#print axioms tailDisjoint
#print axioms omittedOrderOverlap
#print axioms singletonTailEnd
#print axioms twoElementTailLost
