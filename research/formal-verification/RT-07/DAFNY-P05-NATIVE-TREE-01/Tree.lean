import Lean

namespace LLMLang.DafnyP05

inductive Tree where
  | empty
  | node (left right : Tree)
  deriving DecidableEq

def count : Tree → Nat
  | .empty => 0
  | .node left right => 1 + count left + count right

/-- Each node contributes one unit after the units from both child subtrees. -/
def postorder : Tree → List Unit
  | .empty => []
  | .node left right => postorder left ++ postorder right ++ [()]

theorem countEntries (t : Tree) : count t = (postorder t).length := by
  induction t with
  | empty => rfl
  | node left right li ri =>
    simp [count, postorder, ← li, ← ri]
    omega

/-- The nonempty root is the last position allocated after its offset. -/
def position (offset : Nat) (tree : Tree) : Option Nat :=
  match tree with
  | .empty => none
  | .node .. => some (offset + count tree - 1)

theorem childPositions (left right : Tree) (offset root : Nat)
    (parent : position offset (.node left right) = some root) :
    (∀ i, position offset left = some i → offset ≤ i ∧ i < root) ∧
    (∀ i, position (offset + count left) right = some i → offset + count left ≤ i ∧ i < root) := by
  simp [position, count] at parent
  constructor
  · intro i child
    cases left <;> simp [position, count] at child
    next lh rh =>
      simp [count] at parent
      omega
  · intro i child
    cases right <;> simp [position, count] at child
    next lh rh =>
      simp [count] at parent child
      omega

theorem safeAdditions (left right : Tree) (limit : Nat)
    (admitted : count (.node left right) < limit) :
    count left < limit ∧ count right < limit ∧ 1 + count left < limit ∧
    1 + count left + count right < limit := by
  simp [count] at admitted
  omega

/-- Unsigned conversion preserves exactly the result under the Dafny U64 bound. -/
theorem asU64 (t : Tree) (admitted : count t < 2 ^ 64) :
    (UInt64.ofNat (count t)).toNat = (postorder t).length := by
  rw [UInt64.toNat_ofNat', Nat.mod_eq_of_lt admitted, countEntries]

theorem wrongChildWitness :
    let left := Tree.empty
    let right := Tree.node .empty .empty
    count (.node left right) = 2 ∧ 1 + count left + count left = 1 := by
  decide

#print axioms countEntries
#print axioms childPositions
#print axioms safeAdditions
#print axioms asU64
#print axioms wrongChildWitness

end LLMLang.DafnyP05
