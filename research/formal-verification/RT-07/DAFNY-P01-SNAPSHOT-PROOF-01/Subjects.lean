import Snapshot

open LLMLang.DafnyP01.Snapshot

-- Exact inspected implementation 4817228db33a6f7997bad5288287ec4bc1ed828fa3d957178323e2cae73564cb
theorem referenceSubject (data scratch : Memory) (src dst n : Nat) :
    let result := execute false data scratch src dst n
    (∀ i, i < n → result.data (dst + i) = data (src + i)) ∧
    (∀ address, (address < dst ∨ dst + n ≤ address) → result.data address = data address) ∧
    (∀ address, n ≤ address → result.saved address = scratch address) ∧ result.status = 0 :=
  referenceCopy data scratch src dst n

-- Exact inspected implementation 4eb405e83465e4547163d5978a0842bf9760b43873dfb0c5aeaa51fa3e9cd2a8
theorem shiftedSubject :
    let data : Memory := fun address => if address = 0 then 8 else if address = 1 then 1 else 0
    let result := execute true data (fun _ => 0) 0 1 1
    result.data 1 = 1 ∧ result.data 1 ≠ data 0 ∧ result.data 2 = 8 ∧ result.data 2 ≠ data 2 :=
  shiftedWitness

#print axioms referenceSubject
#print axioms shiftedSubject
