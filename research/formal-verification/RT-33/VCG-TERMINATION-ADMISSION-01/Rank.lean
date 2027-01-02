import Std.Tactic

def countdown : Nat → Nat
  | 0 => 0
  | n + 1 => countdown n

theorem countdown_exit (n : Nat) : countdown n = 0 := by
  induction n with
  | zero => rfl
  | succ n ih => exact ih

theorem decrement_progress (n : Nat) (active : 0 < n) (fits : n ≤ 255) :
    n - 1 ≤ 255 ∧ n - 1 < n := by omega

theorem rank_bounded (n : Nat) (fits : n ≤ 255) : 0 ≤ n ∧ n ≤ 255 :=
  ⟨Nat.zero_le _, fits⟩

theorem inverse_rank_not_decreasing : ¬ (255 - (1 - 1 : Nat) < 255 - 1) := by decide

theorem stutter_not_decreasing : ¬ (1 < (1 : Nat)) := by decide

theorem wrong_exit_not_zero : (1 : Nat) ≠ 0 := by decide

#print axioms countdown_exit
#print axioms decrement_progress
#print axioms rank_bounded
#print axioms inverse_rank_not_decreasing
#print axioms stutter_not_decreasing
#print axioms wrong_exit_not_zero
