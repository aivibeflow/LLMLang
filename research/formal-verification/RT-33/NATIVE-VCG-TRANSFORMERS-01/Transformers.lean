import Paths

namespace NativeVCGTransformers

open NativeVCGPaths

/-- Propagate the requested observation predicate backward through the checked statement. -/
def weakest (program : Program) (post : Observation → Prop) (state : State) : Prop :=
  match program with
  | .finish value => post ⟨.returned (readSlot value state), state.cell⟩
  | .assign value next =>
      let updated := assignValue value state
      (fits updated.cell = true → weakest next post updated) ∧
      (fits updated.cell = false → post ⟨.overflow, state.cell⟩)
  | .assume test next => holds test state = true → weakest next post state
  | .assert test next =>
      (holds test state = true → weakest next post state) ∧
      (holds test state = false → post ⟨.assertionFailed, state.cell⟩)
  | .branch test yes no =>
      (holds test state = true → weakest yes post state) ∧
      (holds test state = false → weakest no post state)

/-- Restrict the incoming states to one guard and its required Boolean result. -/
def guarded (pre : State → Prop) (test : Test) (choice : Bool) (state : State) : Prop :=
  pre state ∧ holds test state = choice

/-- Relate an incoming state to the exact updated cell on a successful assignment. -/
def assigned (pre : State → Prop) (value : Expr) (updated : State) : Prop :=
  ∃ state, pre state ∧ assignValue value state = updated ∧ fits updated.cell = true

/-- Propagate an input-state set forward to all tagged outputs, including terminal errors. -/
def strongest (program : Program) (pre : State → Prop) (output : Observation) : Prop :=
  match program with
  | .finish value =>
      ∃ state, pre state ∧ output = ⟨.returned (readSlot value state), state.cell⟩
  | .assign value next =>
      strongest next (assigned pre value) output ∨
      ∃ state, pre state ∧ fits (assignValue value state).cell = false ∧
        output = ⟨.overflow, state.cell⟩
  | .assume test next => strongest next (guarded pre test true) output
  | .assert test next =>
      strongest next (guarded pre test true) output ∨
      ∃ state, guarded pre test false state ∧ output = ⟨.assertionFailed, state.cell⟩
  | .branch test yes no =>
      strongest yes (guarded pre test true) output ∨ strongest no (guarded pre test false) output

/-- The backward predicate holds exactly when all observed executions satisfy the postcondition. -/
theorem weakest_exact (program : Program) (post : Observation → Prop) (state : State) :
    weakest program post state ↔ ∀ output, execute program state = some output → post output := by
  induction program generalizing state with
  | finish value => simp [weakest, execute]
  | assign value next ih =>
    cases h : fits (assignValue value state).cell <;> simp [weakest, execute, h, ih]
  | assume test next ih =>
    cases h : holds test state <;> simp [weakest, execute, h, ih]
  | assert test next ih =>
    cases h : holds test state <;> simp [weakest, execute, h, ih]
  | branch test yes no yesIH noIH =>
    cases h : holds test state <;> simp [weakest, execute, h, yesIH, noIH]

/-- The forward predicate contains exactly outcomes of runs from allowed initial states. -/
theorem strongest_exact (program : Program) (pre : State → Prop) (output : Observation) :
    strongest program pre output ↔ ∃ state, pre state ∧ execute program state = some output := by
  induction program generalizing pre with
  | finish value =>
    simp only [strongest, execute, Option.some.injEq]
    grind
  | assign value next ih =>
    simp only [strongest, ih, assigned, execute]
    grind
  | assume test next ih =>
    simp only [strongest, ih, guarded, execute]
    grind
  | assert test next ih =>
    simp only [strongest, ih, guarded, execute]
    grind
  | branch test yes no yesIH noIH =>
    simp only [strongest, yesIH, noIH, guarded, execute]
    grind

/-- Forward inclusion and backward validity are equivalent over any incoming set. -/
theorem forward_backward (program : Program) (pre : State → Prop) (post : Observation → Prop) :
    (∀ output, strongest program pre output → post output) ↔
    (∀ state, pre state → weakest program post state) := by
  simp only [strongest_exact, weakest_exact]
  constructor
  · intro h state admitted output executed
    exact h output ⟨state, admitted, executed⟩
  · rintro h output ⟨state, admitted, executed⟩
    exact h state admitted output executed

