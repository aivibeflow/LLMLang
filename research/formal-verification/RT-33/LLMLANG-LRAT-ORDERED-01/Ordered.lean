import Std

namespace LRATOrdered

/-- Read a base-three slot of the three-variable partial assignment or clause. -/
def trit (value index : Nat) : Nat := value / 3^index % 3

/-- Select the literal polarity if it is unassigned or already true. -/
def candidate (assigned polarity : Int) : Int :=
  let delta := assigned - polarity
  polarity * (2 - (assigned * assigned + 3) / 4 - (delta * delta + 3) / 4)

/-- Model the arithmetic and exit codes of the LLMLang propagation function. -/
def arithmetic (assignment clause : Nat) : Int :=
  let one := candidate (trit assignment 0) (trit clause 0)
  let two := candidate (trit assignment 1) (trit clause 1)
  let three := candidate (trit assignment 2) (trit clause 2)
  if one ≠ 0 then
    if two ≠ 0 ∨ three ≠ 0 then 28 else Int.ofNat assignment - trit assignment 0 + one
  else if two ≠ 0 then
    if three ≠ 0 then 28 else Int.ofNat assignment - 3 * trit assignment 1 + 3 * two
  else if three ≠ 0 then Int.ofNat assignment - 9 * trit assignment 2 + 9 * three
  else 27

/-- Count eligible literals using the clause rule, independent of the arithmetic test. -/
def reference (assignment clause : Nat) : Nat :=
  let candidates := (List.range 3).filter fun index =>
    let polarity := trit clause index
    let assigned := trit assignment index
    polarity != 0 && (assigned == 0 || assigned == polarity)
  match candidates with
  | [] => 27
  | [index] => assignment - 3^index * trit assignment index + 3^index * trit clause index
  | _ => 28

/-- Check every admissible assignment and clause representation against the literal rule. -/
theorem exact : ∀ assignment clause : Fin 27,
    arithmetic assignment.val clause.val = Int.ofNat (reference assignment.val clause.val) := by decide

/-- Decide whether a full valuation agrees with every assigned variable. -/
def compatible (assignment valuation : Nat) : Bool :=
  (List.range 3).all fun index =>
    let assigned := trit assignment index
    assigned == 0 || assigned == (if valuation.testBit index then 2 else 1)

/-- Decide whether a full valuation satisfies any literal in the current clause. -/
def satisfies (clause valuation : Nat) : Bool :=
  (List.range 3).any fun index =>
    trit clause index == (if valuation.testBit index then 2 else 1)

/-- A compatible valuation satisfying the hint survives a unit update and cannot survive conflict. -/
def preserves (assignment clause valuation : Nat) : Bool :=
  let result := reference assignment clause
  if compatible assignment valuation && satisfies clause valuation then
    result == 28 || (result < 27 && compatible result valuation)
  else true

set_option maxRecDepth 4000 in
set_option maxHeartbeats 2500000 in
/-- Check one-hint soundness over the complete stated partial-state and valuation domains. -/
theorem all_preserved : ∀ assignment clause : Fin 27, ∀ valuation : Fin 8,
    preserves assignment.val clause.val valuation.val = true := by decide

#print axioms exact
#print axioms all_preserved

end LRATOrdered
