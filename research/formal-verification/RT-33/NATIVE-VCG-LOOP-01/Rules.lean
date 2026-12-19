import Lean

namespace NativeLoop

inductive Runs (guard : State → Prop) (step : State → State → List Event → Prop) :
    State → State → List Event → Prop where
  | exit : ¬ guard start → Runs guard step start start []
  | body : guard start → step start next emitted → Runs guard step next finish rest →
      Runs guard step start finish (emitted ++ rest)

/-- Initiation, step preservation and the exit obligation imply partial correctness. -/
theorem partial_correctness (guard : State → Prop) (step : State → State → List Event → Prop)
    (invariant post : State → Prop)
    (preserve : ∀ a b events, invariant a → guard a → step a b events → invariant b)
    (exit : ∀ s, invariant s → ¬ guard s → post s)
    (start finish : State) (events : List Event)
    (initial : invariant start) (run : Runs guard step start finish events) : post finish := by
  induction run with
  | exit stop => exact exit _ initial stop
  | body enabled single _ ih => exact ih (preserve _ _ _ initial enabled single)

/-- A per-iteration frame holds for every event in a finite execution. -/
theorem trace_frame (guard : State → Prop) (step : State → State → List Event → Prop)
    (invariant : State → Prop) (legal : Event → Prop)
    (preserve : ∀ a b events, invariant a → guard a → step a b events → invariant b)
    (framed : ∀ a b events, invariant a → guard a → step a b events → ∀ e ∈ events, legal e)
    (start finish : State) (events : List Event) (initial : invariant start)
    (run : Runs guard step start finish events) : ∀ e ∈ events, legal e := by
  induction run with
  | exit _ => simp
  | body enabled single _ ih =>
    intro e occurrence
    rcases List.mem_append.mp occurrence with earlier | later
    · exact framed _ _ _ initial enabled single e earlier
    · exact ih (preserve _ _ _ initial enabled single) e later

/-- A progress obligation and a decreasing natural rank construct a finite exit. -/
theorem exits (guard : State → Prop) [DecidablePred guard]
    (step : State → State → List Event → Prop)
    (invariant : State → Prop) (rank : State → Nat)
    (progress : ∀ a, invariant a → guard a → ∃ b events, step a b events)
    (preserve : ∀ a b events, invariant a → guard a → step a b events → invariant b)
    (decreases : ∀ a b events, invariant a → guard a → step a b events → rank b < rank a)
    (start : State) (initial : invariant start) : ∃ finish events, Runs guard step start finish events := by
  induction start using (measure rank).wf.induction with
  | h a ih =>
    by_cases enabled : guard a
    · obtain ⟨b, chunk, move⟩ := progress a initial enabled
      obtain ⟨finish, rest, done⟩ := ih b (decreases a b chunk initial enabled move) (preserve a b chunk initial enabled move)
      exact ⟨finish, chunk ++ rest, .body enabled move done⟩
    · exact ⟨a, [], .exit enabled⟩

/-- Strict decrease across every enabled step excludes an infinite sequence of such steps. -/
theorem no_infinite_descent (rank : State → Nat) (states : Nat → State)
    (decreases : ∀ n, rank (states (n + 1)) < rank (states n)) : False := by
  have bound (n : Nat) : rank (states n) + n ≤ rank (states 0) := by
    induction n with
    | zero => simp
    | succ n ih => have d := decreases n; omega
  have exhausted := bound (rank (states 0) + 1)
  omega

#print axioms partial_correctness
#print axioms trace_frame
#print axioms exits
#print axioms no_infinite_descent

end NativeLoop
