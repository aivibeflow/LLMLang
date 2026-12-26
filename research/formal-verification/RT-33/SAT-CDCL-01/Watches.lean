import CDCL
namespace Cdcl
open Sat
variable {n : Nat}

inductive Status (n : Nat) where
  | satisfied
  | conflict
  | unit (l : Lit n)
  | openClause
  deriving BEq, Repr

def scan : List (Lit n) → Status n
  | [] => .conflict
  | x::r => if isUnit (x::r) then .unit x else .openClause

def spec (c : List (Lit n)) (i : Fin n) (b : Bool) :=
  if (i,b) ∈ c then Status.satisfied else scan (c.filter fun l => l.1 != i)

structure Watches (c : List (Lit n)) where
  first : Lit n
  second : Lit n
  left : first ∈ c
  right : second ∈ c
  distinct : first ≠ second

theorem twoOpen {c : List (Lit n)} (w : Watches c) : scan c = .openClause := by
  cases c with
  | nil => exact False.elim (List.not_mem_nil w.left)
  | cons x r =>
    rw [scan]
    apply ite_eq_right
    intro h
    rw [isUnit, List.all_eq_true] at h
    have all : ∀ l ∈ x::r, l = x := fun l hl =>
      (List.mem_cons.mp hl).elim id fun hr => beq_iff_eq.mp (h l hr)
    exact w.distinct ((all _ w.left).trans (all _ w.right).symm)

inductive View (c : List (Lit n)) where
  | closed (s : Status n) (correct : scan c = s)
  | watching (w : Watches c)

def repair (c : List (Lit n)) : View c := by
  cases c with
  | nil => exact .closed .conflict rfl
  | cons x r =>
    match h : r.find? (· != x) with
    | none =>
      refine .closed (.unit x) ?_
      have all : isUnit (x::r) = true := by
        rw [isUnit,List.all_eq_true]
        intro y hy
        simpa using List.find?_eq_none.mp h y hy
      simp [scan,all]
    | some y =>
      exact .watching ⟨x,y,by simp,List.mem_cons_of_mem _ (List.mem_of_find?_eq_some h),
        by have neq := List.find?_some h; exact Ne.symm (bne_iff_ne.mp neq)⟩

def advance {c : List (Lit n)} (w : Watches c) (i : Fin n) :
    View (c.filter fun l => l.1 != i) :=
  if h : w.first.1 ≠ i ∧ w.second.1 ≠ i then
    .watching ⟨w.first,w.second,List.mem_filter.mpr ⟨w.left,bne_iff_ne.mpr h.1⟩,
      List.mem_filter.mpr ⟨w.right,bne_iff_ne.mpr h.2⟩, w.distinct⟩
  else repair _

def status {c : List (Lit n)} : View c → Status n
  | .closed s _ => s
  | .watching _ => .openClause

theorem viewSpec {c : List (Lit n)} (v : View c) : status v = scan c := by
  cases v with
  | closed _ h => exact h.symm
  | watching w => exact (twoOpen w).symm

def update {c : List (Lit n)} (w : Watches c) (i : Fin n) (b : Bool) :=
  if (i,b) ∈ c then Status.satisfied else status (advance w i)

theorem watchEquivalent {c : List (Lit n)} (w : Watches c) (i : Fin n) (b : Bool) :
    update w i b = spec c i b := by simp [update,spec,viewSpec]

theorem unitAgreement (c : List (Lit n)) :
    (∃ l, status (repair c) = .unit l) ↔ isUnit c = true := by
  rw [viewSpec]
  cases c with
  | nil => simp [scan,isUnit]
  | cons x r => rw [scan]; split <;> simp_all

#print axioms watchEquivalent
#print axioms unitAgreement
end Cdcl
