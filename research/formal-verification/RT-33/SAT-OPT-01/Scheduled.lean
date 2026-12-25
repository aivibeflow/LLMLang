import Watches
namespace Scheduled
open Sat Cdcl
variable {n : Nat}

-- One distinct pair or terminal classification per active row.
structure Row (n : Nat) where
  clause : List (Lit n)
  view : View clause

structure Cache (d : DB n) where
  rows : List (Row n)
  correct : rows.map Row.clause = d

def init (d : DB n) : Cache d :=
  ⟨d.map (fun c => ⟨c, repair c⟩), by simp [Function.comp_def]⟩

def revise (r : Row n) (i : Fin n) : Row n :=
  ⟨r.clause.filter (fun l => l.1 != i),
    match r.view with
    | .watching w => advance w i
    | .closed _ _ => repair _⟩

def assign {d : DB n} (q : Cache d) (i : Fin n) (b : Bool) : Cache (residual d i b) :=
  ⟨(q.rows.filter fun r => !r.clause.contains (i,b)).map (fun r => revise r i), by
    have eq := q.correct
    unfold residual
    conv => rhs; rw [← eq, List.filter_map]
    simp [Function.comp_def, revise]⟩

def dead (r : Row n) : Bool :=
  match status r.view with
  | .conflict => true
  | _ => false

def queued (r : Row n) : Bool :=
  match status r.view with
  | .unit _ => true
  | _ => false

theorem deadSpec (r : Row n) : dead r = true ↔ r.clause = [] := by
  unfold dead
  rw [viewSpec]
  cases r.clause with
  | nil => simp [scan]
  | cons l t => cases e : isUnit (l::t) <;> simp [scan,e]

theorem queuedSpec : (queued : Row n → Bool) = isUnit ∘ Row.clause := by
  funext r
  unfold queued
  rw [viewSpec]
  simp only [Function.comp_apply]
  cases r.clause with
  | nil => rfl
  | cons l t => cases e : isUnit (l::t) <;> simp [scan,e]

theorem conflictSpec {d : DB n} (q : Cache d) :
    q.rows.any dead = true ↔ [] ∈ d := by
  rw [List.any_eq_true]
  conv => rhs; rw [← q.correct, List.mem_map]
  simp only [deadSpec]

def firstUnit {d : DB n} (q : Cache d) :=
  (q.rows.find? queued).map Row.clause

theorem priority {d : DB n} (q : Cache d) :
    firstUnit q = d.find? isUnit := by
  unfold firstUnit
  rw [queuedSpec, ← List.find?_map, q.correct]

-- Replay the retained decisions, then prioritize conflict, propagation
-- and finally the leading variable of the first remaining open row.
def sweep (d : DB n) (q : Cache d) (xs : Trail n) (nd : xs.Nodup)
    (cov : Covers xs d) (t : Trail n) (p : Pins d xs t) : Phase d xs := by
  cases t with
  | cons i rest =>
    have hi : i ∈ xs := p.sub (by simp)
    exact liftDecision nd i hi (pinAllowed p.safe)
      (sweep _ (assign q i false) (xs.erase i) (nd.erase i) (shrink cov i false) rest (pinTail p))
  | nil =>
    if emp : q.rows.any dead then
      have bad := (conflictSpec q).mp emp
      exact .conflict [] (List.nil_subset _) List.nodup_nil
        (fun m hm => False.elim (by simpa using hm [] bad)) (safeNil d)
    else
      have clean : [] ∉ d := fun h => emp ((conflictSpec q).mpr h)
      match hu : firstUnit q with
      | some [] => exact False.elim (clean (List.mem_of_find?_eq_some ((priority q).symm.trans hu)))
      | some ((i,b)::r) =>
        have unit := (priority q).symm.trans hu
        have hi : i ∈ xs := cov _ (List.mem_of_find?_eq_some unit) (i,b) (by simp)
        match sweep _ (assign q i b) (xs.erase i) (nd.erase i) (shrink cov i b) [] (clear ..) with
        | .sat m h => exact .sat (bind m i b) ((restriction ..).mp h)
        | .conflict ds sub uniq sound fresh =>
          have miss : i ∉ ds := fun h => nd.not_mem_erase (sub h)
          refine .conflict ds (List.Subset.trans sub List.erase_subset) uniq ?_ (unitSafe miss fresh)
          intro m hm
          have hp := project hm i
          rw [unitReason unit m hm] at hp
          exact sound m hp
      | none =>
        have noneQueued := (priority q).symm.trans hu
        match d with
        | [] => exact .sat (fun _ => false) (by simp [Holds])
        | [] :: _ => exact False.elim (clean (by simp))
        | ((i,b)::r)::rs =>
          have hi : i ∈ xs := cov _ (List.mem_cons_self ..) (i,b) (by simp)
          have allowed : Allowed (((i,b)::r)::rs) i := fun c hc ne all =>
            List.find?_eq_none.mp noneQueued c hc (homogeneous ne all)
          exact liftDecision nd i hi allowed
            (sweep _ (assign q i false) (xs.erase i) (nd.erase i) (shrink cov i false) [] (clear ..))
