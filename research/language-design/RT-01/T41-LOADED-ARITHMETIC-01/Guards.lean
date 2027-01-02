import Init.Data.BitVec.Lemmas
import Lean.Elab.Tactic.Omega

namespace OrderedSum

abbrev Word := BitVec 64
def high : Word := 0x7fffffffffffffff
def low : Word := 0x8000000000000000

def upper (acc value : Word) : Bool :=
  (0 : Word).slt value && (high - value).slt acc

def lower (acc value : Word) : Bool :=
  value.slt 0 && acc.slt (high - value + 1)

theorem bounds (value : Word) :
    -9223372036854775808 ≤ value.toInt ∧ value.toInt ≤ 9223372036854775807 := by
  have lo := BitVec.le_toInt (x := value)
  have hi := BitVec.toInt_lt (x := value)
  omega

theorem lower_threshold (value : Word) (negative : value.toInt < 0) :
    (high - value + 1).toInt = -9223372036854775808 - value.toInt := by
  have shape : high - value + 1 = low - value := by
    rw [BitVec.sub_eq_add_neg, BitVec.sub_eq_add_neg, BitVec.add_assoc,
        BitVec.add_comm (-value) 1, ← BitVec.add_assoc]
    rfl
  rw [shape, BitVec.toInt_sub]
  change Int.bmod (-9223372036854775808 - value.toInt) 18446744073709551616 = _
  obtain ⟨lo, hi⟩ := bounds value
  apply Int.bmod_eq_of_le <;> omega

theorem upper_threshold (value : Word) (positive : 0 < value.toInt) :
    (high - value).toInt = 9223372036854775807 - value.toInt := by
  rw [BitVec.toInt_sub]
  change Int.bmod (9223372036854775807 - value.toInt) 18446744073709551616 = _
  obtain ⟨lo, hi⟩ := bounds value
  apply Int.bmod_eq_of_le <;> omega

theorem lower_exact (acc value : Word) :
    lower acc value ↔ acc.toInt + value.toInt < -9223372036854775808 := by
  simp only [lower, Bool.and_eq_true, BitVec.slt_iff_toInt_lt]
  obtain ⟨lo, hi⟩ := bounds acc
  constructor
  · rintro ⟨negative, order⟩
    rw [lower_threshold value negative] at order
    omega
  · intro order
    have negative : value.toInt < 0 := by omega
    exact ⟨negative, by rw [lower_threshold value negative]; omega⟩

theorem upper_exact (acc value : Word) :
    upper acc value ↔ 9223372036854775807 < acc.toInt + value.toInt := by
  simp only [upper, Bool.and_eq_true, BitVec.slt_iff_toInt_lt]
  obtain ⟨lo, hi⟩ := bounds acc
  constructor
  · rintro ⟨positive, order⟩
    rw [upper_threshold value positive] at order
    omega
  · intro order
    have positive : 0 < value.toInt := by omega
    exact ⟨positive, by rw [upper_threshold value positive]; omega⟩

theorem add_flag (acc value : Word) :
    acc.saddOverflow value = (lower acc value || upper acc value) := by
  rw [Bool.eq_iff_iff, Bool.or_eq_true, lower_exact, upper_exact]
  simp only [BitVec.saddOverflow, Bool.or_eq_true, decide_eq_true_eq]
  omega

theorem successful_add (acc value : Word) (safeLower : ¬ lower acc value)
    (safeUpper : ¬ upper acc value) :
    (acc + value).toInt = acc.toInt + value.toInt := by
  apply BitVec.toInt_add_of_not_saddOverflow
  rw [add_flag, Bool.or_eq_true]
  exact not_or_intro safeLower safeUpper

theorem initial_safe (value : Word) :
    ¬ (0 : Word).saddOverflow value := by
  rw [add_flag, Bool.or_eq_true, lower_exact, upper_exact]
  change ¬ (0 + value.toInt < -9223372036854775808 ∨ 9223372036854775807 < 0 + value.toInt)
  obtain ⟨lo, hi⟩ := bounds value
  omega

#print axioms lower_threshold
#print axioms upper_threshold
#print axioms lower_exact
#print axioms upper_exact
#print axioms add_flag
#print axioms successful_add
#print axioms initial_safe

end OrderedSum
