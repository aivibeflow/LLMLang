import Cpc.Api

open Eo

/-- Compare exact parsed ordered assumptions and accept only a complete Logos refutation. -/
def disposition (proof expected : String) : String :=
  match parseProof expected with
  | .error _ => "expected-parse-error"
  | .ok (required, _) =>
    match parseProof proof with
    | .error _ => "certificate-parse-error"
    | .ok (assumptions, commands) =>
      if assumptions != required then "ordered-assumptions-mismatch"
      else
        match logos_verdict assumptions commands with
        | .correct => "checked-runtime"
        | .incorrect => "incorrect"
        | .incomplete => "incomplete"

/-- Return one disposition for every fixed proof and expected-assumption pair in the batch. -/
def main (args : List String) : IO Unit := do
  for root in args do
    let proof ← IO.FS.readFile (root ++ ".cpc")
    let expected ← IO.FS.readFile (root ++ ".expected.cpc")
    IO.println (disposition proof expected)