termination_by xs.length
decreasing_by all_goals exact shorter hi

-- Install a new learned clause and delete every old superset.
def install (d : DB n) (t : Trail n) :=
  pos t :: d.filter fun c => !(pos t).all (fun x => c.contains x)

theorem keptOrSubsumed {d : DB n} {t : Trail n} {c : List (Lit n)}
    (hc : c ∈ d) : c ∈ install d t ∨ pos t ⊆ c := by
  by_cases h : (pos t).all (fun x => c.contains x) = true
  · exact .inr fun x hx => by simpa using List.all_eq_true.mp h x hx
  · exact .inl (List.mem_cons_of_mem _ (List.mem_filter.mpr ⟨hc,by simp only [Bool.not_eq_true']; exact Bool.eq_false_iff.mpr h⟩))

theorem subsetInstall (d : DB n) (t : Trail n) : install d t ⊆ pos t::d := by
  intro c h
  rcases List.mem_cons.mp h with rfl | old
  · simp
  · exact List.mem_cons_of_mem _ (List.mem_filter.mp old).1

theorem models (d : DB n) (t : Trail n) (m : Model n) :
    Holds (install d t) m ↔ Holds (pos t::d) m := by
  constructor
  · intro h c hc
    rcases List.mem_cons.mp hc with rfl | old
    · exact h _ (List.mem_cons_self ..)
    rcases keptOrSubsumed (t := t) old with kept | sub
    · exact h _ kept
    obtain ⟨l,hl,sat⟩ := h (pos t) (List.mem_cons_self ..)
    exact ⟨l,sub hl,sat⟩
  · exact fun h c hc => h c (subsetInstall d t hc)

theorem poolPreserved (d : DB n) (i : Fin n) (t : Trail n) :
    pool (install d (i::t)) = pool (pos (i::t)::d) := by
  unfold pool
  apply List.filter_congr
  intro m _
  apply Bool.eq_iff_iff.mpr
  rw [List.all_eq_true, List.all_eq_true]
  constructor
  · intro h c hc
    rcases List.mem_cons.mp hc with rfl | old
    · exact h _ (List.mem_cons_self ..)
    rcases keptOrSubsumed (t := i::t) old with kept | sub
    · exact h _ kept
    have good := h (pos (i::t)) (List.mem_cons_self ..)
    rw [live, Bool.or_eq_true, List.any_eq_true] at good ⊢
    rcases good with emp | ⟨l,hl,e⟩
    · simp [pos] at emp
    · exact .inr ⟨l,sub hl,e⟩
  · exact fun h c hc => h c (subsetInstall d _ hc)

theorem descent {d : DB n} {i : Fin n} {t : Trail n} (safe : Safe d (i::t)) :
    (pool (install d (i::t))).length < (pool d).length := by
  rw [poolPreserved]
  exact progress safe

def weaken {d : DB n} {t : Trail n} {b : Option Nat} :
    Answer (install d t) b → Answer (pos t::d) b
  | .sat m h => .sat m ((models ..).mp h)
  | .unsat h => .unsat fun m hm => h m ((models ..).mpr hm)
  | .unknown h => .unknown h

theorem carry {d : DB n} {t : Trail n} {r : Bool} {e : Event n}
    (h : Valid (install d t) r e) : Valid (pos t::d) r e :=
  ⟨fun m hm => h.1 m ((models ..).mpr hm),
   fun m hm => h.2.1 m ((models ..).mpr hm), h.2.2⟩

def scheduled (d : DB n) (t : Trail n) (nd : t.Nodup) (safe : Safe d t) :=
  sweep d (init d) (List.finRange n) (List.nodup_finRange n) (by simp [Covers]) t
    ⟨by intro i _; simp, nd, safe⟩

def optimize (d : DB n) (t : Trail n) (nd : t.Nodup)
    (safe : Safe d t) (budget : Option Nat) : Result d budget false := by
  if stop : budget = some 0 then
    exact ⟨.unknown (by simp [stop]), [], by simp⟩
  else
    match scheduled d t nd safe with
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
        let keep := cut.retained.reverse
        have nd' : keep.Nodup :=
          (retained cut).sublist.nodup (by rw [← he,List.reverse_reverse]; exact unique)
        have safe' : Safe (install d (i::cut.retained)) keep :=
          fun c hc => newSafe cut uniq free c (subsetInstall d _ hc)
        let result := optimize _ keep nd' safe' (tick budget)
        refine ⟨restore cut.valid (weaken result.answer),
          ⟨ds, i::cut.retained, keep⟩ :: result.events, ?_⟩
        intro e mem
        rcases List.mem_cons.mp mem with rfl | prior
        · exact ⟨entailsPos cut.valid, sound, by
            change keep <+: ds
            simpa [← he] using retained cut, fun _ => ⟨i, assertingCut cut uniq⟩⟩
        · exact pull cut.valid (carry (result.verified e prior))
termination_by (pool d).length
decreasing_by exact descent (cutSafe cut (by rw [← he]; exact free))

def solveFast (d : DB n) (budget : Option Nat) :=
  optimize d [] List.nodup_nil (safeNil d) budget

def fast (d : DB n) := expose (solveFast d none).answer

theorem exactFast (d : DB n) : Correct d (fast d) := by
  unfold fast
  cases (solveFast d none).answer with
  | sat m h => exact h
  | unsat h => exact h
  | unknown h => exact False.elim (h rfl)

theorem dpllAgreement (d : DB n) :
    (fast d).isSome = true ↔ (dpll d).isSome = true := by
  rw [complete]
  have h := exactFast d
  cases e : fast d with
  | some m => rw [e] at h; exact iff_of_true rfl ⟨m,h⟩
  | none =>
    rw [e] at h
    exact iff_of_false (by simp) (fun ⟨m,hm⟩ => h m hm)

theorem cdclAgreement (d : DB n) (restart : Bool) :
    (fast d).isSome = true ↔ (cdcl d restart).isSome = true :=
  (dpllAgreement d).trans (equivalent d restart).symm

theorem acceptedFast (d : DB n) : accept d (fast d) = true :=
  (checker_spec ..).mpr (exactFast d)

theorem certifiedEvents (d : DB n) (b : Option Nat) :
    ∀ e ∈ (solveFast d b).events, Valid d false e :=
  (solveFast d b).verified

#print axioms assign
#print axioms priority
#print axioms conflictSpec
#print axioms sweep
#print axioms models
#print axioms poolPreserved
#print axioms descent
#print axioms exactFast
#print axioms dpllAgreement
#print axioms cdclAgreement
#print axioms acceptedFast
#print axioms certifiedEvents
end Scheduled
