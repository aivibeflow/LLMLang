import Trace
import Strict

namespace LRATTraceWire

open Std.Tactic.BVDecide LRATTrace

/-- Convert distinct signed literal rows to the exact bounded ternary clause representation. -/
def encode (bound : Nat) (literals : List Int) : Option Clause :=
  let variables := literals.map Int.natAbs
  if !variables.all (fun v => 0 < v && v ≤ bound) || variables.eraseDups.length != variables.length then
    none
  else
    let index := literals.foldl (fun sum literal =>
      sum + 3 ^ (literal.natAbs - 1) * (if literal > 0 then 2 else 1)) 0
    some (Fin.ofNat 27 index)

/-- Recover the canonical signed literal view in increasing variable order. -/
def canonicalLiterals (clause : Clause) : List Int :=
  (List.range 3).filterMap fun index =>
    match LRATOrdered.trit clause.val index with
    | 0 => none
    | 1 => some (-Int.ofNat (index + 1))
    | _ => some (Int.ofNat (index + 1))

/-- Every represented clause round-trips through its canonical signed literals. -/
theorem encoding_roundtrip : ∀ clause : Clause,
    encode 3 (canonicalLiterals clause) = some clause := by decide

/-- The canonical signed literals and ternary clause have the same truth on every bounded valuation. -/
theorem canonical_meaning : ∀ (clause : Clause) (valuation : Valuation),
    (canonicalLiterals clause).any
      (fun literal => valuation.val.testBit (literal.natAbs - 1) == (literal > 0)) =
        LRATOrdered.satisfies clause.val valuation.val := by decide

/-- Route ordered addition and deletion actions and refuse unsupported proof kinds. -/
def decodeAction (bound : Nat) : LRAT.IntAction → Option Action
  | .addEmpty id hints => some (.add id 0 hints.toList)
  | .addRup id literals hints => (encode bound literals.toList).map (fun clause => .add id clause hints.toList)
  | .del ids => some (.erase ids.toList)
  | _ => none

/-- Assign conventional DIMACS clause identifiers to the explicit initial clauses. -/
def initialState (clauses : List Clause) : Live :=
  (clauses.zipIdx.map fun (clause, index) => (index + 1, clause))

/-- Check one parsed action array against the identified encoded formula. -/
def verifyActions (bound : Nat) (initial : List Clause) (proof : Array LRAT.IntAction) : Bool :=
  if 0 < bound && bound ≤ 3 && proof.size ≤ 64 then
    match proof.toList.mapM (decodeAction bound) with
    | some actions => checkTrace actions (initialState initial) initial.length
    | none => false
  else false

/-- Parsing and the action profile select the admissible compiled stream. -/
def verifyText (bound : Nat) (initial : List Clause) (proof : ByteArray) : Bool :=
  if proof.isEmpty || proof.size > 4096 || !proof.data.all StrictLRATBaseline.printableASCII then false
  else if !(proof[0]! >= 49 && proof[0]! <= 57) then false
  else
    match LRAT.parseLRATProof proof with
    | .error _ => false
    | .ok actions => verifyActions bound initial actions

/-- Any action-array acceptance excludes a model of every initial encoded clause. -/
theorem verified_actions_sound (bound : Nat) (initial : List Clause) (proof : Array LRAT.IntAction)
    (h : verifyActions bound initial proof = true) (valuation : Valuation)
    (all : ∀ clause ∈ initial, LRATOrdered.satisfies clause.val valuation.val = true) : False := by
  have all_live : ∀ entry ∈ initialState initial, LRATOrdered.satisfies entry.2.val valuation.val = true := by
    intro entry member
    simp only [initialState, List.mem_map] at member
    obtain ⟨⟨clause, index⟩, preceding, rfl⟩ := member
    exact all clause (List.fst_mem_of_mem_zipIdx preceding)
  simp only [verifyActions] at h
  split at h
  next =>
    split at h
    next actions _ => exact sound actions (initialState initial) initial.length valuation h all_live
    next => contradiction
  next => contradiction

/-- A text acceptance inherits the encoded-formula result through the checked action sequence. -/
theorem verified_text_sound (bound : Nat) (initial : List Clause) (proof : ByteArray)
    (h : verifyText bound initial proof = true) (valuation : Valuation)
    (all : ∀ clause ∈ initial, LRATOrdered.satisfies clause.val valuation.val = true) : False := by
  unfold verifyText at h
  split at h
  next => contradiction
  next =>
    split at h
    next => contradiction
    next =>
      split at h
      next => contradiction
      next actions _ => exact verified_actions_sound bound initial actions h valuation all

#print axioms encoding_roundtrip
#print axioms canonical_meaning
#print axioms verified_actions_sound
#print axioms verified_text_sound

end LRATTraceWire
