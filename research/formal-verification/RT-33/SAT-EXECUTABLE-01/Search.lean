import Std

namespace Sat
abbrev Lit (n : Nat) := Fin n × Bool
abbrev DB (n : Nat) := List (List (Lit n))
abbrev Model (n : Nat) := Fin n → Bool
variable {n : Nat}

def Holds (d : DB n) (m : Model n) : Prop :=
  ∀ c ∈ d, ∃ l ∈ c, m l.1 = l.2

def bind (m : Model n) (i : Fin n) (b : Bool) : Model n :=
  fun j => if j = i then b else m j

def residual (d : DB n) (i : Fin n) (b : Bool) : DB n :=
  (d.filter fun c => !c.contains (i,b)).map fun c => c.filter fun l => l.1 != i

theorem restriction (d : DB n) (m : Model n) (i : Fin n) (b : Bool) :
    Holds (residual d i b) m ↔ Holds d (bind m i b) := by
  constructor
  · intro h c hc
    by_cases hit : (i,b) ∈ c
    · exact ⟨(i,b), hit, by simp [bind]⟩
    have hc' : (c.filter fun l => l.1 != i) ∈ residual d i b :=
      List.mem_map.mpr ⟨c, by simp [hc, hit], rfl⟩
    obtain ⟨l, hl, e⟩ := h _ hc'
    simp only [List.mem_filter, bne_iff_ne] at hl
    exact ⟨l, hl.1, by simp [bind, hl.2, e]⟩
  · intro h c hc
    obtain ⟨row, hr, rfl⟩ := List.mem_map.mp hc
    simp at hr
    obtain ⟨⟨j,s⟩, hj, e⟩ := h row hr.1
    by_cases he : j = i
    · simp [bind, he] at e
      exact False.elim (hr.2 (by simpa [he, e] using hj))
    exact ⟨(j,s), by simp [hj, he], by simpa [bind, he] using e⟩

theorem project {d : DB n} {m : Model n} (h : Holds d m) (i : Fin n) :
    Holds (residual d i (m i)) m := by
  rw [restriction, show bind m i (m i) = m by
    funext j
    by_cases he : j = i <;> simp [bind, he]]
  exact h

def Covers (xs : List (Fin n)) (d : DB n) : Prop :=
  ∀ c ∈ d, ∀ l ∈ c, l.1 ∈ xs

theorem shrink {xs : List (Fin n)} {d : DB n} (h : Covers xs d) (i : Fin n) (b : Bool) :
    Covers (xs.erase i) (residual d i b) := by
  intro c hc l hl
  obtain ⟨row, hr, rfl⟩ := List.mem_map.mp hc
  simp at hl hr
  exact (List.mem_erase_of_ne hl.2).mpr (h row hr.1 l hl.1)

theorem shorter {xs : List (Fin n)} {i : Fin n} (h : i ∈ xs) :
    (xs.erase i).length < xs.length := by
  rw [List.length_erase_of_mem h]
  have := List.length_pos_of_mem h
  omega

inductive Answer (d : DB n) (budget : Option Nat) where
  | sat (m : Model n) (valid : Holds d m)
  | unsat (refute : ∀ m, ¬ Holds d m)
  | unknown (capped : budget ≠ none)

def tick (budget : Option Nat) := budget.map Nat.pred

theorem capped {b : Option Nat} (h : tick b ≠ none) : b ≠ none := by
  rintro rfl
  exact h rfl

theorem forced {d : DB n} {m : Model n} {i : Fin n} {b : Bool}
    (unit : [(i,b)] ∈ d) (hm : Holds d m) : m i = b := by
  simpa using hm _ unit

-- Failure of the false branch entails the positive unit in the parent scope.
theorem learnUnit {d : DB n} {i : Fin n}
    (conflict : ∀ m, ¬ Holds (residual d i false) m) :
    ∀ m, Holds d m → m i = true := by
  intro m hm
  have hp := project hm i
  cases h : m i with
  | false => rw [h] at hp; exact False.elim (conflict m hp)
  | true => rfl

def propagate {d : DB n} {budget : Option Nat} (i : Fin n) (b : Bool)
    (reason : ∀ m, Holds d m → m i = b)
    (child : Answer (residual d i b) (tick budget)) : Answer d budget :=
  match child with
  | .sat m h => .sat (bind m i b) ((restriction ..).mp h)
  | .unknown h => .unknown (capped h)
  | .unsat h => .unsat fun m hm => h m (by rw [← reason m hm]; exact project hm i)

