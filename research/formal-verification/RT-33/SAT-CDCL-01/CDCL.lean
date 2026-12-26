import Search

namespace Cdcl
open Sat
variable {n : Nat}
abbrev Trail (n : Nat) := List (Fin n)

def Blocks (d : DB n) (t : Trail n) :=
  ∀ m, Holds d m → ∃ i ∈ t, m i = true

-- No nonempty clause is falsified by the decisions alone.
def Safe (d : DB n) (t : Trail n) :=
  ∀ c ∈ d, c ≠ [] → (∀ l ∈ c, l.2 = true ∧ l.1 ∈ t) → False

theorem safeNil (d : DB n) : Safe d [] := by
  intro c _ ne all
  obtain ⟨x,hx⟩ := List.exists_mem_of_ne_nil c ne
  exact List.not_mem_nil ((all x hx).2)

theorem safeSub {d : DB n} {s t : Trail n} (h : Safe d t) (sub : s ⊆ t) : Safe d s :=
  fun c hc ne all => h c hc ne fun l hl => ⟨(all l hl).1, sub (all l hl).2⟩

def isUnit (c : List (Lit n)) : Bool :=
  match c with
  | [] => false
  | x::rest => rest.all (· == x)

theorem homogeneous {c : List (Lit n)} {x : Lit n}
    (ne : c ≠ []) (all : ∀ l ∈ c, l = x) : isUnit c = true := by
  cases c with
  | nil => contradiction
  | cons a r =>
    rw [isUnit, List.all_eq_true]
    intro y hy
    exact beq_iff_eq.mpr ((all y (by simp [hy])).trans (all a (by simp)).symm)

theorem unitReason {d : DB n} {i : Fin n} {s : Bool} {r : List (Lit n)}
    (h : d.find? isUnit = some ((i,s)::r)) (m : Model n) (hm : Holds d m) : m i = s := by
  obtain ⟨l,hl,e⟩ := hm _ (List.mem_of_find?_eq_some h)
  have hu := List.find?_some h
  rw [isUnit, List.all_eq_true] at hu
  have he : l = (i,s) := (List.mem_cons.mp hl).elim id (fun hr => beq_iff_eq.mp (hu l hr))
  subst l
  exact e

def Allowed (d : DB n) (i : Fin n) :=
  ∀ c ∈ d, c ≠ [] → (∀ l ∈ c, l = (i,true)) → False

theorem unitSafe {d : DB n} {i : Fin n} {s : Bool} {ds : Trail n}
    (absent : i ∉ ds) (h : Safe (residual d i s) ds) : Safe d ds := by
  intro c hc ne all
  have miss : (i,s) ∉ c := fun hit => absent (all _ hit).2
  have same : c.filter (fun l => l.1 != i) = c := by
    apply List.filter_eq_self.mpr
    intro l hl
    exact bne_iff_ne.mpr (fun eq => absent (eq ▸ (all l hl).2))
  apply h c _ ne all
  exact List.mem_map.mpr ⟨c, by simp [hc,miss], same⟩

theorem decisionSafe {d : DB n} {i : Fin n} {ds : Trail n}
    (ok : Allowed d i) (h : Safe (residual d i false) ds) : Safe d (i::ds) := by
  intro c hc ne all
  have miss : (i,false) ∉ c := by
    intro hit
    exact Bool.false_ne_true (all _ hit).1
  let r := c.filter fun l => l.1 != i
  have hr : r ∈ residual d i false := List.mem_map.mpr ⟨c, by simp [hc, miss], rfl⟩
  have nonempty : r ≠ [] := by
    intro emp
    apply ok c hc ne
    intro l hl
    have := List.filter_eq_nil_iff.mp emp l hl
    exact Prod.ext (by simpa using this) (all l hl).1
  apply h r hr nonempty
  intro l hl
  obtain ⟨mem,neq⟩ := List.mem_filter.mp hl
  exact ⟨(all l mem).1, (List.mem_cons.mp (all l mem).2).resolve_left (bne_iff_ne.mp neq)⟩

inductive Phase (d : DB n) (xs : Trail n) where
  | sat (m : Model n) (valid : Holds d m)
  | conflict (ds : Trail n) (sub : ds ⊆ xs) (unique : ds.Nodup)
      (sound : Blocks d ds) (fresh : Safe d ds)

