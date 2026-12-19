import Lean

namespace LLMLang.DafnyP04

structure Links (Node : Type) where
  prev : Node → Option Node
  next : Node → Option Node

/-- The chosen node's forward and backward links have their exact reverse. -/
def ReciprocalAt {Node : Type} (links : Links Node) (i : Node) : Prop :=
  (∀ j, links.next i = some j → links.prev j = some i) ∧
  (∀ j, links.prev i = some j → links.next j = some i)

def Reciprocal {Node : Type} (links : Links Node) : Prop :=
  ∀ i, ReciprocalAt links i

/-- Attach the two free endpoints and leave all other field observations intact. -/
def attach {Node : Type} [DecidableEq Node] (before : Links Node) (left right : Node) : Links Node :=
  { prev := fun i => if i = right then some left else before.prev i,
    next := fun i => if i = left then some right else before.next i }

theorem attachLocal {Node : Type} [DecidableEq Node] {before : Links Node} {left right i : Node}
    (valid : ReciprocalAt before i) (leftVacant : before.next left = none)
    (rightVacant : before.prev right = none) : ReciprocalAt (attach before left right) i := by
  constructor
  · intro j edge
    by_cases isLeft : i = left
    · subst i
      have target : right = j := by simpa [attach] using edge
      subst j
      simp [attach]
    · have prior : before.next i = some j := by simpa [attach, isLeft] using edge
      have back := valid.1 j prior
      have apart : j ≠ right := by
        intro equal
        subst j
        simp [rightVacant] at back
      simpa [attach, apart] using back
  · intro j edge
    by_cases isRight : i = right
    · subst i
      have target : left = j := by simpa [attach] using edge
      subst j
      simp [attach]
    · have prior : before.prev i = some j := by simpa [attach, isRight] using edge
      have back := valid.2 j prior
      have apart : j ≠ left := by
        intro equal
        subst j
        simp [leftVacant] at back
      simpa [attach, apart] using back

/-- Local preservation also preserves reciprocity on a globally valid arena. -/
theorem attachReciprocal {Node : Type} [DecidableEq Node] {before : Links Node} {left right : Node}
    (valid : Reciprocal before) (leftVacant : before.next left = none) (rightVacant : before.prev right = none) :
    Reciprocal (attach before left right) :=
  fun i => attachLocal (valid i) leftVacant rightVacant

theorem attachEndpoints {Node : Type} [DecidableEq Node] (before : Links Node) {left right : Node}
    (different : left ≠ right) :
    (attach before left right).next left = some right ∧
    (attach before left right).prev right = some left ∧
    (attach before left right).prev left = before.prev left ∧
    (attach before left right).next right = before.next right := by
  simp [attach, different, Ne.symm different]

theorem attachFrame {Node : Type} [DecidableEq Node] (before : Links Node) {left right other : Node}
    (outsideLeft : other ≠ left) (outsideRight : other ≠ right) :
    (attach before left right).next other = before.next other ∧
    (attach before left right).prev other = before.prev other := by
  simp [attach, outsideLeft, outsideRight]

/-- One write creates a forward link whose required reverse is absent. -/
theorem unilateralInvalid {Node : Type} [DecidableEq Node] (before : Links Node) {left right : Node}
    (rightVacant : before.prev right = none) :
    ¬ Reciprocal { before with next := fun i => if i = left then some right else before.next i } := by
  intro valid
  have back := (valid left).1 right (by simp)
  simp [rightVacant] at back

/-- Two fields per vertex give distinct, in-bounds cells for the exact two writes. -/
theorem arenaCells {length left right : Nat} (leftWithin : left < length) (rightWithin : right < length) :
    2 * left + 1 < 2 * length ∧ 2 * right < 2 * length ∧ 2 * left + 1 ≠ 2 * right := by
  omega

#print axioms attachLocal
#print axioms attachReciprocal
#print axioms attachEndpoints
#print axioms attachFrame
#print axioms unilateralInvalid
#print axioms arenaCells

end LLMLang.DafnyP04
