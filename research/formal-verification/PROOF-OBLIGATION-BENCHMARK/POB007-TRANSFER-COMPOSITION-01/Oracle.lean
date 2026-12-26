import Lean

namespace TransferComposition
open Lean

set_option maxRecDepth 8000
set_option maxHeartbeats 1000000

structure Input where
  a : Int
  b : Int
  amount : Int
  fail : Int
  frame : Int
  deriving DecidableEq, Repr

structure Observation where
  status : Int
  debit : Int
  credit : Int
  frame : Int
  deriving DecidableEq, Repr

def allowed (i : Input) : Bool :=
  i.amount ≤ i.a && i.fail == 0

def oracle (i : Input) : Observation :=
  if allowed i then ⟨1, i.a - i.amount, i.b + i.amount, i.frame⟩
  else ⟨0, i.a, i.b, i.frame⟩

inductive Variant where
  | reference | rollback | frame
  deriving DecidableEq, Repr

def pack (o : Observation) : Int :=
  64 * o.status + 16 * o.debit + 2 * o.credit + o.frame

def evaluateSource (variant : Variant) (i : Input) : Int :=
  let permit := if i.a < i.amount then 0 else if i.fail ≠ 0 then 0 else 1
  if permit = 0 then
    if variant = .rollback ∧ i.amount ≤ i.a then (i.a - i.amount) * 16 + i.b * 2 + i.frame
    else i.a * 16 + i.b * 2 + i.frame
  else
    let base := 64 + (i.a - i.amount) * 16 + (i.b + i.amount) * 2
    if variant = .frame then base + 1 - i.frame else base + i.frame

def unpack (value : Int) : Observation :=
  ⟨value / 64, (value % 64) / 16, (value % 16) / 2, value % 2⟩

def points : List Input :=
  ([0, 1, 2, 3] : List Int).flatMap fun a =>
    ([0, 1, 2, 3] : List Int).flatMap fun b =>
      ([0, 1, 2, 3, 4] : List Int).flatMap fun amount =>
        ([0, 1] : List Int).flatMap fun fail =>
          ([0, 1] : List Int).map fun frame => ⟨a, b, amount, fail, frame⟩

def financial (o : Observation) : Int × Int × Int :=
  (o.status, o.debit, o.credit)

def count (variant : Variant) (contradiction : Observation → Observation → Bool) : Nat :=
  (points.filter fun i => contradiction (unpack (evaluateSource variant i)) (oracle i)).length

def summary (variant : Variant) : List Nat :=
  [points.length, count variant (fun got expected => financial got != financial expected),
   count variant (fun got expected => got.frame != expected.frame), count variant (· != ·)]

theorem encodesAll : points.all (fun i => unpack (pack (oracle i)) == oracle i) = true := by decide
theorem referenceMatches : summary .reference = [320, 0, 0, 0] := by decide
theorem rollbackFails : summary .rollback = [320, 48, 0, 48] := by decide
theorem frameOnlyFails : summary .frame = [320, 0, 80, 80] := by decide

#print axioms encodesAll
#print axioms referenceMatches
#print axioms rollbackFails
#print axioms frameOnlyFails

#eval IO.println (toJson ([summary .reference, summary .rollback, summary .frame])).compress

end TransferComposition
