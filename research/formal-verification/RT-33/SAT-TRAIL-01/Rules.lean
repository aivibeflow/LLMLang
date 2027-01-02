import Std

-- Clauses are predicates on valuations. F includes the active assumptions.
variable {V : Type} {F L R P : V → Prop}

theorem resolve (left : ∀ v, F v → L v ∨ P v)
    (right : ∀ v, F v → R v ∨ ¬ P v) :
    ∀ v, F v → L v ∨ R v := by
  intro v h
  rcases left v h with l | p
  · exact .inl l
  · exact .inr ((right v h).resolve_right (fun np => np p))

theorem learn (valid : ∀ v, F v → L v) :
    (∃ v, F v ∧ L v) ↔ ∃ v, F v :=
  ⟨fun ⟨v, f, _⟩ => ⟨v, f⟩, fun ⟨v, f⟩ => ⟨v, f, valid v f⟩⟩

-- Abstract DPLL certificates (both children required, even for SAT).
inductive Tree : (V → Prop) → Bool → Prop where
  | model {F : V → Prop} (v : V) (h : F v) : Tree F true
  | dead {F : V → Prop} (h : ∀ v, ¬ F v) : Tree F false
  | unit {F P : V → Prop} (h : ∀ v, F v → P v) (t : Tree (fun v => F v ∧ P v) b) : Tree F b
  | fork {F : V → Prop} (P : V → Prop) (l : Tree (fun v => F v ∧ ¬ P v) a)
      (r : Tree (fun v => F v ∧ P v) b) : Tree F (a || b)

theorem exactTree (t : Tree F b) : b = true ↔ ∃ v, F v := by
  induction t with
  | model v h => exact iff_of_true rfl ⟨v, h⟩
  | dead h => exact iff_of_false (by decide) (fun ⟨v, f⟩ => h v f)
  | unit h _ ih => exact ih.trans (learn h)
  | fork P _ _ ihl ihr =>
    rw [Bool.or_eq_true, ihl, ihr]
    constructor
    · rintro (⟨v, f, _⟩ | ⟨v, f, _⟩) <;> exact ⟨v, f⟩
    · rintro ⟨v, f⟩
      by_cases p : P v
      · exact .inr ⟨v, f, p⟩
      · exact .inl ⟨v, f, p⟩

-- u counts unused clauses, f free variables. A jump may undo all n bindings.
def rank (n u f : Nat) := u * (n + 1) + f

theorem bindStep (n u f : Nat) : rank n u f < rank n u (f+1) := by
  unfold rank
  omega

theorem jumpStep (n u f g : Nat) (bound : g ≤ n) :
    rank n u g < rank n (u+1) f := by
  unfold rank
  rw [Nat.add_mul, Nat.one_mul]
  omega

-- A run satisfying these two structural transitions has a bounded length.
inductive Run (n : Nat) : Nat → Nat → Nat → Prop where
  | stop : Run n u f 0
  | bind : Run n u f k → Run n u (f+1) (k+1)
  | jump : g ≤ n → Run n u g k → Run n (u+1) f (k+1)

theorem bounded (r : Run n u f k) : k ≤ rank n u f := by
  induction r with
  | stop => exact Nat.zero_le _
  | bind _ ih => exact Nat.lt_of_le_of_lt ih (bindStep ..)
  | jump bound _ ih => exact Nat.lt_of_le_of_lt ih (jumpStep _ _ _ _ bound)

#print axioms exactTree
#print axioms resolve
#print axioms bounded
