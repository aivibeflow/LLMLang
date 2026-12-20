import Lean

/-- Report the module names actually loaded by Lean from the selected serialized root. -/
unsafe def main (args : List String) : IO Unit := do
  let [root] := args | throw (IO.userError "expected one module")
  Lean.initSearchPath (← Lean.findSysroot)
  let env ← Lean.importModules #[{ module := root.toName }] {}
  for name in env.allImportedModuleNames do
    IO.println name
