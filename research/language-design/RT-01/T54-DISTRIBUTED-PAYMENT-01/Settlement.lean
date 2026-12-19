import Std

namespace PaymentSettlement

structure Funds where
  wallet : Int
  bank : Int
  escrow : Int
  credited : Bool
  deriving DecidableEq, Repr

def economic (record : Funds) : Int :=
  record.wallet + record.bank + if record.credited then 0 else record.escrow

def debit (record : Funds) (quantity : Int) : Funds :=
  ⟨record.wallet - quantity, record.bank, record.escrow + quantity, record.credited⟩

def refund (record : Funds) : Funds := ⟨record.wallet + record.escrow, record.bank, 0, record.credited⟩

def credit (record : Funds) (quantity : Int) : Funds :=
  if record.credited then record else ⟨record.wallet, record.bank + quantity, record.escrow, true⟩

def paid (record : Funds) : Funds :=
  ⟨record.wallet, record.bank, 0, record.credited⟩

theorem debit_preserves (record : Funds) (quantity : Int) (held : record.credited = false)
    (admitted : 0 ≤ quantity ∧ quantity ≤ record.wallet) :
    economic (debit record quantity) = economic record ∧ 0 ≤ (debit record quantity).wallet := by
  simp [economic, debit, held]
  omega

theorem refund_preserves (record : Funds) (beforeCredit : record.credited = false) :
    economic (refund record) = economic record := by
  simp [economic, refund, beforeCredit]
  omega

theorem credit_preserves (record : Funds) (quantity cap : Int) (outstanding : record.escrow = quantity)
    (capacity : record.bank + quantity ≤ cap) (uncredited : record.credited = false) :
    economic (credit record quantity) = economic record ∧ (credit record quantity).bank ≤ cap := by
  simp [economic, credit, uncredited, outstanding, capacity, Int.add_assoc]

theorem credit_replay (record : Funds) (quantity : Int) (credited : record.credited = true) :
    credit record quantity = record := by simp [credit, credited]

theorem paid_after_credit (record : Funds) (credited : record.credited = true) :
    economic (paid record) = economic record := by simp [economic, paid, credited]

inductive Verdict where
  | unseen
  | credited
  | refused
  deriving DecidableEq, Repr

def bankDecision (previous : Verdict) (fits : Bool) : Verdict :=
  match previous with
  | .unseen => if fits then .credited else .refused
  | .credited => .credited
  | .refused => .refused

theorem immutable_bank_verdict (known : Verdict) (recorded : known ≠ .unseen) (fits : Bool) :
    bankDecision known fits = known := by
  cases known <;> simp_all [bankDecision]

theorem duplicate_refund_fails (record : Funds) (credited : record.credited = true) (held : 0 < record.escrow) :
    economic (refund record) > economic record := by
  simp [economic, refund, credited]
  omega

theorem examples :
    let initial : Funds := ⟨3, 2, 0, false⟩
    let bankCredited := credit (debit initial 2) 2
    economic initial = 5 ∧ bankCredited = ⟨1, 4, 2, true⟩ ∧ economic bankCredited = 5 ∧
      economic (refund bankCredited) = 7 ∧ paid bankCredited = ⟨1, 4, 0, true⟩ := by decide

#print axioms debit_preserves
#print axioms refund_preserves
#print axioms credit_preserves
#print axioms credit_replay
#print axioms paid_after_credit
#print axioms immutable_bank_verdict
#print axioms duplicate_refund_fails
#print axioms examples

end PaymentSettlement
