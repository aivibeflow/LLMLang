import CDCL
open Cdcl Sat

def oneBased {n : Nat} (t : Trail n) := t.map (fun i => i.val + 1)

def test {n : Nat} (name : String) (d : DB n) (expected : Bool) : IO Unit := do
  let reference := dpll d
  unless accept d reference && reference.isSome == expected do
    throw (IO.userError "reference failure")
  for restart in [false, true] do
    let (a, events) := run d none restart
    let answer := expose a
    unless accept d answer && answer.isSome == reference.isSome do
      throw (IO.userError "CDCL failure")
    let model := answer.map (fun m => List.ofFn m)
    IO.println s!"{name} restart={restart} answer={repr model}"
    for event in events do
      IO.println s!"  decisions={oneBased event.decisions} learned={oneBased event.learned} keep={oneBased event.retained}"

def main : IO Unit := do
  test "empty" ([] : DB 0) true
  test "clash" ([[]] : DB 0) false
  test "duplicates" ([[(0,true),(0,true)]] : DB 1) true
  test "opposed" ([[(0,true)],[(0,false)]] : DB 1) false
  let four : DB 2 := [[(0,true),(1,true)],[(0,true),(1,false)],
                      [(0,false),(1,true)],[(0,false),(1,false)]]
  test "four" four false
  let skip : DB 3 := [[(0,true),(2,true)],[(0,true),(2,false)],[(1,true),(1,false)]]
  test "root" skip true
  let jumpCase : DB 4 := [[(0,true),(2,true),(3,true)],[(0,true),(2,true),(3,false)],
                         [(1,true),(1,false)]]
  test "jump" jumpCase true
  unless (run jumpCase none false).2 == [⟨[0,1,2],[2,0],[0]⟩] do
    throw (IO.userError "wrong nonchronological jump")
  if accept jumpCase none || accept jumpCase (some fun _ => false) then
    throw (IO.userError "bad evidence")
  IO.println "bad model and false UNSAT rejected"
  for limit in [0,1,2] do
    match (run jumpCase (some limit) false).1 with
    | .unknown _ =>
      unless limit < 2 do throw (IO.userError "recovery failure")
      IO.println s!"jump budget={limit} UNKNOWN"
    | .sat m _ =>
      unless limit == 2 && accept jumpCase (some m) do throw (IO.userError "budget failure")
      IO.println s!"jump budget={limit} SAT"
    | .unsat _ => throw (IO.userError "false UNSAT")
