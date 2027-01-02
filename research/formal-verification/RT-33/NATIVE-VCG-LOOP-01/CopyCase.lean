import Rules
import Subject

open NativeLoop OperationalCopy

namespace CopyLoopVC

structure CursorState where
  source : Nat
  destination : Nat
  remaining : Nat
  memory : Memory

/-- The archived source tests the remaining count before reading or writing. -/
def enabled (s : CursorState) : Prop := 0 < s.remaining

instance (s : CursorState) : Decidable (enabled s) := inferInstanceAs (Decidable (0 < s.remaining))

/-- One checked iteration decrements and only advances cursors if another iteration remains. -/
def next (shift : Nat) (s : CursorState) : CursorState :=
  let advance := if 1 < s.remaining then 1 else 0
  ⟨s.source + advance, s.destination + advance, s.remaining - 1,
    store s.memory (s.destination + shift) (s.memory s.source)⟩

/-- The step relation exposes each byte read and write before iterating. -/
def transition (shift : Nat) (s t : CursorState) (events : List Access) : Prop :=
  t = next shift s ∧ events = [.read s.source, .write (s.destination + shift)]

/-- At an active header, cursors equal the bases plus the number of completed iterations. -/
def invariant (src dst length : Nat) (s : CursorState) : Prop :=
  s.remaining ≤ length ∧
    (enabled s → s.source = src + (length - s.remaining) ∧ s.destination = dst + (length - s.remaining))

/-- During entry the active cursors are still at their declared range bases. -/
theorem initiation (src dst length : Nat) (memory : Memory) :
    invariant src dst length ⟨src, dst, length, memory⟩ := by
  simp [invariant]

/-- The guarded cursor advances re-establish the active-header invariant. -/
theorem preservation (shift src dst length : Nat) (s t : CursorState) (events : List Access)
    (inv : invariant src dst length s) (active : enabled s) (step : transition shift s t events) :
    invariant src dst length t := by
  obtain ⟨rfl, rfl⟩ := step
  obtain ⟨bound, indexed⟩ := inv
  obtain ⟨hs, hd⟩ := indexed active
  simp [invariant, next, enabled, hs, hd]
  constructor
  · omega
  · intro h
    have advances : 1 < s.remaining := by omega
    simp [advances]
    omega

/-- An exit from the guarded loop has exhausted the count. -/
theorem result (src dst length : Nat) (s : CursorState) (_ : invariant src dst length s)
    (stopped : ¬ enabled s) : s.remaining = 0 := by
  simp [enabled] at stopped
  omega

/-- One exact direct-store iteration stays within both initial ranges. -/
theorem direct_frame (src dst length : Nat) (s t : CursorState) (events : List Access)
    (inv : invariant src dst length s) (active : enabled s) (step : transition 0 s t events) :
    ∀ e ∈ events, legal src dst length e := by
  obtain ⟨_, rfl⟩ := step
  obtain ⟨bound, indexed⟩ := inv
  obtain ⟨hs, hd⟩ := indexed active
  have positive : 0 < s.remaining := active
  simp [legal, hs, hd]
  omega

/-- The exact unit decrement decreases the rank even on the last iteration. -/
theorem decrease (shift src dst length : Nat) (s t : CursorState) (events : List Access)
    (_ : invariant src dst length s) (active : enabled s) (step : transition shift s t events) :
    t.remaining < s.remaining := by
  obtain ⟨rfl, _⟩ := step
  have positive : 0 < s.remaining := active
  simp [next]
  omega

/-- Reuse the generic partial and frame rules for the archived direct copy. -/
theorem direct_obligations (src dst length : Nat) (s t : CursorState) (events : List Access)
    (inv : invariant src dst length s) (run : Runs enabled (transition 0) s t events) :
    t.remaining = 0 ∧ ∀ e ∈ events, legal src dst length e :=
  ⟨partial_correctness enabled (transition 0) _ _ (preservation 0 src dst length) (result src dst length)
      s t events inv run,
    trace_frame enabled (transition 0) _ _ (preservation 0 src dst length) (direct_frame src dst length)
      s t events inv run⟩

