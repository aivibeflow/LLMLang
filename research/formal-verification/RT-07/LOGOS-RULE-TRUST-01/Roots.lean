import SourceWireRefutation
open Lean Elab Command

elab "#binding_root " subject:ident : command => do
  let root ← liftCoreM <| resolveGlobalConstNoOverloadCore subject.getId
  let some (.thmInfo info) := (← getEnv).find? root
    | throwError "missing theorem"
  let dependencies ← Lean.collectAxioms root
  let unexpected := dependencies.filter fun n => ![``Classical.choice, ``propext, ``Quot.sound].contains n
  unless unexpected.isEmpty do
    throwError "unexpected assumptions {unexpected}"
  let statement ← liftTermElabM <| Meta.ppExpr info.type
  logInfo (Json.mkObj [("root",toJson root.toString), ("statement",toJson statement.pretty),
                        ("axioms",toJson (dependencies.toList.map Name.toString))]).compress

#binding_root LLMLang.SourceQuerySemantics.translateExpr_preserves_eval
#binding_root LLMLang.ProgramRelationalQuery.compileRelationalQuery_satisfiable_iff
#binding_root LLMLang.ProgramRelationalQuery.compileRelationalQuery_qfLia
#binding_root LLMLang.ProgramRelationalQuery.SolverRelationalQuery.symbol_declared_once
#binding_root LLMLang.ProgramRelationalQuery.RelationalQuery.lower_symbol_binding
#binding_root LLMLang.SourceQueryEnvelope.decodeSourceEnvelope_matches
#binding_root LLMLang.SourceWireRefutation.check_exact
#binding_root LLMLang.SourceWireRefutation.CheckedRefutation.ordinaryVerdict
