import Std

namespace TinyDpll

abbrev Var := Fin 2
abbrev Literal := Var × Bool
abbrev Clause := List Literal
abbrev Assignment := Var → Bool

def evalLiteral (assignment : Assignment) (literal : Literal) : Bool :=
  assignment literal.1 == literal.2

def evalClause (assignment : Assignment) (clause : Clause) : Bool :=
  clause.any (evalLiteral assignment)

def reduce (selected : Var) (polarity : Bool) : Clause → Option Clause
  | [] => some []
  | literal :: rest =>
    if literal.1 = selected then
      if literal.2 = polarity then none else reduce selected polarity rest
    else
      (reduce selected polarity rest).map (literal :: ·)

def evalReduction (assignment : Assignment) : Option Clause → Bool
  | none => true
  | some clause => evalClause assignment clause

theorem restrictClause (assignment : Assignment) (selected : Var) (polarity : Bool)
    (agrees : assignment selected = polarity) (clause : Clause) :
    evalReduction assignment (reduce selected polarity clause) = evalClause assignment clause := by
  induction clause with
  | nil => rfl
  | cons literal rest ih =>
    rcases literal with ⟨name, sign⟩
    by_cases sameName : name = selected
    · subst name
      simp [evalReduction, evalClause] at ih
      cases polarity <;> cases sign <;>
        simp [reduce, evalReduction, evalClause, evalLiteral, agrees] <;> assumption
    · cases hr : reduce selected polarity rest <;>
        simp_all [reduce, evalReduction, evalClause]

def evalFormula (assignment : Assignment) (formula : List Clause) : Bool :=
  formula.all (evalClause assignment)

theorem restrictFormula (assignment : Assignment) (selected : Var) (polarity : Bool)
    (agrees : assignment selected = polarity) (formula : List Clause) :
    (formula.map (reduce selected polarity)).all (evalReduction assignment) =
      evalFormula assignment formula := by
  induction formula with
  | nil => rfl
  | cons clause rest ih =>
    change (evalReduction assignment (reduce selected polarity clause) &&
      (rest.map (reduce selected polarity)).all (evalReduction assignment)) =
      (evalClause assignment clause && evalFormula assignment rest)
    rw [restrictClause assignment selected polarity agrees clause, ih]

theorem unitForces (assignment : Assignment) (selected : Var) (polarity : Bool)
    (rest : List Clause) (satisfies : evalFormula assignment ([(selected, polarity)] :: rest) = true) :
    assignment selected = polarity := by
  simp [evalFormula, evalClause, evalLiteral] at satisfies
  exact satisfies.1

theorem splitExhausts (selected : Var) (formula : List Clause) :
    (∃ assignment, evalFormula assignment formula = true) ↔
    (∃ assignment, assignment selected = false ∧ evalFormula assignment formula = true) ∨
    (∃ assignment, assignment selected = true ∧ evalFormula assignment formula = true) := by
  constructor
  · rintro ⟨assignment, satisfies⟩
    cases atVariable : assignment selected
    · exact Or.inl ⟨assignment, atVariable, satisfies⟩
    · exact Or.inr ⟨assignment, atVariable, satisfies⟩
  · intro either
    rcases either with ⟨assignment, _, satisfies⟩ | ⟨assignment, _, satisfies⟩
    all_goals exact ⟨assignment, satisfies⟩

theorem remainingDecreases (assigned : Nat) (hasUnbound : assigned < 2) :
    2 - (assigned + 1) < 2 - assigned := by omega

#print axioms restrictClause
#print axioms restrictFormula
#print axioms unitForces
#print axioms splitExhausts
#print axioms remainingDecreases

end TinyDpll
