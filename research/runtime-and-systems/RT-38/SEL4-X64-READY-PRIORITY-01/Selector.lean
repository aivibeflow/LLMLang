import Lean

/-- Scan exactly the positions below the cursor, from greatest to least. -/
def scan (ready : Nat → Bool) : Nat → Option Nat
  | 0 => none
  | n + 1 => if ready n then some n else scan ready n

theorem scan_sound {ready : Nat → Bool} {n bit : Nat}
    (found : scan ready n = some bit) :
    bit < n ∧ ready bit = true ∧
    ∀ candidate < n, ready candidate = true → candidate ≤ bit := by
  induction n with
  | zero => simp [scan] at found
  | succ n ih =>
    by_cases high : ready n = true
    · simp [scan, high] at found
      subst bit
      exact ⟨by omega, high, fun candidate within _ => by omega⟩
    · have prior := ih (by simpa [scan, high] using found)
      refine ⟨by omega, prior.2.1, ?_⟩
      intro candidate within live
      have different : candidate ≠ n := fun eq => high (eq ▸ live)
      exact prior.2.2 candidate (by omega) live

theorem scan_empty {ready : Nat → Bool} {n : Nat} :
    scan ready n = none ↔ ∀ bit < n, ready bit = false := by
  induction n with
  | zero => simp [scan]
  | succ n ih =>
    constructor
    · intro empty bit within
      have high : ready n = false := by
        cases observation : ready n <;> simp_all [scan]
      have lower : scan ready n = none := by simpa [scan, high] using empty
      by_cases same : bit = n
      · simpa [same] using high
      · exact ih.mp lower bit (by omega)
    · intro empty
      have high := empty n (by omega)
      have lower := ih.mpr (fun bit within => empty bit (by omega))
      simp [scan, high, lower]

/-- Independently stated flattened queue projection of a group and within-group bit. -/
def readyAt (words : Nat → Nat) (priority : Nat) : Bool :=
  (words (priority / 64)).testBit (priority % 64)

theorem select_maximal (words : Nat → Nat) (group bit : Nat)
    (validGroup : group < 4)
    (found : scan (fun b => (words group).testBit b) 64 = some bit)
    (higherEmpty : ∀ g, group < g → g < 4 →
      scan (fun b => (words g).testBit b) 64 = none) :
    group * 64 + bit < 256 ∧ readyAt words (group * 64 + bit) = true ∧
    ∀ p < 256, readyAt words p = true → p ≤ group * 64 + bit := by
  have bitFacts := scan_sound found
  have groupEq : (group * 64 + bit) / 64 = group := by omega
  have bitEq : (group * 64 + bit) % 64 = bit := by omega
  refine ⟨by omega, by simpa [readyAt, groupEq, bitEq] using bitFacts.2.1, ?_⟩
  intro p bound ready
  have pGroup : p / 64 < 4 := by omega
  have pBit : p % 64 < 64 := by omega
  by_cases same : p / 64 = group
  · have inWord : (words group).testBit (p % 64) = true := by simpa [readyAt, same] using ready
    have maxBit := bitFacts.2.2 (p % 64) pBit inWord
    omega
  · by_cases higher : group < p / 64
    · have absent := scan_empty.mp (higherEmpty (p / 64) higher pGroup) (p % 64) pBit
      simp [readyAt, absent] at ready
    · omega

theorem select_idle (words : Nat → Nat)
    (empty : ∀ g < 4, scan (fun b => (words g).testBit b) 64 = none) :
    ∀ p < 256, readyAt words p = false := by
  intro p within
  exact scan_empty.mp (empty (p / 64) (by omega)) (p % 64) (by omega)

/-- The first passing physical bit is the integer log base two on a nonzero word. -/
theorem bit_scan_log2 {word bound : Nat} (live : word ≠ 0) (fits : word < 2 ^ bound) :
    scan word.testBit bound = some word.log2 := by
  have inside := (Nat.log2_lt live).2 fits
  have marked := Nat.testBit_log2 live
  cases found : scan word.testBit bound with
  | none =>
    have absent := scan_empty.mp found word.log2 inside
    simp [marked] at absent
  | some bit =>
    have facts := scan_sound found
    have lower := facts.2.2 word.log2 inside marked
    have upper : bit ≤ word.log2 := by
      apply Nat.le_of_not_gt
      intro exceeds
      have absent := Nat.testBit_lt_two_pow ((Nat.log2_lt live).1 exceeds)
      simp [absent] at facts
    congr
    omega