def liftDecision {d : DB n} {xs : Trail n} (nd : xs.Nodup) (i : Fin n) (hi : i ∈ xs)
    (ok : Allowed d i) (child : Phase (residual d i false) (xs.erase i)) : Phase d xs :=
  match child with
  | .sat m h => .sat (bind m i false) ((restriction ..).mp h)
  | .conflict ds sub uniq sound fresh => by
    refine .conflict (i::ds) (List.cons_subset.mpr ⟨hi, List.Subset.trans sub List.erase_subset⟩)
      (List.nodup_cons.mpr ⟨fun h => nd.not_mem_erase (sub h), uniq⟩) ?_ (decisionSafe ok fresh)
    intro m hm
    cases he : m i with
    | true => exact ⟨i,by simp,he⟩
    | false =>
      have hp := project hm i
      rw [he] at hp
      obtain ⟨j,hj,e⟩ := sound m hp
      exact ⟨j,by simp [hj],e⟩

theorem safeTail {d : DB n} {i : Fin n} {t : Trail n}
    (h : Safe d (i::t)) : Safe (residual d i false) t := by
  intro r hr ne all
  obtain ⟨c,hc,rfl⟩ := List.mem_map.mp hr
  simp at hc
  apply h c hc.1 (by intro e; simp [e] at ne)
  rintro ⟨j,b⟩ hmem
  by_cases eq : j = i
  · subst j
    cases b with
    | false => exact False.elim (hc.2 hmem)
    | true => simp
  · have e := all (j,b) (by simp [hmem,eq])
    exact ⟨e.1,List.mem_cons_of_mem _ e.2⟩

structure Pins (d : DB n) (xs : Trail n) (t : Trail n) : Prop where
  sub : t ⊆ xs
  nd : t.Nodup
  safe : Safe d t

theorem clear (d : DB n) (xs : Trail n) : Pins d xs [] :=
  ⟨List.nil_subset _, List.nodup_nil, safeNil d⟩

theorem pinTail {d : DB n} {xs t : Trail n} {i : Fin n} (p : Pins d xs (i::t)) :
    Pins (residual d i false) (xs.erase i) t := by
  refine ⟨?_, (List.nodup_cons.mp p.nd).2, safeTail p.safe⟩
  intro j hj
  have ne : j ≠ i := fun eq => (List.nodup_cons.mp p.nd).1 (eq ▸ hj)
  exact (List.mem_erase_of_ne ne).mpr (p.sub (List.mem_cons_of_mem _ hj))

theorem pinAllowed {d : DB n} {i : Fin n} {t : Trail n} (h : Safe d (i::t)) : Allowed d i := by
  intro c hc ne all
  apply h c hc ne
  intro l hl
  simp [all l hl]

def phase (d : DB n) (xs : Trail n) (nd : xs.Nodup) (cov : Covers xs d)
    (t : Trail n) (p : Pins d xs t) : Phase d xs := by
  cases t with
  | cons i rest =>
    have hi : i ∈ xs := p.sub (by simp)
    exact liftDecision nd i hi (pinAllowed p.safe)
      (phase _ (xs.erase i) (nd.erase i) (shrink cov i false) rest (pinTail p))
  | nil =>
    if emp : [] ∈ d then
      exact .conflict [] (List.nil_subset _) List.nodup_nil
        (fun m hm => False.elim (by simpa using hm [] emp)) (safeNil d)
    else if done : d = [] then
      exact .sat (fun _ => false) (by simp [done,Holds])
    else
      match hu : d.find? isUnit with
      | some [] => exact False.elim (emp (List.mem_of_find?_eq_some hu))
      | some ((i,b)::r) =>
        have hi : i ∈ xs := cov _ (List.mem_of_find?_eq_some hu) (i,b) (by simp)
        match phase _ (xs.erase i) (nd.erase i) (shrink cov i b) [] (clear ..) with
        | .sat m h => exact .sat (bind m i b) ((restriction ..).mp h)
        | .conflict ds sub uniq sound fresh =>
          have miss : i ∉ ds := fun h => nd.not_mem_erase (sub h)
          refine .conflict ds (List.Subset.trans sub List.erase_subset) uniq ?_ (unitSafe miss fresh)
          intro m hm
          have hp := project hm i
          rw [unitReason hu m hm] at hp
          exact sound m hp
      | none =>
        match hx : xs with
        | [] =>
          apply False.elim
          obtain ⟨c,hc⟩ := List.exists_mem_of_ne_nil d done
          obtain ⟨l,hl⟩ := List.exists_mem_of_ne_nil c (by intro e; exact emp (e ▸ hc))
          have := cov c hc l hl
          simp at this
        | i::ys =>
          have hi : i ∈ i::ys := by simp
          have allowed : Allowed d i := fun c hc ne all =>
            List.find?_eq_none.mp hu c hc (homogeneous ne all)
          exact liftDecision nd i hi allowed
            (phase _ ((i::ys).erase i) (nd.erase i) (shrink cov i false) [] (clear ..))
