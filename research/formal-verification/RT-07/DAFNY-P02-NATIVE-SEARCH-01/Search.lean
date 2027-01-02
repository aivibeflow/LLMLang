import Lean

namespace LLMLang.DafnyP02

/-- Monotonicity on the admitted prefix, with no constraint on the read model outside it. -/
def Sorted (read : Nat → Int) (length : Nat) : Prop :=
  ∀ i j, i ≤ j → j < length → read i ≤ read j

/-- All matches in the original prefix still lie inside the current search interval. -/
def Remaining (read : Nat → Int) (key : Int) (length lo hi : Nat) : Prop :=
  ∀ i, i < length → read i = key → lo ≤ i ∧ i < hi

/-- A hit identifies an in-range equal value. A miss excludes every admitted position. -/
def Correct (read : Nat → Int) (length : Nat) (key : Int) : Option Nat → Prop
  | some i => i < length ∧ read i = key
  | none => ∀ i, i < length → read i ≠ key

/-- The midpoint stays in the half-open interval, and each update decreases its size. -/
theorem stepBounds {lo hi : Nat} (active : lo < hi) :
    let middle := lo + (hi - lo) / 2
    lo ≤ middle ∧ middle < hi ∧ hi - (middle + 1) < hi - lo ∧ middle - lo < hi - lo := by
  dsimp
  omega

/-- Recursive representation of the loop, with the exact source midpoint and branches. -/
def search (read : Nat → Int) (key : Int) (lo hi : Nat) : Option Nat :=
  if active : lo < hi then
    let middle := lo + (hi - lo) / 2
    if read middle < key then
      search read key (middle + 1) hi
    else if key < read middle then
      search read key lo middle
    else some middle
  else none
termination_by hi - lo
decreasing_by
  all_goals omega

theorem searchCorrect (read : Nat → Int) (key : Int) (length : Nat)
    (order : Sorted read length) (lo hi : Nat) (ordered : lo ≤ hi) (bounded : hi ≤ length)
    (invariant : Remaining read key length lo hi) : Correct read length key (search read key lo hi) := by
  rw [search]
  by_cases active : lo < hi
  · rw [dite_eq_left active]
    let middle := lo + (hi - lo) / 2
    change Correct read length key
      (if read middle < key then search read key (middle + 1) hi
       else if key < read middle then search read key lo middle else some middle)
    have bounds := stepBounds active
    have left : lo ≤ middle := bounds.1
    have right : middle < hi := bounds.2.1
    by_cases below : read middle < key
    · rw [ite_eq_left below]
      apply searchCorrect read key length order (middle + 1) hi (by omega) bounded
      intro i legal equal
      obtain ⟨_, upper⟩ := invariant i legal equal
      refine ⟨?_, upper⟩
      by_cases retained : middle < i
      · omega
      · have compare := order i middle (by omega) (by omega)
        omega
    · rw [ite_eq_right below]
      by_cases above : key < read middle
      · rw [ite_eq_left above]
        apply searchCorrect read key length order lo middle left (by omega)
        intro i legal equal
        obtain ⟨lower, _⟩ := invariant i legal equal
        refine ⟨lower, ?_⟩
        by_cases retained : i < middle
        · exact retained
        · have compare := order middle i (by omega) legal
          omega
      · rw [ite_eq_right above]
        exact ⟨by omega, by omega⟩
  · rw [dite_eq_right active]
    intro i legal equal
    have interval := invariant i legal equal
    omega
termination_by hi - lo
decreasing_by
  all_goals omega

theorem wholePrefixCorrect (read : Nat → Int) (key : Int) (length : Nat)
    (order : Sorted read length) : Correct read length key (search read key 0 length) := by
  exact searchCorrect read key length order 0 length (by omega) (by omega)
    (fun _ legal _ => ⟨Nat.zero_le _, legal⟩)

/-- The machine midpoint and increment stay within the admitted nonnegative length bound. -/
theorem indexArithmetic {lo hi limit : Nat}
    (active : lo < hi) (width : hi ≤ limit) :
    let offset := (hi - lo) / 2
    hi - lo ≤ limit ∧ lo + offset ≤ limit ∧ lo + offset + 1 ≤ limit := by
  have comparison := stepBounds active
  dsimp at comparison ⊢
  omega

/-- Replacing the lower branch with an empty interval can discard a real match. -/
theorem skipFaultWitness :
    let read : Nat → Int := fun i => if i = 2 then 7 else 0
    read (0 + (3 - 0) / 2) < 7 ∧ read 2 = 7 ∧ search read 7 3 3 = none := by
  dsimp only
  refine ⟨by decide, by decide, ?_⟩
  rw [search]
  decide

#print axioms stepBounds
#print axioms wholePrefixCorrect
#print axioms indexArithmetic
#print axioms skipFaultWitness

end LLMLang.DafnyP02
