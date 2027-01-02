import Lean

namespace Modular
open Lean

structure Contract where
  lo : Int
  hi : Int
  bumps : List Int
  deriving DecidableEq, Repr

def domain (c : Contract) : List Int :=
  (List.range (c.hi - c.lo + 1).toNat).map fun offset => c.lo + Int.ofNat offset

def admits (c : Contract) (n : Int) : Bool :=
  c.lo ≤ n && n ≤ c.hi

def outcomes (c : Contract) (n : Int) : List Int :=
  c.bumps.map (n + ·)

def promises (c : Contract) (n value : Int) : Bool :=
  (outcomes c n).contains value

structure Site where
  delta : Int
  provided : Contract
  required : Contract
  deriving DecidableEq, Repr

structure Program where
  first : Site
  second : Site
  caller : Contract
  publicClaim : Contract
  deriving DecidableEq, Repr

structure Obligation where
  role : String
  witnesses : List (List Int)
  deriving DecidableEq, Repr, ToJson

def checkSite (label : String) (site : Site) (inputs : List (Int × List Int)) : List Obligation :=
  let pre := inputs.filterMap fun (value, trace) =>
    if admits site.required value then none else some trace
  let body := (domain site.provided).filterMap fun n =>
    let result := n + site.delta
    if promises site.provided n result then none else some [n, result]
  let refinementInput := (domain site.required).filter fun n => !(admits site.provided n)
  let refinementOutput := (domain site.required).flatMap fun n =>
    if admits site.provided n then
      (outcomes site.provided n).filterMap fun value =>
        if promises site.required n value then none else some [n, value]
    else []
  [⟨label ++ "_precondition", pre⟩,
   ⟨label ++ "_provider_body", body⟩,
   ⟨label ++ "_required_input", refinementInput.map fun n => [n]⟩,
   ⟨label ++ "_required_outcome", refinementOutput⟩]

def emit (subject : Program) : List Obligation :=
  let entries := (domain subject.caller).map fun n => (n, [n])
  let afterFirst := (domain subject.caller).flatMap fun n =>
    if admits subject.first.required n then
      (outcomes subject.first.required n).map fun a => (n, a)
    else []
  let composed := afterFirst.flatMap fun (n, a) =>
    if admits subject.second.required a then
      (outcomes subject.second.required a).filterMap fun value =>
        if promises subject.caller n value then none else some [n, a, value]
    else []
  let publicInput := (domain subject.publicClaim).filterMap fun n =>
    if admits subject.caller n then none else some [n]
  let publicOutput := (domain subject.publicClaim).flatMap fun n =>
    if admits subject.caller n then
      (outcomes subject.caller n).filterMap fun value =>
        if promises subject.publicClaim n value then none else some [n, value]
    else []
  checkSite "first" subject.first entries ++ checkSite "second" subject.second (afterFirst.map fun (n, a) => (a, [n, a])) ++
    [⟨"caller_outcome", composed⟩, ⟨"public_input", publicInput⟩, ⟨"public_outcome", publicOutput⟩]

end Modular