def search (d : DB n) (xs : List (Fin n)) (cover : Covers xs d)
    (budget : Option Nat) : Answer d budget := by
  if stop : budget = some 0 then
    exact .unknown (by simp [stop])
  else if empty : [] ∈ d then
    exact .unsat fun m hm => by simpa using hm [] empty
  else
    match hu : d.find? (fun c => c.length == 1) with
    | some [(i,b)] =>
      have unit := List.mem_of_find?_eq_some hu
      have hi : i ∈ xs := cover _ unit (i,b) (by simp)
      exact propagate i b (fun _ hm => forced unit hm)
        (search _ (xs.erase i) (shrink cover i b) (tick budget))
    | _ =>
      match hd : d with
      | [] => exact .sat (fun _ => false) (by simp [Holds])
      | [] :: _ => exact False.elim (empty (by simp [hd]))
      | ((i,s) :: c) :: rest =>
        rw [hd] at cover
        have hi : i ∈ xs := cover _ (by exact List.mem_cons_self ..) (i,s) (by simp)
        match search _ (xs.erase i) (shrink cover i false) (tick budget) with
        | .sat m h => exact .sat (bind m i false) ((restriction ..).mp h)
        | .unknown h => exact .unknown (capped h)
        | .unsat h =>
          exact propagate i true (learnUnit h)
            (search _ (xs.erase i) (shrink cover i true) (tick budget))
termination_by xs.length
decreasing_by all_goals exact shorter hi

def solve (d : DB n) (budget : Option Nat := none) : Answer d budget :=
  search d (List.finRange n) (by simp [Covers]) budget

-- This is the uncapped data path also used by main.
def expose {d : DB n} : Answer d none → Option (Model n)
  | .sat m _ => some m
  | .unsat _ => none
  | .unknown h => False.elim (h rfl)

def dpll (d : DB n) := expose (solve d none)

def Correct (d : DB n) : Option (Model n) → Prop
  | some m => Holds d m
  | none => ∀ m, ¬ Holds d m

theorem exactDPLL (d : DB n) : Correct d (dpll d) := by
  unfold dpll
  cases solve d none with
  | sat _ h => exact h
  | unsat h => exact h
  | unknown h => exact False.elim (h rfl)

theorem complete (d : DB n) : (dpll d).isSome = true ↔ ∃ m, Holds d m := by
  have hc := exactDPLL d
  cases e : dpll d with
  | some m => rw [e] at hc; exact iff_of_true rfl ⟨m, hc⟩
  | none =>
    rw [e] at hc
    exact iff_of_false (by simp) (fun ⟨m,h⟩ => hc m h)

-- Independent checker never calls search, residual, bind or propagation.
def valuations : (k : Nat) → List (Model k)
  | 0 => [Fin.elim0]
  | k+1 => [false,true].flatMap fun b =>
      (valuations k).map fun tail => Fin.cases b tail

theorem exhaustive (m : Model n) : m ∈ valuations n := by
  induction n with
  | zero =>
    have h : m = Fin.elim0 := by funext i; exact Fin.elim0 i
    simp [valuations, h]
  | succ k ih =>
    rw [valuations]
    refine List.mem_flatMap.mpr ⟨m 0, by cases m 0 <;> simp, ?_⟩
    refine List.mem_map.mpr ⟨fun i => m i.succ, ih _, ?_⟩
    funext i
    refine Fin.cases ?_ (fun j => ?_) i <;> simp

def evalCNF (d : DB n) (m : Model n) : Bool :=
  d.all fun c => c.any fun l => m l.1 == l.2

theorem eval_spec (d : DB n) (m : Model n) : evalCNF d m = true ↔ Holds d m := by
  simp [evalCNF, Holds]

def accept (d : DB n) : Option (Model n) → Bool
  | some m => evalCNF d m
  | none => (valuations n).all fun m => !evalCNF d m

