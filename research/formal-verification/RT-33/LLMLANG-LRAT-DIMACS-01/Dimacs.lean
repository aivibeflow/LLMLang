import Wire

namespace LRATDimacs

open LRATTrace LRATTraceWire

structure ParsedClause where
  literals : List Int
  code : Clause
  canonical : canonicalLiterals code = literals

structure Formula where
  bound : Nat
  clauses : List ParsedClause

/-- Split a canonical text delimiter while retaining every empty token. -/
def tokens (delimiter : Char) : List Char → List Char → List String
  | [], reversed => [String.ofList reversed.reverse]
  | ch :: rest, reversed =>
    if ch == delimiter then String.ofList reversed.reverse :: tokens delimiter rest []
    else tokens delimiter rest (ch :: reversed)

/-- Accumulate an unsigned decimal value using only admitted ASCII digits. -/
def digits : List Char → Nat → Option Nat
  | [], value => some value
  | ch :: rest, value =>
    if '0' ≤ ch && ch ≤ '9' then digits rest (value * 10 + (ch.toNat - '0'.toNat))
    else none

/-- Read a canonical nonnegative decimal token without accepting an ignored suffix. -/
def natural (token : String) : Option Nat :=
  match token.toList with
  | ['0'] => some 0
  | [] | '0' :: _ => none
  | chars => digits chars 0

/-- Decode exactly the signed variables represented in the bounded profile. -/
def literal : String → Option Int
  | "1" => some 1
  | "-1" => some (-1)
  | "2" => some 2
  | "-2" => some (-2)
  | "3" => some 3
  | "-3" => some (-3)
  | _ => none

/-- A physical clause line has a single terminal zero and no extra tokens. -/
def clause (bound : Nat) (line : String) : Option ParsedClause := do
  let "0" :: reversed := (tokens ' ' line.toList []).reverse | none
  let literals ← reversed.reverse.mapM literal
  let code ← encode bound literals
  if h : canonicalLiterals code = literals then
    some ⟨literals, code, h⟩
  else none

/-- Read a bounded DIMACS profile with a complete header and one canonical clause per line. -/
def decode (text : String) : Option Formula := do
  let chars := text.toList
  if chars.length > 1024 || !chars.all (fun ch => ch.toNat < 128) then none
  else
    let "" :: lines := (tokens '\n' chars []).reverse | none
    let header :: rows := lines.reverse | none
    let ["p", "cnf", rawBound, rawCount] := tokens ' ' header.toList [] | none
    let bound ← natural rawBound
    let count ← natural rawCount
    if 0 < bound && bound ≤ 3 && count ≤ 32 && count == rows.length then
      return ⟨bound, ← rows.mapM (clause bound)⟩
    else none

/-- Interpret signed literal text directly on a finite valuation. -/
def satisfied (literals : List Int) (v : Valuation) : Bool :=
  literals.any (fun l => v.val.testBit (l.natAbs - 1) == (l > 0))

/-- The accepted canonical row has the exact truth of its bounded encoding. -/
theorem exact_clause (c : ParsedClause) (v : Valuation) :
    satisfied c.literals v = LRATOrdered.satisfies c.code.val v.val := by
  rw [← c.canonical]
  exact canonical_meaning c.code v

/-- Only the decoded header, row sequence and their exact indices reach the checked proof route. -/
def verify (text : String) (certificate : ByteArray) : Bool :=
  match decode text with
  | none => false
  | some formula => verifyText formula.bound (formula.clauses.map ParsedClause.code) certificate

/-- A successful text pair rules out any model of the actual decoded literal rows. -/
theorem verified_formula_sound (text : String) (certificate : ByteArray) (formula : Formula)
    (decoded : decode text = some formula) (checked : verify text certificate = true)
    (v : Valuation) (model : ∀ row ∈ formula.clauses, satisfied row.literals v = true) : False := by
  simp only [verify, decoded] at checked
  refine verified_text_sound formula.bound (formula.clauses.map ParsedClause.code) certificate checked v ?_
  intro code member
  obtain ⟨row, found, rfl⟩ := List.mem_map.mp member
  exact (exact_clause row v).symm ▸ model row found

/-- An input outside the explicit text grammar cannot authorize a certificate. -/
theorem refusal_propagates (text : String) (certificate : ByteArray) (bad : decode text = none) :
    verify text certificate = false := by
  simp [verify, bad]

#print axioms exact_clause
#print axioms verified_formula_sound
#print axioms refusal_propagates

end LRATDimacs
