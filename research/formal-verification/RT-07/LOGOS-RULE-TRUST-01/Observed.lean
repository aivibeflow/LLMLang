import SourceWireRefutation
open LLMLang.SourceQuerySemantics
open LLMLang.SourceSyntax
open LLMLang.SourceCommandSemantics
open LLMLang.ProgramObservationSemantics
open LLMLang.SourceQueryEnvelope
open LLMLang.SourceWireRefutation

private def input : Declaration := ⟨⟨1⟩, "factor", .input, .int⟩
private def cell : Declaration := ⟨⟨2⟩, "state", .state, .int⟩
private def scope : SourceScope :=
  ⟨⟨[input,cell]⟩,[input.id,cell.id],[input.id,cell.id]⟩
private def watched : ObservationContract := ⟨[⟨cell.id,.int⟩]⟩
private def subject (n : Int) : Program .int :=
  ⟨.assign (.state cell.id) (.intLit n), .add (.intVar "state") (.intLit 3)⟩

private def expressions (a b : Int) (c d : Bool) : Lean.Json :=
  let x := Expr.intVar "x"
  let y := Expr.intVar "y"
  let p := Expr.boolVar "p"
  let q := Expr.boolVar "q"
  let env : Env := fun name s => match s with
    | .int => .intValue (if name == "x" then a else b)
    | .bool => .boolValue (if name == "p" then c else d)
  let ints : List (Expr .int) := [.intLit (-2),x,.neg y,.add x y,.sub x y,.mulConst (-2) y,.iteInt p x y]
  let bools : List (Expr .bool) := [.boolLit true,q,.not p,.eqInt x y,.eqBool p q,.lt x y,.le x y,
    .and p q,.or p q,.iteBool q p (.not p)]
  Lean.Json.arr #[
    Lean.toJson (ints.map (fun t => asInt (evalExpr t env))),
    Lean.toJson (ints.map (fun t => asInt (evalQuery (translateExpr t) env))),
    Lean.toJson (bools.map (fun t => asBool (evalExpr t env))),
    Lean.toJson (bools.map (fun t => asBool (evalQuery (translateExpr t) env)))]

private def checkRequest (line : String) : Except String Lean.Json := do
  let #[s,w,f] ← (← Lean.Json.parse line).getArr? | throw "request"
  let name ← s.getStr?
  let proof ← f.getStr?
  let wire ← w.getStr?
  let prog := subject (if name == "write" then 3 else 2)
  let contract := if name == "contract" then (⟨[]⟩ : ObservationContract) else watched
  let runtime := match Eo.logos_check_proof proof with
    | .ok .correct => "correct"
    | .ok .incorrect => "incorrect"
    | .ok .incomplete => "incomplete"
    | .error _ => "parse"
  let result := match check prog contract scope input.id wire proof with
    | .ok _ => "accepted"
    | .error (.sourceOrWire _) => "wire"
    | .error (.assumptions _) => "assumptions"
    | .error err => reprStr err
  return Lean.toJson [name,runtime,result]

def main (args : List String) : IO Unit := do
  if let [path] := args then
    for line in (← IO.FS.lines path) do
      IO.println (← IO.ofExcept (checkRequest line)).compress
    return
  IO.println (← IO.ofExcept (sourceEnvelope (subject 2) watched scope input.id))
  IO.println (← IO.ofExcept (sourceEnvelope (subject 3) watched scope input.id))
  IO.println (← IO.ofExcept (sourceEnvelope (subject 2) ⟨[]⟩ scope input.id))
  for a in [(-2:Int),-1,0,1,2] do
    for b in [(-2:Int),-1,0,1,2] do
      for c in [false,true] do
        for d in [false,true] do
          IO.println (expressions a b c d).compress
