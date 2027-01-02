import Guards
import Prefix

namespace OrderedSum

theorem decoded_guard (acc value : Word) :
    acc.saddOverflow value = CheckedArray.guard acc.toInt value.toInt := by
  have inRange : CheckedArray.InI64 acc.toInt := bounds acc
  have fit := CheckedArray.guard_exact acc.toInt value.toInt inRange
  have exact : acc.saddOverflow value = false ↔
      CheckedArray.InI64 (acc.toInt + value.toInt) := by
    rw [add_flag, Bool.or_eq_false_iff]
    simp only [Bool.eq_false_iff]
    change (¬ lower acc value ∧ ¬ upper acc value) ↔ _
    rw [lower_exact, upper_exact]
    unfold CheckedArray.InI64 CheckedArray.lo CheckedArray.hi
    omega
  cases left : acc.saddOverflow value <;>
    cases right : CheckedArray.guard acc.toInt value.toInt <;>
    simp_all

def runWords : List Word → Word → Nat → CheckedArray.Outcome × List Nat
  | [], acc, _ => (.sum acc.toInt, [])
  | value :: rest, acc, index =>
    if acc.saddOverflow value then (.overflow index, [index])
    else
      let tail := runWords rest (acc + value) (index + 1)
      (tail.1, index :: tail.2)

theorem decoded_run (values : List Word) (acc : Word) (index : Nat) :
    runWords values acc index = CheckedArray.execute (values.map BitVec.toInt) acc.toInt index := by
  induction values generalizing acc index with
  | nil => rfl
  | cons value rest induction =>
    simp only [runWords, List.map_cons, CheckedArray.execute, ← decoded_guard]
    split
    · rfl
    · rename_i admitted
      rw [induction, BitVec.toInt_add_of_not_saddOverflow admitted]

theorem ordered_loaded_model (values : List Word) :
    let source := values.map BitVec.toInt
    match runWords values 0 0 with
    | (.sum total, reads) =>
       CheckedArray.prefixesFit source 0 ∧ total = source.sum ∧ reads = List.range' 0 source.length
    | (.overflow index, reads) =>
       CheckedArray.firstFailure source 0 index ∧ reads = List.range' 0 (index + 1) := by
  rw [decoded_run]
  exact CheckedArray.ordered_view (values.map BitVec.toInt)

theorem decoded_completion (length index : Nat) (inside : index < length) :
    (length - 1 = index ↔ length = index + 1) := by omega

theorem decoded_next_cursor (base length index : Nat)
    (admittedView : base + 8 * length ≤ 2 ^ 64)
    (advance : index + 1 < length) :
    (base + 8 * index + 8) % (2 ^ 64) = base + 8 * (index + 1) ∧
    (base + 8 * (index + 1)) % (2 ^ 64) = base + 8 * (index + 1) ∧
    (index + 1) % (2 ^ 64) = index + 1 ∧ (index + 2) % (2 ^ 64) = index + 2 := by
  have pointerFits : base + 8 * (index + 1) < 2 ^ 64 := by omega
  have firstFits : index + 1 < 2 ^ 64 := by omega
  have nextFits : index + 2 < 2 ^ 64 := by omega
  have aligned : base + 8 * index + 8 = base + 8 * (index + 1) := by omega
  simp [aligned, Nat.mod_eq_of_lt pointerFits, Nat.mod_eq_of_lt firstFits, Nat.mod_eq_of_lt nextFits]

#print axioms decoded_guard
#print axioms decoded_run
#print axioms ordered_loaded_model
#print axioms decoded_completion
#print axioms decoded_next_cursor

end OrderedSum
