import CDCL

namespace Bootstrap
open Sat
abbrev Bytes := List UInt8

-- Only the canonical-bit subspace. No flags or stack observations.
def run (m : Model 2) : Bytes → Bool → Bool → Bool → Option Bool
  | 0xb8::1::0::0::0::k, _, c, d => run m k true c d
  | 0x31::0xc9::k, a, _, d => run m k a false d
  | 0x89::0xfa::k, a, c, _ => run m k a c (m 0)
  | 0x89::0xf2::k, a, c, _ => run m k a c (m 1)
  | 0x83::0xf2::1::k, a, c, d => run m k a c (!d)
  | 0x09::0xd1::k, a, c, d => run m k a (c || d) d
  | 0x21::0xc8::k, a, c, d => run m k (a && c) c d
  | [0xc3], a, _, _ => some a
  | _, _, _, _ => none

def literal (l : Lit 2) : Bytes :=
  [0x89, if l.1 = 0 then 0xfa else 0xf2] ++
  (if l.2 then [] else [0x83,0xf2,1]) ++ [9,0xd1]

def row (c : List (Lit 2)) : Bytes :=
  [0x31,0xc9] ++ c.flatMap literal ++ [0x21,0xc8]

def emit (f : DB 2) : Bytes :=
  [0xb8,1,0,0,0] ++ f.flatMap row ++ [0xc3]

theorem step (m : Model 2) (l : Lit 2) (k : Bytes) (a c d : Bool) :
    run m (literal l ++ k) a c d =
    run m k a (c || (m l.1 == l.2)) (m l.1 == l.2) := by
  obtain ⟨i,b⟩ := l
  have h : i = 0 ∨ i = 1 := by omega
  rcases h with rfl|rfl <;> cases b <;> simp [literal, run]

theorem dead (m : Model 2) (f : DB 2) (a c d e : Bool) :
    run m (f.flatMap row ++ [0xc3]) a c d =
    run m (f.flatMap row ++ [0xc3]) a false e := by
  cases f with
  | nil => rfl
  | cons x xs =>
    cases x with
    | nil =>
      simp only [List.flatMap_cons, List.append_assoc]
      exact dead m xs (a && false) false d e
    | cons l ls =>
      simp only [List.flatMap_cons, row, List.append_assoc, List.cons_append, List.nil_append]
      rw [run, run, step, step]

theorem foldRow (m : Model 2) (x : List (Lit 2)) (f : DB 2) (a c d : Bool) :
    run m (x.flatMap literal ++ (0x21::0xc8::(f.flatMap row ++ [0xc3]))) a c d =
    run m (f.flatMap row ++ [0xc3]) (a && (c || x.any fun l => m l.1 == l.2)) false false := by
  induction x generalizing c d with
  | nil =>
    simp only [List.any_nil, Bool.or_false]
    exact dead m f (a && c) c d false
  | cons l ls ih =>
    rw [List.flatMap_cons, List.append_assoc, step, ih, List.any_cons, Bool.or_assoc]

theorem foldDB (m : Model 2) (f : DB 2) (a : Bool) :
    run m (f.flatMap row ++ [0xc3]) a false false = some (a && evalCNF f m) := by
  induction f generalizing a with
  | nil => simp [evalCNF, run]
  | cons x xs ih =>
    simp only [List.flatMap_cons, row, List.append_assoc, List.cons_append, List.nil_append]
    rw [run, foldRow, ih]
    simp [evalCNF, Bool.and_assoc]

theorem compiler (f : DB 2) (m : Model 2) (a c d : Bool) :
    run m (emit f) a c d = some (accept f (some m)) := by
  change run m (f.flatMap row ++ [0xc3]) true c d = some (evalCNF f m)
  rw [dead m f true c d false, foldDB, Bool.true_and]

theorem search (f : DB 2) (restart : Bool) :
    (Cdcl.cdcl f restart).isSome = true ↔
    ∃ m, run m (emit f) false false false = some true := by
  rw [Cdcl.equivalent, complete]
  simp only [compiler, Option.some.injEq, checker_spec, Correct]

#print axioms compiler
#print axioms search
end Bootstrap

namespace Bootstrap
open Sat

-- A missing witness requires every valuation to return a definite false.
def checkBytes (code : Bytes) : Option (Model 2) → Bool
  | some m => run m code false false false == some true
  | none => (valuations 2).all fun m => run m code false false false == some false

theorem checker (f : DB 2) (answer : Option (Model 2)) :
    checkBytes (emit f) answer = true ↔ Correct f answer := by
  rw [← checker_spec]
  cases answer <;> simp [checkBytes, compiler, accept]

#print axioms checker
end Bootstrap
