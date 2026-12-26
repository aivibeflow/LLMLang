import Profiles
open Exact Profiles

namespace Interface
variable {A B K : Type} [DecidableEq K]

/-- Missing reflected procedures or covers cannot furnish a checked decision. -/
def strict (left : Option (Side A K)) (right : Option (Side B K))
    (fuel id : Nat) (want : Bool) (out : Result A B) : Bool :=
  match left,right with
  | some l,some r => accept l r true fuel id want out
  | _,_ => false

theorem missing (left : Option (Side A K)) (right : Option (Side B K))
    (fuel id : Nat) (want : Bool) (out : Result A B)
    (h : left = none ∨ right = none) : strict left right fuel id want out = false := by
  cases left <;> cases right <;> simp_all [strict]

variable (l : Side A K) (r : Side B K)

/-- Compatibility may be specified independently of equality and the search tables.
Adequacy is needed only on locally valid models. -/
theorem transfer (compatible : A → B → Prop)
    (adequate : ∀ x y, l.holds x → r.holds y →
      (l.key x = r.key y ↔ compatible x y))
    (fuel id : Nat) (want : Bool) (h : cost l r ≤ fuel) :
    (∃ out, strict (some l) (some r) fuel id want out = true) ↔
    (want = true ↔ ∃ x y, l.holds x ∧ r.holds y ∧ compatible x y) := by
  have eq : Consistent l r ↔ ∃ x y, l.holds x ∧ r.holds y ∧ compatible x y := by
    constructor
    · rintro ⟨x,y,hx,hy,e⟩
      exact ⟨x,y,hx,hy,(adequate x y hx hy).mp e⟩
    · rintro ⟨x,y,hx,hy,e⟩
      exact ⟨x,y,hx,hy,(adequate x y hx hy).mpr e⟩
  rw [← eq]
  constructor
  · rintro ⟨out,v⟩
    exact (admission l r true fuel id want out v).2.2.2
  · intro claim
    have w := claim.trans (exactDecision l r).symm
    have e : want = sat (produce l r) := by grind
    rw [e]
    exact ⟨_, sufficient l r fuel id h⟩

theorem slots {n : Nat} {V : Type} (a b : Fin n → V) :
    List.ofFn a = List.ofFn b ↔ ∀ i, a i = b i := by
  constructor
  · intro h i
    have e := congrArg (fun xs => xs[i.val]?) h
    simpa [List.getElem?_eq_getElem, i.isLt] using e
  · intro h
    rw [funext h]

def pair (b : Bool) (key : Bool × Bool → K) : Side (Bool × Bool) K where
  holds p := p = (true,b)
  test p := decide (p = (true,b))
  reflect _ := decide_eq_true_iff
  key := key
  rows := [(true,b)]
  cover p h := ⟨p, by simp [h],h,rfl⟩

def omission :=
  (sat (produce (pair true Prod.fst) (pair false Prod.fst)),
   sat (produce (pair true id) (pair false id)))

theorem spurious : omission = (true,false) := by decide
theorem inadequate : ¬ (∀ x y, (pair true Prod.fst).holds x →
    (pair false Prod.fst).holds y → (x.1 = y.1 ↔ ∀ i : Bool,
      (if i then x.1 else x.2) = (if i then y.1 else y.2))) := by
  intro h
  have bad := (h (true,true) (true,false) rfl rfl).mp rfl false
  contradiction

def bounded (lo hi : Int) (a : Atom Int) : Side Int Int where
  holds x := lo ≤ x ∧ x ≤ hi ∧ a.spec x
  test x := decide (lo ≤ x) && (decide (x ≤ hi) && a.eval x)
  reflect x := by simp [a.correct]
  key := id
  rows := (List.range (hi-lo+1).toNat).map fun (n : Nat) => lo + (n : Int)
  cover x h := by
    refine ⟨x, List.mem_map.mpr ⟨(x-lo).toNat, List.mem_range.mpr ?_, ?_⟩,h,rfl⟩ <;> omega

def plain (lo hi : Int) := bounded lo hi ⟨fun _ => True,fun _ => true,by simp⟩

theorem overlap (a b c d : Int) :
    sat (produce (plain a b) (plain c d)) = true ↔ max a c ≤ min b d := by
  rw [exactDecision]
  simp only [Consistent, Joint, plain, bounded, id_eq]
  constructor
  · rintro ⟨x,y,hx,hy,e⟩
    omega
  · intro h
    exact ⟨max a c,max a c,⟨by omega,by omega,trivial⟩,⟨by omega,by omega,trivial⟩,rfl⟩

#eval omission
#print axioms missing
#print axioms transfer
#print axioms slots
#print axioms spurious
#print axioms inadequate
#print axioms bounded
#print axioms overlap
end Interface
