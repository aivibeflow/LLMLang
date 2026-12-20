import Operational

namespace LinkedCopy

def word : Int := 2 ^ 64

theorem bulk_flags (remaining : Nat) (minimum : 4 ≤ remaining) (fits : (remaining : Int) < word) :
    let counter := (2 - (remaining : Int)) % word
    1 ≠ counter ∧ 0 ≠ counter ∧ word - 1 ≠ counter ∧
      (counter = word - 2 ↔ remaining = 4) ∧
      ((counter + 4) % word = 2 ↔ remaining = 4) := by
  have phase : (2 - (remaining : Int)) % word = word + 2 - (remaining : Int) := by
    have shift : word + 2 - (remaining : Int) = (2 - (remaining : Int)) + 1 * word := by omega
    rw [← Int.add_mul_emod_self_right (2 - (remaining : Int)) 1 word, ← shift]
    apply Int.emod_eq_of_lt <;> unfold word at * <;> omega
  simp only [phase]
  unfold word at *
  omega

theorem front_flags (n index : Nat) (valid : index < n % 4) :
    (index = n - 1 ↔ n < 4 ∧ (index + 1 = n % 4)) := by omega

theorem split_count (n : Nat) : n % 4 + 4 * (n / 4) = n := Nat.mod_add_div n 4

theorem loaded_program_progress (n : Nat) :
    40 + 10 * (n % 4) + 32 * (n / 4) ≤ 40 + 16 * n := by omega

theorem run_join (src dst : Nat) (memory : Memory) (front back : Nat) :
    let initial := run src dst memory front
    let tail := run (src + front) (dst + front) initial.1 back
    (tail.1, initial.2 ++ tail.2) = run src dst memory (front + back) := by
  induction back with
  | zero => simp [run]
  | succ back ih =>
      let initial := run src dst memory front
      let tail := run (src + front) (dst + front) initial.1 back
      have same := congrArg Prod.fst ih
      have trace := congrArg Prod.snd ih
      change (store tail.1 ((dst + front) + back) (tail.1 ((src + front) + back)),
        initial.2 ++ (tail.2 ++ [.read (src + front + back), .write (dst + front + back)])) =
        run src dst memory (front + (back + 1))
      rw [← Nat.add_assoc, run, ← List.append_assoc]
      have alignedMem : tail.1 = (run src dst memory (front + back)).1 := same
      have alignedTrace : initial.2 ++ tail.2 = (run src dst memory (front + back)).2 := trace
      rw [alignedMem, alignedTrace, Nat.add_assoc, Nat.add_assoc]

def executeBlocks (src dst : Nat) (memory : Memory) (n : Nat) : Memory × List Access :=
  let first := run src dst memory (n % 4)
  let tail := run (src + n % 4) (dst + n % 4) first.1 (4 * (n / 4))
  (tail.1, first.2 ++ tail.2)

theorem linked_composition (src dst : Nat) (memory : Memory) (n : Nat) :
    executeBlocks src dst memory n =
      ((OperationalCopy.execute 0 src dst memory n).memory, (OperationalCopy.execute 0 src dst memory n).accesses) := by
  have machine := run_join src dst memory (n % 4) (4 * (n / 4))
  rw [split_count] at machine
  have source := OperationalCopy.projection 0 src dst memory n
  simp only [Nat.add_zero] at source
  exact machine.trans source.symm

theorem block_frame (src dst : Nat) (memory : Memory) (n : Nat) (apart : src + n ≤ dst ∨ dst + n ≤ src) :
    (∀ i, i < n → (executeBlocks src dst memory n).1 (dst + i) = memory (src + i)) ∧
    (∀ i, (i < dst ∨ dst + n ≤ i) → (executeBlocks src dst memory n).1 i = memory i) ∧
    (∀ access ∈ (executeBlocks src dst memory n).2, legal src dst n access) := by
  rw [linked_composition]
  exact OperationalCopy.correct src dst memory n apart

theorem zero_example (src dst : Nat) (memory : Memory) :
    executeBlocks src dst memory 0 = (memory, []) := rfl

theorem unaligned_example :
    let entry : Memory := fun address => if address = 3 then 7 else if address = 4 then 0 else 255
    (executeBlocks 3 23 entry 3).1 23 = 7 ∧ (executeBlocks 3 23 entry 3).1 25 = 255 := by
  decide

inductive Register where
  | rax | rcx | rdx | rsi | rdi | r8 | r9
  | rbx | rbp | r12 | r13 | r14 | r15
  deriving DecidableEq

def storedRegisters : List Register := [.rax, .rcx, .rdx, .rsi, .rdi, .r8, .r9]
def requiredRegisters : List Register := [.rbx, .rbp, .r12, .r13, .r14, .r15]

theorem register_frame (before after : Register → Nat)
    (writes : ∀ r, r ∉ storedRegisters → after r = before r) :
    ∀ r ∈ requiredRegisters, after r = before r := by
  intro r required
  apply writes r
  cases r <;> simp_all [requiredRegisters, storedRegisters]

#print axioms bulk_flags
#print axioms front_flags
#print axioms loaded_program_progress
#print axioms linked_composition
#print axioms block_frame
#print axioms zero_example
#print axioms unaligned_example
#print axioms register_frame

end LinkedCopy
