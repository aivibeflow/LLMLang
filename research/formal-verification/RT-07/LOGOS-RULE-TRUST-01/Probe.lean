import SourceWireRefutation
open LLMLang.SourceSyntax
open LLMLang.SourceCommandSemantics
open LLMLang.ProgramObservationSemantics
open LLMLang.SourceQueryEnvelope
open LLMLang.SourceQuerySemantics
open LLMLang.LogosBinding

private def x : Declaration := ⟨⟨1⟩, "factor", .input, .int⟩
private def p : Declaration := ⟨⟨2⟩, "branch", .input, .bool⟩
private def t : Declaration := ⟨⟨3⟩, "cell", .state, .int⟩
private def u : Declaration := ⟨⟨4⟩, "unset", .local, .int⟩
private def scope : SourceScope :=
  ⟨⟨[x,p,t,u]⟩, [x.id,p.id,t.id,u.id], [x.id,p.id,t.id]⟩
private def contract : ObservationContract := ⟨[⟨t.id,.int⟩]⟩

private def prog : Program .int :=
  ⟨.seq (.branch (.boolVar "branch")
      (.branch (.lt (.intVar "factor") (.intLit 0))
        (.assign (.state t.id) (.sub (.intVar "cell") (.intVar "factor")))
        (.assign (.state t.id) (.add (.intVar "cell") (.mulConst 2 (.intVar "factor")))))
      (.assign (.state t.id) (.add (.intVar "cell") (.intLit 1))))
    (.assign (.local u.id) (.add (.intVar "cell") (.intLit 3))),
   .intVar "unset"⟩

private def conf (a b : Int) (flag : Bool) : Configuration :=
  { scope := scope
    env := fun
    | ⟨1⟩ => some ⟨.int, .intValue a⟩
    | ⟨2⟩ => some ⟨.bool, .boolValue flag⟩
    | ⟨3⟩ => some ⟨.int, .intValue b⟩
    | _ => none }

private def classify {α : Type} (result : Except String α) : String :=
  match result with
  | .ok _ => "ok"
  | .error reason => reason

def main (args : List String) : IO Unit := do
  if let [path] := args then
    for wire in (← IO.FS.lines path) do
      let parsed := classify (decodeCanonicalRelationalQuery wire)
      let bound := classify (decodeSourceEnvelope prog contract scope x.id wire)
      IO.println (Lean.toJson [parsed, bound]).compress
    return
  let wire ← IO.ofExcept (sourceEnvelope prog contract scope x.id)
  IO.println wire
  for a in [(-2:Int), -1, 0, 1, 2] do
    for b in [(-2:Int), -1, 0, 1, 2] do
      for flag in [false,true] do
        let some (after, .intValue answer) := prog.execute (conf a b flag)
          | throw (IO.userError "missing execution")
        let some (.intValue cell) := after.env.lookup t.id .int
          | throw (IO.userError "missing state")
        IO.println s!"{a} {b} {flag} {answer} {cell}"
  let uninit : Program .int := ⟨.skip, .intVar "unset"⟩
  let absent : Program .int := ⟨.skip, .intVar "unknown"⟩
  let badWrite : Program .int := ⟨.assign (.local t.id) (.intLit 1), .intVar "cell"⟩
  let hidden := { scope with visible := [x.id,p.id,u.id] }
  for (subject, context) in [(uninit,scope), (absent,scope), (badWrite,scope), (prog,hidden)] do
    IO.println (classify (sourceEnvelope subject contract context x.id))
