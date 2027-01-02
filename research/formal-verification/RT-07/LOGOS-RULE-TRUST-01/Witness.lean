import Lean
import LogosSourceRefutation
open Lean Elab Command

elab "#premises " subject:ident : command => do
  let name ← liftCoreM <| resolveGlobalConstNoOverloadCore subject.getId
  let some (.thmInfo info) := (← getEnv).find? name
    | throwError "missing theorem"
  let deps ← Lean.collectAxioms name
  let expression ← liftTermElabM <| Meta.ppExpr info.type
  logInfo (Json.mkObj [("root",toJson name.toString), ("statement",toJson expression.pretty),
    ("axioms",toJson (deps.toList.map Name.toString))]).compress

#premises Smtm.model_wf_nonvacuous
#premises LLMLang.LogosScalarDenotation.exists_wellFormed_agreeing_model
#premises LLMLang.LogosScalarDenotation.acceptedAssumptions_upstreamSourcePair
#premises LLMLang.LogosScalarDenotation.checkedRefutation_noDependence
