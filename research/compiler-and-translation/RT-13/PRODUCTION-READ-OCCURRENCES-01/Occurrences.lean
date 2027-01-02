/- Check the finite observation relation independently of the native build. -/
inductive Effect where
  | read (word : Nat)
  | write (word : Nat)
  deriving DecidableEq

structure Observation where
  first : Nat
  second : Nat
  final : Nat
  journal : List Effect
  deriving DecidableEq

inductive Rule where
  | perOccurrence
  | byNode
  | byLogicalValue

def cases : List (Nat × Nat × Nat) :=
  [0, 1, 2].flatMap fun initial =>
    [0, 1, 2].flatMap fun replacement =>
      [0, 1, 2].map fun mode => (initial, replacement, mode)

def semantics (rule : Rule) (input : Nat × Nat × Nat) : Observation :=
  let (initial, replacement, mode) := input
  let writes := if mode == 0 then [] else if mode == 1 then [replacement]
    else [replacement, initial]
  let final := writes.foldl (fun _ value => value) initial
  let trace := .read initial :: writes.map .write
  match rule with
  | .perOccurrence => ⟨initial, final, final, trace ++ [.read final]⟩
  | .byNode => ⟨initial, initial, final, trace⟩
  | .byLogicalValue =>
      if initial == final then ⟨initial, initial, final, trace⟩
      else ⟨initial, final, final, trace ++ [.read final]⟩

def scalars (observation : Observation) : Nat × Nat × Nat :=
  (observation.first, observation.second, observation.final)

def scalarMismatches (rule : Rule) : Nat :=
  (cases.filter fun input =>
    scalars (semantics .perOccurrence input) != scalars (semantics rule input)).length

def traceMismatches (rule : Rule) : Nat :=
  (cases.filter fun input =>
    (semantics .perOccurrence input).journal != (semantics rule input).journal).length

theorem domain_cardinality : cases.length = 27 := by decide
theorem node_changes_scalar : scalarMismatches .byNode = 6 := by decide
theorem node_changes_ordered : traceMismatches .byNode = 27 := by decide
theorem logical_value_preserves_scalar : scalarMismatches .byLogicalValue = 0 := by decide
theorem logical_value_changes_ordered : traceMismatches .byLogicalValue = 21 := by decide

#print axioms domain_cardinality
#print axioms node_changes_scalar
#print axioms node_changes_ordered
#print axioms logical_value_preserves_scalar
#print axioms logical_value_changes_ordered
