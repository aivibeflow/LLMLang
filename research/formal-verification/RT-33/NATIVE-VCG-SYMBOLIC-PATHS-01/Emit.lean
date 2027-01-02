import Symbolic
import Decoder
import Lean.Data.Json

namespace NativeVCGSymbolicEmit

open Lean NativeVCGPaths NativeVCGSymbolic

/-- Serialize a first-order term without eliminating any addition node. -/
def integerTerm : NativeVCGSymbolic.Term → Json
  | .input => toJson "input"
  | .entryCell => toJson "entry_cell"
  | .literal value => .arr #[toJson "literal", toJson value]
  | .add left right => .arr #[toJson "add", integerTerm left, integerTerm right]

/-- Serialize a predicate before attaching the expected truth value. -/
def predicateTerm : Predicate → Json
  | .equal left right => .arr #[toJson "eq", integerTerm left, integerTerm right]
  | .less left right => .arr #[toJson "lt", integerTerm left, integerTerm right]
  | .representable value => .arr #[toJson "i64", integerTerm value]

/-- Serialize the terminal tag and return expression separately from the final cell. -/
def pathObject (path : SymbolicPath) : Json :=
  let checks := path.guard.toArray.map fun (condition, expected) => Json.arr #[predicateTerm condition, toJson expected]
  let exit := match path.exit with
    | .returned value => Json.arr #[toJson "returned", integerTerm value]
    | .overflow => toJson "overflow"
    | .assertionFailed => toJson "assertion_failed"
  Json.mkObj [("guard", .arr checks), ("exit", exit), ("cell", integerTerm path.finalCell)]

/-- Emit all paths of one symbolic source case in their generated order. -/
def emit (name : String) (program : Program) : IO Unit :=
  IO.println <| Json.compress <| Json.mkObj [
    ("case", toJson name),
    ("paths", .arr ((symbolicPaths program .entryCell).toArray.map pathObject))]

/-- Decode the exact archived body before emitting any verification conditions. -/
def emitStored (name signature source : String) : IO Unit :=
  match NativeVIRDecoder.decode signature source with
  | some body => emit name (NativeVIRDecoder.lowerBody body)
  | none => IO.println <| Json.compress <| Json.mkObj [("case", toJson name), ("refused", toJson true)]

end NativeVCGSymbolicEmit
