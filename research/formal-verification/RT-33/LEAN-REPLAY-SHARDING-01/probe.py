"""Generate a disposable instrumented derivative of the pinned Apache-2.0 LeanChecker."""

from hashlib import sha256
from pathlib import Path


def generate(root: Path):
    raw = (root / "src/lean/LeanChecker.lean").read_bytes()
    assert sha256(raw).hexdigest() == "4a406b8ed95da0377206600b7b00a03bedc05102c0fadad641ffe0bfdb95122f"
    src = raw.decode()
    src = src[: src.index("unsafe def replayFromFresh")]
    src = src.replace("import Lake.Load.Manifest\nimport LeanExport.Parse", "")
    src = src.replace("(module : Name) : IO Unit := do", "(release : Bool) (module : Name) : IO Unit := do")
    for label, anchor in [
        ("load", "let mFile"),
        ("import", "let (_, s)"),
        ("finalize", "let env"),
        ("kernel", "discard <| env"),
    ]:
        assert src.count("  " + anchor) == 1
        src = src.replace("  " + anchor, '  IO.eprintln s!"{module} ' + label + '"\n  ' + anchor)
    return (
        src.replace(
            "  env.freeRegions",
            '''  IO.eprintln s!"{module} replayed"
  if release then env.freeRegions
  IO.eprintln s!"{module} done"''',
        )
        + """
-- Diagnostic changes: explicit order, dispatch and lifetime, flushed progress.
unsafe def main (args : List String) : IO Unit := do
  initSearchPath (← findSysroot)
  let mode :: free :: names := args | throw <| IO.userError "missing arguments"
  let targets := names.map String.toName
  let run := replayFromImports (free == "release")
  if mode == "serial" then
    for m in targets do run m
  else
    let mut tasks := #[]
    for m in targets do tasks := tasks.push (← IO.asTask (run m))
    for t in tasks do
      if let .error e := t.get then throw e
"""
    )