termination_by xs.length
decreasing_by all_goals first | exact shorter hi | rw [hx]; exact shorter hi

def neg (t : Trail n) : List (Lit n) := t.map fun i => (i,false)
def pos (t : Trail n) : List (Lit n) := t.map fun i => (i,true)

theorem underNeg (d : DB n) (t : Trail n) (m : Model n) :
    Holds (underTrail d (neg t)) m ↔ Holds d m ∧ ∀ i ∈ t, m i = false := by
  rw [underTrail_spec]
  simp [neg]

theorem entailsPos {d : DB n} {t : Trail n} (h : Blocks d t) : Entails d (pos t) := by
  intro m hm
  obtain ⟨i,hi,e⟩ := h m hm
  exact ⟨(i,true), List.mem_map.mpr ⟨i,hi,rfl⟩, e⟩

def start (d : DB n) (t : Trail n) (nd : t.Nodup) (safe : Safe d t) :=
  phase d (List.finRange n) (List.nodup_finRange n) (by simp [Covers]) t
    ⟨by intro i _; simp, nd, safe⟩

-- A conflict with zero decisions is a unit refutation under the proposed cube.
def probe (d : DB n) (t : Trail n) : Option (PLift (Blocks d t)) := by
  let q := underTrail d (neg t)
  match start q [] List.nodup_nil (safeNil q) with
  | .conflict [] _ _ sound _ =>
    refine some ⟨?_⟩
    intro m hm
    apply Classical.byContradiction
    intro miss
    have hq : Holds q m := by
      apply (underNeg ..).mpr
      refine ⟨hm, ?_⟩
      intro i hi
      exact Bool.eq_false_iff.mpr fun h => miss ⟨i,hi,h⟩
    simpa using sound m hq
  | _ => exact none

-- In newest-first order discard levels between the latest decision
-- and the last one needed to reproduce the contradiction.
structure Cut (d : DB n) (i : Fin n) (rest : Trail n) where
  retained : Trail n
  suffix : retained <:+ rest
  valid : Blocks d (i::retained)

def minimize (d : DB n) (i : Fin n) (rest : Trail n) (h : Blocks d (i::rest)) :
    Cut d i rest :=
  match rest with
  | [] => ⟨[], List.suffix_refl _, h⟩
  | j::tail =>
    match probe d (i::tail) with
    | none => ⟨j::tail, List.suffix_refl _, h⟩
    | some proof =>
      let sub := minimize d i tail proof.down
      ⟨sub.retained, sub.suffix.trans (List.suffix_cons ..), sub.valid⟩

theorem retained {d : DB n} {i : Fin n} {rest : Trail n} (cut : Cut d i rest) :
    cut.retained.reverse <+: (i::rest).reverse := by
  exact (cut.suffix.trans (List.suffix_cons ..)).reverse

theorem assertingCut {d : DB n} {i : Fin n} {rest : Trail n} (cut : Cut d i rest)
    (nd : (i::rest).Nodup) :
    asserting (pos (i::cut.retained)) (neg cut.retained.reverse) = [(i,true)] := by
  have hi : i ∉ cut.retained := fun h => (List.nodup_cons.mp nd).1 (cut.suffix.subset h)
  simp [asserting,pos,neg,hi,List.filter_eq_nil_iff]

theorem newSafe {d : DB n} {i : Fin n} {rest : Trail n} (cut : Cut d i rest)
    (nd : (i::rest).Nodup) (safe : Safe d (i::rest)) :
    Safe (pos (i::cut.retained)::d) cut.retained.reverse := by
  intro c hc ne all
  rcases List.mem_cons.mp hc with rfl | old
  · have hit := (all (i,true) (by simp [pos])).2
    simp at hit
    exact (List.nodup_cons.mp nd).1 (cut.suffix.subset hit)
  · exact safeSub safe (fun _ h => List.mem_cons_of_mem _
      (cut.suffix.subset (List.mem_reverse.mp h))) _ old ne all

