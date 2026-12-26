import Search

namespace LLMLang.DafnyP02.SignedLoop

/-- Mathematical interpretation of the actual signed midpoint expression. -/
def midpoint (lo hi : Int) : Int := lo + (hi - lo).tdiv 2

theorem midpointOfNat {lo hi : Nat} (ordered : lo ≤ hi) :
    midpoint lo hi = ((lo + (hi - lo) / 2 : Nat) : Int) := by
  unfold midpoint
  rw [← Int.ofNat_sub ordered]
  change (lo : Int) + (↑(hi - lo) : Int).tdiv (↑(2 : Nat)) = _
  rw [← Int.ofNat_tdiv]
  omega

/-- Every evaluated signed arithmetic result fits I64 under the admitted length bound. -/
theorem safeStep {lo hi : Nat} (active : lo < hi) (fits : (hi : Int) < 2^63) :
    0 ≤ (hi : Int) - lo ∧ (hi : Int) - lo < 2^63 ∧
    0 ≤ ((hi : Int) - lo).tdiv 2 ∧ ((hi : Int) - lo).tdiv 2 < 2^63 ∧
    (lo : Int) ≤ midpoint lo hi ∧ midpoint lo hi < hi ∧
    midpoint lo hi + 1 < 2^63 := by
  rw [Int.tdiv_eq_ediv_of_nonneg (by omega : 0 ≤ (hi : Int) - lo),
      midpointOfNat (Nat.le_of_lt active)]
  have bounds := stepBounds active
  dsimp at bounds
  omega

inductive LowerUpdate where
  | advance
  | discard
  | stall

/-- One evaluation of the exact signed body either returns or yields the next interval. -/
def step (mode : LowerUpdate) (read : Int → Int) (key : Int) (lo hi : Int) : Int ⊕ (Int × Int) :=
  if lo < hi then
    let middle := midpoint lo hi
    let pivot := read middle
    if pivot < key then
      match mode with
      | .advance => .inr (middle + 1, hi)
      | .discard => .inr (hi, hi)
      | .stall => .inr (middle, hi)
    else if key < pivot then .inr (lo, middle)
    else .inl middle
  else .inl (-1)

/-- Each continuing reference step preserves the admitted interval and decreases its width. -/
theorem progress (read : Int → Int) (key : Int) {lo hi : Nat} {lower upper : Int}
    (transition : step .advance read key lo hi = .inr (lower, upper)) :
    (lo : Int) ≤ lower ∧ lower ≤ upper ∧ upper ≤ hi ∧ upper - lower < (hi : Int) - lo := by
  by_cases active : lo < hi
  · have signed : (lo : Int) < hi := by omega
    have ordered := Nat.le_of_lt active
    rw [step, ite_eq_left signed, midpointOfNat ordered] at transition
    have bounds := stepBounds active
    dsimp at bounds
    by_cases below : read ((lo + (hi - lo) / 2 : Nat) : Int) < key
    · rw [ite_eq_left below] at transition
      cases transition
      omega
    · rw [ite_eq_right below] at transition
      by_cases above : key < read ((lo + (hi - lo) / 2 : Nat) : Int)
      · rw [ite_eq_left above] at transition
        cases transition
        omega
      · rw [ite_eq_right above] at transition
        cases transition
  · have signed : ¬ (lo : Int) < hi := by omega
    rw [step, ite_eq_right signed] at transition
    cases transition

def encodeResult : Option Nat → Int
  | none => -1
  | some i => i

/-- Repeated signed steps follow the same branch, exact address and terminal result
    as the checked natural-index search. Each emitted address denotes an actual read. -/
def run (read : Int → Int) (key : Int) (lo hi : Nat) : Int × List Int :=
  if active : lo < hi then
    let signedAddr := midpoint lo hi
    let middle := lo + (hi - lo) / 2
    if read signedAddr < key then
      let next := run read key (middle + 1) hi
      (next.1, signedAddr :: next.2)
    else if key < read signedAddr then
      let next := run read key lo middle
      (next.1, signedAddr :: next.2)
    else (signedAddr, [signedAddr])
  else (-1, [])
termination_by hi - lo
decreasing_by
  all_goals omega

