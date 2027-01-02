import Lean

namespace LLMLang.Transfer

/-- A sorted index model supplies the order reasoning independently of implementation. -/
def Monotone (read : Nat → Int) : Prop :=
  ∀ i j, i ≤ j → read i ≤ read j

theorem discardLower {read : Nat → Int} {key : Int} {low middle i : Nat}
    (order : Monotone read) (middleBelow : read middle < key)
    (inside : low ≤ i ∧ i ≤ middle) : read i ≠ key := by
  have step := order i middle inside.2
  omega

theorem discardUpper {read : Nat → Int} {key : Int} {middle high i : Nat}
    (order : Monotone read) (middleAbove : key < read middle)
    (inside : middle ≤ i ∧ i < high) : read i ≠ key := by
  have step := order middle i inside.1
  omega

theorem midpointBounds {lo hi : Nat} (active : lo < hi) :
    lo ≤ lo + (hi - lo) / 2 ∧ lo + (hi - lo) / 2 < hi := by
  omega

theorem searchBranchesDecrease {lo hi middle : Nat}
    (inside : lo ≤ middle ∧ middle < hi) :
    hi - (middle + 1) < hi - lo ∧ middle - lo < hi - lo := by
  omega

theorem oneElementNondecrease :
    let low := 0
    let high := 1
    let middle := low + (high - low) / 2
    high - middle = high - low := by decide

/-- The model of swapping two observations while preserving every other index. -/
def swap (read : Nat → Int) (left right index : Nat) : Int :=
  if index = left then read right else if index = right then read left else read index

theorem swapOutside {read : Nat → Int} {left right lo hi index : Nat}
    (leftIn : lo ≤ left ∧ left < hi) (rightIn : lo ≤ right ∧ right < hi)
    (outside : index < lo ∨ hi ≤ index) :
    swap read left right index = read index := by
  have il : index ≠ left := by omega
  have ir : index ≠ right := by omega
  simp [swap, il, ir]

theorem swapPreservesPair {read : Nat → Int} {left right : Nat} (apart : left ≠ right) :
    List.Perm [swap read left right left, swap read left right right] [read left, read right] := by
  have flipped : right ≠ left := Ne.symm apart
  simp [swap, flipped]
  exact List.Perm.swap _ _ []

theorem sortedDuplicateFault :
    let before : List Int := [2, 1]
    let faulty : List Int := [1, 1]
    faulty[0]! ≤ faulty[1]! ∧ faulty.count 2 ≠ before.count 2 := by decide

structure Link where
  previous : Option Nat
  next : Option Nat
  deriving DecidableEq, Repr

def connect (read : Nat → Link) (left right index : Nat) : Link :=
  if index = left then { read index with next := some right }
  else if index = right then { read index with previous := some left }
  else read index

theorem connectReciprocal {read : Nat → Link} {left right : Nat} (apart : left ≠ right) :
    (connect read left right left).next = some right ∧
    (connect read left right right).previous = some left := by
  simp [connect, Ne.symm apart]

theorem connectFrames {read : Nat → Link} {left right other : Nat}
    (apart : left ≠ right) (outsideLeft : other ≠ left) (outsideRight : other ≠ right) :
    (connect read left right left).previous = (read left).previous ∧
    (connect read left right right).next = (read right).next ∧
    connect read left right other = read other := by
  simp [connect, Ne.symm apart, outsideLeft, outsideRight]

theorem unilateralFault :
    let pair : Link × Link := (⟨none, some 1⟩, ⟨none, none⟩)
    pair.1.next = some 1 ∧ pair.2.previous ≠ some 0 := by decide

inductive Tree where
  | empty
  | branch (left right : Tree)
  deriving Repr

def count : Tree → Nat
  | .empty => 0
  | .branch left right => 1 + count left + count right

def entries : Tree → List Unit
  | .empty => []
  | .branch left right => () :: (entries left ++ entries right)

theorem countCorrespondence (tree : Tree) : count tree = (entries tree).length := by
  induction tree with
  | empty => rfl
  | branch left right leftIH rightIH =>
      simp [count, entries, leftIH, rightIH]
      omega

theorem childRanks (left right : Tree) :
    count left < count (.branch left right) ∧ count right < count (.branch left right) := by
  simp [count]
  omega

theorem exactMachineCount (tree : Tree) (bound : count tree < 2 ^ 64) :
    (UInt64.ofNat (count tree)).toNat = (entries tree).length := by
  rw [UInt64.toNat_ofNat', Nat.mod_eq_of_lt bound, countCorrespondence]

def faultyCount : Tree → Nat
  | .empty => 0
  | .branch left _ => 1 + faultyCount left + faultyCount left

theorem asymmetryDetectsWrongChild :
    let tree := Tree.branch Tree.empty (.branch .empty .empty)
    count tree = 2 ∧ faultyCount tree = 1 := by decide

end LLMLang.Transfer

#print axioms LLMLang.Transfer.discardLower
#print axioms LLMLang.Transfer.discardUpper
#print axioms LLMLang.Transfer.midpointBounds
#print axioms LLMLang.Transfer.searchBranchesDecrease
#print axioms LLMLang.Transfer.oneElementNondecrease
#print axioms LLMLang.Transfer.swapOutside
#print axioms LLMLang.Transfer.swapPreservesPair
#print axioms LLMLang.Transfer.sortedDuplicateFault
#print axioms LLMLang.Transfer.connectReciprocal
#print axioms LLMLang.Transfer.connectFrames
#print axioms LLMLang.Transfer.unilateralFault
#print axioms LLMLang.Transfer.countCorrespondence
#print axioms LLMLang.Transfer.childRanks
#print axioms LLMLang.Transfer.exactMachineCount
#print axioms LLMLang.Transfer.asymmetryDetectsWrongChild
