import Std

namespace CheckedDivision

inductive Outcome where
  | value (word : BitVec 4)
  | divisionByZero
  | overflow
  deriving DecidableEq, Repr

/-- Interpret fixed-width checked division using an exact mathematical quotient. -/
def direct (numerator divisor : BitVec 4) : Outcome :=
  if divisor = 0 then .divisionByZero
  else
    let quotient := numerator.toInt.tdiv divisor.toInt
    if -8 ≤ quotient ∧ quotient ≤ 7 then .value (BitVec.ofInt 4 quotient)
    else .overflow

/-- Guard the total SMT-LIB signed division before using its value. -/
def guarded (numerator divisor : BitVec 4) : Outcome :=
  if divisor = 0 then .divisionByZero
  else if numerator = 8 ∧ divisor = 15 then .overflow
  else .value (numerator.smtSDiv divisor)

/-- The guarded arithmetic and typed error branches agree at every four-bit input. -/
theorem exhaustive :
    ∀ numerator divisor : Fin 16,
      direct (BitVec.ofFin numerator) (BitVec.ofFin divisor) =
        guarded (BitVec.ofFin numerator) (BitVec.ofFin divisor) := by decide

/-- The raw SMT-LIB result and source result differ at both exceptional classes. -/
theorem exceptional :
    (3#4).smtSDiv 0 = 15 ∧ (13#4).smtSDiv 0 = 1 ∧
    (3#4).sdiv 0 = 0 ∧
    (8#4).smtSDiv 15 = 8 ∧ direct 8 15 = .overflow ∧
    direct 3 0 = .divisionByZero ∧ direct 13 0 = .divisionByZero := by decide

/-- Euclidean division and truncation differ for negative nondivisible numerators. -/
theorem rounding :
    (-7 : Int).ediv 3 = -3 ∧ (-7 : Int).tdiv 3 = -2 ∧
    (-7 : Int).ediv (-3) = 3 ∧ (-7 : Int).tdiv (-3) = 2 := by decide

#print axioms exhaustive
#print axioms exceptional
#print axioms rounding

end CheckedDivision
