import Lean

def pullRank (length start : Nat) (done : Bool) : Nat :=
  if done then 0 else length + 1 - start

theorem missStep (length start endpoint : Nat)
    (ordered : start ≤ endpoint) (active : endpoint < length) :
    start ≤ endpoint + 1 ∧ endpoint + 1 ≤ length ∧
    length - (endpoint + 1) < length - endpoint := by omega

theorem hitStep (length start endpoint : Nat)
    (ordered : start ≤ endpoint) (active : endpoint < length) :
    pullRank length (endpoint + 1) false < pullRank length start false := by
  simp only [pullRank, Bool.false_eq_true, ↓reduceIte]
  omega

theorem terminalStep (length start : Nat) (ordered : start ≤ length) :
    pullRank length start true < pullRank length start false := by
  simp only [pullRank, Bool.false_eq_true, ↓reduceIte]
  omega

theorem stutterFails (length endpoint : Nat) :
    ¬ (length - (endpoint + 0) < length - endpoint) := by omega

theorem skipDecreasesButSkips :
    0 + 2 ≤ (3 : Nat) ∧ 3 - (0 + 2) < 3 - 0 ∧ 0 + 2 ≠ 0 + 1 := by decide

theorem repeatingTailFails (length start : Nat) :
    ¬ (pullRank length start false < pullRank length start false) := by omega

#print axioms missStep
#print axioms hitStep
#print axioms terminalStep
#print axioms stutterFails
#print axioms skipDecreasesButSkips
#print axioms repeatingTailFails
