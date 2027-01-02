import Std

set_option warningAsError true

/-!
All-input laws for the ordinary frame dispatcher and its continuation.
The Rust checker identifies these shapes in the resolved typed source.
This file checks the laws independently of the source interpreter.
-/

namespace FrameDispatchTransition

-- A completed arm carries either a result or a rejection. A rejected
-- payload does not restart the scan.
inductive Outcome
  | kind (value : Nat)
  | rejected
  deriving DecidableEq

def scan (chosen : Option Outcome) (arms : List (Bool × Outcome)) : Option Outcome :=
  match arms with
  | [] => chosen
  | (enabled, result) :: rest =>
    scan (match chosen with
      | some old => some old
      | none => if enabled then some result else none) rest

def first (arms : List (Bool × Outcome)) : Option Outcome :=
  match arms with
  | [] => none
  | (enabled, result) :: rest => if enabled then some result else first rest

theorem selected_skips_later_arms (old : Outcome) (arms : List (Bool × Outcome)) :
    scan (some old) arms = some old := by
  induction arms with
  | nil => rfl
  | cons arm tail ih => cases arm; exact ih

theorem unselected_dispatch_is_first (arms : List (Bool × Outcome)) :
    scan none arms = first arms := by
  induction arms with
  | nil => rfl
  | cons arm tail ih =>
    obtain ⟨enabled, result⟩ := arm
    cases enabled <;> simp [scan, first, ih, selected_skips_later_arms]

-- A trace includes the first false test but excludes later tests. The
-- source matcher checks the left-to-right list, including membership
-- before the payload and priority before testing membership.
def demand (tests : List Bool) : List Bool :=
  match tests with
  | [] => []
  | bit :: rest => bit :: if bit then demand rest else []

theorem declined_skips_tail (rest : List Bool) :
    demand (false :: rest) = [false] := rfl

theorem prefix_enabled (rest : List Bool) :
    demand (true :: rest) = true :: demand rest := rfl

theorem register_declines_before_padding_if_out_of_arity (padding : Bool) :
    demand [true, true, false, padding] = [true, true, false] := rfl

theorem register_declines_before_payload_if_other_opcode (inArity padding : Bool) :
    demand [true, false, inArity, padding] = [true, false] := rfl

def cellWrite (cells : Nat → Nat) (pos value : Nat) (atPos : Nat) : Nat :=
  if atPos = pos then value else cells atPos

def clear (cells : Nat → Nat) (cursor : Nat) (steps : Nat) : Nat → Nat :=
  match steps with
  | 0 => cells
  | steps + 1 => clear (cellWrite cells cursor 0) (cursor + 1) steps

-- The clearing invariant is pointwise and leaves all other cells intact.
theorem clear_range (cells : Nat → Nat) (cursor steps atPos : Nat) :
    clear cells cursor steps atPos =
      if cursor ≤ atPos ∧ atPos < cursor + steps then 0 else cells atPos := by
  induction steps generalizing cells cursor with
  | zero =>
    have impossible : ¬ (cursor ≤ atPos ∧ atPos < cursor + 0) := by omega
    rw [clear]
    split
    · next h => exact (impossible h).elim
    · rfl
  | succ steps ih =>
    rw [clear, ih]
    by_cases same : atPos = cursor
    · subst atPos
      have here : cursor ≤ cursor ∧ cursor < cursor + (steps + 1) := by omega
      have before : ¬ (cursor + 1 ≤ cursor ∧ cursor < cursor + 1 + steps) := by omega
      simp [here, before, cellWrite]
    · by_cases inside : cursor ≤ atPos ∧ atPos < cursor + (steps + 1)
      · have next : cursor + 1 ≤ atPos ∧ atPos < cursor + 1 + steps := by omega
        simp [inside, next]
      · have next : ¬ (cursor + 1 ≤ atPos ∧ atPos < cursor + 1 + steps) := by omega
        simp [inside, next, cellWrite, same]

