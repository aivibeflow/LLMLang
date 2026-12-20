import Links

namespace LLMLang.DafnyP04.Arena

abbrev Memory := Int → Int

/-- Encode an absent link with the native sentinel and a present link with its node index. -/
def encode {n : Nat} (link : Option (Fin n)) : Int :=
  match link with
  | none => -1
  | some node => node.val

def prevCell {n : Nat} (node : Fin n) : Int := (node.val : Int) * 2
def nextCell {n : Nat} (node : Fin n) : Int := (node.val : Int) * 2 + 1

/-- Observe each field at its actual cell in the flat representation. -/
def Represents {n : Nat} (memory : Memory) (links : Links (Fin n)) : Prop :=
  ∀ node, memory (prevCell node) = encode (links.prev node) ∧
          memory (nextCell node) = encode (links.next node)

def store (memory : Memory) (cell value : Int) : Memory :=
  fun read => if read = cell then value else memory read

def firstStore {n : Nat} (memory : Memory) (left right : Fin n) : Memory :=
  store memory (nextCell left) right.val

def execute {n : Nat} (memory : Memory) (left right : Fin n) : Memory :=
  store (firstStore memory left right) (prevCell right) left.val

/-- With this bound, both products and the increment fit signed I64, and
    the selected cells lie within the physical extent of the arena. -/
theorem signedCells {n : Nat} (size : n ≤ 2^62) (node : Fin n) :
    0 ≤ prevCell node ∧ prevCell node < (n : Int) * 2 ∧
    prevCell node < 2^63 ∧ nextCell node < (n : Int) * 2 ∧ nextCell node < 2^63 := by
  have within := node.isLt
  unfold prevCell nextCell
  omega

theorem encodeInjective {n : Nat} {a b : Option (Fin n)} (same : encode a = encode b) :
    a = b := by
  cases a <;> cases b
  · rfl
  · simp [encode] at same
  · simp [encode] at same
  · simp only [encode, Int.ofNat_inj] at same
    exact congrArg some (Fin.ext same)

theorem prevNeNext {n : Nat} (i j : Fin n) : prevCell i ≠ nextCell j := by
  unfold prevCell nextCell
  omega

theorem prevEq {n : Nat} (i j : Fin n) : prevCell i = prevCell j ↔ i = j := by
  constructor
  · intro cells
    apply Fin.ext
    unfold prevCell at cells
    omega
  · intro nodes
    rw [nodes]

theorem nextEq {n : Nat} (i j : Fin n) : nextCell i = nextCell j ↔ i = j := by
  constructor
  · intro cells
    apply Fin.ext
    unfold nextCell at cells
    omega
  · intro nodes
    rw [nodes]

theorem firstRepresents {n : Nat} {m : Memory} {links : Links (Fin n)}
    (layout : Represents m links) (left right : Fin n) :
    Represents (firstStore m left right)
      { links with next := fun i => if i = left then some right else links.next i } := by
  intro i
  obtain ⟨previous, following⟩ := layout i
  constructor
  · simpa [firstStore, store, prevNeNext i left] using previous
  · by_cases atLeft : i = left <;>
      simp [firstStore, store, nextEq, atLeft, encode, following]

theorem exactUpdate {n : Nat} {m : Memory} {links : Links (Fin n)}
    (layout : Represents m links) (left right : Fin n) :
    Represents (execute m left right) (attach links left right) := by
  intro i
  obtain ⟨previous, following⟩ := firstRepresents layout left right i
  constructor
  · by_cases atRight : i = right <;>
      simp [execute, store, prevEq, atRight, attach, encode, previous]
  · simpa [execute, store, (prevNeNext right i).symm, attach] using following

/-- Every address other than the two actual write locations retains its value. -/
theorem physicalFrame {n : Nat} (m : Memory) (left right : Fin n) (cell : Int)
    (notNext : cell ≠ nextCell left) (notPrev : cell ≠ prevCell right) :
    execute m left right cell = m cell := by
  simp [execute, firstStore, store, notNext, notPrev]

/-- The intermediate memory cannot correspond to any reciprocal arena. -/
theorem firstNotReciprocal {n : Nat} {m : Memory} {links : Links (Fin n)}
    (layout : Represents m links) (left right : Fin n) (vacant : links.prev right = none) :
    ¬ ∃ after : Links (Fin n), Represents (firstStore m left right) after ∧ Reciprocal after := by
  rintro ⟨after, representation, valid⟩
  have intermediate := firstRepresents layout left right
  have forward : after.next left = some right := by
    apply encodeInjective
    exact (representation left).2.symm.trans (by simpa using (intermediate left).2)
  have backward : after.prev right = none := by
    apply encodeInjective
    exact (representation right).1.symm.trans (by simpa [vacant] using (intermediate right).1)
  have inverse := (valid left).1 right forward
  rw [backward] at inverse
  cases inverse

/-- Two completed stores preserve reciprocity and have exactly the modeled effect. -/
theorem exactReciprocal {n : Nat} {m : Memory} {links : Links (Fin n)}
    (layout : Represents m links) (left right : Fin n)
    (valid : Reciprocal links) (leftVacant : links.next left = none)
    (rightVacant : links.prev right = none) :
    Represents (execute m left right) (attach links left right) ∧
    Reciprocal (attach links left right) :=
  ⟨exactUpdate layout left right, attachReciprocal valid leftVacant rightVacant⟩

#print axioms signedCells
#print axioms physicalFrame
#print axioms firstNotReciprocal
#print axioms exactReciprocal

end LLMLang.DafnyP04.Arena
