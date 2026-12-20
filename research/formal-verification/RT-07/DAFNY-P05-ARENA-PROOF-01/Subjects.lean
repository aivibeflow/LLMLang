import Arena

open LLMLang.DafnyP05
open LLMLang.DafnyP05.Arena

-- Exact inspected implementation and self-callee c0cbae860aec78c7c1a764d9a8b5a1df2a725264fe2e9596b14a1c9c632444a2
theorem referenceSubject (m : Memory) (t : Tree) (start budget : Nat)
    (layout : represents m start t) (enough : count t ≤ budget) :
    visit false m budget (root start t) = some (count t) :=
  flat_count false m t start budget layout enough

-- Exact inspected implementation and self-callee 776e2d5fbb10d2bdba7dfb508b1602ed67ef36b9ea9c9a33c8f5559906794307
theorem faultySubject (m : Memory) (t : Tree) (start budget : Nat)
    (layout : represents m start t) (enough : count t ≤ budget) :
    visit true m budget (root start t) =
      some (2 ^ leftDepth t - 1) :=
  flat_count true m t start budget layout enough

#print axioms referenceSubject
#print axioms faultySubject
