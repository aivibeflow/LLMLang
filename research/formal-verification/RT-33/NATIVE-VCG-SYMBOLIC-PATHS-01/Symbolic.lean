import Paths

namespace NativeVCGSymbolic

open NativeVCGPaths

inductive Term where
  | input
  | entryCell
  | literal (value : Int)
  | add (left right : Term)
  deriving Repr

/-- Evaluate a first-order integer term over just the entry variables. -/
def termValue : Term → State → Int
  | .input, state => state.input
  | .entryCell, state => state.cell
  | .literal value, _ => value
  | .add left right, state => termValue left state + termValue right state

inductive Predicate where
  | equal (left right : Term)
  | less (left right : Term)
  | representable (term : Term)
  deriving Repr

/-- Interpret one typed predicate independently of the generator. -/
def truth : Predicate → State → Bool
  | .equal left right, state => decide (termValue left state = termValue right state)
  | .less left right, state => decide (termValue left state < termValue right state)
  | .representable term, state => fits (termValue term state)

inductive Exit where
  | returned (result : Term)
  | overflow
  | assertionFailed
  deriving Repr

structure SymbolicPath where
  guard : List (Predicate × Bool)
  exit : Exit
  finalCell : Term
  deriving Repr

/-- Substitute the current symbolic cell for any read of the mutable slot. -/
def slotTerm (cell : Term) : Slot → Term
  | .input => .input
  | .cell => cell

/-- Translate a literal or slot read into an entry-state integer term. -/
def operandTerm (cell : Term) : Operand → Term
  | .slot slot => slotTerm cell slot
  | .literal value => .literal value

/-- Translate an assignment expression before applying the signed range predicate. -/
def exprTerm (cell : Term) : Expr → Term
  | .copy operand => operandTerm cell operand
  | .add left right => .add (operandTerm cell left) (operandTerm cell right)

/-- Translate a control test into an entry-state typed predicate. -/
def testTerm (cell : Term) : Test → Predicate
  | .equal left right => .equal (operandTerm cell left) (operandTerm cell right)
  | .less left right => .less (operandTerm cell left) (operandTerm cell right)

/-- Prefix one predecessor condition to every path from a continuation. -/
def withGuard (predicate : Predicate) (expected : Bool) (paths : List SymbolicPath) : List SymbolicPath :=
  paths.map (fun path => { path with guard := (predicate, expected) :: path.guard })

/-- Generate every tagged path with first-order guards and values, without runtime closures. -/
def symbolicPaths : Program → Term → List SymbolicPath
  | .finish slot, cell => [⟨[], .returned (slotTerm cell slot), cell⟩]
  | .assign expr next, cell =>
      let updated := exprTerm cell expr
      let range := Predicate.representable updated
      withGuard range true (symbolicPaths next updated) ++ [⟨[(range, false)], .overflow, cell⟩]
  | .assume test next, cell =>
      withGuard (testTerm cell test) true (symbolicPaths next cell)
  | .assert test next, cell =>
      let predicate := testTerm cell test
      withGuard predicate true (symbolicPaths next cell) ++ [⟨[(predicate, false)], .assertionFailed, cell⟩]
  | .branch test yes no, cell =>
      let predicate := testTerm cell test
      withGuard predicate true (symbolicPaths yes cell) ++ withGuard predicate false (symbolicPaths no cell)

/-- Materialize a symbolic, tagged outcome and its final cell for one input. -/
def observe (path : SymbolicPath) (state : State) : Observation :=
  let result := match path.exit with
    | .returned value => Result.returned (termValue value state)
    | .overflow => Result.overflow
    | .assertionFailed => Result.assertionFailed
  ⟨result, termValue path.finalCell state⟩

/-- Select a path only when all its typed predicates have the required truth values. -/
def choose (paths : List SymbolicPath) (state : State) : List Observation :=
  paths.filterMap fun path =>
    if path.guard.all (fun (predicate, required) => truth predicate state == required)
    then some (observe path state) else none

/-- Apply the current symbolic cell to an otherwise unchanged entry state. -/
def currentState (cell : Term) (entry : State) : State :=
  { entry with cell := termValue cell entry }

theorem slot_exact (cell : Term) (slot : Slot) (entry : State) :
    termValue (slotTerm cell slot) entry = readSlot slot (currentState cell entry) := by
  cases slot <;> rfl

theorem operand_exact (cell : Term) (operand : Operand) (entry : State) :
    termValue (operandTerm cell operand) entry = readOperand operand (currentState cell entry) := by
  cases operand <;> simp [operandTerm, readOperand, termValue, slot_exact]

theorem expr_exact (cell : Term) (expr : Expr) (entry : State) :
    termValue (exprTerm cell expr) entry = eval expr (currentState cell entry) := by
  cases expr <;> simp [exprTerm, eval, termValue, operand_exact]

