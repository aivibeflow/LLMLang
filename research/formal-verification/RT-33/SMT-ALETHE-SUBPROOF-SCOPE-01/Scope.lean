import Lean

namespace AletheScope

/-- Boolean semantics of the fixture's global disjunction. -/
def policy (granted audited : Bool) : Prop := granted = false ∨ audited = true

/-- Establish the inner audit literal under the locally introduced grant. -/
theorem local_audit (granted audited : Bool)
    (globalPolicy : policy granted audited) (localGrant : granted = true) :
    audited = true := by
  rcases globalPolicy with denied | established
  · simp [localGrant] at denied
  · exact established

/-- Export only the clause that carries the discharged grant. -/
theorem discharged (granted audited : Bool) (globalPolicy : policy granted audited) :
    granted = false ∨ audited = true := by
  cases granted
  · exact Or.inl rfl
  · exact Or.inr (local_audit true audited globalPolicy rfl)

/-- Refute the query using the discharged clause and the actual global grant. -/
theorem exact_query (granted audited : Bool) (globalPolicy : policy granted audited)
    (globalGrant : granted = true) (noAudit : audited = false) : False := by
  rcases discharged granted audited globalPolicy with denied | established
  · simp [globalGrant] at denied
  · simp [noAudit] at established

/-- Without the global grant, the source contract has a concrete satisfying interpretation. -/
theorem dropped_global_grant : policy false false ∧ (false : Bool) = false := by
  exact ⟨Or.inl rfl, rfl⟩

#print axioms local_audit
#print axioms discharged
#print axioms exact_query
#print axioms dropped_global_grant

end AletheScope
