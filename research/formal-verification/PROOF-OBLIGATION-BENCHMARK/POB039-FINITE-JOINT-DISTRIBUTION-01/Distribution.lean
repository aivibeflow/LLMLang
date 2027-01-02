import Lean

namespace ExactJoint
open Lean

def independent : List Nat := [0, 1, 2, 3]
def correlated : List Nat := [0, 0, 3, 3]

def first (code : Nat) : Nat := code / 2
def second (code : Nat) : Nat := code % 2
def reference (code : Nat) : Bool := first code == 1 || second code == 1
def alternative (code : Nat) : Bool := code != 0
def firstOnly (code : Nat) : Bool := first code == 1

def productLaw (pairs : List Nat) : Bool :=
  ([0, 1, 2, 3] : List Nat).all fun code => (pairs.filter (· == code)).length == 1

def marginals (pairs : List Nat) : Bool :=
  (pairs.filter fun code => first code == 1).length == 2 &&
  (pairs.filter fun code => second code == 1).length == 2

def successCount (test : Nat → Bool) (pairs : List Nat) : Nat := (pairs.filter test).length

theorem jointProduct : marginals independent = true ∧ productLaw independent = true := by decide
theorem marginalsAlone : marginals correlated = true ∧ productLaw correlated = false := by decide
theorem referenceMass : successCount reference independent = 3 := by decide
theorem alternateMass : successCount alternative independent = 3 := by decide
theorem ignoresSecond : successCount firstOnly independent = 2 := by decide
theorem outsidePremise : successCount reference correlated = 2 := by decide

#print axioms jointProduct
#print axioms marginalsAlone
#print axioms referenceMass
#print axioms alternateMass
#print axioms ignoresSecond
#print axioms outsidePremise

#eval IO.println (toJson [
  (marginals independent, productLaw independent, successCount reference independent),
  (marginals independent, productLaw independent, successCount alternative independent),
  (marginals independent, productLaw independent, successCount firstOnly independent),
  (marginals correlated, productLaw correlated, successCount reference correlated)
]).compress

end ExactJoint
