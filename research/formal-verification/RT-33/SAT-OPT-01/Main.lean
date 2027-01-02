import Certificates
open Sat Cdcl Scheduled

abbrev TaskCNF := (n : Nat) × DB n

def masks {n : Nat} (clauses : DB n) : List TaskCNF :=
  (List.range (2 ^ clauses.length)).map fun mask =>
    ⟨n, clauses.zipIdx.filterMap fun (c,i) => if mask.testBit i then some c else none⟩

def samples : List TaskCNF :=
  let two : DB 2 := [[], [(1,true)], [(1,false)], [(0,true)], [(0,true),(1,true)],
    [(0,true),(1,false)], [(0,false)], [(0,false),(1,true)], [(0,false),(1,false)]]
  let signs := [false,true]
  let three : DB 3 := signs.flatMap fun x => signs.flatMap fun y =>
    signs.map fun z => [(0,x),(1,y),(2,z)]
  masks two ++ masks three ++ [
    ⟨0,[]⟩, ⟨0,[[]]⟩, ⟨1,[[(0,true),(0,true)],[(0,false)]]⟩,
    ⟨3, [[(0,true),(1,true),(2,true)],[(0,true),(1,true),(2,false)],
         [(0,true),(1,false),(2,true)],[(0,true),(1,false),(2,false)]]⟩,
    ⟨4, [[(0,true),(1,true),(1,false)],[(0,true),(2,true),(3,true)],
         [(0,true),(2,true),(3,false)]]⟩]

def signed {n : Nat} (d : DB n) := d.map fun c => c.map fun l =>
  let v := Int.ofNat (l.1.val+1)
  if l.2 then v else -v

def showAnswer {n : Nat} : Option (Model n) → String
  | none => "null"
  | some m => toString (List.ofFn m)

def one {n : Nat} (t : Trail n) := t.map fun i => i.val+1

def observe {n : Nat} (j : Nat) (d : DB n) : IO Unit := do
  let a := dpll d
  let b := cdcl d false
  let result := solveFast d none
  let c := expose result.answer
  let cert := Certificate.stream result.events c
  unless accept d a && accept d b && accept d c && Certificate.validate d cert c do
    throw (IO.userError "invalid result")
  let mut db := d
  let mut steps := #[]
  for e in result.events do
    db := install db e.learned
    steps := steps.push s!"[{one e.decisions},{one e.learned},{one e.retained},{signed db}]"
  let trace := String.intercalate "," steps.toList
  IO.println s!"[\"solve\",{j},{n},{signed d},{showAnswer a},{showAnswer b},{showAnswer c},[{trace}],{cert.map one}]"

-- Force the disposition into an IO reference before the second clock read.
@[noinline] def disposition {n : Nat} (d : DB n) (route : Nat) : Bool :=
  match route with
  | 0 => (dpll d).isSome
  | 1 => (cdcl d false).isSome
  | _ => (fast d).isSome

def timing {n : Nat} (j pass route : Nat) (d : DB n) : IO Unit := do
  let sink ← IO.mkRef false
  let beginTime ← IO.monoNanosNow
  sink.set (disposition d route)
  let finish ← IO.monoNanosNow
  let ok ← sink.get
  IO.println s!"[\"time\",{j},{pass},{route},{ok},{finish - beginTime}]"

def main : IO Unit := do
  let inputs := samples.zipIdx
  for (⟨_,d⟩,j) in inputs do
    observe j d
  for pass in [0,1,2,3] do
    for (⟨_,d⟩,j) in inputs do
      for offset in [0,1,2] do
        timing j pass ((pass - 1 + offset) % 3) d
  let d : DB 2 := [[(0,true),(1,true)],[(0,true),(1,false)]]
  match (solveFast d (some 0)).answer with
  | .unknown _ =>
    let m := fast d
    unless accept d m && m.isSome do throw (IO.userError "recovery failed")
    IO.println s!"[\"limit\",{signed d},0,\"UNKNOWN\",{showAnswer m}]"
  | _ => throw (IO.userError "zero-phase budget was ignored")
