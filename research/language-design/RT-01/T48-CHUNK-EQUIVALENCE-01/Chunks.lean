import Std

namespace ChunkAccounting

structure Summary where
  net : Int
  low : Int
  high : Int
  deriving DecidableEq, Repr

def summary : List Int → Summary
  | [] => ⟨0, 0, 0⟩
  | d :: rest =>
      let tail := summary rest
      ⟨d + tail.net, min 0 (d + tail.low), max 0 (d + tail.high)⟩

def join (a b : Summary) : Summary :=
  ⟨a.net + b.net, min a.low (a.net + b.low), max a.high (a.net + b.high)⟩

theorem shift_min (x a b : Int) : x + min a b = min (x + a) (x + b) := by
  simp only [Int.min_def]
  by_cases ab : a ≤ b
  · have adjusted : x + a ≤ x + b := by omega
    simp [ab, adjusted]
  · have adjusted : ¬ x + a ≤ x + b := by omega
    simp [ab, adjusted]

theorem shift_max (x a b : Int) : x + max a b = max (x + a) (x + b) := by
  simp only [Int.max_def]
  by_cases ab : a ≤ b
  · have adjusted : x + a ≤ x + b := by omega
    simp [ab, adjusted]
  · have adjusted : ¬ x + a ≤ x + b := by omega
    simp [ab, adjusted]

theorem includes_zero (xs : List Int) : (summary xs).low ≤ 0 ∧ 0 ≤ (summary xs).high := by
  cases xs with
  | nil => decide
  | cons d rest =>
      exact ⟨Int.min_le_left _ _, Int.le_max_left _ _⟩

theorem composition (a b : List Int) : summary (a ++ b) = join (summary a) (summary b) := by
  induction a with
  | nil =>
      have includes := includes_zero b
      simp only [List.nil_append, join, summary, Int.zero_add]
      have low : min 0 (summary b).low = (summary b).low := by
        rw [Int.min_def]
        split <;> omega
      have high : max 0 (summary b).high = (summary b).high := by
        rw [Int.max_def, ite_eq_left includes.2]
      rw [low, high]
  | cons d rest ih =>
      simp only [List.cons_append, summary, ih, join, shift_min, shift_max, Int.add_assoc,
                 ← Int.min_assoc, ← Int.max_assoc]

def within (cap balance : Int) : Prop := 0 ≤ balance ∧ balance ≤ cap
instance (cap balance : Int) : Decidable (within cap balance) := inferInstanceAs (Decidable (_ ∧ _))

def safe (cap balance : Int) : List Int → Prop
  | [] => within cap balance
  | d :: rest => within cap balance ∧ safe cap (balance + d) rest

def certified (cap balance : Int) (s : Summary) : Prop :=
  0 ≤ balance + s.low ∧ balance + s.high ≤ cap
instance (cap balance : Int) (s : Summary) : Decidable (certified cap balance s) :=
  inferInstanceAs (Decidable (_ ∧ _))

theorem exact_summary (cap balance : Int) (xs : List Int) :
    certified cap balance (summary xs) ↔ safe cap balance xs := by
  induction xs generalizing balance with
  | nil => simp [certified, summary, safe, within]
  | cons d rest ih =>
      simp only [certified, summary, shift_min, shift_max, Int.add_zero, Int.le_min, Int.max_le,
                 safe, within, ← ih, Int.add_assoc]
      simp only [and_assoc, and_left_comm, and_comm]

inductive Event where
  | applied (index : Nat) (balance : Int)
  | low (index : Nat)
  | high (index : Nat)
  deriving DecidableEq, Repr

structure Result where
  balance : Int
  events : List Event
  complete : Bool
  deriving DecidableEq, Repr

def emit (event : Event) (r : Result) : Result := ⟨r.balance, event :: r.events, r.complete⟩

def both (shared : Result) (suffix : Result) : Result :=
  ⟨suffix.balance, shared.events ++ suffix.events, suffix.complete⟩

def run (cap balance : Int) (index : Nat) : List Int → Result
  | [] => ⟨balance, [], true⟩
  | d :: rest =>
      let after := balance + d
      if after < 0 then ⟨balance, [.low index], false⟩
      else if cap < after then ⟨balance, [.high index], false⟩
      else emit (.applied index after) (run cap after (index + 1) rest)

def accepted (balance : Int) (index : Nat) : List Int → Result
  | [] => ⟨balance, [], true⟩
  | d :: rest =>
      let after := balance + d
      emit (.applied index after) (accepted after (index + 1) rest)

theorem passes_exact (cap balance : Int) (index : Nat) (xs : List Int) (entry : within cap balance) :
    (run cap balance index xs).complete = true ↔ safe cap balance xs := by
  induction xs generalizing balance index with
  | nil => simp [run, safe, entry]
  | cons d rest ih =>
      by_cases low : balance + d < 0
      · have invalid : ¬safe cap (balance + d) rest := by
          cases rest <;> simp [safe, within] <;> omega
        simp [run, safe, low, invalid]
      · by_cases high : cap < balance + d
        · have invalid : ¬safe cap (balance + d) rest := by
            cases rest <;> simp [safe, within] <;> omega
          simp [run, safe, low, high, invalid]
        · have valid : within cap (balance + d) := ⟨by omega, by omega⟩
          simpa [run, emit, safe, low, high, entry] using ih (balance + d) (index + 1) valid

