import Lean

namespace ProjectedCall

inductive Field where
  | lower | upper | reserve
  deriving DecidableEq, Repr

structure Owner where
  lower : Int
  upper : Int
  reserve : Int
  deriving DecidableEq, Repr

abbrev Write := Field × Int

/-- Read one field of the nested leaf or its disjoint sibling. -/
def readField (s : Owner) : Field → Int
  | .lower => s.lower
  | .upper => s.upper
  | .reserve => s.reserve

/-- Apply one exact projected write while preserving other fields. -/
def store (s : Owner) : Write → Owner
  | (.lower, v) => {s with lower := v}
  | (.upper, v) => {s with upper := v}
  | (.reserve, v) => {s with reserve := v}

/-- Execute a trace in order from the receiver state at the observation point. -/
def run (s : Owner) (writes : List Write) : Owner := writes.foldl store s

/-- A field absent from the write footprint retains its value. -/
theorem absent_field_preserved (writes : List Write) (s : Owner) (field : Field)
    (absent : field ∉ writes.map Prod.fst) :
    readField (run s writes) field = readField s field := by
  induction writes generalizing s with
  | nil => rfl
  | cons write tail ih =>
    simp only [List.map_cons, List.mem_cons, not_or] at absent
    change readField (run (store s write) tail) field = readField s field
    rw [ih _ absent.2]
    rcases write with ⟨target, value⟩
    cases field <;> cases target <;> simp_all [readField, store]

/-- Concatenate caller and callee footprints without losing repeated stores. -/
theorem run_append (s : Owner) (first rest : List Write) :
    run s (first ++ rest) = run (run s first) rest := by
  exact List.foldl_append

/-- Check the leaf invariant at its observation point. -/
def leafInvariant (s : Owner) : Prop := 0 ≤ s.lower ∧ s.lower ≤ s.upper

/-- Describe the exact provider's two ordered effects. -/
def providerWrites : List Write := [(.upper, 2), (.lower, 1)]

/-- The provider establishes its leaf exit obligations for every admitted receiver. -/
theorem provider_exit (s : Owner) (bounded : s.upper ≤ 2) :
    leafInvariant (run s providerWrites) ∧ s.upper ≤ (run s providerWrites).upper := by
  have final : run s providerWrites = ⟨1, 2, s.reserve⟩ := by cases s <;> rfl
  rw [final]
  simp [leafInvariant, bounded]

/-- Every intermediate provider write satisfies both projected write caps. -/
theorem provider_writes (s : Owner) (maxLower : Int)
    (prior : s.lower ≤ maxLower) (final : 1 ≤ maxLower) :
    let first := store s (.upper, 2)
    let second := store first (.lower, 1)
    (first.upper ≤ 2 ∧ first.lower ≤ maxLower) ∧ (second.upper ≤ 2 ∧ second.lower ≤ maxLower) := by
  simp [store, prior, final]

/-- The projected call preserves the exact sibling value at both write boundaries. -/
theorem provider_frame (s : Owner) :
    (store s (.upper, 2)).reserve = s.reserve ∧ (run s providerWrites).reserve = s.reserve :=
  ⟨rfl, absent_field_preserved providerWrites s .reserve (by decide)⟩

/-- Establish the caller's lower-field transition using the checked entry cap. -/
theorem caller_exit (s : Owner) (entryCap : s.lower ≤ 1) :
    s.lower ≤ (run s providerWrites).lower := by
  simpa [run, providerWrites, store] using entryCap

/-- Compose the positive direct call while retaining the observation and separate write checks. -/
theorem direct_call (s : Owner) (pre : leafInvariant s) (upperCap : s.upper ≤ 2)
    (lowerCap : s.lower ≤ 1) :
    let first := store s (.upper, 2)
    let result := run s providerWrites
    leafInvariant s ∧
    (first.upper ≤ 2 ∧ first.lower ≤ 1) ∧ (result.upper ≤ 2 ∧ result.lower ≤ 1) ∧
    leafInvariant result ∧ s.upper ≤ result.upper ∧ s.lower ≤ result.lower ∧ result.reserve = s.reserve := by
  obtain ⟨first, second⟩ := provider_writes s 1 lowerCap (by decide)
  obtain ⟨invariant, transition⟩ := provider_exit s upperCap
  exact ⟨pre, first, second, invariant, transition, caller_exit s lowerCap, (provider_frame s).2⟩

/-- A lower cap of zero fails at the second provider write only on the fixture entry. -/
theorem low_cap_control :
    let s := Owner.mk 0 0 7
    let first := store s (.upper, 2)
    let second := run s providerWrites
    first.lower = 0 ∧ second.lower = 1 ∧ first.upper = second.upper := by
  decide

/-- A valid final state does not restore the failed pre-call observation. -/
theorem observation_control :
    let s := Owner.mk 0 0 7
    let midpoint := store s (.lower, 1)
    midpoint = ⟨1, 0, 7⟩ ∧ ¬ leafInvariant midpoint ∧ leafInvariant (run midpoint providerWrites) := by
  simp [store, run, providerWrites, leafInvariant]

/-- A later caller write can violate the transition despite the callee exit satisfying it. -/
theorem staged_control :
    let s := Owner.mk 0 1 7
    let calleeExit := run s providerWrites
    let callerExit := store calleeExit (.upper, 1)
    s.upper ≤ calleeExit.upper ∧ callerExit.upper < calleeExit.upper ∧ callerExit.reserve = s.reserve := by
  decide

/-- Direct, aliased and staged fixtures have the same final state from the constructor. -/
theorem valid_fixture_exits :
    let s := Owner.mk 0 0 7
    let staged := [(.upper, 1)] ++ providerWrites ++ [(.upper, 2)]
    run s providerWrites = ⟨1, 2, 7⟩ ∧ run s staged = ⟨1, 2, 7⟩ := by
  decide

/-- A widened write footprint can change the sibling without altering either leaf field. -/
theorem sibling_control :
    let s := Owner.mk 0 0 7
    let good := run s providerWrites
    let bad := run s (providerWrites ++ [(.reserve, 9)])
    bad.lower = good.lower ∧ bad.upper = good.upper ∧ bad.reserve ≠ good.reserve := by
  decide

#print axioms absent_field_preserved
#print axioms run_append
#print axioms provider_exit
#print axioms provider_writes
#print axioms provider_frame
#print axioms caller_exit
#print axioms direct_call
#print axioms low_cap_control
#print axioms observation_control
#print axioms staged_control
#print axioms valid_fixture_exits
#print axioms sibling_control

end ProjectedCall
