import Subjects

open LLMLang.DafnyP05 LLMLang.DafnyP05.Arena

namespace RecursiveVC

/-- A checked ranking makes all enabled recursive edges well founded. -/
theorem rank_well_founded (calls : State → State → Prop) (rank : State → Nat)
    (decreases : ∀ parent child, calls parent child → rank child < rank parent) :
    WellFounded (fun child parent => calls parent child) :=
  Subrelation.wf (fun {child parent} edge => decreases parent child edge) (measure rank).wf

/-- A local result check can consume the promised results only at permitted recursive call edges. -/
theorem modular_result (calls : State → State → Prop) (rank : State → Nat) (property : State → Prop)
    (decreases : ∀ parent child, calls parent child → rank child < rank parent)
    (localCheck : ∀ parent, (∀ child, calls parent child → property child) → property parent) :
    ∀ parent, property parent :=
  fun parent => (rank_well_founded calls rank decreases).induction parent localCheck

/-- Name the two source call occurrences even when they resolve to the same provider or argument. -/
inductive Occurrence where
  | first | second
  deriving DecidableEq

/-- Select the exact first or second operand from the modeled arena body. -/
def operand (memory : Memory) (mode : Bool) (parent : Int) : Occurrence → Int
  | .first => child memory parent false
  | .second => child memory parent (!mode)

/-- Reserve rank zero for the negative sentinel and use strictly positive ranks for real nodes. -/
def nodeRank (index : Int) : Nat := (index + 1).toNat

/-- A lower signed child index decreases the natural operational rank at any nonempty parent. -/
theorem positive_parent_rank (p c : Int) (positive : 0 ≤ p) (lower : c < p) :
    nodeRank c < nodeRank p := by
  unfold nodeRank
  omega

/-- Both call occurrences independently decrease for either exact represented operand selection. -/
theorem represented_edges (memory : Memory) (offset : Nat) (left right : Tree)
    (represented : represents memory offset (.node left right)) (mode : Bool) :
    ∀ occurrence,
      nodeRank (operand memory mode (root offset (.node left right)) occurrence) <
      nodeRank (root offset (.node left right)) := by
  obtain ⟨leftRank, rightRank⟩ := stored_child_rank memory offset left right represented
  have rootValid : 0 ≤ root offset (.node left right) := by simp [root]
  intro occurrence
  apply positive_parent_rank _ _ rootValid
  cases occurrence
  · exact leftRank
  · cases mode
    · exact rightRank
    · exact leftRank

/-- An edge from a represented parent uses the exact selected occurrence and the same arena. -/
def coveredCall (memory : Memory) (mode : Bool) (parent target : Int) : Prop :=
  ∃ (offset : Nat) (left right : Tree) (occurrence : Occurrence),
    represents memory offset (.node left right) ∧
    parent = root offset (.node left right) ∧ target = operand memory mode parent occurrence

/-- The admitted arena edges have no infinite recursion branch. -/
theorem represented_well_founded (memory : Memory) (mode : Bool) :
    WellFounded (fun child parent => coveredCall memory mode parent child) :=
  rank_well_founded (coveredCall memory mode) nodeRank (by
    intro parent target edge
    obtain ⟨offset, left, right, occurrence, represented, parentIs, targetIs⟩ := edge
    rw [targetIs, parentIs]
    exact represented_edges memory offset left right represented mode occurrence)

/-- Equal provider identities and decreasing edges leave the wrong-child result distinguishable. -/
theorem wrong_operand_control :
    operand witnessMemory false 3 .second = 2 ∧ operand witnessMemory true 3 .second = -1 ∧
    nodeRank (operand witnessMemory false 3 .second) < nodeRank 3 ∧
    nodeRank (operand witnessMemory true 3 .second) < nodeRank 3 ∧
    visit false witnessMemory 2 3 = some 2 ∧ visit true witnessMemory 2 3 = some 1 := by
  decide

/-- Replacing the second operand by the parent itself cannot satisfy decrease. -/
theorem self_rank_control (parent : Int) : ¬ nodeRank parent < nodeRank parent :=
  Nat.lt_irrefl _

#print axioms rank_well_founded
#print axioms modular_result
#print axioms positive_parent_rank
#print axioms represented_edges
#print axioms represented_well_founded
#print axioms wrong_operand_control
#print axioms self_rank_control

end RecursiveVC
