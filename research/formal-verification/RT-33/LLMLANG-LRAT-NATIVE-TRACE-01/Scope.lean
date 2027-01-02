import Trace

open LRATOrdered LRATTrace

namespace NativeLRATScope

/-- Convert a fixed typed ABI request into the earlier checked ordered action stream. -/
def terminalOnly (ids : List Nat) : List Action := [.add 3 0 ids]

def withDerived : List Action := [.add 4 2 [1, 2], .erase [2], .add 5 0 [4, 3]]

def formula (clauses : List Clause) : Live :=
  clauses.zipIdx.map fun (clause, i) => (i + 1, clause)

/-- Model the compact trace's optional addition, single deletion and terminal sequence. -/
def compactActions (added : Option (Nat × Clause × List Nat)) (erased : Option Nat)
    (lastId : Nat) (hints : List Nat) : List Action :=
  (match added with
   | none => []
   | some (id, clause, refs) => [.add id clause refs]) ++
  (match erased with
   | none => []
   | some id => [.erase [id]]) ++
  [.add lastId 0 hints]

/-- Any accepted compact trace excludes every model of the initial clauses. -/
theorem compactSound (clauses : List Clause) (added : Option (Nat × Clause × List Nat))
    (erased : Option Nat) (lastId : Nat) (hints : List Nat) (valuation : Valuation)
    (accepted : checkTrace (compactActions added erased lastId hints)
      (formula clauses) clauses.length = true) :
    ¬ (∀ entry ∈ formula clauses, satisfies entry.2.val valuation.val = true) :=
  fun all => sound _ _ _ valuation accepted all

/-- Out-of-scope hints refuse even when another earlier hint conflicts. -/
theorem staleHintRefused : checkTrace [.add 3 0 [1, 2, 7]] (formula [2, 1]) 2 = false := by decide

theorem terminalAccepted : checkTrace (terminalOnly [1, 2]) (formula [2, 1]) 2 = true := by decide

theorem derivedAccepted : checkTrace withDerived (formula [5, 6, 1]) 3 = true := by decide

theorem derivedUnsat (valuation : Valuation) :
    ¬ (∀ entry ∈ formula [5, 6, 1], satisfies entry.2.val valuation.val = true) := by
  exact fun all => sound withDerived (formula [5, 6, 1]) 3 valuation derivedAccepted all

#print axioms compactSound
#print axioms staleHintRefused
#print axioms terminalAccepted
#print axioms derivedAccepted
#print axioms derivedUnsat

end NativeLRATScope
