import Lean

namespace CountedTrace
open Lean

structure Trace where
  states : List Nat
  complete : Bool
  deriving Repr, DecidableEq, ToJson

def step (stutter : Bool) (n : Nat) : Nat :=
  if stutter && n == 1 then n else n - 1

def monitor (stutter : Bool) (n : Nat) : Nat → Trace
  | 0 => ⟨[n], n == 0⟩
  | fuel + 1 =>
    if n = 0 then ⟨[0], true⟩
    else
      let suffix := monitor stutter (step stutter n) fuel
      ⟨n :: suffix.states, suffix.complete⟩

def countdownExpected (n : Nat) : Trace :=
  ⟨(List.range (n + 1)).reverse, true⟩

def stalledExpected (n : Nat) : Trace :=
  if n = 0 then ⟨[0], true⟩
  else ⟨((List.range n).map (· + 1)).reverse ++ List.replicate (7 - n) 1, false⟩

def inputs : List Nat := List.range 6

theorem referenceExact :
    inputs.map (fun n => monitor false n 6) = inputs.map countdownExpected := by decide

theorem stutterExact :
    inputs.map (fun n => monitor true n 6) = inputs.map stalledExpected := by decide

theorem strictStepFailsAtOne : step true 1 ≠ 1 - 1 := by decide

#print axioms referenceExact
#print axioms stutterExact
#print axioms strictStepFailsAtOne

#eval IO.println (toJson [inputs.map (fun n => monitor false n 6), inputs.map (fun n => monitor true n 6)]).compress

end CountedTrace
