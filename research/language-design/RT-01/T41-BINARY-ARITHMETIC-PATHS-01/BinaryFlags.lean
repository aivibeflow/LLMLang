import Composition
import Init.Data.BitVec.Bitblast

set_option maxHeartbeats 350000

namespace T41Binary

open OrderedSum

inductive Cond where
  | o | e | ne | ns | l
  deriving DecidableEq, BEq

/-- Decode the exact short conditions used in these entries and their signed displacement. -/
def decodeBranch (pc opcode displacement : Nat) : Option (Cond × Nat) := do
  let tag ← match opcode with
    | 0x70 => some .o
    | 0x74 => some .e
    | 0x75 => some .ne
    | 0x79 => some .ns
    | 0x7c => some .l
    | _ => none
  if displacement ≥ 256 then none
  else
    let delta : Int := if displacement < 128 then displacement else (displacement : Int) - 256
    let target := (pc : Int) + 2 + delta
    if target < 0 then none else some (tag, target.toNat)

/-- Decode the exact REX.B form of SETG into its low-byte destination register. -/
def decodeSetGreater (rex escape condition modrm : Nat) : Option Nat :=
  if rex == 65 && escape == 15 && condition == 159 && 192 ≤ modrm && modrm < 200
  then some (8 + (modrm - 192))
  else none

/-- Compare uses the sign of the wrapped difference and signed subtraction overflow. -/
def lessFlags (left right : Word) : Bool :=
  (left - right).msb != decide
    (left.toInt - right.toInt < -9223372036854775808 ∨
     9223372036854775808 ≤ left.toInt - right.toInt)

/-- Correct a wrapped sign using signed subtraction overflow for a balanced residue. -/
theorem residueComparison (d : Int) (m : Nat) (lo : -(m : Int) ≤ d) (hi : d < m) :
    (decide (d.bmod m < 0) != decide (d < -((m : Int) / 2) ∨ ((m : Int) + 1) / 2 ≤ d)) =
      decide (d < 0) := by
  have wrap_negative := Int.bmod_neg_iff (m := m) lo hi
  by_cases ds : d < 0
  · by_cases dl : d < -((m : Int) / 2)
    · have noSign : ¬ d.bmod m < 0 := by rw [wrap_negative]; omega
      simp [ds, dl, noSign]
    · have sign : d.bmod m < 0 := by rw [wrap_negative]; omega
      have noHigh : ¬ ((m : Int) + 1) / 2 ≤ d := by omega
      simp [ds, dl, sign, noHigh]
  · by_cases dh : ((m : Int) + 1) / 2 ≤ d
    · have sign : d.bmod m < 0 := by rw [wrap_negative]; omega
      simp [ds, dh, sign]
    · have noSign : ¬ d.bmod m < 0 := by rw [wrap_negative]; omega
      have noLow : ¬ d < -((m : Int) / 2) := by omega
      simp [ds, dh, noSign, noLow]

/-- The sign flag must be corrected by the overflow flag for signed comparisons. -/
theorem lessFlags_exact (left right : Word) :
    lessFlags left right = left.slt right := by
  have leftBounds := bounds left
  have rightBounds := bounds right
  let d := left.toInt - right.toInt
  have lo : -(18446744073709551616 : Int) ≤ d := by dsimp only [d]; omega
  have hi : d < (18446744073709551616 : Int) := by dsimp only [d]; omega
  have flags := residueComparison d 18446744073709551616 lo hi
  have storage : (left - right).toInt = d.bmod 18446744073709551616 := BitVec.toInt_sub
  have halfLow : -(((18446744073709551616 : Nat) : Int) / 2) = -9223372036854775808 := by omega
  have halfHigh : (((18446744073709551616 : Nat) : Int) + 1) / 2 = 9223372036854775808 := by omega
  rw [halfLow, halfHigh] at flags
  rw [lessFlags, BitVec.msb_eq_toInt, storage, BitVec.slt_eq_decide]
  have comparison : decide (d < 0) = decide (left.toInt < right.toInt) := by
    rw [decide_eq_decide]
    dsimp only [d]
    omega
  exact flags.trans comparison

/-- The decoder's comparison overflow bit uses the same sign-bit identity. -/
theorem sub_overflow_mask (left right : Word) :
    (((left ^^^ right) &&& (left ^^^ (left - right))).msb) = left.ssubOverflow right := by
  rw [BitVec.ssubOverflow_eq]
  simp only [BitVec.msb_and, BitVec.msb_xor]
  cases left.msb <;> cases right.msb <;> cases (left - right).msb <;> decide

theorem add_overflow_mask (left right : Word) :
    (((left ^^^ (left + right)) &&& (right ^^^ (left + right))).msb) = left.saddOverflow right := by
  rw [BitVec.saddOverflow_eq]
  simp only [BitVec.msb_and, BitVec.msb_xor]
  cases left.msb <;> cases right.msb <;> cases (left + right).msb <;> decide

/-- SETG tests neither equal nor signed-less after the selected TEST or CMP operation. -/
def greaterFlags (left right : Word) : Bool :=
  !(left == right) && !(lessFlags left right)

theorem greaterFlags_exact (left right : Word) :
    greaterFlags left right = right.slt left := by
  rw [greaterFlags, lessFlags_exact]
  have equivalent : (left == right) = (right == left) := by
    apply Bool.eq_iff_iff.mpr
    simp only [beq_iff_eq]
    exact eq_comm
  have relation := BitVec.slt_eq_sle_and_ne (x := right) (y := left)
  rw [BitVec.sle_eq_not_slt] at relation
  rw [relation, bne, ← equivalent]
  exact Bool.and_comm _ _

/-- Guard flag conditions for the exact decoded normalized operands. -/
theorem guard_flags (acc value : Word) :
    ((greaterFlags value 0 && greaterFlags acc (high - value)) ||
      (lessFlags value 0 && lessFlags acc (high - value + 1))) = acc.saddOverflow value := by
  rw [add_flag, upper, lower, greaterFlags_exact, greaterFlags_exact, lessFlags_exact, lessFlags_exact]
  exact Bool.or_comm _ _

theorem linked_normalized_guard (acc value : Word) :
    ((greaterFlags value 0 && greaterFlags acc (high - value)) ||
      (lessFlags value 0 && lessFlags acc (high - value + 1))) = CheckedArray.guard acc.toInt value.toInt := by
  rw [guard_flags, decoded_guard]

#print axioms residueComparison
#print axioms lessFlags_exact
#print axioms sub_overflow_mask
#print axioms add_overflow_mask
#print axioms greaterFlags_exact
#print axioms guard_flags
#print axioms linked_normalized_guard

end T41Binary
