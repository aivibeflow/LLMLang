import Lean
open Lean

unsafe def main (args : List String) : IO Unit := do
  initSearchPath (← findSysroot)
  let ours := args.map String.toName
  Lean.withImportModules #[{module := `Main}] {} fun env => do
    for name in env.header.moduleNames, m in env.header.moduleData do
      let mut skipped := #[]
      let mut thms := #[]
      let mut axioms := #[]
      for ci in m.constants do
        if ci.isUnsafe || ci.isPartial then
          skipped := skipped.push ci.name.toString
        if ci.isTheorem then thms := thms.push ci.name.toString
        if ci.isAxiom then axioms := axioms.push ci.name.toString
      let record := Json.mkObj [
        ("name", toJson name.toString), ("imports", toJson (m.imports.map fun i => i.module.toString)),
        ("count", toJson m.constants.size), ("excluded", toJson skipped.size),
        ("theorems", toJson thms.size), ("axioms", toJson axioms),
        ("local", if ours.contains name then Json.mkObj [
           ("skipped", toJson skipped), ("theoremNames", toJson thms),
           ("names", toJson (m.constNames.map Name.toString))] else Json.null)]
      IO.println record.compress
