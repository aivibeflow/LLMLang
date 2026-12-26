import Lean

namespace T51

structure Result where
  outcome : Int
  a : Int
  b : Int
  deriving DecidableEq

def decide (a b delta : Int) : Result :=
  if delta > 0 then
    if a < delta then ⟨1, a, b⟩
    else if b + delta > 5 then ⟨2, a, b⟩
    else ⟨0, a - delta, b + delta⟩
  else
    if b + delta < 0 then ⟨1, a, b⟩
    else if a - delta > 5 then ⟨2, a, b⟩
    else ⟨0, a - delta, b + delta⟩

def encode (result : Result) : Int :=
  36 * result.outcome + 6 * result.a + result.b

theorem decision_preserves_bounds_and_sum (a b delta : Int)
    (aBound : 0 ≤ a ∧ a ≤ 5) (bBound : 0 ≤ b ∧ b ≤ 5) :
    let r := decide a b delta
    (0 ≤ r.a ∧ r.a ≤ 5) ∧ (0 ≤ r.b ∧ r.b ≤ 5) ∧ r.a + r.b = a + b := by
  dsimp [decide]
  split <;> split
  · exact ⟨aBound, bBound, rfl⟩
  · split
    · exact ⟨aBound, bBound, rfl⟩
    · dsimp
      omega
  · exact ⟨aBound, bBound, rfl⟩
  · split
    · exact ⟨aBound, bBound, rfl⟩
    · dsimp
      omega

theorem insufficiency_precedes_capacity (a b delta : Int)
    (insufficient : (delta > 0 ∧ a < delta) ∨ (delta ≤ 0 ∧ b + delta < 0)) :
    decide a b delta = ⟨1, a, b⟩ := by
  rcases insufficient with h | h
  · simp [decide, h.1, h.2]
  · have direction : ¬ delta > 0 := by omega
    simp [decide, direction, h.2]

structure Receipt where
  client : Nat
  rev : Nat
  result : Result
  deriving DecidableEq

structure State where
  a : Int
  b : Int
  rev : Nat
  rows : List Receipt
  deriving DecidableEq

def attempt (state : State) (expectedRev client : Nat) (delta : Int) : State :=
  if expectedRev = state.rev then
    let r := decide state.a state.b delta
    ⟨r.a, r.b, state.rev + 1, state.rows ++ [⟨client, state.rev + 1, r⟩]⟩
  else state

theorem stale_preserves_state (state : State) (expectedRev client : Nat) (delta : Int)
    (stale : expectedRev ≠ state.rev) : attempt state expectedRev client delta = state := by
  simp [attempt, stale]

theorem current_appends_exact_receipt (state : State) (client : Nat) (delta : Int) :
    let next := attempt state state.rev client delta
    let result := decide state.a state.b delta
    next.rows = state.rows ++ [⟨client, next.rev, result⟩] ∧
    next.rev = state.rev + 1 ∧ (next.a, next.b) = (result.a, result.b) := by
  simp [attempt]

theorem publications_count (state : State) (expectedRev client : Nat) (delta : Int)
    (valid : state.rev = state.rows.length) :
    (attempt state expectedRev client delta).rev = (attempt state expectedRev client delta).rows.length := by
  unfold attempt
  split
  · simp [valid]
  · exact valid

#print axioms T51.decision_preserves_bounds_and_sum
#print axioms T51.insufficiency_precedes_capacity
#print axioms T51.stale_preserves_state
#print axioms T51.current_appends_exact_receipt
#print axioms T51.publications_count

end T51

def main : IO Unit := do
  for a in List.range 6 do
    for b in List.range 6 do
      for delta in ([-4, -3, -2, -1, 1, 2, 3, 4] : List Int) do
        IO.println s!"{a},{b},{delta},{T51.encode (T51.decide a b delta)}"
