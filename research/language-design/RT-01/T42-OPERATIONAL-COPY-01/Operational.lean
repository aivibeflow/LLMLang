import Copy

namespace OperationalCopy

structure Observation where
  memory : Memory
  accesses : List Access
  inputCursor : Nat
  outputCursor : Nat

/-- Execute the guarded loop while retaining the final physical cursor positions. -/
def execute (shift : Nat) (src dst : Nat) (memory : Memory) : Nat → Observation
  | 0 => ⟨memory, [], src, dst⟩
  | 1 => ⟨store memory (dst + shift) (memory src),
          [.read src, .write (dst + shift)], src, dst⟩
  | n + 2 =>
    let rest := execute shift (src + 1) (dst + 1)
      (store memory (dst + shift) (memory src)) (n + 1)
    ⟨rest.memory, .read src :: .write (dst + shift) :: rest.accesses,
      rest.inputCursor, rest.outputCursor⟩

/-- Expose the first access pair of the independent prefix-style reference. -/
theorem reference_first (src dst : Nat) (memory : Memory) (n : Nat) :
    run src dst memory (n + 1) =
      let rest := run (src + 1) (dst + 1) (store memory dst (memory src)) n
      (rest.1, .read src :: .write dst :: rest.2) := by
  induction n with
  | zero => simp [run]
  | succ n ih =>
    change (store (run src dst memory (n + 1)).1 (dst + (n + 1))
        ((run src dst memory (n + 1)).1 (src + (n + 1))),
        (run src dst memory (n + 1)).2 ++ [.read (src + (n + 1)), .write (dst + (n + 1))]) = _
    rw [ih]
    simp only [run, List.cons_append, Nat.add_assoc]
    rw [Nat.add_comm 1 n]

/-- Compare every ordered byte operation and all memory, including on a shifted store. -/
theorem projection (shift src dst : Nat) (memory : Memory) (n : Nat) :
    ((execute shift src dst memory n).memory, (execute shift src dst memory n).accesses) =
      run src (dst + shift) memory n := by
  induction n generalizing src dst memory with
  | zero => rfl
  | succ n ih =>
    cases n with
    | zero => simp [execute, run]
    | succ n =>
      rw [reference_first]
      have aligned : dst + 1 + shift = dst + shift + 1 := by omega
      have next := ih (src + 1) (dst + 1) (store memory (dst + shift) (memory src))
      rw [aligned] at next
      simp only [execute]
      rw [← next]

/-- The final increment guard leaves both cursors on the last accessed byte. -/
theorem final_cursors (shift src dst : Nat) (memory : Memory) (n : Nat) :
    (execute shift src dst memory n).inputCursor = src + (n - 1) ∧
    (execute shift src dst memory n).outputCursor = dst + (n - 1) := by
  induction n generalizing src dst memory with
  | zero => simp [execute]
  | succ n ih =>
    cases n with
    | zero => simp [execute]
    | succ n =>
      simp only [execute]
      obtain ⟨fromSrc, fromDst⟩ := ih (src + 1) (dst + 1) (store memory (dst + shift) (memory src))
      constructor <;> omega

/-- At each body step, both cursor addresses and the unit decrement are representable. -/
theorem bounded_step (src dst n index : Nat) (inside : index < n)
    (srcEnd : src + n ≤ 2 ^ 64) (dstEnd : dst + n ≤ 2 ^ 64) (countBound : n < 2 ^ 64) :
    src + index < 2 ^ 64 ∧ dst + index < 2 ^ 64 ∧
    0 < n - index ∧ n - index - 1 < n - index ∧ n - index < 2 ^ 64 := by
  omega

/-- Disjoint admitted ranges get entry-state bytes, with every access in its declared range. -/
theorem correct (src dst : Nat) (memory : Memory) (n : Nat)
    (apart : src + n ≤ dst ∨ dst + n ≤ src) :
    (∀ i, i < n → (execute 0 src dst memory n).memory (dst + i) = memory (src + i)) ∧
    (∀ i, (i < dst ∨ dst + n ≤ i) → (execute 0 src dst memory n).memory i = memory i) ∧
    (∀ event ∈ (execute 0 src dst memory n).accesses, legal src dst n event) := by
  have equal := projection 0 src dst memory n
  have sameMemory := congrArg Prod.fst equal
  have sameAccesses := congrArg Prod.snd equal
  constructor
  · intro i inside
    rw [show (execute 0 src dst memory n).memory = (run src dst memory n).1 by simpa using sameMemory]
    exact copied _ _ _ _ _ apart inside
  constructor
  · intro i far
    rw [show (execute 0 src dst memory n).memory = (run src dst memory n).1 by simpa using sameMemory]
    exact outside _ _ _ _ _ far
  · intro event occurs
    change (execute 0 src dst memory n).accesses = (run src (dst + 0) memory n).2 at sameAccesses
    rw [Nat.add_zero] at sameAccesses
    rw [sameAccesses] at occurs
    exact access_frame _ _ _ _ _ occurs

/-- An unchanged value can still have a visibly outside write. -/
theorem shifted_same_bytes_outside_write :
    (execute 1 1 4 (fun _ => 0) 1).memory 4 = 0 ∧
    Access.write 5 ∈ (execute 1 1 4 (fun _ => 0) 1).accesses ∧
    ¬legal 1 4 1 (Access.write 5) := by simp [execute, store, legal]

end OperationalCopy