/-- Backward generation imposes the same obligation as complete path selection. -/
theorem matches_paths (program : Program) (post : Observation → Prop) (state : State) :
    weakest program post state ↔ obligation program post state :=
  (weakest_exact program post state).trans (obligation_exact program post state).symm

/-- Forward existence supplies the separate admission judgment for an exact input. -/
theorem forward_admits (program : Program) (state : State) :
    (∃ output, strongest program (· = state) output) ↔ selected (generate program) state ≠ [] := by
  simp [strongest_exact, reachable_exact]

/-- A false assumption admits nothing even though the backward predicate holds for False. -/
theorem empty_assumption (state : State) :
    weakest excludedIncrement (fun _ => False) state ∧
      ¬ ∃ output, strongest excludedIncrement (· = state) output := by
  exact ⟨(matches_paths _ _ _).2 (empty_domain_makes_the_postcondition_vacuous state).1,
    fun runs => (forward_admits _ _).1 runs (empty_domain_makes_the_postcondition_vacuous state).2⟩

/-- The failure output of a later assertion carries the cell written by an earlier assignment. -/
theorem failure_after_write :
    strongest postCheck (· = ⟨0, 17⟩) ⟨.assertionFailed, 1⟩ :=
  (strongest_exact _ _ _).2 ⟨⟨0, 17⟩, rfl, post_assignment_assertion_preserves_prior_write⟩

/-- A success-only postcondition refuses checked increment at the exact signed upper endpoint. -/
theorem overflow_refuses_return_only :
    ¬ weakest increment (fun output => ∃ value, output.result = .returned value) ⟨upper, 17⟩ := by
  intro valid
  have overflow : execute increment ⟨upper, 17⟩ = some ⟨.overflow, 17⟩ := by decide
  obtain ⟨value, impossible⟩ := (weakest_exact _ _ _).1 valid _ overflow
  cases impossible

/-- Specify the fresh value arriving at a join through one exact guarded predecessor. -/
def joinValue (test : Test) (left right : Expr) (state : State) (value : Int) : Prop :=
  (holds test state = true ∧ value = eval left state) ∨
  (holds test state = false ∧ value = eval right state)

/-- Share one continuation through a fresh joined cell while keeping overflow at the predecessor. -/
def joinedStrongest (test : Test) (left right : Expr) (tail : Program)
    (pre : State → Prop) (output : Observation) : Prop :=
  strongest tail (fun updated =>
    ∃ state value, pre state ∧ joinValue test left right state value ∧ fits value = true ∧
      updated = { state with cell := value }) output ∨
  ∃ state value, pre state ∧ joinValue test left right state value ∧ fits value = false ∧
    output = ⟨.overflow, state.cell⟩

/-- One guard-preserving join is equivalent to the duplicated verification continuations. -/
theorem join_exact (test : Test) (left right : Expr) (tail : Program)
    (pre : State → Prop) (output : Observation) :
    joinedStrongest test left right tail pre output ↔
      strongest (.branch test (.assign left tail) (.assign right tail)) pre output := by
  simp only [joinedStrongest, strongest_exact, joinValue, execute, assignValue]
  grind

/-- Dropping the false predecessor guard admits a result from the non-taken branch. -/
theorem unguarded_join_admits_wrong_result :
    let test : Test := .equal (.literal 0) (.literal 0)
    let left : Expr := .copy (.literal 1)
    let right : Expr := .copy (.literal 2)
    let state : State := ⟨0, 17⟩
    let tail : Program := .finish .cell
    let wrong : Observation := ⟨.returned 2, 2⟩
    (∃ value, (holds test state = true ∧ value = eval left state ∨ value = eval right state) ∧
      fits value = true ∧ execute tail { state with cell := value } = some wrong) ∧
    ¬ joinedStrongest test left right tail (· = state) wrong := by
  dsimp
  constructor
  · exact ⟨2, Or.inr rfl, by decide, rfl⟩
  · intro accepted
    obtain ⟨state, rfl, result⟩ := (strongest_exact _ _ _).1 ((join_exact _ _ _ _ _ _).1 accepted)
    revert result
    decide

#print axioms weakest_exact
#print axioms strongest_exact
#print axioms forward_backward
#print axioms matches_paths
#print axioms forward_admits
#print axioms empty_assumption
#print axioms failure_after_write
#print axioms overflow_refuses_return_only
#print axioms join_exact
#print axioms unguarded_join_admits_wrong_result

end NativeVCGTransformers
