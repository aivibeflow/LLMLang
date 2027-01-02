import Init.Data.BitVec.Lemmas
import Init.Data.Nat.Bitwise.Lemmas
import Lean.Elab.Tactic.Omega

namespace LinkedCopy

/-- A nonzero U64 with low two bits clear cannot take the unsigned below-four edge. -/
theorem zeroRemainderCannotBranchBelowFour (count : BitVec 64)
    (nonzero : count != 0) (remainder : count &&& 3 = 0) :
    ¬ count.ult 4 := by
  have notZero : count.toNat ≠ 0 := by
    intro zero
    have same : count = 0 := BitVec.eq_of_toNat_eq zero
    simp [same] at nonzero
  have masked := congrArg BitVec.toNat remainder
  simp only [BitVec.toNat_and] at masked
  change count.toNat &&& 3 = 0 at masked
  have modFour : count.toNat % 4 = 0 := by
    rw [← Nat.and_two_pow_sub_one_eq_mod count.toNat 2]
    exact masked
  rw [BitVec.ult_iff_toNat_lt]
  change ¬ count.toNat < 4
  omega

#print axioms zeroRemainderCannotBranchBelowFour

end LinkedCopy
