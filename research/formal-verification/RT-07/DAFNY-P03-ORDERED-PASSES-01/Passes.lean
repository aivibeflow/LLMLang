import Range

namespace LLMLang.DafnyP03.Passes

/-- Rightward scan using the exact strict candidate update. -/
def scanBest (read : Nat → Int) (endIndex scan best : Nat) : Nat :=
  if scan < endIndex then
    scanBest read endIndex (scan + 1) (if read scan < read best then scan else best)
  else best
termination_by endIndex - scan

theorem scanCorrect (read : Nat → Int) (endIndex scan best head : Nat)
    (prior : Best read head best scan) (within : scan ≤ endIndex) :
    Best read head (scanBest read endIndex scan best) endIndex := by
  rw [scanBest]
  by_cases active : scan < endIndex
  · rw [ite_eq_left active]
    exact scanCorrect read endIndex (scan + 1) _ head (scanPreserves read prior) (by omega)
  · rw [ite_eq_right active]
    have equal : scan = endIndex := by omega
    exact equal ▸ prior
termination_by endIndex - scan

/-- Shifting the physical cursor preserves every candidate comparison and chosen offset. -/
theorem scanShift (read : Nat → Int) (base endIndex cursor best : Nat) :
    scanBest read (base + endIndex) (base + cursor) (base + best) =
    base + scanBest (fun i => read (base + i)) endIndex cursor best := by
  conv => lhs; rw [scanBest]
  conv => rhs; arg 2; rw [scanBest]
  by_cases active : cursor < endIndex
  · have shifted : base + cursor < base + endIndex := by omega
    rw [ite_eq_left active, ite_eq_left shifted, Nat.add_assoc]
    by_cases improve : read (base + cursor) < read (base + best)
    · simp only [ite_eq_left improve]
      exact scanShift read base endIndex (cursor + 1) cursor
    · simp only [ite_eq_right improve]
      exact scanShift read base endIndex (cursor + 1) best
  · have finished : ¬ base + cursor < base + endIndex := by omega
    rw [ite_eq_right active, ite_eq_right finished]
termination_by endIndex - cursor

def readCell (memory : List Int) (i : Nat) : Int := memory[i]?.getD 0

def minimumIndex (seed : Int) (tail : List Int) : Nat :=
  scanBest (readCell (seed :: tail)) (tail.length + 1) 1 0

theorem selectedMinimum (seed : Int) (tail : List Int) :
    Best (readCell (seed :: tail)) 0 (minimumIndex seed tail) (tail.length + 1) := by
  apply scanCorrect
  · refine ⟨by omega, by omega, ?_⟩
    intro i _ within
    have equal : i = 0 := by omega
    subst i
    exact Int.le_refl _
  · omega

/-- The two writes use saved values. At best index zero the body skips both stores. -/
def stores (duplicate : Bool) (seed : Int) (tail : List Int) (best : Nat) : Int × List Int :=
  match best with
  | 0 => (seed, tail)
  | index + 1 =>
    let smallest := readCell tail index
    (smallest, tail.set index (if duplicate then smallest else seed))

/-- Execute the saved-value writes at two absolute physical indices, in source order. -/
def writeAt (duplicate : Bool) (memory : List Int) (head best : Nat) : List Int :=
  if best = head then memory else
    let left := readCell memory head
    let right := readCell memory best
    (memory.set head right).set best (if duplicate then right else left)

