import Std

namespace NativeVCGPaths

/-- State supplied to the candidate scalar fragment. -/
structure State where
  input : Int
  cell : Int
  deriving DecidableEq, Repr

inductive Slot where
  | input
  | cell
  deriving Repr

def readSlot : Slot → State → Int
  | .input, state => state.input
  | .cell, state => state.cell

inductive Operand where
  | slot (name : Slot)
  | literal (value : Int)
  deriving Repr

def readOperand : Operand → State → Int
  | .slot name, state => readSlot name state
  | .literal value, _ => value

/-- An assignment may perform one checked operation. Nested arithmetic must lower to separate steps. -/
inductive Expr where
  | copy (operand : Operand)
  | add (left right : Operand)
  deriving Repr

def eval : Expr → State → Int
  | .copy value, state => readOperand value state
  | .add left right, state => readOperand left state + readOperand right state

/-- Control predicates compare operands without performing hidden arithmetic. -/
inductive Test where
  | less (left right : Operand)
  | equal (left right : Operand)
  deriving Repr

def holds : Test → State → Bool
  | .less left right, state => decide (readOperand left state < readOperand right state)
  | .equal left right, state => decide (readOperand left state = readOperand right state)

def lower : Int := -(2 ^ 63)
def upper : Int := 2 ^ 63 - 1

def fits (value : Int) : Bool :=
  decide (lower ≤ value ∧ value ≤ upper)

def assignValue (expr : Expr) (state : State) : State :=
  { state with cell := eval expr state }

/-- A failed assertion remains an observation. An excluded assumption has no execution. -/
inductive Result where
  | returned (value : Int)
  | overflow
  | assertionFailed
  deriving DecidableEq, Repr

structure Observation where
  result : Result
  finalCell : Int
  deriving DecidableEq, Repr

inductive Program where
  | finish (value : Slot)
  | assign (value : Expr) (next : Program)
  | assume (condition : Test) (next : Program)
  | assert (condition : Test) (next : Program)
  | branch (condition : Test) (yes no : Program)
  deriving Repr

/-- Independently execute one admitted path, stopping at the first error. -/
def execute : Program → State → Option Observation
  | .finish value, state => some ⟨.returned (readSlot value state), state.cell⟩
  | .assign value next, state =>
      let updated := assignValue value state
      if fits updated.cell then execute next updated
      else some ⟨.overflow, state.cell⟩
  | .assume test next, state =>
      if holds test state then execute next state else none
  | .assert test next, state =>
      if holds test state then execute next state else some ⟨.assertionFailed, state.cell⟩
  | .branch test yes no, state =>
      if holds test state then execute yes state else execute no state

/-- A locally generated path maps the incoming state to an optional outcome. -/
abbrev Path := State → Option Observation

def gate (test : State → Bool) (expected : Bool) (path : Path) : Path :=
  fun state => if test state == expected then path state else none

def selected (paths : List Path) (state : State) : List Observation :=
  paths.filterMap (fun path => path state)

/-- Generate every continuation before inspecting any concrete initial state. -/
def generate : Program → List Path
  | .finish value => [fun state => some ⟨.returned (readSlot value state), state.cell⟩]
  | .assign value next =>
      let update := assignValue value
      let test := fun state => fits (update state).cell
      (generate next).map (fun path => gate test true (fun state => path (update state))) ++
        [gate test false (fun state => some ⟨.overflow, state.cell⟩)]
  | .assume test next => (generate next).map (gate (holds test) true)
  | .assert test next =>
      (generate next).map (gate (holds test) true) ++
        [gate (holds test) false (fun state => some ⟨.assertionFailed, state.cell⟩)]
  | .branch test yes no =>
      (generate yes).map (gate (holds test) true) ++ (generate no).map (gate (holds test) false)

theorem selected_append (left right : List Path) (state : State) :
    selected (left ++ right) state = selected left state ++ selected right state := by
  simp [selected]

theorem selected_gate (paths : List Path) (test : State → Bool) (expected : Bool)
    (state : State) :
    selected (paths.map (gate test expected)) state =
      if test state == expected then selected paths state else [] := by
  induction paths with
  | nil => simp [selected]
  | cons path paths ih =>
    simp only [List.map_cons, selected, List.filterMap_cons] at *
    cases h : (test state == expected) <;> simp [gate, h, ih]

theorem selected_update (paths : List Path) (update : State → State) (state : State) :
    selected (paths.map (fun path source => path (update source))) state =
      selected paths (update state) := by
  simp [selected, List.filterMap_map, Function.comp_def]

