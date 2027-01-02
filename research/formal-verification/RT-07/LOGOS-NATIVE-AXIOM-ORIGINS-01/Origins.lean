import Lean
import Cpc.ApiCorrect

open Lean Elab Command

/-- Describe the proposition without relying on pretty-printed private names. -/
private def propositionShape (type : Expr) : String :=
  if type.isAppOfArity ``Eq 3 then
    let args := type.getAppArgs
    if args[0]!.isConstOf ``Bool && args[2]!.isConstOf ``Bool.true then
      "Bool equality to true"
    else if args[0]!.isConstOf ``Bool && args[2]!.isConstOf ``Bool.false then
      "Bool equality to false"
    else
      "other equality"
  else
    "other proposition"

elab "#audit_logos_axiom_origins " subject:ident : command => do
  let root ← liftCoreM <| resolveGlobalConstNoOverloadCore subject.getId
  let names ← Lean.collectAxioms root
  let env ← getEnv
  let inventory ← names.toList.mapM fun name => do
    let some (.axiomInfo axiomInfo) := env.find? name
      | throwError "collected dependency {name} is absent or not an axiom"
    let some origin := env.getModuleIdxFor? name
      | throwError "axiom {name} has no imported module"
    let some moduleName := env.allImportedModuleNames[origin.toNat]?
      | throwError "invalid module index for {name}"
    return Json.mkObj [
      ("name", toJson name.toString),
      ("module", toJson moduleName.toString),
      ("is_unsafe", toJson axiomInfo.isUnsafe),
      ("level_parameter_count", toJson axiomInfo.levelParams.length),
      ("proposition_shape", toJson (propositionShape axiomInfo.type))]
  logInfo (Json.mkObj [("root", toJson root.toString), ("axioms", toJson inventory)]).compress

#audit_logos_axiom_origins correct___logos_verdict
#audit_logos_axiom_origins correct___logos_check_proof
