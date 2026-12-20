import Passes

open LLMLang.DafnyP03.Passes

-- Exact inspected implementation 2c214daf6d4fbcc562f56bf2f496bb68292ef15af6c039dfe7d951496cca371e
theorem referenceSubject (budget : Nat) (before input after : List Int) :
    let result := execute false budget before input after
    (sort false budget input).Perm input ∧
    result.1.take before.length = before ∧
    result.1.drop (before.length + input.length) = after ∧
    result.2 = min budget input.length ∧
    (input.length ≤ budget → (sort false budget input).Pairwise (· ≤ ·)) := by
  obtain ⟨perm, prefixFrame, suffixFrame, count⟩ := allBudgets budget before input after
  exact ⟨perm, prefixFrame, suffixFrame, count, completeOrder budget input⟩

-- Exact inspected implementation 1e953e8b66a67990f0545607cd044c8803e6a372d8ff4add89e548b345c2aa4f
theorem duplicateSubject :
    execute true 2 [] [2, 1] [] = ([1, 1], 2) ∧
    ([1, 1] : List Int).Pairwise (· ≤ ·) ∧
    ([1, 1] : List Int).count 2 ≠ ([2, 1] : List Int).count 2 :=
  duplicateWitness

#print axioms referenceSubject
#print axioms duplicateSubject