/-- Two physical stores at the active suffix agree with the localized pass and frame. -/
theorem writeAtLocal (duplicate : Bool) (before : List Int) (seed : Int) (tail after : List Int)
    (best : Nat) (within : best < tail.length + 1) :
    let pass := stores duplicate seed tail best
    writeAt duplicate (before ++ (seed :: tail) ++ after) before.length (before.length + best) =
      before ++ (pass.1 :: pass.2) ++ after := by
  cases best with
  | zero => simp [writeAt, stores]
  | succ index =>
    have indexWithin : index < tail.length := by omega
    have distinct : before.length + (index + 1) ≠ before.length := by omega
    have readLeft : readCell (before ++ (seed :: tail) ++ after) before.length = seed := by
      unfold readCell
      rw [List.append_assoc, List.getElem?_append_right (Nat.le_refl _), Nat.sub_self]
      rfl
    have readRight : readCell (before ++ (seed :: tail) ++ after) (before.length + (index + 1)) =
        readCell tail index := by
      unfold readCell
      rw [List.append_assoc, List.getElem?_append_right (by omega), Nat.add_sub_cancel_left]
      change (tail ++ after)[index]?.getD 0 = _
      rw [List.getElem?_append_left indexWithin]
    rw [writeAt, ite_eq_right distinct, readLeft, readRight]
    simp only [stores, List.append_assoc]
    rw [List.set_append_right _ _ (Nat.le_refl _), Nat.sub_self]
    change (before ++ readCell tail index :: (tail ++ after)).set (before.length + (index + 1)) _ = _
    rw [List.set_append_right _ _ (by omega), Nat.add_sub_cancel_left]
    change before ++ readCell tail index :: (tail ++ after).set index _ = _
    rw [List.set_append_left _ _ indexWithin]
    rfl

def nextPass (duplicate : Bool) (seed : Int) (tail : List Int) : Int × List Int :=
  stores duplicate seed tail (minimumIndex seed tail)

private theorem replaceAndMove (tail : List Int) (seed : Int) (index : Nat) (valid : index < tail.length) :
    (readCell tail index :: tail.set index seed).Perm (seed :: tail) := by
  induction tail generalizing index with
  | nil => simp at valid
  | cons first rest ih =>
    cases index with
    | zero => exact List.Perm.swap _ _ _
    | succ index =>
      have inside : index < rest.length := by simpa using valid
      change (readCell rest index :: first :: rest.set index seed).Perm (seed :: first :: rest)
      exact (List.Perm.swap _ _ _).trans
        ((List.Perm.cons first (ih index inside)).trans (List.Perm.swap _ _ _))

theorem storesLength (duplicate : Bool) (seed : Int) (tail : List Int) (best : Nat) :
    (stores duplicate seed tail best).2.length = tail.length := by
  cases best <;> simp [stores]

theorem exactPass (seed : Int) (tail : List Int) :
    let pass := nextPass false seed tail
    (pass.1 :: pass.2).Perm (seed :: tail) ∧ ∀ value ∈ pass.2, pass.1 ≤ value := by
  let best := minimumIndex seed tail
  have recognized := selectedMinimum seed tail
  have within : best < tail.length + 1 := recognized.2.1
  have storePerm (chosen : Nat) (valid : chosen < tail.length + 1) :
      ((stores false seed tail chosen).1 :: (stores false seed tail chosen).2).Perm (seed :: tail) := by
    cases chosen with
    | zero => exact List.Perm.refl _
    | succ index =>
      exact replaceAndMove tail seed index (by omega)
  have perm := storePerm best within
  refine ⟨perm, ?_⟩
  intro value member
  have original := perm.mem_iff.mp (List.mem_cons_of_mem _ member)
  obtain ⟨index, valid, cell⟩ := List.getElem_of_mem original
  have observed : readCell (seed :: tail) index = value := by
    simp [readCell, List.getElem?_eq_getElem valid, cell]
  have chosen : (nextPass false seed tail).1 = readCell (seed :: tail) best := by
    change (stores false seed tail best).1 = _
    cases best <;> rfl
  rw [chosen, ← observed]
  apply recognized.2.2
  · omega
  · simpa using valid

/-- The active list is exactly the unprocessed suffix of the selected range. -/
def sort (duplicate : Bool) : Nat → List Int → List Int
  | 0, input => input
  | _ + 1, [] => []
  | budget + 1, seed :: tail =>
    let pass := nextPass duplicate seed tail
    pass.1 :: sort duplicate budget pass.2

theorem everyBudgetPermutation (budget : Nat) (input : List Int) :
    (sort false budget input).Perm input := by
  induction budget generalizing input with
  | zero => exact List.Perm.refl _
  | succ budget ih =>
    cases input with
    | nil => exact List.Perm.nil
    | cons seed tail =>
      exact (List.Perm.cons _ (ih _)).trans (exactPass seed tail).1

