import Dimacs

namespace LRATGuardEvidence

open LRATDimacs LRATTrace LRATTraceWire Std.Tactic.BVDecide

/-- An admitted action array satisfies the bounds implemented by the checker. -/
theorem actionGuards (bound : Nat) (initial : List Clause) (actions : Array LRAT.IntAction)
    (accepted : verifyActions bound initial actions = true) :
    0 < bound ∧ bound ≤ 3 ∧ actions.size ≤ 64 := by
  unfold verifyActions at accepted
  split at accepted
  next admissible =>
    simpa [Bool.and_eq_true, and_assoc] using admissible
  next => contradiction

/-- Accepted proof bytes expose the exact parser result and the checked array bounds. -/
theorem proofGuards (bound : Nat) (initial : List Clause) (proof : ByteArray)
    (accepted : verifyText bound initial proof = true) :
    proof.isEmpty = false ∧ proof.size ≤ 4096 ∧
    proof.data.all StrictLRATBaseline.printableASCII = true ∧
    (49 : UInt8) ≤ proof[0]! ∧ proof[0]! ≤ 57 ∧
    ∃ actions, LRAT.parseLRATProof proof = .ok actions ∧
      actions.size ≤ 64 ∧ verifyActions bound initial actions = true := by
  unfold verifyText at accepted
  split at accepted
  next => contradiction
  next envelope =>
    split at accepted
    next => contradiction
    next leading =>
      split at accepted
      next => contradiction
      next actions parsed =>
        have limits := actionGuards bound initial actions accepted
        simp [Bool.or_eq_true] at envelope
        simp at leading
        exact ⟨envelope.1.1, envelope.1.2, envelope.2, leading.1, leading.2,
          actions, parsed, limits.2.2, accepted⟩


/-- An Option traversal preserves the number of original rows on success. -/
theorem mapRowsLength {α β : Type} (f : α → Option β) (rows : List α)
    (mapped : List β) (accepted : rows.mapM f = some mapped) :
    mapped.length = rows.length := by
  induction rows generalizing mapped with
  | nil => simpa using congrArg (fun x => x.map List.length) accepted.symm
  | cons row rows ih =>
    simp only [List.mapM_cons, Option.bind_eq_bind] at accepted
    cases rowResult : f row <;> simp [rowResult] at accepted
    case some value =>
      cases restResult : rows.mapM f <;> simp [restResult] at accepted
      case some tail =>
        subst mapped
        simp [ih tail restResult]

/-- Successful formula decoding enforces the actual text and formula guards. -/
theorem formulaGuards (text : String) (formula : Formula)
    (decoded : decode text = some formula) :
    text.toList.length ≤ 1024 ∧
    text.toList.all (fun ch => ch.toNat < 128) = true ∧
    0 < formula.bound ∧ formula.bound ≤ 3 ∧ formula.clauses.length ≤ 32 := by
  unfold decode at decoded
  dsimp only at decoded
  split at decoded
  next => contradiction
  next sizeAndASCII =>
    simp [Bool.or_eq_true] at sizeAndASCII
    split at decoded
    next _ _ _ =>
      split at decoded
      next _ header rows _ =>
        split at decoded
        next _ _ _ _ =>
          simp only [Option.bind_eq_bind, Option.bind_eq_some_iff] at decoded
          rcases decoded with ⟨bound, _, count, _, decoded⟩
          split at decoded
          next limits =>
            simp [Bool.and_eq_true] at limits
            obtain ⟨clauses, mapped, shape⟩ := Option.bind_eq_some_iff.mp decoded
            change some (⟨bound, clauses⟩ : Formula) = some formula at shape
            cases shape
            have size := mapRowsLength (clause bound) rows clauses mapped
            exact ⟨sizeAndASCII.1, List.all_eq_true.mpr (fun ch mem => by
              simpa using sizeAndASCII.2 ch mem), limits.1.1.1, limits.1.1.2,
              by simpa [size, ← limits.2] using limits.1.2⟩
          next => contradiction
        next => contradiction
      next => contradiction
    next => contradiction

/-- Every admitted pair exposes its exact decoder and parser bounds and has no model. -/
theorem acceptedPair (text : String) (proof : ByteArray)
    (accepted : verify text proof = true) :
    ∃ formula actions, decode text = some formula ∧
      text.toList.length ≤ 1024 ∧
      text.toList.all (fun ch => ch.toNat < 128) = true ∧
      0 < formula.bound ∧ formula.bound ≤ 3 ∧ formula.clauses.length ≤ 32 ∧
      proof.isEmpty = false ∧ proof.size ≤ 4096 ∧
      proof.data.all StrictLRATBaseline.printableASCII = true ∧
      (49 : UInt8) ≤ proof[0]! ∧ proof[0]! ≤ 57 ∧
      LRAT.parseLRATProof proof = .ok actions ∧ actions.size ≤ 64 ∧
      (∀ v : Valuation, (∀ row ∈ formula.clauses, satisfied row.literals v = true) → False) := by
  cases decoded : decode text with
  | none => simp [verify, decoded] at accepted
  | some formula =>
    have proofAccepted : verifyText formula.bound (formula.clauses.map ParsedClause.code) proof = true := by
      simpa only [verify, decoded] using accepted
    obtain ⟨chars, sourceASCII, minBound, maxBound, clauses⟩ := formulaGuards text formula decoded
    obtain ⟨nonempty, size, proofASCII, firstMin, firstMax, actions, parsed, count, _⟩ :=
      proofGuards formula.bound (formula.clauses.map ParsedClause.code) proof proofAccepted
    exact ⟨formula, actions, rfl, chars, sourceASCII, minBound, maxBound, clauses,
      nonempty, size, proofASCII, firstMin, firstMax, parsed, count,
      verified_formula_sound text proof formula decoded accepted⟩

/-- The explicit positive unit has a model when the first variable is true. -/
def singleUnit : Formula := ⟨1, [⟨[1], 2, rfl⟩]⟩

/-- No candidate proof can refute this exact canonical input with a known model. -/
theorem satisfiableUnitRefused (proof : ByteArray) :
    verify "p cnf 1 1\n1 0\n" proof = false := by
  have decoded : decode "p cnf 1 1\n1 0\n" = some singleUnit := rfl
  cases h : verify "p cnf 1 1\n1 0\n" proof
  next => rfl
  next =>
    obtain ⟨formula, _, witness, _, _, _, _, _, _, _, _, _, _, _, _, excludes⟩ :=
      acceptedPair _ proof h
    have shape := Option.some.inj (witness.symm.trans decoded)
    subst formula
    refine False.elim (excludes 1 ?_)
    intro row member
    simp [singleUnit] at member
    rw [member]
    rfl

#print axioms actionGuards
#print axioms proofGuards
#print axioms formulaGuards
#print axioms acceptedPair
#print axioms satisfiableUnitRefused

end LRATGuardEvidence
