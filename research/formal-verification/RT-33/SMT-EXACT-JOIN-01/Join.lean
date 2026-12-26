import Std

namespace Exact

/-- A finite *projection* cover. Models themselves may be infinite in number. -/
structure Side (M K : Type) where
  holds : M → Prop
  test : M → Bool
  reflect : ∀ m, test m = true ↔ holds m
  key : M → K
  rows : List M
  cover : ∀ m, holds m → ∃ n ∈ rows, holds n ∧ key n = key m

variable {A B K : Type} (l : Side A K) (r : Side B K)

def Joint (x : A) (y : B) := l.holds x ∧ r.holds y ∧ l.key x = r.key y
def Consistent := ∃ x y, Joint l r x y

/-- Independent specification by a common interpretation. -/
theorem glue : Consistent l r ↔
    ∃ k, (∃ x, l.holds x ∧ l.key x = k) ∧ (∃ y, r.holds y ∧ r.key y = k) := by
  constructor
  · rintro ⟨x,y,hx,hy,e⟩
    exact ⟨_, ⟨x,hx,e⟩, y,hy,rfl⟩
  · rintro ⟨_,⟨x,hx,ex⟩,y,hy,ey⟩
    exact ⟨x,y,hx,hy,ex.trans ey.symm⟩

theorem covered : Consistent l r ↔ ∃ x ∈ l.rows, ∃ y ∈ r.rows, Joint l r x y := by
  constructor
  · rintro ⟨x,y,hx,hy,e⟩
    obtain ⟨a,ma,ha,ea⟩ := l.cover x hx
    obtain ⟨b,mb,hb,eb⟩ := r.cover y hy
    exact ⟨a,ma,b,mb,ha,hb,ea.trans (e.trans eb.symm)⟩
  · rintro ⟨x,_,y,_,h⟩
    exact ⟨x,y,h⟩

variable [DecidableEq K]

def search :=
  (l.rows.flatMap fun x => r.rows.map fun y => (x,y)).find? fun p =>
    l.test p.1 && r.test p.2 && decide (l.key p.1 = r.key p.2)

theorem witness {p} (h : search l r = some p) : Joint l r p.1 p.2 := by
  unfold search at h
  have t := List.find?_some h
  simp only [Bool.and_eq_true, l.reflect, r.reflect, decide_eq_true_eq] at t
  exact ⟨t.1.1,t.1.2,t.2⟩

theorem exhausted : search l r = none ↔ ¬ Consistent l r := by
  rw [covered, search, List.find?_eq_none]
  constructor
  · rintro h ⟨x,mx,y,my,hx,hy,e⟩
    apply h (x,y) (List.mem_flatMap.mpr ⟨x,mx,List.mem_map.mpr ⟨y,my,rfl⟩⟩)
    simp [l.reflect,r.reflect,hx,hy,e]
  · intro h p mp pass
    obtain ⟨x,mx,t⟩ := List.mem_flatMap.mp mp
    obtain ⟨y,my,rfl⟩ := List.mem_map.mp t
    simp only [Bool.and_eq_true,l.reflect,r.reflect,decide_eq_true_eq] at pass
    exact h ⟨x,mx,y,my,pass.1.1,pass.1.2,pass.2⟩

/-- false cites local failure. true cites a live row with no right match. -/
def replay : List A → List Bool → Bool
  | [], [] => true
  | x::xs, b::bs =>
    (if b then l.test x && r.rows.all (fun y => !r.test y || decide (r.key y ≠ l.key x))
     else !l.test x) && replay xs bs
  | _, _ => false

theorem exclusions (xs : List A) (bs : List Bool) :
    replay l r xs bs = true ↔
    bs = xs.map l.test ∧ ∀ x ∈ xs, ∀ y ∈ r.rows, ¬ Joint l r x y := by
  induction xs generalizing bs with
  | nil => cases bs <;> simp [replay]
  | cons x xs ih =>
    cases bs with
    | nil => simp [replay]
    | cons b bs =>
      cases b <;> cases hx : l.test x <;>
        simp [replay, ih, Joint, ← l.reflect, ← r.reflect, hx] <;> grind

inductive Cert (A B : Type) where
  | model (x : A) (y : B)
  | refute (bits : List Bool)

def check : Cert A B → Bool
  | .model x y => decide (r.key y = l.key x) && (l.test x && r.test y)
  | .refute bs => replay l r l.rows bs

theorem modelRule (x : A) (y : B) :
    check l r (.model x y) = true ↔ Joint l r x y := by
  simp [check, Joint, l.reflect, r.reflect] <;> grind

