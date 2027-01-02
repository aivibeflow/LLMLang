import Lean

namespace P01

theorem forwardPriorWritesDisjoint (src dst i j : Nat)
    (direction : dst ≤ src) (prior : j < i) :
    dst + j ≠ src + i := by omega

theorem backwardPriorWritesDisjoint (src dst i j : Nat)
    (direction : src < dst) (prior : i < j) :
    dst + j ≠ src + i := by omega

theorem destinationFrame (dst count i : Nat) (inside : i < count) :
    dst ≤ dst + i ∧ dst + i < dst + count := by omega

theorem sourceFrame (src count i : Nat) (inside : i < count) :
    src ≤ src + i ∧ src + i < src + count := by omega

theorem forwardRank (count i : Nat) (inside : i < count) :
    count - (i + 1) < count - i := by omega

theorem backwardRank (remaining : Nat) (nonzero : 0 < remaining) :
    remaining - 1 < remaining := by omega

theorem wrongDirectionWitness : 1 + 0 = 0 + 1 := rfl

#print axioms forwardPriorWritesDisjoint
#print axioms backwardPriorWritesDisjoint
#print axioms destinationFrame
#print axioms sourceFrame
#print axioms forwardRank
#print axioms backwardRank
#print axioms wrongDirectionWitness

end P01
