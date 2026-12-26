import Operational

-- Reference ImplHash bfb066d499bb9e37e46b9a60b1f406fa4eacf08d3fd47854a02e4392b289e848
-- Reference contract 64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509
-- Shifted ImplHash f2019e2781c5311a6f630988e0565d1b44c35ff99541900644107185357cd197

open OperationalCopy

def referenceSubject := execute 0
def shiftedSubject := execute 1

theorem referenceTrace (s d : Nat) (m : Memory) (n : Nat) :
    ((referenceSubject s d m n).memory, (referenceSubject s d m n).accesses) =
      run s d m n := by
  simpa [referenceSubject] using projection 0 s d m n

theorem referenceFrame (s d : Nat) (m : Memory) (n : Nat)
    (apart : s + n ≤ d ∨ d + n ≤ s) :
    (∀ i, i < n → (referenceSubject s d m n).memory (d + i) = m (s + i)) ∧
    (∀ i, (i < d ∨ d + n ≤ i) → (referenceSubject s d m n).memory i = m i) ∧
    (∀ event ∈ (referenceSubject s d m n).accesses, legal s d n event) :=
  correct s d m n apart

theorem emptySubject (s d : Nat) (m : Memory) :
    referenceSubject s d m 0 = ⟨m, [], s, d⟩ := rfl

theorem explicitNonempty : (referenceSubject 1 4 (fun i => if i = 1 then 7 else 0) 1).memory 4 = 7 :=
  by decide

theorem shiftedFrameFails :
    (shiftedSubject 1 4 (fun _ => 0) 1).memory 4 = 0 ∧
    Access.write 5 ∈ (shiftedSubject 1 4 (fun _ => 0) 1).accesses ∧
    ¬legal 1 4 1 (Access.write 5) :=
  shifted_same_bytes_outside_write

#print axioms referenceTrace
#print axioms referenceFrame
#print axioms emptySubject
#print axioms explicitNonempty
#print axioms shiftedFrameFails
#print axioms OperationalCopy.final_cursors
#print axioms OperationalCopy.bounded_step