theorem proofRule (bs : List Bool) :
    check l r (.refute bs) = true ↔ bs = l.rows.map l.test ∧ ¬ Consistent l r := by
  simp [check, exclusions, covered]

def produce : Cert A B :=
  match search l r with
  | some p => .model p.1 p.2
  | none => .refute (l.rows.map l.test)

theorem complete : check l r (produce l r) = true := by
  unfold produce
  split
  · exact (modelRule ..).mpr (witness l r ‹_›)
  · exact (proofRule ..).mpr ⟨rfl,(exhausted l r).mp ‹_›⟩

end Exact

namespace Exact
variable {A B K : Type} [DecidableEq K] (l : Side A K) (r : Side B K)

/-- Retain the common key for further joins. No new shared values may be hidden. -/
def merge : Side (A × B) K where
  holds p := Joint l r p.1 p.2
  test p := check l r (.model p.1 p.2)
  reflect _ := modelRule ..
  key p := l.key p.1
  rows := l.rows.flatMap fun x => r.rows.map fun y => (x,y)
  cover p hp := by
    obtain ⟨a,ma,ha,ea⟩ := l.cover p.1 hp.1
    obtain ⟨b,mb,hb,eb⟩ := r.cover p.2 hp.2.1
    exact ⟨(a,b), List.mem_flatMap.mpr ⟨a,ma,List.mem_map.mpr ⟨b,mb,rfl⟩⟩,
      ⟨ha,hb,ea.trans (hp.2.2.trans eb.symm)⟩,ea⟩

def sat : Cert A B → Bool
  | .model .. => true
  | .refute .. => false

theorem sound {c} (h : check l r c = true) : sat c = true ↔ Consistent l r := by
  cases c with
  | model x y => exact ⟨fun _ => ⟨x,y,(modelRule ..).mp h⟩, fun _ => rfl⟩
  | refute bs => simp [sat, ((proofRule ..).mp h).2]

theorem exactDecision : sat (produce l r) = true ↔ Consistent l r :=
  sound l r (complete l r)

inductive Result (A B : Type) where
  | unsupported
  | unknown
  | decided (subject : Nat) (c : Cert A B)

/-- Units are one left scan plus every candidate pair. -/
def cost := l.rows.length * (r.rows.length + 1)

def run (enabled : Bool) (fuel id : Nat) : Result A B :=
  if !enabled then .unsupported
  else if fuel < cost l r then .unknown
  else .decided id (produce l r)

/-- The caller supplies the actual sides, expected identity and required polarity. -/
def accept (enabled : Bool) (fuel id : Nat) (wantSat : Bool) : Result A B → Bool
  | .decided tag c => enabled && decide (cost l r ≤ fuel) && decide (tag = id) &&
    (sat c == wantSat) && check l r c
  | _ => false

theorem admission (enabled : Bool) (fuel id : Nat) (want : Bool) (out : Result A B)
    (h : accept l r enabled fuel id want out = true) :
    enabled = true ∧ cost l r ≤ fuel ∧
    (∃ c, out = .decided id c ∧ check l r c = true) ∧
    (want = true ↔ Consistent l r) := by
  cases out with
  | unsupported | unknown => simp [accept] at h
  | decided tag c =>
    simp only [accept,Bool.and_eq_true,decide_eq_true_eq,beq_iff_eq] at h
    rcases h with ⟨⟨⟨⟨en,b⟩,rfl⟩,rfl⟩,v⟩
    exact ⟨en,b,⟨c,rfl,v⟩,sound l r v⟩

theorem refusal (enabled : Bool) (fuel id : Nat) (want : Bool) (out : Result A B)
    (h : enabled = false ∨ fuel < cost l r ∨ out = .unsupported ∨ out = .unknown) :
    accept l r enabled fuel id want out = false := by
  apply Bool.eq_false_iff.mpr
  intro bad
  obtain ⟨en,b,⟨c,e,_⟩,_⟩ := admission l r enabled fuel id want out
    bad
  grind

theorem sufficient (fuel id : Nat) (h : cost l r ≤ fuel) :
    accept l r true fuel id (sat (produce l r)) (run l r true fuel id) = true := by
  simp [run, Nat.not_lt.mpr h, accept, h, complete]

#print axioms glue
#print axioms covered
#print axioms merge
#print axioms modelRule
#print axioms proofRule
#print axioms exactDecision
#print axioms admission
#print axioms refusal
#print axioms sufficient
end Exact