theorem checker_spec (d : DB n) (answer : Option (Model n)) :
    accept d answer = true ↔ Correct d answer := by
  cases answer with
  | some m => exact eval_spec d m
  | none =>
    simp only [accept, Correct, List.all_eq_true, Bool.not_eq_true']
    constructor
    · intro h m hm
      have := h m (exhaustive m)
      rw [(eval_spec ..).mpr hm] at this
      contradiction
    · intro h m _
      exact Bool.eq_false_iff.mpr (fun e => h m ((eval_spec ..).mp e))

theorem accepted (d : DB n) : accept d (dpll d) = true :=
  (checker_spec ..).mpr (exactDPLL d)

-- A checked resolution chain over the actual clause lists.
def Entails (d : DB n) (c : List (Lit n)) :=
  ∀ m, Holds d m → ∃ l ∈ c, m l.1 = l.2

def resolve (a b : List (Lit n)) (p : Lit n) :=
  a.filter (· != p) ++ b.filter (· != (p.1, !p.2))

theorem resolution {d : DB n} {a b : List (Lit n)} (p : Lit n)
    (ha : Entails d a) (hb : Entails d b) : Entails d (resolve a b p) := by
  intro m hm
  obtain ⟨l, hl, el⟩ := ha _ hm
  obtain ⟨r, hr, er⟩ := hb _ hm
  by_cases lp : l = p
  · subst l
    by_cases rp : r = (p.1, !p.2)
    · subst r
      simp [el] at er
    · exact ⟨r, List.mem_append_right _ (by simp [hr, rp]), er⟩
  · exact ⟨l, List.mem_append_left _ (by simp [hl, lp]), el⟩

-- Each hint identifies the pivot sign in the accumulator and a reason index.
def analyze (d : DB n) (a : List (Lit n)) : List (Lit n × Nat) → Option (List (Lit n))
  | [] => some a
  | (p,k)::steps => do
    let reason ← d[k]?
    if a.contains p && reason.contains (p.1, !p.2) then
      analyze d (resolve a reason p) steps
    else none

theorem chain {d : DB n} {steps : List (Lit n × Nat)} {a c : List (Lit n)}
    (ha : Entails d a) (ok : analyze d a steps = some c) : Entails d c := by
  induction steps generalizing a with
  | nil => simp [analyze] at ok; exact ok ▸ ha
  | cons pair steps ih =>
    obtain ⟨p,k⟩ := pair
    cases h : d[k]? with
    | none => simp [analyze, h] at ok
    | some row =>
      have member := List.mem_of_getElem? h
      simp [analyze, h] at ok
      exact ih (resolution p ha (fun m hm => hm row member)) ok.2

def learn (d : DB n) (start : Nat) (steps : List (Lit n × Nat)) := do
  let a ← d[start]?
  analyze d a steps

theorem justified {d : DB n} {k : Nat} {steps : List (Lit n × Nat)} {c : List (Lit n)}
    (ok : learn d k steps = some c) : Entails d c := by
  cases h : d[k]? with
  | none => simp [learn, h] at ok
  | some row =>
    simp [learn, h] at ok
    exact chain (fun m hm => hm row (List.mem_of_getElem? h)) ok

-- Executable retained trail and asserting-clause check.
def underTrail (d : DB n) (trail : List (Lit n)) := trail.map (fun l => [l]) ++ d

theorem underTrail_spec (d : DB n) (t : List (Lit n)) (m : Model n) :
    Holds (underTrail d t) m ↔ Holds d m ∧ ∀ l ∈ t, m l.1 = l.2 := by
  constructor
  · intro h
    refine ⟨fun c hc => h c (List.mem_append_right _ hc), ?_⟩
    intro l hl
    have := h [l] (List.mem_append_left _ (List.mem_map.mpr ⟨l, hl, rfl⟩))
    simpa using this
  · rintro ⟨hd,ht⟩ c hc
    rcases List.mem_append.mp hc with left | right
    · obtain ⟨l, hl, rfl⟩ := List.mem_map.mp left
      exact ⟨l, by simp, ht l hl⟩
    · exact hd c right

def asserting (c t : List (Lit n)) :=
  c.filter fun l => !t.contains (l.1, !l.2)

theorem jump {d : DB n} {c t : List (Lit n)} {p : Lit n}
    (valid : Entails d c) (unit : asserting c t = [p]) (m : Model n) :
    Holds (underTrail (c::d) (p::t)) m ↔ Holds (underTrail d t) m := by
  rw [underTrail_spec, underTrail_spec]
  constructor
  · rintro ⟨hd, ht⟩
    exact ⟨fun r hr => hd r (by simp [hr]), fun l hl => ht l (by simp [hl])⟩
  · rintro ⟨hd, ht⟩
    obtain ⟨l, hl, e⟩ := valid m hd
    have keep : (l.1, !l.2) ∉ t := by
      intro h
      have := ht _ h
      simp [e] at this
    have hp : l ∈ asserting c t := by simp [asserting, hl, keep]
    rw [unit, List.mem_singleton] at hp
    subst l
    exact ⟨by simpa [Holds] using And.intro (valid m hd) hd, by simp only [List.forall_mem_cons]; exact ⟨e,ht⟩⟩

structure JumpResult (d : DB n) (keep drop : List (Lit n)) where
  next : DB n
  conflict : ∀ m, ¬ Holds (underTrail d (keep ++ drop)) m
  equivalent : ∀ m, Holds next m ↔ Holds (underTrail d keep) m

-- The caller proposes a retained prefix and a resolution chain. The new
-- asserting literal is computed here. Invalid hints return no transition.
def backjump (d : DB n) (keep drop : List (Lit n)) (k : Nat)
    (steps : List (Lit n × Nat)) : Option (JumpResult d keep drop) := by
  match ok : learn d k steps with
  | none => exact none
  | some c =>
    have valid : Entails d c.eraseDups := by
      intro m hm
      obtain ⟨l,hl,e⟩ := justified ok m hm
      exact ⟨l,List.mem_eraseDups.mpr hl,e⟩
    match unit : asserting c.eraseDups keep with
    | [p] =>
      if bad : (p.1, !p.2) ∈ drop then
        refine some ⟨underTrail (c.eraseDups::d) (p::keep), ?_, jump valid unit⟩
        intro m h
        obtain ⟨hd, ht⟩ := (underTrail_spec ..).mp h
        have parent := (underTrail_spec d keep m).mpr
          ⟨hd, fun l hl => ht l (List.mem_append_left _ hl)⟩
        have child := (jump valid unit m).mpr parent
        have pos := ((underTrail_spec ..).mp child).2 p (by simp)
        have neg := ht _ (List.mem_append_right _ bad)
        simp [pos] at neg
      else exact none
    | _ => exact none

theorem afterJump {d : DB n} {keep drop : List (Lit n)} (j : JumpResult d keep drop) :
    Correct (underTrail d keep) (dpll j.next) := by
  have h := exactDPLL j.next
  cases e : dpll j.next with
  | some m => rw [e] at h; exact (j.equivalent m).mp h
  | none =>
    rw [e] at h
    exact fun m hm => h m ((j.equivalent m).mpr hm)

theorem sameVerdict {d : DB n} {keep drop : List (Lit n)} (j : JumpResult d keep drop) :
    (dpll j.next).isSome = true ↔ (dpll (underTrail d keep)).isSome = true := by
  rw [complete, complete]
  exact exists_congr j.equivalent

#print axioms exactDPLL
#print axioms complete
#print axioms accepted
#print axioms checker_spec
#print axioms backjump
#print axioms afterJump
#print axioms sameVerdict

abbrev Hints (n : Nat) := List (Nat × List (Lit n × Nat))

-- Index zero names the newest lemma after each addition.
def extendDB (d : DB n) : Hints n → Option (DB n)
  | [] => some d
  | (k,steps)::more => do
    let clause ← learn d k steps
    extendDB (clause.eraseDups::d) more

theorem preserves {d result : DB n} {hints : Hints n}
    (ok : extendDB d hints = some result) (m : Model n) :
    Holds result m ↔ Holds d m := by
  induction hints generalizing d with
  | nil => simp [extendDB] at ok; subst d; rfl
  | cons pair more ih =>
    obtain ⟨k,steps⟩ := pair
    cases h : learn d k steps with
    | none => simp [extendDB, h] at ok
    | some c =>
      simp [extendDB, h] at ok
      rw [ih ok]
      constructor
      · exact fun h' row hr => h' row (by simp [hr])
      · intro hd row hr
        rcases List.mem_cons.mp hr with rfl | old
        · obtain ⟨l,hl,e⟩ := justified h m hd
          exact ⟨l,List.mem_eraseDups.mpr hl,e⟩
        · exact hd row old

def refutes (d : DB n) (hints : Hints n) : Bool :=
  match extendDB d hints with
  | none => false
  | some result => result.contains []

theorem refutation {d : DB n} {hints : Hints n} (valid : refutes d hints = true) :
    ∀ m, ¬ Holds d m := by
  intro m hm
  cases h : extendDB d hints with
  | none => simp [refutes,h] at valid
  | some result =>
    simp [refutes,h] at valid
    have := (preserves h m).mpr hm [] valid
    simp at this

#print axioms preserves
#print axioms refutation
end Sat
