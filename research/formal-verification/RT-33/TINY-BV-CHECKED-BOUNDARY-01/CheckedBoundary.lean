import Std

namespace TinyCheckedBV

inductive Outcome where
  | value (bits : BitVec 4)
  | overflow
  | invalidCount
  deriving DecidableEq, Repr

/-- Check representability of one exact signed mathematical value. -/
def signedResult (value : Int) : Outcome :=
  if -8 ≤ value ∧ value ≤ 7 then .value (BitVec.ofInt 4 value) else .overflow

/-- Check representability of one exact unsigned mathematical value. -/
def unsignedResult (value : Nat) : Outcome :=
  if value ≤ 15 then .value (BitVec.ofNat 4 value) else .overflow

/-- Compare the sign-extended four-bit result with the independent widened sum. -/
def addSigned (left right : BitVec 4) : Outcome :=
  let raw := left + right
  let wide := left.signExtend 5 + right.signExtend 5
  if raw.signExtend 5 == wide then .value raw else .overflow

/-- Compare the zero-extended four-bit result with the independent widened sum. -/
def addUnsigned (left right : BitVec 4) : Outcome :=
  let raw := left + right
  let wide := left.zeroExtend 5 + right.zeroExtend 5
  if raw.zeroExtend 5 == wide then .value raw else .overflow

/-- Refuse a count of at least four before testing signed shift representability. -/
def shiftSigned (value count : BitVec 4) : Outcome :=
  if count.toNat ≥ 4 then .invalidCount
  else
    let raw := value.shiftLeft count.toNat
    let wide := (value.signExtend 8).shiftLeft count.toNat
    if raw.signExtend 8 == wide then .value raw else .overflow

/-- Refuse a count of at least four before testing unsigned shift representability. -/
def shiftUnsigned (value count : BitVec 4) : Outcome :=
  if count.toNat ≥ 4 then .invalidCount
  else
    let raw := value.shiftLeft count.toNat
    let wide := (value.zeroExtend 8).shiftLeft count.toNat
    if raw.zeroExtend 8 == wide then .value raw else .overflow

/-- Compare signed widened addition with exact integer addition for every input pair. -/
theorem signed_add_exact : ∀ left right : Fin 16,
    let a : BitVec 4 := BitVec.ofFin left
    let b : BitVec 4 := BitVec.ofFin right
    addSigned a b = signedResult (a.toInt + b.toInt) := by decide

/-- Compare unsigned widened addition with exact natural addition for every input pair. -/
theorem unsigned_add_exact : ∀ left right : Fin 16,
    let a : BitVec 4 := BitVec.ofFin left
    let b : BitVec 4 := BitVec.ofFin right
    addUnsigned a b = unsignedResult (a.toNat + b.toNat) := by decide

/-- Compare the signed shift with exact scaling after a distinct count check. -/
theorem signed_shift_exact : ∀ input shift : Fin 16,
    let a : BitVec 4 := BitVec.ofFin input
    let s : BitVec 4 := BitVec.ofFin shift
    shiftSigned a s = if shift.val ≥ 4 then .invalidCount
      else signedResult (a.toInt * 2 ^ shift.val) := by decide

/-- Compare the unsigned shift with exact scaling after a distinct count check. -/
theorem unsigned_shift_exact : ∀ input shift : Fin 16,
    let a : BitVec 4 := BitVec.ofFin input
    let s : BitVec 4 := BitVec.ofFin shift
    shiftUnsigned a s = if shift.val ≥ 4 then .invalidCount
      else unsignedResult (a.toNat * 2 ^ shift.val) := by decide

#print axioms signed_add_exact
#print axioms unsigned_add_exact
#print axioms signed_shift_exact
#print axioms unsigned_shift_exact

end TinyCheckedBV
