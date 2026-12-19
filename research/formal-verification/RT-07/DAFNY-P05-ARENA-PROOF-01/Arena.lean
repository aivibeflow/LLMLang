import Tree

namespace LLMLang.DafnyP05.Arena

open LLMLang.DafnyP05

abbrev Memory := Nat → Int

/-- Index of a nonempty subtree's last node, or the exact empty sentinel. -/
def root (offset : Nat) (tree : Tree) : Int :=
  match tree with
  | .empty => -1
  | .node .. => (offset + count tree - 1 : Nat)

/-- Physical cells are read at twice the node index and the following cell. -/
def child (memory : Memory) (index : Int) (right : Bool) : Int :=
  memory (2 * index.toNat + if right then 1 else 0)

/-- Require the postorder layout recursively at every reachable root. -/
def represents (memory : Memory) (offset : Nat) : Tree → Prop
  | .empty => True
  | .node left right =>
    let parent := root offset (.node left right)
    child memory parent false = root offset left ∧
    child memory parent true = root (offset + count left) right ∧
    represents memory offset left ∧
    represents memory (offset + count left) right

/-- Execute the two flat-address reads and the exact selected recursive calls. -/
def visit (repeatLeft : Bool) (memory : Memory) : Nat → Int → Option Nat
  | 0, index => if index < 0 then some 0 else none
  | fuel + 1, index =>
      if index < 0 then some 0 else do
        let left ← visit repeatLeft memory fuel (child memory index false)
        let right ← visit repeatLeft memory fuel
          (child memory index (!repeatLeft))
        pure (1 + left + right)

def leftDepth : Tree → Nat
  | .empty => 0
  | .node left _ => 1 + leftDepth left

def meaning (repeatLeft : Bool) (tree : Tree) : Nat :=
  if repeatLeft then 2 ^ leftDepth tree - 1 else count tree

theorem meaning_step (mode : Bool) (left right : Tree) :
    meaning mode (.node left right) =
      1 + meaning mode left + meaning mode (if mode then left else right) := by
  cases mode
  · rfl
  · have positive : 0 < 2 ^ leftDepth left := Nat.pow_pos (by decide)
    simp [meaning, leftDepth, Nat.add_comm 1, Nat.pow_succ]
    omega

/-- The physical read relation gives the intended count for either call choice. -/
theorem flat_count (mode : Bool) (memory : Memory) (tree : Tree) (offset fuel : Nat)
    (representation : represents memory offset tree) (budget : count tree ≤ fuel) :
    visit mode memory fuel (root offset tree) = some (meaning mode tree) := by
  induction tree generalizing offset fuel with
  | empty => cases fuel <;> cases mode <;> simp [visit, root, meaning, count, leftDepth]
  | node left right visitLeft visitRight =>
    have lb : count left < fuel := by simp [count] at budget; omega
    have rb : count right < fuel := by simp [count] at budget; omega
    cases fuel with
    | zero => omega
    | succ fuel =>
      obtain ⟨lpos, rpos, leftRep, rightRep⟩ := representation
      have nonnegative : ¬root offset (.node left right) < 0 := by simp [root]
      have l := visitLeft offset fuel leftRep (by omega)
      have r := visitRight (offset + count left) fuel rightRep (by omega)
      rw [meaning_step]
      cases mode
      · simp [visit, nonnegative, lpos, rpos, l, r]
      · simp [visit, nonnegative, lpos, l]

/-- Bound the flat addresses using the size of the admitted containing arena. -/
theorem node_cell_bounds (offset : Nat) (left right : Tree) (limit : Nat)
    (fits : 2 * (offset + count (.node left right)) ≤ limit) :
    let parent := (root offset (.node left right)).toNat
    2 * parent < limit ∧ 2 * parent + 1 < limit := by
  simp [root, count] at *
  omega

/-- Every nonempty pointer read strictly decreases the stored node index. -/
theorem stored_child_rank (memory : Memory) (offset : Nat) (left right : Tree)
    (rep : represents memory offset (.node left right)) :
    let parent := root offset (.node left right)
    child memory parent false < parent ∧ child memory parent true < parent := by
  obtain ⟨low, high, _, _⟩ := rep
  simp only
  rw [low, high]
  constructor
  · cases left <;> simp [root, count] <;> omega
  · cases right <;> simp [root, count] <;> omega

/-- Use a nonzero unrelated prefix. The selected root's right child is nonempty. -/
def witnessMemory (cell : Nat) : Int := if cell = 7 then 2 else -1

def witnessTree : Tree := .node .empty (.node .empty .empty)

theorem witness_representation : represents witnessMemory 2 witnessTree := by
  simp [represents, witnessTree, witnessMemory, child, root, count]

theorem misplaced_call :
    visit false witnessMemory 2 3 = some 2 ∧ visit true witnessMemory 2 3 = some 1 := by
  decide

#print axioms LLMLang.DafnyP05.Arena.flat_count
#print axioms LLMLang.DafnyP05.Arena.node_cell_bounds
#print axioms LLMLang.DafnyP05.Arena.stored_child_rank
#print axioms LLMLang.DafnyP05.Arena.misplaced_call
end LLMLang.DafnyP05.Arena
