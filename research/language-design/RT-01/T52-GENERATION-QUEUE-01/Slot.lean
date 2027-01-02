import Std

namespace GenerationQueue

structure Token where
  owner : Nat
  sequence : Nat
  deriving DecidableEq

structure Record where
  token : Token
  phase : Nat
  deriving DecidableEq

def agrees (record : Record) (requested : Token) : Bool :=
  decide (record.token.owner = requested.owner) &&
  decide (record.token.sequence = requested.sequence) && decide (record.phase = 1)

theorem validation (record : Record) (requested : Token) :
    agrees record requested = true ↔ record.token = requested ∧ record.phase = 1 := by
  rcases record with ⟨⟨owner, seq⟩, phase⟩
  rcases requested with ⟨wanted, generation⟩
  simp [agrees, and_assoc]

def slot (sequence : Nat) : Nat := sequence % 2

theorem adjacent_slots (first : Nat) : slot first ≠ slot (first + 1) := by
  unfold slot
  omega

theorem reuse_requires_generation (seq oldOwner newOwner : Nat) :
    slot seq = slot (seq + 2) ∧
    agrees ⟨⟨newOwner, seq + 2⟩, 1⟩ ⟨oldOwner, seq⟩ = false := by
  constructor
  · unfold slot
    omega
  · simp [agrees]

def cancelled (item : Record) : Bool := decide (item.phase = 3)
def trim (queue : List Record) : List Record := queue.dropWhile cancelled
def pairTrim (queue : List Record) : List Record :=
  let consume := fun xs : List Record => match xs with
    | [] => []
    | item :: rest => if cancelled item then rest else xs
  consume (consume queue)

theorem trim_at_most_two (queue : List Record) (capacity : queue.length ≤ 2) :
    trim queue = pairTrim queue := by
  cases queue with
  | nil => rfl
  | cons a tail =>
    cases tail with
    | nil => by_cases c : cancelled a = true <;> simp [trim, pairTrim, c]
    | cons b rest =>
      cases rest with
      | nil =>
        by_cases x : cancelled a = true <;> by_cases y : cancelled b = true <;>
          simp [trim, pairTrim, x, y]
      | cons c more => simp at capacity

def take (queue : List Record) : Option Token × List Record :=
  match queue with
  | [] => (none, [])
  | first :: tail => if first.phase = 2 then (some first.token, trim tail) else (none, queue)

theorem pending_preserved (first : Record) (tail : List Record) (pending : first.phase = 1) :
    take (first :: tail) = (none, first :: tail) := by
  simp [take, pending]

theorem head_only (first : Record) (tail : List Record) (published : first.phase = 2) :
    take (first :: tail) = (some first.token, trim tail) := by
  simp [take, published]

#print axioms validation
#print axioms adjacent_slots
#print axioms reuse_requires_generation
#print axioms trim_at_most_two
#print axioms pending_preserved
#print axioms head_only

end GenerationQueue