theorem completeSelection (budget : Nat) (input : List Int) (enough : input.length ≤ budget) :
    Selection input (sort false budget input) := by
  induction budget generalizing input with
  | zero =>
    have empty : input = [] := List.length_eq_zero_iff.mp (by omega)
    subst input
    exact Selection.empty
  | succ budget ih =>
    cases input with
    | nil => exact Selection.empty
    | cons seed tail =>
      have exact := exactPass seed tail
      apply Selection.choose exact.1 exact.2
      apply ih
      have size := storesLength false seed tail (minimumIndex seed tail)
      change (stores false seed tail (minimumIndex seed tail)).2.length ≤ budget
      simp only [List.length_cons] at enough
      omega

/-- The source increments its completed pass count once when consuming a nonempty suffix. -/
def completed (duplicate : Bool) : Nat → List Int → Nat
  | 0, _ => 0
  | _ + 1, [] => 0
  | budget + 1, seed :: tail => completed duplicate budget (nextPass duplicate seed tail).2 + 1

theorem completedCount (duplicate : Bool) (budget : Nat) (input : List Int) :
    completed duplicate budget input = min budget input.length := by
  induction budget generalizing input with
  | zero => simp [completed]
  | succ budget ih =>
    cases input with
    | nil => simp [completed]
    | cons seed tail =>
      rw [completed, ih]
      change min budget (stores duplicate seed tail (minimumIndex seed tail)).2.length + 1 = _
      rw [storesLength]
      simp only [List.length_cons]
      omega

/-- Commit the budgeted pass sequence inside its original allocation frame. -/
def execute (duplicate : Bool) (budget : Nat) (before input after : List Int) : List Int × Nat :=
  (before ++ sort duplicate budget input ++ after, completed duplicate budget input)

theorem allBudgets (budget : Nat) (before input after : List Int) :
    let result := execute false budget before input after
    (sort false budget input).Perm input ∧
    result.1.take before.length = before ∧
    result.1.drop (before.length + input.length) = after ∧
    result.2 = min budget input.length := by
  have perm := everyBudgetPermutation budget input
  refine ⟨perm, ?_, ?_, completedCount false budget input⟩
  · simp [execute, List.append_assoc]
  · have size := perm.length_eq
    change (before ++ sort false budget input ++ after).drop (before.length + input.length) = after
    rw [← size]
    simp [List.append_assoc, ← List.drop_drop]

theorem completeOrder (budget : Nat) (input : List Int) (enough : input.length ≤ budget) :
    (sort false budget input).Pairwise (· ≤ ·) :=
  (selectionCorrect (completeSelection budget input enough)).1

/-- All source counters and element offsets fit within the signed end or budget. -/
theorem signedCounters {start len head best scan passes budget : Nat}
    (endFits : (start : Int) + len < 2^63) (budgetFits : (budget : Int) < 2^63)
    (outer : head < start + len) (lower : start ≤ head)
    (bestRange : head ≤ best ∧ best < start + len)
    (inner : scan < start + len) (nextPass : passes < budget) :
    (start : Int) ≤ head ∧ (head : Int) + 1 < 2^63 ∧
    (best : Int) < 2^63 ∧ (scan : Int) + 1 < 2^63 ∧ (passes : Int) + 1 < 2^63 := by
  omega

theorem duplicateWitness :
    execute true 2 [] [2, 1] [] = ([1, 1], 2) ∧
    ([1, 1] : List Int).Pairwise (· ≤ ·) ∧
    ([1, 1] : List Int).count 2 ≠ ([2, 1] : List Int).count 2 := by
  refine ⟨?_, copyInsteadOfSwapWitness⟩
  simp [execute, sort, completed, nextPass, minimumIndex, stores, readCell, scanBest]

#print axioms scanCorrect
#print axioms scanShift
#print axioms writeAtLocal
#print axioms exactPass
#print axioms completeSelection
#print axioms completedCount
#print axioms allBudgets
#print axioms completeOrder
#print axioms signedCounters
#print axioms duplicateWitness

end LLMLang.DafnyP03.Passes