theorem test_exact (cell : Term) (test : Test) (entry : State) :
    truth (testTerm cell test) entry = holds test (currentState cell entry) := by
  cases test <;> simp [truth, testTerm, holds, operand_exact]

theorem update_exact (cell : Term) (expr : Expr) (entry : State) :
    currentState (exprTerm cell expr) entry = assignValue expr (currentState cell entry) := by
  simp [currentState, assignValue, expr_exact]

theorem choose_guard (predicate : Predicate) (expected : Bool) (paths : List SymbolicPath) (entry : State) :
    choose (withGuard predicate expected paths) entry =
      if truth predicate entry == expected then choose paths entry else [] := by
  induction paths with
  | nil => cases (truth predicate entry == expected) <;> rfl
  | cons path paths ih =>
    simp only [withGuard, List.map_cons, choose, List.filterMap_cons, List.all_cons] at ih ⊢
    by_cases h : (truth predicate entry == expected) = true
    · simp only [h, Bool.true_and, ite_true] at ih ⊢
      rw [ih]
      rfl
    · simp only [Bool.eq_false_of_ne_true h, Bool.false_and, Bool.false_eq_true, ite_false] at ih ⊢
      exact ih

theorem choose_single (predicate : Predicate) (required : Bool) (result : Exit) (cell : Term) (entry : State) :
    choose [⟨[(predicate, required)], result, cell⟩] entry =
      if truth predicate entry == required then [observe ⟨[], result, cell⟩ entry] else [] := by
  cases h : (truth predicate entry == required) <;> simp [choose, observe, h]

theorem choose_append (left right : List SymbolicPath) (entry : State) :
    choose (left ++ right) entry = choose left entry ++ choose right entry := by
  simp [choose]

/-- Explicit paths give the exact ordered observation list for every symbolic initial cell. -/
theorem symbolic_exact (program : Program) (cell : Term) (entry : State) :
    choose (symbolicPaths program cell) entry = (execute program (currentState cell entry)).toList := by
  induction program generalizing cell with
  | finish value => simp [symbolicPaths, choose, observe, execute, slot_exact, currentState]
  | assume test next ih =>
    simp only [symbolicPaths, choose_guard, test_exact, execute]
    cases holds test (currentState cell entry) <;> simp [ih]
  | assert test next ih =>
    simp only [symbolicPaths, choose_append, choose_guard, choose_single, test_exact, execute]
    cases holds test (currentState cell entry) <;> simp [observe, ih, currentState]
  | branch test yes no yesIH noIH =>
    simp only [symbolicPaths, choose_append, choose_guard, test_exact, execute]
    cases holds test (currentState cell entry) <;> simp [yesIH, noIH]
  | assign expr next ih =>
    simp only [symbolicPaths, choose_append, choose_guard, choose_single, execute, truth]
    rw [← update_exact]
    have cell_value : (currentState (exprTerm cell expr) entry).cell = termValue (exprTerm cell expr) entry := rfl
    rw [cell_value]
    by_cases h : fits (termValue (exprTerm cell expr) entry) = true
    · simp [h, ih]
    · simp [Bool.eq_false_of_ne_true h, observe, currentState]

/-- A first-order symbolic path result implies the same source obligation as the original model. -/
theorem closed (program : Program) (entry : State) (post : Observation → Prop) :
    (∀ outcome ∈ choose (symbolicPaths program .entryCell) entry, post outcome) ↔
      obligation program post entry := by
  rw [symbolic_exact, obligation, exact_paths]
  cases entry
  rfl

/-- Admission is established by a separate nonempty path observation, not by a universal claim. -/
theorem admitted (program : Program) (entry : State) :
    choose (symbolicPaths program .entryCell) entry ≠ [] ↔
      ∃ outcome, execute program entry = some outcome := by
  rw [symbolic_exact]
  cases entry with
  | mk input cell =>
    change (execute program ⟨input, cell⟩).toList ≠ [] ↔ ∃ outcome, execute program ⟨input, cell⟩ = some outcome
    cases execute program ⟨input, cell⟩ <;> simp

/-- Count terminal obligations structurally before considering guard feasibility. -/
def terminalCount : Program → Nat
  | .finish _ => 1
  | .assign _ next | .assert _ next => terminalCount next + 1
  | .assume _ next => terminalCount next
  | .branch _ yes no => terminalCount yes + terminalCount no

/-- The generator emits the exact structural number of obligations in this grammar. -/
theorem count_exact (program : Program) (cell : Term) :
    (symbolicPaths program cell).length = terminalCount program := by
  induction program generalizing cell <;> simp_all [symbolicPaths, terminalCount, withGuard]

#print axioms expr_exact
#print axioms test_exact
#print axioms symbolic_exact
#print axioms closed
#print axioms admitted
#print axioms count_exact

end NativeVCGSymbolic
