import Scheduled
open Sat Cdcl Scheduled
namespace Certificate
variable {n : Nat}

-- Export only decision lemmas. An empty terminal row asserts UNSAT.
def stream (events : List (Event n)) (answer : Option (Model n)) : List (Trail n) :=
  events.map Event.learned ++ if answer.isSome then [] else [[]]

-- The checker receives the original query and the detached result. For
-- each row it checks that falsifying the entire row gives no valuation.
def validate (d : DB n) (rows : List (Trail n)) (answer : Option (Model n)) :=
  (rows.all fun t => accept (underTrail d (neg t)) none) &&
  match answer with
  | some m => evalCNF d m
  | none => rows.getLast? == some []

theorem sound {d : DB n} {rows : List (Trail n)} {answer : Option (Model n)}
    (h : validate d rows answer = true) : Correct d answer := by
  rw [validate.eq_def, Bool.and_eq_true, List.all_eq_true] at h
  cases answer with
  | some m => exact (eval_spec ..).mp h.2
  | none =>
    have last : rows.getLast? = some [] := beq_iff_eq.mp h.2
    have valid := h.1 _ (List.mem_of_getLast? last)
    simpa [underTrail, neg] using (checker_spec ..).mp valid

theorem accepted {d : DB n} {events : List (Event n)} {answer : Option (Model n)}
    (hs : ∀ e ∈ events, Valid d false e) (ha : Correct d answer) :
    validate d (stream events answer) answer = true := by
  rw [validate.eq_def, Bool.and_eq_true, List.all_eq_true]
  constructor
  · intro t ht
    rcases List.mem_append.mp ht with row | terminal
    · obtain ⟨e,he,rfl⟩ := List.mem_map.mp row
      apply (checker_spec ..).mpr
      intro m hm
      obtain ⟨hd, no⟩ := (underNeg ..).mp hm
      obtain ⟨l,hl,sat⟩ := (hs e he).1 m hd
      obtain ⟨i,hi,rfl⟩ := List.mem_map.mp hl
      simp [no i hi] at sat
    · cases answer with
      | some _ => simp at terminal
      | none =>
        simp at terminal
        subst t
        exact (checker_spec ..).mpr (by simpa [underTrail,neg] using ha)
  · cases answer with
    | some m => exact (eval_spec ..).mpr ha
    | none => simp [stream]

theorem exported (d : DB n) :
    validate d (stream (solveFast d none).events (fast d)) (fast d) = true :=
  accepted (certifiedEvents d none) (exactFast d)

#print axioms sound
#print axioms exported
end Certificate
