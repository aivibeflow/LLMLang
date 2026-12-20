import Std

namespace CheckedDivIR

def minimum : Int := -2147483648
def maximum : Int := 2147483647

inductive Error where
  | zero
  | overflow
  deriving DecidableEq, Repr

inductive Event where
  | begin
  | skip
  | first (value : Int)
  | second (value : Int)
  deriving DecidableEq, Repr

def divide (x denominator : Int) : Except Error Int :=
  if denominator = 0 then .error .zero
  else if x = minimum ∧ denominator = -1 then .error .overflow
  else .ok (x.tdiv denominator)

def add (a b : Int) : Except Error Int :=
  let total := a + b
  if total < minimum ∨ maximum < total then .error .overflow else .ok total

def resultAfterFirst (q : Int) (next : Except Error Int) : Except Error Int × List Event :=
  match next with
  | .error issue => (.error issue, [.begin, .first q])
  | .ok r => (add q r, [.begin, .first q, .second r])

def original (x d e : Int) (enabled replace : Bool) : Except Error Int × List Event :=
  if enabled then
    match divide x d with
    | .error issue => (.error issue, [.begin])
    | .ok q => resultAfterFirst q (if replace then divide x e else divide x d)
  else (.ok x, [.begin, .skip])

def optimized (x d e : Int) (enabled replace : Bool) : Except Error Int × List Event :=
  if enabled then
    match divide x d with
    | .error issue => (.error issue, [.begin])
    | .ok q => resultAfterFirst q (if replace then divide x e else .ok q)
  else (.ok x, [.begin, .skip])

theorem preserve (x d e : Int) (enabled replace : Bool) :
    original x d e enabled replace = optimized x d e enabled replace := by
  cases enabled <;> cases replace <;> cases h : divide x d <;> simp [original, optimized, h]

def source (x d e : Int) (enabled replace : Bool) : Except Error Int × List Event :=
  if enabled then
    match divide x d with
    | .error issue => (.error issue, [.begin])
    | .ok q => resultAfterFirst q (divide x (if replace then e else d))
  else (.ok x, [.begin, .skip])

theorem source_agreement (x d e : Int) (enabled replace : Bool) :
    source x d e enabled replace = original x d e enabled replace := by
  cases enabled <;> cases replace <;> simp [source, original]

def count (transformed : Bool) (x d e : Int) (enabled replace : Bool) : Nat :=
  if enabled then
    match divide x d with
    | .error _ => 0
    | .ok _ =>
        if transformed ∧ !replace then 1
        else match divide x (if replace then e else d) with
             | .error _ => 1
             | .ok _ => 2
  else 0

theorem divide_counts (x d e q : Int) (success : divide x d = .ok q) :
    count false x d e true false = 2 ∧ count true x d e true false = 1 ∧
    count true x d e false true = 0 := by
  simp [count, success]

theorem widened_add_terms (q r : Int) (qFits : minimum ≤ q ∧ q ≤ maximum)
    (rFits : minimum ≤ r ∧ r ≤ maximum) :
    -(2 ^ 63) ≤ q + r ∧ q + r < 2 ^ 63 := by
  unfold minimum maximum at *
  omega

def eager (x d e : Int) (enabled replace : Bool) : Except Error Int × List Event :=
  match divide x d with
  | .error issue => (.error issue, [.begin])
  | .ok _ => original x d e enabled replace

theorem eager_fault : eager 7 0 0 false true ≠ source 7 0 0 false true := by
  simp [eager, source, divide]

theorem examples :
    original (-7) 3 0 true false = (.ok (-4), [.begin, .first (-2), .second (-2)]) ∧
    original (-7) 3 0 true true = (.error .zero, [.begin, .first (-2)]) ∧
    original minimum (-1) 1 true false = (.error .overflow, [.begin]) ∧
    original maximum 1 0 true false = (.error .overflow, [.begin, .first maximum, .second maximum]) ∧
    original 7 0 0 false true = (.ok 7, [.begin, .skip]) := by
  simp [original, resultAfterFirst, divide, add, minimum, maximum]

#print axioms preserve
#print axioms source_agreement
#print axioms divide_counts
#print axioms widened_add_terms
#print axioms eager_fault
#print axioms examples

end CheckedDivIR