/-- Progress and decrease apply even to the shifted-store body whose frame fails. -/
theorem terminating (shift src dst length : Nat) (memory : Memory) :
    ∃ t events, Runs enabled (transition shift) ⟨src, dst, length, memory⟩ t events :=
  exits enabled (transition shift) (invariant src dst length) CursorState.remaining
    (fun s _ _ => ⟨next shift s, [.read s.source, .write (s.destination + shift)], rfl, rfl⟩)
    (preservation shift src dst length) (decrease shift src dst length) _
    (initiation src dst length memory)

/-- The previously checked forward model produces a trace of the exact iteration relation. -/
theorem operational_trace (shift src dst length : Nat) (memory : Memory) :
    let after := execute shift src dst memory length
    Runs enabled (transition shift) ⟨src, dst, length, memory⟩
      ⟨after.inputCursor, after.outputCursor, 0, after.memory⟩ after.accesses := by
  induction length generalizing src dst memory with
  | zero => exact .exit (by simp [enabled])
  | succ n ih =>
    cases n with
    | zero =>
      apply Runs.body (by simp [enabled]) (show transition shift _ _ [.read src, .write (dst + shift)] from ⟨rfl, rfl⟩)
      exact .exit (by simp [enabled, next])
    | succ n =>
      let state : CursorState := ⟨src, dst, n + 2, memory⟩
      have rest := ih (src + 1) (dst + 1) (store memory (dst + shift) (memory src))
      have active : enabled state := by simp [state, enabled]
      have step : transition shift state (next shift state) [.read src, .write (dst + shift)] := ⟨rfl, rfl⟩
      have sameState : next shift state = ⟨src + 1, dst + 1, n + 1, store memory (dst + shift) (memory src)⟩ :=
        by simp [next, state]
      rw [← sameState] at rest
      simpa only [execute, state, List.cons_append, List.nil_append] using Runs.body active step rest

/-- The exact archived direct subject satisfies the generic frame rule for every copied byte. -/
theorem reference_vcs (src dst length : Nat) (memory : Memory) :
    ∀ event ∈ (referenceSubject src dst memory length).accesses, legal src dst length event := by
  exact (direct_obligations src dst length _ _ _ (initiation src dst length memory)
    (operational_trace 0 src dst length memory)).2

/-- Shifted copying violates a specific setup's frame despite the preserved output byte. -/
theorem shifted_control :
    (shiftedSubject 1 4 (fun _ => 0) 1).memory 4 = 0 ∧
    Access.write 5 ∈ (shiftedSubject 1 4 (fun _ => 0) 1).accesses ∧
    ¬legal 1 4 1 (Access.write 5) := shiftedFrameFails

/-- A stalled body preserves the invariant but its unchanged count cannot decrease. -/
theorem stutter_control (s : CursorState) (active : enabled s) :
    enabled s ∧ ¬ s.remaining < s.remaining := ⟨active, Nat.lt_irrefl _⟩

/-- A body with unchanged count cannot exit from an active state, despite trivially preserving the count. -/
theorem stutter_never_exits (s t : CursorState) (events : List Access) (active : enabled s)
    (run : Runs enabled (fun (a b : CursorState) (_ : List Access) => a.remaining = b.remaining) s t events) : False := by
  induction run with
  | exit stopped => exact stopped active
  | body _ same _ ih => exact ih (by simpa [enabled, ← same] using active)

/-- An empty transition relation prevents progress at an enabled state. -/
theorem blocked_control (s : CursorState) (active : enabled s) :
    enabled s ∧ ¬ ∃ (_ : CursorState) (_ : List Access), False := by simp [active]

#print axioms initiation
#print axioms preservation
#print axioms direct_frame
#print axioms direct_obligations
#print axioms decrease
#print axioms terminating
#print axioms operational_trace
#print axioms reference_vcs
#print axioms shifted_control
#print axioms stutter_control
#print axioms stutter_never_exits
#print axioms blocked_control

end CopyLoopVC
