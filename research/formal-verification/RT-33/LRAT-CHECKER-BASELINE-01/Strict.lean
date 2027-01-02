import Std.Tactic.BVDecide.LRAT.Checker
import Std.Tactic.BVDecide.LRAT.Parser

namespace StrictLRATBaseline

open Std.Sat
open Std.Tactic.BVDecide

/-- Accept only active, previously introduced clause identifiers as hints. -/
def validHints (live : List Nat) (hints : Array Nat) : Bool :=
  !hints.isEmpty && hints.toList.all (fun id => live.contains id)

/-- Enforce clause lifetimes and a single terminal contradiction in the RUP action stream. -/
def rupOnly (bound lastId : Nat) (live : List Nat) : List LRAT.IntAction → Bool
  | [.addEmpty id hints] => id == lastId + 1 && validHints live hints
  | .addRup id literals hints :: next =>
      id == lastId + 1 && validHints live hints &&
      literals.toList.all (fun lit => lit.natAbs != 0 && lit.natAbs <= bound) &&
      rupOnly bound id (id :: live) next
  | .del ids :: next =>
      validHints live ids && ids.toList.eraseDups.length == ids.size &&
      rupOnly bound lastId (live.filter (fun id => !ids.contains id)) next
  | _ => false

/-- Route only actions admitted by the bounded profile to the standard LRAT checker. -/
def checkActions (bound : Nat) (formula : CNF Nat) (proof : Array LRAT.IntAction) : Bool :=
  let live := (List.range formula.clauses.size).map (· + 1)
  (proof.size <= 64 && rupOnly bound formula.clauses.size live proof.toList) && LRAT.check proof formula

/-- The narrow profile only restricts applicability of the upstream certified checker. -/
theorem checkActions_sound (bound : Nat) (formula : CNF Nat) (proof : Array LRAT.IntAction)
    (checked : checkActions bound formula proof) : formula.Unsat := by
  have h : LRAT.check proof formula := (Bool.and_eq_true_iff.mp checked).2
  exact LRAT.check_sound proof formula h

/-- Identify printable ASCII and line-feed bytes for the selected text transport. -/
def printableASCII (byte : UInt8) : Bool :=
  byte == 10 || (byte >= 32 && byte <= 126)

/-- The operational parser wrapper limits size and deliberately exposes no binary or RAT route. -/
def classifyText (bound : Nat) (formula : CNF Nat) (proof : ByteArray) : String :=
  if proof.isEmpty || proof.size > 4096 || !(proof.data.all printableASCII) then "text-profile-refused"
  else if !(proof[0]! >= 49 && proof[0]! <= 57) then "text-profile-refused"
  else
    match LRAT.parseLRATProof proof with
    | .error _ => "malformed"
    | .ok actions =>
        let live := (List.range formula.clauses.size).map (· + 1)
        if actions.size > 64 || !rupOnly bound formula.clauses.size live actions.toList then "action-profile-refused"
        else if checkActions bound formula actions then "checked"
        else "checker-refused"

/-- Construct a Lean clause from its zero-indexed signed variables. -/
def clause (literals : List (Nat × Bool)) : CNF.Clause Nat :=
  .ofLiterals literals

#print axioms checkActions_sound

end StrictLRATBaseline
