import Search
open Sat

def report {n : Nat} (name : String) (d : DB n) (expected : Bool) : IO Unit := do
  let answer := dpll d
  unless accept d answer && answer.isSome == expected do
    throw (IO.userError s!"unexpected result on {name}")
  match answer with
  | none => IO.println s!"{name} UNSAT"
  | some m => IO.println s!"{name} SAT {List.ofFn m}"

def main : IO Unit := do
  let pos : DB 1 := [[(0,true)]]
  let neg : DB 1 := [[(0,false)]]
  let x : Lit 2 := (0,true)
  let nx : Lit 2 := (0,false)
  let y : Lit 2 := (1,true)
  let ny : Lit 2 := (1,false)
  let pair := [[x,y],[x,ny]]
  report "empty" ([] : DB 0) true
  report "false" ([[]] : DB 0) false
  report "unit" pos true
  report "pair" pair true
  report "four" (pair ++ [[nx,y],[nx,ny]]) false
  if accept pos (some fun _ => false) || accept pos none || accept neg (dpll pos) then
    throw (IO.userError "bad answer accepted")
  IO.println "wrong model, refutation and subject rejected"
  match solve pos (some 0) with
  | .unknown _ => IO.println "unit depth 0 UNKNOWN"
  | _ => throw (IO.userError "wrong capped outcome")
  match solve pos (some 2) with
  | .sat m _ =>
    unless accept pos (some m) do throw (IO.userError "invalid retry")
    IO.println "unit depth 2 SAT"
  | _ => throw (IO.userError "failed recovery")
  let drop := [nx,ny]
  let hints := [(y,1)]
  match backjump pair [] drop 0 hints with
  | none => throw (IO.userError "no jump")
  | some j =>
    unless j.next == [[x],[x]] ++ pair && accept pair (dpll j.next) do
      throw (IO.userError "wrong jump or model")
    IO.println "resolution jump learned and asserted x, model accepted"
  if (backjump pair [] drop 0 [(y,2)]).isSome ||
      (backjump pair [] drop 0 [(ny,1)]).isSome ||
      (backjump pair [] [ny] 0 hints).isSome then
    throw (IO.userError "invalid jump accepted")
  IO.println "missing reason, wrong pivot and wrong suffix rejected"
  let four := pair ++ [[nx,y],[nx,ny]]
  let certificate : Hints 2 := [(0, hints), (3, [(y,4),(nx,0)])]
  unless refutes four certificate do throw (IO.userError "missing refutation")
  if refutes four (certificate.take 1) ||
      refutes four [(0,hints),(2,[(y,3),(nx,0)])] ||
      refutes pair certificate then
    throw (IO.userError "invalid resolution proof accepted")
  IO.println "four refuted, truncated, stale and wrong-subject streams rejected"