theorem accepted_run (cap balance : Int) (index : Nat) (xs : List Int) (valid : safe cap balance xs) :
    accepted balance index xs = run cap balance index xs ∧
    within cap (accepted balance index xs).balance := by
  induction xs generalizing balance index with
  | nil => exact ⟨rfl, valid⟩
  | cons d rest ih =>
      have safeTail : safe cap (balance + d) rest := valid.2
      have admitted : within cap (balance + d) := by
        cases rest
        · exact safeTail
        · exact safeTail.1
      have noLow : ¬balance + d < 0 := by have h := admitted.1; omega
      have noHigh : ¬cap < balance + d := by have h := admitted.2; omega
      simpa [accepted, run, noLow, noHigh, emit, (ih _ _ safeTail).1] using (ih _ _ safeTail).2

theorem concatenated (cap balance : Int) (index : Nat) (a b : List Int) :
    run cap balance index (a ++ b) =
      let prefixResult := run cap balance index a
      if prefixResult.complete then
        both prefixResult (run cap prefixResult.balance (index + a.length) b)
      else prefixResult := by
  induction a generalizing balance index with
  | nil =>
      simp only [List.nil_append, run, List.length_nil, Nat.add_zero, ↓reduceIte, both, List.nil_append]
  | cons d rest ih =>
      by_cases low : balance + d < 0
      · simp [run, low]
      · by_cases high : cap < balance + d
        · simp [run, low, high]
        · simp only [List.cons_append, run, low, high, ↓reduceIte, emit, List.length_cons]
          rw [ih]
          have offset : index + 1 + rest.length = index + (rest.length + 1) := by omega
          rw [offset]
          split
          · rename_i passes
            simp [both, passes]
          · rename_i fails
            simp [fails]

def runChunks (cap balance : Int) (index : Nat) : List (List Int) → Result
  | [] => ⟨balance, [], true⟩
  | commands :: rest =>
      if certified cap balance (summary commands) then
        let prefixResult := accepted balance index commands
        both prefixResult (runChunks cap prefixResult.balance (index + commands.length) rest)
      else run cap balance index commands

theorem equivalence (cap balance : Int) (index : Nat) (chunks : List (List Int))
    (entry : within cap balance) : runChunks cap balance index chunks = run cap balance index chunks.flatten := by
  induction chunks generalizing balance index with
  | nil => rfl
  | cons commands rest ih =>
      rw [runChunks, List.flatten_cons, concatenated]
      by_cases pass : certified cap balance (summary commands)
      · rw [ite_eq_left pass]
        have valid := (exact_summary cap balance commands).mp pass
        have witnesses := accepted_run cap balance index commands valid
        dsimp only
        rw [ih _ _ witnesses.2, witnesses.1, ite_eq_left ((passes_exact cap balance index commands entry).mpr valid)]
      · rw [ite_eq_right pass]
        have fails : ¬(run cap balance index commands).complete = true :=
          fun yes => pass ((exact_summary cap balance commands).mpr ((passes_exact cap balance index commands entry).mp yes))
        dsimp only
        rw [ite_eq_right fails]

theorem magnitude_width (n total : Nat) (length : n ≤ 2 ^ 32 - 1)
    (within : total ≤ n * (2 ^ 32 - 1)) :
    total < 2 ^ 64 := by omega

structure Encoded where
  credited : Nat
  debited : Nat
  deficit : Nat
  surplus : Nat
  deriving DecidableEq, Repr

def readSummary (s : Encoded) : Summary :=
  ⟨(s.credited : Int) - s.debited, -(s.deficit : Int), s.surplus⟩

def merge (l r : Encoded) : Encoded :=
  let plus := l.credited + r.credited
  let minus := l.debited + r.debited
  if l.debited ≤ l.credited then
    let shift := l.credited - l.debited
    ⟨plus, minus, max l.deficit (r.deficit - shift), max l.surplus (shift + r.surplus)⟩
  else
    let shift := l.debited - l.credited
    ⟨plus, minus, max l.deficit (shift + r.deficit), max l.surplus (r.surplus - shift)⟩

theorem encoded_merge (left right : Encoded) :
    readSummary (merge left right) = join (readSummary left) (readSummary right) := by
  unfold merge
  split
  · simp only [readSummary, join, Summary.mk.injEq]
    constructor
    · omega
    · simp only [Int.min_def, Int.max_def, Nat.max_def]
      split <;> split <;> split <;> split <;> omega
  · simp only [readSummary, join, Summary.mk.injEq]
    constructor
    · omega
    · simp only [Int.min_def, Int.max_def, Nat.max_def]
      split <;> split <;> split <;> split <;> omega

theorem step_width (cap balance amount : Int)
    (bounded : 0 ≤ balance ∧ balance ≤ cap ∧ cap ≤ 2 ^ 32 - 1)
    (delta : -(2 ^ 32 - 1) ≤ amount ∧ amount ≤ 2 ^ 32 - 1) :
    -(2 ^ 63) ≤ balance + amount ∧ balance + amount < 2 ^ 63 := by omega

theorem wide_reject :
    let count : Int := 2 ^ 31 + 2
    let amount : Int := 2 ^ 32 - 1
    count * amount > 2 ^ 63 - 1 ∧ count * amount < 2 ^ 64 ∧ amount > 5 := by decide

theorem examples :
    runChunks 5 4 0 [[2, -2]] = ⟨4, [.high 0], false⟩ ∧
    runChunks 5 3 0 [[], [-3], [5]] = ⟨5, [.applied 0 0, .applied 1 5], true⟩ ∧
    runChunks 0 0 0 [[], []] = ⟨0, [], true⟩ := by decide

theorem net_fails_to_certify : (summary [2, -2]).net = 0 ∧
    ¬ certified 5 4 (summary [2, -2]) := by decide

#print axioms composition
#print axioms exact_summary
#print axioms passes_exact
#print axioms accepted_run
#print axioms concatenated
#print axioms equivalence
#print axioms magnitude_width
#print axioms encoded_merge
#print axioms step_width
#print axioms wide_reject
#print axioms examples
#print axioms net_fails_to_certify

end ChunkAccounting
