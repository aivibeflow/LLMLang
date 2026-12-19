import SignedLoop

open LLMLang.DafnyP02
open LLMLang.DafnyP02.SignedLoop

-- Exact inspected implementation 2f43a2dadf10e2dbe303a921ce5b22fa4f839a65b84ce3ce21d597f35ff1ee6a
theorem referenceStep (read : Int → Int) (key : Int) (lo hi : Nat) :
    run read key lo hi =
      let tail := match step .advance read key lo hi with
        | .inl result => (result, [])
        | .inr (lower, upper) => run read key lower.toNat upper.toNat
      if lo < hi then (tail.1, midpoint lo hi :: tail.2) else tail :=
  runStep read key lo hi

-- Exact inspected implementation ed89786ba3b6bb41e05582705830834872470eae4f07924239d9659a72430daa
theorem discardSubject :
    let read := fun i : Int => if i = 2 then 7 else 0
    step .discard read 7 0 3 = .inr (3, 3) ∧
    step .discard read 7 3 3 = .inl (-1) ∧ read 2 = 7 :=
  discardWitness

-- Exact inspected implementation 6b6b04cd8ae2300653b963ca64bc4352c146d498776f7b4851c5f0e63a497b41
theorem stalledSubject : step .stall (fun _ => 1) 2 0 1 = .inr (0, 1) :=
  stalledWitness

#print axioms referenceStep
#print axioms discardSubject
#print axioms stalledSubject