/-- The admitted LLMLang arithmetic ladder returns the same maximal bit. -/
theorem threshold_scan_log2 {word bound : Nat} (live : word ≠ 0) (fits : word < 2 ^ bound) :
    scan (fun bit => decide (2 ^ bit ≤ word)) bound = some word.log2 := by
  have inside := (Nat.log2_lt live).2 fits
  have marked : decide (2 ^ word.log2 ≤ word) = true := by
    simp [Nat.log2_self_le live]
  cases found : scan (fun bit => decide (2 ^ bit ≤ word)) bound with
  | none =>
    have absent := scan_empty.mp found word.log2 inside
    simp [marked] at absent
  | some bit =>
    have facts := scan_sound found
    have lower := facts.2.2 word.log2 inside marked
    have power : 2 ^ bit ≤ word := of_decide_eq_true facts.2.1
    have upper := (Nat.le_log2 live).2 power
    congr
    omega

theorem zero_bit_scan (bound : Nat) : scan (fun bit => (0 : Nat).testBit bit) bound = none :=
  scan_empty.mpr (by simp)

theorem zero_threshold_scan (bound : Nat) :
    scan (fun bit => decide (2 ^ bit ≤ 0)) bound = none := by
  apply scan_empty.mpr
  intro bit _
  have nonzero : 0 < 2 ^ bit := Nat.pow_pos (by decide)
  simp [Nat.not_le.mpr nonzero]

/-- The selected four-word view uses reverse physical order. -/
def wordsOf (physical : Nat → Nat) (group : Nat) : Nat := physical (3 - group)

/-- Exercise the highest occupied group and then the independent bit-scan projection. -/
def select (physical : Nat → Nat) : Option Nat :=
  match scan (fun g => decide (wordsOf physical g ≠ 0)) 4 with
  | none => none
  | some group =>
    match scan (wordsOf physical group).testBit 64 with
    | none => none
    | some bit => some (group * 64 + bit)

theorem select_projection (physical : Nat → Nat) (fits : ∀ g < 4, physical g < 2 ^ 64) :
    match select physical with
    | none => ∀ p < 256, readyAt (wordsOf physical) p = false
    | some output =>
      output < 256 ∧ readyAt (wordsOf physical) output = true ∧
      ∀ p < 256, readyAt (wordsOf physical) p = true → p ≤ output := by
  cases groupScan : scan (fun g => decide (wordsOf physical g ≠ 0)) 4 with
  | none =>
    simp only [select, groupScan]
    apply select_idle
    intro g valid
    have empty := scan_empty.mp groupScan g valid
    have zero : wordsOf physical g = 0 := by simpa using empty
    rw [zero]
    exact zero_bit_scan 64
  | some group =>
    have facts := scan_sound groupScan
    have live : wordsOf physical group ≠ 0 := of_decide_eq_true facts.2.1
    have bound : wordsOf physical group < 2 ^ 64 := fits (3 - group) (by omega)
    have bitScan := bit_scan_log2 live bound
    simp only [select, groupScan, bitScan]
    apply select_maximal (wordsOf physical) group (wordsOf physical group).log2 facts.1 bitScan
    intro g higher valid
    by_cases nonzero : wordsOf physical g ≠ 0
    · have greatest := facts.2.2 g valid (decide_eq_true nonzero)
      omega
    · have zero : wordsOf physical g = 0 := by simpa using nonzero
      rw [zero]
      exact zero_bit_scan 64

theorem quotient_parity (summary group : Nat) :
    summary / 2 ^ group - (summary / 2 ^ group / 2) * 2 = summary / 2 ^ group % 2 := by
  omega

#print axioms scan_sound
#print axioms scan_empty
#print axioms select_maximal
#print axioms select_idle
#print axioms bit_scan_log2
#print axioms threshold_scan_log2
#print axioms zero_threshold_scan
#print axioms select_projection
#print axioms quotient_parity
