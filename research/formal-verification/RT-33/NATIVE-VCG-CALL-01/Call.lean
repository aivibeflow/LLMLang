import Lean

namespace ModularScalarCall

abbrev low : Int := -9223372036854775808
abbrev top : Int := 9223372036854775807

/-- Restrict the integer model to one interval from the checked I64 domain. -/
def domain (first last n : Int) : Prop := first ≤ n ∧ n ≤ last

/-- Describe the supported result slots before or after forwarding. -/
def contract (overflow : Option Int) (n value tag : Int) : Prop :=
  domain low top value ∧
    ((tag = 0 ∧ value = n + 1) ∨ (tag = 1 ∧ ∃ guard, overflow = some guard ∧ guard ≤ n))

/-- Forward the success slot or leave the initialized zero slot on error. -/
def forwarded (value tag : Int) : Int := if tag = 0 then value else 0

/-- The exact increment model returns a value and the fixed overflow tag. -/
def increment (n : Int) : Int × Int := if n < top then (n + 1, 0) else (0, 1)

/-- Normalize the decoded two-sided result guard on the full I64 input domain. -/
theorem increment_matches_decoded_guard (n : Int) (input : domain low top n) :
    increment n = if low ≤ n + 1 ∧ n + 1 ≤ top then (n + 1, 0) else (0, 1) := by
  unfold increment domain at *
  split <;> split <;> first | rfl | omega

/-- Check the abstract outcome VC and the input VC before composing them with provider conformance. -/
theorem compose (entry required : Int → Prop) (ensures goal : Int → Int → Int → Prop)
    (provider : Int → Int × Int)
    (preVC : ∀ n, entry n → required n)
    (postVC : ∀ n value tag, entry n → required n → ensures n value tag →
      goal n (forwarded value tag) tag)
    (providerConforms : ∀ n, required n → ensures n (provider n).1 (provider n).2)
    (n : Int) (input : entry n) : goal n (forwarded (provider n).1 (provider n).2) (provider n).2 :=
  postVC n _ _ input (preVC n input) (providerConforms n (preVC n input))

/-- The increment implements any selected outcome contract whose error bound admits I64_MAX. -/
theorem increment_conforms (first last guard : Int)
    (firstSafe : low ≤ first) (lastSafe : last ≤ top) (errorAdmitted : guard ≤ top)
    (n : Int) (input : domain first last n) :
    contract (some guard) n (increment n).1 (increment n).2 := by
  obtain ⟨hn₁, hn₂⟩ := input
  unfold increment
  split <;> simp [contract, domain] <;> omega

/-- Equal bodies can produce distinct modular verdicts when their required contracts differ. -/
theorem outcomeVC (entryMin callMin callMax providerGuard : Int) (consumerGuard : Option Int) :
    (∀ n value tag, domain entryMin top n → domain callMin callMax n →
      contract (some providerGuard) n value tag → contract consumerGuard n (forwarded value tag) tag) ↔
    (∀ n, domain entryMin top n → domain callMin callMax n → providerGuard ≤ n →
      ∃ guard, consumerGuard = some guard ∧ guard ≤ n) := by
  constructor
  · intro vc n entry call error
    have h := vc n 0 1 entry call (by simp [contract, domain, low, top, error])
    simpa [contract, forwarded, domain, low, top] using h
  · intro guards n value tag entry call h
    obtain ⟨range, success | error⟩ := h
    · simpa [contract, forwarded, success.1, success.2] using range
    · obtain ⟨tagged, guard, eq, permits⟩ := error
      have hg : guard = providerGuard := Option.some.inj eq.symm
      simp [contract, forwarded, tagged, domain, low, top, guards n entry call (hg ▸ permits)]

/-- A replay that returns normally at I64_MAX minus one refutes the abstract overflow observation. -/
theorem successful_replay_at_penultimate : increment (top - 1) = (top, 0) := by
  decide

#print axioms increment_matches_decoded_guard
#print axioms compose
#print axioms increment_conforms
#print axioms outcomeVC
#print axioms successful_replay_at_penultimate

end ModularScalarCall