def commitRecord (cells : Nat → Nat) (closes : Bool) (start index kind : Nat) : Nat → Nat :=
  cellWrite (if closes then clear cells start (index - start) else cells) index kind

theorem continuation_cells (cells : Nat → Nat) (closes : Bool) (start index kind atPos : Nat)
    (ordered : start ≤ index) :
    commitRecord cells closes start index kind atPos =
      if atPos = index then kind
      else if closes = true ∧ start ≤ atPos ∧ atPos < index then 0 else cells atPos := by
  have stop : start + (index - start) = index := by omega
  cases closes <;> simp [commitRecord, cellWrite, clear_range, stop]

-- A cleared kind masks any old writable bit. The assignment rule
-- observes that bit only for a nonzero, visible prior kind.
def canAssign (visibleKind : Nat) (writable : Bool) : Bool :=
  if visibleKind = 0 then false else writable

theorem cleared_cells_do_not_expose_mutability (cells : Nat → Nat)
    (start index kind atPos : Nat) (writable : Bool)
    (inside : start ≤ atPos ∧ atPos < index) :
    canAssign (commitRecord cells true start index kind atPos) writable = false := by
  have ordered : start ≤ index := by omega
  have distinct : atPos ≠ index := by omega
  rw [continuation_cells cells true start index kind atPos ordered]
  simp [distinct, inside, canAssign]

-- The ordinal and slot hypotheses come from the exact layout and stride
-- contracts and the source guard. The inequalities range over naturals.
theorem record_geometry (count index slot length : Nat)
    (bounds : 1 ≤ count ∧ count ≤ 256 ∧ index < count ∧ slot ≤ 4)
    (layout : length = 4 + 5 * count) :
    index < 256 ∧ 4 + 5 * index + slot < length ∧ length ≤ 1284 := by omega

def invariant (count index start ending closer : Nat) : Prop :=
  start ≤ index ∧ index ≤ count ∧
    ((ending = 0 ∧ closer = 0) ∨ (index < ending ∧ ending < count ∧ (closer = 114 ∨ closer = 101)))

theorem initial (count : Nat) : invariant count 0 0 0 0 :=
  ⟨Nat.le_refl _, Nat.zero_le _, Or.inl ⟨rfl, rfl⟩⟩

theorem close_preserves (count index : Nat) (still : index < count) :
    invariant count (index + 1) index 0 0 := by
  exact ⟨by omega, by omega, Or.inl ⟨rfl, rfl⟩⟩

theorem open_preserves (count index target closer : Nat)
    (within : index + 1 < target ∧ target < count) (tag : closer = 114 ∨ closer = 101) :
    invariant count (index + 1) (index + 1) target closer := by
  exact ⟨Nat.le_refl _, by omega, Or.inr ⟨within.1, within.2, tag⟩⟩

theorem ordinary_preserves (count index start ending closer : Nat)
    (before : invariant count index start ending closer)
    (still : index < count) (notClosing : ending ≠ index + 1) :
    invariant count (index + 1) start ending closer := by
  obtain ⟨startBound, _, inactive | ⟨low, high, tag⟩⟩ := before
  · exact ⟨by omega, by omega, Or.inl inactive⟩
  · exact ⟨by omega, by omega, Or.inr ⟨by omega, high, tag⟩⟩

theorem decrease_both_variants (counter bound : Nat) (strict : counter < bound) :
    bound - (counter + 1) < bound - counter := by omega

theorem final_kind_is_last_write (cells : Nat → Nat) (closes : Bool)
    (start index kind count : Nat) (last : count = index + 1) :
    commitRecord cells closes start index kind (count - 1) = kind := by
  have same : count - 1 = index := by omega
  simp [commitRecord, cellWrite, same]

#print axioms unselected_dispatch_is_first
#print axioms continuation_cells
#print axioms cleared_cells_do_not_expose_mutability
#print axioms record_geometry
#print axioms ordinary_preserves
#print axioms final_kind_is_last_write

end FrameDispatchTransition