-- Ghost rank. Count assignments surviving all nonempty positive clauses.
-- The compiled search never needs to construct this list.
def live (m : Model n) (c : List (Lit n)) :=
  c.isEmpty || c.any fun l => !l.2 || m l.1

def pool (d : DB n) :=
  (valuations n).filter fun m => d.all (live m)

theorem survived {d : DB n} {t : Trail n} (h : Safe d t) :
    (fun i => !t.contains i) ∈ pool d := by
  refine List.mem_filter.mpr ⟨exhaustive _, List.all_eq_true.mpr ?_⟩
  intro c hc
  cases c with
  | nil => rfl
  | cons l r =>
    suffices ∀ b : Bool, b ≠ false → b = true from by
      apply this
      intro bad
      apply h (l::r) hc (by simp)
      simp only [live, Bool.or_eq_false_iff, List.any_eq_false] at bad
      intro x hx
      simpa using bad.2 x hx
    decide

theorem progress {d : DB n} {i : Fin n} {t : Trail n} (safe : Safe d (i::t)) :
    (pool (pos (i::t)::d)).length < (pool d).length := by
  have eq : pool (pos (i::t)::d) = (pool d).filter (fun m => live m (pos (i::t))) := by
    simp [pool, List.filter_filter]
  rw [eq]
  apply Nat.lt_of_not_ge
  intro bad
  have same := List.filter_sublist.eq_of_length_le bad
  have gone := survived safe
  rw [← same] at gone
  have hit := (List.mem_filter.mp gone).2
  simp [live,pos] at hit
  obtain ⟨_,h,_,nh⟩ := hit
  exact nh h

theorem backwards {d : DB n} {t : Trail n} (h : Blocks d t) : Blocks d t.reverse := by
  simpa [Blocks] using h

theorem safeReverse {d : DB n} {t : Trail n} (h : Safe d t) : Safe d t.reverse :=
  safeSub h (fun _ h => List.mem_reverse.mp h)

structure Event (n : Nat) where
  decisions : Trail n
  learned : Trail n
  retained : Trail n
  deriving Repr, BEq

def restore {d : DB n} {t : Trail n} {budget : Option Nat} (h : Blocks d t) :
    Answer (pos t::d) (tick budget) → Answer d budget
  | .sat m valid => .sat m fun c hc => valid c (List.mem_cons_of_mem _ hc)
  | .unknown limited => .unknown (capped limited)
  | .unsat refute => .unsat fun m hm => refute m (by
      intro c hc
      rcases List.mem_cons.mp hc with rfl | old
      · exact entailsPos h m hm
      · exact hm c old)

theorem cutSafe {d : DB n} {i : Fin n} {rest : Trail n} (cut : Cut d i rest)
    (safe : Safe d (i::rest)) : Safe d (i::cut.retained) :=
  safeSub safe (List.cons_subset_cons _ cut.suffix.subset)

theorem deleteLearned {d : DB n} {t : Trail n} (valid : Blocks d t) (m : Model n) :
    Holds (pos t::d) m ↔ Holds d m := by
  constructor
  · exact fun h c hc => h c (List.mem_cons_of_mem _ hc)
  · intro h c hc
    rcases List.mem_cons.mp hc with rfl | old
    · exact entailsPos valid m h
    · exact h c old

def Valid (d : DB n) (r : Bool) (e : Event n) : Prop :=
  Entails d (pos e.learned) ∧ Blocks d e.decisions ∧
  e.retained <+: e.decisions ∧
  (r = false → ∃ i, asserting (pos e.learned) (neg e.retained) = [(i,true)])

structure Result (d : DB n) (budget : Option Nat) (r : Bool) where
  answer : Answer d budget
  events : List (Event n)
  verified : ∀ e ∈ events, Valid d r e

theorem pull {d : DB n} {t : Trail n} {r : Bool} {e : Event n} (valid : Blocks d t)
    (h : Valid (pos t::d) r e) : Valid d r e :=
  ⟨fun m hm => h.1 m ((deleteLearned valid m).mpr hm),
   fun m hm => h.2.1 m ((deleteLearned valid m).mpr hm), h.2.2⟩