/-- Each admitted run selects exactly one generated path, with the complete same outcome. -/
theorem exact_paths (program : Program) (state : State) :
    selected (generate program) state = (execute program state).toList := by
  induction program generalizing state with
  | finish value => rfl
  | assume test next ih =>
    simp only [generate, selected_gate, execute]
    cases holds test state <;> simp [ih]
  | assert test next ih =>
    simp only [generate, selected_append, selected_gate, execute]
    cases h : holds test state <;> simp [h, selected, gate, ← ih]
  | assign value next ih =>
    simp only [generate, selected_append, execute]
    let update := assignValue value
    let guard := fun source => fits (update source).cell
    have mapped :
      (generate next).map (fun path => gate guard true (fun source => path (update source))) =
        ((generate next).map (fun path source => path (update source))).map (gate guard true) := by
      simp [List.map_map, Function.comp_def]
    change selected ((generate next).map (fun path => gate guard true (fun source => path (update source)))) state ++
      selected [gate guard false (fun source => some ⟨.overflow, source.cell⟩)] state =
        (if guard state then execute next (update state) else some ⟨.overflow, state.cell⟩).toList
    rw [mapped, selected_gate, selected_update, ih]
    cases h : guard state <;> simp [selected, gate, h]
  | branch test yes no yesIH noIH =>
    simp only [generate, execute, selected_append, selected_gate]
    cases holds test state <;> simp [yesIH, noIH]

/-- A weakest precondition checks all generated outcomes. Existence is a separate condition. -/
def obligation (program : Program) (post : Observation → Prop) (state : State) : Prop :=
  ∀ output, output ∈ selected (generate program) state → post output

theorem obligation_exact (program : Program) (post : Observation → Prop) (state : State) :
    obligation program post state ↔ ∀ output, execute program state = some output → post output := by
  unfold obligation
  rw [exact_paths]
  cases h : execute program state <;> simp

theorem reachable_exact (program : Program) (state : State) :
    selected (generate program) state ≠ [] ↔ ∃ output, execute program state = some output := by
  rw [exact_paths]
  cases h : execute program state <;> simp

def increment : Program :=
  .assign (.add (.slot .input) (.literal 1)) (.finish .cell)

def boundedIncrement : Program :=
  .branch (.equal (.slot .input) (.literal upper)) (.finish .input) increment

def checkedAssertion : Program :=
  .assert (.less (.literal 0) (.slot .input)) increment

def excludedIncrement : Program :=
  .assume (.less (.slot .input) (.slot .input)) increment

def loweredPair : Program :=
  .assign (.add (.slot .input) (.literal 1))
    (.assign (.add (.slot .cell) (.literal (-1))) (.finish .cell))

def postCheck : Program :=
  .assign (.add (.slot .input) (.literal 1))
    (.assert (.equal (.slot .cell) (.literal 0)) (.finish .cell))

/-- Dropping one path preserves ordinary success but loses the signed endpoint. -/
theorem dropped_overflow_hidden_on_success :
    selected ((generate increment).take 1) ⟨0, 17⟩ =
      (execute increment ⟨0, 17⟩).toList := by decide

theorem dropped_overflow_at_maximum :
    selected ((generate increment).take 1) ⟨upper, 17⟩ ≠
      (execute increment ⟨upper, 17⟩).toList := by decide

theorem assertion_is_observable :
    execute checkedAssertion ⟨0, 17⟩ = some ⟨.assertionFailed, 17⟩ := by decide

theorem empty_domain_makes_the_postcondition_vacuous (state : State) :
    obligation excludedIncrement (fun _ => False) state ∧
      selected (generate excludedIncrement) state = [] := by
  rw [obligation_exact, exact_paths]
  simp [excludedIncrement, execute, holds, readOperand, readSlot]

theorem lowered_pair_cannot_erase_the_first_check :
    execute loweredPair ⟨upper, 17⟩ = some ⟨.overflow, 17⟩ := by decide

theorem post_assignment_assertion_preserves_prior_write :
    execute postCheck ⟨0, 17⟩ = some ⟨.assertionFailed, 1⟩ := by decide

#print axioms exact_paths
#print axioms obligation_exact
#print axioms reachable_exact
#print axioms dropped_overflow_hidden_on_success
#print axioms dropped_overflow_at_maximum
#print axioms assertion_is_observable
#print axioms empty_domain_makes_the_postcondition_vacuous
#print axioms lowered_pair_cannot_erase_the_first_check
#print axioms post_assignment_assertion_preserves_prior_write

def serialize (obs : Option Observation) : String :=
  match obs with
  | none => "excluded,0,0"
  | some ⟨.returned value, cell⟩ => s!"returned,{value},{cell}"
  | some ⟨.overflow, cell⟩ => s!"overflow,0,{cell}"
  | some ⟨.assertionFailed, cell⟩ => s!"assertion-failed,0,{cell}"

end NativeVCGPaths

open NativeVCGPaths in
def main : IO Unit := do
  for (name, program) in [("increment", increment), ("bounded", boundedIncrement),
                          ("assertion", checkedAssertion), ("excluded", excludedIncrement),
                          ("pair", loweredPair), ("post-assertion", postCheck)] do
    for input in [lower, lower + 1, -9, -1, 0, 1, 9, upper - 1, upper] do
      for cell in [lower, 0, 17, upper] do
        let state := ⟨input, cell⟩
        let result := execute program state
        let candidates := selected (generate program) state
        unless candidates == result.toList do
          throw (IO.userError "unexpected generated observation")
        IO.println s!"{name},{input},{cell},{(generate program).length},{candidates.length},{serialize result}"
