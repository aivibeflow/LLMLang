import Ordered

namespace LRATTrace

open LRATOrdered

abbrev Clause := Fin 27
abbrev Valuation := Fin 8
abbrev Live := List (Nat × Clause)

inductive Action where
  | add (id : Nat) (clause : Clause) (hints : List Nat)
  | erase (ids : List Nat)

/-- Encode the partial assignment that makes every literal of a clause false. -/
def negated (clause : Clause) : Clause :=
  Fin.ofNat 27 (((3 - trit clause.val 0) % 3) +
    3 * ((3 - trit clause.val 1) % 3) + 9 * ((3 - trit clause.val 2) % 3))

/-- Check equivalence between falsifying the clause and accepting its negated assignment. -/
theorem negated_exact : ∀ (clause : Clause) (valuation : Valuation),
    compatible (negated clause).val valuation.val = !satisfies clause.val valuation.val := by decide

/-- Follow the ordered hints until conflict, refusing an invalid or exhausted hint sequence. -/
def closeHints : List Clause → Clause → Bool
  | [], _ => false
  | hint :: rest, assignment =>
      let result := reference assignment.val hint.val
      if result = 27 then true
      else if h : result < 27 then closeHints rest ⟨result, h⟩ else false

/-- Conflict rules out every valuation satisfying the hints and the initial assignment. -/
theorem conflict_has_no_model (hints : List Clause) (assignment : Clause) (valuation : Valuation)
    (closed : closeHints hints assignment = true)
    (all : ∀ clause ∈ hints, satisfies clause.val valuation.val = true)
    (agrees : compatible assignment.val valuation.val = true) : False := by
  induction hints generalizing assignment with
  | nil => simp [closeHints] at closed
  | cons hint rest ih =>
    have satisfies_hint := all hint (by simp)
    have preserved := all_preserved assignment hint valuation
    simp only [preserves, agrees, satisfies_hint, Bool.true_and, ite_true] at preserved
    simp only [closeHints] at closed
    split at closed
    next result =>
      simp [result] at preserved
    next noConflict =>
      split at closed
      next nextValid =>
        have next_agrees : compatible (reference assignment.val hint.val) valuation.val = true := by
          have different : reference assignment.val hint.val ≠ 28 := by omega
          simpa [different, nextValid] using preserved
        apply ih ⟨reference assignment.val hint.val, nextValid⟩ closed _ next_agrees
        intro clause present
        exact all clause (by simp [present])
      next =>
        contradiction

/-- If ordered hints close under the negated clause, every model of the hints satisfies the clause. -/
theorem addition_sound (clause : Clause) (hints : List Clause) (valuation : Valuation)
    (closed : closeHints hints (negated clause) = true)
    (all : ∀ hint ∈ hints, satisfies hint.val valuation.val = true) :
    satisfies clause.val valuation.val = true := by
  cases h : satisfies clause.val valuation.val with
  | true => rfl
  | false =>
    have compatible_negation : compatible (negated clause).val valuation.val = true := by
      simp [negated_exact, h]
    exact (conflict_has_no_model hints (negated clause) valuation closed all compatible_negation).elim

/-- Resolve one exact active clause identifier. -/
def lookup : Live → Nat → Option Clause
  | [], _ => none
  | (id, clause) :: rest, key => if id = key then some clause else lookup rest key

/-- Resolve every requested hint before any ordered propagation runs. -/
def resolve (live : Live) : List Nat → Option (List Clause)
  | [] => some []
  | id :: rest => do
      let clause ← lookup live id
      let suffix ← resolve live rest
      pure (clause :: suffix)

/-- A model of all live entries satisfies the clause selected by any successful lookup. -/
theorem lookup_sound (live : Live) (key : Nat) (clause : Clause) (valuation : Valuation)
    (h : lookup live key = some clause)
    (all : ∀ entry ∈ live, satisfies entry.2.val valuation.val = true) :
    satisfies clause.val valuation.val = true := by
  induction live with
  | nil => simp [lookup] at h
  | cons entry rest ih =>
    rcases entry with ⟨id, value⟩
    simp only [lookup] at h
    split at h
    next =>
      cases h
      exact all (id, clause) (by simp)
    next =>
      apply ih h
      intro entry encountered
      exact all entry (by simp [encountered])

/-- A model of all live entries satisfies every clause in a resolved hint list. -/
theorem resolve_sound (live : Live) (ids : List Nat) (clauses : List Clause) (valuation : Valuation)
    (h : resolve live ids = some clauses)
    (all : ∀ entry ∈ live, satisfies entry.2.val valuation.val = true) :
    ∀ clause ∈ clauses, satisfies clause.val valuation.val = true := by
  induction ids generalizing clauses with
  | nil =>
    simp [resolve] at h
    subst clauses
    simp
  | cons id rest ih =>
    cases current : lookup live id with
    | none => simp [resolve, current] at h
    | some currentClause =>
      cases suffix : resolve live rest with
      | none => simp [resolve, current, suffix] at h
      | some next =>
        simp [resolve, current, suffix] at h
        subst clauses
        intro clause member
        rcases List.mem_cons.mp member with same | continued
        · subst clause
          exact lookup_sound live id currentClause valuation current all
        · exact ih next suffix clause continued

/-- Replay live clauses and require a valid addition of the empty clause as the final action. -/
def checkTrace : List Action → Live → Nat → Bool
  | [], _, _ => false
  | .erase ids :: rest, live, top =>
      if !ids.isEmpty && ids.eraseDups.length == ids.length && ids.all (fun id => (lookup live id).isSome) then
        checkTrace rest (live.filter fun entry => !ids.contains entry.1) top
      else false
  | .add id clause hints :: rest, live, top =>
      if id = top + 1 ∧ hints ≠ [] then
        match resolve live hints with
        | some active =>
            if closeHints active (negated clause) then
              if clause.val = 0 then rest.isEmpty else checkTrace rest ((id, clause) :: live) id
            else false
        | none => false
      else false

/-- The empty encoded clause is false for every bounded valuation. -/
theorem empty_false : ∀ valuation : Valuation, satisfies 0 valuation.val = false := by decide

/-- There is no valuation satisfying the live entries at the start of an accepted stream. -/
theorem sound (actions : List Action) (live : Live) (top : Nat) (valuation : Valuation)
    (closed : checkTrace actions live top = true)
    (all : ∀ entry ∈ live, satisfies entry.2.val valuation.val = true) : False := by
  induction actions generalizing live top with
  | nil => simp [checkTrace] at closed
  | cons head rest ih =>
    cases head with
    | erase ids =>
      simp only [checkTrace] at closed
      split at closed
      next =>
        apply ih _ _ closed
        intro entry member
        exact all entry (List.mem_filter.mp member).1
      next => contradiction
    | add id clause hints =>
      simp only [checkTrace] at closed
      split at closed
      next =>
        cases found : resolve live hints with
        | none => simp [found] at closed
        | some active =>
          simp only [found] at closed
          split at closed
          next proof =>
            have entailed := addition_sound clause active valuation proof (resolve_sound live hints active valuation found all)
            split at closed
            next empty =>
              rw [empty, empty_false] at entailed
              contradiction
            next =>
              apply ih _ _ closed
              intro entry member
              rcases List.mem_cons.mp member with rfl | prior
              · exact entailed
              · exact all entry prior
          next => contradiction
      next => contradiction

#print axioms negated_exact
#print axioms conflict_has_no_model
#print axioms addition_sound
#print axioms sound

end LRATTrace
