import Lean

namespace LLMLang.DafnyP03

/-- An abstract completed selection-sort trace. The rest can have any permutation
    produced by the in-place swap, so the contract exposes multiplicity and order. -/
inductive Selection : List Int → List Int → Prop
  | empty : Selection [] []
  | choose {before rest ordered : List Int} {minimum : Int}
      (swap : (minimum :: rest).Perm before)
      (least : ∀ later ∈ rest, minimum ≤ later)
      (remaining : Selection rest ordered) : Selection before (minimum :: ordered)

theorem selectionCorrect {before after : List Int} (trace : Selection before after) :
    after.Pairwise (· ≤ ·) ∧ after.Perm before := by
  induction trace with
  | empty => exact ⟨.nil, .nil⟩
  | choose swap least _ next =>
    obtain ⟨order, perm⟩ := next
    refine ⟨List.pairwise_cons.mpr ⟨?_, order⟩, (List.Perm.cons _ perm).trans swap⟩
    intro later member
    exact least later (perm.mem_iff.mp member)

theorem nextPassDecreases {before rest : List Int} {minimum : Int}
    (swap : (minimum :: rest).Perm before) : rest.length < before.length := by
  have size := swap.length_eq
  simp at size
  omega

/-- The selected position is in the scanned interval and minimizes its values. -/
def Best (read : Nat → Int) (head best scan : Nat) : Prop :=
  head ≤ best ∧ best < scan ∧ ∀ i, head ≤ i → i < scan → read best ≤ read i

theorem scanPreserves (read : Nat → Int) {head best scan : Nat} (prior : Best read head best scan) :
    Best read head (if read scan < read best then scan else best) (scan + 1) := by
  obtain ⟨bestLo, bestHi, minimal⟩ := prior
  by_cases improve : read scan < read best
  · rw [ite_eq_left improve]
    refine ⟨by omega, by omega, ?_⟩
    intro i lower upper
    by_cases next : i = scan
    · subst i
      omega
    · have known := minimal i lower (by omega)
      omega
  · rw [ite_eq_right improve]
    refine ⟨bestLo, by omega, ?_⟩
    intro i lower upper
    by_cases next : i = scan
    · subst i
      omega
    · exact minimal i lower (by omega)

/-- Replacing the two swap endpoints, leaving the middle and tail intact, is a permutation. -/
theorem swapInterior (head best : Int) (middle tail : List Int) :
    (best :: (middle ++ head :: tail)).Perm (head :: (middle ++ best :: tail)) := by
  have one : (best :: (middle ++ head :: tail)).Perm (best :: head :: (middle ++ tail)) :=
    List.Perm.cons best (List.perm_append_comm_assoc middle [head] tail)
  have two : (best :: head :: (middle ++ tail)).Perm (head :: best :: (middle ++ tail)) :=
    List.Perm.swap _ _ _
  have three : (head :: best :: (middle ++ tail)).Perm (head :: (middle ++ best :: tail)) :=
    List.Perm.cons head (List.perm_append_comm_assoc middle [best] tail).symm
  exact one.trans (two.trans three)

/-- A trace on a selected range supplies all result properties without changing its frame. -/
theorem localRangeCorrect (beforeRange afterRange input output : List Int) (trace : Selection input output) :
    output.Pairwise (· ≤ ·) ∧ output.Perm input ∧
    (beforeRange ++ output ++ afterRange).take beforeRange.length = beforeRange ∧
    (beforeRange ++ output ++ afterRange).drop (beforeRange.length + input.length) = afterRange := by
  obtain ⟨order, perm⟩ := selectionCorrect trace
  refine ⟨order, perm, ?_, ?_⟩
  · simp [List.append_assoc]
  · rw [← perm.length_eq]
    simp [List.append_assoc, ← List.drop_drop]

/-- Sorted output can still discard an occurrence when both cells receive the minimum. -/
theorem copyInsteadOfSwapWitness :
    ([1, 1] : List Int).Pairwise (· ≤ ·) ∧
      ([1, 1] : List Int).count 2 ≠ ([2, 1] : List Int).count 2 := by
  decide

#print axioms selectionCorrect
#print axioms nextPassDecreases
#print axioms scanPreserves
#print axioms swapInterior
#print axioms localRangeCorrect
#print axioms copyInsteadOfSwapWitness

end LLMLang.DafnyP03