def loop (restart : Bool) (d : DB n) (t : Trail n) (nd : t.Nodup)
    (safe : Safe d t) (budget : Option Nat) : Result d budget restart := by
  if stop : budget = some 0 then
    exact ⟨.unknown (by simp [stop]), [], by simp⟩
  else
    match start d t nd safe with
    | .sat m h => exact ⟨.sat m h, [], by simp⟩
    | .conflict ds _ unique sound fresh =>
      have valid := backwards sound
      have free := safeReverse fresh
      have uniq : ds.reverse.Nodup := List.pairwise_reverse.mpr (unique.imp (fun h => Ne.symm h))
      match he : ds.reverse with
      | [] =>
        rw [he] at valid
        exact ⟨.unsat fun m hm => by simpa using valid m hm, [], by simp⟩
      | i::rest =>
        rw [he] at valid free uniq
        let cut := minimize d i rest valid
        let keep := if restart then [] else cut.retained.reverse
        have nd' : keep.Nodup := by
          unfold keep
          split
          · exact List.nodup_nil
          · exact ((retained cut).sublist.nodup (by rw [← he, List.reverse_reverse]; exact unique))
        have safe' : Safe (pos (i::cut.retained)::d) keep := by
          unfold keep
          split
          · exact safeNil _
          · exact newSafe cut uniq free
        let result := loop restart (pos (i::cut.retained)::d) keep nd' safe' (tick budget)
        refine ⟨restore cut.valid result.answer,
          ⟨ds, i::cut.retained, keep⟩ :: result.events, ?_⟩
        intro e mem
        rcases List.mem_cons.mp mem with rfl | prior
        · refine ⟨entailsPos cut.valid, sound, ?_, ?_⟩
          · change keep <+: ds
            unfold keep
            split
            · exact List.nil_prefix
            · simpa [← he] using retained cut
          · intro noRestart
            exact ⟨i, by simpa [keep,noRestart] using assertingCut cut uniq⟩
        · exact pull cut.valid (result.verified e prior)
termination_by (pool d).length
decreasing_by exact progress (cutSafe cut (by rw [← he]; exact free))

def run (d : DB n) (budget : Option Nat) (restart := false) :=
  loop restart d [] List.nodup_nil (safeNil d) budget

def cdcl (d : DB n) (restart := false) := expose (run d none restart).answer

theorem exactCDCL (d : DB n) (r : Bool) : Correct d (cdcl d r) := by
  unfold cdcl
  cases (run d none r).1 with
  | sat _ h => exact h
  | unsat h => exact h
  | unknown h => exact False.elim (h rfl)

theorem equivalent (d : DB n) (r : Bool) :
    (cdcl d r).isSome = true ↔ (dpll d).isSome = true := by
  rw [complete]
  have hc := exactCDCL d r
  cases e : cdcl d r with
  | some m => rw [e] at hc; exact iff_of_true rfl ⟨m,hc⟩
  | none =>
    rw [e] at hc
    exact iff_of_false (by simp) (fun ⟨m,h⟩ => hc m h)

theorem checked (d : DB n) (r : Bool) : accept d (cdcl d r) = true :=
  (checker_spec ..).mpr (exactCDCL d r)

theorem restart_equivalent (d : DB n) :
    (cdcl d true).isSome = true ↔ (cdcl d false).isSome = true :=
  (equivalent d true).trans (equivalent d false).symm

-- Replaying the retained negative decisions and asserting the learned unit
-- preserves every model at that prefix, even after skipping levels.
theorem jumpEquivalent {d : DB n} {i : Fin n} {rest : Trail n} (cut : Cut d i rest)
    (nd : (i::rest).Nodup) (m : Model n) :
    Holds (underTrail (pos (i::cut.retained)::d) ((i,true)::neg cut.retained.reverse)) m ↔
    Holds (underTrail d (neg cut.retained.reverse)) m :=
  jump (entailsPos cut.valid) (assertingCut cut nd) m

theorem traceSound (d : DB n) (b : Option Nat) (r : Bool) :
    ∀ e ∈ (run d b r).events, Valid d r e := (run d b r).verified

#print axioms traceSound
#print axioms phase
#print axioms minimize
#print axioms progress
#print axioms jumpEquivalent
#print axioms deleteLearned
#print axioms exactCDCL
#print axioms equivalent
#print axioms checked
#print axioms restart_equivalent
end Cdcl
