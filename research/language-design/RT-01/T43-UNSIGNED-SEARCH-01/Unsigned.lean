import Search

namespace UnsignedSearch

open LLMLang.DafnyP02

abbrev Interval := Nat × Nat
abbrev Probe := Nat × Nat × Nat

def run (read : Nat → Int) (key : Int) (lo hi : Nat) : Option Nat × List Probe :=
  if active : lo < hi then
    let middle := lo + (hi - lo) / 2
    let next :=
      if read middle < key then run read key (middle + 1) hi
      else if key < read middle then run read key lo middle
      else (some middle, [])
    (next.1, (lo, hi, middle) :: next.2)
  else (none, [])
termination_by hi - lo
decreasing_by all_goals omega

theorem result_agrees (read : Nat → Int) (key : Int) (lo hi : Nat) :
    (run read key lo hi).1 = search read key lo hi := by
  rw [run, search]
  by_cases h : lo < hi
  · rw [dite_eq_left h, dite_eq_left h]
    dsimp only
    split
    · apply result_agrees
    · split
      · apply result_agrees
      · rfl
  · simp [h]
termination_by hi - lo
decreasing_by all_goals omega

theorem legal_probes (read : Nat → Int) (key : Int) (lo hi length : Nat) (bound : hi ≤ length)
    (p : Probe) (observed : p ∈ (run read key lo hi).2) :
    p.1 ≤ p.2.2 ∧ p.2.2 < p.2.1 ∧ p.2.1 ≤ length := by
  rw [run] at observed
  by_cases h : lo < hi
  · rw [dite_eq_left h] at observed
    simp only [List.mem_cons] at observed
    rcases observed with (head | tail)
    · subst p
      have step := stepBounds h
      exact ⟨step.1, step.2.1, bound⟩
    · split at tail
      · exact legal_probes read key _ _ length bound p tail
      · split at tail
        · exact legal_probes read key _ _ length (by omega) p tail
        · simp at tail
  · simp [h] at observed
termination_by hi - lo
decreasing_by all_goals omega

theorem correct (read : Nat → Int) (key : Int) (length : Nat) (sorted : Sorted read length) :
    Correct read length key (run read key 0 length).1 := by
  rw [result_agrees]
  exact wholePrefixCorrect read key length sorted

theorem machine_step {lo hi length base : Nat}
    (active : lo < hi) (bounded : hi ≤ length) (u64 : length < 2 ^ 64)
    (endAddress : base + 8 * (length - 1) < 2 ^ 64) :
    let middle := lo + (hi - lo) / 2
    hi - lo < 2 ^ 64 ∧ middle + 1 < 2 ^ 64 ∧ middle < 2 ^ 63 ∧
      base + 8 * middle < 2 ^ 64 ∧ hi - (middle + 1) < hi - lo ∧ middle - lo < hi - lo := by
  have step := stepBounds active
  dsimp at step ⊢
  omega

def lowerUpdate (stalled : Bool) (lo hi : Nat) : Interval :=
  (lo + (hi - lo) / 2 + if stalled then 0 else 1, hi)

theorem unchanged_singleton : lowerUpdate true 0 1 = (0, 1) ∧ lowerUpdate false 0 1 = (1, 1) := by
  decide

theorem examples :
    run (fun _ => 3) 3 0 3 = (some 1, [(0, 3, 1)]) ∧
    run (fun _ => 3) 1 0 3 = (none, [(0, 3, 1), (0, 1, 0)]) ∧
    run (fun _ => 3) 3 0 0 = (none, []) := by
  constructor
  · rw [run]
    decide
  · constructor
    · rw [run]
      simp only [Nat.zero_lt_succ, ↓reduceDIte]
      rw [ite_eq_right (by decide : ¬ (3 : Int) < 1), ite_eq_left (by decide : (1 : Int) < 3)]
      rw [show 0 + (3 - 0) / 2 = 1 by decide, run]
      simp only [Nat.zero_lt_succ, ↓reduceDIte]
      rw [ite_eq_right (by decide : ¬ (3 : Int) < 1), ite_eq_left (by decide : (1 : Int) < 3)]
      rw [show 0 + (1 - 0) / 2 = 0 by decide, run]
      decide
    · rw [run]
      decide

def view (read : Nat → Int) (key : Int) (length : Nat) :=
  (read, run read key 0 length)

theorem read_only (read : Nat → Int) (key : Int) (length address : Nat) :
    (view read key length).1 address = read address := rfl

#print axioms result_agrees
#print axioms legal_probes
#print axioms correct
#print axioms machine_step
#print axioms unchanged_singleton
#print axioms examples
#print axioms read_only

end UnsignedSearch
