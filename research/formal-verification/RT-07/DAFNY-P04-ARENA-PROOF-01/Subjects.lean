import Arena

open LLMLang.DafnyP04
open LLMLang.DafnyP04.Arena

-- Exact inspected implementation 21156a52248e00139c9204def9b4c90b30eddfea974516cc2d8367fa648123b0
theorem referenceSubject {n : Nat} {m : Memory} {links : Links (Fin n)}
    (layout : Represents m links) (left right : Fin n) (valid : Reciprocal links)
    (leftVacant : links.next left = none) (rightVacant : links.prev right = none) :
    Represents (execute m left right) (attach links left right) ∧
    Reciprocal (attach links left right) :=
  exactReciprocal layout left right valid leftVacant rightVacant

-- Exact inspected implementation 03bc2206e0e6078c83c191625eaffaf484ea43a6c75ab413b8cf1d9f207e4b32
theorem unilateralSubject {n : Nat} {m : Memory} {links : Links (Fin n)}
    (layout : Represents m links) (left right : Fin n) (rightVacant : links.prev right = none) :
    ¬ ∃ after : Links (Fin n), Represents (firstStore m left right) after ∧ Reciprocal after :=
  firstNotReciprocal layout left right rightVacant

#print axioms referenceSubject
#print axioms unilateralSubject
