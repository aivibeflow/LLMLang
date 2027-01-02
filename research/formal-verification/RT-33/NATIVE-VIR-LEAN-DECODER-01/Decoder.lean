import Paths

namespace NativeVIRDecoder

open NativeVCGPaths

inductive Terminal where
  | unchanged
  | addition (literal : Int)
  deriving DecidableEq

inductive Comparison where
  | equal
  | less
  deriving DecidableEq

inductive Body where
  | direct (value : Terminal)
  | guarded (comparison : Comparison) (limit : Int) (yes no : Terminal)
  deriving DecidableEq

/-- Scan decimal digits without discarding any input characters. -/
def digits : List Char → Nat → Option Nat
  | [], total => some total
  | digit :: rest, total =>
      if '0' ≤ digit && digit ≤ '9' then digits rest (10 * total + (digit.toNat - '0'.toNat)) else none

/-- Admit zero and nonempty unsigned decimal sequences without leading zeros. -/
def magnitude : List Char → Option Nat
  | ['0'] => some 0
  | [] | '0' :: _ => none
  | chars => digits chars 0

/-- Interpret the optional minus sign before validating the signed width. -/
def signedValue : List Char → Option Int
  | '-' :: rest => (magnitude rest).map (fun value => -(Int.ofNat value))
  | chars => (magnitude chars).map Int.ofNat

/-- Parse one signed decimal literal, preserving the pinned decoder's spelling and range rules. -/
def signed (token : List Char) : Option Int := do
  let value ← signedValue token
  if fits value then some value else none

/-- Any successful literal parse is representable in the selected signed profile. -/
theorem signed_in_range (token : List Char) (value : Int) (accepted : signed token = some value) :
    lower ≤ value ∧ value ≤ upper := by
  cases h : signedValue token with
  | none => simp [signed, h] at accepted
  | some parsed =>
    simp only [signed, h] at accepted
    change (if fits parsed then some parsed else none) = some value at accepted
    split at accepted
    next guard =>
      simp only [Option.some.injEq] at accepted
      simpa [fits, accepted] using guard
    next =>
      contradiction

/-- Decode one exact return and retain the suffix for the enclosing statement parser. -/
def parseReturn : List String → Option (Terminal × List String)
  | "return" :: "n;" :: rest => some (.unchanged, rest)
  | "return" :: "n" :: "+" :: token :: rest => do
      let ';' :: reversed := token.toList.reverse | none
      let value ← signed reversed.reverse
      pure (.addition value, rest)
  | _ => none

/-- Parse the two admitted comparison tokens. -/
def parseComparison : String → Option Comparison
  | "==" => some .equal
  | "<" => some .less
  | _ => none

/-- Split on literal spaces and retain empty tokens so extra whitespace remains visible. -/
def scan : List Char → List Char → List String
  | [], token => [String.ofList token.reverse]
  | ' ' :: rest, token => String.ofList token.reverse :: scan rest []
  | char :: rest, token => scan rest (char :: token)

/-- Decode a complete canonical body with the exact single-I64 signature. -/
def decode (signature text : String) : Option Body := do
  if signature != "(n: I64) -> I64" then none
  else
    match scan text.toList [] with
    | "{" :: "if" :: "n" :: mode :: token :: "{" :: tail => do
        let comparison ← parseComparison mode
        let limit ← signed token.toList
        let (yes, rest) ← parseReturn tail
        let "}" :: other := rest | none
        let (no, closing) ← parseReturn other
        if closing == ["}"] then some (.guarded comparison limit yes no) else none
    | "{" :: tail => do
        let (value, closing) ← parseReturn tail
        if closing == ["}"] then some (.direct value) else none
    | _ => none

/-- Evaluate a return or a single checked mathematical addition directly. -/
def terminalMeaning (terminal : Terminal) (state : State) : Observation :=
  match terminal with
  | .unchanged => ⟨.returned state.input, state.cell⟩
  | .addition literal =>
      let sum := state.input + literal
      if lower ≤ sum ∧ sum ≤ upper then ⟨.returned sum, sum⟩ else ⟨.overflow, state.cell⟩

/-- Select the source-style branch and compute its observation without running the VIR. -/
def meaning (body : Body) (state : State) : Observation :=
  match body with
  | .direct value => terminalMeaning value state
  | .guarded .equal limit yes no =>
      terminalMeaning (if state.input = limit then yes else no) state
  | .guarded .less limit yes no =>
      terminalMeaning (if state.input < limit then yes else no) state

/-- Convert one admitted return into explicit typed scalar model operations. -/
def lowerTerminal : Terminal → Program
  | .unchanged => .finish .input
  | .addition literal => .assign (.add (.slot .input) (.literal literal)) (.finish .cell)

/-- Convert the decoded shape into the checked scalar model, preserving the predicate and arms. -/
def lowerBody : Body → Program
  | .direct value => lowerTerminal value
  | .guarded mode limit yes no =>
      let test := match mode with
        | .equal => Test.equal (.slot .input) (.literal limit)
        | .less => Test.less (.slot .input) (.literal limit)
      .branch test (lowerTerminal yes) (lowerTerminal no)

/-- Every admitted terminal preserves its complete observation, including the cell on failure. -/
theorem lower_terminal_exact (terminal : Terminal) (state : State) :
    execute (lowerTerminal terminal) state = some (terminalMeaning terminal state) := by
  cases terminal with
  | unchanged => rfl
  | addition literal =>
    by_cases range : lower ≤ state.input + literal ∧ state.input + literal ≤ upper <;>
      simp [lowerTerminal, terminalMeaning, execute, assignValue, eval, readOperand, readSlot, fits, range]

/-- Both comparisons select the same branch and preserve its complete mathematical observation. -/
theorem lower_body_exact (body : Body) (state : State) :
    execute (lowerBody body) state = some (meaning body state) := by
  cases body with
  | direct value => exact lower_terminal_exact value state
  | guarded mode limit yes no =>
    cases mode with
    | equal =>
      by_cases h : state.input = limit <;>
        simp [lowerBody, meaning, execute, holds, readOperand, readSlot, h, lower_terminal_exact]
    | less =>
      by_cases h : state.input < limit <;>
        simp [lowerBody, meaning, execute, holds, readOperand, readSlot, h, lower_terminal_exact]

/-- An accepted body selects exactly one path with the same complete observation. -/
theorem decoded_paths (signature text : String) (state : State) :
    (decode signature text).map (fun body => selected (generate (lowerBody body)) state) =
      (decode signature text).map (fun body => [meaning body state]) := by
  cases decode signature text <;> simp [exact_paths, lower_body_exact]

#print axioms signed_in_range
#print axioms lower_terminal_exact
#print axioms lower_body_exact
#print axioms decoded_paths

end NativeVIRDecoder
