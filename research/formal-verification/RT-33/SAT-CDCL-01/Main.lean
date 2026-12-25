import Watches
open Cdcl Sat

def oneBased {n : Nat} (t : Trail n) := t.map (fun i => i.val + 1)

def test {n : Nat} (name : String) (d : DB n) (expected : Bool) : IO Unit := do
  let signed := d.map fun c => c.map fun l =>
    let v := Int.ofNat (l.1.val + 1)
    if l.2 then v else -v
  IO.println s!"input {name} {n} {signed}"
  let reference := dpll d
  unless accept d reference && reference.isSome == expected do
    throw (IO.userError "reference failure")
  for restart in [false, true] do
    let result := run d none restart
    let answer := expose result.answer
    unless accept d answer && answer.isSome == reference.isSome do
      throw (IO.userError "CDCL failure")
    let model := answer.map (fun m => List.ofFn m)
    IO.println s!"{name} restart={restart} answer={repr model}"
    for event in result.events do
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
  unless (run jumpCase none false).events == [⟨[0,1,2],[2,0],[0]⟩] do
    throw (IO.userError "wrong nonchronological jump")
  if accept jumpCase none || accept jumpCase (some fun _ => false) then
    throw (IO.userError "bad evidence")
  IO.println "bad model and false UNSAT rejected"
  for limit in [0,1,2] do
    match (run jumpCase (some limit) false).answer with
    | .unknown _ =>
      unless limit < 2 do throw (IO.userError "recovery failure")
      IO.println s!"jump budget={limit} UNKNOWN"
    | .sat m _ =>
      unless limit == 2 && accept jumpCase (some m) do throw (IO.userError "budget failure")
      IO.println s!"jump budget={limit} SAT"
    | .unsat _ => throw (IO.userError "false UNSAT")
  let x : Lit 3 := (0,true)
  let y : Lit 3 := (1,true)
  let z : Lit 3 := (2,true)
  let triple : Watches [x,y,z] := ⟨x,y,by simp,by simp,by decide +revert⟩
  let pair : Watches [x,y] := ⟨x,y,by simp,by simp,by decide +revert⟩
  match advance triple 0, advance triple 2 with
  | .watching moved, .watching stayed =>
    unless moved.first == y && moved.second == z && stayed.first == x && stayed.second == y do
      throw (IO.userError "invalid watches")
  | _,_ => throw (IO.userError "lost watches")
  unless update pair 0 false == .unit y && update pair 0 true == .satisfied &&
      status (repair ([] : List (Lit 3))) == .conflict do
    throw (IO.userError "wrong watched status")
  IO.println "watch repair, retention, unit, satisfaction and conflict OK"
