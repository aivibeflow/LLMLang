import Lean

namespace OrdinaryAcyclic

inductive Vertex where
  | entry | leaf0 | leaf1
  deriving DecidableEq, Repr

structure CallSite where
  index : Nat
  caller : Vertex
  callee : Vertex
  deriving DecidableEq, Repr

def callStep (sites : List CallSite) (next current : Vertex) : Prop :=
  ∃ edge ∈ sites, edge.caller = current ∧ edge.callee = next

def ranked (sites : List CallSite) (rank : Vertex → Nat) : Prop :=
  ∀ edge ∈ sites, rank edge.callee < rank edge.caller

theorem ranked_wellFounded (sites : List CallSite) (rank : Vertex → Nat)
    (h : ranked sites rank) : WellFounded (callStep sites) := by
  apply Subrelation.wf (r := (measure rank).rel) ?_ (measure rank).wf
  intro next current hstep
  rcases hstep with ⟨edge, member, source, target⟩
  show rank next < rank current
  rw [← source, ← target]
  exact h edge member

structure Contract where
  low : Int
  high : Int
  delta : Int
  deriving DecidableEq, Repr

abbrev inDomain (c : Contract) (n : Int) : Prop :=
  c.low ≤ n ∧ n ≤ c.high

abbrev inI64 (n : Int) : Prop :=
  -9223372036854775808 ≤ n ∧ n ≤ 9223372036854775807

def checkedAdd (x delta : Int) : Option Int :=
  if inI64 (x + delta) then some (x + delta) else none

theorem checkedAdd_exact (x delta : Int) (h : inI64 (x + delta)) :
    checkedAdd x delta = some (x + delta) := by
  simp [checkedAdd, h]

def sequence (n firstDelta secondDelta : Int) : Option Int := do
  let first ← checkedAdd n firstDelta
  checkedAdd first secondDelta

theorem sequence_exact (n a b : Int) (hFirst : inI64 (n + a))
    (hSecond : inI64 (n + a + b)) :
    sequence n a b = some (n + a + b) := by
  simp [sequence, checkedAdd_exact _ _ hFirst, checkedAdd_exact _ _ hSecond]

end OrdinaryAcyclic
