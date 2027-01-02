import Bridge
import Lean.Data.Json

open Bridge LRATTrace Lean

/-- Input framing belongs to the local harness. Wire fields are exact byte arrays. -/
def bytes (j : Json) : Except String ByteArray := do
  let ns ← fromJson? (α := Array Nat) j
  if ns.size > 8192 || ns.any (· > 255) then throw "transport bounds"
  return ⟨ns.map UInt8.ofNat⟩

def context (j : Json) : Except String Context := do
  let [s,t,n,a,g,k] ← fromJson? (α := List Int) j | throw "context"
  if s < 0 || t < 0 || n < 0 || n > 3 || !(k == 1 || k == 0) then throw "domain"
  return ⟨s.toNat,t.toNat,n.toNat,a,g,k == 1⟩

def action : Action → List Nat
  | .add i c hs => [i,c.val] ++ hs
  | .erase ds => 0 :: ds

def run (line : String) : Except String Json := do
  let fields ← (← Json.parse line).getArr?
  if fields.size < 2 then throw "short record"
  let q ← bytes fields[0]!
  let p ← bytes fields[1]!
  if fields.size == 5 then
    let c ← context fields[2]!
    let s ← context fields[3]!
    let m ← fields[4]!.getInt?
    return toJson (gate c s q p m)
  if fields.size != 2 then throw "bad fields"
  let prior := (String.fromUTF8? q).any fun text => LRATDimacs.verify text p
  let packet := (Bridge.read q p).map fun x =>
    Json.arr #[toJson x.vars, toJson (x.rows.map Fin.val), toJson (x.steps.map action), toJson (frame x)]
  return Json.arr #[toJson (accept q p), toJson prior, toJson packet]

def main : IO Unit := do
  let input ← IO.getStdin
  repeat
    let line ← input.getLine
    if line.isEmpty then break
    IO.println (← IO.ofExcept (run line)).compress
