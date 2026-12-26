import Join
open Exact
namespace Profiles

/-- The executable observation and its mathematical specification travel together. -/
structure Atom (M : Type) where
  spec : M → Prop
  eval : M → Bool
  correct : ∀ m, eval m = true ↔ spec m

variable {M I V K : Type}

def implies (a b : Atom M) : Atom M where
  spec m := a.spec m → b.spec m
  eval m := !a.eval m || b.eval m
  correct m := by simp [← a.correct, ← b.correct] <;> grind

def wrapped {w : Nat} (x y z : M → BitVec w) : Atom M where
  spec m := ((x m).toNat + (y m).toNat) % 2^w = (z m).toNat
  eval m := decide ((x m + y m).toNat = (z m).toNat)
  correct m := by simp [BitVec.toNat_add]

/-- Two observations of a single total function. Construct the extension explicitly. -/
def uf [DecidableEq I] [DecidableEq V] (i j : M → I) (a b : M → V) : Atom M where
  spec m := ∃ f : I → V, f (i m) = a m ∧ f (j m) = b m
  eval m := decide (i m ≠ j m) || decide (a m = b m)
  correct m := by
    simp only [Bool.or_eq_true, decide_eq_true_eq]
    constructor
    · intro h
      refine ⟨fun k => if k = i m then a m else b m, ?_, ?_⟩
      · simp
      · dsimp; split <;> grind
    · rintro ⟨f,h,g⟩
      grind

/-- Positive denominators, no rounding. -/
def rational (x y : M → Rat) : Atom M where
  spec m := x m ≤ y m
  eval m := decide ((x m).num * (y m).den ≤ (y m).num * (x m).den)
  correct m := by rw [decide_eq_true_eq, Rat.le_iff]

def interval (lo x hi : M → Int) : Atom M where
  spec m := lo m ≤ x m ∧ x m ≤ hi m
  eval m := decide (lo m ≤ x m) && decide (x m ≤ hi m)
  correct m := by simp

def readBack [DecidableEq I] [DecidableEq V]
    (arr : M → I → V) (i j : M → I) (v expected : M → V) : Atom M where
  spec m := ∃ after : I → V, after (i m) = v m ∧
    (∀ k, k ≠ i m → after k = arr m k) ∧ after (j m) = expected m
  eval m := decide ((if j m = i m then v m else arr m (j m)) = expected m)
  correct m := by
    rw [decide_eq_true_eq]
    constructor
    · intro h
      exact ⟨fun k => if k = i m then v m else arr m k, by simp,
        fun k hk => by simp [hk], h⟩
    · rintro ⟨f,h,g,e⟩
      split <;> grind

/-- Bit layout only. Strip the sign bit above e exponent and f fraction bits. -/
def zero (e f : Nat) (bits : M → BitVec (e+f+1)) : Atom M where
  spec m := (bits m).toNat = 0 ∨ (bits m).toNat = 2^(e+f)
  eval m := decide ((bits m).toNat % 2^(e+f) = 0)
  correct m := by
    have h := (bits m).isLt
    rw [Nat.pow_succ] at h
    rw [decide_eq_true_eq]
    by_cases t : (bits m).toNat < 2^(e+f)
    · rw [Nat.mod_eq_of_lt t]
      omega
    · rw [Nat.mod_eq_sub_mod (by omega), Nat.mod_eq_of_lt (by omega)]
      omega

def present (v : M → Option V) : Atom M where
  spec m := ∃ a, v m = some a
  eval m := (v m).isSome
  correct m := by cases v m <;> simp

def appendSize (xs ys : M → List V) (n : M → Nat) : Atom M where
  spec m := (xs m ++ ys m).length = n m
  eval m := decide ((xs m).length + (ys m).length = n m)
  correct m := by simp

def product (x y z : M → Int) : Atom M where
  spec m := x m * y m = z m
  eval m := decide (x m * y m = z m)
  correct _ := decide_eq_true_iff

def forallIn (domain : M → List I) (body : Atom (M × I)) : Atom M where
  spec m := ∀ i ∈ domain m, body.spec (m,i)
  eval m := (domain m).all fun i => body.eval (m,i)
  correct m := by simp [body.correct]

/-- Every atom above, including nested implication and quantification, can enter
the decision and proof calculus over any explicitly complete model domain. -/
def finite (a : Atom M) (key : M → K) (rows : List M) (all : ∀ m, m ∈ rows) :
    Side M K :=
  ⟨a.spec,a.eval,a.correct,key,rows,fun m h => ⟨m,all m,h,rfl⟩⟩

