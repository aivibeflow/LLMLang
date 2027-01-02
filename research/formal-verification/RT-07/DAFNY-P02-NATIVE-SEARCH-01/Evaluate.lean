import Search

open LLMLang.DafnyP02

def main : IO Unit := do
  let input ← IO.getStdin
  let output ← IO.getStdout
  repeat
    let row ← input.getLine
    if row.isEmpty then break
    let tokens := row.trimAscii.toString.splitOn " "
    let some (key :: entries) := tokens.mapM String.toInt? | throw (IO.userError "invalid vector")
    let values := entries.toArray
    let result := search (fun index => values[index]!) key 0 values.size
    output.putStrLn (result.map toString |>.getD "-1")
