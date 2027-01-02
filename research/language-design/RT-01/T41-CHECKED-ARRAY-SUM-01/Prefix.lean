import Std

namespace CheckedArray

def lo : Int := -9223372036854775808
def hi : Int := 9223372036854775807

def InI64 (value : Int) : Prop := lo ≤ value ∧ value ≤ hi
instance (value : Int) : Decidable (InI64 value) := inferInstanceAs (Decidable (_ ∧ _))

def guard (acc value : Int) : Bool :=
  (decide (0 < value) && decide (hi - value < acc)) ||
  (decide (value < 0) && decide (acc < lo - value))

inductive Outcome where
  | sum (value : Int)
  | overflow (index : Nat)
  deriving DecidableEq, Repr

def execute : List Int → Int → Nat → Outcome × List Nat
  | [], acc, _ => (.sum acc, [])
  | value :: rest, acc, index =>
    if guard acc value then (.overflow index, [index])
    else
      let tail := execute rest (acc + value) (index + 1)
      (tail.1, index :: tail.2)

def prefixesFit (values : List Int) (acc : Int) : Prop :=
  ∀ count, count ≤ values.length → InI64 (acc + (values.take count).sum)

def firstFailure (values : List Int) (acc : Int) (before : Nat) : Prop :=
  before < values.length ∧
  (∀ count, count ≤ before → InI64 (acc + (values.take count).sum)) ∧
  ¬InI64 (acc + (values.take (before + 1)).sum)

theorem guard_exact (acc value : Int) (ha : InI64 acc) :
    guard acc value = false ↔ InI64 (acc + value) := by
  unfold guard InI64 at *
  simp only [Bool.or_eq_false_iff, Bool.and_eq_false_iff, decide_eq_false_iff_not]
  omega

theorem guard_subtractions (value : Int) (hv : InI64 value) :
    (0 < value → InI64 (hi - value)) ∧ (value < 0 → InI64 (lo - value)) := by
  unfold InI64 at *
  have limits : lo ≤ 0 ∧ 0 ≤ hi := by decide
  omega

theorem take_cons (value acc : Int) (rest : List Int) (count : Nat) :
    acc + ((value :: rest).take (count + 1)).sum = (acc + value) + (rest.take count).sum := by
  simp [List.take_succ_cons, List.sum_cons, Int.add_assoc]

theorem checked (values : List Int) (acc : Int) (index : Nat) (ha : InI64 acc) :
    match execute values acc index with
    | (.sum total, reads) =>
        prefixesFit values acc ∧ total = acc + values.sum ∧
        reads = List.range' index values.length
    | (.overflow stopped, reads) =>
        ∃ before, stopped = index + before ∧ firstFailure values acc before ∧
          reads = List.range' index (before + 1) := by
  induction values generalizing acc index with
  | nil =>
      simp [execute, prefixesFit, ha]
  | cons value rest ih =>
      rw [execute]
      cases gate : guard acc value
      · have next := (guard_exact acc value ha).mp gate
        simp only [Bool.false_eq_true, ↓reduceIte]
        have follow := ih (acc + value) (index + 1) next
        cases result : execute rest (acc + value) (index + 1) with
        | mk outcome reads =>
          cases outcome with
          | sum total =>
            simp only [result] at follow
            obtain ⟨fits, exact, ordered⟩ := follow
            change prefixesFit (value :: rest) acc ∧ _ ∧ _
            refine ⟨?_, ?_, ?_⟩
            · intro count bound
              cases count with
              | zero => simpa using ha
              | succ count =>
                rw [take_cons]
                exact fits count (by simpa using bound)
            · simpa [List.sum_cons, Int.add_assoc] using exact
            · simp [ordered, List.range'_succ]
          | overflow stopped =>
            simp only [result] at follow
            obtain ⟨before, position, ⟨inside, fits, failure⟩, ordered⟩ := follow
            change ∃ offset, stopped = index + offset ∧ firstFailure (value :: rest) acc offset ∧ _
            refine ⟨before + 1, by omega, ⟨by simpa using inside, ?_, ?_⟩, ?_⟩
            · intro count bound
              cases count with
              | zero => simpa using ha
              | succ count =>
                rw [take_cons]
                exact fits count (by omega)
            · rw [take_cons]
              exact failure
            · simp [ordered, List.range'_succ]
      · have fails : ¬ InI64 (acc + value) := by
          intro fit
          have off := (guard_exact acc value ha).mpr fit
          simp [gate] at off
        simp only [↓reduceIte]
        refine ⟨0, by simp, ⟨by simp, ?_, ?_⟩, by simp [List.range'_succ]⟩
        · intro count bound
          have : count = 0 := by omega
          simpa [this] using ha
        · simpa using fails

theorem cursor_progress (index remaining length : Nat)
    (within : index + remaining = length) (next : 1 < remaining) (u64 : length < 2 ^ 64) :
    index + 1 + (remaining - 1) = length ∧ remaining - 1 < remaining ∧ index + 1 < 2 ^ 64 := by
  omega

def readOnlyView (memory : Nat → Int) (base length : Nat) :
    (Nat → Int) × (Outcome × List Nat) :=
  (memory, execute ((List.range' base length).map memory) 0 0)

theorem view_frame (memory : Nat → Int) (base length address : Nat) :
    (readOnlyView memory base length).1 address = memory address := rfl

theorem ordered_view (values : List Int) :
    match execute values 0 0 with
    | (.sum total, reads) => prefixesFit values 0 ∧ total = values.sum ∧ reads = List.range' 0 values.length
    | (.overflow stopped, reads) => firstFailure values 0 stopped ∧ reads = List.range' 0 (stopped + 1) := by
  have result := checked values 0 0 (by decide)
  cases h : execute values 0 0 with
  | mk tag reads =>
    cases tag with
    | sum total => simpa [h] using result
    | overflow stopped =>
        rw [h] at result
        obtain ⟨before, position, failure, ordered⟩ := result
        simp only [Nat.zero_add] at position
        subst before
        exact ⟨failure, ordered⟩

theorem examples :
    execute [] 0 0 = (.sum 0, []) ∧
    execute [hi, -1, 1] 0 0 = (.sum hi, [0, 1, 2]) ∧
    execute [hi, 1, -1] 0 0 = (.overflow 1, [0, 1]) ∧
    execute [lo, -1, 1] 0 0 = (.overflow 1, [0, 1]) := by decide

theorem final_only_misses_first_failure :
    InI64 ([hi, 1, -1].sum) ∧ execute [hi, 1, -1] 0 0 = (.overflow 1, [0, 1]) := by decide

#print axioms guard_exact
#print axioms guard_subtractions
#print axioms cursor_progress
#print axioms view_frame
#print axioms ordered_view
#print axioms examples
#print axioms final_only_misses_first_failure

end CheckedArray