/-- Unbounded integer models with a fixed difference. Each key has infinitely
many private witnesses. The row (d,0) represents the entire diagonal. -/
def diagonal (d : Int) : Side (Int × Int) Int where
  holds p := p.1 = p.2 + d
  test p := decide (p.1 - p.2 = d)
  reflect p := by simp <;> omega
  key p := p.1 - p.2
  rows := [(d,0)]
  cover p h := by exact ⟨(d,0), by simp, by simp, by dsimp; omega⟩

theorem differences (d e : Int) :
    sat (produce (diagonal d) (diagonal e)) = true ↔ d = e := by
  rw [exactDecision]
  constructor
  · rintro ⟨x,y,h,g,k⟩
    simp only [diagonal] at h g k
    omega
  · rintro rfl
    exact ⟨(d,0),(d,0),by simp [diagonal],by simp [diagonal],rfl⟩
end Profiles

namespace Profiles
def bit : Atom Bool := ⟨fun b => b = true, id, fun _ => Iff.rfl⟩
def roster : List (String × Atom Bool) := [
  ("20", implies (implies bit bit) bit),
  ("21", wrapped (fun b => if b then 255#8 else 254#8) (fun _ => 1#8) (fun _ => 0#8)),
  ("22", uf (fun _ => 4) (fun _ => 4) id (fun _ => true)),
  ("23", rational (fun _ => ⟨1,3,by decide,by decide⟩) (fun b => if b then ⟨2,5,by decide,by decide⟩ else ⟨1,4,by decide,by decide⟩)),
  ("24", interval (fun _ => -1) (fun b => if b then -1 else -2) (fun _ => 1)),
  ("25", readBack (fun _ _ => false) (fun _ => 7) (fun _ => 7) id (fun _ => true)),
  ("26", zero 8 23 (fun b => if b then 0x80000000#32 else 1#32)),
  ("27", present (fun b => if b then some 3 else none)),
  ("28", appendSize (fun b => if b then [5] else []) (fun _ => [7]) (fun _ => 2)),
  ("29", product (fun b => if b then -2 else -1) (fun _ => -3) (fun _ => 6)),
  ("30", forallIn (fun _ => [false,true])
    (uf (fun p => p.2) (fun _ => true) (fun p => p.1) (fun _ => true)))]

def fixed (b : Bool) (key : Bool → Bool) : Side Bool Bool :=
  finite ⟨fun x => x = b, fun x => x == b, by simp⟩ key [false,true] (by decide)

def trial (a : Atom Bool) (b : Bool) : Bool :=
  let l := fixed true a.eval
  let r := fixed b id
  accept l r true 6 1 b (run l r true 6 1)

def observations := roster.map fun (name,a) =>
  (name, a.eval false, a.eval true, trial a true, trial a false)

theorem expected : observations = (List.range 11).map
    (fun n => (toString (20+n), false, true, true, true)) := by decide

def controls : List (String × Bool) :=
  let l := fixed true id
  let r := fixed false id
  let ok := Result.decided 1 (Cert.model true true)
  let no := Result.decided 1 (Cert.refute [false,true])
  let reject := accept l r true 6 1 false
  [("wrong key", accept l r true 6 1 true (.decided 1 (.model true false))),
   ("invalid local", accept l l true 6 1 true (.decided 1 (.model false false))),
   ("missing", reject (.decided 1 (.refute [false]))),
   ("extra", reject (.decided 1 (.refute [false,true,true]))),
   ("wrong reason", reject (.decided 1 (.refute [false,false]))),
   ("polarity", accept l r true 6 1 true no),
   ("unsupported", reject (run l r false 6 1)),
   ("disabled replay", accept l l false 6 1 true ok),
   ("unknown", reject (run l r true 5 1)),
   ("underfunded replay", accept l r true 5 1 false no),
   ("stale", accept l l true 6 2 true ok),
   ("changed query", accept l l true 6 1 false no)]

theorem refused : controls.map Prod.snd = List.replicate 12 false := by decide

#eval observations
#eval controls
#print axioms implies
#print axioms wrapped
#print axioms uf
#print axioms rational
#print axioms interval
#print axioms readBack
#print axioms zero
#print axioms present
#print axioms appendSize
#print axioms product
#print axioms forallIn
#print axioms finite
#print axioms differences
#print axioms expected
#print axioms refused
end Profiles