/-- The recursive interpreter performs precisely the action of an interpreted signed step. -/
theorem runStep (read : Int → Int) (key : Int) (lo hi : Nat) :
    run read key lo hi =
      let tail := match step .advance read key lo hi with
        | .inl result => (result, [])
        | .inr (lower, upper) => run read key lower.toNat upper.toNat
      if lo < hi then (tail.1, midpoint lo hi :: tail.2) else tail := by
  rw [run]
  by_cases active : lo < hi
  · have signed : (lo : Int) < hi := by omega
    rw [dite_eq_left active, step, ite_eq_left signed, ite_eq_left active,
        midpointOfNat (Nat.le_of_lt active)]
    by_cases below : read ((lo + (hi - lo) / 2 : Nat) : Int) < key
    · simp only [ite_eq_left below, Int.toNat_natCast_add_one, Int.toNat_natCast]
    · rw [ite_eq_right below, ite_eq_right below]
      by_cases above : key < read ((lo + (hi - lo) / 2 : Nat) : Int)
      · simp only [ite_eq_left above, Int.toNat_natCast]
      · simp only [ite_eq_right above]
  · have signed : ¬ (lo : Int) < hi := by omega
    simp [active, step, signed]

theorem runSimulation (read : Int → Int) (key : Int) (lo hi : Nat) :
    (run read key lo hi).1 = encodeResult (search (fun i => read i) key lo hi) ∧
    ∀ addr ∈ (run read key lo hi).2, (lo : Int) ≤ addr ∧ addr < hi := by
  rw [run, search]
  by_cases active : lo < hi
  · rw [dite_eq_left active, dite_eq_left active]
    rw [midpointOfNat (Nat.le_of_lt active)]
    let m := lo + (hi - lo) / 2
    have bounds := stepBounds active
    dsimp at bounds
    by_cases below : read ((lo + (hi - lo) / 2 : Nat) : Int) < key
    · simp only [ite_eq_left below, List.mem_cons]
      obtain ⟨result, reads⟩ := runSimulation read key (m + 1) hi
      refine ⟨result, ?_⟩
      intro addr belongs
      rcases belongs with same | tail
      · subst addr
        omega
      · have address := reads addr tail
        omega
    · simp only [ite_eq_right below]
      by_cases above : key < read ((lo + (hi - lo) / 2 : Nat) : Int)
      · simp only [ite_eq_left above, List.mem_cons]
        obtain ⟨result, reads⟩ := runSimulation read key lo m
        refine ⟨result, ?_⟩
        intro addr belongs
        rcases belongs with same | tail
        · subst addr
          omega
        · have address := reads addr tail
          omega
      · simp only [ite_eq_right above, encodeResult, List.mem_singleton]
        refine ⟨True.intro, ?_⟩
        intro addr same
        subst addr
        omega
  · simp [active, encodeResult]
termination_by hi - lo
decreasing_by
  all_goals omega

/-- The interpreted entry returns a correct signed result and reads only the declared prefix. -/
theorem referenceResult (read : Int → Int) (key : Int) (length : Nat)
    (sorted : Sorted (fun i => read i) length) :
    let result := run read key 0 length
    (∃ index : Option Nat, result.1 = encodeResult index ∧
      Correct (fun i => read i) length key index) ∧
    ∀ address ∈ result.2, 0 ≤ address ∧ address < length := by
  obtain ⟨result, reads⟩ := runSimulation read key 0 length
  exact ⟨⟨_, result, wholePrefixCorrect (fun i => read i) key length sorted⟩, reads⟩

/-- The concrete discard fault moves directly to a miss although index two still matches. -/
theorem discardWitness :
    let read := fun i : Int => if i = 2 then 7 else 0
    step .discard read 7 0 3 = .inr (3, 3) ∧ step .discard read 7 3 3 = .inl (-1) ∧ read 2 = 7 := by
  decide

/-- The concrete stalled lower update leaves the singleton loop at the same state. -/
theorem stalledWitness :
    step .stall (fun _ => 1) 2 0 1 = .inr (0, 1) := by
  decide

#print axioms safeStep
#print axioms progress
#print axioms runStep
#print axioms runSimulation
#print axioms referenceResult
#print axioms discardWitness
#print axioms stalledWitness

end LLMLang.DafnyP02.SignedLoop
